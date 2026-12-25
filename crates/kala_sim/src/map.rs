use crate::Pcg32;
use crate::flow::Scan;
use kala_data::TILE;

/// Peta persegi. Rintangan di M0 hanya sementara; medan §4.4 menggantikannya di M1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    size: u16,
    blocked: Vec<u8>,
}

impl Map {
    /// Peta tanpa rintangan.
    #[must_use]
    pub fn open(size: u16) -> Self {
        Self { size, blocked: vec![0; usize::from(size) * usize::from(size)] }
    }

    /// Menyebar gugusan rintangan. Bagian tengah dibiarkan kosong untuk tempat unit muncul, dan
    /// kantong yang terkurung ditutup, jadi semua petak bebas selalu saling terhubung.
    #[must_use]
    pub fn generate(size: u16, rng: &mut Pcg32) -> Self {
        let mut map = Self::open(size);
        let side = i32::from(size);
        let clear = side / 6;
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
                        map.blocked[(cy * side + cx) as usize] = 1;
                    }
                }
            }
        }
        let mut reachable = vec![false; map.blocked.len()];
        Scan::default().run(&map, map.center_cell(), &mut [], |cell| {
            reachable[cell as usize] = true;
            true
        });
        for (blocked, reachable) in map.blocked.iter_mut().zip(reachable) {
            *blocked = u8::from(!reachable);
        }
        map
    }

    #[must_use]
    pub const fn size(&self) -> u16 {
        self.size
    }

    /// Satu byte per petak: 0 bebas, 1 terhalang.
    #[must_use]
    pub fn blocked(&self) -> &[u8] {
        &self.blocked
    }

    #[must_use]
    pub fn is_free_at(&self, x: i32, y: i32) -> bool {
        self.cell_at(x, y).is_some_and(|cell| self.is_free(cell))
    }

    pub fn block(&mut self, x: u16, y: u16) {
        let index = usize::from(y) * usize::from(self.size) + usize::from(x);
        self.blocked[index] = 1;
    }

    pub(crate) fn is_free(&self, cell: u32) -> bool {
        self.blocked[cell as usize] == 0
    }

    pub(crate) fn center_cell(&self) -> u32 {
        let half = u32::from(self.size) / 2;
        half * u32::from(self.size) + half
    }

    /// Nomor petak untuk satu posisi, atau `None` kalau di luar peta.
    pub(crate) fn cell_at(&self, x: i32, y: i32) -> Option<u32> {
        let limit = i32::from(self.size) * TILE;
        let inside = (0..limit).contains(&x) && (0..limit).contains(&y);
        inside.then(|| (y / TILE * i32::from(self.size) + x / TILE).cast_unsigned())
    }

    pub(crate) fn cell_xy(&self, cell: u32) -> (i32, i32) {
        let size = u32::from(self.size);
        ((cell % size).cast_signed(), (cell / size).cast_signed())
    }

    pub(crate) fn cell_center(&self, cell: u32) -> (i32, i32) {
        let (x, y) = self.cell_xy(cell);
        (x * TILE + TILE / 2, y * TILE + TILE / 2)
    }

    /// Petak bebas terdekat. Kalau jaraknya sama, nomor petak terkecil yang dipilih.
    pub(crate) fn nearest_free(&self, cell: u32) -> Option<u32> {
        if self.is_free(cell) {
            return Some(cell);
        }
        let (x, y) = self.cell_xy(cell);
        (0..self.blocked.len() as u32).filter(|other| self.is_free(*other)).min_by_key(|other| {
            let (ox, oy) = self.cell_xy(*other);
            ((ox - x).pow(2) + (oy - y).pow(2), *other)
        })
    }

    /// Semua petak di dalam kotak yang dibatasi dua petak ini bebas.
    pub(crate) fn box_is_free(&self, a: u32, b: u32) -> bool {
        let ((ax, ay), (bx, by)) = (self.cell_xy(a), self.cell_xy(b));
        let size = i32::from(self.size);
        (ay.min(by)..=ay.max(by)).all(|y| (ax.min(bx)..=ax.max(bx)).all(|x| self.blocked[(y * size + x) as usize] == 0))
    }
}
