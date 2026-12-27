//! Aturan Zaman AI (§6): komputasi, program, otonomi, kepercayaan, siber, dan krisis.

use super::boon::Bearer;
use super::{BuildingKind, Cost, DataError, Effect, GameData, Kin, Resource, What, When, in_range, invalid};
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
        self.effects.iter().try_for_each(|effect| check_lasting(&self.id, effect, data))?;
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

impl AutonomyDef {
    /// Seperti [`ProgramDef::haste`].
    #[must_use]
    pub fn haste(&self, of: &What) -> i32 {
        hurry(&self.effects, of)
    }
}

/// Efek yang menyala dan mati selama laga. Stat unit dihitung sekali untuk seluruh pemain, jadi tidak bisa
/// dipakai di sini.
fn check_lasting(item: &str, effect: &Effect, data: &GameData) -> Result<(), DataError> {
    if effect.is_personal() || !effect.reads(Bearer::Nation, When::Always.sort()) {
        return invalid(item, format!("efek {effect:?} tidak bisa menyala dan mati"));
    }
    effect.validate(item, data)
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

/// Satu tingkat otonomi (`ZAI-5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutonomyDef {
    pub id: String,
    /// Perubahan kepercayaan per menit.
    pub trust: i32,
    /// Efek program lebih besar sekian persen.
    #[serde(default)]
    pub boost: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Unit otonom mengatur barisan dan mundur sendiri.
    #[serde(default)]
    pub selfguard: bool,
}

/// Kepercayaan publik (`ZAI-5`, `ZAI-7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustRules {
    pub start: i32,
    /// Insiden terjadi saat kepercayaan jatuh ke sini, lalu kepercayaannya kembali ke `after`.
    pub incident_at: i32,
    pub after: i32,
}

/// Pertahanan siber (`ZAI-2`, `ZAI-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CyberRules {
    /// Pemendekan lama lumpuh terbanyak dari semua sumber, persen.
    pub resist_max: i32,
}

/// Senjata strategis (`TMP-8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponRules {
    /// Zaman pertama yang mengenalnya.
    pub age: u8,
    pub cost: Cost,
    /// Jari-jari ledakannya, dan bagian tengah yang terkena penuh, petak.
    pub tiles: i32,
    pub core: i32,
    /// Detik peringatan sebelum jatuh, dan jeda sebelum yang berikutnya.
    pub warning: i32,
    pub wait: i32,
    /// HP yang hilang di pusat dan di tepinya, persen.
    pub units: (i32, i32),
    pub buildings: (i32, i32),
}

/// Rombongan AI Liar (`ZAI-9`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RogueRules {
    /// Mulai muncul di angka ini, lalu datang tiap sekian detik.
    pub from: i32,
    pub every: i32,
    /// Besar rombongan pertama, tambahannya tiap angka berikutnya, dan yang terbanyak di peta.
    pub count: i32,
    pub more: i32,
    pub most: i32,
    /// Jenis unitnya, bergantian. Yang di udara dipakai kalau sasarannya tidak bisa didatangi lewat darat.
    pub land: Vec<String>,
    pub air: Vec<String>,
}

/// Jam Krisis (`ZAI-9`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrisisRules {
    /// Pertandingan berakhir tanpa pemenang di angka ini.
    pub limit: i32,
    /// Tambahan dari satu Insiden dan dari satu senjata strategis.
    pub incident: i32,
    pub weapon: i32,
    pub rogues: RogueRules,
}

/// Proyek Superinteligensi Selaras (`ZAI-8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectRules {
    pub cost: Cost,
    pub compute: i32,
    pub minutes: i32,
    /// Kepercayaan paling rendah untuk memulainya, dan yang berkurang tiap menit selama berjalan.
    pub trust: i32,
    pub drain: i32,
    /// Di bawah angka ini proyeknya gagal dan memicu Insiden.
    pub fails_below: i32,
}

/// Satu Insiden (`ZAI-7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Incident {
    /// Semua pusat data mati.
    Blackout { seconds: i32 },
    /// Sebagian kawanan drone memusuhi semua orang.
    Astray { percent: i32, seconds: i32 },
    /// Semua lawan melihat seluruh peta.
    Exposed { seconds: i32 },
}

