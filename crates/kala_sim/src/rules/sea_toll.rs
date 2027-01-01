//! `SeaToll`: kapal dagang asing membayar sebagian nilai muatannya saat melintasi perairan pemilik aturan
//! ini, sekali per perjalanan. Sekutu bebas tol.

use crate::World;
use crate::players::STOCK_UNIT;
use kala_data::{Pact, Resource, RuleId, TILE};

impl World {
    /// Kapal dagang di rute ini membayar tol kalau baru memasuki perairan bertol.
    pub(crate) fn pass_strait(&mut self, row: usize, hub: usize, fair: usize) {
        let lord = self.land_owner((self.units.x[row], self.units.y[row]));
        let Some(lord) = lord.filter(|lord| self.follows(*lord, RuleId::SeaToll)) else { return };
        self.pay_toll(row, lord, hub, fair);
    }

    /// Membayar tol ke pemain ini, kalau belum membayarnya di perjalanan ini. Yang kekurangan Kekayaan
    /// membayar seadanya.
    pub(crate) fn pay_toll(&mut self, row: usize, lord: u8, hub: usize, fair: usize) {
        let owner = self.units.owner[row];
        if self.pact(owner, lord) == Pact::Alliance || self.units.tolled[row] >> lord & 1 == 1 {
            return;
        }
        self.units.tolled[row] |= 1 << lord;
        let rules = &self.tables.data.rules;
        // Muatan satu perjalanan: hasil rutenya selama berlayar dari ujung ke ujung.
        let pace = i64::from(self.speed_of(row).max(1)) * 10;
        let sailing = i64::from(self.tiles_between(hub, fair)) * i64::from(TILE) / pace;
        let cargo =
            self.route_yield(owner, self.units.kind[row], hub, fair) * (sailing + i64::from(rules.trade.load_seconds));
        let wealth = Resource::Wealth as usize;
        let toll = cargo * i64::from(rules.special.toll.percent) / 100;
        let toll = toll.min(self.players[usize::from(owner)].stock[wealth]);
        self.players[usize::from(owner)].stock[wealth] -= toll;
        self.players[usize::from(lord)].stock[wealth] += toll;
        self.players[usize::from(lord)].special.toll += toll;
    }

    /// Semua tol yang pernah dipungut pemain ini, kalau bangsanya memungut tol.
    pub(crate) fn tolls_of(&self, player: u8) -> Option<i32> {
        let toll = self.players[usize::from(player)].special.toll / STOCK_UNIT;
        (toll > 0).then_some(toll as i32)
    }
}
