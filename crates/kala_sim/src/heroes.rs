//! Tokoh (`BGS-8`, `TMP-6`) dan landmark (`BGS-7`, `EKO-20`).

use crate::avoid::length;
use crate::buildings::JobKind;
use crate::hash::Hasher;
use crate::world::{Event, World};
use kala_data::{Ability, BuildingKind, Effect, EntityId, Order, RoleDef, TICKS_PER_SECOND, TILE, UnitDef, What, When};
use serde::{Deserialize, Serialize};

/// Tokoh yang gugur dan menunggu kembali.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fallen {
    pub kind: u8,
    pub until: u32,
}

/// Lingkaran di peta yang berlaku sampai tick tertentu: tempat yang dibuka penjelajah, atau gencatan
/// senjata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Zone {
    pub owner: u8,
    pub at: (i32, i32),
    /// Petak.
    pub radius: i32,
    pub until: u32,
}

impl Zone {
    pub fn covers(&self, (x, y): (i32, i32)) -> bool {
        length(x - self.at.0, y - self.at.1) <= self.radius * TILE
    }

    pub fn hash_into(&self, hasher: &mut Hasher) {
        hasher.word(self.owner.into());
        hasher.word(self.at.0.cast_unsigned());
        hasher.word(self.at.1.cast_unsigned());
        hasher.word(self.radius.cast_unsigned());
        hasher.word(self.until);
    }
}

/// Tambahan satu tick kerja kalau pekerjaannya sekian persen lebih singkat. Tersebar merata menurut waktu.
pub(crate) const fn overtime(tick: u32, percent: i32) -> u32 {
    let percent = if percent > 90 { 90 } else { percent.cast_unsigned() };
    tick * percent / (100 - percent) - (tick - 1) * percent / (100 - percent)
}

impl World {
    pub(crate) fn hero_def(&self, row: usize) -> Option<&UnitDef> {
        let def = &self.tables.data.units[usize::from(self.units.kind[row])];
        def.is_hero().then_some(def)
    }

    /// Peran dan kemampuan tokoh ini.
    fn role_of(&self, row: usize) -> Option<&RoleDef> {
        let role = self.hero_def(row)?.role?;
        self.tables.data.rules.heroes.roles.iter().find(|def| def.role == role)
    }

    /// Tokoh pemain ini yang masih hidup, sedang dipanggil, atau menunggu kembali.
    pub(crate) fn summoned(&self, player: u8) -> Vec<u8> {
        let is_hero = |kind: &u8| self.tables.kinds[usize::from(*kind)].hero;
        let alive = self.units.rows().filter(|row| self.units.owner[*row] == player).map(|row| self.units.kind[row]);
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        let called = own.flat_map(|row| self.building_queues[row].iter()).filter_map(|job| match job.what {
            JobKind::Train(kind) => Some(kind),
            _ => None,
        });
        let fallen = self.players[usize::from(player)].fallen.iter().map(|fallen| fallen.kind);
        alive.chain(called).chain(fallen).filter(is_hero).collect()
    }

    /// Tokoh yang gugur menyimpan tempatnya sampai ia kembali.
    pub(crate) fn mourn(&mut self, row: usize) {
        let owner = usize::from(self.units.owner[row]);
        if self.hero_def(row).is_none() || self.players[owner].defeated {
            return;
        }
        let kind = self.units.kind[row];
        let wait = self.tables.data.rules.heroes.return_seconds.cast_unsigned() * TICKS_PER_SECOND;
        self.players[owner].fallen.push(Fallen { kind, until: self.tick + wait });
        self.events.push(Event::HeroFell { player: owner as u8, unit: kind });
    }

    /// Urusan tokoh sekali per detik: yang gugur kembali, dan pengaruh yang masih hidup dihitung ulang.
    pub(crate) fn run_heroes(&mut self) {
        if !self.is_national() {
            return;
        }
        let tick = self.tick;
        self.glimpses.retain(|zone| zone.until > tick);
        self.truces.retain(|zone| zone.until > tick);
        for player in 0..self.player_count() {
            for index in (0..self.players[usize::from(player)].fallen.len()).rev() {
                let Fallen { kind, until } = self.players[usize::from(player)].fallen[index];
                let home = self.capital(player).filter(|_| until <= tick);
                let cell = home.and_then(|home| self.launch_cell(home, kind, self.gathering_point(home)));
                if let Some((home, cell)) = home.zip(cell)
                    && self.muster(home, kind, cell).is_some()
                {
                    self.players[usize::from(player)].fallen.remove(index);
                    self.events.push(Event::HeroBack { player, unit: kind });
                }
            }
        }
        self.refresh_patrons();
    }

