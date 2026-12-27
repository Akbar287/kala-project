//! Pelajaran singkat (§8.2): peta tetap, isi awal, dan langkah-langkahnya.

use super::{BuildingKind, Cost, DataError, GameData, Skill, UnitClass, in_range, invalid, unique};
use crate::Focus;
use serde::{Deserialize, Serialize};

/// Yang harus terjadi supaya satu langkah selesai. Hitungannya dari awal pelajaran, jadi yang terlanjur
/// dikerjakan pemain tetap dihitung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    /// Punya sekian bangunan jadi sejenis ini, termasuk yang sudah ada sejak awal.
    Built(BuildingKind, i32),
    /// Sekian pekerja sedang bekerja atau membangun.
    Working(i32),
    /// Punya sekian pekerja.
    Workers(i32),
    /// Sampai di zaman ini.
    Age(u8),
    /// Satu kota punya spesialisasi. Yang ditunjuk ini, tetapi yang lain juga boleh.
    Focused(Focus),
    /// Sekian rute dagang sudah berjalan.
    Trading(i32),
    /// Sekian kota netral bergabung atau direbut.
    Joined(i32),
    /// Punya sekian tentara sekelas ini.
    Trained(UnitClass, i32),
    /// Sekian unit lawan gugur.
    Felled(i32),
    /// Sekian kota lawan direbut.
    Captured(i32),
    /// Program AI ini menyala.
    Running(String),
    /// Otonomi berada di tingkat ini.
    Autonomy(String),
    /// Sekian serangan siber dilakukan.
    Strikes(i32),
    /// Proyek Superinteligensi Selaras dimulai.
    Project,
}

/// Satu langkah: satu tujuan, dan stok yang dijamin supaya pemain tidak pernah macet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonStep {
    pub id: String,
    pub goal: Goal,
    /// Selama langkah ini stoknya ditambah sampai sebanyak ini tiap setengah menit.
    #[serde(default)]
    pub stock: Cost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Thing {
    Building(BuildingKind),
    /// Sekian unit bernama ini.
    Units(String, u8),
}

/// Yang sudah ada di peta saat pelajaran dimulai, di luar isi awal pertandingan biasa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prop {
    pub what: Thing,
    /// Letaknya dari ibu kota pemain, dalam petak. Yang dipakai tempat kosong terdekat.
    pub at: (i32, i32),
    /// Milik lawan.
    #[serde(default)]
    pub foe: bool,
    /// Tidak menembak lebih dulu.
    #[serde(default)]
    pub calm: bool,
    /// Sekian pekerja awal pemain langsung bekerja di bangunan ini.
    #[serde(default)]
    pub staff: u8,
}

/// Satu pelajaran. Lawannya hanya isi yang ditempatkan, tanpa bot, jadi jalannya selalu sama.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonDef {
    pub id: String,
    pub seed: u64,
    /// Nama ukuran dan jenis peta di `maps.ron`.
    pub size: String,
    pub kind: String,
    /// Zaman awal dan akhir.
    pub ages: [u8; 2],
    /// Seluruh peta sudah dijelajahi, jadi tujuan di tempat jauh bisa ditunjuk.
    #[serde(default)]
    pub charted: bool,
    /// Pengaruh di semua kota netral tidak pernah kurang dari ini (`EKO-12`).
    #[serde(default)]
    pub influence: i32,
    #[serde(default)]
    pub props: Vec<Prop>,
    pub steps: Vec<LessonStep>,
}

