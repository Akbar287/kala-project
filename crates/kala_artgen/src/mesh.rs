//! Mengubah bentuk resep menjadi segitiga bersisi rata.

use crate::ArtError;
use crate::math::{Mat, cross, sub, unit};
use crate::recipe::{Form, Shape, Vec3};
use kala_data::{MeshArt, POSITION_RANGE};

/// Tanda di kanal alfa warna titik.
pub const PLAIN: u8 = 0;
pub const TEAM: u8 = 255;
/// Petak panji: warna pemain atau putih menurut pola pemain (`UI-4`).
pub const MARK: u8 = 128;

#[derive(Debug, Clone, Copy)]
pub struct Paint {
    pub rgb: [u8; 3],
    pub mark: u8,
}

/// Satu bidang rata.
#[derive(Debug, Clone)]
pub struct Face {
    pub corners: Vec<Vec3>,
    pub normal: Vec3,
    pub paint: Paint,
    pub bone: u8,
    /// Petak panji 0 sampai 8.
    pub cell: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Faces(pub Vec<Face>);

impl Faces {
    pub fn triangles(&self) -> usize {
        self.0.iter().map(|face| face.corners.len() - 2).sum()
    }

    /// Batas bentuk: tinggi dan jarak mendatar terjauh dari tengah.
    pub fn extent(&self) -> (f32, f32) {
        let corners = self.0.iter().flat_map(|face| &face.corners);
        corners.fold((0.0, 0.0), |(height, radius), at| (at[1].max(height), at[0].hypot(at[2]).max(radius)))
    }

    /// Menambah satu bentuk beserta kembaran dan ulangannya.
    pub fn add(
        &mut self,
        shape: &Shape,
        coarse: bool,
        bone: &impl Fn(&str) -> Result<u8, ArtError>,
        paint: &impl Fn(&str) -> Result<Paint, ArtError>,
    ) -> Result<(), ArtError> {
        if coarse && shape.fine {
            return Ok(());
        }
        let (count, step) = shape.repeat.unwrap_or((1, [0.0; 3]));
        for index in 0..count {
            let at: Vec3 = std::array::from_fn(|axis| shape.at[axis] + step[axis] * f32::from(index));
            self.build(shape, at, false, coarse, bone(&shape.bone)?, paint(&shape.paint)?);
            if shape.mirror {
                let twin = if let Some(name) = shape.bone.strip_suffix(".R") {
                    format!("{name}.L")
                } else if let Some(name) = shape.bone.strip_suffix(".L") {
                    format!("{name}.R")
                } else {
                    shape.bone.clone()
                };
                self.build(shape, at, true, coarse, bone(&twin)?, paint(&shape.paint)?);
            }
        }
        Ok(())
    }

