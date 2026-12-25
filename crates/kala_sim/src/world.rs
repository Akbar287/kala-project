use crate::avoid::{Grid, length, resize};
use crate::units::{NO_GOAL, Units};
use crate::{FlowCache, Map, Pcg32};
use kala_data::{
    Command, EntityId, GameData, PlayerCommand, Scenario, SnapshotHeader, SnapshotWriter, TICKS_PER_SECOND, TILE,
    UnitClass,
};
use xxhash_rust::xxh3::Xxh3;

/// Hash keadaan dihitung tiap sekian tick (§12.4).
const HASH_EVERY: u32 = 10;
/// Unit berhenti kalau selama ini tidak bisa lebih dekat ke tempat berdirinya.
const GIVE_UP_TICKS: u16 = 40;
/// Perpindahan terjauh dalam satu tick. Kurang dari satu petak, jadi rintangan tidak terlompati.
const MAX_STEP: i32 = TILE - 1;

/// Angka gerak satu kelas dalam satuan simulasi.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Motion {
    /// Satuan per tick.
    pub speed: i32,
    pub radius: i32,
}

/// Seluruh keadaan satu pertandingan.
#[derive(Debug, Clone)]
pub struct World {
    tick: u32,
    rng: Pcg32,
    map: Map,
    motion: [Motion; 8],
    units: Units,
    pending: Vec<PlayerCommand>,
    last_hash: (u32, u64),
    flow: FlowCache,
    // Buffer kerja. Isinya tidak pernah terbawa ke tick berikutnya.
    grid: Grid,
    next: Vec<(i32, i32)>,
    cells: Vec<u32>,
}

impl World {
    /// Peta acak dengan kerumunan unit pemain 0 di tengahnya. Satu dari lima unit adalah CAV.
    #[must_use]
    pub fn new(data: &GameData, scenario: &Scenario) -> Self {
        let mut rng = Pcg32::new(scenario.seed, 1);
        let map = Map::generate(scenario.map_size.clamp(16, 256), &mut rng);
        let mut world = Self::with_map(data, scenario.seed, map);
        world.rng = rng;
        let mut cells = Vec::new();
        world.flow.nearest_cells(&world.map, world.map.center_cell(), scenario.units as usize, &mut cells);
        for (index, cell) in cells.into_iter().enumerate() {
            let (x, y) = world.map.cell_center(cell);
            let class = if index % 5 == 4 { UnitClass::Cav } else { UnitClass::Inf };
            world.spawn(class, 0, x, y);
        }
        world.last_hash = (0, world.state_hash());
        world
    }

    #[must_use]
    pub fn with_map(data: &GameData, seed: u64, map: Map) -> Self {
        let mut motion = [Motion::default(); 8];
        for stats in &data.classes {
            motion[stats.class as usize] = Motion {
                speed: rounded(stats.speed, 1000 * TICKS_PER_SECOND.cast_signed()),
                radius: rounded(stats.radius, 1000),
            };
        }
        Self {
            tick: 0,
            rng: Pcg32::new(seed, 1),
            map,
            motion,
            units: Units::default(),
            pending: Vec::new(),
            last_hash: (0, 0),
            flow: FlowCache::default(),
            grid: Grid::default(),
            next: Vec::new(),
            cells: Vec::new(),
        }
    }

    pub fn spawn(&mut self, class: UnitClass, owner: u8, x: i32, y: i32) -> Option<EntityId> {
        if self.map.is_free_at(x, y) { self.units.spawn(class, owner, x, y) } else { None }
    }

    pub fn despawn(&mut self, id: EntityId) -> bool {
        self.units.despawn(id)
    }

    /// Menjadwalkan perintah. Perintah untuk tick yang sudah lewat diabaikan.
    pub fn queue(&mut self, command: PlayerCommand) {
        if command.tick > self.tick {
            self.pending.push(command);
        }
    }

