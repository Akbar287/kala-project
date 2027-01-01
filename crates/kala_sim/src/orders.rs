//! Menjalankan perintah pemain. Perintah yang tidak sah diabaikan tanpa mengubah apa pun.

use crate::avoid::length;
use crate::buildings::footprint;
use crate::lane::NO_REGION;
use crate::units::{NO_GOAL, NONE, Step, Task};
use crate::world::World;
use kala_data::{BuildingKind, Command, EntityId, Formation, PlayerCommand, Stance, TILE, Travel};

/// Perintah antre terbanyak per unit.
const QUEUE_LIMIT: usize = 20;
/// Tempat berdiri terbanyak untuk pekerja di pantai.
const SHORE_SPOTS: usize = 12;

impl World {
    pub(crate) fn apply_commands(&mut self) {
        if self.pending.iter().all(|command| command.tick != self.tick) {
            return;
        }
        let mut due: Vec<_> = self.pending.extract_if(.., |command| command.tick == self.tick).collect();
        due.sort_by_key(PlayerCommand::order_key);
        for PlayerCommand { player, command, .. } in due {
            if self.players.get(usize::from(player)).is_some_and(|player| !player.defeated) && !self.is_over() {
                self.apply(player, command);
            }
        }
    }

    fn apply(&mut self, player: u8, command: Command) {
        match command {
            Command::Move { units, x, y, attack, queued } => {
                let task = if attack { Task::AttackMove } else { Task::Move };
                let mut rows = self.own_rows(player, units);
                rows.retain(|row| self.units.formation[*row] != Formation::WagonFort);
                self.order_go(&rows, (x, y), task, queued);
            }
            Command::Attack { units, target, queued } => {
                let wild = self.is_untouchable(target);
                let hostile = !wild && self.owner_of(target.0).is_some_and(|owner| self.may_attack(player, owner));
                let Some(shape) = self.shape(target.0).filter(|_| hostile) else { return };
                let hidden =
                    self.units.row(target).is_some_and(|row| self.is_hidden_from(player, row) || self.flies_flag(row));
                if hidden || !self.sees(player, shape.x, shape.y) && !self.has_seen(player, target) {
                    return;
                }
                for row in self.own_rows(player, units) {
                    if self.can_harm(row, target) {
                        self.give(
                            row,
                            Step { task: Task::Attack, site: target.0, goal: NO_GOAL, slot: (0, 0), near: 0 },
                            queued,
                        );
                    }
                }
            }
            Command::Cast { unit, x, y } => self.cast(player, unit, (x, y)),
            Command::Pack { building } => self.order_pack(player, building),
            Command::Unpack { unit, x, y } => self.order_unpack(player, unit, (x.into(), y.into())),
            Command::Work { units, building, queued } => {
                let rows = self.own_rows(player, units);
                self.order_work(player, &rows, building, queued);
            }
            Command::Stop { units } => {
                for row in self.own_rows(player, units) {
                    self.unit_queues[row].clear();
                    self.units.idle(row);
                }
            }
            Command::Stance { units, stance } => {
                for row in self.own_rows(player, units) {
                    self.units.stance[row] = stance;
                    if stance == Stance::HoldFire {
                        self.lower_weapon(row);
                    }
                }
            }
            Command::Formation { units, formation } => {
                let rows = self.own_rows(player, units);
                if formation == Formation::WagonFort {
                    self.circle_wagons(player, &rows);
                } else {
                    rows.into_iter().for_each(|row| self.units.formation[row] = formation);
                }
            }
            Command::Build { units, kind, x, y, queued } => {
                self.order_build(player, units, kind, (i32::from(x), i32::from(y)), queued);
            }
            Command::Train { building, unit } => self.order_train(player, building, unit),
            Command::Research { building, tech } => self.order_research(player, building, tech),
            Command::AdvanceAge { building } => self.order_advance(player, building),
            Command::Upgrade { building, class } => self.order_upgrade(player, building, class),
            Command::Cancel { building, index } => self.cancel_job(player, building, index),
            Command::Rally { building, x, y } => {
                if let Some(row) = self.own_building(player, building).filter(|_| self.map.cell_at(x, y).is_some()) {
                    (self.buildings.rally_x[row], self.buildings.rally_y[row]) = (x, y);
                }
            }
            Command::Trade { sell, buy, amount } => self.trade(player, sell, buy, amount),
            Command::Resign => self.defeat(player),
            Command::Specialize { city, focus } => self.order_specialize(player, city, focus),
            Command::Policy { policy } => self.order_policy(player, policy),
            Command::Board { units, into, queued } => {
                let mut rows = self.own_rows(player, units);
                rows.retain(|row| self.units.formation[*row] != Formation::WagonFort);
                self.order_board(player, &rows, into, queued);
            }
            Command::Unload { from, x, y } => self.order_unload(player, &from, (x, y)),
            Command::Route { units, to, queued } => {
                let rows = self.own_rows(player, units);
                self.order_route(player, &rows, to, queued);
            }
            Command::Pact { with, pact } => self.order_pact(player, with, pact),
            Command::Tribute { to, resource, amount } => self.order_tribute(player, to, resource, amount),
            Command::Hire { camp, class } => self.order_hire(player, camp, class),
            Command::Sabotage { units, target, queued } => {
                let rows = self.own_rows(player, units);
                self.order_sabotage(player, &rows, target, queued);
            }
            Command::Program { program, on } => self.order_program(player, program, on),
            Command::Autonomy { level } => self.order_autonomy(player, level),
            Command::CyberStrike { x, y } => self.order_strike(player, (x, y)),
            Command::Launch { x, y } => self.order_launch(player, (x, y)),
            Command::Project { building } => self.order_project(player, building),
            Command::Choose { site, choice } => self.order_choose(player, site, choice),
        }
    }

