//! Kota netral (`EKO-12`), barang langka (`EKO-11`), reruntuhan (`EKO-15`), dan tentara bayaran
//! (`EKO-21`). Semuanya bangunan milik pihak netral.

use crate::avoid::length;
use crate::boons::Moment;
use crate::fog::EXPLORED;
use crate::hash::Hasher;
use crate::lane::Way;
use crate::players::STOCK_UNIT;
use crate::tables::{gathers, times};
use crate::units::{NO_GOAL, NONE, Step, Task};
use crate::world::{Event, World};
use kala_data::{
    BuildingKind, Cost, Effect, EntityId, Find, Order, Resource, TICKS_PER_SECOND, TILE, UnitClass, sort_by_key,
};
use serde::{Deserialize, Serialize};

/// Pengaruh dihitung per detik dalam seperenam puluh poin.
const SWAY_UNIT: i32 = 60;
/// Sejauh ini dari tepi reruntuhan sudah cukup untuk menjelajahinya.
const EXPLORE_RANGE: i32 = TILE * 3 / 2;

/// Pengaruh tiap pemain di satu kota netral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Sway {
    pub town: u32,
    pub by: [i32; 8],
}

impl World {
    /// Kota yang masih netral.
    pub(crate) fn neutral_towns(&self) -> impl Iterator<Item = usize> + '_ {
        self.cities(self.neutral())
    }

    /// Menaruh barang langka, reruntuhan, atau kubu. `content` nomor barangnya atau hadiahnya.
    pub fn place_site(&mut self, kind: BuildingKind, x: i32, y: i32, content: u8) -> Option<EntityId> {
        let id = self.place_building(self.neutral(), kind, x, y, true)?;
        let row = self.buildings.row(id)?;
        self.buildings.content[row] = content;
        if kind == BuildingKind::Camp {
            self.buildings.store[row] = self.tables.data.rules.hire.stock;
        }
        Some(id)
    }

    /// Titik tengah satu bangunan.
    #[must_use]
    pub fn center_of(&self, id: EntityId) -> Option<(i32, i32)> {
        self.buildings.shape(id).map(|shape| (shape.x, shape.y))
    }

    /// Nomor barang langka di tempat ini (`EKO-11`).
    #[must_use]
    pub fn good_at(&self, id: EntityId) -> Option<u8> {
        let row = self.buildings.row(id).filter(|row| self.buildings.kind[*row] == BuildingKind::RareGood);
        row.map(|row| self.buildings.content[row])
    }

    /// Mendirikan bangunan milik kota netral.
    pub fn place_neutral(&mut self, kind: BuildingKind, x: i32, y: i32) -> Option<EntityId> {
        self.place_building(self.neutral(), kind, x, y, true)
    }

    /// Kota netral marah kepada penyerangnya dan melupakan semua pengaruhnya.
    pub(crate) fn provoke(&mut self, player: u8) {
        if player >= self.player_count() {
            return;
        }
        let seconds = self.tables.data.rules.towns.anger_seconds.cast_unsigned();
        self.anger[usize::from(player)] = self.tick + seconds * TICKS_PER_SECOND;
        self.sway.iter_mut().for_each(|sway| sway.by[usize::from(player)] = 0);
        if !self.is_foe(player, self.neutral()) {
            self.refresh_foes();
        }
    }

    /// Pengaruh pemain ini di satu kota netral, dan tambahannya per menit.
    #[must_use]
    pub fn influence(&self, town: EntityId, player: u8) -> (i32, i32) {
        let sway = self.sway.iter().find(|sway| sway.town == town.0);
        let points = sway.map_or(0, |sway| sway.by[usize::from(player)] / SWAY_UNIT);
        (points, self.influence_rate(town, player))
    }

    fn influence_rate(&self, town: EntityId, player: u8) -> i32 {
        let known = self.has_seen(player, town) && !self.players[usize::from(player)].defeated;
        let shielded = || self.buildings.row(town).is_some_and(|row| self.is_shielded(row, player));
        if !known || self.is_foe(player, self.neutral()) || shielded() {
            return 0;
        }
        let halls = self.buildings.rows().filter(|row| {
            self.buildings.owner[*row] == player && self.buildings.done[*row] && self.buildings.hp[*row] > 0
        });
        let halls: i32 = halls.map(|row| self.def_of(row).influence).sum();
        let better = self.player_total(player, |effect| match effect {
            Effect::Influence { percent } => *percent,
            _ => 0,
        });
        let rate = halls + self.routes_to(player, town) * self.tables.data.rules.towns.per_route;
        times(rate, 100 + better + i32::from(self.players[usize::from(player)].sway_up))
    }

    /// Baris pengaruh satu kota netral, dibuat kalau belum ada.
    fn sway_of(&mut self, town: u32) -> usize {
        self.sway.iter().position(|sway| sway.town == town).unwrap_or_else(|| {
            self.sway.push(Sway { town, by: [0; 8] });
            self.sway.len() - 1
        })
    }

    /// Pengaruh pemain ini di semua kota netral paling sedikit sekian poin. Untuk pelajaran (§8.2).
    pub(crate) fn sway_at_least(&mut self, player: u8, points: i32) {
        let towns: Vec<u32> = self.neutral_towns().map(|row| self.buildings.id(row).0).collect();
        for town in towns {
            let index = self.sway_of(town);
            let own = &mut self.sway[index].by[usize::from(player)];
            *own = (*own).max(points * SWAY_UNIT);
        }
    }

    /// Kota netral, sekali per detik: tumbuh bersama pemain, pulih, dan bergabung kalau pengaruhnya cukup.
    pub(crate) fn run_towns(&mut self) {
        let neutral = self.neutral();
        let standing = self.players[..usize::from(neutral)].iter().filter(|player| !player.defeated);
        let youngest = standing.map(|player| player.age).min().unwrap_or(1);
        while self.players[usize::from(neutral)].age < youngest {
            self.raise_age(neutral);
        }
        let rules = self.tables.data.rules.towns.clone();
        if self.foes[usize::from(neutral)] == 0 {
            for row in 0..self.buildings.len() {
                if self.buildings.alive[row] && self.buildings.owner[row] == neutral {
                    let full = self.building_max_hp(row);
                    let gain = (i64::from(full) * i64::from(rules.heal_per_mille) / 1000) as i32;
                    self.buildings.hp[row] = (self.buildings.hp[row] + gain).min(full);
                }
            }
        }
        let towns: Vec<usize> = self.neutral_towns().collect();
        self.sway.retain(|sway| towns.iter().any(|row| self.buildings.id(*row).0 == sway.town));
        for row in towns {
            let town = self.buildings.id(row);
            let index = self.sway_of(town.0);
            for player in 0..neutral {
                let rate = self.influence_rate(town, player);
                self.sway[index].by[usize::from(player)] += rate;
            }
            // Seri dimenangkan nomor pemain terkecil (`TEK-4`).
            let by = &self.sway[index].by;
            let best = (0..neutral).max_by_key(|player| (by[usize::from(*player)], std::cmp::Reverse(*player)));
            if let Some(best) = best.filter(|best| by[usize::from(*best)] >= rules.joins_at * SWAY_UNIT) {
                self.annex(row, best);
                self.buildings.joined[row] = best;
                let shape = self.buildings.shape_of(row);
                self.events.push(Event::Joined { player: best, at: (shape.x, shape.y) });
                self.refresh_gains(best.into());
                self.happen(best, Moment::TownJoined, Some(row));
            }
        }
    }

    /// Barang langka, sekali per detik. Yang pertama sampai memegangnya sampai ia pergi atau gugur.
    pub(crate) fn run_goods(&mut self, raw: &mut [[i64; Resource::COUNT]]) {
        let holds = |world: &Self, unit: usize, site: u32| {
            world.units.is_out(unit)
                && world.units.hp[unit] > 0
                && world.units.task[unit] == Task::Collect
                && world.units.site[unit] == site
                && world.units.goal[unit] == NO_GOAL
        };
        for row in 0..self.buildings.len() {
            if self.buildings.alive[row] && self.buildings.kind[row] == BuildingKind::RareGood {
                let holder = self.units.row(EntityId(self.buildings.holder[row]));
                if holder.is_none_or(|unit| !holds(self, unit, self.buildings.id(row).0)) {
                    self.buildings.holder[row] = NONE;
                }
            }
        }
        for unit in 0..self.units.len() {
            let site = self.units.site[unit];
            let Some(row) = self.buildings.row(EntityId(site)).filter(|_| holds(self, unit, site)) else { continue };
            let id = self.units.id(unit).0;
            if self.buildings.holder[row] == NONE {
                self.buildings.holder[row] = id;
            } else if self.buildings.holder[row] != id {
                self.next_step(unit);
            }
        }
        let mut goods = vec![0_u16; self.players.len()];
        for row in self.buildings.rows().filter(|row| self.buildings.kind[*row] == BuildingKind::RareGood) {
            let Some(unit) = self.units.row(EntityId(self.buildings.holder[row])) else { continue };
            let owner = usize::from(self.units.owner[unit]);
            goods[owner] |= 1 << self.buildings.content[row];
            let player = &self.players[owner];
            let share = i64::from(self.tables.data.units[usize::from(self.units.kind[unit])].collects);
            let bonus = self.tables.total(player.perks(), 0, gathers(Resource::Wealth, None))
                + self.tables.total(player.perks(), 0, gathers(Resource::Wealth, Some(BuildingKind::RareGood)));
            let rate = i64::from(self.tables.data.age(player.age).worker_rate) * STOCK_UNIT / 60;
            raw[owner][Resource::Wealth as usize] += rate * share / 100 * i64::from(100 + bonus) / 100;
        }
        for (player, goods) in goods.into_iter().enumerate() {
            if self.players[player].goods != goods {
                self.players[player].goods = goods;
                self.refresh_fighters(player);
            }
        }
    }

    /// Barang langka ini bisa dikumpulkan di zaman pemain.
    pub(crate) fn may_collect(&self, player: u8, site: usize) -> bool {
        let good = self.tables.data.goods.get(usize::from(self.buildings.content[site]));
        self.buildings.kind[site] == BuildingKind::RareGood
            && good.is_some_and(|good| good.age <= self.players[usize::from(player)].age)
    }

    pub(crate) fn is_merchant(&self, row: usize) -> bool {
        self.tables.data.units[usize::from(self.units.kind[row])].collects > 0
    }

    /// Mengirim pedagang ke satu barang langka. `false` kalau ia bukan pedagang atau tidak bisa ke sana.
    pub(crate) fn order_collect(&mut self, row: usize, site: usize, queued: bool) -> bool {
        let owner = self.units.owner[row];
        if !self.is_merchant(row) || !self.may_collect(owner, site) {
            return false;
        }
        let here = (self.units.x[row], self.units.y[row]);
        let Some(goal) = self.door(self.way_of(row), self.region_of(row), site, here) else { return false };
        let (slot, site) = (self.map.cell_center(goal), self.buildings.id(site).0);
        self.give(row, Step { task: Task::Collect, site, goal, slot, near: 2 * TILE }, queued);
        true
    }

    /// Pedagang mencari barang langka terdekat yang dikenal dan belum dipegang atau dituju kawannya.
    pub(crate) fn seek_good(&mut self, row: usize) -> bool {
        let owner = self.units.owner[row];
        if !self.is_merchant(row) {
            return false;
        }
        let here = (self.units.x[row], self.units.y[row]);
        let mut open: Vec<(i32, usize)> =
            self.free_goods(owner).map(|site| (self.buildings.shape_of(site).distance(here), site)).collect();
        sort_by_key(&mut open, |near| *near);
        open.into_iter().any(|(_, site)| self.order_collect(row, site, false))
    }

    /// Barang langka yang dikenal pemain, belum dipegang siapa pun, dan belum dituju pedagangnya. Barang
    /// yang jenisnya belum ia miliki didahulukan pemanggilnya sendiri.
    pub(crate) fn free_goods(&self, player: u8) -> impl Iterator<Item = usize> + '_ {
        self.buildings.rows().filter(move |site| {
            let id = self.buildings.id(*site);
            self.may_collect(player, *site)
                && self.has_seen(player, id)
                && self.buildings.holder[*site] == NONE
                && !self.units.rows().any(|unit| {
                    self.units.owner[unit] == player
                        && self.units.task[unit] == Task::Collect
                        && self.units.site[unit] == id.0
                })
        })
    }

    /// Unit pertama yang sampai di reruntuhan mendapat isinya (`EKO-15`).
    pub(crate) fn explore_ruins(&mut self) {
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] || self.buildings.kind[row] != BuildingKind::Ruins {
                continue;
            }
            let shape = self.buildings.shape_of(row);
            let mut first = (EXPLORE_RANGE, NONE);
            self.grid.around(
                (shape.x, shape.y),
                shape.half * 3 / 2 + EXPLORE_RANGE,
                |unit| {
                    let key = (shape.distance((self.units.x[unit], self.units.y[unit])), unit as u32);
                    // Pihak liar tidak punya simpanan atau peta untuk menerima hadiahnya.
                    let digs = self.units.owner[unit] < self.player_count();
                    if digs && self.units.hp[unit] > 0 && key < first {
                        first = key;
                    }
                },
                |_| false,
            );
            if first.1 != NONE {
                let finder = self.units.owner[first.1 as usize];
                self.unearth(row, finder);
            }
        }
    }

    fn unearth(&mut self, row: usize, player: u8) {
        let shape = self.buildings.shape_of(row);
        let share = self.finders_share(player);
        let finds = &self.tables.data.rules.ruins;
        let index = usize::from(self.buildings.content[row]) % finds.len();
        match finds[index] {
            Find::Stock(stock) => {
                let state = &mut self.players[usize::from(player)];
                state.receive(&stock.scaled(i64::from(state.age) * i64::from(share), 100));
            }
            Find::Chart(radius) => {
                if let Some(cell) = self.map.cell_at(shape.x, shape.y).filter(|_| self.fog.is_on()) {
                    self.fog.stamp(usize::from(player), cell, times(radius, share), EXPLORED);
                }
            }
        }
        self.events.push(Event::Found { player, at: (shape.x, shape.y), find: index as u8 });
        self.remove_building(row);
    }

    /// Tentara baru datang ke kubu yang belum penuh.
    pub(crate) fn refill_camps(&mut self) {
        let hire = &self.tables.data.rules.hire;
        let (period, stock) = (hire.refill_seconds.cast_unsigned() * TICKS_PER_SECOND, hire.stock);
        if !self.tick.is_multiple_of(period) {
            return;
        }
        for row in 0..self.buildings.len() {
            if self.buildings.alive[row] && self.buildings.kind[row] == BuildingKind::Camp {
                self.buildings.store[row] = (self.buildings.store[row] + 1).min(stock);
            }
        }
    }

    /// Unit yang disewakan kubu untuk kelas ini, dan harganya (`EKO-21`).
    pub(crate) fn mercenary(&self, player: u8, class: UnitClass) -> Option<(u8, Cost)> {
        let hire = &self.tables.data.rules.hire;
        let age = self.players[usize::from(player)].age;
        let kind = self.tables.data.unit_in_line(class, age).filter(|_| hire.classes.contains(&class))?;
        let total = i64::from(self.draft_cost(player, kind).total()) * i64::from(hire.percent);
        let price = Cost { wealth: crate::tables::rounded(total, 100), ..Cost::default() };
        (age >= hire.age).then(|| (kind, self.bargain(player, &Order::Hire, price, price, 0)))
    }

    /// Tentara yang masih bisa disewa di kubu ini.
    #[must_use]
    pub fn camp_stock(&self, camp: EntityId) -> u8 {
        let row = self.buildings.row(camp).filter(|row| self.buildings.kind[*row] == BuildingKind::Camp);
        row.map_or(0, |row| self.buildings.store[row])
    }

    pub(crate) fn order_hire(&mut self, player: u8, camp: EntityId, class: UnitClass) {
        let Some((kind, price)) = self.mercenary(player, class) else { return };
        let Some(row) = self.buildings.row(camp).filter(|_| self.camp_stock(camp) > 0) else { return };
        let needed = self.tables.kinds[usize::from(kind)].population;
        let state = &self.players[usize::from(player)];
        if !self.has_seen(player, camp) || state.population + needed > state.population_cap || !state.can_pay(&price) {
            return;
        }
        let travel = self.tables.kinds[usize::from(kind)].travel;
        let shape = self.buildings.shape_of(row);
        let gate = (shape.x, shape.y + shape.half + TILE);
        let cell = self.map.cell_at(shape.x, shape.y);
        let Some(cell) = cell.and_then(|cell| self.open_cell_near(travel, crate::lane::NO_REGION, cell, gate)) else {
            return;
        };
        let (x, y) = self.map.cell_center(cell);
        if self.spawn(kind, player, x, y).is_some() {
            let state = &mut self.players[usize::from(player)];
            state.pay(&price);
            state.population += needed;
            self.buildings.store[row] -= 1;
            self.events.push(Event::Hired { player, at: (x, y), unit: kind });
        }
    }

    /// Petak di tepi bangunan yang bisa dicapai lewat lajur dan daerah ini, di sisi yang menghadap
    /// `toward`. `None` kalau bangunannya tidak terjangkau dari sana.
    pub(crate) fn door(&self, way: impl Into<Way>, region: u16, site: usize, toward: (i32, i32)) -> Option<u32> {
        let way = way.into();
        let shape = self.buildings.shape_of(site);
        let point = shape.nearest_point(toward);
        let edge = self.map.cell_at(point.0.min(shape.x + shape.half - 1), point.1.min(shape.y + shape.half - 1))?;
        let cell = self.open_cell_near(way, region, edge, toward)?;
        let (x, y) = self.map.cell_center(cell);
        let gap = if way.travel.is_water() { self.tables.data.rules.naval.launch_radius } else { 3 };
        let near = self
            .buildings
            .footprint(site)
            .any(|(cx, cy)| length(cx * TILE + TILE / 2 - x, cy * TILE + TILE / 2 - y) <= gap * TILE);
        near.then_some(cell)
    }

    pub(crate) fn hash_towns(&self, hasher: &mut Hasher) {
        for sway in &self.sway {
            hasher.word(sway.town);
            sway.by.iter().for_each(|points| hasher.word(points.cast_unsigned()));
        }
    }
}
