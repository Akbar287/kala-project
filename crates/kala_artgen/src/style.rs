//! Gaya bangunan per kelompok zaman (`ZMN-3`): resep yang sama dengan bahan, atap, dan jendela lain.

use crate::recipe::{Form, Shape, Style, Vec3};

/// Setengah tebal jendela yang menonjol dari dinding, dalam petak.
const RELIEF: f32 = 0.02;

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

/// Mengubah resep satu bangunan ke gaya lain. Bangunannya tetap dikenali: letak dinding, pintu, dan
/// panjinya tidak berubah.
pub fn restyle(shapes: &[Shape], style: &Style) -> Vec<Shape> {
    let mut out = shapes.to_vec();
    let is_cover = |shape: &Shape| shape.form == Form::Roof && shape.size[0] * shape.size[2] > 0.6;
    for index in 0..out.len() {
        if !is_cover(&out[index]) || !style.roofed(&shapes[index].paint) {
            continue;
        }
        let old = out[index].clone();
        let (low, high) = bounds(&old);
        let roof = &mut out[index];
        if style.flat {
            (roof.form, roof.taper) = (Form::Box, 0.97);
            roof.size = [old.size[0] * 0.92, 0.14, old.size[2] * 0.92];
        } else {
            roof.size[1] = old.size[1] * style.pitch;
        }
        // Hiasan bubungan ikut naik atau turun bersama atapnya.
        let rise = out[index].size[1] - old.size[1];
        let middle = old.at[1] + old.size[1] * 0.4;
        for (other, shape) in out.iter_mut().enumerate() {
            let inside = (low[0]..=high[0]).contains(&shape.at[0]) && (low[2]..=high[2]).contains(&shape.at[2]);
            if other != index && inside && shape.at[1] >= middle {
                shape.at[1] += rise;
            }
        }
    }
    let covered = |index: &usize| is_cover(&shapes[*index]) && style.roofed(&shapes[*index].paint);
    let largest = (0..out.len()).filter(covered).max_by(|a, b| {
        let area = |index: usize| shapes[index].size[0] * shapes[index].size[2];
        area(*a).total_cmp(&area(*b)).then(b.cmp(a))
    });
    let windows = windows(&out, style);
    for shape in &mut out {
        if let Some((_, to)) = style.paints.iter().find(|(from, _)| *from == shape.paint) {
            shape.paint.clone_from(to);
        }
    }
    if let Some(roof) = largest.map(|index| out[index].clone()) {
        let top = roof.at[1] + if style.flat { roof.size[1] } else { 0.0 };
        out.extend(style.extras.iter().cloned().map(|mut shape| {
            // Letaknya ditulis relatif terhadap setengah atap, tingginya dari alas atap.
            shape.at[0] = roof.at[0] + shape.at[0] * roof.size[0] / 2.0;
            shape.at[1] += top;
            shape.at[2] = roof.at[2] + shape.at[2] * roof.size[2] / 2.0;
            shape
        }));
    }
    out.extend(windows);
    out
}

/// Jendela untuk semua dinding yang cukup tinggi. Letak dan bahannya belum diganti saat ini dipanggil.
pub fn windows(shapes: &[Shape], style: &Style) -> Vec<Shape> {
    let mut found = Vec::new();
    for shape in shapes {
        let wall = shape.form == Form::Box && style.walls.contains(&shape.paint);
        if wall && shape.size[1] >= 0.5 && shape.turn == [0.0; 3] {
            add_windows(shape, style, shapes, &mut found);
        }
    }
    found
}

/// Jendela di keempat sisi dinding, kecuali di tempat yang sudah ditempati pintu atau tiang.
fn add_windows(wall: &Shape, style: &Style, others: &[Shape], out: &mut Vec<Shape>) {
    let [width, height, depth] = wall.size;
    let window = |at: Vec3, size: Vec3| Shape {
        form: Form::Box,
        at,
        size,
        turn: [0.0; 3],
        taper: 1.0,
        sides: 6,
        paint: style.window.clone(),
        bone: String::new(),
        fine: true,
        mirror: false,
        repeat: None,
    };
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
