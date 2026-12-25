//! Model sementara dari bentuk dasar. Generator `kala_artgen` menggantikannya di M1 (`SENI-3`).

/// Jumlah angka per titik: posisi 3, normal 3, bagian 1, warna 3, warna pemain 1.
pub const VERTEX_FLOATS: usize = 11;

/// Bagian badan yang diayunkan shader saat berjalan. Nilainya nomor bagian × 10 + tinggi sendi.
#[derive(Debug, Clone, Copy)]
enum Part {
    Fixed,
    LegA(f32),
    LegB(f32),
    ArmA(f32),
    ArmB(f32),
}

impl Part {
    const fn code(self) -> f32 {
        match self {
            Self::Fixed => 0.0,
            Self::LegA(pivot) => 10.0 + pivot,
            Self::LegB(pivot) => 20.0 + pivot,
            Self::ArmA(pivot) => 30.0 + pivot,
            Self::ArmB(pivot) => 40.0 + pivot,
        }
    }
}

/// Warna permukaan. `Team` diganti warna pemain di shader (`SENI-2`).
#[derive(Debug, Clone, Copy)]
enum Paint {
    Rgb(u32),
    Team(u32),
}

/// Model yang dikenal renderer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Model {
    Infantry,
    Cavalry,
    Rock,
    Pine,
}

impl Model {
    pub const ALL: [Self; 4] = [Self::Infantry, Self::Cavalry, Self::Rock, Self::Pine];

