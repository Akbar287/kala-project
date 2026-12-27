struct Globals {
    view_projection: mat4x4f,
    // xyz arah matahari
    sun: vec4f,
    // x sisi peta, y waktu dalam detik, z sisi gambar datar dalam petak, w tinggi tengahnya
    map: vec4f,
    // xy titik perintah terakhir, z umurnya dalam detik, w 1 kalau masih tampil
    marker: vec4f,
    marker_colour: vec4f,
    // yz arah atas kamera, x jumlah kolom gambar datar, w jumlah barisnya
    lens: vec4f,
}

@group(0) @binding(0) var<uniform> globals: Globals;
// Tiga titik per tulang, satu baris per pose.
@group(0) @binding(1) var poses: texture_2d<f32>;
@group(0) @binding(2) var terrain: texture_2d<f32>;
@group(0) @binding(3) var fog: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;
@group(0) @binding(5) var sprites: texture_2d<f32>;
@group(0) @binding(6) var sharp_sampler: sampler;

fn linear(colour: vec3f) -> vec3f {
    return select(pow((colour + 0.055) / 1.055, vec3f(2.4)), colour / 12.92, colour <= vec3f(0.04045));
}

// Kecerahan di satu titik: hitam sebelum dijelajahi supaya isinya tetap rahasia, redup kalau hanya pernah terlihat.
fn sight(at: vec2f) -> f32 {
    let value = textureSampleLevel(fog, smooth_sampler, at / globals.map.x, 0.0).r;
    return mix(0.0, 0.36, smoothstep(0.0, 0.47, value)) + 0.64 * smoothstep(0.47, 1.0, value);
}

fn shade(colour: vec3f, normal: vec3f) -> vec3f {
    let direct = max(dot(normal, globals.sun.xyz), 0.0);
    let sky = 0.5 + 0.5 * normal.y;
    let ambient = mix(vec3f(0.20, 0.19, 0.20), vec3f(0.40, 0.46, 0.56), sky);
    return colour * (ambient + direct * vec3f(1.05, 0.97, 0.82));
}

struct Lit {
    @builtin(position) clip: vec4f,
    @location(0) normal: vec3f,
    @location(1) colour: vec3f,
    @location(2) fade: f32,
}

fn bone(row: f32, index: i32) -> mat3x4f {
    let y = i32(row);
    return mat3x4f(
        textureLoad(poses, vec2i(index * 3, y), 0),
        textureLoad(poses, vec2i(index * 3 + 1, y), 0),
        textureLoad(poses, vec2i(index * 3 + 2, y), 0),
    );
}

@vertex
fn model_vertex(
    @location(0) position: vec4f,
    @location(1) normal: vec4f,
    @location(2) paint: vec4f,
    // Posisi dan ukuran.
    @location(3) place: vec4f,
    // Kosinus dan sinus arah, tinggi yang sudah berdiri, terang.
    @location(4) turn: vec4f,
    // Dua baris pose, campurannya, lalu cara mewarnai dan pudarnya.
    @location(5) pose: vec4f,
    // Warna pemain dan pola panjinya.
    @location(6) team: vec4f,
) -> Lit {
    var local = position.xyz * 8.0;
    var facing = normal.xyz;
    if pose.x > 0.5 {
        let index = i32(round(position.w * 32767.0));
        let first = bone(pose.x, index);
        let second = bone(pose.y, index);
        let limb = first * (1.0 - pose.z) + second * pose.z;
        local = vec4f(local, 1.0) * limb;
        facing = vec4f(facing, 0.0) * limb;
    }
    local *= place.w;
    local.y *= turn.z;
    let c = turn.x;
    let s = turn.y;
    let world = vec3f(local.x * c + local.z * s, local.y, local.z * c - local.x * s) + place.xyz;

    var colour = linear(paint.rgb);
    if paint.a > 0.75 {
        colour *= team.rgb;
    } else if paint.a > 0.25 {
        // Panji: petak putih atau warna pemain menurut polanya (`UI-4`).
        let cell = u32(round(normal.w * 127.0));
        let white = ((u32(team.w) >> (8u - cell)) & 1u) == 1u;
        colour = select(team.rgb, vec3f(0.85), white);
    }
    colour *= turn.w;
    let mode = floor(pose.w);
    var fade = fract(pose.w);
    if mode < 0.5 {
        colour *= sight(place.xz);
    } else if mode > 1.5 {
        let tint = select(vec3f(1.0, 0.18, 0.10), vec3f(0.25, 1.0, 0.35), mode < 2.5);
        colour = mix(colour, tint, 0.55);
        fade = 0.4;
    }
    var out: Lit;
    out.clip = globals.view_projection * vec4f(world, 1.0);
    out.normal = vec3f(facing.x * c + facing.z * s, facing.y, facing.z * c - facing.x * s);
    out.colour = colour;
    out.fade = fade;
    return out;
}

