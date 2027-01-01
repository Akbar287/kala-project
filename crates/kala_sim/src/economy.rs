//! Hasil kumpul, deposit, pasar, dan jarahan (§4).

use crate::avoid::length;
use crate::players::{BASE_PRICE, STOCK_UNIT};
use crate::tables::{gathers, times};
use crate::units::{Step, Task};
use crate::world::{Event, World};
use kala_data::{
    BuildingKind, Cost, Deposit, Effect, FieldBoost, Flood, LandUse, Policy, Resource, Source, TICKS_PER_SECOND, TILE,
    Terrain, TerrainDef, UnitClass,
};

/// Jala menjangkau ikan sejauh ini.
const NET: i32 = 2 * TILE;

/// Hasil lahan di satu medan, dalam persen.
pub(crate) const fn land_yield(terrain: &TerrainDef, land: LandUse) -> i32 {
    match land {
        LandUse::Farm => terrain.farm,
        LandUse::Ranch => terrain.ranch,
        LandUse::Plantation => terrain.plantation,
    }
}

impl World {
    /// Menghitung ulang angka yang diturunkan dari tabel unit dan bangunan.
    pub(crate) fn census(&mut self) {
        let Self { players, units, tables, buildings, crew, guests, .. } = self;
        for player in players.iter_mut() {
            (player.workers, player.population, player.population_cap) = (0, 0, 0);
        }
        crew.clear();
        crew.resize(buildings.len(), 0);
        guests.clear();
        guests.resize(buildings.len(), 0);
        for row in units.rows() {
            let kind = &tables.kinds[usize::from(units.kind[row])];
            let player = &mut players[usize::from(units.owner[row])];
            // Milisi tidak memakan populasi (`TMP-11`), begitu juga gerobak kota. Penduduk kotanya ikut
            // berjalan, jadi daya tampungnya tidak hilang (`MovableCity`).
            if let Some(freight) = BuildingKind::ALL.get(usize::from(units.freight[row])) {
                player.population_cap += tables.native(player.nation, *freight, player.age).housing;
            } else if !units.militia[row] {
                player.population += kind.population;
            }
            if let Some(host) = buildings.row(kala_data::EntityId(units.inside[row])) {
                guests[host] = guests[host].saturating_add(1);
            }
            if kind.class == UnitClass::Civ {
                player.workers += 1;
            }
            if units.task[row] == Task::Work
                && units.goal[row] == crate::units::NO_GOAL
                && let Some(site) = buildings.row(kala_data::EntityId(units.site[row]))
            {
                crew[site] = crew[site].saturating_add(1);
            }
        }
        for row in buildings.rows().filter(|row| buildings.done[*row]) {
            let kind = buildings.kind[row];
            let founder = players.get(usize::from(buildings.founder[row])).filter(|_| !buildings.plain[row]);
            let nation = founder.and_then(|founder| founder.nation);
            let player = &mut players[usize::from(buildings.owner[row])];
            player.population_cap += tables.native(nation, kind, player.age).housing;
            if kind == BuildingKind::House {
                player.population_cap += tables.total(player.perks(), 0, |effect| match effect {
                    Effect::HousePop { flat } => *flat,
                    _ => 0,
                });
            }
        }
        for player in players {
            let more = |pick: fn(i32, i32) -> i32| {
                tables.total(player.perks(), 0, |effect| match effect {
                    Effect::PopCap { flat, percent } => pick(*flat, *percent),
                    _ => 0,
                })
            };
            let limit = times(tables.data.age(player.age).population_cap, 100 + more(|_, percent| percent));
            let limit = limit + more(|flat, _| flat);
            player.population_cap = player.population_cap.min(limit);
        }
    }

    /// Unit ini sedang memanen, bukan membangun.
    pub(crate) fn is_gathering(&self, row: usize) -> bool {
        self.buildings.row(kala_data::EntityId(self.units.site[row])).is_some_and(|site| {
            self.buildings.done[site]
                && self.buildings.hp[site] >= self.building_max_hp(site)
                && self.def_of(site).workers > 0
        })
    }

