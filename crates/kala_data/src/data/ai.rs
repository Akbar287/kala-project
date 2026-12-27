//! Aturan Zaman AI (§6): komputasi, program, otonomi, kepercayaan, siber, dan krisis.

use super::boon::Bearer;
use super::{BuildingKind, Cost, DataError, Effect, GameData, Resource, What, When, in_range, invalid};
use serde::{Deserialize, Serialize};

/// Kerja khusus sebuah program yang bukan soal angka tetap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Skill {
    /// Pekerja yang menganggur mencari kerja sendiri.
    Assign,
    /// Posisi terakhir musuh dan arah jalannya tetap terlihat selama sekian detik.
    Foresight { seconds: i32 },
    /// Menangkal satu serangan siber tiap sekian detik.
    Ward { every: i32 },
    /// Serangan siber: melumpuhkan unit otonom lawan, lalu menunggu.
    Strike { tiles: i32, seconds: i32, wait: i32 },
    /// Batas kawanan drone bertambah.
    Swarms { more: i32 },
    /// Komputasi yang hilang tidak langsung mematikan program, selama pusat datanya di kota berbeda.
    Backup { seconds: i32 },
    /// Pusat Data bisa ikut pindah bersama kota, dengan sekian persen komputasinya selama berjalan.
    Convoy { percent: i32 },
    /// Harga pasar sekian detik ke depan terlihat.
    Forecast { seconds: i32 },
    /// Satu unit otonom gratis setiap sekian riset selesai.
    Workshop { every: i32 },
    /// Bangunan ini juga memberi sumber daya lain, sekian persen dari hasilnya.
    Byproduct { building: BuildingKind, resource: Resource, percent: i32 },
    /// Riset yang sudah dimiliki lawan lebih murah.
    Library { percent: i32 },
    /// Komputasi sewaan selama programnya menyala.
    Lease { compute: i32 },
}

/// Satu program AI (`ZAI-2`), umum atau milik satu bangsa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgramDef {
    pub id: String,
    pub compute: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub skill: Option<Skill>,
    /// Efeknya berlipat tiap menit tanpa Insiden, paling banyak sekian kali. 0 berarti tetap.
    #[serde(default)]
    pub grows: i32,
    /// Dibayar setiap kali dinyalakan.
    #[serde(default)]
    pub price: Cost,
    /// Mati sendiri setelah sekian detik menyala. 0 berarti tidak pernah.
    #[serde(default)]
    pub lasts: i32,
}

impl ProgramDef {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        in_range(&self.id, "compute", self.compute, 0, 100)?;
        in_range(&self.id, "grows", self.grows, 0, 60)?;
        in_range(&self.id, "lasts", self.lasts, 0, 1_200)?;
        self.price.validate(&self.id)?;
        if self.effects.is_empty() && self.skill.is_none() {
            return invalid(&self.id, "program tanpa efek");
        }
        for effect in &self.effects {
            // Stat unit dihitung sekali untuk seluruh pemain, jadi tidak bisa menyala dan mati tiap saat.
            if effect.is_personal() || !effect.reads(Bearer::Nation, When::Always.sort()) {
                return invalid(&self.id, format!("efek {effect:?} tidak bisa dipakai program"));
            }
            effect.validate(&self.id, data)?;
        }
        match self.skill {
            Some(Skill::Foresight { seconds } | Skill::Backup { seconds } | Skill::Forecast { seconds }) => {
                in_range(&self.id, "seconds", seconds, 1, 600)
            }
            Some(Skill::Strike { tiles, seconds, wait }) => {
                in_range(&self.id, "tiles", tiles, 1, 20)?;
                in_range(&self.id, "seconds", seconds, 1, 60)?;
                in_range(&self.id, "wait", wait, seconds, 1_200)
            }
            Some(Skill::Ward { every }) => in_range(&self.id, "every", every, 1, 600),
            Some(Skill::Workshop { every }) => in_range(&self.id, "every", every, 1, 32),
            Some(Skill::Convoy { percent } | Skill::Byproduct { percent, .. } | Skill::Library { percent }) => {
                in_range(&self.id, "percent", percent, 1, 100)
            }
            Some(Skill::Swarms { more: count } | Skill::Lease { compute: count }) => {
                in_range(&self.id, "jumlah", count, 1, 100)
            }
            Some(Skill::Assign) | None => Ok(()),
        }
    }

    /// Potongan lama kerja dari program ini untuk satu jenis pekerjaan, persen. Angka positif berarti
    /// lebih cepat.
    #[must_use]
    pub fn haste(&self, of: &What) -> i32 {
        hurry(&self.effects, of)
    }
}

/// Jumlah potongan waktu untuk satu jenis pekerjaan, persen.
fn hurry(effects: &[Effect], wanted: &What) -> i32 {
    let cuts = effects.iter().map(|effect| match effect {
        Effect::Time { of, percent } if of == wanted => -*percent,
        _ => 0,
    });
    cuts.sum()
}

/// Pusat Data (`ZAI-1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CenterRules {
    /// Komputasi tiap pusat data sejak zaman ini, urut dari zaman yang paling awal.
    pub compute: Vec<(u8, i32)>,
    /// Energi per menit tiap pusat data, sejak program terbuka.
    pub energy: i32,
    /// Pusat data terbanyak: satu per kota, ditambah sekian.
    pub beyond_cities: i32,
}

/// Kawanan drone (`ZAI-3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwarmRules {
    pub compute: i32,
    pub limit: i32,
}

/// Isi `ai.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiRules {
    /// Program, otonomi, dan kepercayaan terbuka di zaman ini.
    pub age: u8,
    pub centers: CenterRules,
    pub swarms: SwarmRules,
    /// Program yang bisa menyala bersamaan, dan detik menyalakannya (`ZAI-2`).
    pub slots: u8,
    pub boot_seconds: i32,
    pub programs: Vec<ProgramDef>,
}

/// Program umum terbanyak. Nomor sesudahnya milik program bangsa.
pub const MAX_PROGRAMS: usize = 12;

impl AiRules {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        let item = "ai.ron";
        in_range(item, "age", self.age.into(), 1, GameData::AGES.into())?;
        in_range(item, "slots", self.slots.into(), 1, 8)?;
        in_range(item, "boot_seconds", self.boot_seconds, 0, 120)?;
        in_range(item, "jumlah program", self.programs.len() as i32, 1, MAX_PROGRAMS as i32)?;
        if self.centers.compute.is_empty() || !self.centers.compute.is_sorted() {
            return invalid(item, "komputasi pusat data harus urut menurut zaman");
        }
        in_range(item, "centers.energy", self.centers.energy, 0, 600)?;
        in_range(item, "centers.beyond_cities", self.centers.beyond_cities, 0, 10)?;
        in_range(item, "swarms.compute", self.swarms.compute, 0, 100)?;
        in_range(item, "swarms.limit", self.swarms.limit, 0, 100)?;
        super::unique("program", self.programs.iter().map(|program| &program.id))?;
        self.programs.iter().try_for_each(|program| program.validate(data))
    }

    /// Komputasi satu pusat data di zaman ini.
    #[must_use]
    pub fn center_compute(&self, age: u8) -> i32 {
        self.centers.compute.iter().rev().find(|(from, _)| *from <= age).map_or(0, |(_, compute)| *compute)
    }
}
