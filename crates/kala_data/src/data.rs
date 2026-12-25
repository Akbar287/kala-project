use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Kelas unit §3.3. Urutannya menjadi nomor di snapshot, jadi kelas baru ditambah di belakang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UnitClass {
    Inf,
    Acv,
    Rng,
    Cav,
    Sge,
    Nav,
    Air,
    Sup,
}

/// Stat dasar satu kelas. Semua angka bilangan bulat (`DATA-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitStats {
    pub class: UnitClass,
    /// Seperseribu petak per detik.
    pub speed: i32,
    /// Jari-jari badan, seperseribu petak.
    pub radius: i32,
}

/// Semua angka permainan yang dibutuhkan runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameData {
    pub classes: Vec<UnitStats>,
}

#[derive(Debug, Error)]
pub enum DataError {
    #[error("data biner rusak: {0}")]
    Binary(postcard::Error),
    #[error("RON tidak bisa dibaca: {0}")]
    Ron(String),
    #[error("kelas {0:?} ditulis lebih dari sekali")]
    DuplicateClass(UnitClass),
    #[error("kelas {class:?}: {field} bernilai {value}, seharusnya {min} sampai {max}")]
    OutOfRange { class: UnitClass, field: &'static str, value: i32, min: i32, max: i32 },
    #[error("kelas {0:?} belum punya data")]
    MissingClass(UnitClass),
}

impl GameData {
    /// Kelas yang sudah dipakai simulasi. Daftar ini bertambah seiring milestone.
    const REQUIRED: [UnitClass; 2] = [UnitClass::Inf, UnitClass::Cav];

    #[must_use]
    pub fn stats(&self, class: UnitClass) -> Option<&UnitStats> {
        self.classes.iter().find(|stats| stats.class == class)
    }

    pub fn validate(&self) -> Result<(), DataError> {
        for (index, stats) in self.classes.iter().enumerate() {
            if self.classes[..index].iter().any(|other| other.class == stats.class) {
                return Err(DataError::DuplicateClass(stats.class));
            }
            // Batas atas kecepatan menjaga unit tidak melompati satu petak penuh dalam satu tick.
            in_range(stats.class, "speed", stats.speed, 1, 9_000)?;
            // Kisi saling menghindar berpetak 2x2, jadi badan tidak boleh lebih lebar dari itu.
            in_range(stats.class, "radius", stats.radius, 50, 900)?;
        }
        match Self::REQUIRED.into_iter().find(|class| self.stats(*class).is_none()) {
            Some(class) => Err(DataError::MissingClass(class)),
            None => Ok(()),
        }
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        let data: Self = postcard::from_bytes(bytes).map_err(DataError::Binary)?;
        data.validate()?;
        Ok(data)
    }

    #[cfg(feature = "tooling")]
    pub fn from_ron(units: &str) -> Result<Self, DataError> {
        let data: Self = ron::from_str(units).map_err(|error| DataError::Ron(error.to_string()))?;
        data.validate()?;
        Ok(data)
    }
}

fn in_range(class: UnitClass, field: &'static str, value: i32, min: i32, max: i32) -> Result<(), DataError> {
    if (min..=max).contains(&value) { Ok(()) } else { Err(DataError::OutOfRange { class, field, value, min, max }) }
}
