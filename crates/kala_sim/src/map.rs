//! Peta: medan, deposit, dan petak yang ditempati bangunan.

use crate::Pcg32;
use crate::flow::{STRAIGHT, Scan};
use crate::hash::Hasher;
use kala_data::{Deposit, GameData, TILE, Terrain};

/// Tanpa bangunan.
pub(crate) const NO_BUILDING: u32 = u32::MAX;

/// Peta persegi. Setiap petak punya medan, dan mungkin deposit atau bangunan.
#[derive(Debug, Clone)]
pub struct Map {
    size: u16,
    terrain: Vec<Terrain>,
    deposit: Vec<Option<Deposit>>,
    amount: Vec<u16>,
    /// ID bangunan yang berdiri di petak ini, termasuk lahan yang bisa dilewati.
    building: Vec<u32>,
    solid: Vec<bool>,
    /// Biaya satu langkah lurus di petak ini, atau 0 kalau terhalang.
    slowness: Vec<u8>,
    terrain_slowness: [u8; Terrain::ALL.len()],
    deposit_blocks: [bool; Deposit::ALL.len()],
    version: u32,
    changes: Vec<(u32, u32)>,
}

impl Map {
    /// Padang rumput tanpa rintangan, tanpa pengaruh medan.
    #[must_use]
    pub fn open(size: u16) -> Self {
        let cells = usize::from(size) * usize::from(size);
        Self {
            size,
            terrain: vec![Terrain::Grass; cells],
            deposit: vec![None; cells],
            amount: vec![0; cells],
            building: vec![NO_BUILDING; cells],
            solid: vec![false; cells],
            slowness: vec![STRAIGHT as u8; cells],
            terrain_slowness: [STRAIGHT as u8; Terrain::ALL.len()],
            deposit_blocks: [false; Deposit::ALL.len()],
            version: 0,
            changes: Vec::new(),
        }
    }

    /// Padang rumput yang mengikuti data medan dan deposit.
    #[must_use]
    pub fn grassland(data: &GameData, size: u16) -> Self {
        let mut map = Self::open(size);
        for terrain in &data.terrain {
            let slowness =
                if terrain.speed == 0 { 0 } else { (STRAIGHT as i32 * 100 + terrain.speed / 2) / terrain.speed };
            map.terrain_slowness[terrain.kind as usize] = slowness as u8;
        }
        for deposit in &data.deposits {
            map.deposit_blocks[deposit.kind as usize] = deposit.blocks;
        }
        map
    }

    /// Menyebar gugusan rintangan untuk lapangan ukur. Bagian tengah dibiarkan kosong untuk tempat
    /// unit muncul, dan kantong yang terkurung ditutup.
    #[must_use]
    pub fn scattered(size: u16, rng: &mut Pcg32) -> Self {
        let mut map = Self::open(size);
        let side = i32::from(size);
        let clear = side / 9;
        for _ in 0..(side * side / 260) {
            let x = rng.below(u32::from(size)).cast_signed();
            let y = rng.below(u32::from(size)).cast_signed();
            let radius = 1 + rng.below(3).cast_signed();
            for cy in (y - radius).max(0)..=(y + radius).min(side - 1) {
                for cx in (x - radius).max(0)..=(x + radius).min(side - 1) {
                    let (dx, dy) = (cx - side / 2, cy - side / 2);
                    let outside_clearing = dx * dx + dy * dy > clear * clear;
                    let inside_blob = (cx - x).pow(2) + (cy - y).pow(2) <= radius * radius;
                    if outside_clearing && inside_blob && rng.below(8) != 0 {
                        map.block(cx as u16, cy as u16);
                    }
                }
            }
        }
        map.close_pockets(map.center_cell());
        map
    }

