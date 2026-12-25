//! Membangun, melatih, meriset, dan naik zaman (langkah 3 §12.4).

use crate::avoid::length;
use crate::buildings::{Job, JobKind};
use crate::tables::Kind;
use crate::units::{NONE, Task};
use crate::world::{Event, World};
use kala_data::{BuildingKind, Cost, EntityId, TICKS_PER_SECOND, TILE, TimeOf, UnitClass};

impl World {
    /// Harga melatih satu unit sekarang. Pekerja makin mahal menurut jumlahnya (`EKO-2`).
    #[must_use]
    pub fn unit_cost(&self, player: u8, kind: u8) -> Cost {
        let unit = &self.tables.kinds[usize::from(kind)];
        let rules = &self.tables.data.rules;
        if unit.class == UnitClass::Civ {
            let workers = self.players[usize::from(player)].workers + self.workers_in_training(player);
            return Cost { food: rules.worker_cost_base + rules.worker_cost_step * workers, ..Cost::default() };
        }
        self.drafted(player, kind, self.priced(kind, 1))
    }

    /// Harga beberapa unit menurut zamannya (§3.4). Energi tidak ikut dikalikan (§5.2).
    fn priced(&self, kind: u8, count: i32) -> Cost {
        let unit = &self.tables.kinds[usize::from(kind)];
        let scaled = unit.cost.scaled(i64::from(count * self.tables.data.age(unit.age).unit_cost), 1000);
        Cost { energy: unit.cost.energy * count, ..scaled }
    }

    /// Harga melatih unit ini di bangunan itu. Pasukan payung lebih mahal (`TMP-10`).
    #[must_use]
    pub fn unit_cost_at(&self, player: u8, building: BuildingKind, kind: u8) -> Cost {
        let cost = self.unit_cost(player, kind);
        let class = self.tables.kinds[usize::from(kind)].class;
        self.tables.building(building).drops(class).map_or(cost, |drop| cost.scaled(i64::from(drop.cost_percent), 100))
    }

    fn workers_in_training(&self, player: u8) -> i32 {
        let jobs = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        let jobs = jobs.flat_map(|row| self.building_queues[row].iter());
        let workers = jobs.filter(|job| match job.what {
            JobKind::Train(kind) => self.tables.kinds[usize::from(kind)].class == UnitClass::Civ,
            _ => false,
        });
        workers.count() as i32
    }

    /// Unit yang bisa dilatih di bangunan ini sekarang.
    #[must_use]
    pub fn trainable(&self, player: u8, building: BuildingKind) -> Vec<u8> {
        let state = &self.players[usize::from(player)];
        let def = self.tables.building(building);
        let all = &self.tables.data.units;
        // Unit pendukung lama tidak ditawarkan lagi setelah penggantinya terbuka.
        let retired = |id: &str| all.iter().any(|unit| unit.offered && unit.age <= state.age && unit.replaces == id);
        let fits = all.iter().enumerate().filter(|(_, unit)| {
            unit.offered
                && if unit.at.is_empty() {
                    def.trains.contains(&unit.class) || def.drops(unit.class).is_some()
                } else {
                    unit.at.contains(&building)
                }
                && (!def.machines || unit.is_machine() || unit.class == UnitClass::Sup)
                && if unit.side {
                    // Pilihan samping tetap ada setelah lini utamanya naik (`ZMN-2`).
                    unit.age <= state.lines[unit.class as usize]
                } else if unit.class.has_line() && !unit.unarmed {
                    state.lines[unit.class as usize] == unit.age
                } else {
                    unit.age <= state.age && !retired(&unit.id)
                }
        });
        fits.map(|(index, _)| index as u8).collect()
    }

    /// Unit yang bisa dilatih di satu bangunan. Kapal besar hanya kalau laut dalamnya dekat.
    pub(crate) fn trainable_at(&self, player: u8, row: usize) -> Vec<u8> {
        let mut kinds = self.trainable(player, self.buildings.kind[row]);
        let shape = self.buildings.shape_of(row);
        kinds.retain(|kind| {
            let water = self.tables.kinds[usize::from(*kind)].travel.is_water();
            !water || self.launch_cell(row, *kind, (shape.x, shape.y)).is_some()
        });
        kinds
    }