    /// Memajukan simulasi satu tick dengan urutan §12.4.
    pub fn step(&mut self) {
        self.tick += 1;
        self.apply_commands();
        self.move_units();
        if self.tick.is_multiple_of(HASH_EVERY) {
            self.last_hash = (self.tick, self.state_hash());
        }
    }

    #[must_use]
    pub const fn tick(&self) -> u32 {
        self.tick
    }

    #[must_use]
    pub const fn map(&self) -> &Map {
        &self.map
    }

    #[must_use]
    pub fn position(&self, id: EntityId) -> Option<(i32, i32)> {
        self.units.row(id).map(|row| (self.units.x[row], self.units.y[row]))
    }

    #[must_use]
    pub fn is_moving(&self, id: EntityId) -> bool {
        self.units.row(id).is_some_and(|row| self.units.goal[row] != NO_GOAL)
    }

    #[must_use]
    pub fn ids(&self) -> Vec<EntityId> {
        self.units.rows().map(|row| self.units.id(row)).collect()
    }

    /// Jumlah flow field yang pernah dibuat.
    #[must_use]
    pub const fn flow_builds(&self) -> u32 {
        self.flow.builds()
    }

    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut hasher = Xxh3::new();
        hasher.update(&self.tick.to_le_bytes());
        for part in self.rng.parts() {
            hasher.update(&part.to_le_bytes());
        }
        self.units.hash_into(&mut hasher);
        hasher.digest()
    }

    pub fn write_snapshot(&self, out: &mut Vec<u8>) {
        let units = &self.units;
        let (hash_tick, hash) = self.last_hash;
        let count = units.rows().count() as u32;
        let mut writer = SnapshotWriter::begin(out, SnapshotHeader { tick: self.tick, count, hash_tick, hash });
        writer.ids(units.rows().map(|row| units.id(row).0));
        writer.positions(units.rows().map(|row| units.x[row]));
        writer.positions(units.rows().map(|row| units.y[row]));
        writer
            .looks(units.rows().map(|row| (units.class[row], units.owner[row], units.face_x[row], units.face_y[row])));
    }

    fn apply_commands(&mut self) {
        if self.pending.iter().all(|command| command.tick != self.tick) {
            return;
        }
        let mut due: Vec<_> = self.pending.extract_if(.., |command| command.tick == self.tick).collect();
        due.sort_by_key(PlayerCommand::order_key);
        for PlayerCommand { player, command, .. } in due {
            match command {
                Command::Move { units, x, y } => self.order_move(player, units, x, y),
            }
        }
    }

    fn order_move(&mut self, player: u8, mut ids: Vec<EntityId>, x: i32, y: i32) {
        let Some(goal) = self.map.cell_at(x, y).and_then(|cell| self.map.nearest_free(cell)) else { return };
        ids.sort_unstable();
        ids.dedup();
        let mut rows: Vec<usize> = ids
            .into_iter()
            .filter_map(|id| self.units.row(id))
            .filter(|row| self.units.owner[*row] == player)
            .collect();
        self.flow.nearest_cells(&self.map, goal, rows.len(), &mut self.cells);
        if self.cells.is_empty() {
            return;
        }
        let (goal_x, goal_y) = self.map.cell_center(goal);
        let farthest = self.cells.iter().map(|cell| {
            let (x, y) = self.map.cell_center(*cell);
            length(x - goal_x, y - goal_y)
        });
        let near = farthest.max().unwrap_or(0) + 2 * TILE;

        // Tempat berdiri dibagi baris demi baris menurut posisi sekarang, jadi unit yang di kiri tetap
        // di kiri dan jarang saling memotong jalan. Nomor petak sudah terurut menurut baris.
        self.cells.sort_unstable();
        let units = &mut self.units;
        rows.sort_unstable_by_key(|row| (units.y[*row], *row));
        let size = u32::from(self.map.size());
        let mut remaining = &mut rows[..];
        for line in self.cells.chunk_by(|a, b| a / size == b / size) {
            let (now, rest) = remaining.split_at_mut(line.len().min(remaining.len()));
            now.sort_unstable_by_key(|row| (units.x[*row], *row));
            for (&row, &cell) in now.iter().zip(line) {
                units.goal[row] = goal;
                (units.slot_x[row], units.slot_y[row]) = self.map.cell_center(cell);
                units.near[row] = near;
                units.best[row] = i32::MAX;
                units.stall[row] = 0;
            }
            remaining = rest;
        }
    }

    fn move_units(&mut self) {
        let Self { map, motion, units, flow, grid, next, .. } = self;
        grid.rebuild(units, map.size());
        next.clear();
        for row in 0..units.len() {
            let here = (units.x[row], units.y[row]);
            if !units.alive[row] {
                next.push(here);
                continue;
            }
            let speed = motion[units.class[row] as usize].speed;
            let walk = steer(map, flow, units, row, speed);
            if walk != (0, 0) {
                let (face_x, face_y) = resize(walk, length(walk.0, walk.1), 127);
                (units.face_x[row], units.face_y[row]) = (face_x as i8, face_y as i8);
            }
            let push = grid.push(units, motion, row);
            let mut step = (walk.0 + push.0, walk.1 + push.1);
            // Desakan kerumunan boleh mempercepat unit, tetapi hanya sedikit.
            let limit = (speed + speed / 2).min(MAX_STEP);
            let size = length(step.0, step.1);
            if size > limit {
                step = resize(step, size, limit);
            }
            next.push(slide(map, here, step));
        }
        for (row, (x, y)) in next.iter().copied().enumerate() {
            (units.x[row], units.y[row]) = (x, y);
        }
    }
}