    #[must_use]
    pub fn mesh(self) -> Mesh {
        match self {
            Self::Infantry => infantry(),
            Self::Cavalry => cavalry(),
            Self::Rock => rock(),
            Self::Pine => pine(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub vertices: Vec<f32>,
    pub indices: Vec<u16>,
}

/// Mengubah satu kanal sRGB menjadi cahaya linear. Shader menghitung dalam ruang linear.
#[must_use]
pub fn linear(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| {
        let value = ((hex >> shift) & 0xff) as f32 / 255.0;
        if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    })
}

impl Mesh {
    #[must_use]
    pub const fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Bidang rata dengan sudut berlawanan arah jarum jam dari luar.
    fn face(&mut self, corners: &[[f32; 3]], paint: Paint, part: Part) {
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (u, v) = (sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let size = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt().max(1.0e-6);
        let (hex, team) = match paint {
            Paint::Rgb(hex) => (hex, 0.0),
            Paint::Team(hex) => (hex, 1.0),
        };
        let color = linear(hex);
        let first = (self.vertices.len() / VERTEX_FLOATS) as u16;
        for corner in corners {
            self.vertices.extend_from_slice(corner);
            self.vertices.extend(cross.map(|value| value / size));
            self.vertices.push(part.code());
            self.vertices.extend_from_slice(&color);
            self.vertices.push(team);
        }
        for corner in 2..corners.len() as u16 {
            self.indices.extend([first, first + corner - 1, first + corner]);
        }
    }

    /// Kotak yang boleh meruncing: `top` mengalikan ukuran sisi atas.
    fn block(&mut self, center: [f32; 3], size: [f32; 3], top: f32, paint: Paint, part: Part) {
        let [x, y, z] = center;
        let [w, h, d] = size.map(|value| value / 2.0);
        let corner = |sx: f32, sy: f32, sz: f32| {
            let taper = if sy > 0.0 { top } else { 1.0 };
            [x + sx * w * taper, y + sy * h, z + sz * d * taper]
        };
        let sides = [
            [(-1.0, -1.0, 1.0), (1.0, -1.0, 1.0), (1.0, 1.0, 1.0), (-1.0, 1.0, 1.0)],
            [(1.0, -1.0, -1.0), (-1.0, -1.0, -1.0), (-1.0, 1.0, -1.0), (1.0, 1.0, -1.0)],
            [(1.0, -1.0, 1.0), (1.0, -1.0, -1.0), (1.0, 1.0, -1.0), (1.0, 1.0, 1.0)],
            [(-1.0, -1.0, -1.0), (-1.0, -1.0, 1.0), (-1.0, 1.0, 1.0), (-1.0, 1.0, -1.0)],
            [(-1.0, 1.0, 1.0), (1.0, 1.0, 1.0), (1.0, 1.0, -1.0), (-1.0, 1.0, -1.0)],
        ];
        for side in sides {
            self.face(&side.map(|(sx, sy, sz)| corner(sx, sy, sz)), paint, part);
        }
    }

    /// Kerucut bersisi banyak, dipakai untuk pohon dan batu.
    fn cone(&mut self, base: [f32; 3], radii: &[f32], height: f32, tip: [f32; 2], paint: Paint) {
        let count = radii.len();
        let ring = |index: usize| {
            let angle = std::f32::consts::TAU * (index % count) as f32 / count as f32;
            let radius = radii[index % count];
            [base[0] + angle.sin() * radius, base[1], base[2] + angle.cos() * radius]
        };
        let top = [base[0] + tip[0], base[1] + height, base[2] + tip[1]];
        for index in 0..count {
            self.face(&[ring(index), ring(index + 1), top], paint, Part::Fixed);
        }
    }
}

const SKIN: u32 = 0x00c8_906a;
const HAIR: u32 = 0x0033_2620;
const LEATHER: u32 = 0x006b_4a30;
const WOOD: u32 = 0x0087_5f3a;
const CLOTH: u32 = 0x00ff_ffff;

/// Menghadap ke z positif.
fn infantry() -> Mesh {
    let mut mesh = Mesh::default();
    let hip = 0.48;
    mesh.block([-0.11, 0.24, 0.0], [0.15, 0.48, 0.17], 1.1, Paint::Rgb(LEATHER), Part::LegA(hip));
    mesh.block([0.11, 0.24, 0.0], [0.15, 0.48, 0.17], 1.1, Paint::Rgb(LEATHER), Part::LegB(hip));
    mesh.block([0.0, 0.68, 0.0], [0.42, 0.46, 0.27], 1.12, Paint::Team(CLOTH), Part::Fixed);
    mesh.block([0.0, 0.5, 0.0], [0.45, 0.08, 0.3], 1.0, Paint::Rgb(HAIR), Part::Fixed);
    mesh.block([0.0, 1.03, 0.01], [0.24, 0.24, 0.24], 0.95, Paint::Rgb(SKIN), Part::Fixed);
    mesh.block([0.0, 1.16, -0.02], [0.27, 0.1, 0.28], 0.75, Paint::Rgb(HAIR), Part::Fixed);
    mesh.block([-0.29, 0.7, 0.0], [0.12, 0.4, 0.13], 1.15, Paint::Rgb(SKIN), Part::ArmA(0.88));
    mesh.block([0.29, 0.7, 0.0], [0.12, 0.4, 0.13], 1.15, Paint::Rgb(SKIN), Part::ArmB(0.88));
    // Pentungan di tangan kanan, terangkat ke depan.
    mesh.block([-0.3, 0.72, 0.2], [0.08, 0.5, 0.08], 1.9, Paint::Rgb(WOOD), Part::ArmA(0.88));
    // Perisai bundar kecil di tangan kiri memakai warna pemain.
    mesh.block([0.38, 0.66, 0.06], [0.07, 0.36, 0.36], 0.9, Paint::Team(0x00e6_e6e6), Part::ArmB(0.88));
    mesh
}

fn cavalry() -> Mesh {
    const COAT: u32 = 0x0080_5232;
    const MANE: u32 = 0x003a_281e;
    let mut mesh = Mesh::default();
    let hip = 0.62;
    for (x, z, part) in [
        (-0.15, 0.42, Part::LegA(hip)),
        (0.15, 0.42, Part::LegB(hip)),
        (-0.15, -0.42, Part::LegB(hip)),
        (0.15, -0.42, Part::LegA(hip)),
    ] {
        mesh.block([x, 0.31, z], [0.12, 0.62, 0.14], 1.35, Paint::Rgb(COAT), part);
    }
    mesh.block([0.0, 0.8, 0.0], [0.42, 0.42, 1.12], 0.9, Paint::Rgb(COAT), Part::Fixed);
    mesh.block([0.0, 1.14, 0.58], [0.2, 0.56, 0.28], 0.85, Paint::Rgb(COAT), Part::Fixed);
    mesh.block([0.0, 1.38, 0.78], [0.18, 0.2, 0.46], 0.8, Paint::Rgb(COAT), Part::Fixed);
    mesh.block([0.0, 1.24, 0.42], [0.07, 0.56, 0.14], 1.0, Paint::Rgb(MANE), Part::Fixed);
    mesh.block([0.0, 0.8, -0.62], [0.09, 0.5, 0.12], 1.2, Paint::Rgb(MANE), Part::Fixed);
    // Alas pelana dan penunggang.
    mesh.block([0.0, 1.0, -0.06], [0.46, 0.1, 0.5], 1.0, Paint::Team(0x00e6_e6e6), Part::Fixed);
    mesh.block([0.0, 1.3, -0.06], [0.36, 0.46, 0.25], 1.1, Paint::Team(CLOTH), Part::Fixed);
    mesh.block([0.0, 1.65, -0.05], [0.23, 0.24, 0.23], 0.95, Paint::Rgb(SKIN), Part::Fixed);
    mesh.block([0.0, 1.78, -0.07], [0.26, 0.1, 0.27], 0.7, Paint::Rgb(HAIR), Part::Fixed);
    mesh.block([-0.25, 1.28, 0.06], [0.1, 0.36, 0.12], 1.1, Paint::Rgb(SKIN), Part::Fixed);
    mesh.block([0.25, 1.28, 0.06], [0.1, 0.36, 0.12], 1.1, Paint::Rgb(SKIN), Part::Fixed);
    // Tombak tegak membuat siluetnya langsung dikenali.
    mesh.block([-0.31, 1.42, 0.14], [0.05, 1.7, 0.05], 1.0, Paint::Rgb(WOOD), Part::Fixed);
    mesh.block([-0.31, 2.34, 0.14], [0.1, 0.2, 0.06], 0.1, Paint::Rgb(0x00b9_b4a6), Part::Fixed);
    mesh
}

fn rock() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.cone([0.0, 0.0, 0.0], &[0.62, 0.54, 0.66, 0.5, 0.6, 0.56], 0.72, [0.1, -0.06], Paint::Rgb(0x008a_857b));
    mesh.cone([0.3, 0.0, 0.24], &[0.34, 0.28, 0.32, 0.3, 0.26], 0.4, [-0.03, 0.05], Paint::Rgb(0x0076_7168));
    mesh
}

fn pine() -> Mesh {
    let mut mesh = Mesh::default();
    mesh.block([0.0, 0.25, 0.0], [0.2, 0.5, 0.2], 0.8, Paint::Rgb(0x0062_4830), Part::Fixed);
    for (height, radius, tall, color) in
        [(0.4, 0.72, 0.95, 0x0035_6340), (0.95, 0.56, 0.85, 0x003d_6e47), (1.45, 0.38, 0.75, 0x0047_7a4f)]
    {
        mesh.cone([0.0, height, 0.0], &[radius; 7], tall, [0.0, 0.0], Paint::Rgb(color));
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seni_8_models_stay_within_900_triangles() {
        for model in Model::ALL {
            let mesh = model.mesh();
            assert!((1..=900).contains(&mesh.triangles()), "{model:?}: {}", mesh.triangles());
            let vertices = (mesh.vertices.len() / VERTEX_FLOATS) as u16;
            assert!(mesh.indices.iter().all(|index| *index < vertices));
        }
    }

    #[test]
    fn seni_2_player_colour_covers_at_least_15_percent() {
        for model in [Model::Infantry, Model::Cavalry] {
            let mesh = model.mesh();
            let vertex = |index: u16| &mesh.vertices[usize::from(index) * VERTEX_FLOATS..][..VERTEX_FLOATS];
            let (mut team, mut total) = (0.0, 0.0);
            for triangle in mesh.indices.chunks(3) {
                let [a, b, c] = [vertex(triangle[0]), vertex(triangle[1]), vertex(triangle[2])];
                let side = |p: &[f32], q: &[f32]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
                let (u, v) = (side(b, a), side(c, a));
                let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let area = cross.iter().map(|value| value * value).sum::<f32>().sqrt();
                total += area;
                team += area * a[10];
            }
            assert!(team / total >= 0.15, "{model:?}: {:.0}%", 100.0 * team / total);
        }
    }
}
