//! Pencarian jalur (`TEK-7` sampai `TEK-9`).
//!
//! Peta dibagi menjadi sektor 16×16 petak. Celah di batas dua sektor menjadi gerbang. Untuk satu
//! tujuan, biaya dari setiap gerbang dihitung dulu di graf gerbang. Arah per petak baru dihitung
//! untuk sektor yang benar-benar dilewati unit.

use crate::Lane;
use kala_data::sort_by_key;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Biaya langkah di medan biasa. Medan lambat memperbesar angkanya.
pub(crate) const STRAIGHT: u32 = 10;
/// Satu ember lebih banyak dari langkah termahal, jadi ember bisa dipakai melingkar.
const BUCKETS: usize = 32;
const UNREACHED: u32 = u32::MAX;
const NO_DIRECTION: u8 = u8::MAX;

/// Arah langkah. Arah kebalikan selalu berpasangan, jadi `d ^ 1` membalik arah.
/// Empat yang pertama lurus dan juga menjadi nomor sisi sektor.
const STEPS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (-1, 1), (1, -1)];

/// Biaya satu langkah antara dua petak bertetangga: rata-rata medan keduanya.
fn step_cost(map: &Lane, a: u32, b: u32, direction: usize) -> u32 {
    let slowness = map.slowness(a) + map.slowness(b);
    if direction < 4 { slowness / 2 } else { slowness * 14 / 20 }
}

/// Langkah diagonal tidak boleh memotong sudut rintangan.
fn corner_is_open(map: &Lane, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> bool {
    dx == 0 || dy == 0 || (map.is_open(x + dx, y) && map.is_open(x, y + dy))
}

/// Penelusuran biaya termurah dari satu petak ke segala arah. Buffernya dipakai ulang.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scan {
    cost: Vec<u32>,
    buckets: [Vec<u32>; BUCKETS],
}

impl Scan {
    /// Mengunjungi petak bebas dari yang termurah sampai `visit` mengembalikan `false`.
    pub(crate) fn run(&mut self, map: &Lane, start: u32, mut visit: impl FnMut(u32) -> bool) {
        let size = i32::from(map.size());
        self.cost.clear();
        self.cost.resize(map.cells(), UNREACHED);
        self.buckets.iter_mut().for_each(Vec::clear);
        self.cost[start as usize] = 0;
        self.buckets[0].push(start);
        let mut waiting = 1_u32;
        let mut current = 0_u32;
        while waiting > 0 {
            let bucket = current as usize % BUCKETS;
            // Langkah termurah 10, jadi tidak ada yang jatuh di ember yang sedang dibaca.
            let cells = std::mem::take(&mut self.buckets[bucket]);
            waiting -= cells.len() as u32;
            for &cell in &cells {
                if self.cost[cell as usize] != current {
                    continue;
                }
                if !visit(cell) {
                    return;
                }
                let here = map.cell_xy(cell);
                for (direction, step) in STEPS.into_iter().enumerate() {
                    let (nx, ny) = (here.0 + step.0, here.1 + step.1);
                    if !map.is_open(nx, ny) || !corner_is_open(map, here, step) {
                        continue;
                    }
                    let next = (ny * size + nx).cast_unsigned();
                    let cost = current + step_cost(map, cell, next, direction);
                    if cost < self.cost[next as usize] {
                        self.cost[next as usize] = cost;
                        self.buckets[cost as usize % BUCKETS].push(next);
                        waiting += 1;
                    }
                }
            }
            // Kembalikan buffernya supaya kapasitasnya terpakai lagi.
            self.buckets[bucket] = cells;
            self.buckets[bucket].clear();
            current += 1;
        }
    }

