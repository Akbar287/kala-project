//! Kisi 2×2 petak untuk mencari unit di sekitar dan saling menghindar (`TEK-10`).

use crate::tables::Kind;
use crate::units::{NO_GOAL, Units};
use kala_data::{TILE, Travel};

const CELL: i32 = 2 * TILE;
const MAX_NEIGHBOURS: u32 = 8;

/// Panjang vektor, dibulatkan ke bawah.
pub(crate) fn length(dx: i32, dy: i32) -> i32 {
    let (dx, dy) = (i64::from(dx), i64::from(dy));
    (dx * dx + dy * dy).unsigned_abs().isqrt() as i32
}

/// Mengubah panjang vektor menjadi `target`.
pub(crate) fn resize((dx, dy): (i32, i32), length: i32, target: i32) -> (i32, i32) {
    let scale = |value: i32| (i64::from(value) * i64::from(target) / i64::from(length.max(1))) as i32;
    (scale(dx), scale(dy))
}

/// Darat, laut, dan udara tidak saling mendorong.
const fn level(travel: Travel) -> u8 {
    match travel {
        Travel::Land => 0,
        Travel::Boat | Travel::Ship => 1,
        Travel::Air => 2,
    }
}

/// Daftar unit per kotak kisi, disusun ulang tiap tick tanpa alokasi baru.
#[derive(Debug, Clone, Default)]
pub(crate) struct Grid {
    width: i32,
    starts: Vec<u32>,
    rows: Vec<u32>,
}

impl Grid {
    pub fn rebuild(&mut self, units: &Units, map_size: u16) {
        self.width = (i32::from(map_size) * TILE + CELL - 1) / CELL;
        let cells = (self.width * self.width) as usize;
        self.starts.clear();
        self.starts.resize(cells + 1, 0);
        for row in units.rows_out() {
            let cell = self.cell(units, row);
            self.starts[cell + 1] += 1;
        }
        for cell in 0..cells {
            self.starts[cell + 1] += self.starts[cell];
        }
        self.rows.clear();
        self.rows.resize(self.starts[cells] as usize, 0);
        // Mengisi dari belakang membuat tiap kotak terurut menurut ID (`TEK-4`).
        for row in (0..units.len()).rev().filter(|row| units.is_out(*row)) {
            let cell = self.cell(units, row);
            let end = &mut self.starts[cell + 1];
            *end -= 1;
            self.rows[*end as usize] = row as u32;
        }
        // Setelah diisi, `starts[c + 1]` menunjuk awal kotak `c`. Geser satu supaya kembali normal.
        self.starts.copy_within(1.., 0);
        self.starts[cells] = self.rows.len() as u32;
    }

    fn cell(&self, units: &Units, row: usize) -> usize {
        (units.y[row] / CELL * self.width + units.x[row] / CELL) as usize
    }

    fn members(&self, gx: i32, gy: i32) -> &[u32] {
        if !(0..self.width).contains(&gx) || !(0..self.width).contains(&gy) {
            return &[];
        }
        let cell = (gy * self.width + gx) as usize;
        &self.rows[self.starts[cell] as usize..self.starts[cell + 1] as usize]
    }

    /// Mengunjungi unit di sekitar satu titik, cincin demi cincin dari dalam ke luar.
    ///
    /// `visit` dipanggil untuk setiap unit. Setelah satu cincin selesai, `enough` menerima jarak yang
    /// sudah pasti tercakup dan mengembalikan `true` untuk berhenti.
    pub fn around(
        &self,
        (x, y): (i32, i32),
        radius: i32,
        mut visit: impl FnMut(usize),
        mut enough: impl FnMut(i32) -> bool,
    ) {
        let (cx, cy) = (x / CELL, y / CELL);
        let inner = (x % CELL).min(CELL - 1 - x % CELL).min(y % CELL).min(CELL - 1 - y % CELL);
        for ring in 0..=(radius + CELL - 1) / CELL {
            for gy in cy - ring..=cy + ring {
                let edge = (gy - cy).abs() == ring;
                let mut gx = cx - ring;
                while gx <= cx + ring {
                    self.members(gx, gy).iter().for_each(|row| visit(*row as usize));
                    gx += if edge || ring == 0 { 1 } else { 2 * ring };
                }
            }
            if enough(ring * CELL + inner) {
                return;
            }
        }
    }

    /// Dorongan dari unit lain yang badannya bertumpuk dengan unit ini.
    pub fn push(&self, units: &Units, kinds: &[Kind], row: usize) -> (i32, i32) {
        let (x, y) = (units.x[row], units.y[row]);
        let Kind { radius, travel, .. } = kinds[usize::from(units.kind[row])];
        let moving = units.goal[row] != NO_GOAL;
        let (cx, cy) = (x / CELL, y / CELL);
        let mut found = 0;
        let mut push = (0, 0);
        for gy in cy - 1..=cy + 1 {
            for gx in cx - 1..=cx + 1 {
                for &other in self.members(gx, gy) {
                    let other = other as usize;
                    let kind = &kinds[usize::from(units.kind[other])];
                    let reach = radius + kind.radius;
                    let away = (x - units.x[other], y - units.y[other]);
                    let apart = level(kind.travel) != level(travel);
                    if other == row || apart || away.0.abs() >= reach || away.1.abs() >= reach {
                        continue;
                    }
                    let distance = length(away.0, away.1);
                    let overlap = reach - distance;
                    if overlap <= 0 {
                        continue;
                    }
                    // Unit yang tepat bertumpuk dipisah menurut ID (`TEK-4`).
                    let (away, distance) = match distance {
                        0 if row < other => ((1, 0), 1),
                        0 => ((-1, 0), 1),
                        _ => (away, distance),
                    };
                    let side = resize(away, distance, overlap / 2);
                    push = (push.0 + side.0, push.1 + side.1);
                    // Yang sedang berjalan juga menyamping, supaya tidak saling mengunci.
                    if moving {
                        push = (push.0 - side.1 / 2, push.1 + side.0 / 2);
                    }
                    found += 1;
                    if found == MAX_NEIGHBOURS {
                        return push;
                    }
                }
            }
        }
        push
    }
}
