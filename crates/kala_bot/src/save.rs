//! Pertandingan lawan bot dalam satu file (`TEK-17`). Ingatan bot ikut disimpan, supaya laganya
//! berlanjut persis seperti tidak pernah berhenti.

use crate::Bot;
use kala_data::{GameData, SaveError, SaveInfo, read_save, write_save};
use kala_sim::World;

#[derive(Debug, Clone)]
pub struct Saved {
    pub world: World,
    pub bots: Vec<(u8, Bot)>,
    /// Nomor perintah berikutnya dari pemain di perangkat ini.
    pub next_seq: u32,
}

impl Saved {
    /// `content` adalah sidik data permainan yang dipakai laga ini.
    #[must_use]
    pub fn write(&self, content: u64) -> Vec<u8> {
        write(content, &self.world, &self.bots, self.next_seq)
    }

    pub fn read(data: &GameData, content: u64, file: &[u8]) -> Result<Self, SaveError> {
        let (_, state) = read_save(content, file)?;
        let (world, bots, next_seq) = postcard::from_bytes::<(Vec<u8>, _, _)>(state).map_err(|_| SaveError::Damaged)?;
        Ok(Self { world: World::load(data, &world)?, bots, next_seq })
    }
}

/// Sama seperti [`Saved::write`] tanpa menyalin dunianya dulu.
#[must_use]
pub fn write(content: u64, world: &World, bots: &[(u8, Bot)], next_seq: u32) -> Vec<u8> {
    let state = postcard::to_stdvec(&(world.save(), bots, next_seq)).expect("menulis ke Vec tidak bisa gagal");
    let level = |player: u8| bots.iter().find(|(seat, _)| *seat == player).map_or("", |(_, bot)| bot.level());
    let levels = (0..world.player_count()).map(|player| level(player).to_owned()).collect();
    write_save(content, SaveInfo { levels, ..world.save_info(0) }, &state)
}
