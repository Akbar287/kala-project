//! Rute dagang (`EKO-10`): karavan antarpasar dan kapal dagang antardermaga.
//!
//! Hasilnya mengalir tiap detik selama pengangkutnya hidup, sejak ia pertama kali sampai di tujuan.
//! Besarnya sebanding jarak dan kecepatan, jadi rute jauh lebih untung tetapi lebih mudah dicegat.

use crate::avoid::length;
use crate::lane::{NO_REGION, Way};
use crate::players::STOCK_UNIT;
use crate::tables::{gathers, trades};
use crate::units::{NO_GOAL, Step, Task};
use crate::world::World;
use kala_data::{BuildingKind, EntityId, Pact, Resource, Route, TICKS_PER_SECOND, TILE, Travel, sort_by_key};

impl World {
    /// Hasil unit ini di rute dagang dibanding karavan biasa, persen. 0 berarti bukan pengangkut barang.
    fn haulage(&self, row: usize) -> i32 {
        self.tables.data.units[usize::from(self.units.kind[row])].trades
    }

    /// Jenis bangunan pangkal rute untuk lajur ini.
    const fn hub_kind(travel: Travel) -> BuildingKind {
        if travel.is_water() { BuildingKind::Dock } else { BuildingKind::Market }
    }

    fn is_working(&self, site: usize) -> bool {
        self.buildings.done[site] && self.buildings.hp[site] > 0
    }

