//! `FreeFirstTech`: riset pertama di tiap zaman gratis. Lama risetnya tetap, dan naik zaman tidak termasuk.

use crate::World;
use kala_data::{Cost, RuleId};

impl World {
    /// Riset pemain ini berikutnya gratis.
    pub(crate) fn has_free_tech(&self, player: u8) -> bool {
        let state = &self.players[usize::from(player)];
        state.special.gift < state.age && self.follows(player, RuleId::FreeFirstTech)
    }

    /// Jatah zaman ini terpakai.
    pub(crate) fn spend_free_tech(&mut self, player: u8) {
        let state = &mut self.players[usize::from(player)];
        state.special.gift = state.age;
    }

    /// Riset gratis yang dibatalkan mengembalikan jatahnya.
    pub(crate) fn return_free_tech(&mut self, player: u8, paid: &Cost) {
        if *paid == Cost::default() && self.follows(player, RuleId::FreeFirstTech) {
            let state = &mut self.players[usize::from(player)];
            state.special.gift = state.special.gift.min(state.age - 1);
        }
    }
}
