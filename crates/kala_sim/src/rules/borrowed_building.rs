//! `BorrowedBuilding`: satu dari beberapa bangunan khas budaya lain, dipilih sekali di ibu kota. Yang tidak
//! dipilih tetap memakai bentuk umum.

use crate::World;
use kala_data::{BuildingKind, NativeBuilding, RuleId};

impl World {
    /// Bangunan khas yang bisa dipilih pemain ini sekarang. Kosong setelah memilih.
    pub(crate) fn loans(&self, player: u8) -> &[NativeBuilding] {
        let state = &self.players[usize::from(player)];
        let open = state.age >= self.tables.data.rules.special.loans.age && state.special.loan == 0;
        let nation = state.nation.filter(|_| open && self.follows(player, RuleId::BorrowedBuilding));
        nation.map_or(&[], |nation| &self.tables.data.nations[usize::from(nation)].buildings)
    }

    pub(crate) fn pick_loan(&mut self, player: u8, choice: u8) {
        if usize::from(choice) < self.loans(player).len() {
            self.players[usize::from(player)].special.loan = choice + 1;
        }
    }

    /// Bangsa yang bentuk khasnya dipakai pemain ini untuk jenis itu. Kosong untuk pinjaman yang tidak
    /// dipilih. Landmarknya selalu milik sendiri.
    pub(crate) fn craft_of(&self, player: u8, kind: BuildingKind) -> Option<u8> {
        let state = &self.players[usize::from(player)];
        let nation = state.nation?;
        if kind == BuildingKind::Landmark || !self.follows(player, RuleId::BorrowedBuilding) {
            return Some(nation);
        }
        let chosen = usize::from(state.special.loan).checked_sub(1);
        let own = chosen.and_then(|index| self.tables.data.nations[usize::from(nation)].buildings.get(index));
        own.filter(|own| own.replaces == kind).map(|_| nation)
    }
}