    /// Petak-petak jalur termurah, termasuk kedua ujungnya. Tiap petak bersentuhan sisi dengan yang
    /// berikutnya, jadi jalannya tidak putus di langkah miring. Kosong kalau tidak terjangkau.
    pub(crate) fn path(&mut self, map: &Lane, start: u32, end: u32) -> Vec<u32> {
        let mut found = false;
        self.run(map, start, |cell| {
            found = cell == end;
            !found
        });
        let mut path = Vec::new();
        if !found {
            return path;
        }
        let mut here = end;
        loop {
            path.push(here);
            if here == start {
                break;
            }
            let at = map.cell_xy(here);
            let ways = STEPS
                .into_iter()
                .enumerate()
                .filter(|(_, step)| map.is_open(at.0 + step.0, at.1 + step.1) && corner_is_open(map, at, *step));
            let back = ways.filter_map(|(direction, step)| {
                let before = map.cell(at.0 + step.0, at.1 + step.1)?;
                let cost = self.cost[before as usize].checked_add(step_cost(map, before, here, direction))?;
                (cost == self.cost[here as usize]).then_some((before, step))
            });
            let Some((before, (dx, dy))) = back.min_by_key(|(before, _)| (self.cost[*before as usize], *before)) else {
                break;
            };
            if dx != 0 && dy != 0 {
                path.extend(map.cell(at.0 + dx, at.1));
            }
            here = before;
        }
        path
    }
}

const SECTOR: i32 = 16;
const SECTOR_CELLS: usize = (SECTOR * SECTOR) as usize;
/// Celah yang lebih lebar dari ini dipecah, supaya jalurnya tidak semua lewat satu titik.
const GATE_WIDTH: i32 = 8;

/// Satu sisi celah di batas sektor. Pasangannya di sektor sebelah bernomor sama di sisi seberang.
#[derive(Debug, Clone)]
struct Gate {
    side: u8,
    /// Petak pertama dan jumlah petak di sepanjang batas.
    first: u32,
    width: u8,
    /// Petak tengah, tempat biayanya diukur.
    cell: u32,
    /// Biaya ke gerbang lain di sektor yang sama: nomor lokal dan biaya.
    links: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, Default)]
struct Sector {
    gates: Vec<Gate>,
    /// Nomor gerbang pertama tiap sisi, ditambah penutup.
    sides: [u32; 5],
    /// Nomor gerbang pertama sektor ini di daftar seluruh peta.
    base: u32,
    /// Versi peta saat sektor ini terakhir berubah.
    touched: u32,
}

