struct Globals {
    view_projection: mat4x4f,
    // xyz arah matahari
    sun: vec4f,
    // x sisi peta
    map: vec4f,
    // xy titik perintah terakhir, z umurnya dalam detik, w 1 kalau masih tampil
    marker: vec4f,
}

@group(0) @binding(0) var<uniform> globals: Globals;

struct Lit {
    @builtin(position) clip: vec4f,
    @location(0) normal: vec3f,
    @location(1) colour: vec3f,
}

// Bagian badan disimpan sebagai nomor × 10 + tinggi sendi. Nomor 1–4: kaki dan lengan.
fn swing_part(position: vec3f, code: f32, phase: f32, amount: f32) -> vec3f {
    let part = floor(code / 10.0);
    if part < 0.5 {
        return position;
    }
    let pivot = code - part * 10.0;
    let opposite = select(1.0, -1.0, part == 2.0 || part == 3.0);
    let reach = select(0.75, 0.45, part > 2.5);
    let angle = sin(phase * 6.2831853) * opposite * reach * amount;
    let y = position.y - pivot;
    return vec3f(
        position.x,
        pivot + y * cos(angle) + position.z * sin(angle),
        position.z * cos(angle) - y * sin(angle),
    );
}

@vertex
fn model_vertex(
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) colour: vec4f,
    @location(3) place: vec4f,
    @location(4) turn: vec4f,
    @location(5) tint: vec4f,
) -> Lit {
    var local = swing_part(position, normal.w, turn.z, turn.w);
    // Badan naik turun sedikit mengikuti langkah.
    local.y += abs(sin(turn.z * 6.2831853)) * 0.05 * turn.w;
    local *= place.w;
    let c = turn.x;
    let s = turn.y;
    let world = vec3f(local.x * c + local.z * s, local.y, local.z * c - local.x * s) + place.xyz;
    var out: Lit;
    out.clip = globals.view_projection * vec4f(world, 1.0);
    out.normal = vec3f(normal.x * c + normal.z * s, normal.y, normal.z * c - normal.x * s);
    out.colour = mix(colour.rgb, colour.rgb * tint.rgb, colour.a) * tint.w;
    return out;
}

fn shade(colour: vec3f, normal: vec3f) -> vec3f {
    let direct = max(dot(normal, globals.sun.xyz), 0.0);
    let sky = 0.5 + 0.5 * normal.y;
    let ambient = mix(vec3f(0.20, 0.19, 0.20), vec3f(0.40, 0.46, 0.56), sky);
    return colour * (ambient + direct * vec3f(1.05, 0.97, 0.82));
}

@fragment
fn model_fragment(in: Lit) -> @location(0) vec4f {
    return vec4f(shade(in.colour, normalize(in.normal)), 1.0);
}

struct Shadow {
    @builtin(position) clip: vec4f,
    @location(0) offset: vec2f,
}

fn quad_corner(index: u32) -> vec2f {
    let x = select(-1.0, 1.0, index == 1u || index == 2u || index == 4u);
    let y = select(-1.0, 1.0, index == 2u || index == 4u || index == 5u);
    return vec2f(x, y);
}

@vertex
fn shadow_vertex(@builtin(vertex_index) index: u32, @location(3) place: vec4f) -> Shadow {
    let corner = quad_corner(index);
    let drift = vec2f(0.20, -0.18);
    let ground = place.xz + (corner * 0.72 + drift) * place.w;
    var out: Shadow;
    out.clip = globals.view_projection * vec4f(ground.x, 0.02, ground.y, 1.0);
    out.offset = corner;
    return out;
}

@fragment
fn shadow_fragment(in: Shadow) -> @location(0) vec4f {
    let strength = 1.0 - smoothstep(0.30, 1.0, length(in.offset));
    return vec4f(0.02, 0.03, 0.05, strength * 0.72);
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
    let broad = noise(in.at * 0.07) * 0.65 + noise(in.at * 0.23) * 0.35;
    let detail = noise(in.at * 1.9);
    var colour = mix(vec3f(0.105, 0.190, 0.060), vec3f(0.235, 0.270, 0.095), smoothstep(0.25, 0.75, broad));
    colour = mix(colour, vec3f(0.330, 0.265, 0.140), smoothstep(0.66, 0.86, broad) * 0.7);
    colour *= 0.88 + detail * 0.22;

    // Di luar peta tanahnya menggelap, dengan garis batas tipis.
    let size = globals.map.x;
    let outside = max(max(-in.at.x, in.at.x - size), max(-in.at.y, in.at.y - size));
    colour *= mix(1.0, 0.16, smoothstep(0.0, 2.0, outside));

    if globals.marker.w > 0.5 {
        let age = globals.marker.z;
        let radius = 0.5 + age * 1.6;
        let ring = 1.0 - smoothstep(0.06, 0.16, abs(length(in.at - globals.marker.xy) - radius));
        colour = mix(colour, vec3f(1.0, 0.86, 0.42), ring * (1.0 - smoothstep(0.35, 0.8, age)));
    }
    return vec4f(shade(colour, vec3f(0.0, 1.0, 0.0)), 1.0);
}
