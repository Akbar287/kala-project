//! Penggambar perangkat lunak untuk ikon, potret, dan gambar datar (`SENI-8`, `SENI-9`).

use crate::math::{Mat, dot, sub, unit};
use crate::mesh::{Faces, MARK, PLAIN};
use crate::recipe::Vec3;

/// Penghalusan tepi: tiap piksel dihitung dari sekian kali sekian titik.
const SMOOTH: usize = 3;
/// Alfa untuk warna biasa. Warna pemain memakai 255, jadi keduanya bisa dibedakan.
const PLAIN_ALPHA: u8 = 160;

/// Kamera sejajar: arah pandang dan bagian model yang masuk gambar.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    /// Putaran model dan kemiringan kamera, dalam derajat.
    pub yaw: f32,
    pub pitch: f32,
    /// Titik model yang berada di tengah gambar, dan tinggi pandang dalam petak.
    pub center: Vec3,
    pub span: f32,
}

impl Shot {
    /// Memutar kamera, lalu mencari bingkai yang pas untuk seluruh model.
    pub fn framed(faces: &Faces, pose: &[Mat], yaw: f32, pitch: f32, margin: f32) -> Self {
        let view = Mat::turn([pitch, 0.0, 0.0]).times(Mat::turn([0.0, yaw, 0.0]));
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for face in &faces.0 {
            for corner in &face.corners {
                let at = view.point(pose.get(usize::from(face.bone)).unwrap_or(&Mat::ONE).point(*corner));
                for axis in 0..3 {
                    low[axis] = low[axis].min(at[axis]);
                    high[axis] = high[axis].max(at[axis]);
                }
            }
        }
        let middle: Vec3 = std::array::from_fn(|axis| f32::midpoint(low[axis], high[axis]));
        // Putaran saja, jadi kebalikannya adalah transposenya.
        let center = std::array::from_fn(|axis| dot([view.0[0][axis], view.0[1][axis], view.0[2][axis]], middle));
        Self { yaw, pitch, center, span: (high[0] - low[0]).max(high[1] - low[1]) * margin }
    }
}

/// Menggambar satu petak persegi. Warna pemain disimpan sebagai abu-abu dengan alfa penuh.
pub fn draw(faces: &Faces, pose: &[Mat], shot: &Shot, size: usize) -> Vec<u8> {
    let fine = size * SMOOTH;
    let mut depth = vec![f32::MIN; fine * fine];
    let mut colour = vec![[0.0_f32; 4]; fine * fine];
    let view = Mat::turn([shot.pitch, 0.0, 0.0]).times(Mat::turn([0.0, shot.yaw, 0.0]));
    let sun = unit([-0.45, 0.75, 0.5]);
    let scale = fine as f32 / shot.span;
    for face in &faces.0 {
        let bone = pose.get(usize::from(face.bone)).unwrap_or(&Mat::ONE);
        let normal = view.direction(bone.direction(face.normal));
        if normal[2] <= 0.0 {
            continue;
        }
        let light = 0.42 + 0.22 * normal[1].max(0.0) + 0.62 * dot(normal, sun).max(0.0);
        let team = face.paint.mark != PLAIN;
        let base = if face.paint.mark == MARK && face.cell.is_multiple_of(2) { [255; 3] } else { face.paint.rgb };
        let shade = base.map(|value| (f32::from(value) * light).min(255.0));
        let pixel = [shade[0], shade[1], shade[2], f32::from(u8::from(team))];
        let points: Vec<Vec3> = face
            .corners
            .iter()
            .map(|corner| {
                let at = view.point(sub(bone.point(*corner), shot.center));
                [fine as f32 / 2.0 + at[0] * scale, fine as f32 / 2.0 - at[1] * scale, at[2]]
            })
            .collect();
        for index in 2..points.len() {
            fill([points[0], points[index - 1], points[index]], fine, &mut depth, &mut colour, pixel);
        }
    }
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut hits, mut team) = ([0.0_f32; 3], 0.0_f32, 0.0_f32);
            for index in 0..SMOOTH * SMOOTH {
                let at = (y * SMOOTH + index / SMOOTH) * fine + x * SMOOTH + index % SMOOTH;
                if depth[at] > f32::MIN {
                    hits += 1.0;
                    team += colour[at][3];
                    (0..3).for_each(|channel| sum[channel] += colour[at][channel]);
                }
            }
            if hits * 2.0 < (SMOOTH * SMOOTH) as f32 {
                out.extend([0; 4]);
            } else {
                out.extend(sum.map(|value| (value / hits) as u8));
                out.push(if team * 2.0 > hits { 255 } else { PLAIN_ALPHA });
            }
        }
    }
    out
}

fn fill([a, b, c]: [Vec3; 3], size: usize, depth: &mut [f32], colour: &mut [[f32; 4]], pixel: [f32; 4]) {
    let edge = |p: Vec3, q: Vec3, x: f32, y: f32| (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
    let area = edge(a, b, c[0], c[1]);
    if area.abs() < 1.0e-6 {
        return;
    }
    let range = |axis: usize| {
        let values = [a[axis], b[axis], c[axis]];
        let low = values.into_iter().fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let high = values.into_iter().fold(f32::MIN, f32::max).ceil().max(0.0) as usize;
        low..high.min(size)
    };
    for y in range(1) {
        for x in range(0) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let weights = [edge(b, c, px, py), edge(c, a, px, py), edge(a, b, px, py)].map(|value| value / area);
            if weights.iter().any(|weight| *weight < 0.0) {
                continue;
            }
            let z = weights[0] * a[2] + weights[1] * b[2] + weights[2] * c[2];
            if z > depth[y * size + x] {
                depth[y * size + x] = z;
                colour[y * size + x] = pixel;
            }
        }
    }
}
