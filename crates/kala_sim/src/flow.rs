//! Flow field (`TEK-7`, `TEK-9`). Portal antarsektor `TEK-8` menyusul bersama medan di M1.

use crate::Map;

const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;
/// Satu ember lebih banyak dari langkah termahal, jadi ember bisa dipakai melingkar.
const BUCKETS: usize = DIAGONAL as usize + 1;
const UNREACHED: u32 = u32::MAX;
const NO_DIRECTION: u8 = u8::MAX;

/// Arah langkah. Arah kebalikan selalu berpasangan, jadi `d ^ 1` membalik arah.
const STEPS: [(i32, i32, u32); 8] = [
    (1, 0, STRAIGHT),
    (-1, 0, STRAIGHT),
    (0, 1, STRAIGHT),
    (0, -1, STRAIGHT),
    (1, 1, DIAGONAL),
    (-1, -1, DIAGONAL),
    (-1, 1, DIAGONAL),
    (1, -1, DIAGONAL),
];

/// Penelusuran biaya termurah dari satu petak ke segala arah. Buffernya dipakai ulang.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scan {
    cost: Vec<u32>,
    buckets: [Vec<u32>; BUCKETS],
}

impl Scan {
    /// Mengunjungi petak bebas dari yang termurah sampai `visit` mengembalikan `false`.
    ///
    /// `directions` boleh kosong. Kalau diisi, tiap petak mendapat arah menuju `start`.
    pub(crate) fn run(&mut self, map: &Map, start: u32, directions: &mut [u8], mut visit: impl FnMut(u32) -> bool) {
        let size = i32::from(map.size());
        self.cost.clear();
        self.cost.resize(map.blocked().len(), UNREACHED);
        self.buckets.iter_mut().for_each(Vec::clear);
        self.cost[start as usize] = 0;
        self.buckets[0].push(start);
        let mut waiting = 1_u32;
        let mut current = 0_u32;
        while waiting > 0 {
            let bucket = current as usize % BUCKETS;
            // Langkah 10 dan 14 tidak pernah jatuh di ember yang sedang dibaca.
            let cells = std::mem::take(&mut self.buckets[bucket]);
            waiting -= cells.len() as u32;
            for &cell in &cells {
                if self.cost[cell as usize] != current {
                    continue;
                }
                if !visit(cell) {
                    return;
                }
                let (x, y) = map.cell_xy(cell);
                for (direction, (dx, dy, step)) in STEPS.into_iter().enumerate() {
                    let (nx, ny) = (x + dx, y + dy);
                    if !(0..size).contains(&nx) || !(0..size).contains(&ny) {
                        continue;
                    }
                    let next = (ny * size + nx).cast_unsigned();
                    let cost = current + step;
                    if !map.is_free(next) || cost >= self.cost[next as usize] {
                        continue;
                    }
                    // Langkah diagonal tidak boleh memotong sudut rintangan.
                    let corner_is_open = dx == 0
                        || dy == 0
                        || (map.is_free((y * size + nx).cast_unsigned())
                            && map.is_free((ny * size + x).cast_unsigned()));
                    if !corner_is_open {
                        continue;
                    }
                    self.cost[next as usize] = cost;
                    if let Some(slot) = directions.get_mut(next as usize) {
                        *slot = direction as u8 ^ 1;
                    }
                    self.buckets[cost as usize % BUCKETS].push(next);
                    waiting += 1;
                }
            }
            // Kembalikan buffernya supaya kapasitasnya terpakai lagi.
            self.buckets[bucket] = cells;
            self.buckets[bucket].clear();
            current += 1;
        }
    }
}

#[derive(Debug, Clone)]
struct Field {
    goal: u32,
    last_used: u64,
    directions: Vec<u8>,
}

/// Cache flow field. Isinya hanya fungsi dari peta dan tujuan, jadi tidak ikut di-hash.
#[derive(Debug, Clone, Default)]
pub struct FlowCache {
    fields: Vec<Field>,
    clock: u64,
    builds: u32,
    scan: Scan,
}

impl FlowCache {
    pub const CAPACITY: usize = 64;
    /// Sejauh ini unit melihat ke depan supaya jalannya tidak patah-patah mengikuti petak.
    const LOOK_AHEAD: u32 = 4;

    /// Nomor flow field untuk tujuan ini. Dibuat dulu kalau belum ada, menggantikan yang paling
    /// lama tidak dipakai kalau cache penuh.
    pub fn ensure(&mut self, map: &Map, goal: u32) -> usize {
        self.clock += 1;
        if let Some(index) = self.fields.iter().position(|field| field.goal == goal) {
            self.fields[index].last_used = self.clock;
            return index;
        }
        let index = if self.fields.len() < Self::CAPACITY {
            self.fields.push(Field { goal, last_used: 0, directions: Vec::new() });
            self.fields.len() - 1
        } else {
            (0..self.fields.len()).min_by_key(|index| self.fields[*index].last_used).unwrap_or(0)
        };
        let field = &mut self.fields[index];
        field.goal = goal;
        field.last_used = self.clock;
        field.directions.clear();
        field.directions.resize(map.blocked().len(), NO_DIRECTION);
        self.scan.run(map, goal, &mut field.directions, |_| true);
        self.builds += 1;
        index
    }

    /// Jumlah flow field yang pernah dibuat.
    #[must_use]
    pub const fn builds(&self) -> u32 {
        self.builds
    }

    /// Biaya jalan dari satu petak ke tujuan, mengikuti arah flow field.
    #[must_use]
    pub fn walk_cost(&self, index: usize, map: &Map, from: u32) -> Option<u32> {
        let field = &self.fields[index];
        let mut cell = from;
        let mut cost = 0;
        while cell != field.goal {
            let (next, step) = next_cell(&field.directions, map, cell)?;
            cost += step;
            cell = next;
        }
        Some(cost)
    }

    /// Petak yang harus dituju dari `cell`: paling jauh beberapa langkah, selama jalannya lapang.
    pub(crate) fn heading(&self, index: usize, map: &Map, cell: u32) -> Option<u32> {
        let directions = &self.fields[index].directions;
        let mut target = next_cell(directions, map, cell)?.0;
        for _ in 1..Self::LOOK_AHEAD {
            match next_cell(directions, map, target) {
                Some((next, _)) if map.box_is_free(cell, next) => target = next,
                _ => break,
            }
        }
        Some(target)
    }

    /// Mengumpulkan petak bebas terdekat dari `start`, terurut menurut biaya jalan.
    pub(crate) fn nearest_cells(&mut self, map: &Map, start: u32, count: usize, out: &mut Vec<u32>) {
        out.clear();
        if count == 0 {
            return;
        }
        self.scan.run(map, start, &mut [], |cell| {
            out.push(cell);
            out.len() < count
        });
    }
}

fn next_cell(directions: &[u8], map: &Map, cell: u32) -> Option<(u32, u32)> {
    let (dx, dy, step) = *STEPS.get(usize::from(directions[cell as usize]))?;
    let next = cell.cast_signed() + dy * i32::from(map.size()) + dx;
    Some((next.cast_unsigned(), step))
}