impl Incident {
    /// Kunci teks dan ikon.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Blackout { .. } => "incident-blackout",
            Self::Astray { .. } => "incident-astray",
            Self::Exposed { .. } => "incident-exposed",
        }
    }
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
    /// Tingkat otonomi, dari yang paling manual, dan detik sebelum boleh diganti lagi (`ZAI-5`).
    pub autonomy: Vec<AutonomyDef>,
    pub autonomy_seconds: i32,
    pub trust: TrustRules,
    /// Bergilir dengan urutan ini (`ZAI-7`).
    pub incidents: Vec<Incident>,
    pub cyber: CyberRules,
    pub weapon: WeaponRules,
    pub crisis: CrisisRules,
    pub project: ProjectRules,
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
        in_range(item, "jumlah otonomi", self.autonomy.len() as i32, 1, 8)?;
        in_range(item, "autonomy_seconds", self.autonomy_seconds, 0, 600)?;
        super::unique("otonomi", self.autonomy.iter().map(|level| &level.id))?;
        for level in &self.autonomy {
            in_range(&level.id, "trust", level.trust, -20, 20)?;
            in_range(&level.id, "boost", level.boost, 0, 100)?;
            level.effects.iter().try_for_each(|effect| check_lasting(&level.id, effect, data))?;
        }
        in_range(item, "trust.start", self.trust.start, 1, 100)?;
        in_range(item, "trust.incident_at", self.trust.incident_at, 0, self.trust.start)?;
        in_range(item, "trust.after", self.trust.after, self.trust.incident_at + 1, 100)?;
        in_range(item, "cyber.resist_max", self.cyber.resist_max, 0, 100)?;
        self.validate_crisis(data)?;
        let (item, project) = ("ai.ron project", &self.project);
        project.cost.validate(item)?;
        in_range(item, "compute", project.compute, 0, 1_000)?;
        in_range(item, "minutes", project.minutes, 1, 60)?;
        in_range(item, "trust", project.trust, 0, 100)?;
        in_range(item, "drain", project.drain, 0, 100)?;
        in_range(item, "fails_below", project.fails_below, 0, project.trust)?;
        in_range(item, "jumlah Insiden", self.incidents.len() as i32, 1, 16)?;
        for incident in &self.incidents {
            let (Incident::Blackout { seconds } | Incident::Astray { seconds, .. } | Incident::Exposed { seconds }) =
                incident;
            in_range(incident.id(), "seconds", *seconds, 1, 600)?;
            if let Incident::Astray { percent, .. } = incident {
                in_range(incident.id(), "percent", *percent, 1, 100)?;
            }
        }
        super::unique("program", self.programs.iter().map(|program| &program.id))?;
        self.programs.iter().try_for_each(|program| program.validate(data))
    }

    fn validate_crisis(&self, data: &GameData) -> Result<(), DataError> {
        let (weapon, crisis, rogues) = (&self.weapon, &self.crisis, &self.crisis.rogues);
        let item = "ai.ron weapon";
        in_range(item, "age", weapon.age.into(), 1, GameData::AGES.into())?;
        weapon.cost.validate(item)?;
        in_range(item, "tiles", weapon.tiles, 1, 20)?;
        in_range(item, "core", weapon.core, 0, weapon.tiles)?;
        in_range(item, "warning", weapon.warning, 1, 120)?;
        in_range(item, "wait", weapon.wait, weapon.warning, 3_600)?;
        for (full, edge) in [weapon.units, weapon.buildings] {
            in_range(item, "kerusakan di pusat", full, 1, 100)?;
            in_range(item, "kerusakan di tepi", edge, 0, full)?;
        }
        let item = "ai.ron crisis";
        in_range(item, "limit", crisis.limit, 1, 100)?;
        in_range(item, "incident", crisis.incident, 0, crisis.limit)?;
        in_range(item, "weapon", crisis.weapon, 0, crisis.limit)?;
        in_range(item, "from", rogues.from, 1, crisis.limit)?;
        in_range(item, "every", rogues.every, 1, 600)?;
        in_range(item, "count", rogues.count, 1, 100)?;
        in_range(item, "more", rogues.more, 0, 100)?;
        in_range(item, "most", rogues.most, rogues.count, 200)?;
        if rogues.land.is_empty() || rogues.air.is_empty() {
            return invalid(item, "AI Liar butuh unit darat dan udara");
        }
        for (names, flies) in [(&rogues.land, false), (&rogues.air, true)] {
            let fits = |id: &&String| {
                let unit = data.unit_index(id).map(|kind| &data.units[usize::from(kind)]);
                unit.is_none_or(|unit| unit.travel.is_air() != flies || !unit.is_kin(Kin::Autonomous))
            };
            if let Some(id) = names.iter().find(fits) {
                return invalid(item, format!("{id} bukan unit otonom di lajur itu"));
            }
        }
        Ok(())
    }

    /// Komputasi satu pusat data di zaman ini.
    #[must_use]
    pub fn center_compute(&self, age: u8) -> i32 {
        self.centers.compute.iter().rev().find(|(from, _)| *from <= age).map_or(0, |(_, compute)| *compute)
    }
}
