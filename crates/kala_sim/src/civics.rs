//! Spesialisasi kota dan kebijakan nasional (`EKO-7`, `EKO-8`).

use crate::tables::{duration, hastens};
use crate::world::World;
use kala_data::{BuildingKind, Cost, Effect, EntityId, Focus, Order, Policy, Resource, TICKS_PER_SECOND};

impl World {
    /// Pilihan pertama langsung berlaku. Menggantinya menghentikan bonus lama, dan yang baru menyusul.
    pub(crate) fn order_specialize(&mut self, player: u8, city: EntityId, focus: Focus) {
        let rules = &self.tables.data.rules.focus;
        let (age, wait) = (rules.age, rules.change_seconds.cast_unsigned() * TICKS_PER_SECOND);
        let Some(row) = self.own_building(player, city).filter(|row| self.is_city(*row)) else { return };
        let chosen = self.focuses(row);
        if self.players[usize::from(player)].age < age || chosen.into_iter().flatten().any(|(own, _)| own == focus) {
            return;
        }
        let second = self.takes_second(row);
        let from = if chosen[usize::from(second)].is_none() { self.tick } else { self.tick + wait };
        if second {
            (self.buildings.twin[row], self.buildings.twin_from[row]) = (Some(focus), from);
        } else {
            (self.buildings.focus[row], self.buildings.focus_from[row]) = (Some(focus), from);
        }
    }

    pub(crate) fn order_policy(&mut self, player: u8, policy: Policy) {
        let rules = &self.tables.data.rules.policy;
        let change = self.player_total(player, hastens(&Order::Policy));
        // Potongan penuh berarti tanpa masa tunggu sama sekali.
        let wait = if change <= -100 { 0 } else { duration(rules.wait_seconds, change) };
        let open = self.players[usize::from(player)].age >= self.policy_age(policy);
        let state = &mut self.players[usize::from(player)];
        if open && state.policy != Some(policy) && self.tick >= state.policy_until {
            (state.policy, state.policy_until) = (Some(policy), self.tick + wait);
        }
    }

    /// Zaman yang membuka kebijakan ini.
    pub(crate) const fn policy_age(&self, policy: Policy) -> u8 {
        let rules = &self.tables.data.rules.policy;
        if matches!(policy, Policy::Industry) { rules.industry_age } else { rules.age }
    }

    /// Spesialisasi yang dipilih kota ini, walaupun belum mulai berlaku.
    #[must_use]
    pub fn focus_of(&self, city: EntityId) -> Option<Focus> {
        self.buildings.row(city).and_then(|row| self.buildings.focus[row])
    }

    /// Spesialisasi yang sedang berlaku di tempat bangunan ini.
    fn active_focuses(&self, building: usize) -> [Option<Focus>; 2] {
        let chosen = self.city_of(building).map_or([None; 2], |city| self.focuses(city));
        chosen.map(|own| own.filter(|(_, from)| *from <= self.tick).map(|(focus, _)| focus))
    }

    /// Tambahan hasil kumpul dari spesialisasi dan kebijakan, dalam persen.
    pub(crate) fn civic_harvest(&self, building: usize, resource: Resource) -> i32 {
        let rules = &self.tables.data.rules;
        let local = self.active_focuses(building).into_iter().flatten().any(|focus| match focus {
            Focus::Farming => resource == Resource::Food,
            Focus::Industry => matches!(resource, Resource::Wood | Resource::Mineral | Resource::Energy),
            Focus::Trade => resource == Resource::Wealth,
            Focus::Science => resource == Resource::Knowledge,
            Focus::Military => false,
        });
        let owner = usize::from(self.buildings.owner[building]);
        let national = self.players[owner].policy == Some(Policy::Agrarian) && resource == Resource::Food;
        i32::from(local) * rules.focus.percent + i32::from(national) * rules.policy.food
    }

    /// Lama latihan di bangunan ini setelah spesialisasi militer.
    pub(crate) fn drilled(&self, building: usize, ticks: u32) -> u32 {
        if self.active_focuses(building).contains(&Some(Focus::Military)) {
            ticks * 100 / (100 + self.tables.data.rules.focus.percent).cast_unsigned()
        } else {
            ticks
        }
    }

    /// Batas niaga pemain ini per sumber daya per menit (`EKO-3`).
    #[must_use]
    pub fn commerce_cap(&self, player: u8, resource: Resource) -> i32 {
        let state = &self.players[usize::from(player)];
        let cap = self.tables.data.age(state.age).commerce_cap;
        let extra = if state.policy == Some(Policy::Trade) { self.tables.data.rules.policy.commerce } else { 0 };
        let own = self.player_total(player, |effect| match effect {
            Effect::CommerceCap { resource: what, percent } if what.covers(resource) => *percent,
            _ => 0,
        });
        cap * (100 + extra + own) / 100
    }