    fn build(&mut self, shape: &Shape, at: Vec3, mirrored: bool, coarse: bool, bone: u8, paint: Paint) {
        let [width, height, depth] = shape.size;
        let half = [width / 2.0, height / 2.0, depth / 2.0];
        let center = [at[0], at[1] + half[1], at[2]];
        let place = Mat::shift(center).times(Mat::turn(shape.turn));
        let mut push = |corners: &[Vec3], cell: u8| {
            let mut corners: Vec<Vec3> = corners.iter().map(|corner| place.point(*corner)).collect();
            if mirrored {
                corners.iter_mut().for_each(|corner| corner[0] = -corner[0]);
                corners.reverse();
            }
            let normal = unit(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
            // Sisi yang menempel di tanah tidak pernah terlihat.
            if normal[1] > -0.99 || corners.iter().any(|corner| corner[1] > 0.02) {
                self.0.push(Face { corners, normal, paint, bone, cell });
            }
        };
        let [w, h, d] = half;
        let most = match (coarse, shape.form) {
            (false, _) => u8::MAX,
            (true, Form::Ball) => 4,
            (true, _) => 5,
        };
        let sides = shape.sides.clamp(3, most);
        match shape.form {
            Form::Box if paint.mark == MARK => {
                // Panji: sembilan petak di muka depan dan belakang.
                for cell in 0..9_u8 {
                    let (column, row) = (f32::from(cell % 3), f32::from(cell / 3));
                    let (left, right) = (-w + width * column / 3.0, -w + width * (column + 1.0) / 3.0);
                    let (low, high) = (h - height * (row + 1.0) / 3.0, h - height * row / 3.0);
                    push(&[[left, low, d], [right, low, d], [right, high, d], [left, high, d]], cell);
                    push(&[[right, low, -d], [left, low, -d], [left, high, -d], [right, high, -d]], cell);
                }
            }
            Form::Box => {
                let corner = |sx: f32, sy: f32, sz: f32| {
                    let taper = if sy > 0.0 { shape.taper } else { 1.0 };
                    [sx * w * taper, sy * h, sz * d * taper]
                };
                for side in [
                    [(-1.0, -1.0, 1.0), (1.0, -1.0, 1.0), (1.0, 1.0, 1.0), (-1.0, 1.0, 1.0)],
                    [(1.0, -1.0, -1.0), (-1.0, -1.0, -1.0), (-1.0, 1.0, -1.0), (1.0, 1.0, -1.0)],
                    [(1.0, -1.0, 1.0), (1.0, -1.0, -1.0), (1.0, 1.0, -1.0), (1.0, 1.0, 1.0)],
                    [(-1.0, -1.0, -1.0), (-1.0, -1.0, 1.0), (-1.0, 1.0, 1.0), (-1.0, 1.0, -1.0)],
                    [(-1.0, 1.0, 1.0), (1.0, 1.0, 1.0), (1.0, 1.0, -1.0), (-1.0, 1.0, -1.0)],
                    [(-1.0, -1.0, -1.0), (1.0, -1.0, -1.0), (1.0, -1.0, 1.0), (-1.0, -1.0, 1.0)],
                ] {
                    push(&side.map(|(sx, sy, sz)| corner(sx, sy, sz)), 0);
                }
            }
            Form::Round => {
                let ring = |index: u8, up: f32, scale: f32| {
                    let angle = std::f32::consts::TAU * (f32::from(index % sides) + 0.5) / f32::from(sides);
                    [angle.sin() * w * scale, up, angle.cos() * d * scale]
                };
                for index in 0..sides {
                    let (a, b) = (ring(index, -h, 1.0), ring(index + 1, -h, 1.0));
                    if shape.taper < 0.02 {
                        push(&[a, b, [0.0, h, 0.0]], 0);
                    } else {
                        push(&[a, b, ring(index + 1, h, shape.taper), ring(index, h, shape.taper)], 0);
                    }
                }
                if shape.taper >= 0.02 {
                    push(&(0..sides).map(|index| ring(index, h, shape.taper)).collect::<Vec<_>>(), 0);
                }
                push(&(0..sides).rev().map(|index| ring(index, -h, 1.0)).collect::<Vec<_>>(), 0);
            }
            Form::Roof => {
                let ridge = d * shape.taper;
                let (front, back) = ([0.0, h, ridge], [0.0, h, -ridge]);
                push(&[[w, -h, d], [w, -h, -d], back, front], 0);
                push(&[[-w, -h, -d], [-w, -h, d], front, back], 0);
                push(&[[-w, -h, d], [w, -h, d], front], 0);
                push(&[[w, -h, -d], [-w, -h, -d], back], 0);
                push(&[[-w, -h, -d], [w, -h, -d], [w, -h, d], [-w, -h, d]], 0);
            }
            Form::Saddle => {
                // Bubungan paling rendah di tengah, lalu naik ke kedua ujung yang menjorok keluar.
                let steps = if coarse { 2_u8 } else { 4 };
                let along = |step: u8| 2.0 * f32::from(step) / f32::from(steps) - 1.0;
                let ridge = |step: u8| [0.0, h * (1.2 * along(step).powi(2) - 0.2), d * along(step)];
                let eave = |side: f32, step: u8| [side * w, -h, d * shape.taper * along(step)];
                for step in 0..steps {
                    push(&[eave(1.0, step + 1), eave(1.0, step), ridge(step), ridge(step + 1)], 0);
                    push(&[eave(-1.0, step), eave(-1.0, step + 1), ridge(step + 1), ridge(step)], 0);
                }
                push(&[eave(-1.0, steps), eave(1.0, steps), ridge(steps)], 0);
                push(&[eave(1.0, 0), eave(-1.0, 0), ridge(0)], 0);
                push(&[eave(-1.0, 0), eave(1.0, 0), eave(1.0, steps), eave(-1.0, steps)], 0);
            }
            Form::Ball => {
                let rings = if sides > 5 { 4_u8 } else { 3 };
                let at = |ring: u8, index: u8| {
                    let up = std::f32::consts::PI * f32::from(ring) / f32::from(rings);
                    let angle = std::f32::consts::TAU * f32::from(index % sides) / f32::from(sides);
                    [up.sin() * angle.sin() * w, -up.cos() * h, up.sin() * angle.cos() * d]
                };
                for index in 0..sides {
                    push(&[at(0, 0), at(1, index + 1), at(1, index)], 0);
                    for ring in 1..rings - 1 {
                        push(&[at(ring, index), at(ring, index + 1), at(ring + 1, index + 1), at(ring + 1, index)], 0);
                    }
                    push(&[at(rings - 1, index), at(rings - 1, index + 1), at(rings, 0)], 0);
                }
            }
        }
    }

    /// Bentuk yang siap dikirim ke GPU, `VERTEX_BYTES` byte per titik.
    pub fn pack(&self) -> MeshArt {
        let mut mesh = MeshArt::default();
        let mut next = 0_u16;
        for face in &self.0 {
            let normal = face.normal.map(|value| ((value * 127.0).round() as i8).cast_unsigned());
            for corner in &face.corners {
                for value in corner {
                    let scaled = (value / POSITION_RANGE * 32767.0).round().clamp(-32767.0, 32767.0) as i16;
                    mesh.vertices.extend(scaled.to_le_bytes());
                }
                mesh.vertices.extend(i16::from(face.bone).to_le_bytes());
                mesh.vertices.extend(normal);
                mesh.vertices.push(face.cell);
                mesh.vertices.extend(face.paint.rgb);
                mesh.vertices.push(face.paint.mark);
            }
            for corner in 2..face.corners.len() as u16 {
                mesh.indices.extend([next, next + corner - 1, next + corner]);
            }
            next += face.corners.len() as u16;
        }
        mesh
    }

    /// Bagian permukaan yang memakai warna pemain, dalam persen (`SENI-2`).
    pub fn team_share(&self) -> f32 {
        let (mut team, mut total) = (0.0, 0.0);
        for face in &self.0 {
            for index in 2..face.corners.len() {
                let (u, v) = (sub(face.corners[index - 1], face.corners[0]), sub(face.corners[index], face.corners[0]));
                let across = cross(u, v);
                let area = crate::math::dot(across, across).sqrt();
                total += area;
                team += if face.paint.mark == PLAIN { 0.0 } else { area };
            }
        }
        if total > 0.0 { team / total * 100.0 } else { 0.0 }
    }
}