impl LessonDef {
    /// Nomor ukuran dan jenis petanya.
    #[must_use]
    pub fn map_of(&self, data: &GameData) -> Option<(u8, u8)> {
        let size = data.map_sizes.iter().position(|size| size.id == self.size)?;
        let kind = data.map_kinds.iter().position(|kind| kind.id == self.kind)?;
        Some((size as u8, kind as u8))
    }

    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        let name = format!("pelajaran {}", self.id);
        if self.map_of(data).is_none() {
            return invalid(name, format!("peta {} {} tidak ada", self.size, self.kind));
        }
        in_range(&name, "zaman awal", self.ages[0].into(), 1, data.max_age.into())?;
        in_range(&name, "zaman akhir", self.ages[1].into(), self.ages[0].into(), data.max_age.into())?;
        in_range(&name, "influence", self.influence, 0, data.rules.towns.joins_at - 1)?;
        in_range(&name, "jumlah langkah", self.steps.len() as i32, 1, 12)?;
        unique("langkah pelajaran", self.steps.iter().map(|step| &step.id))?;
        for prop in &self.props {
            in_range(&name, "at", prop.at.0.abs().max(prop.at.1.abs()), 0, 128)?;
            if let Thing::Units(id, count) = &prop.what {
                in_range(&name, "jumlah unit", (*count).into(), 1, 40)?;
                if data.unit_index(id).is_none() {
                    return invalid(name, format!("unit {id} tidak ada"));
                }
            }
        }
        self.steps.iter().try_for_each(|step| self.validate_step(step, data))
    }

    /// Tujuan yang tidak akan pernah tercapai membuat pemain baru terjebak, jadi ditolak di sini.
    fn validate_step(&self, step: &LessonStep, data: &GameData) -> Result<(), DataError> {
        let name = format!("langkah {} di pelajaran {}", step.id, self.id);
        let known = |found: bool, what: &str| if found { Ok(()) } else { invalid(name.clone(), what) };
        let foes = |wanted: fn(&Thing) -> i32| -> i32 {
            self.props.iter().filter(|prop| prop.foe).map(|prop| wanted(&prop.what)).sum()
        };
        let units = |thing: &Thing| if let Thing::Units(_, count) = thing { i32::from(*count) } else { 0 };
        let cities = |thing: &Thing| i32::from(*thing == Thing::Building(BuildingKind::TownCenter));
        let ai = self.ages[0] >= data.ai.age;
        match &step.goal {
            Goal::Built(kind, count) => {
                in_range(&name, "jumlah", *count, 1, 20)?;
                known(data.building(*kind).is_some_and(|def| def.age <= self.ages[1]), "bangunannya belum terbuka")
            }
            Goal::Working(count) | Goal::Workers(count) => in_range(&name, "jumlah", *count, 1, 60),
            Goal::Trained(class, count) => {
                in_range(&name, "jumlah", *count, 1, 60)?;
                known(data.unit_in_line(*class, self.ages[1]).is_some(), "kelasnya belum terbuka")
            }
            Goal::Age(age) => in_range(&name, "zaman", (*age).into(), i32::from(self.ages[0]) + 1, self.ages[1].into()),
            Goal::Focused(_) => known(self.ages[1] >= data.rules.focus.age, "spesialisasinya belum terbuka"),
            Goal::Trading(count) => in_range(&name, "jumlah", *count, 1, 5),
            Goal::Joined(count) => in_range(&name, "jumlah", *count, 1, 2),
            Goal::Felled(count) => in_range(&name, "jumlah", *count, 1, foes(units)),
            // Kota yang direbut kota tambahan di dekat pemain atau ibu kota lawan.
            Goal::Captured(count) => in_range(&name, "jumlah", *count, 1, foes(cities) + 1),
            Goal::Running(id) => {
                known(ai && data.ai.programs.iter().any(|program| program.id == *id), "programnya tidak ada")
            }
            Goal::Autonomy(id) => {
                known(ai && data.ai.autonomy.iter().any(|level| level.id == *id), "otonominya tidak ada")
            }
            Goal::Strikes(count) => {
                in_range(&name, "jumlah", *count, 1, 5)?;
                let strikes = |skill: &Option<Skill>| matches!(skill, Some(Skill::Strike { .. }));
                known(ai && data.ai.programs.iter().any(|program| strikes(&program.skill)), "tidak ada program siber")
            }
            Goal::Project => known(ai, "proyeknya belum terbuka"),
        }
    }
}
