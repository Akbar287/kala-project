//! Saling menghindar lewat kisi 2×2 petak (`TEK-10`).

use crate::units::{NO_GOAL, Units};
use crate::world::Motion;
use kala_data::TILE;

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
        for row in units.rows() {
            let cell = self.cell(units, row);
            self.starts[cell + 1] += 1;
        }
        for cell in 0..cells {
            self.starts[cell + 1] += self.starts[cell];
        }
        self.rows.clear();
        self.rows.resize(self.starts[cells] as usize, 0);
        // Mengisi dari belakang membuat tiap kotak terurut menurut ID (`TEK-4`).
        for row in (0..units.len()).rev().filter(|row| units.alive[*row]) {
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

    /// Dorongan dari unit lain yang badannya bertumpuk dengan unit ini.
    pub fn push(&self, units: &Units, motion: &[Motion; 8], row: usize) -> (i32, i32) {
        let (x, y) = (units.x[row], units.y[row]);
        let radius = motion[units.class[row] as usize].radius;
        let moving = units.goal[row] != NO_GOAL;
        let (cx, cy) = (x / CELL, y / CELL);
        let mut found = 0;
        let mut push = (0, 0);
        for gy in (cy - 1).max(0)..=(cy + 1).min(self.width - 1) {
            for gx in (cx - 1).max(0)..=(cx + 1).min(self.width - 1) {
                let cell = (gy * self.width + gx) as usize;
                for &other in &self.rows[self.starts[cell] as usize..self.starts[cell + 1] as usize] {
                    let other = other as usize;
                    let reach = radius + motion[units.class[other] as usize].radius;
                    let away = (x - units.x[other], y - units.y[other]);
                    if other == row || away.0.abs() >= reach || away.1.abs() >= reach {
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