    fn order_unload(&mut self, player: u8, from: &[EntityId], (x, y): (i32, i32)) {
        let at = self.map.cell_at(x, y).map(|_| (x, y));
        for id in from.iter().filter(|id| self.admits(player, **id)).copied().collect::<Vec<_>>() {
            if let Some(at) = at.filter(|_| id.is_building()) {
                // Bangunan tidak bisa menurunkan di tempat jauh, kecuali lewat rel atau pesawat.
                if self.can_drop(id, at) {
                    self.airdrop(id, at);
                } else if let Some(end) = self.tunnel_end(id, at) {
                    self.crawl(id, end);
                } else {
                    self.depart(id, at);
                }
            } else if let Some((row, at)) = self.units.row(id).zip(at) {
                self.order_landing(row, at, false, &mut Vec::new());
            } else if id.is_building() {
                self.vacate(id, Some(player));
            } else {
                self.unload(id);
            }
        }
    }

    /// Unit milik pemain ini, tanpa ganda dan terurut menurut ID.
    fn own_rows(&self, player: u8, mut ids: Vec<EntityId>) -> Vec<usize> {
        ids.sort_unstable();
        ids.dedup();
        let rows = ids.into_iter().filter_map(|id| self.units.row(id));
        rows.filter(|row| self.units.owner[*row] == player && self.units.hp[*row] > 0 && self.units.is_out(*row))
            .collect()
    }

    pub(crate) fn own_building(&self, player: u8, id: EntityId) -> Option<usize> {
        self.buildings.row(id).filter(|row| self.buildings.owner[*row] == player)
    }

    pub(crate) fn has_seen(&self, player: u8, id: EntityId) -> bool {
        // Tanpa kabut, semuanya dikenal.
        let known = |row: usize| !self.fog.is_on() || self.buildings.seen[row] & (1 << player) != 0;
        self.buildings.row(id).is_some_and(known)
    }

    /// Memberi tugas sekarang, atau setelah tugas sebelumnya selesai.
    pub(crate) fn give(&mut self, row: usize, step: Step, queued: bool) {
        let busy = self.units.task[row] != Task::Idle;
        // Pekerja yang sedang memanen tidak pernah selesai sendiri, jadi antreannya langsung mulai.
        let endless = match self.units.task[row] {
            Task::Work => self.is_gathering(row),
            Task::Trade | Task::Collect => true,
            _ => false,
        };
        if queued && busy && !endless {
            if self.unit_queues[row].len() < QUEUE_LIMIT {
                self.unit_queues[row].push(step);
            }
            return;
        }
        if !queued {
            self.unit_queues[row].clear();
        }
        self.units.begin(row, step);
    }

    /// Tugas berikutnya dari antrean, atau menganggur.
    pub(crate) fn next_step(&mut self, row: usize) {
        self.units.idle(row);
        while !self.unit_queues[row].is_empty() {
            let step = self.unit_queues[row].remove(0);
            if let Some(step) = self.renewed(row, step) {
                self.units.begin(row, step);
                return;
            }
        }
    }

