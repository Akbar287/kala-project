//! `Guardians`: yang berperang dengan bangsa ini kehilangan sebagian pemasukan Kekayaannya, sampai beberapa
//! saat setelah perangnya berakhir.

use crate::World;
use kala_data::{RuleId, TICKS_PER_SECOND};

impl World {
    /// Memperpanjang akibatnya untuk semua yang masih berperang. Sekali per detik.
    pub(crate) fn run_guardians(&mut self) {
        let until = self.tick + self.tables.data.rules.special.guardians.seconds.cast_unsigned() * TICKS_PER_SECOND;
        let guarded = (0..self.player_count()).filter(|lord| self.follows(*lord, RuleId::Guardians));
        for lord in guarded.collect::<Vec<u8>>() {
            for other in (0..self.player_count()).filter(|other| *other != lord) {
                if self.is_foe(other, lord) && !self.players[usize::from(lord)].defeated {
                    self.players[usize::from(other)].special.shunned = until;
                }
            }
        }
    }

    /// Potongan Kekayaan pemain ini sekarang, persen.
    pub(crate) fn shunned_by(&self, player: u8) -> i32 {
        let shunned = self.players.get(usize::from(player)).is_some_and(|state| state.special.shunned > self.tick);
        if shunned { self.tables.data.rules.special.guardians.percent } else { 0 }
    }
}
