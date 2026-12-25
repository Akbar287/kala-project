//! Medan, benda yang diam di atasnya, dan peta mini.

use crate::look::Props;
use crate::scene::{Mode, Placed};
use crate::{Bounds, Looks};
use kala_data::{Deposit, Terrain};

/// Warna sRGB tiap medan, urut seperti [`Terrain::ALL`]. Byte tertinggi 1 berarti air.
const COLOURS: [u32; 10] = [
    0x0069_8a43, // Grass
    0x008c_9c55, // Riverbank
    0x004e_6d38, // Forest
    0x0059_6844, // Swamp
    0x00c6_ab6b, // Desert
    0x00d5_dee3, // Snow
    0x0067_a24a, // Oasis
    0x0085_7d71, // Mountain
    0x014d_9db6, // Shallow
    0x012a_6a94, // Deep
];
/// Benda diam disusun untuk daerah sebesar ini di luar layar, supaya tidak disusun tiap frame.
const PADDING: f32 = 10.0;
/// Kecerahan kabut: belum terlihat, pernah terlihat, terlihat, dan terlihat dari dekat.
const FOG: [u8; 4] = [0, 120, 255, 255];

/// Keadaan peta yang dikenal tampilan.
#[derive(Debug, Clone)]
pub struct Ground {
    size: u16,
    terrain: Vec<u8>,
    /// 0 kosong, selain itu nomor deposit ditambah satu.
    deposits: Vec<u8>,
    props: Props,
    /// Daerah yang benda diamnya sudah disusun.
    covered: Option<Bounds>,
    fog: Vec<u8>,
    /// Pemilik wilayah tiap petak ditambah satu, atau 0.
    owners: Vec<u8>,
    /// Titik di sepanjang batas wilayah, beserta pemiliknya. Disusun ulang hanya saat batasnya berubah.
    borders: Vec<([f32; 2], u8)>,
}

impl Ground {
    #[must_use]
    pub fn new(looks: &Looks, size: u16, terrain: &[u8], deposits: &[u8]) -> Self {
        let cells = usize::from(size) * usize::from(size);
        let filled = |bytes: &[u8]| (0..cells).map(|cell| bytes.get(cell).copied().unwrap_or(0)).collect();
        Self {
            size,
            terrain: filled(terrain),
            deposits: filled(deposits),
            props: looks.props,
            covered: None,
            fog: vec![255; cells],
            owners: vec![0; cells],
            borders: Vec::new(),
        }
    }

    #[must_use]
    pub const fn size(&self) -> u16 {
        self.size
    }

    /// Kecerahan tiap petak, untuk tekstur kabut.
    #[must_use]
    pub fn fog(&self) -> &[u8] {
        &self.fog
    }

    /// Mendekatkan kabut yang tampil ke kabut terakhir dari simulasi. `true` kalau ada yang berubah.
    pub fn clear_fog(&mut self, levels: &[u8], elapsed: f32) -> bool {
        let step = (elapsed * 700.0).clamp(1.0, 255.0) as u8;
        let mut changed = false;
        for (shown, level) in self.fog.iter_mut().zip(levels) {
            let target = FOG[usize::from(*level & 0x0f).min(3)];
            if *shown != target {
                changed = true;
                let away = shown.abs_diff(target).min(step);
                *shown = if *shown < target { *shown + away } else { *shown - away };
            }
        }
        changed
    }

    /// Langsung memakai kabut simulasi, untuk snapshot pertama.
    pub fn set_fog(&mut self, levels: &[u8]) {
        self.fog.iter_mut().zip(levels).for_each(|(shown, level)| *shown = FOG[usize::from(*level & 0x0f).min(3)]);
    }

    /// Memperbarui batas wilayah dari empat bit atas kabut (`EKO-16`).
    pub fn set_borders(&mut self, levels: &[u8]) {
        if self.owners.iter().zip(levels).all(|(owner, level)| *owner == level >> 4) {
            return;
        }
        self.owners.iter_mut().zip(levels).for_each(|(owner, level)| *owner = level >> 4);
        self.borders.clear();
        let size = usize::from(self.size);
        for (cell, owner) in self.owners.iter().enumerate().filter(|(_, owner)| **owner > 0) {
            let (x, y) = (cell % size, cell / size);
            // Hanya ke tetangga yang sudah dikenal, supaya tepi kabut tidak tampak seperti batas.
            let differs = |inside: bool, other: usize| {
                inside && self.owners[other] != *owner && levels.get(other).is_some_and(|level| level & 0x0f > 0)
            };
            let sides = [
                (differs(x > 0, cell.wrapping_sub(1)), [0.12, 0.5]),
                (differs(x + 1 < size, cell + 1), [0.88, 0.5]),
                (differs(y > 0, cell.wrapping_sub(size)), [0.5, 0.12]),
                (differs(y + 1 < size, cell + size), [0.5, 0.88]),
            ];
            let points = sides.iter().filter(|(edge, _)| *edge);
            let (count, sum) = points.fold((0.0, [0.0; 2]), |(count, sum): (f32, [f32; 2]), (_, at)| {
                (count + 1.0, [sum[0] + at[0], sum[1] + at[1]])
            });
            // Satu titik per petak tepi. Di sudut letaknya di tengah, jadi garisnya miring dengan halus.
            if count > 0.0 {
                self.borders.push(([x as f32 + sum[0] / count, y as f32 + sum[1] / count], owner - 1));
            }
        }
    }

    pub(crate) fn borders(&self) -> &[([f32; 2], u8)] {
        &self.borders
    }

    /// Deposit di petak ini habis.
    pub fn exhaust(&mut self, cell: u32) {
        if let Some(deposit) = self.deposits.get_mut(cell as usize) {
            *deposit = 0;
            self.covered = None;
        }
    }