    /// Langkah 2 §12.4, sekali per detik.
    pub(crate) fn run_economy(&mut self) {
        self.connect_rails();
        let boosters = self.boosters();
        let mut raw = vec![[0_i64; Resource::COUNT]; self.players.len()];
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] || !self.buildings.done[row] || self.is_halted(row) {
                continue;
            }
            if self.buildings.kind[row] == BuildingKind::TownCenter {
                raw[usize::from(self.buildings.owner[row])][Resource::Wealth as usize] += self.city_tax(row);
            }
            if let Some(wealth) = self.post_income(row) {
                let raw = &mut raw[usize::from(self.buildings.owner[row])];
                raw[Resource::Wealth as usize] += i64::from(wealth) * STOCK_UNIT / 60;
            }
            if self.crew[row] == 0 {
                continue;
            }
            if let Some((resource, amount)) = self.harvest(row, &boosters) {
                let raw = &mut raw[usize::from(self.buildings.owner[row])];
                raw[resource as usize] += amount;
                if let Some((resource, amount)) = self.byproduct(row, amount) {
                    raw[resource as usize] += amount;
                }
            }
        }
        self.run_fishing(&mut raw);
        self.run_goods(&mut raw);
        self.run_trade(&mut raw);
        self.run_grants(&mut raw);
        self.run_funds(&mut raw);
        self.run_echoes(&mut raw);
        self.run_guardians();
        let recover = i64::from(self.tables.data.rules.market.recover_per_minute * 100);
        let second = i64::from(self.tick / TICKS_PER_SECOND);
        // Selisih dua pembagian, jadi jumlah per menit tepat walaupun per detiknya tidak bulat.
        let recover = (recover * (second + 1) / 60 - recover * second / 60) as i32;
        for (index, raw) in raw.into_iter().enumerate() {
            // Batas niaga berlaku per sumber daya (`EKO-3`).
            let caps = Resource::ALL.map(|resource| i64::from(self.commerce_cap(index as u8, resource)));
            let saving = self.saving_rate(index as u8);
            let shunned = i64::from(self.shunned_by(index as u8));
            let player = &mut self.players[index];
            for resource in 0..Resource::COUNT {
                let cap = caps[resource] * STOCK_UNIT / 60;
                // Tambahan bot Sangat Sulit (§9) dihitung sesudah batas niaga, jadi selalu tepat sebesar itu.
                let mut kept = raw[resource].min(cap) * i64::from(100 + i32::from(player.extra)) / 100;
                if resource == Resource::Energy as usize && saving > 0 {
                    let saved = kept * saving / 100;
                    kept -= saved;
                    player.special.fund += saved;
                }
                if resource == Resource::Wealth as usize {
                    kept -= kept * shunned / 100;
                }
                player.stock[resource] += kept;
                player.raw_income[resource] = (raw[resource] * 60 / STOCK_UNIT) as i32;
                player.income[resource] = (kept * 60 / STOCK_UNIT) as i32;
                let price = &mut player.prices[resource];
                *price += (BASE_PRICE - *price).clamp(-recover, recover);
            }
        }
        self.regrow_deposits();
    }

    /// Pemasukan tetap dan bunga stok dari kekuatan bangsa.
    fn run_grants(&self, raw: &mut [[i64; Resource::COUNT]]) {
        for (player, raw) in self.players.iter().zip(raw).filter(|(player, _)| player.nation.is_some()) {
            for (effect, scale) in self.tables.effects(player.perks(), 0) {
                let (resource, per_minute) = match effect {
                    Effect::FlatIncome { resource, amount, workers } => {
                        let rate = self.tables.data.age(player.age).worker_rate;
                        (*resource, i64::from(amount + workers * rate) * STOCK_UNIT)
                    }
                    Effect::Interest { resource, percent, max } => {
                        let interest = player.stock[*resource as usize] * i64::from(*percent) / 100;
                        (*resource, interest.min(i64::from(*max) * STOCK_UNIT))
                    }
                    _ => continue,
                };
                raw[resource as usize] += per_minute * i64::from(scale) / 100 / 60;
            }
        }
    }

    /// Bangunan yang menambah hasil bangunan lain di kotanya.
    pub(crate) fn boosters(&self) -> Vec<usize> {
        self.buildings.rows().filter(|row| self.boosts_city(*row)).collect()
    }

    /// Hasil satu bangunan per menit sekarang, dengan semua bonusnya.
    pub(crate) fn output_of(&self, row: usize) -> i32 {
        self.yield_of(row, &self.boosters()).map_or(0, |(_, amount)| (amount * 60 / STOCK_UNIT) as i32)
    }

    /// Hasil satu bangunan selama satu detik, dalam satuan stok, sebelum dikurangi isi depositnya.
    fn yield_of(&self, row: usize, boosters: &[usize]) -> Option<(Resource, i64)> {
        self.yield_by(row, self.crew.get(row).copied().unwrap_or(0), boosters)
    }

    /// Hasil satu bangunan selama satu detik dengan pekerja sebanyak ini.
    pub(crate) fn yield_by(&self, row: usize, crew: u8, boosters: &[usize]) -> Option<(Resource, i64)> {
        let def = self.def_of(row);
        let player = &self.players[usize::from(self.buildings.owner[row])];
        let crew = i64::from(crew.min(def.workers));
        let (resource, ground, boost) = match &def.source {
            Source::None => return None,
            Source::Indoor(resource) => (*resource, def.output, 0),
            Source::Land(resource, land) => (*resource, self.ground_yield(row, *land), self.field_boost(row, *land)),
            Source::Deposits(_) => {
                let deposit = self.buildings.deposit[row]?;
                (self.tables.data.deposit(deposit)?.resource, 100, 0)
            }
        };
        let percent = self.gather_bonus(row, resource)
            + self.civic_harvest(row, resource)
            + self.city_boost(row, resource, boosters)
            + self.rail_boost(row);
        // Satu pekerja menghasilkan `worker_rate` per menit: `worker_rate × 60.000 / 60` per detik.
        let rate = i64::from(self.tables.data.age(player.age).worker_rate) * STOCK_UNIT / 60;
        let mut amount = crew * rate * i64::from(100 + percent + boost) / 100 * i64::from(ground) / 100;
        if self.is_restless(row) {
            amount = amount * i64::from(self.tables.data.rules.unrest_output) / 100;
        }
        Some((resource, amount))
    }

    /// Memanen satu bangunan selama satu detik.
    fn harvest(&mut self, row: usize, boosters: &[usize]) -> Option<(Resource, i64)> {
        let (resource, amount) = self.yield_of(row, boosters)?;
        let deposit = self.buildings.deposit[row];
        Some((resource, deposit.map_or(amount, |deposit| self.dig(row, deposit, amount))))
    }

    /// Bonus riset dan bangsa untuk satu bangunan penghasil, dalam persen.
    fn gather_bonus(&self, row: usize, resource: Resource) -> i32 {
        self.landmark_income(row)
            + self.local_harvest(row, resource)
            + self.site_total(row, gathers(resource, None))
            + self.site_total(row, gathers(resource, Some(self.buildings.kind[row])))
    }

    /// Umur deposit yang digali di sini, persen tambahannya.
    fn deposit_life(&self, row: usize, deposit: Deposit) -> i32 {
        self.site_total(row, |effect| match effect {
            Effect::DepositLife { deposits, percent, .. } if deposits.contains(&deposit) => *percent,
            _ => 0,
        })
    }

    fn boosts_city(&self, row: usize) -> bool {
        self.buildings.done[row] && self.def_of(row).city_boost.is_some()
    }

    /// Bonus Pabrik di kota yang sama. Beberapa pabrik di satu kota tidak bertumpuk (§4.5).
    fn city_boost(&self, row: usize, resource: Resource, boosters: &[usize]) -> i32 {
        let near = boosters.iter().filter(|other| self.buildings.owner[**other] == self.buildings.owner[row]);
        let boosts = near.filter_map(|other| {
            let kind = self.buildings.kind[*other];
            let boost = self.def_of(*other).city_boost.as_ref()?;
            let helps = boost.resources.contains(&resource) && self.city_of(*other) == self.city_of(row);
            helps.then(|| boost.percent + self.site_total(*other, gathers(resource, Some(kind))))
        });
        boosts.max().unwrap_or(0)
    }

    /// Pajak satu kota selama satu detik (§4.1). Datang tanpa pekerja.
    fn city_tax(&self, row: usize) -> i64 {
        let rules = &self.tables.data.rules;
        let age = self.players[usize::from(self.buildings.owner[row])].age;
        if age < rules.city_tax.age || self.buildings.owner[row] == self.neutral() {
            return 0;
        }
        let bonus = self.gather_bonus(row, Resource::Wealth) + self.civic_harvest(row, Resource::Wealth);
        let base = i64::from(self.tables.data.age(age).worker_rate) * STOCK_UNIT / 60;
        let tax = base * i64::from(rules.city_tax.percent) / 100 * i64::from(100 + bonus) / 100;
        if self.is_restless(row) { tax * i64::from(rules.unrest_output) / 100 } else { tax }
    }

    /// Rata-rata hasil medan di bawah lahan.
    fn ground_yield(&self, row: usize, land: LandUse) -> i32 {
        // Ladang danau yang direbut tetap subur, jadi yang dihitung pendirinya.
        let corner = (self.buildings.x[row], self.buildings.y[row]);
        self.yield_at(self.buildings.founder[row], corner, self.buildings.size[row], land)
    }

    pub(crate) fn yield_at(&self, player: u8, corner: (i32, i32), size: u8, land: LandUse) -> i32 {
        let side = i32::from(size);
        let own = self.own_soil(player, land);
        let cells =
            (0..side * side).filter_map(|index| self.map.cell(corner.0 + index % side, corner.1 + index / side));
        let yields = cells.filter_map(|cell| self.tables.data.terrain(self.map.terrain_at(cell)));
        let (sum, count) = yields.fold((0, 0), |(sum, count), terrain| {
            let own = own.filter(|(soil, _)| soil.contains(&terrain.kind));
            (sum + own.map_or_else(|| land_yield(terrain, land), |(_, percent)| percent), count + 1)
        });
        if count == 0 { 0 } else { sum / count }
    }

    /// Bonus terbesar dari bangunan pendukung di sekitar, misalnya Waduk.
    pub(crate) fn field_boost(&self, row: usize, land: LandUse) -> i32 {
        let here = self.buildings.shape_of(row);
        let boosts = self.buildings.rows().filter_map(|other| {
            let boost = self.def_of(other).boost.as_ref().filter(|boost| boost.land == land)?;
            let helps = self.buildings.owner[other] == self.buildings.owner[row] && self.buildings.done[other];
            let shape = self.buildings.shape_of(other);
            let gap = shape.distance((here.x, here.y)) - here.half;
            if !helps || gap > boost.farthest() * TILE || gap > self.boost_reach(other, boost) * TILE {
                return None;
            }
            let flood = boost
                .flood
                .as_ref()
                .filter(|flood| self.is_flooding(flood) && self.borders(row, &flood.terrain, flood.tiles));
            Some(boost.percent + flood.map_or(0, |flood| flood.percent))
        });
        boosts.max().unwrap_or(0)
    }

    /// Jangkauan bangunan pendukung ini, petak. Yang tersambung ke sumber airnya lebih jauh.
    fn boost_reach(&self, row: usize, boost: &FieldBoost) -> i32 {
        let wide = boost.wide.as_ref().filter(|wide| self.borders(row, &wide.terrain, wide.tiles));
        wide.map_or(boost.radius, |wide| wide.radius)
    }

    fn borders(&self, row: usize, terrain: &[Terrain], tiles: i32) -> bool {
        self.has_terrain_near((self.buildings.x[row], self.buildings.y[row]), self.buildings.size[row], terrain, tiles)
    }

    /// Sungai sedang meluap. Yang pertama datang setelah satu jeda penuh.
    pub(crate) const fn is_flooding(&self, flood: &Flood) -> bool {
        let second = (self.tick / TICKS_PER_SECOND).cast_signed();
        second >= flood.every && second % flood.every < flood.lasts
    }

    /// Kota yang baru direbut membuat bangunan di wilayahnya berproduksi separuh (`EKO-19`).
    pub(crate) fn is_restless(&self, building: usize) -> bool {
        self.city_of(building).is_some_and(|city| self.buildings.unrest[city] > self.tick)
    }

    /// Mengambil dari deposit terdekat. Mengembalikan jumlah yang benar-benar didapat.
    fn dig(&mut self, row: usize, deposit: Deposit, amount: i64) -> i64 {
        let corner = (self.buildings.x[row], self.buildings.y[row]);
        // Deposit yang lebih awet berkurang lebih sedikit untuk hasil yang sama.
        let life = i64::from(100 + self.deposit_life(row, deposit));
        let wanted = i64::from(self.buildings.carry[row]) + amount * 100 / life;
        let mut whole = (wanted / STOCK_UNIT) as i32;
        let nearest = |world: &Self| {
            let cells = world.deposit_cells(corner, world.buildings.size[row]);
            let full = cells.filter(|(_, cell)| {
                world.map.deposit_at(*cell).is_some_and(|(kind, amount)| kind == deposit && amount > 0)
            });
            full.min().map(|(_, cell)| cell)
        };
        while whole > 0 {
            let Some(cell) = nearest(self) else { break };
            let left = self.map.deposit_at(cell).map_or(0, |(_, amount)| i32::from(amount));
            let taken = left.min(whole);
            whole -= taken;
            if taken == left {
                self.exhaust(cell, deposit);
            } else {
                self.map.set_amount(cell, (left - taken) as u16);
            }
        }
        self.buildings.carry[row] = (wanted % STOCK_UNIT) as i32;
        if nearest(self).is_none() {
            // Tambang bisa berpindah ke deposit lain yang masih terjangkau. Kalau tidak ada, bubar.
            self.buildings.deposit[row] = self.deposit_for(self.buildings.kind[row], corner);
            if self.buildings.deposit[row].is_none() {
                self.dismiss_crew(row);
            }
        }
        (amount - i64::from(whole) * STOCK_UNIT * life / 100).max(0)
    }

    fn exhaust(&mut self, cell: u32, deposit: Deposit) {
        self.map.set_deposit(cell, None, 0);
        if deposit == Deposit::Forest {
            self.map.set_terrain(cell, Terrain::Grass);
        }
        self.events.push(Event::Ground { cell });
    }

    fn dismiss_crew(&mut self, row: usize) {
        let id = self.buildings.id(row).0;
        for unit in 0..self.units.len() {
            if self.units.alive[unit] && self.units.task[unit] == Task::Work && self.units.site[unit] == id {
                self.next_step(unit);
            }
        }
    }

    /// Hutan dan ikan yang belum habis bertambah satu satuan tiap `regrow_seconds` (`EKO-6`). Tiap detik
    /// hanya sebagian petak yang diperiksa.
    fn regrow_deposits(&mut self) {
        for index in 0..self.tables.data.deposits.len() {
            let def = self.tables.data.deposits[index];
            if def.regrow_seconds <= 0 {
                continue;
            }
            let period = def.regrow_seconds.cast_unsigned();
            let start = self.tick / TICKS_PER_SECOND % period;
            for cell in (start..self.map.cells() as u32).step_by(period as usize) {
                if let Some((deposit, amount)) = self.map.deposit_at(cell)
                    && deposit == def.kind
                    && amount > 0
                    && i32::from(amount) < def.amount
                {
                    self.map.set_amount(cell, amount + 1);
                }
            }
            self.regrow_faster(def.kind, def.amount, period);
        }
    }

    /// Pertumbuhan tambahan di wilayah pemain yang kekuatannya mempercepatnya.
    fn regrow_faster(&mut self, kind: Deposit, full: i32, period: u32) {
        for player in 0..self.player_count() {
            let faster = self.player_total(player, |effect| match effect {
                Effect::DepositLife { deposits, regrow, .. } if deposits.contains(&kind) => *regrow,
                _ => 0,
            });
            if faster <= 0 {
                continue;
            }
            let period = (period * 100 / faster.cast_unsigned()).max(1);
            let start = self.tick / TICKS_PER_SECOND % period;
            for cell in (start..self.map.cells() as u32).step_by(period as usize) {
                if let Some((deposit, amount)) = self.map.deposit_at(cell)
                    && deposit == kind
                    && (1..full).contains(&i32::from(amount))
                    && self.in_territory(player, self.map.cell_center(cell))
                {
                    self.map.set_amount(cell, amount + 1);
                }
            }
        }
    }

    fn is_fisher(&self, row: usize) -> bool {
        self.tables.data.units[usize::from(self.units.kind[row])].fishes > 0
    }

    /// Petak ikan yang belum habis di perairan yang sama, paling dekat dengan satu petak.
    fn fish_near(&self, row: usize, cell: u32, radius: i32) -> Option<u32> {
        let (lane, region) = (self.map.lane(self.travel_of(row)), self.region_of(row));
        let (x, y) = lane.cell_xy(cell);
        let stocked = |cell: &u32| matches!(self.map.deposit_at(*cell), Some((Deposit::Fish, amount)) if amount > 0);
        let near = lane.disc((x, y), radius).filter(|cell| lane.region(*cell) == region).filter(stocked);
        near.min_by_key(|cell| {
            let (cx, cy) = lane.cell_xy(*cell);
            ((cx - x).pow(2) + (cy - y).pow(2), *cell)
        })
    }

    /// Mengarahkan nelayan ke ikan di titik ini. `false` kalau bukan nelayan atau tidak ada ikan.
    pub(crate) fn order_fish(&mut self, row: usize, (x, y): (i32, i32), queued: bool) -> bool {
        let shoal = self.map.cell_at(x, y).filter(|_| self.is_fisher(row));
        let Some(cell) = shoal.and_then(|cell| self.fish_near(row, cell, 1)) else { return false };
        let step = Step { task: Task::Fish, site: cell, goal: cell, slot: self.map.cell_center(cell), near: 3 * TILE };
        self.give(row, step, queued);
        true
    }

    /// Nelayan mencari ikan sendiri di sekitarnya.
    pub(crate) fn seek_fish(&mut self, row: usize) -> bool {
        let radius = self.tables.data.rules.naval.fish_search;
        let here = self.map.cell_at(self.units.x[row], self.units.y[row]).filter(|_| self.is_fisher(row));
        let Some(cell) = here.and_then(|cell| self.fish_near(row, cell, radius)) else { return false };
        self.order_fish(row, self.map.cell_center(cell), false)
    }

    /// Tangkapan semua kapal nelayan selama satu detik (`EKO-6`).
    fn run_fishing(&mut self, raw: &mut [[i64; Resource::COUNT]]) {
        for row in 0..self.units.len() {
            if !self.units.is_out(row) || self.units.task[row] != Task::Fish {
                continue;
            }
            let (owner, cell) = (usize::from(self.units.owner[row]), self.units.site[row]);
            let Some((Deposit::Fish, left)) = self.map.deposit_at(cell).filter(|(_, left)| *left > 0) else {
                if !self.seek_fish(row) {
                    self.next_step(row);
                }
                continue;
            };
            let (x, y) = self.map.cell_center(cell);
            if length(x - self.units.x[row], y - self.units.y[row]) > NET {
                continue;
            }
            let player = &self.players[owner];
            let agrarian = player.policy == Some(Policy::Agrarian);
            let bonus = self.tables.total(player.perks(), 0, gathers(Resource::Food, None))
                + self.tables.total(player.perks(), 0, gathers(Resource::Food, Some(BuildingKind::Dock)))
                + if agrarian { self.tables.data.rules.policy.food } else { 0 };
            let share = self.tables.data.units[usize::from(self.units.kind[row])].fishes;
            let rate = i64::from(self.tables.data.age(player.age).worker_rate) * STOCK_UNIT / 60;
            let wanted =
                i64::from(self.units.carry[row]) + rate * i64::from(share) / 100 * i64::from(100 + bonus) / 100;
            let whole = ((wanted / STOCK_UNIT) as i32).min(left.into());
            self.units.carry[row] = (wanted % STOCK_UNIT) as i32;
            raw[owner][Resource::Food as usize] += i64::from(whole) * STOCK_UNIT;
            let life = 100
                + self.player_total(owner as u8, |effect| match effect {
                    Effect::DepositLife { deposits, percent, .. } if deposits.contains(&Deposit::Fish) => *percent,
                    _ => 0,
                });
            // Pecahannya digilir menurut waktu, jadi jumlah yang diambil tepat dalam jangka panjang.
            let turn = (self.tick / TICKS_PER_SECOND * 37 % life.cast_unsigned()).cast_signed();
            let taken = (whole * 100 + turn) / life;
            if taken == i32::from(left) {
                self.exhaust(cell, Deposit::Fish);
            } else {
                self.map.set_amount(cell, left - taken as u16);
            }
        }
    }

    /// Menukar sumber daya di Pasar (`EKO-9`).
    pub(crate) fn trade(&mut self, player: u8, sell: Resource, buy: Resource, amount: u16) {
        let age = self.players[usize::from(player)].age;
        let open = |resource| Self::is_traded(resource) && Self::is_open(resource, age);
        let market = self.buildings.rows().any(|row| {
            self.buildings.owner[row] == player
                && self.buildings.kind[row] == BuildingKind::Market
                && self.buildings.done[row]
        });
        let owner = usize::from(player);
        let price = Cost::from_amounts(std::array::from_fn(|i| if i == sell as usize { i32::from(amount) } else { 0 }));
        if !market || sell == buy || amount == 0 || !open(sell) || !open(buy) || !self.players[owner].pay(&price) {
            return;
        }
        let (bought, prices) = self.exchange(player, sell, buy, amount);
        let state = &mut self.players[owner];
        state.stock[buy as usize] += i64::from(bought) * STOCK_UNIT;
        (state.prices[sell as usize], state.prices[buy as usize]) = prices;
    }

    /// Hasil penukaran setelah potongan, dan harga kedua barang sesudahnya. Harganya bergeser tiap 100
    /// unit, jadi satu penukaran besar tidak lebih murah daripada banyak penukaran kecil.
    fn exchange(&self, player: u8, sell: Resource, buy: Resource, amount: u16) -> (i32, (i32, i32)) {
        let prices = self.players[usize::from(player)].prices;
        self.exchange_at(player, sell, buy, amount, prices)
    }

    /// Penukaran seandainya harga di Pasar sebesar ini.
    fn exchange_at(
        &self,
        player: u8,
        sell: Resource,
        buy: Resource,
        amount: u16,
        prices: [i32; Resource::COUNT],
    ) -> (i32, (i32, i32)) {
        let rules = &self.tables.data.rules.market;
        let (low, high) = (rules.min_price * 100, rules.max_price * 100);
        let better = self.player_total(player, |effect| match effect {
            Effect::MarketRate { percent } => *percent,
            Effect::Sell { resource, percent } if resource.covers(sell) => *percent,
            _ => 0,
        });
        let kept = i64::from((100 - self.market_fee(player)) * (100 + better));
        let (mut selling, mut buying) = (prices[sell as usize], prices[buy as usize]);
        let (mut left, mut bought) = (i32::from(amount), 0);
        while left > 0 {
            let part = left.min(100);
            bought += (i64::from(part) * i64::from(selling) * kept / (i64::from(buying) * 10_000)) as i32;
            let shift = part * rules.shift_per_100;
            (selling, buying) = ((selling - shift).clamp(low, high), (buying + shift).clamp(low, high));
            left -= part;
        }
        (bought, (selling, buying))
    }

    /// Pengetahuan tidak diperdagangkan.
    #[must_use]
    pub const fn is_traded(resource: Resource) -> bool {
        !matches!(resource, Resource::Knowledge)
    }

    /// Potongan penukaran pemain ini, persen.
    #[must_use]
    pub fn market_fee(&self, player: u8) -> i32 {
        self.tables.market_fee(self.players[usize::from(player)].perks())
    }

    /// Jumlah yang didapat untuk penukaran ini, setelah potongan.
    #[must_use]
    pub fn quote(&self, player: u8, sell: Resource, buy: Resource, amount: u16) -> i32 {
        self.exchange(player, sell, buy, amount).0
    }

    /// Jumlah yang didapat kalau penukarannya ditunda sekian detik dan tidak ada penukaran lain (`ZAI-2`).
    pub(crate) fn quote_later(&self, player: u8, sell: Resource, buy: Resource, amount: u16, seconds: i32) -> i32 {
        let recover = self.tables.data.rules.market.recover_per_minute * 100 * seconds / 60;
        let settle = |price: i32| price + (BASE_PRICE - price).clamp(-recover, recover);
        let prices = self.players[usize::from(player)].prices.map(settle);
        self.exchange_at(player, sell, buy, amount, prices).0
    }

    /// Penyerang menjarah stok yang terkait dengan bangunan ekonomi (`EKO-14`).
    pub(crate) fn loot(&mut self, row: usize, attacker: u8, by: Option<usize>) {
        let resource = match &self.def_of(row).source {
            Source::None => return,
            Source::Land(resource, _) | Source::Indoor(resource) => Some(*resource),
            Source::Deposits(kinds) => {
                let deposit = self.buildings.deposit[row].or(kinds.first().copied());
                deposit.and_then(|deposit| self.tables.data.deposit(deposit)).map(|deposit| deposit.resource)
            }
        };
        if let Some(resource) = resource.filter(|_| self.buildings.done[row]) {
            let site = self.buildings.id(row).0;
            let bonus = by.map_or(0, |by| {
                self.unit_total(by, Some(site), |effect| match effect {
                    Effect::Plunder { percent, .. } => *percent,
                    _ => 0,
                })
            });
            self.plunder(self.buildings.owner[row], attacker, &[resource], bonus);
        }
    }

    /// Memindahkan sebagian stok korban, `bonus` persen lebih banyak dari biasanya.
    pub(crate) fn plunder(&mut self, victim: u8, attacker: u8, resources: &[Resource], bonus: i32) {
        for resource in resources {
            let kept = self.player_total(victim, |effect| match effect {
                Effect::LootProtect { resource: what, percent, .. } if what.covers(*resource) => *percent,
                _ => 0,
            });
            let percent = times(times(self.tables.data.rules.loot_percent, 100 + bonus), (100 - kept).max(0));
            let (slot, percent) = (*resource as usize, i64::from(percent.min(100)));
            let share = self.players[usize::from(victim)].stock[slot] * percent / 100;
            self.players[usize::from(victim)].stock[slot] -= share;
            self.players[usize::from(attacker)].stock[slot] += share;
        }
    }
}
