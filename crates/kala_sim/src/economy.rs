//! Hasil kumpul, deposit, pasar, dan jarahan (§4).

use crate::players::{BASE_PRICE, STOCK_UNIT};
use crate::units::Task;
use crate::world::{Event, World};
use kala_data::{
    BuildingKind, Cost, Deposit, Effect, LandUse, Resource, Source, TICKS_PER_SECOND, TILE, Terrain, TerrainDef,
    UnitClass,
};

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
            player.population += kind.population;
            if let Some(host) = buildings.row(kala_data::EntityId(units.inside[row])) {
                guests[host] = guests[host].saturating_add(1);
            }
            if kind.class == UnitClass::Civ {
                player.workers += 1;
                if units.task[row] == Task::Work
                    && units.goal[row] == crate::units::NO_GOAL
                    && let Some(site) = buildings.row(kala_data::EntityId(units.site[row]))
                {
                    crew[site] = crew[site].saturating_add(1);
                }
            }
        }
        for row in buildings.rows().filter(|row| buildings.done[*row]) {
            let player = &mut players[usize::from(buildings.owner[row])];
            player.population_cap += tables.building(buildings.kind[row]).housing;
        }
        for player in players {
            player.population_cap = player.population_cap.min(tables.data.age(player.age).population_cap);
        }
    }

    /// Unit ini sedang memanen, bukan membangun.
    pub(crate) fn is_gathering(&self, row: usize) -> bool {
        self.buildings.row(kala_data::EntityId(self.units.site[row])).is_some_and(|site| {
            self.buildings.done[site]
                && self.buildings.hp[site] >= self.building_max_hp(site)
                && self.tables.building(self.buildings.kind[site]).workers > 0
        })
    }

    /// Langkah 2 §12.4, sekali per detik.
    pub(crate) fn run_economy(&mut self) {
        self.connect_rails();
        let boosters: Vec<usize> = self.buildings.rows().filter(|row| self.boosts_city(*row)).collect();
        let mut raw = vec![[0_i64; Resource::COUNT]; self.players.len()];
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] || !self.buildings.done[row] {
                continue;
            }
            if self.buildings.kind[row] == BuildingKind::TownCenter {
                raw[usize::from(self.buildings.owner[row])][Resource::Wealth as usize] += self.city_tax(row);
            }
            if self.crew[row] == 0 {
                continue;
            }
            if let Some((resource, amount)) = self.harvest(row, &boosters) {
                raw[usize::from(self.buildings.owner[row])][resource as usize] += amount;
            }
        }
        let recover = i64::from(self.tables.data.rules.market.recover_per_minute * 100);
        let second = i64::from(self.tick / TICKS_PER_SECOND);
        // Selisih dua pembagian, jadi jumlah per menit tepat walaupun per detiknya tidak bulat.
        let recover = (recover * (second + 1) / 60 - recover * second / 60) as i32;
        for (index, raw) in raw.into_iter().enumerate() {
            // Batas niaga berlaku per sumber daya (`EKO-3`).
            let cap = i64::from(self.commerce_cap(index as u8)) * STOCK_UNIT / 60;
            let player = &mut self.players[index];
            for resource in 0..Resource::COUNT {
                let kept = raw[resource].min(cap);
                player.stock[resource] += kept;
                player.raw_income[resource] = (raw[resource] * 60 / STOCK_UNIT) as i32;
                player.income[resource] = (kept * 60 / STOCK_UNIT) as i32;
                let price = &mut player.prices[resource];
                *price += (BASE_PRICE - *price).clamp(-recover, recover);
            }
        }
        self.regrow_forest();
    }

    /// Hasil satu bangunan selama satu detik, dalam satuan stok.
    fn harvest(&mut self, row: usize, boosters: &[usize]) -> Option<(Resource, i64)> {
        let kind = self.buildings.kind[row];
        let def = self.tables.building(kind);
        let owner = usize::from(self.buildings.owner[row]);
        let player = &self.players[owner];
        let crew = i64::from(self.crew[row].min(def.workers));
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
        if let Some(deposit) = self.buildings.deposit[row] {
            amount = self.dig(row, deposit, amount);
        }
        Some((resource, amount))
    }

    /// Bonus riset untuk satu bangunan penghasil, dalam persen.
    fn gather_bonus(&self, row: usize, resource: Resource) -> i32 {
        self.research_bonus(row, resource, None) + self.research_bonus(row, resource, Some(self.buildings.kind[row]))
    }

    /// Riset pemilik bangunan ini untuk satu sumber daya: yang umum, atau khusus satu jenis bangunan.
    fn research_bonus(&self, row: usize, resource: Resource, only: Option<BuildingKind>) -> i32 {
        let bonus = |effect: &Effect| match effect {
            Effect::Gather { resource: what, building, percent } if *what == resource && *building == only => *percent,
            _ => 0,
        };
        self.tables.effects(self.players[usize::from(self.buildings.owner[row])].techs).map(bonus).sum()
    }

    fn boosts_city(&self, row: usize) -> bool {
        self.buildings.done[row] && self.tables.building(self.buildings.kind[row]).city_boost.is_some()
    }

    /// Bonus Pabrik di kota yang sama. Beberapa pabrik di satu kota tidak bertumpuk (§4.5).
    fn city_boost(&self, row: usize, resource: Resource, boosters: &[usize]) -> i32 {
        let near = boosters.iter().filter(|other| self.buildings.owner[**other] == self.buildings.owner[row]);
        let boosts = near.filter_map(|other| {
            let kind = self.buildings.kind[*other];
            let boost = self.tables.building(kind).city_boost.as_ref()?;
            let helps = boost.resources.contains(&resource) && self.city_of(*other) == self.city_of(row);
            helps.then(|| boost.percent + self.research_bonus(*other, resource, Some(kind)))
        });
        boosts.max().unwrap_or(0)
    }

    /// Pajak satu kota selama satu detik (§4.1). Datang tanpa pekerja.
    fn city_tax(&self, row: usize) -> i64 {
        let rules = &self.tables.data.rules;
        let age = self.players[usize::from(self.buildings.owner[row])].age;
        if age < rules.city_tax.age {
            return 0;
        }
        let bonus = self.gather_bonus(row, Resource::Wealth) + self.civic_harvest(row, Resource::Wealth);
        let base = i64::from(self.tables.data.age(age).worker_rate) * STOCK_UNIT / 60;
        let tax = base * i64::from(rules.city_tax.percent) / 100 * i64::from(100 + bonus) / 100;
        if self.is_restless(row) { tax * i64::from(rules.unrest_output) / 100 } else { tax }
    }

    /// Rata-rata hasil medan di bawah lahan.
    fn ground_yield(&self, row: usize, land: LandUse) -> i32 {
        let cells = self.buildings.footprint(row).filter_map(|(x, y)| self.map.cell(x, y));
        let yields = cells.filter_map(|cell| self.tables.data.terrain(self.map.terrain_at(cell)));
        let (sum, count) = yields.fold((0, 0), |(sum, count), terrain| (sum + land_yield(terrain, land), count + 1));
        if count == 0 { 0 } else { sum / count }
    }

    /// Bonus terbesar dari bangunan pendukung di sekitar, misalnya Waduk.
    fn field_boost(&self, row: usize, land: LandUse) -> i32 {
        let here = self.buildings.shape_of(row);
        let boosts = self.buildings.rows().filter_map(|other| {
            let boost = self.tables.building(self.buildings.kind[other]).boost.filter(|boost| boost.land == land)?;
            let helps = self.buildings.owner[other] == self.buildings.owner[row] && self.buildings.done[other];
            let shape = self.buildings.shape_of(other);
            let gap = shape.distance((here.x, here.y)) - here.half;
            (helps && gap <= boost.radius * TILE).then_some(boost.percent)
        });
        boosts.max().unwrap_or(0)
    }

    /// Kota yang baru direbut membuat bangunan di wilayahnya berproduksi separuh (`EKO-19`).
    pub(crate) fn is_restless(&self, building: usize) -> bool {
        self.city_of(building).is_some_and(|city| self.buildings.unrest[city] > self.tick)
    }

    /// Mengambil dari deposit terdekat. Mengembalikan jumlah yang benar-benar didapat.
    fn dig(&mut self, row: usize, deposit: Deposit, amount: i64) -> i64 {
        let corner = (self.buildings.x[row], self.buildings.y[row]);
        let wanted = i64::from(self.buildings.carry[row]) + amount;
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
        (amount - i64::from(whole) * STOCK_UNIT).max(0)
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

    /// Hutan yang belum habis tumbuh satu satuan tiap `forest_regrow_seconds` (`EKO-6`). Tiap detik
    /// hanya sebagian petak yang diperiksa.
    fn regrow_forest(&mut self) {
        let period = self.tables.data.rules.forest_regrow_seconds.cast_unsigned();
        let Some(full) = self.tables.data.deposit(Deposit::Forest).map(|deposit| deposit.amount) else { return };
        let start = self.tick / TICKS_PER_SECOND % period;
        for cell in (start..self.map.cells() as u32).step_by(period as usize) {
            if let Some((Deposit::Forest, amount)) = self.map.deposit_at(cell)
                && amount > 0
                && i32::from(amount) < full
            {
                self.map.set_amount(cell, amount + 1);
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
        let bought = self.quote(player, sell, buy, amount);
        let rules = &self.tables.data.rules.market;
        let shift = i32::from(amount) * rules.shift_per_100;
        let state = &mut self.players[owner];
        state.stock[buy as usize] += i64::from(bought) * STOCK_UNIT;
        let (low, high) = (rules.min_price * 100, rules.max_price * 100);
        state.prices[sell as usize] = (state.prices[sell as usize] - shift).clamp(low, high);
        state.prices[buy as usize] = (state.prices[buy as usize] + shift).clamp(low, high);
    }

    /// Pengetahuan tidak diperdagangkan.
    #[must_use]
    pub const fn is_traded(resource: Resource) -> bool {
        !matches!(resource, Resource::Knowledge)
    }

    /// Potongan penukaran pemain ini, persen.
    #[must_use]
    pub fn market_fee(&self, player: u8) -> i32 {
        self.tables.market_fee(self.players[usize::from(player)].techs)
    }

    /// Jumlah yang didapat untuk penukaran ini, setelah potongan.
    #[must_use]
    pub fn quote(&self, player: u8, sell: Resource, buy: Resource, amount: u16) -> i32 {
        let prices = self.players[usize::from(player)].prices;
        let kept = i64::from(100 - self.market_fee(player));
        let value = i64::from(amount) * i64::from(prices[sell as usize]) * kept;
        (value / (i64::from(prices[buy as usize]) * 100)) as i32
    }

    /// Penyerang menjarah stok yang terkait dengan bangunan ekonomi (`EKO-14`).
    pub(crate) fn loot(&mut self, row: usize, attacker: u8) {
        let resource = match &self.tables.building(self.buildings.kind[row]).source {
            Source::None => return,
            Source::Land(resource, _) | Source::Indoor(resource) => Some(*resource),
            Source::Deposits(kinds) => {
                let deposit = self.buildings.deposit[row].or(kinds.first().copied());
                deposit.and_then(|deposit| self.tables.data.deposit(deposit)).map(|deposit| deposit.resource)
            }
        };
        if let Some(resource) = resource.filter(|_| self.buildings.done[row]) {
            self.plunder(self.buildings.owner[row], attacker, &[resource]);
        }
    }

    pub(crate) fn plunder(&mut self, victim: u8, attacker: u8, resources: &[Resource]) {
        let percent = i64::from(self.tables.data.rules.loot_percent);
        for resource in resources {
            let slot = *resource as usize;
            let share = self.players[usize::from(victim)].stock[slot] * percent / 100;
            self.players[usize::from(victim)].stock[slot] -= share;
            self.players[usize::from(attacker)].stock[slot] += share;
        }
    }
}