    /// Riset yang tersedia di bangunan ini dan belum dimiliki atau diantrekan.
    #[must_use]
    pub fn researchable(&self, player: u8, building: BuildingKind) -> Vec<u8> {
        let state = &self.players[usize::from(player)];
        let techs = self.tables.data.techs.iter().enumerate();
        let fits = techs.filter(|(index, tech)| {
            tech.offered
                && tech.at == building
                && tech.age <= state.age
                && !state.knows(*index)
                && !self.is_queued(player, JobKind::Research(*index as u8))
        });
        fits.map(|(index, _)| index as u8).collect()
    }

    /// Peningkatan lini yang bisa dibeli untuk kelas ini: nomor unit barunya (`ZMN-2`).
    #[must_use]
    pub fn upgrade_for(&self, player: u8, class: UnitClass) -> Option<u8> {
        let state = &self.players[usize::from(player)];
        let line = state.lines[class as usize];
        let best = self.tables.data.unit_in_line(class, state.age)?;
        let unit = &self.tables.data.units[usize::from(best)];
        (class.has_line()
            && line > 0
            && unit.age > line
            && unit.offered
            && !self.is_queued(player, JobKind::Upgrade(class, best)))
        .then_some(best)
    }

    #[must_use]
    pub fn upgrade_cost(&self, kind: u8) -> Cost {
        self.priced(kind, self.tables.data.rules.upgrade_cost_units)
    }

    /// Biaya naik ke zaman berikutnya, setelah potongan untuk yang tertinggal (`ZMN-4`).
    /// `None` kalau sudah di zaman tertinggi atau risetnya sedang berjalan.
    #[must_use]
    pub fn advance_cost(&self, player: u8) -> Option<Cost> {
        let age = self.players[usize::from(player)].age;
        if age >= self.last_age || self.is_queued(player, JobKind::AdvanceAge) {
            return None;
        }
        let rules = &self.tables.data.rules;
        let ahead = self.players.iter().filter(|other| !other.defeated && other.age > age).count() as i32;
        let discount = (rules.catch_up_percent * ahead).min(rules.catch_up_max);
        Some(self.scholarly(player, self.tables.data.age(age + 1).cost.scaled(i64::from(100 - discount), 100)))
    }

    fn is_queued(&self, player: u8, what: JobKind) -> bool {
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        own.flat_map(|row| self.building_queues[row].iter()).any(|job| job.what == what)
    }

    /// Bangunan sendiri yang sudah jadi dan masih punya tempat di antreannya.
    fn workshop(&self, player: u8, id: EntityId) -> Option<usize> {
        let limit = usize::from(self.tables.data.rules.queue_limit);
        self.own_building(player, id).filter(|row| {
            self.buildings.done[*row] && self.buildings.hp[*row] > 0 && self.building_queues[*row].len() < limit
        })
    }

    fn enqueue(&mut self, player: u8, row: usize, what: JobKind, ticks: u32, cost: Cost) {
        if self.players[usize::from(player)].pay(&cost) {
            if self.building_queues[row].is_empty() {
                self.buildings.progress[row] = 0;
            }
            self.building_queues[row].push(Job { what, ticks, paid: cost });
        }
    }

    pub(crate) fn order_train(&mut self, player: u8, building: EntityId, kind: u8) {
        let Some(row) = self.workshop(player, building) else { return };
        if !self.trainable_at(player, row).contains(&kind) {
            return;
        }
        let seconds = self.tables.kinds[usize::from(kind)].train_seconds;
        let ticks = self.tables.duration(seconds, TimeOf::Training, self.players[usize::from(player)].perks());
        let ticks = self.drilled(row, ticks);
        let cost = self.unit_cost_at(player, self.buildings.kind[row], kind);
        self.enqueue(player, row, JobKind::Train(kind), ticks, cost);
    }

    pub(crate) fn order_research(&mut self, player: u8, building: EntityId, tech: u8) {
        let Some(row) = self.workshop(player, building) else { return };
        if !self.researchable(player, self.buildings.kind[row]).contains(&tech) {
            return;
        }
        let (cost, seconds) = (self.research_cost(player, tech), self.tables.data.techs[usize::from(tech)].seconds);
        let ticks = self.tables.duration(seconds, TimeOf::Research, self.players[usize::from(player)].perks());
        self.enqueue(player, row, JobKind::Research(tech), ticks, cost);
    }