/// Penelusuran di dalam satu sektor.
#[derive(Debug, Clone, Default)]
struct Local {
    cost: Vec<u32>,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl Local {
    fn clear(&mut self) {
        self.cost.clear();
        self.cost.resize(SECTOR_CELLS, UNREACHED);
        self.heap.clear();
    }

    fn seed(&mut self, map: &Lane, cell: u32, cost: u32) -> bool {
        let slot = &mut self.cost[local_index(map, cell)];
        let better = cost < *slot;
        if better {
            *slot = cost;
            self.heap.push(Reverse((cost, cell)));
        }
        better
    }

    /// Menyebar dari semua benih tanpa keluar dari sektor `origin`. `arrive` menerima petak dan arah
    /// kembali ke benihnya.
    fn spread(&mut self, map: &Lane, origin: (i32, i32), mut arrive: impl FnMut(u32, u8)) {
        let size = i32::from(map.size());
        while let Some(Reverse((cost, cell))) = self.heap.pop() {
            if cost > self.cost[local_index(map, cell)] {
                continue;
            }
            let here = map.cell_xy(cell);
            for (direction, step) in STEPS.into_iter().enumerate() {
                let (nx, ny) = (here.0 + step.0, here.1 + step.1);
                let inside = nx >= origin.0 && nx < origin.0 + SECTOR && ny >= origin.1 && ny < origin.1 + SECTOR;
                if !inside || !map.is_open(nx, ny) || !corner_is_open(map, here, step) {
                    continue;
                }
                let next = (ny * size + nx).cast_unsigned();
                if self.seed(map, next, cost.saturating_add(step_cost(map, cell, next, direction))) {
                    arrive(next, direction as u8 ^ 1);
                }
            }
        }
    }
}

fn local_index(map: &Lane, cell: u32) -> usize {
    let (x, y) = map.cell_xy(cell);
    ((y % SECTOR) * SECTOR + x % SECTOR) as usize
}

#[derive(Debug, Clone)]
struct Field {
    goal: u32,
    last_used: u64,
    version: u32,
    /// Nomor gerbang bergeser kalau jumlah gerbang di satu sektor berubah.
    numbering: u32,
    gate_cost: Vec<u32>,
    /// Urutan tiap sektor dari tujuan: biaya gerbang termurahnya, lalu nomornya.
    order: Vec<(u32, u32)>,
    directions: Vec<u8>,
    costs: Vec<u32>,
    /// Sektor yang arahnya sudah dihitung.
    ready: Vec<bool>,
}

/// Cache flow field. Isinya hanya fungsi dari peta dan tujuan, jadi tidak ikut di-hash.
#[derive(Debug, Clone, Default)]
pub struct FlowCache {
    /// Jumlah sektor per sisi peta.
    side: i32,
    sectors: Vec<Sector>,
    version: u32,
    numbering: u32,
    fields: Vec<Field>,
    clock: u64,
    builds: u32,
    sector_builds: u32,
    scan: Scan,
    local: Local,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl FlowCache {
    pub const CAPACITY: usize = 64;
    /// Sejauh ini unit melihat ke depan supaya jalannya tidak patah-patah mengikuti petak.
    const LOOK_AHEAD: u32 = 4;

    /// Menyesuaikan graf gerbang dengan peta. Hanya sektor yang berubah dan tetangganya yang
    /// dihitung ulang (`TEK-9`).
    pub fn sync(&mut self, map: &Lane) {
        let side = (i32::from(map.size()) + SECTOR - 1) / SECTOR;
        if self.side != side || self.sectors.is_empty() {
            self.side = side;
            self.sectors = vec![Sector::default(); (side * side) as usize];
            self.fields.clear();
            self.version = map.version();
            (0..self.sectors.len()).for_each(|sector| self.find_gates(map, sector));
            (0..self.sectors.len()).for_each(|sector| self.link_gates(map, sector));
        } else if self.version != map.version() {
            let changed: Vec<usize> = map.changes_since(self.version).map(|cell| self.sector_of(map, cell)).fold(
                Vec::new(),
                |mut list, sector| {
                    if !list.contains(&sector) {
                        list.push(sector);
                    }
                    list
                },
            );
            self.version = map.version();
            let mut around: Vec<usize> = changed.iter().flat_map(|sector| self.with_neighbours(*sector)).collect();
            around.sort_unstable();
            around.dedup();
            around.iter().for_each(|sector| self.find_gates(map, *sector));
            around.iter().for_each(|sector| self.link_gates(map, *sector));
            for sector in changed {
                self.sectors[sector].touched = self.version;
            }
        } else {
            return;
        }
        let mut base = 0;
        for sector in &mut self.sectors {
            if sector.base != base {
                self.numbering = self.version;
            }
            sector.base = base;
            base += sector.gates.len() as u32;
        }
    }

    fn sector_of(&self, map: &Lane, cell: u32) -> usize {
        let (x, y) = map.cell_xy(cell);
        (y / SECTOR * self.side + x / SECTOR) as usize
    }

    const fn origin(&self, sector: usize) -> (i32, i32) {
        let sector = sector as i32;
        (sector % self.side * SECTOR, sector / self.side * SECTOR)
    }

    fn neighbour(&self, sector: usize, side: usize) -> Option<usize> {
        let (dx, dy) = STEPS[side];
        let (x, y) = (sector as i32 % self.side + dx, sector as i32 / self.side + dy);
        ((0..self.side).contains(&x) && (0..self.side).contains(&y)).then(|| (y * self.side + x) as usize)
    }

    fn with_neighbours(&self, sector: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::once(sector).chain((0..4).filter_map(move |side| self.neighbour(sector, side)))
    }

    fn find_gates(&mut self, map: &Lane, index: usize) {
        let (ox, oy) = self.origin(index);
        let size = i32::from(map.size());
        let mut gates = Vec::new();
        let mut sides = [0; 5];
        for side in 0..4 {
            sides[side] = gates.len() as u32;
            let (dx, dy) = STEPS[side];
            // Petak ke-`i` di sepanjang batas ini.
            let at = |i: i32| match side {
                0 => (ox + SECTOR - 1, oy + i),
                1 => (ox, oy + i),
                2 => (ox + i, oy + SECTOR - 1),
                _ => (ox + i, oy),
            };
            let open = |i: i32| {
                let (x, y) = at(i);
                i < SECTOR && map.is_open(x, y) && map.is_open(x + dx, y + dy)
            };
            let mut start = 0;
            while start < SECTOR {
                let mut end = start;
                while open(end) && end - start < GATE_WIDTH {
                    end += 1;
                }
                if end == start {
                    start += 1;
                    continue;
                }
                let number = |i: i32| (at(i).1 * size + at(i).0).cast_unsigned();
                gates.push(Gate {
                    side: side as u8,
                    first: number(start),
                    width: (end - start) as u8,
                    cell: number(start + (end - start) / 2),
                    links: Vec::new(),
                });
                start = end;
            }
        }
        sides[4] = gates.len() as u32;
        let sector = &mut self.sectors[index];
        (sector.gates, sector.sides) = (gates, sides);
    }

    fn link_gates(&mut self, map: &Lane, index: usize) {
        let origin = self.origin(index);
        for from in 0..self.sectors[index].gates.len() {
            self.local.clear();
            self.local.seed(map, self.sectors[index].gates[from].cell, 0);
            self.local.spread(map, origin, |_, _| {});
            let gates = &self.sectors[index].gates;
            let reach = |to: usize| self.local.cost[local_index(map, gates[to].cell)];
            let links = (0..gates.len()).filter(|to| *to != from && reach(*to) != UNREACHED);
            let links = links.map(|to| (to as u32, reach(to))).collect();
            self.sectors[index].gates[from].links = links;
        }
    }

    /// Nomor gerbang pasangan di sektor sebelah, dalam daftar seluruh peta.
    fn twin(&self, sector: usize, gate: usize) -> Option<u32> {
        let side = usize::from(self.sectors[sector].gates[gate].side);
        let other = &self.sectors[self.neighbour(sector, side)?];
        let order = gate as u32 - self.sectors[sector].sides[side];
        Some(other.base + other.sides[side ^ 1] + order)
    }

    /// Biaya dari setiap gerbang ke tujuan.
    fn cost_from_gates(&mut self, map: &Lane, goal: u32, cost: &mut Vec<u32>) {
        let total: usize = self.sectors.iter().map(|sector| sector.gates.len()).sum();
        cost.clear();
        cost.resize(total, UNREACHED);
        let mut heap = std::mem::take(&mut self.heap);
        heap.clear();
        let home = self.sector_of(map, goal);
        self.local.clear();
        self.local.seed(map, goal, 0);
        self.local.spread(map, self.origin(home), |_, _| {});
        let base = self.sectors[home].base;
        for (index, gate) in self.sectors[home].gates.iter().enumerate() {
            let reach = self.local.cost[local_index(map, gate.cell)];
            if reach != UNREACHED {
                cost[base as usize + index] = reach;
                heap.push(Reverse((reach, base + index as u32)));
            }
        }
        while let Some(Reverse((current, number))) = heap.pop() {
            if current > cost[number as usize] {
                continue;
            }
            let sector = self.sectors.partition_point(|sector| sector.base <= number) - 1;
            // Sektor tanpa gerbang berbagi nomor awal dengan sektor sesudahnya; yang terakhir yang benar.
            let gate = (number - self.sectors[sector].base) as usize;
            let mut relax = |next: u32, step: u32| {
                let next_cost = current.saturating_add(step);
                if next_cost < cost[next as usize] {
                    cost[next as usize] = next_cost;
                    heap.push(Reverse((next_cost, next)));
                }
            };
            for (other, step) in &self.sectors[sector].gates[gate].links {
                relax(self.sectors[sector].base + other, *step);
            }
            if let Some(twin) = self.twin(sector, gate) {
                relax(twin, STRAIGHT);
            }
        }
        self.heap = heap;
    }

    /// Nomor flow field untuk tujuan ini. Dibuat dulu kalau belum ada, menggantikan yang paling
    /// lama tidak dipakai kalau cache penuh.
    pub fn ensure(&mut self, map: &Lane, goal: u32) -> usize {
        self.sync(map);
        self.clock += 1;
        if let Some(index) = self.fields.iter().position(|field| field.goal == goal) {
            self.fields[index].last_used = self.clock;
            if self.fields[index].version != self.version {
                self.refresh(map, index);
            }
            return index;
        }
        let index = if self.fields.len() < Self::CAPACITY {
            self.fields.push(Field {
                goal,
                last_used: 0,
                version: 0,
                numbering: 0,
                gate_cost: Vec::new(),
                order: Vec::new(),
                directions: Vec::new(),
                costs: Vec::new(),
                ready: Vec::new(),
            });
            self.fields.len() - 1
        } else {
            (0..self.fields.len()).min_by_key(|index| self.fields[*index].last_used).unwrap_or(0)
        };
        let mut gate_cost = std::mem::take(&mut self.fields[index].gate_cost);
        self.cost_from_gates(map, goal, &mut gate_cost);
        let order = self.order_from(map, goal, &gate_cost);
        let field = &mut self.fields[index];
        (field.goal, field.last_used, field.version) = (goal, self.clock, self.version);
        field.numbering = self.numbering;
        field.directions.resize(map.cells(), NO_DIRECTION);
        field.costs.resize(map.cells(), UNREACHED);
        field.ready.clear();
        field.ready.resize(self.sectors.len(), false);
        (field.order, field.gate_cost) = (order, gate_cost);
        self.builds += 1;
        index
    }

    fn order_from(&self, map: &Lane, goal: u32, gate_cost: &[u32]) -> Vec<(u32, u32)> {
        let home = self.sector_of(map, goal);
        let nearest = |sector: &Sector| {
            let gates = sector.base as usize..sector.base as usize + sector.gates.len();
            gate_cost[gates].iter().copied().min().unwrap_or(UNREACHED)
        };
        let sectors = self.sectors.iter().enumerate();
        sectors.map(|(index, sector)| (if index == home { 0 } else { nearest(sector) }, index as u32)).collect()
    }

    /// Sektor sebelah di balik gerbang ini lebih dekat ke tujuan, jadi biayanya bisa dipakai apa adanya.
    /// Urutannya tidak pernah berputar karena `order` semakin kecil.
    fn is_downstream(&self, index: usize, sector: usize, gate: usize) -> bool {
        let field = &self.fields[index];
        let side = usize::from(self.sectors[sector].gates[gate].side);
        let here = field.gate_cost[self.sectors[sector].base as usize + gate];
        self.neighbour(sector, side).is_some_and(|next| field.order[next] < field.order[sector])
            && self.twin(sector, gate).is_some_and(|twin| field.gate_cost[twin as usize] < here)
    }

    /// Peta berubah sejak flow field ini dibuat. Sektor yang tidak tersentuh, dan yang jalannya ke
    /// tujuan tidak melewati sektor yang tersentuh, tidak perlu dihitung lagi (`TEK-9`).
    fn refresh(&mut self, map: &Lane, index: usize) {
        let goal = self.fields[index].goal;
        let old_version = self.fields[index].version;
        let old = std::mem::take(&mut self.fields[index].gate_cost);
        let mut gate_cost = Vec::new();
        self.cost_from_gates(map, goal, &mut gate_cost);
        let order = self.order_from(map, goal, &gate_cost);
        let renumbered = self.fields[index].numbering != self.numbering;
        let (version, numbering) = (self.version, self.numbering);
        let field = &mut self.fields[index];
        (field.gate_cost, field.version, field.numbering, field.order) = (gate_cost, version, numbering, order);
        let mut nearest_first: Vec<usize> = (0..self.sectors.len()).collect();
        sort_by_key(&mut nearest_first, |sector| self.fields[index].order[*sector]);
        for sector in nearest_first {
            let touched = self.with_neighbours(sector).any(|near| self.sectors[near].touched > old_version);
            // Kalau nomor gerbang bergeser, biayanya tidak bisa dibandingkan satu per satu.
            let stale = renumbered
                || touched
                || (0..self.sectors[sector].gates.len()).any(|gate| {
                    let new = &self.fields[index].gate_cost;
                    let own = self.sectors[sector].base as usize + gate;
                    let side = usize::from(self.sectors[sector].gates[gate].side);
                    let moved = |number: usize| old[number] != new[number];
                    let next_is_stale = || {
                        let next = self.neighbour(sector, side);
                        self.is_downstream(index, sector, gate)
                            && next.is_some_and(|next| !self.fields[index].ready[next])
                    };
                    moved(own) || self.twin(sector, gate).is_some_and(|twin| moved(twin as usize)) || next_is_stale()
                });
            if stale {
                self.fields[index].ready[sector] = false;
            }
        }
    }

    /// Menghitung arah tiap petak di satu sektor, setelah sektor-sektor di antara dia dan tujuan.
    fn fill_sector(&mut self, map: &Lane, index: usize, sector: usize) {
        for gate in 0..self.sectors[sector].gates.len() {
            let side = usize::from(self.sectors[sector].gates[gate].side);
            if let Some(next) = self.neighbour(sector, side)
                && self.is_downstream(index, sector, gate)
                && !self.fields[index].ready[next]
            {
                self.fill_sector(map, index, next);
            }
        }
        let origin = self.origin(sector);
        let size = i32::from(map.size());
        self.local.clear();
        let mut directions = std::mem::take(&mut self.fields[index].directions);
        let rows = (origin.1..(origin.1 + SECTOR).min(size)).map(|y| {
            let start = (y * size + origin.0) as usize;
            start..start + (size - origin.0).min(SECTOR) as usize
        });
        rows.clone().for_each(|row| directions[row].fill(NO_DIRECTION));
        let goal = self.fields[index].goal;
        if self.sector_of(map, goal) == sector {
            self.local.seed(map, goal, 0);
        }
        for gate in 0..self.sectors[sector].gates.len() {
            let Some(twin) = self.twin(sector, gate) else { continue };
            let beyond = self.fields[index].gate_cost[twin as usize];
            if beyond == UNREACHED {
                continue;
            }
            let exact = self.is_downstream(index, sector, gate);
            let gate = &self.sectors[sector].gates[gate];
            let side = usize::from(gate.side);
            let along = if side < 2 { size.cast_unsigned() } else { 1 };
            let across = STEPS[side].1 * size + STEPS[side].0;
            let middle = i32::from(gate.width) / 2;
            for i in 0..i32::from(gate.width) {
                let cell = gate.first + i.cast_unsigned() * along;
                let next = (cell.cast_signed() + across).cast_unsigned();
                let step = step_cost(map, cell, next, side);
                let cost = if exact {
                    self.fields[index].costs[next as usize].saturating_add(step)
                } else {
                    beyond + step + (i - middle).unsigned_abs() * STRAIGHT
                };
                if cost != UNREACHED && self.local.seed(map, cell, cost) {
                    directions[cell as usize] = gate.side;
                }
            }
        }
        self.local.spread(map, origin, |cell, direction| directions[cell as usize] = direction);
        let field = &mut self.fields[index];
        for row in rows {
            let first = local_index(map, row.start as u32);
            let count = row.len();
            field.costs[row].copy_from_slice(&self.local.cost[first..first + count]);
        }
        field.directions = directions;
        field.ready[sector] = true;
        self.sector_builds += 1;
    }

    /// Jumlah flow field yang pernah dibuat.
    #[must_use]
    pub const fn builds(&self) -> u32 {
        self.builds
    }

    /// Jumlah sektor yang arahnya pernah dihitung.
    #[must_use]
    pub const fn sector_builds(&self) -> u32 {
        self.sector_builds
    }

    fn next_cell(&mut self, index: usize, map: &Lane, cell: u32) -> Option<(u32, usize)> {
        let sector = self.sector_of(map, cell);
        if !self.fields[index].ready[sector] {
            self.fill_sector(map, index, sector);
        }
        let direction = usize::from(self.fields[index].directions[cell as usize]);
        let (dx, dy) = *STEPS.get(direction)?;
        Some(((cell.cast_signed() + dy * i32::from(map.size()) + dx).cast_unsigned(), direction))
    }

    /// Biaya jalan dari satu petak ke tujuan, mengikuti arah flow field.
    pub fn walk_cost(&mut self, index: usize, map: &Lane, from: u32) -> Option<u32> {
        let mut cell = from;
        let mut cost = 0;
        while cell != self.fields[index].goal {
            let (next, direction) = self.next_cell(index, map, cell)?;
            cost += step_cost(map, cell, next, direction);
            cell = next;
            if cost > STRAIGHT * 100 * map.cells() as u32 {
                return None;
            }
        }
        Some(cost)
    }

    /// Petak yang harus dituju dari `cell`: paling jauh beberapa langkah, selama jalannya lapang.
    pub(crate) fn heading(&mut self, index: usize, map: &Lane, cell: u32) -> Option<u32> {
        let mut target = self.next_cell(index, map, cell)?.0;
        for _ in 1..Self::LOOK_AHEAD {
            match self.next_cell(index, map, target) {
                Some((next, _)) if map.box_is_free(cell, next) => target = next,
                _ => break,
            }
        }
        Some(target)
    }

    /// Mengumpulkan petak bebas terdekat dari `start`, terurut menurut biaya jalan.
    pub(crate) fn nearest_cells(&mut self, map: &Lane, start: u32, count: usize, out: &mut Vec<u32>) {
        out.clear();
        if count == 0 {
            return;
        }
        self.scan.run(map, start, |cell| {
            out.push(cell);
            out.len() < count
        });
    }
}
