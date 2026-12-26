//! Gaya bangunan per kelompok zaman (`ZMN-3`) dan per kit budaya (`BGS-17`): resep yang sama dengan
//! bahan, atap, dan jendela lain.

use crate::recipe::{Crown, Form, Shape, Style, Vec3};

/// Setengah tebal jendela yang menonjol dari dinding, dalam petak.
const RELIEF: f32 = 0.02;
/// Atap yang lebih luas dari ini milik bangunan besar, dalam petak persegi.
const HALL: f32 = 4.0;

/// Kotak pembungkus satu bentuk, tanpa memperhitungkan putarannya.
fn bounds(shape: &Shape) -> (Vec3, Vec3) {
    let half = [shape.size[0] / 2.0, 0.0, shape.size[2] / 2.0];
    let low = std::array::from_fn(|axis| shape.at[axis] - half[axis]);
    let high = [low[0] + shape.size[0], low[1] + shape.size[1], low[2] + shape.size[2]];
    (low, high)
}

fn overlaps(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> bool {
    (0..3).all(|axis| a.0[axis] < b.1[axis] && b.0[axis] < a.1[axis])
}

/// Bentuk polos di satu tempat.
pub fn plain(form: Form, at: Vec3, size: Vec3, paint: &str) -> Shape {
    Shape {
        form,
        at,
        size,
        turn: [0.0; 3],
        taper: 1.0,
        sides: 6,
        paint: paint.into(),
        bone: String::new(),
        fine: false,
        mirror: false,
        repeat: None,
    }
}

const fn area(shape: &Shape) -> f32 {
    shape.size[0] * shape.size[2]
}

fn is_cover(shape: &Shape) -> bool {
    matches!(shape.form, Form::Roof) && area(shape) > 0.6
}

/// Berdiri di dalam batas mendatar bentuk ini.
fn is_over((low, high): (Vec3, Vec3), shape: &Shape) -> bool {
    [0, 2].into_iter().all(|axis| (low[axis]..=high[axis]).contains(&shape.at[axis]))
}

/// Dinding terbesar di bawah satu atap.
fn wall_under(shapes: &[Shape], style: &Style, roof: &Shape) -> Option<usize> {
    let around = bounds(roof);
    let fits = |index: &usize| {
        let wall = &shapes[*index];
        let top = wall.at[1] + wall.size[1];
        let made = wall.form == Form::Box && style.walls.contains(&wall.paint) && wall.size[1] > 0.3;
        made && is_over(around, wall) && (top - roof.at[1]).abs() < 0.35 && area(wall) < area(roof)
    };
    (0..shapes.len()).filter(fits).max_by(|a, b| area(&shapes[*a]).total_cmp(&area(&shapes[*b])))
}

/// Mengangkat satu rumah ke atas tiang, beserta semua yang menempel padanya.
fn raise(shapes: &mut Vec<Shape>, wall: usize, roof: &Shape, height: f32) {
    let (house, around) = (shapes[wall].clone(), bounds(roof));
    for shape in shapes.iter_mut() {
        // Halaman dan pagar tetap di tanah.
        let yard = area(shape) > area(&house) * 1.3 && shape.size[1] < 0.3 && shape.at[1] <= house.at[1];
        let pole = shape.at[1] < house.at[1] + 0.05 && shape.size[1] > house.size[1] * 1.3;
        if is_over(around, shape) && shape.at[1] >= house.at[1] - 0.05 && !yard && !pole {
            shape.at[1] += height;
        }
    }
    let [x, y, z] = house.at;
    let [side, front] = [house.size[0] * 0.42, house.size[2] * 0.42];
    let post = plain(Form::Box, [x - side, y, z - front], [0.1, height, 0.1], "wood-dark");
    shapes.push(Shape { repeat: Some((2, [side * 2.0, 0.0, 0.0])), ..post.clone() });
    shapes.push(Shape { at: [x - side, y, z + front], repeat: Some((2, [side * 2.0, 0.0, 0.0])), ..post });
    let steps = plain(Form::Box, [x, y - 0.02, z + house.size[2] * 0.5 + 0.12], [0.24, height + 0.1, 0.05], "wood");
    shapes.push(Shape { turn: [-28.0, 0.0, 0.0], ..steps });
}

/// Hiasan yang membujur di sepanjang bubungan atap pelana.
fn is_ridge(shape: &Shape, roof: &Shape) -> bool {
    shape.at[1] >= roof.at[1] + roof.size[1] * 0.4
        && shape.size[2] > roof.size[2] * 0.5
        && shape.size[0] < roof.size[0] * 0.3
}

/// Dinding persegi dan atapnya menjadi satu atau beberapa tenda bundar yang berjajar.
fn pitch_tents(shapes: &mut [Shape], wall: Option<usize>, roof: usize, style: &Style) {
    let cover = shapes[roof].clone();
    let base = wall.map_or_else(|| cover.clone(), |wall| shapes[wall].clone());
    let [width, _, depth] = base.size;
    let along = if depth > width { 2 } else { 0 };
    let (long, short) = (width.max(depth), width.min(depth));
    let count = (long / short).round().clamp(1.0, 3.0);
    let across = (long / count + short) / 2.0;
    let mut first = base.at;
    first[along] -= across * (count - 1.0) / 2.0;
    let mut step = [0.0; 3];
    step[along] = across;
    let repeat = (count > 1.0).then_some((count as u8, step));
    let tall = (cover.size[1] * style.pitch).min(across * 0.4);
    let ring = |shape: &Shape, at: f32, size: [f32; 2], taper: f32| Shape {
        form: Form::Round,
        at: [first[0], at, first[2]],
        size: [across * size[0], size[1], across * size[0]],
        turn: [0.0; 3],
        taper,
        sides: 9,
        repeat,
        ..shape.clone()
    };
    if let Some(wall) = wall {
        shapes[wall] = ring(&base, base.at[1], [1.0, base.size[1]], 0.96);
    }
    shapes[roof] = ring(&cover, cover.at[1], [1.06, tall], 0.22);
    if !style.tent.is_empty() {
        for index in wall.into_iter().chain([roof]) {
            shapes[index].paint.clone_from(&style.tent);
        }
    }
    // Hiasan bubungan menjadi pita di sekeliling atap.
    let (low, high) = bounds(&cover);
    for (index, shape) in shapes.iter_mut().enumerate() {
        if index != roof && is_over((low, high), shape) && is_ridge(shape, &cover) {
            *shape = ring(shape, cover.at[1] + tall * 0.42, [0.72, tall * 0.2], 0.86);
        }
    }
}

/// Atap satu bangunan menurut gayanya. Mengembalikan tinggi puncaknya.
fn crown(shapes: &mut Vec<Shape>, roof: usize, style: &Style) -> f32 {
    let old = shapes[roof].clone();
    let shape = if area(&old) > HALL { style.hall.unwrap_or(style.crown) } else { style.crown };
    let height = old.size[1] * style.pitch;
    let wall = wall_under(shapes, style, &old);
    match shape {
        Crown::Gable => shapes[roof].size[1] = height,
        Crown::Saddle => {
            let roof = &mut shapes[roof];
            (roof.form, roof.taper) = (Form::Saddle, 0.72);
            roof.size = [old.size[0], height, old.size[2] * 1.3];
        }
        Crown::Flat => {
            let roof = &mut shapes[roof];
            (roof.form, roof.taper) = (Form::Box, 0.97);
            roof.size = [old.size[0] * 0.92, 0.14, old.size[2] * 0.92];
        }
        Crown::Tiers(count) => {
            let count = count.max(1);
            let each = height / f32::from(count) * 1.12;
            // Atap limasan tidak punya bubungan panjang, jadi hiasannya menjadi pita di kaki puncaknya.
            let (peak, last) = (1.0 - 0.3 * f32::from(count - 1), height / f32::from(count) * f32::from(count - 1));
            for shape in shapes.iter_mut().filter(|shape| is_over(bounds(&old), shape) && is_ridge(shape, &old)) {
                let wide = peak * 0.72;
                shape.at = [old.at[0], old.at[1] + last + each * 0.34, old.at[2]];
                shape.size = [old.size[0] * wide, each * 0.16, old.size[2] * wide];
                shape.taper = 0.84;
            }
            for tier in 0..count {
                let scale = 1.0 - 0.3 * f32::from(tier);
                let made = Shape {
                    form: Form::Box,
                    at: [old.at[0], old.at[1] + height / f32::from(count) * f32::from(tier), old.at[2]],
                    size: [old.size[0] * scale, each, old.size[2] * scale],
                    taper: if tier + 1 == count { 0.12 } else { 0.5 },
                    ..old.clone()
                };
                if tier == 0 { shapes[roof] = made } else { shapes.push(made) }
            }
        }
        Crown::Ger => pitch_tents(shapes, wall, roof, style),
    }
    let top = shapes[roof].at[1] + if shape == Crown::Tiers(1) { height * 1.12 } else { shapes[roof].size[1] };
    let top = if let Crown::Tiers(2..) = shape { old.at[1] + height * 1.04 } else { top };
    // Hiasan bubungan ikut naik atau turun bersama atapnya.
    let (rise, middle, around) = (top - old.at[1] - old.size[1], old.at[1] + old.size[1] * 0.4, bounds(&old));
    if shape != Crown::Ger {
        for (index, shape) in shapes.iter_mut().enumerate() {
            let tier = matches!(style.crown, Crown::Tiers(_)) && shape.form == Form::Box && shape.taper < 0.9;
            if index != roof && !tier && is_over(around, shape) && shape.at[1] >= middle {
                shape.at[1] += rise;
            }
        }
    }
    if style.stilts > 0.0
        && let Some(wall) = wall.filter(|_| shape != Crown::Ger)
    {
        raise(shapes, wall, &old, style.stilts);
        return top + style.stilts;
    }
    top
}

/// Mengubah resep satu bangunan ke gaya lain. Bangunannya tetap dikenali: letak dinding, pintu, dan
/// panjinya tidak berubah.
pub fn restyle(shapes: &[Shape], style: &Style) -> Vec<Shape> {
    let mut out = shapes.to_vec();
    let covers = |index: &usize| is_cover(&shapes[*index]) && style.roofed(&shapes[*index].paint);
    let mut tops = Vec::new();
    for index in (0..shapes.len()).filter(covers) {
        let top = crown(&mut out, index, style);
        tops.push((index, [shapes[index].at[0], top, shapes[index].at[2]]));
    }
    let largest = (0..shapes.len())
        .filter(covers)
        .max_by(|a, b| area(&shapes[*a]).total_cmp(&area(&shapes[*b])).then(b.cmp(a)))
        .map(|index| out[index].clone());
    let windows = windows(&out, style);
    for shape in &mut out {
        if let Some((_, to)) = style.paints.iter().find(|(from, _)| *from == shape.paint) {
            shape.paint.clone_from(to);
        }
    }
    let moved =
        |shape: &Shape, by: Vec3| Shape { at: std::array::from_fn(|axis| shape.at[axis] + by[axis]), ..shape.clone() };
    if let Some(roof) = largest {
        let top = roof.at[1] + if style.crown == Crown::Flat { roof.size[1] } else { 0.0 };
        // Letaknya ditulis relatif terhadap setengah atap, tingginya dari alas atap.
        out.extend(style.extras.iter().map(|shape| Shape {
            at: [
                roof.at[0] + shape.at[0] * roof.size[0] / 2.0,
                shape.at[1] + top,
                roof.at[2] + shape.at[2] * roof.size[2] / 2.0,
            ],
            ..shape.clone()
        }));
    }
    out.extend(tops.iter().flat_map(|(_, at)| style.finials.iter().map(|shape| moved(shape, *at))));
    out.extend(windows);
    out
}

/// Jendela untuk semua dinding yang cukup tinggi. Letak dan bahannya belum diganti saat ini dipanggil.
pub fn windows(shapes: &[Shape], style: &Style) -> Vec<Shape> {
    let mut found = Vec::new();
    for shape in shapes {
        let wall = shape.form == Form::Box && style.walls.contains(&shape.paint);
        if wall && !style.window.is_empty() && shape.size[1] >= 0.5 && shape.turn == [0.0; 3] {
            add_windows(shape, style, shapes, &mut found);
        }
    }
    found
}

/// Jendela di keempat sisi dinding, kecuali di tempat yang sudah ditempati pintu atau tiang.
fn add_windows(wall: &Shape, style: &Style, others: &[Shape], out: &mut Vec<Shape>) {
    let [width, height, depth] = wall.size;
    let window = |at: Vec3, size: Vec3| Shape { fine: true, ..plain(Form::Box, at, size, &style.window) };
    let (sill, tall) = (wall.at[1] + height * 0.42, (height * 0.34).min(0.42));
    if style.band {
        // Kaca menerus mengelilingi dinding.
        out.push(Shape { fine: false, ..window([wall.at[0], sill, wall.at[2]], [width + 0.03, tall, depth + 0.03]) });
        return;
    }
    let mut row = |length: f32, along: usize, face: f32| {
        let count = ((length - 0.2) / style.spacing).floor().clamp(1.0, 6.0) as u8;
        for index in 0..count {
            let offset = (f32::from(index) - f32::from(count - 1) / 2.0) * style.spacing;
            let (mut at, mut size) = ([wall.at[0], sill, wall.at[2]], [2.0 * RELIEF, tall, 2.0 * RELIEF]);
            at[along] += offset;
            at[2 - along] += face;
            size[along] = style.spacing * 0.5;
            let made = window(at, size);
            let taken = others.iter().any(|other| !std::ptr::eq(other, wall) && overlaps(bounds(&made), bounds(other)));
            if !taken {
                out.push(made);
            }
        }
    };
    row(width, 0, depth / 2.0);
    row(depth, 2, width / 2.0);
    row(depth, 2, -width / 2.0);
}
