use crate::DataError;
use serde::{Deserialize, Serialize};

/// ID entitas bergenerasi (`TEK-6`): 20 bit nomor slot dan 12 bit generasi.
///
/// Slot dipakai ulang setelah entitas gugur. Generasi memastikan perintah lama tidak mengenai
/// penghuni slot yang baru.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(pub u32);

impl EntityId {
    pub const SLOT_BITS: u32 = 20;
    pub const MAX_SLOTS: u32 = 1 << Self::SLOT_BITS;
    pub const GENERATION_MASK: u16 = 0x0fff;

    #[must_use]
    pub const fn new(slot: u32, generation: u16) -> Self {
        Self((slot & (Self::MAX_SLOTS - 1)) | (((generation & Self::GENERATION_MASK) as u32) << Self::SLOT_BITS))
    }

    #[must_use]
    pub const fn slot(self) -> u32 {
        self.0 & (Self::MAX_SLOTS - 1)
    }

    #[must_use]
    pub const fn generation(self) -> u16 {
        (self.0 >> Self::SLOT_BITS) as u16
    }
}

/// Perintah pemain. Satu-satunya cara mengubah jalannya simulasi dari luar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Berjalan ke satu titik. Posisi dalam satuan simulasi, 1 petak = [`crate::TILE`].
    Move { units: Vec<EntityId>, x: i32, y: i32 },
}

impl Command {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        postcard::from_bytes(bytes).map_err(DataError::Binary)
    }
}

/// Perintah yang sudah dijadwalkan. Kunci urutnya tick, pemain, lalu nomor urut (`TEK-5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCommand {
    pub tick: u32,
    pub player: u8,
    pub seq: u32,
    pub command: Command,
}

impl PlayerCommand {
    #[must_use]
    pub const fn order_key(&self) -> (u32, u8, u32) {
        (self.tick, self.player, self.seq)
    }
}