// Memudar dengan pola titik, jadi tidak perlu mengurutkan benda tembus pandang.
fn dither(at: vec2f) -> f32 {
    let p = vec2u(at) % vec2u(4u);
    let a = (p.x ^ p.y) & 1u;
    let b = ((p.x ^ p.y) >> 1u) & 1u;
    return (f32(a * 8u + (p.y & 1u) * 4u + b * 2u + ((p.y >> 1u) & 1u)) + 0.5) / 16.0;
}

@fragment
fn model_fragment(in: Lit) -> @location(0) vec4f {
    if in.fade > 0.0 && dither(in.clip.xy) < in.fade {
        discard;
    }
    return vec4f(shade(in.colour, normalize(in.normal)), 1.0);
}

fn quad_corner(index: u32) -> vec2f {
    let x = select(-1.0, 1.0, index == 1u || index == 2u || index == 4u);
    let y = select(-1.0, 1.0, index == 2u || index == 4u || index == 5u);
    return vec2f(x, y);
}

struct Flat {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) team: vec4f,
}

// Unit di zoom terjauh: gambar datar yang selalu menghadap kamera (`SENI-8`).
@vertex
fn sprite_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4f,
    @location(1) team: vec4f,
    @location(2) size: vec2f,
) -> Flat {
    let corner = quad_corner(index);
    // Sisi gambarnya, lalu tinggi terbangnya.
    let span = size.x;
    let half = span * 0.5;
    let middle = globals.map.w * span / globals.map.z + size.y;
    let up = vec3f(0.0, globals.lens.y, globals.lens.z) * corner.y * half;
    let world = vec3f(place.x + corner.x * half, middle, place.y) + up;
    var out: Flat;
    out.clip = globals.view_projection * vec4f(world, 1.0);
    let inner = vec2f(corner.x * 0.5 + 0.5, 0.5 - corner.y * 0.5);
    out.at = (place.zw + inner) / vec2f(globals.lens.x, globals.lens.w);
    out.team = team;
    return out;
}

@fragment
fn sprite_fragment(in: Flat) -> @location(0) vec4f {
    let pixel = textureSampleLevel(sprites, sharp_sampler, in.at, 0.0);
    if pixel.a < 0.3 {
        discard;
    }
    let colour = select(pixel.rgb, pixel.rgb * in.team.rgb, pixel.a > 0.8);
    return vec4f(colour * in.team.w * 1.1, 1.0);
}

struct Shape {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) size: vec4f,
    @location(2) @interpolate(flat) colour: vec4f,
    @location(3) @interpolate(flat) kind: f32,
}

// Bayangan, cincin, bingkai, dan bar HP.
@vertex
fn shape_vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4f,
    @location(1) size: vec4f,
    @location(2) colour: vec4f,
) -> Shape {
    let corner = quad_corner(index);
    var out: Shape;
    if place.w > 9.5 {
        let up = vec3f(0.0, globals.lens.y, globals.lens.z) * corner.y * size.y;
        out.clip = globals.view_projection * vec4f(place.xyz + up + vec3f(corner.x * size.x, 0.0, 0.0), 1.0);
    } else {
        // Batas wilayah jauh lebih besar dari layar, jadi garisnya digambar dari sudut yang sebenarnya.
        let ground = place.xz + corner * size.xy;
        out.clip = globals.view_projection * vec4f(ground.x, place.y, ground.y, 1.0);
    }
    out.at = corner;
    out.size = size;
    out.colour = colour;
    out.kind = place.w;
    return out;
}

fn line_at(distance: f32, width: f32, blur: f32) -> f32 {
    return 1.0 - smoothstep(width * 0.5, width * 0.5 + blur, abs(distance));
}

