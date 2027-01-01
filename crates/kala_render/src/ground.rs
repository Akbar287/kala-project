//! Medan, benda yang diam di atasnya, dan peta mini.

use crate::look::Props;
use crate::scene::{Mode, Placed};
use crate::{Bounds, Looks};
use kala_data::{Deposit, FOG_LEVEL, FOG_ROAD, Terrain};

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
/// Lantai hutan di peta gurun dan bersalju.
const DRY_FOREST: u32 = 0x008f_8a4c;
const COLD_FOREST: u32 = 0x00a3_b3ab;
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
    /// Medan dasar yang paling luas: rumput, gurun, atau salju. Menentukan jenis pohonnya.
    climate: Terrain,
    /// Petak di bawah bangunan, tanpa hiasan, dan sidik daftar bangunan yang menghasilkannya.
    occupied: Vec<bool>,
    occupants: u64,
    props: Props,
    /// Daerah yang benda diamnya sudah disusun.
    covered: Option<Bounds>,
    /// Medannya berubah sejak terakhir dikirim ke GPU.
    reshaped: bool,
    fog: Vec<u8>,
    /// Kabutnya diganti sekaligus, jadi harus dikirim lagi ke GPU.
    fog_replaced: bool,
    /// Pemilik wilayah tiap petak ditambah satu, atau 0.
    owners: Vec<u8>,
    /// Petak berjalan yang pernah terlihat (`AutoRoads`).
    roads: Vec<bool>,
    /// Titik di sepanjang batas wilayah, beserta pemiliknya. Disusun ulang hanya saat batasnya berubah.
    borders: Vec<([f32; 2], u8)>,
}

