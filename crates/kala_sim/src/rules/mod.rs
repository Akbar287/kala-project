//! Aturan khusus bangsa (§7.7). Tiap `RuleId` yang sudah dibuat punya modulnya sendiri, dan bangsa hanya
//! menyebut namanya di data.

mod auto_roads;
mod lake_farm;
mod movable_city;

pub(crate) use movable_city::NO_FREIGHT;

use crate::World;
use kala_data::{Effect, RuleId};

impl World {
    /// Bangsa pemain ini memakai aturan khusus itu.
    pub(crate) fn follows(&self, player: u8, rule: RuleId) -> bool {
        let state = &self.players[usize::from(player)];
        state.nation.is_some()
            && self
                .tables
                .effects(state.perks(), 0)
                .any(|(effect, _)| matches!(effect, Effect::Rule(own) if *own == rule))
    }
}