@fragment
fn shape_fragment(in: Shape) -> @location(0) vec4f {
    let reach = length(in.at);
    let edge = max(abs(in.at.x), abs(in.at.y));
    let blur = fwidth(in.at.x) * in.size.x + 0.01;
    let width = max(in.size.z, blur * 1.4);
    let angle = atan2(in.at.y, in.at.x) / 6.2831853 + 0.5;
    var alpha = in.colour.a;
    if in.kind < 0.5 {
        alpha *= 1.0 - smoothstep(0.25, 1.0, reach);
    } else if in.kind < 1.5 {
        alpha *= 1.0 - smoothstep(0.80, 1.0, edge);
    } else if in.kind < 2.5 {
        alpha *= line_at((1.0 - reach) * in.size.x - width * 0.5 - blur, width, blur);
        if in.size.w > 0.5 {
            alpha *= step(0.4, fract(angle * in.size.w));
        }
    } else if in.kind < 3.5 {
        alpha *= line_at((1.0 - edge) * in.size.x - width * 0.5 - blur, width, blur);
    } else if in.kind < 4.5 {
        alpha *= line_at((1.0 - reach) * in.size.x - width * 0.5 - blur, width, blur);
        alpha *= select(0.25, 1.0, angle < in.size.w);
    } else if in.kind < 5.5 {
        alpha *= 1.0 - smoothstep(0.62, 1.0, reach);
    } else if in.kind > 10.5 {
        // Kilat pada yang lumpuh: inti terang dengan pendar di sekelilingnya.
        alpha *= max(1.0 - smoothstep(0.25, 0.45, reach), 0.45 * (1.0 - smoothstep(0.3, 1.0, reach)));
    } else {
        let along = in.at.x * 0.5 + 0.5;
        // Unit veteran memakai bingkai emas (`TMP-5`).
        let border = select(vec3f(0.01), vec3f(0.95, 0.62, 0.10), in.size.w > 0.5);
        let inner = abs(in.at.y) < 0.6 && abs(in.at.x) < 1.0 - 0.4 * in.size.y / in.size.x;
        let fill = select(vec3f(0.05, 0.04, 0.04), in.colour.rgb, along <= in.size.z);
        return vec4f(select(border, fill, inner), 0.95);
    }
    return vec4f(in.colour.rgb, alpha);
}

struct Ground {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn ground_vertex(@builtin(vertex_index) index: u32) -> Ground {
    let size = globals.map.x;
    let at = (quad_corner(index) * 0.5 + 0.5) * (size + 240.0) - 120.0;
    var out: Ground;
    out.clip = globals.view_projection * vec4f(at.x, 0.0, at.y, 1.0);
    out.at = at;
    return out;
}

fn hash(cell: vec2f) -> f32 {
    let p = fract(cell * vec2f(0.1031, 0.1030));
    let q = p + dot(p, p.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn noise(at: vec2f) -> f32 {
    let cell = floor(at);
    let f = fract(at);
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(hash(cell), hash(cell + vec2f(1.0, 0.0)), u.x);
    let high = mix(hash(cell + vec2f(0.0, 1.0)), hash(cell + vec2f(1.0, 1.0)), u.x);
    return mix(low, high, u.y);
}

@fragment
fn ground_fragment(in: Ground) -> @location(0) vec4f {
    let size = globals.map.x;
    // Batas medan digoyang sedikit supaya tidak mengikuti kotak petak.
    let sway = vec2f(noise(in.at * 0.9), noise(in.at * 0.9 + 57.0)) - 0.5;
    let base = textureSampleLevel(terrain, smooth_sampler, (in.at + sway * 1.3) / size, 0.0);
    let broad = noise(in.at * 0.07) * 0.65 + noise(in.at * 0.23) * 0.35;
    let detail = noise(in.at * 1.9);
    var colour = base.rgb * (0.80 + broad * 0.40) * (0.88 + detail * 0.22);

    if base.a > 0.02 {
        let time = globals.map.y;
        let ripple = noise(in.at * 1.1 + vec2f(time * 0.35, time * 0.22)) * noise(in.at * 2.3 - vec2f(time * 0.3, 0.0));
        let water = base.rgb * (0.9 + ripple * 0.5) + smoothstep(0.42, 0.62, ripple) * 0.12;
        colour = mix(colour, water, smoothstep(0.35, 0.6, base.a));
        // Buih tipis di tepi air.
        let foam = 1.0 - smoothstep(0.0, 0.10, abs(base.a - 0.45 - (detail - 0.5) * 0.16));
        colour = mix(colour, vec3f(0.72, 0.80, 0.80), foam * 0.55);
    }

    // Di luar peta tanahnya menggelap, dengan garis batas tipis.
    let outside = max(max(-in.at.x, in.at.x - size), max(-in.at.y, in.at.y - size));
    colour *= mix(1.0, 0.10, smoothstep(0.0, 1.5, outside));
    colour *= sight(clamp(in.at, vec2f(0.0), vec2f(size)));

    if globals.marker.w > 0.5 {
        let age = globals.marker.z;
        let radius = 0.9 - age * 0.9;
        let ring = 1.0 - smoothstep(0.06, 0.16, abs(length(in.at - globals.marker.xy) - radius));
        colour = mix(colour, globals.marker_colour.rgb, ring * (1.0 - smoothstep(0.45, 0.8, age)));
    }
    return vec4f(shade(colour, vec3f(0.0, 1.0, 0.0)), 1.0);
}