    /// Warna medan per petak, sRGB. Alfa menandai air.
    #[must_use]
    pub fn texture(&self) -> Vec<u8> {
        self.terrain.iter().flat_map(|kind| Self::colour(*kind)).collect()
    }

    fn colour(kind: u8) -> [u8; 4] {
        let colour = COLOURS[usize::from(kind).min(COLOURS.len() - 1)];
        [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8, if colour >> 24 == 1 { 255 } else { 0 }]
    }

    /// Menyusun ulang pohon, bijih, hewan, dan batu di sekitar layar kalau perlu.
    pub(crate) fn arrange(&mut self, visible: &Bounds, lists: &mut [Vec<f32>]) -> bool {
        if self.covered.is_some_and(|covered| covered.covers(visible)) {
            return false;
        }
        let covered =
            Bounds { min: visible.min.map(|value| value - PADDING), max: visible.max.map(|value| value + PADDING) };
        self.covered = Some(covered);
        let Props { trees, palm, metal, gold, oil, game, rock, fish, .. } = self.props;
        for model in trees.into_iter().chain([palm, metal, gold, oil, game, rock, fish]) {
            lists[model].clear();
        }
        let range = |axis: usize| {
            let limit = usize::from(self.size);
            (covered.min[axis].max(0.0) as usize).min(limit)..(covered.max[axis].max(0.0) as usize + 1).min(limit)
        };
        for y in range(1) {
            for x in range(0) {
                let cell = y * usize::from(self.size) + x;
                // Cukup acak untuk hiasan, dan selalu sama untuk petak yang sama.
                let noise = |salt: u32| {
                    let mixed = (cell as u32 ^ salt).wrapping_mul(0x9e37_79b1);
                    ((mixed ^ (mixed >> 15)).wrapping_mul(0x85eb_ca77) >> 16) as f32 / 65_536.0
                };
                let terrain = Terrain::ALL.get(usize::from(self.terrain[cell])).copied();
                let deposit = self.deposits[cell].checked_sub(1).and_then(|index| Deposit::ALL.get(usize::from(index)));
                let (model, scale) = match (deposit, terrain) {
                    (Some(Deposit::Metal), _) => (metal, 1.0),
                    (Some(Deposit::Gold), _) => (gold, 1.0),
                    (Some(Deposit::Oil), _) => (oil, 1.0),
                    (Some(Deposit::Game), _) => (game, 1.0),
                    (Some(Deposit::Fish), _) => (fish, 0.8 + noise(5) * 0.35),
                    (Some(Deposit::Forest), Some(Terrain::Desert | Terrain::Oasis)) => (palm, 0.9 + noise(5) * 0.4),
                    (Some(Deposit::Forest), Some(Terrain::Snow)) => (trees[1], 0.85 + noise(5) * 0.4),
                    (Some(Deposit::Forest), _) => (trees[(noise(6) * 3.0) as usize % 3], 0.8 + noise(5) * 0.45),
                    (None, Some(Terrain::Mountain)) if noise(7) > 0.86 => (rock, 0.35 + noise(5) * 0.4),
                    (None, Some(Terrain::Oasis)) if noise(7) > 0.9 => (palm, 0.9 + noise(5) * 0.4),
                    _ => continue,
                };
                let mut placed = Placed::new([x as f32 + 0.3 + noise(1) * 0.4, y as f32 + 0.3 + noise(2) * 0.4]);
                (placed.scale, placed.yaw) = (scale, noise(3) * std::f32::consts::TAU);
                (placed.light, placed.mode) = (0.86 + noise(4) * 0.26, Mode::Fogged);
                placed.write(&mut lists[model]);
            }
        }
        true
    }

    /// Peta mini RGBA, satu piksel per petak. `dots` berisi petak dan warnanya, `tints` warna tiap pemain.
    #[must_use]
    pub fn minimap(&self, tints: &[u32], dots: impl Iterator<Item = (usize, u32)>) -> Vec<u8> {
        // Urut seperti [`Deposit::ALL`].
        const MARKS: [u32; Deposit::ALL.len()] =
            [0x00a9_7a4a, 0x002f_4a26, 0x009f_b4c8, 0x00f0_c23c, 0x0033_2a38, 0x00b4_e6ee];
        let mut pixels = Vec::with_capacity(self.terrain.len() * 4);
        for (cell, kind) in self.terrain.iter().enumerate() {
            let [mut r, mut g, mut b, _] = Self::colour(*kind);
            if let Some(mark) = self.deposits[cell].checked_sub(1).and_then(|index| MARKS.get(usize::from(index))) {
                [r, g, b] = [(mark >> 16) as u8, (mark >> 8) as u8, *mark as u8];
            }
            let fog = u32::from(self.fog[cell]);
            let light = if fog < 120 { fog * 5 / 6 } else { 100 + (fog - 120) * 155 / 135 };
            if let Some(hex) = tints.get(usize::from(self.owners[cell]).wrapping_sub(1)) {
                // Wilayah diwarnai tipis sewarna pemiliknya.
                let mix = |value: u8, shift: u32| ((u32::from(value) * 7 + ((hex >> shift) & 0xff) * 3) / 10) as u8;
                (r, g, b) = (mix(r, 16), mix(g, 8), mix(b, 0));
            }
            pixels.extend([r, g, b].map(|value| (u32::from(value) * light / 255) as u8));
            pixels.push(255);
        }
        for (cell, hex) in dots {
            if let Some(pixel) = pixels.get_mut(cell * 4..cell * 4 + 3) {
                pixel.copy_from_slice(&[(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]);
            }
        }
        pixels
    }
}