    pub(crate) fn order_advance(&mut self, player: u8, building: EntityId) {
        let Some(row) = self.workshop(player, building) else { return };
        let Some(cost) = self.advance_cost(player).filter(|_| self.buildings.kind[row] == BuildingKind::TownCenter)
        else {
            return;
        };
        let state = &self.players[usize::from(player)];
        let seconds = self.tables.data.age(state.age + 1).research_seconds;
        let ticks = self.tables.duration(seconds, TimeOf::Research, state.perks());
        self.enqueue(player, row, JobKind::AdvanceAge, ticks, cost);
    }

    pub(crate) fn order_upgrade(&mut self, player: u8, building: EntityId, class: UnitClass) {
        let Some(row) = self.workshop(player, building) else { return };
        let trains = self.tables.building(self.buildings.kind[row]).trains.contains(&class);
        let Some(kind) = self.upgrade_for(player, class).filter(|_| trains) else { return };
        let perks = self.players[usize::from(player)].perks();
        let ticks = self.tables.duration(self.tables.data.rules.upgrade_seconds, TimeOf::Research, perks);
        self.enqueue(player, row, JobKind::Upgrade(class, kind), ticks, self.upgrade_cost(kind));
    }

    pub(crate) fn cancel_job(&mut self, player: u8, building: EntityId, index: u8) {
        let Some(row) = self.own_building(player, building) else { return };
        if !self.buildings.done[row] {
            // Tapak yang belum jadi dibongkar dan biayanya kembali penuh.
            let kind = self.buildings.kind[row];
            self.remove_building(row);
            let cost = self.refund(player, kind);
            self.players[usize::from(player)].receive(&cost);
            return;
        }
        if usize::from(index) < self.building_queues[row].len() {
            let job = self.building_queues[row].remove(index.into());
            self.players[usize::from(player)].receive(&job.paid);
            if index == 0 {
                self.buildings.progress[row] = 0;
            }
        }
    }

