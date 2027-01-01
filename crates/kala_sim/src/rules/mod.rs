//! Aturan khusus bangsa (§7.7). Tiap `RuleId` yang sudah dibuat punya modulnya sendiri, dan bangsa hanya
//! menyebut namanya di data.

mod auto_roads;
mod digital_nation;
mod dual_specialization;
mod free_first_tech;
mod lake_farm;
mod local_bonus;
mod movable_city;
mod shared_goods;
mod sovereign_fund;
mod state;
mod terrace_farm;

pub(crate) use movable_city::NO_FREIGHT;
pub(crate) use state::Special;

use crate::World;
use kala_data::{EntityId, Note, RuleId};

impl World {
    /// Bangsa pemain ini memakai aturan khusus itu.
    pub(crate) fn follows(&self, player: u8, rule: RuleId) -> bool {
        // Pihak netral dan liar tidak punya bangsa.
        let Some(state) = self.players.get(usize::from(player)) else { return false };
        state.nation.is_some_and(|nation| {
            let own = &self.tables.rules[usize::from(nation)];
            own.iter().any(|(own, power)| *own == rule && state.gains[*power] > 0)
        })
    }

    /// Pilihan sekali seumur laga untuk aturan khusus bangsa pemain ini.
    pub(crate) fn order_choose(&mut self, player: u8, site: EntityId, choice: u8) {
        if let Some(row) = self.own_building(player, site) {
            self.pick_local(row, choice);
        }
    }

    /// Keadaan aturan khusus yang ditulis di panel satu kota.
    pub(crate) fn notes_for(&self, row: usize) -> Vec<Note> {
        let owner = self.buildings.owner[row];
        let note = |key: &str, value: i32| Note { key: key.into(), value };
        let local = self.local_of(row).map(|(key, _)| note(key, self.tables.data.rules.special.local.percent));
        let mut notes: Vec<Note> = local.into_iter().collect();
        if self.capital(owner) == Some(row) {
            notes.extend(self.fund_of(owner).map(|fund| note("note-fund", fund)));
            notes.extend(self.echo_left(owner).map(|left| note("note-echo", left)));
        }
        notes
    }
}
