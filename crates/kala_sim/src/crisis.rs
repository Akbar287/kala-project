//! Senjata strategis (`TMP-8`), Jam Krisis, dan AI Liar (`ZAI-9`).

use crate::avoid::length;
use crate::fog::EXPLORED;
use crate::hash::Hasher;
use crate::lane::NO_REGION;
use crate::units::Task;
use crate::world::{Event, World};
use kala_data::{BuildingKind, EntityId, Pact, TICKS_PER_SECOND, TILE, Travel};
use serde::{Deserialize, Serialize};

/// AI Liar datang dari sini, sekian petak dari tepi peta.
const RIM: i32 = 3;

/// Senjata strategis yang sedang meluncur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warhead {
    pub by: u8,
    pub from: (i32, i32),
    pub at: (i32, i32),
    /// Jatuh di tick ini.
    pub lands: u32,
}

/// Jam Krisis satu laga, milik semua pemain.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Crisis {
    /// Dimainkan di laga ini.
    pub on: bool,
    pub clock: i32,
    /// Rombongan AI Liar berikutnya datang di tick ini.
    pub raid_at: u32,
    pub warheads: Vec<Warhead>,
}

impl Crisis {
    /// Laga yang tidak pernah krisis tidak mengubah hash.
    pub fn hash_into(&self, hasher: &mut Hasher) {
        if self.clock == 0 && self.warheads.is_empty() {
            return;
        }
        hasher.word(self.clock.cast_unsigned());
        hasher.word(self.raid_at);
        for warhead in &self.warheads {
            for value in [warhead.at.0, warhead.at.1, i32::from(warhead.by)] {
                hasher.word(value.cast_unsigned());
            }
            hasher.word(warhead.lands);
        }
    }
}

impl World {
    /// Menyalakan Jam Krisis dan senjata strategis. Laga sungguhan mengambilnya dari pengaturannya.
    pub const fn enable_crisis(&mut self) {
        self.crisis.on = true;
    }

    /// Menimpakan satu Insiden kepada pemain ini. Untuk test.
    pub fn cause_incident(&mut self, player: u8) {
        self.suffer_incident(player);
    }

    /// Jam Krisis sekarang, atau `None` kalau tidak dimainkan.
    #[must_use]
    pub fn crisis_clock(&self) -> Option<i32> {
        self.crisis.on.then_some(self.crisis.clock)
    }

    pub(crate) fn raise_clock(&mut self, by: i32) {
        if !self.crisis.on || self.is_over() {
            return;
        }
        let limit = self.tables.data.ai.crisis.limit;
        self.crisis.clock = (self.crisis.clock + by).min(limit);
        self.events.push(Event::Clock { value: self.crisis.clock });
    }

    /// Jam Krisis sudah penuh, jadi tidak ada yang menang.
    pub(crate) fn is_doomed(&self) -> bool {
        self.crisis.on && self.crisis.clock >= self.tables.data.ai.crisis.limit
    }

    // Senjata strategis.

    /// Pemain ini sudah mengenal senjata strategis.
    pub(crate) fn knows_weapon(&self, player: u8) -> bool {
        self.crisis.on && self.players[usize::from(player)].age >= self.tables.data.ai.weapon.age
    }

    /// Pangkalan yang bisa meluncurkan, yang paling dekat dengan sasaran.
    fn launch_base(&self, player: u8, at: (i32, i32)) -> Option<usize> {
        let bases = self.buildings.rows().filter(|row| {
            self.buildings.owner[*row] == player
                && self.buildings.kind[*row] == BuildingKind::AirBase
                && self.buildings.done[*row]
                && self.buildings.hp[*row] > 0
                && !self.is_halted(*row)
        });
        bases.min_by_key(|row| (self.buildings.shape_of(*row).distance(at), *row))
    }

    /// Pemain ini punya pangkalan yang bisa meluncurkan sekarang.
    pub(crate) fn has_launch_base(&self, player: u8) -> bool {
        self.launch_base(player, (0, 0)).is_some()
    }

