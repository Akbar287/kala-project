use crate::{DataError, Lineup, PlayerCommand, SEATS};
use serde::{Deserialize, Serialize};

/// Pengaturan awal satu pertandingan. Bersama log perintah, ini cukup untuk mengulang semuanya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scenario {
    /// Kerumunan satu pemain di peta acak. Untuk menguji jalur dan beban gambar.
    Crowd { seed: u64, map_size: u16, units: u32 },
    /// Pasukan semua pemain bertemu di tengah. Untuk mengukur beban tempur.
    Battle { seed: u64, map_size: u16, units: u32, players: u8 },
    /// Pertandingan sungguhan. `size` dan `kind` adalah nomor di `maps.ron`, `ages` zaman awal dan
    /// zaman akhirnya (`ZMN-5`). `nations` adalah bangsa tiap pemain (`TEK-19`).
    /// `crisis` menyalakan Jam Krisis (`ZAI-9`). `income` tambahan pemasukan tiap pemain dalam persen (§9).
    Match {
        seed: u64,
        size: u8,
        kind: u8,
        players: u8,
        ages: [u8; 2],
        nations: Lineup,
        #[serde(default)]
        crisis: bool,
        #[serde(default)]
        income: [u8; SEATS],
        /// Tim tiap pemain, mulai dari 1. Nol berarti sendirian (§8.2).
        #[serde(default)]
        teams: [u8; SEATS],
    },
    /// Seperti `Battle`, ditambah armada di danau tengah dan pesawat. Tujuh dari sepuluh unit di darat.
    Combined { seed: u64, map_size: u16, units: u32, players: u8 },
    /// Pelajaran bernomor ini di `lessons.ron` (§8.2). Pemain 0 yang belajar.
    Lesson { index: u8 },
}

impl Scenario {
    /// Tidak ada pemain yang pemasukannya ditambah.
    pub const EVEN: [u8; SEATS] = [0; SEATS];
    /// Laga bebas: semua pemain sendirian.
    pub const FREE: [u8; SEATS] = [0; SEATS];
}

/// Hash keadaan pada satu tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    pub tick: u32,
    pub hash: u64,
}

/// Replay (`TEK-18`): pengaturan dan log perintah. Replay emas juga membawa hash yang diharapkan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub name: String,
    pub scenario: Scenario,
    pub ticks: u32,
    pub commands: Vec<PlayerCommand>,
    pub checkpoints: Vec<Checkpoint>,
}

impl Replay {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    /// Tick pertama yang hash-nya berbeda dari catatan, atau `None` kalau semuanya sama.
    #[must_use]
    pub fn first_difference(&self, result: &[Checkpoint]) -> Option<u32> {
        let pairs = self.checkpoints.iter().zip(result);
        pairs.into_iter().find(|(want, got)| want != got).map(|(want, _)| want.tick).or_else(|| {
            let shared = self.checkpoints.len().min(result.len());
            (self.checkpoints.is_empty() || self.checkpoints.len() != result.len())
                .then(|| self.checkpoints.get(shared).or(result.get(shared)).map_or(0, |point| point.tick))
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        postcard::from_bytes(bytes).map_err(DataError::Binary)
    }
}