    /// Menutup semua petak yang tidak terhubung dengan `from`.
    pub(crate) fn close_pockets(&mut self, from: u32) {
        let mut reachable = vec![false; self.cells()];
        Scan::default().run(self, from, |cell| {
            reachable[cell as usize] = true;
            true
        });
        for (cell, reachable) in reachable.into_iter().enumerate() {
            if !reachable && self.slowness[cell] != 0 {
                self.solid[cell] = true;
                self.settle(cell as u32);
            }
        }
    }

    #[must_use]
    pub const fn size(&self) -> u16 {
        self.size
    }

    #[must_use]
    pub const fn cells(&self) -> usize {
        self.size as usize * self.size as usize
    }

    #[must_use]
    pub const fn version(&self) -> u32 {
        self.version
    }

    /// Petak yang jalurnya berubah setelah versi ini.
    pub(crate) fn changes_since(&self, version: u32) -> impl Iterator<Item = u32> + '_ {
        let start = self.changes.partition_point(|(at, _)| *at <= version);
        self.changes[start..].iter().map(|(_, cell)| *cell)
    }

    #[must_use]
    pub fn terrain(&self) -> &[Terrain] {
        &self.terrain
    }

    #[must_use]
    pub fn terrain_at(&self, cell: u32) -> Terrain {
        self.terrain[cell as usize]
    }

    #[must_use]
    pub fn deposit_at(&self, cell: u32) -> Option<(Deposit, u16)> {
        self.deposit[cell as usize].map(|deposit| (deposit, self.amount[cell as usize]))
    }

    pub(crate) fn building_at(&self, cell: u32) -> Option<u32> {
        let id = self.building[cell as usize];
        (id != NO_BUILDING).then_some(id)
    }

    /// Satu byte per petak: 0 bebas, 1 terhalang.
    #[must_use]
    pub fn blocked(&self) -> Vec<u8> {
        self.slowness.iter().map(|slowness| u8::from(*slowness == 0)).collect()
    }

    #[must_use]
    pub fn is_free_at(&self, x: i32, y: i32) -> bool {
        self.cell_at(x, y).is_some_and(|cell| self.is_free(cell))
    }

    /// Rintangan tetap, dipakai lapangan ukur dan test.
    pub fn block(&mut self, x: u16, y: u16) {
        let cell = u32::from(y) * u32::from(self.size) + u32::from(x);
        self.solid[cell as usize] = true;
        self.settle(cell);
    }

    pub fn set_terrain(&mut self, cell: u32, terrain: Terrain) {
        self.terrain[cell as usize] = terrain;
        self.settle(cell);
    }

    pub fn set_deposit(&mut self, cell: u32, deposit: Option<Deposit>, amount: u16) {
        self.deposit[cell as usize] = deposit;
        self.amount[cell as usize] = amount;
        self.settle(cell);
    }

    pub(crate) fn set_amount(&mut self, cell: u32, amount: u16) {
        self.amount[cell as usize] = amount;
    }

    pub(crate) fn set_building(&mut self, cell: u32, id: u32, solid: bool) {
        self.building[cell as usize] = id;
        self.solid[cell as usize] = solid;
        self.settle(cell);
    }

    /// Menghitung ulang apakah petak ini bisa dilewati.
    fn settle(&mut self, cell: u32) {
        let index = cell as usize;
        let rock = self.deposit[index].is_some_and(|deposit| self.deposit_blocks[deposit as usize]);
        let slowness = if self.solid[index] || rock { 0 } else { self.terrain_slowness[self.terrain[index] as usize] };
        if self.slowness[index] != slowness {
            self.slowness[index] = slowness;
            self.version += 1;
            self.changes.push((self.version, cell));
        }
    }

    pub(crate) fn is_free(&self, cell: u32) -> bool {
        self.slowness[cell as usize] != 0
    }

    /// Petak di dalam peta dan bisa dilewati.
    pub(crate) fn is_open(&self, x: i32, y: i32) -> bool {
        let size = i32::from(self.size);
        (0..size).contains(&x) && (0..size).contains(&y) && self.slowness[(y * size + x) as usize] != 0
    }

    pub(crate) fn slowness(&self, cell: u32) -> u32 {
        self.slowness[cell as usize].into()
    }

    #[must_use]
    pub fn center_cell(&self) -> u32 {
        let half = u32::from(self.size) / 2;
        half * u32::from(self.size) + half
    }

    /// Nomor petak untuk satu posisi, atau `None` kalau di luar peta.
    #[must_use]
    pub fn cell_at(&self, x: i32, y: i32) -> Option<u32> {
        let limit = i32::from(self.size) * TILE;
        let inside = (0..limit).contains(&x) && (0..limit).contains(&y);
        inside.then(|| (y / TILE * i32::from(self.size) + x / TILE).cast_unsigned())
    }

    /// Nomor petak kolom `x` baris `y`, atau `None` kalau di luar peta.
    #[must_use]
    pub fn cell(&self, x: i32, y: i32) -> Option<u32> {
        let size = i32::from(self.size);
        ((0..size).contains(&x) && (0..size).contains(&y)).then(|| (y * size + x).cast_unsigned())
    }

    #[must_use]
    pub fn cell_xy(&self, cell: u32) -> (i32, i32) {
        let size = u32::from(self.size);
        ((cell % size).cast_signed(), (cell / size).cast_signed())
    }

    #[must_use]
    pub fn cell_center(&self, cell: u32) -> (i32, i32) {
        let (x, y) = self.cell_xy(cell);
        (x * TILE + TILE / 2, y * TILE + TILE / 2)
    }

    /// Petak dalam jarak `radius` dari petak `(x, y)`, baris demi baris.
    pub(crate) fn disc(&self, (x, y): (i32, i32), radius: i32) -> impl Iterator<Item = u32> + '_ {
        (y - radius..=y + radius).flat_map(move |cy| {
            let half = (radius * radius - (cy - y).pow(2)).unsigned_abs().isqrt() as i32;
            (x - half..=x + half).filter_map(move |cx| self.cell(cx, cy))
        })
    }

    /// Petak bebas terdekat. Kalau jaraknya sama, nomor petak terkecil yang dipilih.
    pub(crate) fn nearest_free(&self, cell: u32) -> Option<u32> {
        if self.is_free(cell) {
            return Some(cell);
        }
        let (x, y) = self.cell_xy(cell);
        (0..self.cells() as u32).filter(|other| self.is_free(*other)).min_by_key(|other| {
            let (ox, oy) = self.cell_xy(*other);
            ((ox - x).pow(2) + (oy - y).pow(2), *other)
        })
    }

    /// Semua petak di dalam kotak yang dibatasi dua petak ini bebas.
    pub(crate) fn box_is_free(&self, a: u32, b: u32) -> bool {
        let ((ax, ay), (bx, by)) = (self.cell_xy(a), self.cell_xy(b));
        (ay.min(by)..=ay.max(by)).all(|y| (ax.min(bx)..=ax.max(bx)).all(|x| self.is_open(x, y)))
    }

    /// Garis lurus antara dua posisi tidak menyentuh rintangan.
    pub(crate) fn line_is_free(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let (dx, dy) = (i64::from(to.0 - from.0), i64::from(to.1 - from.1));
        let steps = dx.abs().max(dy.abs()) / i64::from(TILE / 2) + 1;
        (1..=steps).all(|i| self.is_free_at(from.0 + (dx * i / steps) as i32, from.1 + (dy * i / steps) as i32))
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for cell in 0..self.cells() {
            let deposit = self.deposit[cell].map_or(0, |deposit| deposit as u32 + 1);
            hasher.word(
                u32::from(self.amount[cell])
                    | (deposit << 16)
                    | ((self.terrain[cell] as u32) << 20)
                    | (u32::from(self.slowness[cell]) << 24),
            );
        }
    }
}
