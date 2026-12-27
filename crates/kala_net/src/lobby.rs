//! Pesan ruang tunggu (§8.2) antara halaman dan server. Bentuknya JSON, karena jarang dan kecil.

use crate::Refusal;
use serde::{Deserialize, Serialize};
#[cfg(feature = "tooling")]
use ts_rs::TS;

/// Bangsa yang diundi saat laga dimulai.
pub const RANDOM: &str = "?";

/// Dari halaman ke server. Yang mengubah laga atau kursi bot hanya berlaku kalau dikirim pembuat ruang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Ask {
    /// `build` adalah sidik versi permainan, dalam heksadesimal (`NET-3`).
    Create {
        build: String,
        name: String,
        nation: String,
    },
    /// `token` dari kunjungan sebelumnya mengembalikan pemain ke kursinya.
    Join {
        build: String,
        room: String,
        name: String,
        nation: String,
        token: Option<String>,
    },
    Name {
        name: String,
    },
    Nation {
        seat: u8,
        nation: String,
    },
    Team {
        seat: u8,
        team: u8,
    },
    Ready {
        ready: bool,
    },
    AddBot {
        level: String,
    },
    Level {
        seat: u8,
        level: String,
    },
    /// Mengeluarkan pemain atau bot.
    Remove {
        seat: u8,
    },
    Map {
        size: u8,
        kind: u8,
    },
    Ages {
        from: u8,
        to: u8,
    },
    Crisis {
        on: bool,
    },
    Start,
    Leave,
    /// Menjaga sambungan tetap hidup di belakang proxy.
    Pulse,
}

/// Dari server ke halaman.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Tell {
    /// Isi ruang setiap kali ada yang berubah.
    Room {
        room: RoomView,
    },
    Refused {
        why: Refusal,
    },
    Pulse,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct RoomView {
    /// Kode di tautan undangan.
    pub code: String,
    /// Kunci kursi pemain ini. Tidak pernah dikirim ke pemain lain.
    pub token: String,
    /// Kursi pemain ini, dan kursi pembuat ruang.
    pub seat: u8,
    pub host: u8,
    pub seats: Vec<SeatView>,
    /// Kursi terbanyak dan tim terbanyak.
    pub most: u8,
    pub teams: u8,
    /// Nomor ukuran dan jenis peta di `maps.ron`.
    pub size: u8,
    pub kind: u8,
    pub ages: [u8; 2],
    pub crisis: bool,
    /// Mengapa laganya belum bisa dimulai.
    pub problem: Option<Problem>,
    /// Laga di ruang ini sedang berjalan. `round` bertambah tiap kali laga baru dimulai.
    pub playing: bool,
    pub round: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct SeatView {
    /// Kosong untuk bot, dan untuk nama yang ditolak penyaring (`TEK-21`).
    pub name: String,
    /// Tingkat bot, kosong untuk orang.
    pub level: String,
    /// Kode bangsa, kosong untuk bangsa umum, atau `?` untuk diundi.
    pub nation: String,
    /// Mulai dari 1. Nol berarti sendirian.
    pub team: u8,
    pub ready: bool,
    pub online: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS), ts(rename_all = "kebab-case"))]
#[serde(rename_all = "kebab-case")]
pub enum Problem {
    /// Baru satu pemain.
    Alone,
    /// Semua di tim yang sama.
    OneSide,
    /// Masih ada yang belum siap.
    NotReady,
}

/// Isi file TypeScript untuk pesan ruang tunggu.
#[cfg(feature = "tooling")]
#[must_use]
pub fn typescript() -> String {
    let cfg = ts_rs::Config::new();
    let mut out =
        String::from("// Dibuat otomatis dari crates/kala_net/src/lobby.rs oleh `cargo xtask`. Jangan diubah.\n");
    for decl in [
        Refusal::decl(&cfg),
        Problem::decl(&cfg),
        SeatView::decl(&cfg),
        RoomView::decl(&cfg),
        Ask::decl(&cfg),
        Tell::decl(&cfg),
    ] {
        out.push_str("\nexport ");
        out.push_str(&decl);
        out.push('\n');
    }
    out
}
