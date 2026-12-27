//! Kepala file simpanan dan rekaman (`TEK-17`, `TEK-18`).
//!
//! Urutannya: penanda, nomor versi, pemeriksa kerusakan, lalu isi `postcard`. Nomor versi berada di
//! tempat yang sama selamanya, supaya simpanan lama selalu bisa dikenali.

use crate::Code;
use serde::{Deserialize, Serialize};
use thiserror::Error;
#[cfg(feature = "tooling")]
use ts_rs::TS;
use xxhash_rust::xxh3::xxh3_64;

/// Dinaikkan setiap kali bentuk keadaan yang disimpan berubah.
pub const SAVE_VERSION: u16 = 6;
/// Dinaikkan setiap kali bentuk rekaman berubah.
pub const RECORD_VERSION: u16 = 1;

/// Jenis file. Penandanya berbeda, supaya rekaman tidak dibuka sebagai simpanan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Save,
    Record,
}

impl Kind {
    const fn head(self) -> ([u8; 4], u16) {
        match self {
            Self::Save => (*b"KALA", SAVE_VERSION),
            Self::Record => (*b"KALR", RECORD_VERSION),
        }
    }
}

/// Penanda, nomor versi, pemeriksa kerusakan, lalu isinya.
pub(crate) fn write_file(kind: Kind, body: &[u8]) -> Vec<u8> {
    let (magic, version) = kind.head();
    let mut file = Vec::with_capacity(magic.len() + 2 + 8 + body.len());
    file.extend(magic);
    file.extend(version.to_le_bytes());
    file.extend(xxh3_64(body).to_le_bytes());
    file.extend(body);
    file
}

pub(crate) fn open_file(kind: Kind, file: &[u8]) -> Result<&[u8], SaveError> {
    let (magic, wanted) = kind.head();
    let rest = file.strip_prefix(&magic).ok_or(SaveError::NotASave)?;
    let (version, rest) = rest.split_first_chunk().ok_or(SaveError::Damaged)?;
    let version = u16::from_le_bytes(*version);
    if version != wanted {
        return Err(SaveError::OtherVersion(version));
    }
    let (sum, body) = rest.split_first_chunk().ok_or(SaveError::Damaged)?;
    if u64::from_le_bytes(*sum) == xxh3_64(body) { Ok(body) } else { Err(SaveError::Damaged) }
}

/// Ringkasan simpanan untuk ditampilkan di menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct SaveInfo {
    pub tick: u32,
    /// Zaman pemain di perangkat ini.
    pub age: u8,
    /// Nomor jenis peta di `maps.ron`.
    pub map_kind: u8,
    pub players: u8,
    /// Bangsa tiap pemain, supaya paketnya bisa dimuat dulu (`TEK-19`).
    pub nations: Vec<Code>,
    /// Tingkat bot tiap pemain, kosong untuk yang dimainkan orang (§9).
    pub levels: Vec<String>,
    /// Nama pelajarannya, kalau ini bukan pertandingan biasa (§8.2).
    pub lesson: Option<String>,
}

/// Alasan simpanan ditolak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SaveError {
    #[error("file ini bukan simpanan Kala")]
    NotASave,
    #[error("file dari versi {0}, permainan ini memakai versi lain")]
    OtherVersion(u16),
    #[error("data permainan sudah berubah sejak simpanan ini dibuat")]
    OtherContent,
    #[error("simpanan rusak")]
    Damaged,
}

impl SaveError {
    /// Kunci teksnya untuk pemain.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::NotASave => "save-error-other",
            Self::OtherVersion(_) | Self::OtherContent => "save-error-old",
            Self::Damaged => "save-error-damaged",
        }
    }
}

/// Sidik data permainan. Simpanan hanya berlaku untuk angka yang sama persis.
#[must_use]
pub fn fingerprint(data: &[u8]) -> u64 {
    xxh3_64(data)
}

#[derive(Serialize, Deserialize)]
struct Envelope<'a> {
    content: u64,
    info: SaveInfo,
    #[serde(borrow)]
    state: &'a [u8],
}

#[must_use]
pub fn write_save(content: u64, info: SaveInfo, state: &[u8]) -> Vec<u8> {
    let body = postcard::to_stdvec(&Envelope { content, info, state }).expect("menulis ke Vec tidak bisa gagal");
    write_file(Kind::Save, &body)
}

/// Memeriksa file dan mengembalikan ringkasan serta isi keadaannya.
pub fn read_save(content: u64, file: &[u8]) -> Result<(SaveInfo, &[u8]), SaveError> {
    let body = open_file(Kind::Save, file)?;
    let envelope: Envelope<'_> = postcard::from_bytes(body).map_err(|_| SaveError::Damaged)?;
    if envelope.content != content {
        return Err(SaveError::OtherContent);
    }
    Ok((envelope.info, envelope.state))
}
