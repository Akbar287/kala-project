//! `SharedGoods`: sebagian efek objek khas dari paling banyak dua sekutu ikut terasa.

use crate::World;
use kala_data::{Pact, RuleId};

impl World {
    /// Bangsa sekutu yang objek khasnya ikut terasa oleh pemain ini, nomornya ditambah satu.
    pub(crate) fn kind_friends(&self, player: u8) -> [u8; 2] {
        let mut friends = [0; 2];
        if self.follows(player, RuleId::SharedGoods) {
            let allies = (0..self.player_count()).filter(|other| {
                let state = &self.players[usize::from(*other)];
                *other != player && !state.defeated && self.pact(player, *other) == Pact::Alliance
            });
            let nations = allies.filter_map(|ally| self.players[usize::from(ally)].nation);
            friends.iter_mut().zip(nations).for_each(|(slot, nation)| *slot = nation + 1);
        }
        friends
    }
}