    /// Pengaruh cendekia, pembangun, diplomat, dan unit lain yang membantu pekerjaan di sekitarnya. Yang
    /// sejenis tidak bertumpuk.
    fn refresh_patrons(&mut self) {
        for player in &mut self.players {
            (player.lore, player.sway_up) = (0, 0);
        }
        for row in 0..self.buildings.len() {
            (self.buildings.aid[row], self.buildings.guild[row], self.buildings.hustle[row]) = (0, 0, 0);
        }
        for hero in 0..self.units.len() {
            let helps = self.tables.kinds[usize::from(self.units.kind[hero])].helps;
            if !self.units.alive[hero] || self.units.hp[hero] <= 0 || !helps {
                continue;
            }
            let (owner, here) = (self.units.owner[hero], (self.units.x[hero], self.units.y[hero]));
            for index in 0..self.tables.data.units[usize::from(self.units.kind[hero])].traits.len() {
                let boon = &self.tables.data.units[usize::from(self.units.kind[hero])].traits[index];
                if !boon.when.parts().all(|part| self.unit_meets(hero, owner, part)) {
                    continue;
                }
                let state = &mut self.players[usize::from(owner)];
                match &boon.effect {
                    Effect::Time { of: What::Research, percent } => {
                        state.lore = state.lore.max(-*percent as i16);
                    }
                    Effect::Time { of: What::Buildings(kinds), percent } => {
                        let (kinds, percent, reach) = (kinds.clone(), -*percent as i16, boon.reach * TILE);
                        for site in 0..self.buildings.len() {
                            let near = self.buildings.alive[site]
                                && !self.buildings.done[site]
                                && self.buildings.owner[site] == owner
                                && (kinds.is_empty() || kinds.contains(&self.buildings.kind[site]))
                                && self.buildings.shape_of(site).distance(here) <= reach;
                            if near {
                                self.buildings.aid[site] = self.buildings.aid[site].max(percent);
                            }
                        }
                    }
                    // Pekerja di dalam mempercepat yang sedang dibuat di sana.
                    Effect::Time { of, percent } if boon.reach == 0 => {
                        let host = self.buildings.row(EntityId(self.units.inside[hero]));
                        let job = host.and_then(|host| self.building_queues[host].first().map(|job| (host, job.what)));
                        if let Some((host, JobKind::Train(kind))) = job
                            && of.covers(&Order::Unit(&self.tables.data.units[usize::from(kind)]))
                        {
                            self.buildings.hustle[host] = self.buildings.hustle[host].max(-*percent as i16);
                        }
                    }
                    Effect::Influence { percent } => state.sway_up = state.sway_up.max(*percent as i16),
                    Effect::TradeIncome { percent, .. } => {
                        let percent = *percent as i16;
                        let tiles = boon.when.parts().find_map(|part| match part {
                            When::Near(_, tiles) => Some(*tiles),
                            _ => None,
                        });
                        let host = self
                            .cities(owner)
                            .map(|city| (self.buildings.shape_of(city).distance(here), city))
                            .filter(|(distance, _)| *distance <= tiles.unwrap_or(0) * TILE)
                            .min();
                        if let Some((_, city)) = host {
                            self.buildings.guild[city] = self.buildings.guild[city].max(percent);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Tambahan dagang dari diplomat di kota tempat pangkal rute ini berada, persen.
    pub(crate) fn guild_of(&self, hub: usize) -> i32 {
        self.city_of(hub).map_or(0, |city| self.buildings.guild[city].into())
    }

    // Kemampuan.

    /// Detik sampai kemampuan tokoh ini siap lagi, atau `None` kalau ia tidak punya.
    #[must_use]
    pub fn ability_wait(&self, unit: EntityId) -> Option<i32> {
        let row = self.units.row(unit).filter(|row| self.role_of(*row).is_some())?;
        Some(self.units.ready[row].saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND).cast_signed())
    }

    /// Kemampuan tokoh ini, kalau ia tokoh.
    pub(crate) fn ability_of(&self, row: usize) -> Option<Ability> {
        self.role_of(row).map(|role| role.ability)
    }

    /// Riset milik pemain ini yang sedang berjalan dan masih paling lama.
    pub(crate) fn longest_research(&self, player: u8) -> Option<usize> {
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        let left = own.filter_map(|row| {
            let job = self.building_queues[row].first().filter(|job| job.what.is_research())?;
            Some((job.ticks.saturating_sub(self.buildings.progress[row]), row))
        });
        left.filter(|(left, _)| *left > 0)
            .max_by_key(|(left, row)| (*left, std::cmp::Reverse(*row)))
            .map(|(_, row)| row)
    }

    /// Memakai kemampuan tokoh (`BGS-8`). Yang tidak ada gunanya sekarang tidak menghabiskan jedanya.
    pub(crate) fn cast(&mut self, player: u8, unit: EntityId, at: (i32, i32)) {
        let own = self.units.row(unit).filter(|row| self.units.owner[*row] == player && self.units.hp[*row] > 0);
        let Some(row) = own.filter(|row| self.units.ready[*row] <= self.tick) else { return };
        let Some((ability, wait)) = self.role_of(row).map(|role| (role.ability, role.wait)) else { return };
        let here = (self.units.x[row], self.units.y[row]);
        let until = |seconds: i32| self.tick + seconds.cast_unsigned() * TICKS_PER_SECOND;
        let used = match ability {
            Ability::Rally { percent, tiles, seconds } => {
                let until = until(seconds);
                for other in 0..self.units.len() {
                    let away = (self.units.x[other] - here.0, self.units.y[other] - here.1);
                    let near = self.units.is_out(other) && length(away.0, away.1) <= tiles * TILE;
                    if near && self.units.owner[other] == player {
                        if self.units.spurred[other] <= self.tick {
                            self.units.speed_up[other] += percent as i16;
                        }
                        (self.units.spur[other], self.units.spurred[other]) = (percent as i16, until);
                    }
                }
                true
            }
            Ability::Survey { tiles, seconds } => {
                let zone = Zone { owner: player, at, radius: tiles, until: until(seconds) };
                let inside = self.map.cell_at(at.0, at.1).is_some();
                if inside {
                    self.glimpses.push(zone);
                }
                inside
            }
            Ability::Insight { seconds } => match self.longest_research(player) {
                Some(site) => {
                    let ticks = self.building_queues[site][0].ticks;
                    let done = self.buildings.progress[site] + seconds.cast_unsigned() * TICKS_PER_SECOND;
                    self.buildings.progress[site] = done.min(ticks);
                    true
                }
                None => false,
            },
            Ability::Restore { percent, tiles } => {
                let mut used = false;
                for site in 0..self.buildings.len() {
                    if self.buildings.owner[site] != player || !self.buildings.alive[site] || !self.buildings.done[site]
                    {
                        continue;
                    }
                    let (hp, full) = (self.buildings.hp[site], self.building_max_hp(site));
                    let near = self.buildings.shape_of(site).distance(here) <= tiles * TILE;
                    if near && (1..full).contains(&hp) {
                        let gain = i64::from(full) * i64::from(percent) / 100;
                        self.buildings.hp[site] = (hp + gain as i32).min(full);
                        used = true;
                    }
                }
                used
            }
            Ability::Truce { tiles, seconds } => {
                self.truces.push(Zone { owner: player, at: here, radius: tiles, until: until(seconds) });
                true
            }
        };
        if used {
            self.units.ready[row] = until(wait);
            self.events.push(Event::Cast { player, at: here, unit: self.units.kind[row] });
        }
    }

    /// Titik ini di dalam gencatan senjata lokal.
    pub(crate) fn is_truce(&self, at: (i32, i32)) -> bool {
        self.truces.iter().any(|zone| zone.until > self.tick && zone.covers(at))
    }

    /// Cendekia belajar dan pekerja pabrik bekerja di dalam bangunan yang disebut sifatnya, walaupun
    /// bangunan itu tidak punya garnisun.
    pub(crate) fn studies_in(&self, row: usize, into: EntityId) -> bool {
        let def = &self.tables.data.units[usize::from(self.units.kind[row])];
        let site = self.buildings.row(into).filter(|site| self.buildings.done[*site] && self.buildings.hp[*site] > 0);
        site.is_some_and(|site| {
            let kind = self.buildings.kind[site];
            let mut parts = def.traits.iter().flat_map(|boon| boon.when.parts());
            parts.any(|part| matches!(part, When::Inside(kinds) if kinds.contains(&kind)))
        })
    }

    /// Tokoh yang sedang berada di dalam bangunan ini.
    pub(crate) fn hero_inside(&self, building: EntityId) -> Option<usize> {
        self.units.rows().find(|row| self.units.inside[*row] == building.0 && self.hero_def(*row).is_some())
    }

    /// Sudah ada yang bekerja di dalam. Satu cukup, karena pengaruhnya tidak bertumpuk.
    pub(crate) fn is_occupied(&self, building: EntityId) -> bool {
        self.units.rows().any(|row| self.units.inside[row] == building.0 && self.studies_in(row, building))
    }

    // Ibu kota dan landmark.

    /// Kota tertua pemain ini. Objek khasnya ada di sana (`BGS-9`).
    pub(crate) fn capital(&self, player: u8) -> Option<usize> {
        self.cities(player).min_by_key(|city| (self.buildings.founded[*city], *city))
    }

    /// Objek khas pemain ini yang sudah muncul.
    pub(crate) fn heirlooms(&self, player: u8) -> Vec<String> {
        let state = &self.players[usize::from(player)];
        let nation = state.nation.map(|nation| &self.tables.data.nations[usize::from(nation)]);
        let goods = nation.into_iter().flat_map(|nation| &nation.goods);
        goods.filter(|good| good.age <= state.age).map(|good| good.id.clone()).collect()
    }

    /// Objek khas yang berdiri di samping bangunan ini, satu bit per objek.
    pub(crate) fn heirlooms_at(&self, row: usize) -> u8 {
        let state = self.players.get(usize::from(self.buildings.owner[row]));
        let Some((state, nation)) = state.and_then(|state| Some((state, state.nation?))) else { return 0 };
        if self.buildings.kind[row] != BuildingKind::TownCenter || self.capital(self.buildings.owner[row]) != Some(row)
        {
            return 0;
        }
        let goods = self.tables.data.nations[usize::from(nation)].goods.iter().enumerate();
        goods.filter(|(_, good)| good.age <= state.age).fold(0, |mask, (index, _)| mask | (1 << index))
    }

    /// Landmark yang didirikan pemain ini, di tangan siapa pun sekarang.
    pub(crate) fn landmark_of(&self, player: u8) -> Option<usize> {
        self.buildings
            .rows()
            .find(|row| self.buildings.kind[*row] == BuildingKind::Landmark && self.buildings.founder[*row] == player)
    }

    /// Landmark ini bekerja: sudah jadi, dan kotanya ada di tangan bangsanya sendiri.
    pub(crate) fn is_awake(&self, landmark: usize) -> bool {
        let founder = self.buildings.founder[landmark];
        self.buildings.done[landmark]
            && founder == self.buildings.owner[landmark]
            && (!self.is_sacred(landmark) || self.keeper_of(landmark) == Some(founder))
    }

    /// Situs ibadah yang masih dipakai (`BGS-13`): tidak pernah diserang, direbut, atau dihancurkan.
    pub(crate) fn is_sacred(&self, row: usize) -> bool {
        self.buildings.kind[row] == BuildingKind::Landmark && {
            let nation = self.players.get(usize::from(self.buildings.founder[row])).and_then(|state| state.nation);
            nation.is_some_and(|nation| self.tables.data.nations[usize::from(nation)].landmark.sacred)
        }
    }

    /// Pemilik kota yang paling dekat dengan situs suci ini. Situsnya sendiri tidak ikut berpindah tangan.
    fn keeper_of(&self, site: usize) -> Option<u8> {
        let here = self.buildings.shape_of(site);
        let cities = self.buildings.rows().filter(|row| self.is_city(*row));
        let near = cities.min_by_key(|city| {
            let shape = self.buildings.shape_of(*city);
            (length(shape.x - here.x, shape.y - here.y), *city)
        });
        near.map(|city| self.buildings.owner[city])
    }

    /// Pemain yang menguasai kota tempat landmark ini berdiri.
    pub(crate) fn landmark_holder(&self, landmark: usize) -> Option<u8> {
        if self.is_sacred(landmark) { self.keeper_of(landmark) } else { Some(self.buildings.owner[landmark]) }
    }

    /// Bangunan ini tidak bisa diserang: landmark yang sudah jadi (`EKO-20`), atau situs suci sejak dibangun.
    pub(crate) fn is_lasting(&self, row: usize) -> bool {
        self.buildings.kind[row] == BuildingKind::Landmark && (self.buildings.done[row] || self.is_sacred(row))
    }

    /// Bangunan ini ditawarkan kepada pemain itu. Landmark hanya sekali, dan hanya untuk yang punya bangsa.
    #[must_use]
    pub fn is_offered(&self, player: u8, kind: BuildingKind) -> bool {
        if kind == BuildingKind::Landmark {
            return self.players[usize::from(player)].nation.is_some() && self.landmark_of(player).is_none();
        }
        let def = self.tables.building(kind);
        def.offered && def.rule.is_none_or(|rule| self.has_rule(player, rule))
    }

    /// Pendapatan tambahan kota tempat landmark berdiri, untuk bangsa yang kekuatan utamanya tidak bisa
    /// diperbesar (`BGS-7`). Persen.
    pub(crate) fn landmark_income(&self, row: usize) -> i32 {
        let owner = self.buildings.owner[row];
        let state = &self.players[usize::from(owner)];
        let Some(nation) = state.nation.filter(|_| state.landmark) else { return 0 };
        if self.tables.amplified[usize::from(nation)] {
            return 0;
        }
        let city = self.landmark_of(owner).and_then(|landmark| self.city_of(landmark));
        if city.is_some() && city == self.city_of(row) { self.tables.data.rules.landmark.city_percent } else { 0 }
    }

    pub(crate) fn hash_heroes(&self, hasher: &mut Hasher) {
        for zone in self.glimpses.iter().chain(&self.truces) {
            zone.hash_into(hasher);
        }
        for player in &self.players {
            for fallen in &player.fallen {
                hasher.word(fallen.kind.into());
                hasher.word(fallen.until);
            }
        }
    }
}
