//! `SovereignFund`: sebagian hasil Energi disimpan di dana abadi, yang memberi Kekayaan tiap menit.

use crate::World;
use crate::players::STOCK_UNIT;
use kala_data::{Resource, RuleId};

impl World {
    /// Bagian hasil Energi pemain ini yang masuk dana, persen.
    pub(crate) fn saving_rate(&self, player: u8) -> i64 {
        let share = self.tables.data.rules.special.fund.share_percent;
        if self.follows(player, RuleId::SovereignFund) { share.into() } else { 0 }
    }

    /// Hasil semua dana selama satu detik.
    pub(crate) fn run_funds(&self, raw: &mut [[i64; Resource::COUNT]]) {
        let percent = i64::from(self.tables.data.rules.special.fund.yield_percent);
        for (player, raw) in self.players.iter().zip(raw) {
            raw[Resource::Wealth as usize] += player.special.fund * percent / 100 / 60;
        }
    }

    /// Isi dana pemain ini, kalau bangsanya punya dana.
    pub(crate) fn fund_of(&self, player: u8) -> Option<i32> {
        let fund = self.players[usize::from(player)].special.fund / STOCK_UNIT;
        self.follows(player, RuleId::SovereignFund).then_some(fund as i32)
    }
}