/// Pembagian dengan pembulatan setengah ke atas, untuk satuan `value / divisor` petak.
const fn rounded(value: i32, divisor: i32) -> i32 {
    ((value as i64 * TILE as i64 + divisor as i64 / 2) / divisor as i64) as i32
}

/// Langkah yang diinginkan unit untuk tick ini, sebelum desakan dari unit lain.
fn steer(map: &Map, flow: &mut FlowCache, units: &mut Units, row: usize, speed: i32) -> (i32, i32) {
    let goal = units.goal[row];
    if goal == NO_GOAL {
        return (0, 0);
    }
    let (x, y) = (units.x[row], units.y[row]);
    let toward = |(tx, ty): (i32, i32)| {
        let way = (tx - x, ty - y);
        let distance = length(way.0, way.1);
        if distance <= speed { way } else { resize(way, distance, speed) }
    };
    let (goal_x, goal_y) = map.cell_center(goal);
    if length(goal_x - x, goal_y - y) <= units.near[row] {
        let slot = (units.slot_x[row], units.slot_y[row]);
        let distance = length(slot.0 - x, slot.1 - y);
        if distance <= speed / 2 {
            units.stop(row);
            return (slot.0 - x, slot.1 - y);
        }
        if distance < units.best[row] {
            units.best[row] = distance;
            units.stall[row] = 0;
        } else {
            units.stall[row] += 1;
            if units.stall[row] >= GIVE_UP_TICKS {
                units.stop(row);
                return (0, 0);
            }
        }
        let walk = toward(slot);
        if map.is_free_at(x + walk.0, y + walk.1) {
            return walk;
        }
    }
    let Some(cell) = map.cell_at(x, y) else { return (0, 0) };
    let field = flow.ensure(map, goal);
    match flow.heading(field, map, cell) {
        Some(target) => toward(map.cell_center(target)),
        None => (0, 0),
    }
}

/// Memindahkan unit tanpa memasuki rintangan. Kalau terhalang, unit menyusuri tepinya.
fn slide(map: &Map, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> (i32, i32) {
    [(x + dx, y + dy), (x + dx, y), (x, y + dy)].into_iter().find(|(x, y)| map.is_free_at(*x, *y)).unwrap_or((x, y))
}