    /// Pangkal rute milik pemain ini.
    fn hubs(&self, player: u8, travel: Travel) -> impl Iterator<Item = usize> + '_ {
        self.buildings.rows().filter(move |row| {
            self.buildings.owner[*row] == player
                && self.buildings.kind[*row] == Self::hub_kind(travel)
                && self.is_working(*row)
        })
    }

    /// Bangunan ini bisa dikunjungi rute dagang pemain: milik sendiri, netral, atau mitra dagang.
    fn welcomes(&self, player: u8, travel: Travel, fair: usize) -> bool {
        let kind = self.buildings.kind[fair];
        let fits = kind == Self::hub_kind(travel) || (kind == BuildingKind::TownCenter && !travel.is_water());
        fits && self.is_working(fair) && self.pact(player, self.buildings.owner[fair]) >= Pact::Trade
    }

    pub(crate) fn tiles_between(&self, a: usize, b: usize) -> i32 {
        let (a, b) = (self.buildings.shape_of(a), self.buildings.shape_of(b));
        length(a.x - b.x, a.y - b.y) / TILE
    }

    /// Kedua ujung ini membentuk rute yang sah.
    fn is_route(&self, player: u8, travel: Travel, hub: usize, fair: usize) -> bool {
        let own = self.buildings.owner[fair] == player;
        let same_city = own && !travel.is_water() && self.city_of(hub) == self.city_of(fair);
        self.buildings.owner[hub] == player
            && self.buildings.kind[hub] == Self::hub_kind(travel)
            && self.is_working(hub)
            && self.welcomes(player, travel, fair)
            && hub != fair
            && !same_city
            && self.tiles_between(hub, fair) >= self.tables.data.rules.trade.min_tiles
    }

    /// Rute yang sedang berpangkal di bangunan ini.
    pub(crate) fn routes_from(&self, hub: u32) -> i32 {
        let units = &self.units;
        units.rows().filter(|row| units.task[*row] == Task::Trade && units.hub[*row] == hub).count() as i32
    }

    /// Rute pemain yang sudah sampai di kota ini, lewat darat atau lewat dermaganya.
    pub(crate) fn routes_to(&self, player: u8, town: EntityId) -> i32 {
        let Some(town) = self.buildings.row(town) else { return 0 };
        let routes = self.units.rows().filter(|row| {
            self.units.owner[*row] == player && self.units.task[*row] == Task::Trade && self.units.traded[*row]
        });
        routes.filter(|row| self.trades_with(*row, town)).count() as i32
    }

    /// Rute unit ini menuju kota itu, atau pasar dan dermaga miliknya.
    pub(crate) fn trades_with(&self, unit: usize, town: usize) -> bool {
        let fair = self.buildings.row(EntityId(self.units.fair[unit]));
        fair.is_some_and(|fair| fair == town || self.city_of(fair) == Some(town))
    }

    /// Hasil satu rute per detik, dalam satuan stok.
    pub(crate) fn route_yield(&self, player: u8, kind: u8, hub: usize, fair: usize) -> i64 {
        let rules = &self.tables.data.rules.trade;
        let state = &self.players[usize::from(player)];
        let perks = state.perks();
        let (share, travel) =
            (self.tables.data.units[usize::from(kind)].trades, self.tables.kinds[usize::from(kind)].travel);
        let route = if travel.is_water() { Route::Sea } else { Route::Land };
        let bonus = self.site_total(hub, trades(route))
            + self.guild_of(hub)
            + self.site_total(hub, gathers(Resource::Wealth, None))
            + self.civic_harvest(hub, Resource::Wealth);
        let foreign = if self.buildings.owner[fair] == player { 0 } else { rules.foreign_percent };
        let tiles = self.tiles_between(hub, fair).min(rules.max_tiles);
        let rate = i64::from(self.tables.data.age(state.age).worker_rate) * STOCK_UNIT / 60;
        let mut amount = rate * i64::from(tiles) / i64::from(rules.tiles_per_worker) * i64::from(share) / 100;
        for percent in [bonus, foreign, self.tables.quickness(kind, perks)] {
            amount = amount * i64::from(100 + percent) / 100;
        }
        if self.is_restless(hub) { amount * i64::from(self.tables.data.rules.unrest_output) / 100 } else { amount }
    }

    /// Hasil rute unit ini per menit, atau `None` kalau ia tidak sedang berdagang.
    #[must_use]
    pub fn route_income(&self, unit: EntityId) -> Option<i32> {
        let row = self.units.row(unit).filter(|row| self.units.task[*row] == Task::Trade)?;
        let (hub, fair) = self.ends(row)?;
        let per_second = self.route_yield(self.units.owner[row], self.units.kind[row], hub, fair);
        Some(if self.units.traded[row] { (per_second * 60 / STOCK_UNIT) as i32 } else { 0 })
    }

    fn ends(&self, row: usize) -> Option<(usize, usize)> {
        let hub = self.buildings.row(EntityId(self.units.hub[row]))?;
        Some((hub, self.buildings.row(EntityId(self.units.fair[row]))?))
    }

    /// Kedua ujung terjangkau dari daerah ini.
    fn is_reachable(&self, way: Way, region: u16, hub: usize, fair: usize) -> bool {
        let center = |site: usize| (self.buildings.shape_of(site).x, self.buildings.shape_of(site).y);
        self.door(way, region, hub, center(fair)).is_some() && self.door(way, region, fair, center(hub)).is_some()
    }

    /// Rute paling untung yang dikenal pemain, dari pangkal yang masih punya tempat. `fair` membatasinya
    /// ke satu tujuan.
    pub(crate) fn best_route(&self, player: u8, kind: u8, region: u16, fair: Option<usize>) -> Option<(usize, usize)> {
        let travel = self.tables.kinds[usize::from(kind)].travel;
        let room = |hub: &usize| {
            let places = i32::from(self.def_of(*hub).routes);
            self.routes_from(self.buildings.id(*hub).0) < places
        };
        let hubs: Vec<usize> = self.hubs(player, travel).filter(room).collect();
        let known =
            |site: &usize| fair.is_none_or(|fair| fair == *site) && self.has_seen(player, self.buildings.id(*site));
        let fairs: Vec<usize> =
            if hubs.is_empty() { Vec::new() } else { self.buildings.rows().filter(known).collect() };
        let mut routes = Vec::new();
        for hub in hubs {
            for fair in fairs.iter().copied().filter(|fair| self.is_route(player, travel, hub, *fair)) {
                routes.push((std::cmp::Reverse(self.route_yield(player, kind, hub, fair)), hub, fair));
            }
        }
        sort_by_key(&mut routes, |route| *route);
        let way = self.map.way(player, travel);
        let reached = routes.into_iter().find(|(_, hub, fair)| self.is_reachable(way, region, *hub, *fair));
        reached.map(|(_, hub, fair)| (hub, fair))
    }

    /// Menempatkan unit di rute ini. Ia berangkat ke tujuannya dulu.
    fn begin_route(&mut self, row: usize, hub: usize, fair: usize, queued: bool) {
        (self.units.hub[row], self.units.fair[row]) = (self.buildings.id(hub).0, self.buildings.id(fair).0);
        self.units.traded[row] = false;
        self.head_for(row, fair, hub, queued);
    }

    fn head_for(&mut self, row: usize, site: usize, other: usize, queued: bool) -> bool {
        let other = self.buildings.shape_of(other);
        let goal = self.door(self.way_of(row), self.region_of(row), site, (other.x, other.y));
        let Some(goal) = goal else { return false };
        let step = Step {
            task: Task::Trade,
            site: self.buildings.id(site).0,
            goal,
            slot: self.map.cell_center(goal),
            near: 3 * TILE,
        };
        self.give(row, step, queued);
        true
    }

    pub(crate) fn order_route(&mut self, player: u8, rows: &[usize], to: EntityId, queued: bool) {
        let Some(site) = self.buildings.row(to).filter(|_| self.has_seen(player, to)) else { return };
        for &row in rows {
            if self.haulage(row) > 0 {
                // Rute yang sekarang dilepas dulu, supaya tempatnya di pangkal ikut dihitung kosong.
                let before = self.units.hub[row];
                self.units.hub[row] = crate::units::NONE;
                match self.best_route(player, self.units.kind[row], self.region_of(row), Some(site)) {
                    Some((hub, fair)) => self.begin_route(row, hub, fair, queued),
                    None => self.units.hub[row] = before,
                }
            } else {
                self.order_collect(row, site, queued);
            }
        }
    }

    /// Pengangkut barang mencari rute terbaik sendiri. `false` kalau tidak ada.
    pub(crate) fn seek_route(&mut self, row: usize) -> bool {
        if self.haulage(row) == 0 {
            return false;
        }
        let route = self.best_route(self.units.owner[row], self.units.kind[row], self.region_of(row), None);
        if let Some((hub, fair)) = route {
            self.begin_route(row, hub, fair, false);
        }
        route.is_some()
    }

    /// Tujuan terbaik untuk unit ini: ujung rute dagang yang paling menghasilkan, atau barang langka
    /// terdekat yang masih bebas dan bisa dicapai.
    pub(crate) fn errand(&self, row: usize) -> Option<usize> {
        let (owner, kind) = (self.units.owner[row], self.units.kind[row]);
        if self.haulage(row) > 0 {
            return self.best_route(owner, kind, self.region_of(row), None).map(|(_, fair)| fair);
        }
        let here = (self.units.x[row], self.units.y[row]);
        let (way, region) = (self.way_of(row), self.region_of(row));
        let open = self.free_goods(owner).filter(|_| self.is_merchant(row));
        let open = open.filter(|site| self.door(way, region, *site, here).is_some());
        open.min_by_key(|site| (self.buildings.shape_of(*site).distance(here), *site))
    }

    /// Bongkar muat di ujung rute.
    pub(crate) fn unload_goods(&mut self, row: usize) {
        self.units.halt(row);
        self.units.cooldown[row] = (self.tables.data.rules.trade.load_seconds * TICKS_PER_SECOND.cast_signed()) as u16;
        self.units.tolled[row] = 0;
        if self.units.site[row] == self.units.fair[row] {
            self.units.traded[row] = true;
        }
    }

    /// Semua rute selama satu detik: berbalik arah setelah bongkar muat, dan hasilnya masuk.
    pub(crate) fn run_trade(&mut self, raw: &mut [[i64; Resource::COUNT]]) {
        for row in 0..self.units.len() {
            if !self.units.is_out(row) || self.units.task[row] != Task::Trade {
                continue;
            }
            let owner = self.units.owner[row];
            let travel = self.travel_of(row);
            let ends = self.ends(row).filter(|(hub, fair)| self.is_route(owner, travel, *hub, *fair));
            let Some((hub, fair)) = ends else {
                // Pasar runtuh, kota direbut, atau perjanjian berakhir.
                self.units.idle(row);
                if !self.seek_route(row) {
                    self.next_step(row);
                }
                continue;
            };
            if self.units.traded[row] && self.hauls_goods(row) {
                let amount = self.route_yield(owner, self.units.kind[row], hub, fair);
                raw[usize::from(owner)][Resource::Wealth as usize] += amount;
                if travel.is_water() {
                    self.pass_strait(row, hub, fair);
                    self.pass_canal(row, hub, fair);
                }
                let host = self.buildings.owner[fair];
                if host != owner {
                    // Tuan rumah mendapat bagiannya sendiri, bukan mengambil milik pedagangnya.
                    let share = self.site_total(fair, trades(Route::Guests));
                    raw[usize::from(host)][Resource::Wealth as usize] += amount * i64::from(share) / 100;
                }
            }
            if self.units.goal[row] == NO_GOAL && self.units.cooldown[row] == 0 {
                let back = self.units.site[row] == self.units.fair[row];
                let (next, other) = if back { (hub, fair) } else { (fair, hub) };
                if !self.head_for(row, next, other, false) {
                    self.next_step(row);
                }
            }
        }
    }

    /// Kapal yang sedang mengangkut pasukan tidak punya tempat untuk barang, kecuali yang memang besar.
    fn hauls_goods(&self, row: usize) -> bool {
        !self.is_national()
            || self.tables.data.units[usize::from(self.units.kind[row])].knack.hauls_both
            || self.load_of(self.units.id(row)) == 0
    }

    /// Masih ada rute yang bisa ditempati unit jenis ini, dan hasilnya per menit.
    #[must_use]
    pub fn route_offer(&self, player: u8, kind: u8) -> Option<i32> {
        let (hub, fair) = self.best_route(player, kind, NO_REGION, None)?;
        Some((self.route_yield(player, kind, hub, fair) * 60 / STOCK_UNIT) as i32)
    }
}