    /// Tempat kerja di air bisa baru terjangkau setelah pekerjaan sebelumnya selesai, misalnya bagian
    /// tengah jembatan. `None` kalau tetap tidak terjangkau.
    fn renewed(&self, row: usize, step: Step) -> Option<Step> {
        let site = if step.task == Task::Work { self.buildings.row(EntityId(step.site)) } else { None };
        let Some(site) = site.filter(|site| self.is_over_water(*site)) else { return Some(step) };
        let spots = self.work_spots(site);
        let cell = spots[self.nearest_spot(row, &spots)?];
        Some(Step { goal: cell, slot: self.map.cell_center(cell), ..step })
    }

    /// Unit sampai di tempat berdirinya.
    pub(crate) fn arrive(&mut self, row: usize) {
        match self.units.task[row] {
            Task::Work | Task::Board | Task::Fish | Task::Collect => self.units.halt(row),
            Task::Trade => self.unload_goods(row),
            Task::Land => self.come_ashore(row),
            Task::Settle => self.pitch_camp(row),
            Task::Sabotage => self.halt_site(row),
            Task::Idle => {
                let home = (self.units.home_x[row], self.units.home_y[row]);
                self.units.idle(row);
                (self.units.home_x[row], self.units.home_y[row]) = home;
            }
            _ => self.next_step(row),
        }
    }

    /// Perintah jalan. Nelayan yang diarahkan ke ikan menangkapnya, dan kapal bermuatan yang diarahkan ke
    /// daratan menurunkan muatannya di sana.
    pub(crate) fn order_go(&mut self, rows: &[usize], at: (i32, i32), task: Task, queued: bool) {
        let mut berths = Vec::new();
        let mut walkers = Vec::with_capacity(rows.len());
        for &row in rows {
            let loaded = queued || self.load_of(self.units.id(row)) > 0;
            if !self.order_fish(row, at, queued) && !(loaded && self.order_landing(row, at, queued, &mut berths)) {
                walkers.push(row);
            }
        }
        self.order_move(&walkers, at, task, queued);
    }

    /// Unit yang tidak bisa mencapai titik ini berhenti di petak terdekat yang terjangkau.
    pub(crate) fn order_move(&mut self, rows: &[usize], (x, y): (i32, i32), task: Task, queued: bool) {
        let Some(wanted) = self.map.cell_at(x, y) else { return };
        let mut waiting = rows.to_vec();
        while let Some(&first) = waiting.first() {
            let (travel, region) = (self.travel_of(first), self.region_of(first));
            let same = |row: &mut usize| self.travel_of(*row) == travel && self.region_of(*row) == region;
            let group: Vec<usize> = waiting.extract_if(.., same).collect();
            if let Some(goal) = self.map.lane(travel).nearest_in(region, wanted) {
                self.order_group(group, travel, goal, task, queued);
            }
        }
    }

    /// Satu kelompok yang bergerak di lajur dan daerah yang sama.
    fn order_group(&mut self, mut rows: Vec<usize>, travel: Travel, goal: u32, task: Task, queued: bool) {
        let mut cells = std::mem::take(&mut self.cells);
        let first = rows[0];
        let formation = self.units.formation[first];
        // Kotak berdiri rapat: kuat bertahan, tetapi satu percikan mengenai lebih banyak unit.
        let tight = formation == Formation::Box;
        self.formation_cells(travel, goal, &rows, formation, &mut cells);
        let (goal_x, goal_y) = self.map.cell_center(goal);
        let farthest = cells.iter().map(|cell| {
            let (x, y) = self.map.cell_center(*cell);
            length(x - goal_x, y - goal_y)
        });
        let near = farthest.max().unwrap_or(0) + 2 * TILE;

        // Tempat berdiri dibagi baris demi baris menurut posisi sekarang, jadi unit yang di kiri tetap
        // di kiri dan jarang saling memotong jalan. Nomor petak sudah terurut menurut baris.
        cells.sort_unstable();
        rows.sort_unstable_by_key(|row| (self.units.y[*row], *row));
        let size = u32::from(self.map.size());
        let mut remaining = &mut rows[..];
        for line in cells.chunk_by(|a, b| a / size == b / size) {
            let (now, rest) = remaining.split_at_mut(line.len().min(remaining.len()));
            now.sort_unstable_by_key(|row| (self.units.x[*row], *row));
            for (&row, &cell) in now.iter().zip(line) {
                let mut slot = self.map.cell_center(cell);
                if tight {
                    let pulled = (goal_x + (slot.0 - goal_x) * 3 / 4, goal_y + (slot.1 - goal_y) * 3 / 4);
                    slot = if self.map.lane(travel).is_free_at(pulled.0, pulled.1) { pulled } else { slot };
                }
                self.give(row, Step { task, site: NONE, goal, slot, near }, queued);
            }
            remaining = rest;
        }
        self.cells = cells;
    }