impl Ground {
    #[must_use]
    pub fn new(looks: &Looks, size: u16, terrain: &[u8], deposits: &[u8]) -> Self {
        let cells = usize::from(size) * usize::from(size);
        let filled = |bytes: &[u8]| (0..cells).map(|cell| bytes.get(cell).copied().unwrap_or(0)).collect();
        let area = |wanted: &Terrain| terrain.iter().filter(|kind| **kind == *wanted as u8).count();
        // Rumput menang kalau sama luasnya, misalnya di lapangan ukur.
        let climate = [Terrain::Desert, Terrain::Snow, Terrain::Grass].into_iter().max_by_key(area);
        Self {
            size,
            climate: climate.unwrap_or(Terrain::Grass),
            terrain: filled(terrain),
            deposits: filled(deposits),
            occupied: vec![false; cells],
            occupants: 0,
            props: looks.props,
            covered: None,
            reshaped: false,
            fog: vec![255; cells],
            fog_replaced: false,
            owners: vec![0; cells],
            roads: vec![false; cells],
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
        let mut changed = std::mem::take(&mut self.fog_replaced);
        for (shown, level) in self.fog.iter_mut().zip(levels) {
            let target = FOG[usize::from(*level & FOG_LEVEL).min(3)];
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
        self.fog_replaced = true;
        self.fog.iter_mut().zip(levels).for_each(|(shown, level)| *shown = FOG[usize::from(*level & FOG_LEVEL).min(3)]);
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
                inside && self.owners[other] != *owner && levels.get(other).is_some_and(|level| level & FOG_LEVEL > 0)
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

    /// Memperbarui jalan. Petak yang tidak sedang terlihat tetap seperti terakhir dikenal.
    pub fn set_roads(&mut self, levels: &[u8]) {
        for (road, level) in self.roads.iter_mut().zip(levels) {
            let now = level & FOG_ROAD != 0;
            if *road != now && (now || level & FOG_LEVEL >= 2) {
                *road = now;
                self.covered = None;
            }
        }
    }

    pub(crate) fn borders(&self) -> &[([f32; 2], u8)] {
        &self.borders
    }

    /// Menyembunyikan hiasan di bawah bangunan: sudut kiri atas dan sisinya, dalam petak.
    pub(crate) fn occupy(&mut self, sites: impl Iterator<Item = (u16, u16, u16)> + Clone) {
        let mix = |sum: u64, (x, y, size): (u16, u16, u16)| {
            let site = u64::from(x) << 32 | u64::from(y) << 16 | u64::from(size);
            (sum ^ site).wrapping_mul(0x0000_0100_0000_01b3)
        };
        let occupants = sites.clone().fold(1, mix);
        if occupants == self.occupants {
            return;
        }
        self.occupants = occupants;
        self.covered = None;
        self.occupied.fill(false);
        let side = usize::from(self.size);
        for (x, y, size) in sites {
            for row in usize::from(y)..usize::from(y + size).min(side) {
                let left = usize::from(x).min(side);
                self.occupied[row * side + left..row * side + (left + usize::from(size)).min(side)].fill(true);
            }
        }
    }

    /// Deposit di petak ini habis.
    pub fn exhaust(&mut self, cell: u32) {
        if let Some(deposit) = self.deposits.get_mut(cell as usize) {
            *deposit = 0;
            self.covered = None;
        }
    }

    /// Medan petak ini berubah, misalnya air yang dikeringkan. Hutan yang habis ditebang tetap digambar
    /// sebagai lantai hutan.
    pub fn reshape(&mut self, cell: u32, terrain: u8) {
        let Some(shown) = self.terrain.get_mut(cell as usize) else { return };
        let felled = *shown == Terrain::Forest as u8 && terrain == Terrain::Grass as u8;
        if *shown != terrain && !felled {
            *shown = terrain;
            (self.reshaped, self.covered) = (true, None);
        }
    }

    /// Benar sekali saja setelah medannya berubah, supaya dikirim lagi ke GPU.
    pub(crate) fn take_reshaped(&mut self) -> bool {
        std::mem::take(&mut self.reshaped)
    }

    /// Memakai medan dan deposit yang baru, setelah ada tick yang tidak digambar.
    pub fn restore(&mut self, terrain: &[u8], deposits: &[u8]) {
        (0..).zip(terrain).for_each(|(cell, kind)| self.reshape(cell, *kind));
        if self.deposits != deposits && self.deposits.len() == deposits.len() {
            self.deposits.copy_from_slice(deposits);
            self.covered = None;
        }
    }

    /// Melupakan jalan yang pernah terlihat, saat melihat dari kursi lain (`TEK-18`).
    pub(crate) fn forget(&mut self) {
        self.roads.fill(false);
        self.covered = None;
    }

    #[cfg(test)]
    pub(crate) fn has_road(&self, cell: usize) -> bool {
        self.roads[cell]
    }

    /// Warna medan per petak, sRGB. Alfa menandai air.
    #[must_use]
    pub fn texture(&self) -> Vec<u8> {
        self.terrain.iter().flat_map(|kind| self.colour(*kind)).collect()
    }

    fn colour(&self, kind: u8) -> [u8; 4] {
        let colour = match (Terrain::ALL.get(usize::from(kind)), self.climate) {
            (Some(Terrain::Forest), Terrain::Desert) => DRY_FOREST,
            (Some(Terrain::Forest), Terrain::Snow) => COLD_FOREST,
            _ => COLOURS[usize::from(kind).min(COLOURS.len() - 1)],
        };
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
        let Props { trees, palm, snowy, metal, gold, oil, game, rock, crag, fish, road, .. } = self.props;
        for model in trees.into_iter().chain([palm, snowy, metal, gold, oil, game, rock, crag, fish, road]) {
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
                if self.roads[cell] && !self.occupied[cell] {
                    // Tepat di tengah petak dan diputar kelipatan seperempat, supaya sambungannya rapat.
                    let mut slab = Placed::new([x as f32 + 0.5, y as f32 + 0.5]);
                    slab.yaw = (noise(8) * 4.0).floor() * std::f32::consts::FRAC_PI_2;
                    slab.mode = Mode::Fogged;
                    slab.write(&mut lists[road]);
                }
                let terrain = Terrain::ALL.get(usize::from(self.terrain[cell])).copied();
                let deposit = self.deposits[cell].checked_sub(1).and_then(|index| Deposit::ALL.get(usize::from(index)));
                let (model, scale) = match (deposit, terrain) {
                    (Some(Deposit::Metal), _) => (metal, 1.0),
                    (Some(Deposit::Gold), _) => (gold, 1.0),
                    (Some(Deposit::Oil), _) => (oil, 1.0),
                    (Some(Deposit::Game), _) => (game, 1.0),
                    (Some(Deposit::Fish), _) => (fish, 0.8 + noise(5) * 0.35),
                    (Some(Deposit::Forest), _) if self.climate == Terrain::Desert => (palm, 0.9 + noise(5) * 0.4),
                    (Some(Deposit::Forest), _) if self.climate == Terrain::Snow => (snowy, 0.85 + noise(5) * 0.4),
                    (Some(Deposit::Forest), _) => (trees[(noise(6) * 3.0) as usize % 3], 0.8 + noise(5) * 0.45),
                    (None, _) if self.occupied[cell] => continue,
                    (None, Some(Terrain::Mountain)) if noise(7) > 0.84 && self.is_ridge(x, y) => {
                        (crag, 0.75 + noise(5) * 0.6)
                    }
                    (None, Some(Terrain::Mountain)) if noise(7) > 0.7 => (rock, 0.3 + noise(5) * 0.45),
                    (None, Some(Terrain::Oasis)) if noise(7) > 0.65 && self.is_shore(x, y) => {
                        (palm, 0.8 + noise(5) * 0.4)
                    }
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

    fn near(&self, x: usize, y: usize) -> impl Iterator<Item = u8> + '_ {
        let side = usize::from(self.size);
        let around = [(x + 2, y), (x.wrapping_sub(2), y), (x, y + 2), (x, y.wrapping_sub(2))];
        // Di luar peta dianggap sama dengan petak ini.
        let own = self.terrain[y * side + x];
        around.into_iter().map(move |(x, y)| if x < side && y < side { self.terrain[y * side + x] } else { own })
    }

    /// Petak di tepi kolam.
    fn is_shore(&self, x: usize, y: usize) -> bool {
        self.near(x, y).any(|kind| kind == Terrain::Shallow as u8)
    }

    /// Petak di tengah pegunungan, jauh dari kakinya.
    fn is_ridge(&self, x: usize, y: usize) -> bool {
        self.near(x, y).all(|kind| kind == Terrain::Mountain as u8)
    }

    /// Peta mini RGBA, satu piksel per petak. `dots` berisi petak dan warnanya, `tints` warna tiap pemain.
    #[must_use]
    pub fn minimap(&self, tints: &[u32], dots: impl Iterator<Item = (usize, u32)>) -> Vec<u8> {
        // Urut seperti [`Deposit::ALL`].
        const MARKS: [u32; Deposit::ALL.len()] =
            [0x00a9_7a4a, 0x002f_4a26, 0x009f_b4c8, 0x00f0_c23c, 0x0033_2a38, 0x00b4_e6ee];
        let mut pixels = Vec::with_capacity(self.terrain.len() * 4);
        for (cell, kind) in self.terrain.iter().enumerate() {
            let [mut r, mut g, mut b, _] = self.colour(*kind);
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
            if self.roads[cell] {
                [r, g, b] = [0xd2, 0xc6, 0xa8];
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