    fn discounted(&self, player: u8, cost: Cost, policy: Policy, percent: i32) -> Cost {
        if self.players[usize::from(player)].policy == Some(policy) {
            cost.scaled(i64::from(100 - percent), 100)
        } else {
            cost
        }
    }

    /// Harga bangunan untuk pemain ini, sebelum tempatnya dipilih.
    #[must_use]
    pub fn building_cost(&self, player: u8, kind: BuildingKind) -> Cost {
        self.building_cost_at(player, kind, None)
    }

    /// Harga bangunan di satu tempat. Sebagian bangsa membangun lebih murah di medan tertentu.
    pub(crate) fn building_cost_at(&self, player: u8, kind: BuildingKind, corner: Option<(i32, i32)>) -> Cost {
        let state = &self.players[usize::from(player)];
        let def = self.tables.native(self.craft_of(player, kind), kind, state.age);
        // Harga landmark ikut pengganda biaya zaman pemesannya (§4.5).
        let scale = if kind == BuildingKind::Landmark { self.tables.data.age(state.age).unit_cost } else { 1000 };
        let full = def.cost.scaled(scale.into(), 1000);
        let cut = self.discounted(player, full, Policy::Industry, self.tables.data.rules.policy.industry);
        let fits = self.order_fits(player, kind, corner, false);
        let cost = self.bargain(player, &Order::Building(def), full, cut, fits);
        if self.is_out_of_wood(player, kind, cost) {
            let food = self.players[usize::from(player)].stock()[Resource::Food as usize];
            return Cost { food: cost.wood.min(food), wood: 0, ..cost };
        }
        cost
    }

    /// Tanpa Kamp Kayu dan tanpa Kayu, pemain tidak akan pernah bisa membangun apa pun lagi. Karena itu
    /// Kamp Kayu pertamanya boleh dibayar dengan Pangan yang ada (`EKO-5`).
    fn is_out_of_wood(&self, player: u8, kind: BuildingKind, cost: Cost) -> bool {
        let owns = |row: usize| self.buildings.owner[row] == player && self.buildings.kind[row] == kind;
        kind == BuildingKind::LumberCamp
            && self.players[usize::from(player)].stock()[Resource::Wood as usize] < cost.wood
            && !self.buildings.rows().any(owns)
    }

    /// Uang kembali untuk tapak yang sudah dibongkar. Setelah kebijakan Industri terbuka nilainya selalu harga
    /// diskon, supaya berganti kebijakan tidak menghasilkan untung.
    pub(crate) fn refund(&self, player: u8, kind: BuildingKind) -> Cost {
        let (cost, rules) = (self.tables.building(kind).cost, &self.tables.data.rules.policy);
        let open = self.players[usize::from(player)].age >= rules.industry_age;
        let paid = cost.scaled(i64::from(100 - if open { rules.industry } else { 0 }), 100);
        // Kamp Kayu yang mungkin dibayar dengan Pangan tidak kembali, supaya tidak menjadi Kayu gratis.
        if self.is_out_of_wood(player, kind, paid) { Cost::default() } else { paid }
    }

    /// Harga satu riset untuk pemain ini.
    #[must_use]
    pub fn research_cost(&self, player: u8, tech: u8) -> Cost {
        if self.has_free_tech(player) {
            return Cost::default();
        }
        let def = &self.tables.data.techs[usize::from(tech)];
        let cost = self.bargain(player, &Order::Tech(def), def.cost, self.scholarly(player, def.cost), 0);
        cost.scaled(i64::from(100 - self.borrowed_wisdom(player, tech)), 100)
    }

    /// Potongan kebijakan Ilmu, juga untuk riset zaman (`ZMN-1`).
    pub(crate) fn scholarly(&self, player: u8, cost: Cost) -> Cost {
        self.discounted(player, cost, Policy::Science, self.tables.data.rules.policy.research)
    }

    /// Potongan kebijakan Militer untuk semua unit, dan Industri untuk kendaraan.
    pub(crate) fn drafted(&self, player: u8, kind: u8, cost: Cost) -> Cost {
        let rules = &self.tables.data.rules.policy;
        let cost = self.discounted(player, cost, Policy::Military, rules.units);
        if self.tables.kinds[usize::from(kind)].machine {
            self.discounted(player, cost, Policy::Industry, rules.industry)
        } else {
            cost
        }
    }
}