    /// Tempat berdiri untuk sekelompok unit di sekitar tujuan (`TMP-4`).
    fn formation_cells(&mut self, travel: Travel, goal: u32, rows: &[usize], formation: Formation, out: &mut Vec<u32>) {
        let count = rows.len();
        let (lane, flow) = (self.map.lane(travel), &mut self.flow[travel as usize]);
        if formation == Formation::Box || count < 3 {
            flow.nearest_cells(lane, goal, count, out);
            return;
        }
        // Petak di sekitar tujuan yang benar-benar terhubung, dari yang terdekat.
        let mut near = Vec::new();
        flow.nearest_cells(lane, goal, count * 6 + 30, &mut near);
        out.clear();
        if formation == Formation::Spread {
            let even = |cell: &u32| {
                let ((x, y), (gx, gy)) = (self.map.cell_xy(*cell), self.map.cell_xy(goal));
                (x - gx) % 2 == 0 && (y - gy) % 2 == 0
            };
            out.extend(near.iter().copied().filter(even).take(count));
        } else {
            let (gx, gy) = self.map.cell_center(goal);
            let sum = rows.iter().fold((0_i64, 0_i64), |sum, row| {
                (sum.0 + i64::from(self.units.x[*row]), sum.1 + i64::from(self.units.y[*row]))
            });
            let way = (gx - (sum.0 / count as i64) as i32, gy - (sum.1 / count as i64) as i32);
            let ahead = match crate::avoid::resize(way, length(way.0, way.1), TILE) {
                (0, 0) => (0, TILE),
                ahead => ahead,
            };
            // Baris sepanjang tiga kali kedalamannya, menghadap arah jalan.
            let width = ((count * 3) as u32).isqrt().max(3).min(count as u32).cast_signed();
            let mut open = near.clone();
            open.sort_unstable();
            for index in 0..count as i32 {
                let (back, side) = (index / width, 2 * (index % width) - (width - 1));
                let x = gx - ahead.1 * side / 2 - ahead.0 * back;
                let y = gy + ahead.0 * side / 2 - ahead.1 * back;
                if let Some(cell) =
                    self.map.cell_at(x, y).filter(|cell| open.binary_search(cell).is_ok() && !out.contains(cell))
                {
                    out.push(cell);
                }
            }
        }
        for cell in near {
            if out.len() >= count {
                break;
            }
            if !out.contains(&cell) {
                out.push(cell);
            }
        }
    }

    fn order_build(&mut self, player: u8, units: Vec<EntityId>, kind: BuildingKind, (x, y): (i32, i32), queued: bool) {
        let mut rows = self.own_rows(player, units);
        rows.retain(|row| self.can_raise(*row, kind));
        let cost = self.building_cost_at(player, kind, Some((x, y)));
        let fits = self.order_fits(player, kind, Some((x, y)), false);
        if rows.is_empty() || !self.can_place(player, kind, x, y) || !self.players[usize::from(player)].can_pay(&cost) {
            return;
        }
        if let Some(id) = self.place_building(player, kind, x, y, false) {
            self.players[usize::from(player)].pay(&cost);
            self.players[usize::from(player)].razed &= !(1 << kind as u32);
            if let Some(row) = self.buildings.row(id) {
                (self.buildings.paid[row], self.buildings.fits[row]) = (cost, fits);
            }
            self.order_work(player, &rows, id, queued);
        }
    }

    pub(crate) fn is_worker(&self, row: usize) -> bool {
        self.tables.kinds[usize::from(self.units.kind[row])].class == kala_data::UnitClass::Civ
    }

    /// Pekerja yang sudah ditempatkan di bangunan ini, termasuk yang masih di jalan.
    pub(crate) fn staff(&self, building: u32) -> usize {
        let units = &self.units;
        units.rows().filter(|row| units.task[*row] == Task::Work && units.site[*row] == building).count()
    }

