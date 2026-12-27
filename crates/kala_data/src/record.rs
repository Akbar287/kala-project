//! Pengaturan laga dan rekaman perintah orang (`TEK-18`).
//!
//! Bot berjalan ulang dari pengaturannya, jadi perintahnya tidak perlu dicatat. Rekaman hanya berlaku
//! untuk versi permainan yang sama persis.

use crate::save::{Kind, open_file, write_file};
use crate::{Command, DataError, GameData, Lineup, SEATS, SaveError, Scenario};
use serde::{Deserialize, Serialize};
#[cfg(feature = "tooling")]
use ts_rs::TS;

/// Semua yang dipilih sebelum laga dimulai. Bersama perintah orang, ini cukup untuk mengulang laganya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSetup {
    pub seed: u64,
    /// Nomor ukuran dan jenis peta di `maps.ron`.
    pub size: u8,
    pub kind: u8,
    pub players: u8,
    /// Zaman awal dan akhir (`ZMN-5`).
    pub ages: [u8; 2],
    pub nations: Lineup,
    /// Jam Krisis dimainkan (`ZAI-9`).
    pub crisis: bool,
    /// Tim tiap pemain, mulai dari 1. Nol berarti sendirian.
    pub teams: [u8; SEATS],
    /// Tingkat bot tiap kursi, kosong untuk yang dimainkan orang (§9).
    pub levels: Vec<String>,
    /// Tingkat bot yang menjaga kota pemain yang terputus (`NET-5`).
    pub stand_in: String,
}

impl MatchSetup {
    /// Tingkat bot di satu kursi, kosong kalau dimainkan orang.
    #[must_use]
    pub fn level(&self, seat: u8) -> &str {
        self.levels.get(usize::from(seat)).map_or("", String::as_str)
    }

    /// Ringkasan untuk layar, dilihat dari kursi `player`.
    #[must_use]
    pub fn info(&self, names: &[String], player: u8, ticks: u32) -> RecordInfo {
        let seats = usize::from(self.players).min(SEATS);
        RecordInfo {
            ticks,
            player,
            players: self.players,
            map_kind: self.kind,
            nations: self.nations.0[..seats].to_vec(),
            names: names.to_vec(),
            levels: self.levels.clone(),
            teams: self.teams[..seats].to_vec(),
        }
    }

    #[must_use]
    pub fn scenario(&self, data: &GameData) -> Scenario {
        let Self { seed, size, kind, players, ages, nations, crisis, teams, .. } = *self;
        let income = data.extra_income((0..players).map(|seat| self.level(seat)));
        Scenario::Match { seed, size, kind, players, ages, nations, crisis, income, teams }
    }
}

/// Yang dilakukan seorang pemain di satu tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed {
    Order(Command),
    /// Sambungannya putus terlalu lama, jadi bot menjaga kotanya mulai tick ini.
    Away,
    /// Ia kembali dan bermain sendiri lagi.
    Back,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act {
    /// Tick saat perbuatan ini berlaku.
    pub tick: u32,
    pub player: u8,
    pub deed: Deed,
}

/// Satu laga yang bisa ditonton ulang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub setup: MatchSetup,
    /// Nama tiap kursi, kosong untuk bot dan untuk laga yang dimainkan sendirian.
    pub names: Vec<String>,
    /// Pemain di perangkat yang merekam.
    pub player: u8,
    pub ticks: u32,
    /// Hash keadaan di tick terakhir, untuk memastikan hasilnya sama.
    pub hash: u64,
    pub acts: Vec<Act>,
}

/// Ringkasan laga untuk menu dan untuk pemain yang baru bergabung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct RecordInfo {
    pub ticks: u32,
    pub player: u8,
    pub players: u8,
    /// Nomor jenis peta di `maps.ron`.
    pub map_kind: u8,
    /// Bangsa tiap pemain, supaya paketnya bisa dimuat dulu (`TEK-19`).
    pub nations: Vec<crate::Code>,
    pub names: Vec<String>,
    pub levels: Vec<String>,
    pub teams: Vec<u8>,
}

impl Record {
    #[must_use]
    pub fn info(&self) -> RecordInfo {
        self.setup.info(&self.names, self.player, self.ticks)
    }

    /// `build` adalah sidik versi permainan: kode simulasi dan datanya.
    #[must_use]
    pub fn write(&self, build: u64) -> Vec<u8> {
        let body = postcard::to_stdvec(&(build, self)).expect("menulis ke Vec tidak bisa gagal");
        write_file(Kind::Record, &body)
    }

    pub fn read(build: u64, file: &[u8]) -> Result<Self, SaveError> {
        let body = open_file(Kind::Record, file)?;
        // Sidiknya dibaca dulu, karena isi dari versi lain bisa berbentuk lain.
        let (made_by, rest) = postcard::take_from_bytes::<u64>(body).map_err(|_| SaveError::Damaged)?;
        if made_by != build {
            return Err(SaveError::OtherContent);
        }
        postcard::from_bytes(rest).map_err(|_| SaveError::Damaged)
    }
}

impl Deed {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        postcard::from_bytes(bytes).map_err(DataError::Binary)
    }
}
