//! `NeutralFlag`: kapal dagang bangsa ini tidak bisa diserang di luar wilayah musuhnya. Benderanya hilang
//! sebentar kalau kapal perangnya sendiri menyerang lebih dulu.

use crate::World;
use kala_data::{RuleId, TICKS_PER_SECOND, UnitClass};

impl World {
    /// Unit ini kapal dagang yang sedang dilindungi benderanya.
    pub(crate) fn flies_flag(&self, row: usize) -> bool {
        let owner = self.units.owner[row];
        self.tables.data.units[usize::from(self.units.kind[row])].trades > 0
            && self.travel_of(row).is_water()
            && self.follows(owner, RuleId::NeutralFlag)
            && self.players[usize::from(owner)].special.flag_lost <= self.tick
            && self.land_owner((self.units.x[row], self.units.y[row])).is_none_or(|lord| !self.is_foe(owner, lord))
    }

    /// Dipanggil tepat sebelum unit ini menyerang.
    pub(crate) fn lower_flag(&mut self, row: usize) {
        let owner = self.units.owner[row];
        let warship = self.tables.kinds[usize::from(self.units.kind[row])].class == UnitClass::Nav;
        if !warship || !self.follows(owner, RuleId::NeutralFlag) {
            return;
        }
        // Membalas serangan tidak dihitung, tetapi pertempuran yang ia mulai sendiri terus dihitung.
        let lost = self.players[usize::from(owner)].special.flag_lost;
        if lost > self.tick || self.is_calm(self.units.fought[row]) {
            let wait = self.tables.data.rules.special.flag.seconds.cast_unsigned() * TICKS_PER_SECOND;
            self.players[usize::from(owner)].special.flag_lost = self.tick + wait;
        }
    }

    /// Detik sampai benderanya berlaku lagi.
    pub(crate) fn flag_wait(&self, player: u8) -> Option<i32> {
        let left = self.players[usize::from(player)].special.flag_lost.saturating_sub(self.tick);
        (left > 0).then(|| left.div_ceil(TICKS_PER_SECOND).cast_signed())
    }
}