    /// Detik sampai boleh meluncurkan lagi.
    pub(crate) fn launch_wait(&self, player: u8) -> i32 {
        let ready = self.players[usize::from(player)].future.launch_at;
        ready.saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND).cast_signed()
    }

    /// Tempat ini boleh dijadikan sasaran: pernah dilihat, dan tidak mengenai milik pemain yang berdamai.
    pub(crate) fn may_aim(&self, player: u8, at: (i32, i32)) -> bool {
        let known = self.map.cell_at(at.0, at.1).is_some_and(|cell| self.fog.level(player, cell) >= EXPLORED);
        let radius = self.tables.data.ai.weapon.tiles * TILE;
        known
            && !self.buildings.rows().any(|row| {
                let owner = self.buildings.owner[row];
                owner != player
                    && owner < self.player_count()
                    && self.pact(player, owner) != Pact::War
                    && self.buildings.seen[row] & (1 << player) != 0
                    && self.buildings.shape_of(row).distance(at) <= radius
            })
    }

    pub(crate) fn order_launch(&mut self, player: u8, at: (i32, i32)) {
        if !self.knows_weapon(player) || self.launch_wait(player) > 0 || !self.may_aim(player, at) {
            return;
        }
        let rules = self.tables.data.ai.weapon.clone();
        let Some(base) = self.launch_base(player, at) else { return };
        if !self.players[usize::from(player)].pay(&rules.cost) {
            return;
        }
        let shape = self.buildings.shape_of(base);
        let ticks = |seconds: i32| seconds.cast_unsigned() * TICKS_PER_SECOND;
        self.players[usize::from(player)].future.launch_at = self.tick + ticks(rules.wait);
        let lands = self.tick + ticks(rules.warning);
        self.crisis.warheads.push(Warhead { by: player, from: (shape.x, shape.y), at, lands });
        self.events.push(Event::Launched { by: player, at });
        self.raise_clock(self.tables.data.ai.crisis.weapon);
    }

    /// Senjata yang waktunya habis jatuh.
    pub(crate) fn land_warheads(&mut self) {
        if self.crisis.warheads.is_empty() {
            return;
        }
        let tick = self.tick;
        let due: Vec<Warhead> = self.crisis.warheads.iter().filter(|it| it.lands <= tick).copied().collect();
        self.crisis.warheads.retain(|it| it.lands > tick);
        due.into_iter().for_each(|warhead| self.detonate(warhead));
    }

    fn detonate(&mut self, Warhead { by, at, .. }: Warhead) {
        let rules = self.tables.data.ai.weapon.clone();
        let (core, radius) = (rules.core * TILE, rules.tiles * TILE);
        // Penuh di pusatnya, lalu melemah sampai tepinya.
        let part =
            |(full, edge): (i32, i32), away: i32| full - (full - edge) * (away - core).max(0) / (radius - core).max(1);
        self.events.push(Event::Blast { at, tiles: rules.tiles });
        for row in 0..self.units.len() {
            let here = (self.units.x[row], self.units.y[row]);
            let away = length(here.0 - at.0, here.1 - at.1);
            if !self.units.is_out(row) || self.units.hp[row] <= 0 || away > radius || self.is_truce(here) {
                continue;
            }
            let hit = i64::from(self.unit_max_hp(row)) * i64::from(part(rules.units, away)) / 100;
            self.units.hp[row] -= hit as i32;
            if self.units.hp[row] <= 0 {
                self.dying.push(row as u32);
            }
        }
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] || self.is_untouchable(self.buildings.id(row)) {
                continue;
            }
            let shape = self.buildings.shape_of(row);
            let away = shape.distance(at);
            if away <= radius && !self.is_truce((shape.x, shape.y)) {
                let hit = i64::from(self.building_max_hp(row)) * i64::from(part(rules.buildings, away)) / 100;
                self.damage_building(self.buildings.id(row).0, hit as i32, by, None);
            }
        }
    }

    // AI Liar.

    /// Rombongan AI Liar datang selama Jam Krisis cukup tinggi, sekali per detik.
    pub(crate) fn run_crisis(&mut self) {
        let rules = &self.tables.data.ai.crisis;
        if !self.crisis.on || self.crisis.clock < rules.rogues.from || self.is_over() || self.tick < self.crisis.raid_at
        {
            return;
        }
        let every = rules.rogues.every.cast_unsigned() * TICKS_PER_SECOND;
        let Some(city) = self.prey().and_then(|prey| self.cities(prey).next()) else { return };
        self.crisis.raid_at = self.tick + every;
        self.invade(city);
    }

    /// Pemain yang diincar AI Liar: yang kepercayaannya paling rendah di antara yang sudah memakai AI.
    pub(crate) fn prey(&self) -> Option<u8> {
        let open = (0..self.player_count()).filter(|player| {
            let state = &self.players[usize::from(*player)];
            !state.defeated && state.future.open && self.cities(*player).next().is_some()
        });
        open.min_by_key(|player| (self.players[usize::from(*player)].future.trust, *player))
    }

    /// Unit AI Liar yang masih ada, tanpa kawanan yang hanya lepas kendali sebentar.
    pub(crate) fn is_wild_ai(&self, row: usize) -> bool {
        self.units.owner[row] == self.rogue() && self.units.astray[row] == 0
    }

    /// Satu rombongan dari tepi peta menuju kota ini. Kalau kotanya tidak bisa didatangi lewat darat, yang
    /// datang kawanan drone.
    fn invade(&mut self, city: usize) {
        let rules = self.tables.data.ai.crisis.rogues.clone();
        let alive = self.units.rows().filter(|row| self.is_wild_ai(*row)).count() as i32;
        let count = (rules.count + rules.more * (self.crisis.clock - rules.from)).min(rules.most - alive);
        if count <= 0 {
            return;
        }
        let shape = self.buildings.shape_of(city);
        let land = self.landing(Travel::Land, (shape.x, shape.y));
        let (travel, names) = if land.is_some() { (Travel::Land, &rules.land) } else { (Travel::Air, &rules.air) };
        let start = land.or_else(|| self.landing(Travel::Air, (shape.x, shape.y)));
        let kinds: Vec<u8> = names.iter().filter_map(|id| self.tables.data.unit_index(id)).collect();
        let Some(start) = start.filter(|_| !kinds.is_empty()) else { return };
        let rogue = self.summon_rogue();
        let mut cells = Vec::new();
        self.flow[travel as usize].nearest_cells(self.map.lane(travel), start, count as usize, &mut cells);
        for (cell, kind) in cells.into_iter().zip(kinds.into_iter().cycle()) {
            let (x, y) = self.map.cell_center(cell);
            self.spawn(kind, rogue, x, y);
        }
        self.events.push(Event::Invaded { at: self.map.cell_center(start) });
    }

    /// Petak bebas di tepi peta yang bisa mencapai titik ini, dipilih acak.
    fn landing(&mut self, travel: Travel, to: (i32, i32)) -> Option<u32> {
        let lane = self.map.lane(travel);
        let region = if travel.is_air() {
            NO_REGION
        } else {
            let door = lane.cell_at(to.0, to.1).and_then(|cell| self.open_cell_near(travel, NO_REGION, cell, to))?;
            lane.region(door)
        };
        let side = i32::from(self.map.size());
        let rim = (RIM..side - RIM)
            .flat_map(|step| [(step, RIM), (step, side - 1 - RIM), (RIM, step), (side - 1 - RIM, step)]);
        let cells = rim.filter_map(|(x, y)| self.map.cell(x, y));
        let open: Vec<u32> =
            cells.filter(|cell| lane.is_free(*cell) && (region == NO_REGION || lane.region(*cell) == region)).collect();
        let count = u32::try_from(open.len()).ok().filter(|count| *count > 0)?;
        Some(open[self.rng.below(count) as usize])
    }

    /// AI Liar yang menganggur berjalan ke kota incarannya.
    pub(crate) fn drive_wild_ai(&mut self) {
        let Some(prey) = self.prey() else { return };
        for row in 0..self.units.len() {
            let idle = self.units.is_out(row)
                && self.is_wild_ai(row)
                && self.units.task[row] == Task::Idle
                && self.units.target[row] == crate::units::NONE;
            if let Some(city) = idle.then(|| self.nearest_city_to(prey, row)).flatten() {
                let shape = self.buildings.shape_of(city);
                self.order_go(&[row], (shape.x, shape.y), Task::AttackMove, false);
            }
        }
    }

    /// Kota yang jatuh di tangan AI Liar hancur, tidak berpindah tangan.
    pub(crate) fn raze(&mut self, city: usize) {
        let loser = self.buildings.owner[city];
        self.buildings.captor[city] = u8::MAX;
        let shape = self.buildings.shape_of(city);
        self.events.push(Event::Razed { player: loser, at: (shape.x, shape.y) });
        self.keep_echo(city);
        self.remove_building(city);
        self.redraw_borders();
        if loser < self.player_count() {
            self.players[usize::from(loser)].bereft = self.tick;
            self.refresh_gains(loser.into());
            if self.cities(loser).next().is_none() && self.roving_cities(loser) == 0 {
                self.defeat(loser);
            }
        }
    }

    /// Semua senjata yang sedang meluncur.
    #[must_use]
    pub fn warheads(&self) -> &[Warhead] {
        &self.crisis.warheads
    }

    /// Bangunan ini Pangkalan Udara pemain itu yang bisa meluncurkan.
    pub(crate) fn is_launch_base(&self, player: u8, id: EntityId) -> bool {
        self.buildings.row(id).is_some_and(|row| {
            self.buildings.owner[row] == player
                && self.buildings.kind[row] == BuildingKind::AirBase
                && self.buildings.done[row]
                && self.buildings.hp[row] > 0
        })
    }
}