    pub(crate) fn run_production(&mut self) {
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] {
                continue;
            }
            if self.crew[row] > 0 {
                self.build_or_repair(row);
            }
            if !self.buildings.done[row] || self.buildings.hp[row] <= 0 {
                continue;
            }
            let Some(job) = self.building_queues[row].first().copied() else { continue };
            self.buildings.progress[row] = (self.buildings.progress[row] + 1).min(job.ticks);
            if self.buildings.progress[row] >= job.ticks && self.finish_job(row, job.what) {
                self.building_queues[row].remove(0);
                self.buildings.progress[row] = 0;
            }
        }
    }

    fn build_or_repair(&mut self, row: usize) {
        let full = self.building_max_hp(row);
        let hands = i32::from(self.crew[row]);
        let rules = &self.tables.data.rules;
        // Pekerja kedua dan seterusnya menambah lebih sedikit. Satuannya persen-tick.
        let effort = 100 + rules.extra_builder_percent * (hands - 1);
        if self.buildings.done[row] {
            if self.buildings.hp[row] < full && self.tick.is_multiple_of(TICKS_PER_SECOND) {
                let gain = (i64::from(full) * i64::from(rules.repair_per_mille * effort) / 100_000).max(1) as i32;
                self.buildings.hp[row] = (self.buildings.hp[row] + gain).min(full);
                if self.buildings.hp[row] == full {
                    self.release_builders(row);
                }
            }
            return;
        }
        let needed = self.tables.building(self.buildings.kind[row]).build_seconds * 100 * TICKS_PER_SECOND as i32;
        let before = self.buildings.work[row];
        self.buildings.work[row] = (before + effort).min(needed);
        // HP tumbuh dari sepersepuluh sampai penuh mengikuti kemajuan pembangunan.
        let grown = |work: i32| full / 10 + (i64::from(full - full / 10) * i64::from(work) / i64::from(needed)) as i32;
        self.buildings.hp[row] = (self.buildings.hp[row] + grown(self.buildings.work[row]) - grown(before)).min(full);
        if self.buildings.work[row] == needed {
            self.finish_building(row);
            self.release_builders(row);
        }
    }

    /// Setelah selesai, pembangun langsung bekerja di bangunan itu sebanyak tempat yang ada.
    fn release_builders(&mut self, row: usize) {
        let id = self.buildings.id(row).0;
        let mut room = self.tables.building(self.buildings.kind[row]).workers;
        for unit in 0..self.units.len() {
            if !self.units.alive[unit] || self.units.task[unit] != Task::Work || self.units.site[unit] != id {
                continue;
            }
            if room > 0 && self.unit_queues[unit].is_empty() {
                room -= 1;
            } else {
                self.next_step(unit);
            }
        }
    }

    /// Menyelesaikan satu pekerjaan. `false` berarti menunggu, misalnya karena populasi penuh.
    fn finish_job(&mut self, row: usize, what: JobKind) -> bool {
        let owner = self.buildings.owner[row];
        let player = usize::from(owner);
        match what {
            JobKind::Train(kind) => {
                let Kind { class, population: needed, .. } = self.tables.kinds[usize::from(kind)];
                let waits = self.tables.building(self.buildings.kind[row]).drops(class).is_some();
                let cell = self.launch_cell(row, kind, self.gathering_point(row));
                let full = self.players[player].population + needed > self.players[player].population_cap;
                if needed > 0 && full || cell.is_none() || waits && !self.has_room(self.buildings.id(row), needed) {
                    return false;
                }
                self.players[player].population += needed;
                if waits {
                    self.enlist(row, kind);
                } else if let Some(cell) = cell {
                    self.muster(row, kind, cell);
                }
            }
            JobKind::Research(tech) => {
                self.players[player].techs |= 1 << tech;
                self.refresh_fighters(player);
                self.events.push(Event::Researched { player: owner, tech });
            }
            JobKind::AdvanceAge => self.advance_age(owner),
            JobKind::Upgrade(class, kind) => {
                self.players[player].lines[class as usize] = self.tables.kinds[usize::from(kind)].age;
                self.events.push(Event::Upgraded { player: owner, unit: kind });
            }
        }
        true
    }

    pub(crate) fn refresh_fighters(&mut self, player: usize) {
        self.players[player].fighters = self.tables.fighters(self.players[player].perks());
    }

    pub(crate) fn advance_age(&mut self, owner: u8) {
        self.raise_age(owner);
        self.events.push(Event::Advanced { player: owner, age: self.players[usize::from(owner)].age });
    }

    /// Bangunan ikut menguat, jadi persentase HP-nya dipertahankan.
    pub(crate) fn raise_age(&mut self, owner: u8) {
        let own: Vec<usize> = self.buildings.rows().filter(|row| self.buildings.owner[*row] == owner).collect();
        let before: Vec<i32> = own.iter().map(|row| self.building_max_hp(*row)).collect();
        self.players[usize::from(owner)].age += 1;
        self.players[usize::from(owner)].aged = self.tick;
        for (row, before) in own.into_iter().zip(before) {
            let after = self.building_max_hp(row);
            self.buildings.hp[row] = (i64::from(self.buildings.hp[row]) * i64::from(after) / i64::from(before)) as i32;
        }
        self.redraw_borders();
    }

    /// Titik kumpul bangunan ini, atau titik di depan pintunya.
    fn gathering_point(&self, row: usize) -> (i32, i32) {
        let shape = self.buildings.shape_of(row);
        let rally = (self.buildings.rally_x[row], self.buildings.rally_y[row]);
        if rally.0 >= 0 { rally } else { (shape.x, shape.y + shape.half + TILE) }
    }

    /// Petak tempat unit baru muncul: di tepi bangunan, atau di perairan terdekat untuk kapal.
    fn launch_cell(&self, row: usize, kind: u8, toward: (i32, i32)) -> Option<u32> {
        let travel = self.tables.kinds[usize::from(kind)].travel;
        let shape = self.buildings.shape_of(row);
        let start = self.map.cell_at(shape.x, shape.y)?;
        if !travel.is_water() {
            return self.open_cell_near(travel, self.region_at(travel, (shape.x, shape.y)), start, toward);
        }
        let waters = self.tables.building(self.buildings.kind[row]).beside.as_ref().map_or(0, |beside| beside.waters);
        let lane = self.map.lane(travel);
        let naval = &self.tables.data.rules.naval;
        let radius = i32::from(self.buildings.size[row]) / 2 + naval.launch_radius;
        let wide = |cell: &u32| lane.is_free(*cell) && lane.area(lane.region(*cell)).cast_signed() >= waters;
        lane.disc(lane.cell_xy(start), radius).filter(wide).min_by_key(|cell| {
            let (x, y) = lane.cell_center(*cell);
            let gap = (shape.distance((x, y)) / TILE - naval.launch_gap).abs();
            (gap, length(x - toward.0, y - toward.1), *cell)
        })
    }

    /// Unit baru muncul, lalu menuju titik kumpul. Tanpa titik kumpul, nelayan langsung mencari ikan,
    /// karavan mencari rute, dan pedagang mencari barang langka.
    fn muster(&mut self, row: usize, kind: u8, cell: u32) {
        let owner = self.buildings.owner[row];
        let rally = (self.buildings.rally_x[row], self.buildings.rally_y[row]);
        let (x, y) = self.map.cell_center(cell);
        let Some(id) = self.spawn(kind, owner, x, y) else { return };
        let Some(unit) = self.units.row(id) else { return };
        if rally.0 < 0 {
            let _ = self.seek_fish(unit) || self.seek_route(unit) || self.seek_good(unit);
            return;
        }
        let site = self.map.cell_at(rally.0, rally.1).and_then(|cell| self.map.building_at(cell)).map(EntityId);
        if let Some(site) = site.filter(|site| self.is_worker(unit) && self.own_building(owner, *site).is_some()) {
            self.order_work(owner, &[unit], site, false);
        }
        if let Some(site) = site {
            self.order_route(owner, &[unit], site, false);
        }
        if self.units.task[unit] == Task::Idle {
            self.order_go(&[unit], rally, Task::Move, false);
        }
    }

    /// Unit lini lama di wilayah sendiri naik ke lini baru dalam 20 detik (`ZMN-2`).
    pub(crate) fn refit_units(&mut self) {
        let spread = self.tables.data.rules.upgrade_spread_seconds.cast_unsigned() as usize;
        for row in 0..self.units.len() {
            if !self.units.alive[row] || self.units.hp[row] <= 0 {
                continue;
            }
            let (owner, kind) = (self.units.owner[row], self.units.kind[row]);
            let Some(new) = self.newer_line(owner, kind) else { continue };
            let here = (self.units.x[row], self.units.y[row]);
            // Kapal besar hanya muat di laut dalam, jadi kapal kecil menunggu sampai ada di sana.
            let floats = self.map.lane(self.tables.kinds[usize::from(new)].travel).is_free_at(here.0, here.1);
            if !floats || !self.in_territory(owner, here) {
                continue;
            }
            // Gilirannya berbeda-beda supaya pasukan tidak berubah serentak, tetapi selesai tepat waktu.
            self.units.refit[row] += 1;
            if usize::from(self.units.refit[row]) <= row % spread {
                continue;
            }
            let fighters = &self.players[usize::from(owner)].fighters;
            let rank = usize::from(self.units.rank[row]);
            let (old, now) = (fighters[usize::from(kind)].hp[rank], fighters[usize::from(new)].hp[rank]);
            self.units.hp[row] = (i64::from(self.units.hp[row]) * i64::from(now) / i64::from(old)).max(1) as i32;
            (self.units.kind[row], self.units.refit[row]) = (new, 0);
        }
    }

    fn newer_line(&self, owner: u8, kind: u8) -> Option<u8> {
        let unit = &self.tables.kinds[usize::from(kind)];
        let line = self.players[usize::from(owner)].lines[unit.class as usize];
        let leads = self.tables.data.units[usize::from(kind)].fits_line();
        (unit.class.has_line() && leads && line > unit.age)
            .then(|| self.tables.data.unit_in_line(unit.class, line))
            .flatten()
    }

    /// Tabib menyembuhkan kawan yang terluka di sekitarnya, sekali per detik.
    pub(crate) fn heal_units(&mut self) {
        for row in 0..self.units.len() {
            if !self.units.is_out(row) {
                continue;
            }
            let Some(heal) = self.tables.data.units[usize::from(self.units.kind[row])].heal else { continue };
            let owner = self.units.owner[row];
            if heal.machines && !heal.is_special() {
                self.repair_nearby(row, heal.radius);
            }
            let here = (self.units.x[row], self.units.y[row]);
            let missing = |world: &Self, other: usize| {
                let fighter = &world.players[usize::from(owner)].fighters[usize::from(world.units.kind[other])];
                fighter.hp[usize::from(world.units.rank[other])] - world.units.hp[other]
            };
            let mut worst = (0, NONE);
            self.grid.around(
                here,
                heal.radius * TILE,
                |other| {
                    let away = (self.units.x[other] - here.0, self.units.y[other] - here.1);
                    let near = crate::avoid::length(away.0, away.1) <= heal.radius * TILE;
                    let Kind { machine, travel, .. } = self.tables.kinds[usize::from(self.units.kind[other])];
                    let fits = heal.treats(machine, travel);
                    if near && fits && self.units.owner[other] == owner && self.units.hp[other] > 0 && other != row {
                        let gap = missing(self, other);
                        if gap > worst.0 {
                            worst = (gap, other as u32);
                        }
                    }
                },
                |_| false,
            );
            if worst.1 != NONE {
                self.units.hp[worst.1 as usize] += heal.hp_per_second.min(worst.0);
            }
        }
        self.treat_guests();
        self.treat_patients();
    }

    /// Kendaraan yang merawat, misalnya Kapal Induk, juga merawat semua muatannya.
    fn treat_guests(&mut self) {
        for row in 0..self.units.len() {
            if !self.units.alive[row] || self.units.inside[row] == NONE {
                continue;
            }
            let Some(host) = self.units.row(EntityId(self.units.inside[row])) else { continue };
            let Some(heal) = self.tables.data.units[usize::from(self.units.kind[host])].heal else { continue };
            let kind = usize::from(self.units.kind[row]);
            if heal.treats(self.tables.kinds[kind].machine, self.tables.kinds[kind].travel) {
                let fighter = &self.players[usize::from(self.units.owner[row])].fighters[kind];
                let full = fighter.hp[usize::from(self.units.rank[row])];
                self.units.hp[row] = (self.units.hp[row] + heal.hp_per_second).min(full);
            }
        }
    }

    /// Insinyur memperbaiki bangunan terdekat yang rusak, secepat satu pekerja.
    fn repair_nearby(&mut self, row: usize, radius: i32) {
        let here = (self.units.x[row], self.units.y[row]);
        let damaged = self.buildings.rows().filter(|site| {
            self.buildings.owner[*site] == self.units.owner[row]
                && self.buildings.done[*site]
                && (1..self.building_max_hp(*site)).contains(&self.buildings.hp[*site])
        });
        let near = damaged.map(|site| (self.buildings.shape_of(site).distance(here), site));
        if let Some((_, site)) = near.filter(|(distance, _)| *distance <= radius * TILE).min() {
            let full = self.building_max_hp(site);
            let gain = (i64::from(full) * i64::from(self.tables.data.rules.repair_per_mille) / 1000).max(1) as i32;
            self.buildings.hp[site] = (self.buildings.hp[site] + gain).min(full);
        }
    }

    /// Rumah Sakit merawat semua orang yang terluka di sekitarnya (§4.5).
    fn treat_patients(&mut self) {
        for site in 0..self.buildings.len() {
            if !self.buildings.alive[site] || !self.buildings.done[site] || self.buildings.hp[site] <= 0 {
                continue;
            }
            let Some(heal) = self.tables.building(self.buildings.kind[site]).heal else { continue };
            let owner = self.buildings.owner[site];
            let shape = self.buildings.shape_of(site);
            let gain = self.tables.powered(heal.hp_per_second, self.players[usize::from(owner)].age);
            for row in 0..self.units.len() {
                let patient = self.units.is_out(row) && self.units.owner[row] == owner && self.units.hp[row] > 0;
                if !patient || shape.distance((self.units.x[row], self.units.y[row])) > heal.radius * TILE {
                    continue;
                }
                let kind = usize::from(self.units.kind[row]);
                let Kind { machine, travel, .. } = self.tables.kinds[kind];
                if heal.treats(machine, travel) {
                    let full = self.players[usize::from(owner)].fighters[kind].hp[usize::from(self.units.rank[row])];
                    self.units.hp[row] = (self.units.hp[row] + gain).min(full);
                }
            }
        }
    }
}
