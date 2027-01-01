//! Satu lajur gerak: petak mana yang bisa dilewati, seberapa lambat, dan daerah mana yang terhubung.
//!
//! Darat, kapal kecil, dan kapal besar memakai kode pencarian jalur yang sama; yang berbeda hanya
//! lajurnya.

use kala_data::{TILE, Travel};
use serde::{Deserialize, Serialize};

/// Petak yang tidak termasuk daerah mana pun.
pub(crate) const NO_REGION: u16 = 0;

/// Jalan yang dilalui satu unit: cara geraknya, dan nomor lajur peta yang dipakainya. Hampir semua unit
/// memakai lajur dasar cara geraknya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    pub(crate) travel: Travel,
    pub(crate) lane: u8,
}

impl From<Travel> for Way {
    fn from(travel: Travel) -> Self {
        Self { travel, lane: travel as u8 }
    }
}

/// Lajur kapal yang berbeda dari lajur dasarnya karena aturan khusus bangsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Detour {
    pub base: Travel,
    /// Boleh diseret lewat daratan sempit (`Portage`).
    pub hauls: bool,
    /// Pemilik rantai yang menutup jalannya, satu bit masing-masing (`RiverChain`).
    pub chains: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lane {
    size: u16,
    /// Biaya satu langkah lurus di petak ini, atau 0 kalau terhalang.
    slowness: Vec<u8>,
    /// Daerah yang saling terhubung kalau bangunan tidak dihitung, atau [`NO_REGION`].
    region: Vec<u16>,
    /// Jumlah petak tiap daerah.
    areas: Vec<u32>,
    version: u32,
    changes: Vec<(u32, u32)>,
}

impl Lane {
    pub(crate) fn new(size: u16, slowness: u8) -> Self {
        let cells = usize::from(size) * usize::from(size);
        Self {
            size,
            slowness: vec![slowness; cells],
            region: vec![NO_REGION; cells],
            areas: vec![0],
            version: 0,
            changes: Vec::new(),
        }
    }

    /// Lajur baru yang isinya sudah lengkap.
    pub(crate) fn of(size: u16, slowness: Vec<u8>) -> Self {
        Self { slowness, ..Self::new(size, 0) }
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

    pub(crate) fn set_slowness(&mut self, cell: u32, slowness: u8) {
        if self.slowness[cell as usize] != slowness {
            self.slowness[cell as usize] = slowness;
            self.version += 1;
            self.changes.push((self.version, cell));
        }
    }

    /// Menomori ulang daerah. `passable` menjawab untuk medan saja, tanpa bangunan.
    pub(crate) fn number_regions(&mut self, passable: impl Fn(u32) -> bool) {
        self.region.fill(NO_REGION);
        self.areas.clear();
        self.areas.push(0);
        let mut open = Vec::new();
        for first in 0..self.cells() as u32 {
            if self.region[first as usize] != NO_REGION || !passable(first) {
                continue;
            }
            let number = self.areas.len().min(usize::from(u16::MAX)) as u16;
            let mut area = 0;
            self.region[first as usize] = number;
            open.push(first);
            while let Some(cell) = open.pop() {
                area += 1;
                let (x, y) = self.cell_xy(cell);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let next = self.cell(x + dx, y + dy);
                    if let Some(next) = next.filter(|next| self.region[*next as usize] == NO_REGION && passable(*next))
                    {
                        self.region[next as usize] = number;
                        open.push(next);
                    }
                }
            }
            self.areas.push(area);
        }
    }

    pub(crate) fn region(&self, cell: u32) -> u16 {
        self.region[cell as usize]
    }

    /// Jumlah petak di daerah ini.
    pub(crate) fn area(&self, region: u16) -> u32 {
        self.areas.get(usize::from(region)).copied().unwrap_or(0)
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
        self.nearest_where(cell, |_| true)
    }

    /// Petak bebas terdekat di daerah ini, atau di mana saja kalau tanpa daerah.
    pub(crate) fn nearest_in(&self, region: u16, cell: u32) -> Option<u32> {
        self.nearest_where(cell, |other| region == NO_REGION || self.region(other) == region)
    }

    fn nearest_where(&self, cell: u32, fits: impl Fn(u32) -> bool) -> Option<u32> {
        let good = |other: u32| self.is_free(other) && fits(other);
        if good(cell) {
            return Some(cell);
        }
        let (x, y) = self.cell_xy(cell);
        (0..self.cells() as u32).filter(|other| good(*other)).min_by_key(|other| {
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
}
