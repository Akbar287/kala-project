//! Aturan khusus bangsa (§7.7). Tiap `RuleId` yang sudah dibuat punya modulnya sendiri, dan bangsa hanya
//! menyebut namanya di data.

mod atoll_city;
mod auto_roads;
mod base_lease;
mod borrowed_building;
mod build_on_water;
mod canal;
mod digital_nation;
mod dual_specialization;
mod free_first_tech;
mod guardians;
mod lake_farm;
mod local_bonus;
mod mountain_levy;
mod movable_city;
mod neutral_flag;
mod no_standing_army;
mod polder;
mod river_chain;
mod safe_return;
mod scorched_earth;
mod sea_toll;
mod shared_goods;
mod ship_ways;
mod sovereign_fund;
mod state;
mod terrace_farm;
mod trade_post;
mod tunnels;
mod wagon_fort;
mod war_notice;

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
        let Some(row) = self.own_building(player, site) else { return };
        self.pick_local(row, choice);
        if self.capital(player) == Some(row) {
            self.pick_loan(player, choice);
        }
    }

    /// Keadaan aturan khusus yang ditulis di panel satu kota.
    pub(crate) fn notes_for(&self, row: usize) -> Vec<Note> {
        let owner = self.buildings.owner[row];
        let note = |key: &str, value: i32| Note { key: key.into(), value };
        let local = self.local_of(row).map(|(key, _)| note(key, self.tables.data.rules.special.local.percent));
        let mut notes: Vec<Note> = local.into_iter().collect();
        notes.extend(self.chain_of(row).map(|span| note("note-chain", span.tiles)));
        if self.capital(owner) == Some(row) {
            notes.extend(self.fund_of(owner).map(|fund| note("note-fund", fund)));
            notes.extend(self.echo_left(owner).map(|left| note("note-echo", left)));
            notes.extend(self.tolls_of(owner).map(|toll| note("note-toll", toll)));
            notes.extend(Some(self.shunned_by(owner)).filter(|less| *less > 0).map(|less| note("note-guarded", less)));
            notes.extend(self.flag_wait(owner).map(|left| note("note-flag-lost", left)));
        }
        notes
    }

    /// Keadaan aturan khusus yang ditulis di panel satu unit.
    pub(crate) fn notes_on(&self, row: usize) -> Vec<Note> {
        let felt = [
            (self.units.levied[row] > 0, "note-levy"),
            (self.flies_flag(row), "note-flag"),
            (self.units.tolled[row] != 0, "note-tolled"),
            (self.is_planted(row), "note-fort"),
            (self.fort_ward(row) < 0, "note-sheltered"),
            (self.is_ashore(row), "note-hauled"),
        ];
        felt.into_iter().filter(|(on, _)| *on).map(|(_, key)| Note { key: key.into(), value: 0 }).collect()
    }
}
