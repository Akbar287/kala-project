//! Merekam laga, dan menontonnya ulang (`TEK-18`).

use crate::Sim;
use js_sys::Uint8Array;
use kala_bot::Playback;
use kala_data::Record;
use wasm_bindgen::prelude::*;

/// Laga yang lebih pendek dari ini belum pantas menggeser rekaman lain, dalam tick.
const SHORTEST: u32 = 600;

#[wasm_bindgen]
impl Sim {
    /// Rekaman laga ini, kalau pemainnya sudah selesai atau laganya dimainkan bersama. `build` adalah sidik
    /// versi permainan.
    pub fn record(&self, build: &str) -> Result<Option<Vec<u8>>, JsError> {
        let world = &self.table.world;
        let done = self.is_over() || self.shared.is_some() || world.player(self.me).is_defeated();
        let played = self.playback.is_none() && !self.table.has_own_bot(self.me);
        if !done || !played || world.tick() < SHORTEST {
            return Ok(None);
        }
        let build = u64::from_str_radix(build, 16)?;
        Ok(self.table.record(self.names.clone(), self.me).map(|record| record.write(build)))
    }

    /// Membuka rekaman, dilihat dari kursi pemain yang merekamnya.
    pub fn replay(build: &str, data: &[u8], packs: Vec<Uint8Array>, file: &[u8]) -> Result<Sim, JsError> {
        let record = Record::read(u64::from_str_radix(build, 16)?, file).map_err(|error| JsError::new(error.key()))?;
        let me = record.player;
        let (playback, table) = Playback::open(&crate::open(data, &packs)?, record);
        let mut sim = Self::wrap(table, me, Some(me), 0);
        sim.playback = Some(playback);
        Ok(sim)
    }

    /// Panjang rekaman, dalam tick.
    pub fn replay_ticks(&self) -> u32 {
        self.playback.as_ref().map_or(0, |playback| playback.record().ticks)
    }

    /// Memajukan rekaman satu tick. Salah kalau sudah habis. Gambarnya diperbarui dengan [`Sim::refresh`].
    pub fn advance(&mut self) -> bool {
        self.playback.as_mut().is_some_and(|playback| playback.step(&mut self.table))
    }

    /// Pindah ke tempat terdekat sebelum tick ini. Sisanya dengan [`Sim::advance`].
    pub fn approach(&mut self, tick: u32) {
        if let Some(playback) = &mut self.playback {
            playback.approach(&mut self.table, tick);
            self.jumped = true;
        }
    }

    /// Melihat dari kursi pemain ini, atau seluruh peta tanpa kabut.
    pub fn watch_as(&mut self, player: Option<u8>) {
        let player = player.filter(|player| *player < self.table.world.player_count());
        if self.playback.is_some() {
            self.viewer = player;
            self.me = player.unwrap_or(self.me);
            self.selected.clear();
            self.jumped = true;
            self.refresh();
        }
    }

    /// Rekamannya sudah habis, dan keadaan akhirnya sama dengan yang dicatat.
    pub fn is_faithful(&self) -> bool {
        let record = self.playback.as_ref().map(Playback::record);
        record.is_some_and(|record| {
            record.ticks == self.table.world.tick() && record.hash == self.table.world.state_hash()
        })
    }
}
