//! `WarNotice`: bangsa ini memulai laga dalam keadaan damai dengan semua orang. Perang dengannya, dari arah
//! mana pun, harus diumumkan jauh lebih awal, juga di laga tim.

use crate::World;
use kala_data::{Pact, RuleId};

impl World {
    fn is_cautious(&self, a: u8, b: u8) -> bool {
        self.follows(a, RuleId::WarNotice) || self.follows(b, RuleId::WarNotice)
    }

    /// Damai di awal laga.
    pub(crate) fn open_in_peace(&mut self) {
        for a in 0..self.player_count() {
            for b in a + 1..self.player_count() {
                if self.is_cautious(a, b) {
                    self.settle_pact(a, b, Pact::Peace);
                }
            }
        }
    }

    /// Lama pengumuman sebelum perjanjian ini turun, dalam detik.
    pub(crate) fn notice_for(&self, a: u8, b: u8, wanted: Pact) -> i32 {
        let rules = &self.tables.data.rules;
        if wanted == Pact::War && self.is_cautious(a, b) {
            rules.special.notice.seconds
        } else {
            rules.pacts.notice_seconds
        }
    }

    /// Perjanjian dua pemain ini terkunci oleh susunan tim (§8.2). Perang dengan bangsa yang damai sejak awal
    /// tetap boleh diumumkan ke tim lawan.
    pub(crate) fn is_sealed(&self, a: u8, b: u8, wanted: Pact) -> bool {
        let declares = wanted == Pact::War && !self.is_teammate(a, b) && self.is_cautious(a, b);
        self.has_teams() && !declares
    }
}
