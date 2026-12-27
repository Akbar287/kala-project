//! Meja laga sungguhan yang digerakkan [`Link`](crate::Link). Dipakai worker dan pemain uji (`UJI-9`).

use crate::{Board, Standing};
use kala_bot::Table;
use kala_data::{Deed, GameData, MatchSetup};

/// Tempat duduk satu pemain: mejanya, dan yang dibutuhkan untuk menyiapkannya lagi.
#[derive(Debug)]
pub struct Chair<'a> {
    pub table: &'a mut Table,
    pub data: &'a GameData,
    pub setup: &'a MatchSetup,
    pub me: u8,
}

impl Board for Chair<'_> {
    fn restart(&mut self) {
        // Meja yang baru dibuat sudah berada di awal laga.
        if self.table.world.tick() > 0 {
            *self.table = Table::start(self.data, self.setup.clone());
        }
    }

    fn restore(&mut self, copy: &[u8]) -> bool {
        Table::read(self.data, 0, 0, copy).map(|table| *self.table = table).is_ok()
    }

    fn give(&mut self, player: u8, deed: Deed) {
        self.table.give(player, deed);
    }

    fn step(&mut self) {
        self.table.step();
    }

    fn hash(&self) -> u64 {
        self.table.world.state_hash()
    }

    fn copy(&self) -> Vec<u8> {
        // Data semua pemain sudah pasti sama (`NET-3`), jadi sidik dan versinya tidak perlu.
        self.table.write(0, 0, self.me)
    }

    fn standing(&self) -> Standing {
        if self.table.world.is_over() {
            Standing::Over
        } else if self.table.world.player(self.me).is_defeated() {
            Standing::Out
        } else {
            Standing::Playing
        }
    }
}
