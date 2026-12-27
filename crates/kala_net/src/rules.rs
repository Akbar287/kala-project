//! Angka laga bersama dari `assets/data/online.ron`.

use serde::Deserialize;

/// Semuanya bertanda [awal] kecuali jeda perintah (`NET-1`) dan batas lajunya (`NET-2`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Perintah dijadwalkan sekian tick ke depan, paling cepat dan paling lambat.
    pub delay: (u8, u8),
    pub orders_per_second: u32,
    /// Laga menunggu pemain yang putus selama ini, dan paling lama sekian sepanjang laga.
    pub wait_seconds: u32,
    pub wait_budget_seconds: u32,
    /// Tingkat bot yang menjaga kota pemain yang pergi.
    pub stand_in: String,
    /// Jeda tiap pemain.
    pub pauses: u8,
    /// Yang lain menunggu kalau ada yang tertinggal lebih dari ini.
    pub lag_ticks: u32,
    /// Sambungan tanpa kabar selama ini dianggap putus.
    pub silent_seconds: u32,
    pub copy_seconds: u32,
    /// Laga semuda ini cukup diulang dari awal, tanpa salinan keadaan.
    pub fresh_ticks: u32,
    /// Berapa kali satu pemain boleh berbeda keadaan sebelum dianggap pergi.
    pub resyncs: u8,
    /// Kursi di lobi disimpan selama ini setelah halamannya ditutup.
    pub lobby_grace_seconds: u32,
    /// Ruang tanpa siapa pun dihapus setelah ini.
    pub empty_minutes: u32,
    pub teams: u8,
    /// Panjang nama paling pendek dan paling panjang.
    pub name: (u8, u8),
    pub blocked_anywhere: Vec<String>,
    pub blocked_words: Vec<String>,
}