    pub(crate) fn order_work(&mut self, player: u8, rows: &[usize], building: EntityId, queued: bool) {
        let Some(site) = self.own_building(player, building) else { return };
        let def = self.def_of(site);
        let needs_hands = !self.buildings.done[site] || self.buildings.hp[site] < self.building_max_hp(site);
        // Membangun boleh ramai-ramai, memanen dibatasi jumlah tempat.
        let room = if needs_hands { usize::MAX } else { usize::from(def.workers) };
        let mut spots = self.work_spots(site);
        let over_water = self.is_over_water(site);
        let Some(door) = self.map.cell(self.buildings.x[site], self.buildings.y[site]) else { return };
        let mut staff = self.staff(building.0);
        for &row in rows {
            let already = self.units.task[row] == Task::Work && self.units.site[row] == building.0;
            if !self.can_serve(row, site) || (already && !queued) || staff >= room {
                continue;
            }
            let cell = match self.nearest_spot(row, &spots) {
                Some(index) => spots.swap_remove(index),
                // Tempat berdirinya dicari lagi saat gilirannya tiba.
                None if queued && over_water => door,
                None => continue,
            };
            let slot = self.map.cell_center(cell);
            self.give(row, Step { task: Task::Work, site: building.0, goal: cell, slot, near: 3 * TILE }, queued);
            staff += 1;
        }
    }

    /// Bangunan ini berdiri di air dan dikerjakan dari pantai.
    pub(crate) fn is_over_water(&self, site: usize) -> bool {
        let def = self.def_of(site);
        let mut cells = self.buildings.footprint(site).filter_map(|(x, y)| self.map.cell(x, y));
        !def.on.is_empty() || !def.is_open() && cells.any(|cell| self.is_water(cell))
    }

    /// Tempat berdiri yang paling dekat dengan unit ini dan bisa dicapainya.
    pub(crate) fn nearest_spot(&self, row: usize, spots: &[u32]) -> Option<usize> {
        let here = (self.units.x[row], self.units.y[row]);
        let region = self.region_of(row);
        let near = spots.iter().enumerate().filter(|(_, cell)| {
            let there = self.map.region(**cell);
            region == NO_REGION || there == NO_REGION || there == region
        });
        let distance = |cell: u32| {
            let (x, y) = self.map.cell_center(cell);
            (length(x - here.0, y - here.1), cell)
        };
        near.min_by_key(|(_, cell)| distance(**cell)).map(|(index, _)| index)
    }

    /// Daratan terdekat dari tapak di air, mulai dari yang paling dekat.
    pub(crate) fn shore_spots(&self, corner: (i32, i32), size: u8) -> Vec<u32> {
        let half = i32::from(size) / 2;
        let center = (corner.0 + half, corner.1 + half);
        let reach = self.tables.data.rules.naval.shore_reach + half;
        let mut cells: Vec<u32> = self.map.disc(center, reach).filter(|cell| self.map.is_free(*cell)).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = self.map.cell_xy(*cell);
            ((x - center.0).pow(2) + (y - center.1).pow(2), *cell)
        });
        cells.truncate(SHORE_SPOTS);
        cells
    }

    /// Tempat berdiri pekerja: di dalam lahan, atau mengelilingi bangunan.
    pub(crate) fn work_spots(&self, site: usize) -> Vec<u32> {
        let (corner, size) = ((self.buildings.x[site], self.buildings.y[site]), self.buildings.size[site]);
        if self.is_over_water(site) {
            return self.shore_spots(corner, size);
        }
        let open = self.def_of(site).is_open();
        let id = self.buildings.id(site).0;
        let ring = footprint((corner.0 - 1, corner.1 - 1), size + 2);
        let cells = ring
            .filter_map(|(x, y)| self.map.cell(x, y))
            .filter(|cell| self.map.is_free(*cell) && (open == (self.map.building_at(*cell) == Some(id))));
        let mut cells: Vec<u32> = cells.collect();
        // Satu petak untuk satu pekerja selama masih ada yang kosong.
        let taken = |cell: &u32| {
            let slot = self.map.cell_center(*cell);
            self.units.rows().any(|row| {
                self.units.task[row] == Task::Work
                    && self.units.site[row] == id
                    && if self.units.goal[row] == NO_GOAL {
                        self.map.cell_at(self.units.x[row], self.units.y[row]) == Some(*cell)
                    } else {
                        (self.units.slot_x[row], self.units.slot_y[row]) == slot
                    }
            })
        };
        let all = cells.clone();
        cells.retain(|cell| !taken(cell));
        // Kalau penuh, pekerja berbagi tempat dan kisi saling menghindar yang mengaturnya.
        cells.extend(all);
        cells
    }
}
