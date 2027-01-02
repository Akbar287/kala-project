//! Semua angka permainan. Ditulis dalam RON, divalidasi, lalu dikemas ke biner (§13).

mod ai;
mod boon;
mod building;
mod lesson;
mod map;
mod nation;
mod rules;
mod special;
mod style;
mod unit;

pub use ai::{AiRules, AutonomyDef, CenterRules, Incident, MAX_PROGRAMS, ProgramDef, Skill, SwarmRules, TrustRules};
pub use boon::{Boon, Effect, Goods, Healing, Kin, Knack, Order, Route, RuleId, Sort, Stat, What, When, Who};
pub use building::{
    Airdrop, Beside, BuildingAttack, BuildingDef, BuildingKind, CityBoost, Cover, FieldBoost, Flood, LandUse, Menu,
    Satellite, Source, Spring,
};
pub use lesson::{Goal, LessonDef, LessonStep, Prop, Thing};
pub use map::{Cluster, Crowd, Deposit, DepositDef, MapKind, MapSize, Neutral, Relief, Terrain, TerrainDef};
pub use nation::{
    Ability, Code, Edge, HeirloomDef, HeirloomKind, HeroDef, HeroRules, Item, KitDef, LakeRules, LandmarkDef,
    LandmarkRules, Level, Lineup, MAX_POWERS, MilitiaRules, NationCard, NationDef, NativeBuilding, NativeRules,
    NativeUnit, NomadRules, Origin, REFERENCE_YEAR, Region, RoadRules, Role, RoleDef, SEATS, Status, Style,
};
pub use rules::{
    AgeDef, AttritionRules, BotLevel, BotSkill, Category, CityPlan, Cost, Find, FocusRules, GoodDef, HireRules,
    LateStart, MarketRules, PactRules, PolicyRules, RailRules, Resource, Rules, ScoreRules, TechDef, TownRules,
    TradeRules,
};
pub use special::{HaulRules, SpecialRules};
pub use style::BotStyle;
pub use unit::{Heal, Hold, Matrix, Missile, Multipliers, Travel, Tune, UnitClass, UnitDef, UnitStats};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Semua angka permainan yang dibutuhkan runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameData {
    pub classes: Vec<UnitStats>,
    pub units: Vec<UnitDef>,
    pub matrix: Matrix,
    /// Zaman tertinggi yang bisa dicapai di versi ini.
    pub max_age: u8,
    pub ages: Vec<AgeDef>,
    pub buildings: Vec<BuildingDef>,
    pub techs: Vec<TechDef>,
    pub goods: Vec<GoodDef>,
    pub terrain: Vec<TerrainDef>,
    pub deposits: Vec<DepositDef>,
    pub map_sizes: Vec<MapSize>,
    pub map_kinds: Vec<MapKind>,
    pub rules: Rules,
    pub ai: AiRules,
    pub bots: Vec<BotLevel>,
    /// Gaya main bot, satu per gaya bangsa (`BOT-4`).
    pub styles: Vec<BotStyle>,
    pub kits: Vec<KitDef>,
    /// Pelajaran singkat (§8.2), urut seperti di menu.
    pub lessons: Vec<LessonDef>,
    /// Bangsa yang dimuat, urut menurut kodenya. Di data satu laga, urut menurut pemainnya
    /// (`GameData::joined`).
    pub nations: Vec<NationDef>,
    /// Semua bangsa yang bisa dipilih, juga yang paketnya belum dimuat.
    pub roster: Vec<NationCard>,
}

#[derive(Debug, Error)]
pub enum DataError {
    #[error("data biner rusak: {0}")]
    Binary(postcard::Error),
    #[error("{file}: {error}")]
    Ron { file: &'static str, error: String },
    #[error("paket seni rusak")]
    Packed,
    #[error("{item}: {problem}")]
    Invalid { item: String, problem: String },
}

pub(crate) fn invalid<T>(item: impl Into<String>, problem: impl Into<String>) -> Result<T, DataError> {
    Err(DataError::Invalid { item: item.into(), problem: problem.into() })
}

/// Menolak angka di luar rentang yang masuk akal, sebelum sampai ke simulasi.
pub(crate) fn in_range(item: &str, field: &str, value: i32, min: i32, max: i32) -> Result<(), DataError> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        invalid(item, format!("{field} bernilai {value}, seharusnya {min} sampai {max}"))
    }
}

/// Menolak item yang ditulis lebih dari sekali (`DATA-3`).
fn unique<T: PartialEq + std::fmt::Debug>(what: &str, keys: impl Iterator<Item = T>) -> Result<(), DataError> {
    let mut seen = Vec::new();
    for key in keys {
        if seen.contains(&key) {
            return invalid(format!("{what} {key:?}"), "ditulis lebih dari sekali");
        }
        seen.push(key);
    }
    Ok(())
}

impl GameData {
    /// Jumlah zaman di spesifikasi. Datanya lengkap walaupun yang terbuka baru sampai `max_age`.
    pub const AGES: u8 = 10;

    #[must_use]
    pub fn stats(&self, class: UnitClass) -> Option<&UnitStats> {
        self.classes.iter().find(|stats| stats.class == class)
    }

    /// Stat dasar satu unit: stat kelasnya dengan angka khususnya sendiri.
    #[must_use]
    pub fn unit_stats(&self, unit: &UnitDef) -> Option<UnitStats> {
        let stats = self.stats(unit.class).map(|stats| stats.tuned(&unit.tune));
        stats.map(|stats| if unit.unarmed { UnitStats { attack: 0, ..stats } } else { stats })
    }

    #[must_use]
    pub fn building(&self, kind: BuildingKind) -> Option<&BuildingDef> {
        self.buildings.iter().find(|building| building.kind == kind)
    }

    /// Data satu zaman, mulai dari 1. Angka di luar rentang memakai zaman terdekat.
    #[must_use]
    pub fn age(&self, age: u8) -> &AgeDef {
        &self.ages[usize::from(age.clamp(1, Self::AGES)) - 1]
    }

    /// Tingkat bot dengan nama ini. Yang tidak dikenal menjadi tingkat pertama, yang paling mudah.
    #[must_use]
    pub fn bot(&self, id: &str) -> &BotLevel {
        self.bots.iter().find(|level| level.id == id).unwrap_or(&self.bots[0])
    }

    /// Tambahan pemasukan tiap pemain menurut tingkat botnya (§9). Kursi yang kosong dimainkan orang.
    #[must_use]
    pub fn extra_income<'a>(&self, levels: impl IntoIterator<Item = &'a str>) -> [u8; SEATS] {
        let mut income = [0; SEATS];
        for (seat, level) in income.iter_mut().zip(levels).filter(|(_, level)| !level.is_empty()) {
            *seat = self.bot(level).income;
        }
        income
    }

    /// Unit ini bisa muncul di laga, jadi butuh nama dan gambar: yang dilatih, dan gerobak kota.
    #[must_use]
    pub fn appears(&self, unit: &UnitDef) -> bool {
        unit.offered || unit.id == self.rules.nomads.cart
    }

    /// Nomor unit dengan ID ini.
    #[must_use]
    pub fn unit_index(&self, id: &str) -> Option<u8> {
        self.units.iter().position(|unit| unit.id == id).map(|index| index as u8)
    }

    /// Unit terbaru di lini satu kelas sampai zaman tertentu.
    #[must_use]
    pub fn unit_in_line(&self, class: UnitClass, age: u8) -> Option<u8> {
        let line = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.class == class && unit.age <= age && unit.fits_line());
        line.max_by_key(|(index, unit)| (unit.age, std::cmp::Reverse(*index))).map(|(index, _)| index as u8)
    }

    pub fn validate(&self) -> Result<(), DataError> {
        unique("kelas", self.classes.iter().map(|stats| stats.class))?;
        unique("unit", self.units.iter().map(|unit| &unit.id))?;
        unique("bangunan", self.buildings.iter().map(|building| building.kind))?;
        unique("riset", self.techs.iter().map(|tech| &tech.id))?;
        unique("barang langka", self.goods.iter().map(|good| &good.id))?;
        unique("medan", self.terrain.iter().map(|terrain| terrain.kind))?;
        unique("deposit", self.deposits.iter().map(|deposit| deposit.kind))?;
        unique("ukuran peta", self.map_sizes.iter().map(|size| &size.id))?;
        unique("jenis peta", self.map_kinds.iter().map(|kind| &kind.id))?;
        unique("tingkat bot", self.bots.iter().map(|bot| &bot.id))?;
        unique("gaya bot", self.styles.iter().map(|plan| plan.style))?;
        if self.ages.len() != usize::from(Self::AGES) {
            return invalid("ages.ron", format!("berisi {} zaman, seharusnya {}", self.ages.len(), Self::AGES));
        }
        in_range("ages.ron", "max_age", self.max_age.into(), 1, Self::AGES.into())?;
        self.classes.iter().try_for_each(|stats| stats.validate(&format!("{:?}", stats.class)))?;
        self.ages.iter().try_for_each(AgeDef::validate)?;
        self.buildings.iter().try_for_each(BuildingDef::validate)?;
        self.rules.validate()?;
        self.bots.iter().try_for_each(BotLevel::validate)?;
        if self.bots.first().is_none_or(|level| level.hidden) {
            return invalid("bots.ron", "tingkat pertama harus bisa dipilih di menu");
        }
        self.styles.iter().try_for_each(BotStyle::validate)?;
        if let Some(style) = Style::ALL.into_iter().find(|style| !self.styles.iter().any(|plan| plan.style == *style)) {
            return invalid("styles.ron", format!("gaya {style:?} belum punya rencana"));
        }
        self.map_kinds.iter().try_for_each(MapKind::validate)?;
        self.map_sizes.iter().try_for_each(MapSize::validate)?;
        self.matrix.validate()?;
        for unit in &self.units {
            unit.validate(self)?;
        }
        in_range("units.ron", "jumlah unit", self.units.len() as i32, 1, 255)?;
        for building in &self.buildings {
            if let Some(class) = building.trains.iter().find(|class| self.unit_in_line(**class, Self::AGES).is_none()) {
                return invalid(format!("{:?}", building.kind), format!("melatih kelas {class:?} yang tidak ada"));
            }
            let floats =
                |class: &UnitClass| self.units.iter().any(|unit| unit.class == *class && unit.travel.is_water());
            let coastal = building.beside.as_ref().is_some_and(|beside| beside.waters > 0);
            if !coastal && let Some(class) = building.trains.iter().find(|class| floats(class) && class.has_line()) {
                return invalid(format!("{:?}", building.kind), format!("melatih {class:?}, tetapi tidak di tepi air"));
            }
        }
        in_range("techs.ron", "jumlah riset", self.techs.len() as i32, 0, 32)?;
        for tech in &self.techs {
            tech.validate(self)?;
        }
        self.rules.validate_boons(self)?;
        self.ai.validate(self)?;
        unique("kit", self.kits.iter().map(|kit| &kit.id))?;
        in_range("rare_goods.ron", "jumlah barang langka", self.goods.len() as i32, 1, 16)?;
        self.goods.iter().try_for_each(|good| good.validate(self))?;
        for (what, missing) in [
            (
                "bangunan",
                BuildingKind::ALL.iter().find(|kind| self.building(**kind).is_none()).map(|k| format!("{k:?}")),
            ),
            ("medan", Terrain::ALL.iter().find(|kind| self.terrain(**kind).is_none()).map(|k| format!("{k:?}"))),
            ("deposit", Deposit::ALL.iter().find(|kind| self.deposit(**kind).is_none()).map(|k| format!("{k:?}"))),
        ] {
            if let Some(name) = missing {
                return invalid(format!("{what} {name}"), "belum punya data");
            }
        }
        if self.unit_in_line(UnitClass::Civ, 1).is_none() || self.unit_in_line(UnitClass::Sup, 1).is_none() {
            return invalid("units.ron", "pekerja dan pengintai harus tersedia di zaman 1");
        }
        unique("pelajaran", self.lessons.iter().map(|lesson| &lesson.id))?;
        self.lessons.iter().try_for_each(|lesson| lesson.validate(self))?;
        self.nations.iter().try_for_each(|nation| nation.validate(self))?;
        // `BGS-4`: setiap item khas dimiliki tepat satu bangsa.
        unique("bangsa", self.nations.iter().map(|nation| nation.code))?;
        unique("item khas", self.nations.iter().flat_map(|nation| nation.items().map(|item| item.id)))
    }

    #[must_use]
    pub fn terrain(&self, kind: Terrain) -> Option<&TerrainDef> {
        self.terrain.iter().find(|terrain| terrain.kind == kind)
    }

    #[must_use]
    pub fn deposit(&self, kind: Deposit) -> Option<&DepositDef> {
        self.deposits.iter().find(|deposit| deposit.kind == kind)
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
}

/// Isi file RON, satu per file di `assets/data/`.
#[cfg(feature = "tooling")]
#[derive(Debug, Clone)]
pub struct Sources {
    texts: Vec<(&'static str, String)>,
    /// Nama dan isi tiap file bangsa.
    nations: Vec<(String, String)>,
}

#[cfg(feature = "tooling")]
impl Sources {
    pub const FILES: [&'static str; 14] = [
        "units.ron",
        "matrix.ron",
        "ages.ron",
        "buildings.ron",
        "techs.ron",
        "rare_goods.ron",
        "terrain.ron",
        "maps.ron",
        "rules.ron",
        "ai.ron",
        "bots.ron",
        "styles.ron",
        "kits.ron",
        "lessons.ron",
    ];

    /// Membaca semua file umum lewat fungsi yang diberikan.
    pub fn read<E>(mut load: impl FnMut(&str) -> Result<String, E>) -> Result<Self, E> {
        let texts = Self::FILES.into_iter().map(|file| Ok((file, load(file)?))).collect::<Result<_, E>>()?;
        Ok(Self { texts, nations: Vec::new() })
    }

    /// Menambah file bangsa: kodenya dan isinya.
    #[must_use]
    pub fn with_nation(mut self, code: &str, text: impl Into<String>) -> Self {
        self.nations.retain(|(known, _)| known != code);
        self.nations.push((code.into(), text.into()));
        self.nations.sort();
        self
    }

    /// Mengganti isi satu file bangsa, untuk menguji data yang salah.
    #[must_use]
    pub fn with_changed_nation(self, code: &str, change: impl FnOnce(&str) -> String) -> Self {
        let text = self.nations.iter().find(|(known, _)| known == code).map(|(_, text)| change(text));
        self.with_nation(code, text.unwrap_or_default())
    }

    /// Mengganti isi satu file, untuk menguji data yang salah.
    #[must_use]
    pub fn with(mut self, file: &str, change: impl FnOnce(&str) -> String) -> Self {
        if let Some((_, text)) = self.texts.iter_mut().find(|(name, _)| *name == file) {
            *text = change(text);
        }
        self
    }

    fn parse<T: serde::de::DeserializeOwned>(&self, file: &'static str) -> Result<T, DataError> {
        let text = self.texts.iter().find(|(name, _)| *name == file).map_or("", |(_, text)| text);
        ron::from_str(text).map_err(|error| DataError::Ron { file, error: error.to_string() })
    }

    pub fn build(&self) -> Result<GameData, DataError> {
        #[derive(Deserialize)]
        struct Units {
            classes: Vec<UnitStats>,
            units: Vec<UnitDef>,
        }
        #[derive(Deserialize)]
        struct Ages {
            max_age: u8,
            ages: Vec<AgeDef>,
        }
        #[derive(Deserialize)]
        struct Ground {
            terrain: Vec<TerrainDef>,
            deposits: Vec<DepositDef>,
        }
        #[derive(Deserialize)]
        struct Maps {
            sizes: Vec<MapSize>,
            kinds: Vec<MapKind>,
        }
        let units: Units = self.parse("units.ron")?;
        let ages: Ages = self.parse("ages.ron")?;
        let ground: Ground = self.parse("terrain.ron")?;
        let maps: Maps = self.parse("maps.ron")?;
        let nations = self.nations()?;
        let roster = nations.iter().map(NationDef::card).collect();
        let data = GameData {
            classes: units.classes,
            units: units.units,
            matrix: self.parse("matrix.ron")?,
            max_age: ages.max_age,
            ages: ages.ages,
            buildings: self.parse("buildings.ron")?,
            techs: self.parse("techs.ron")?,
            goods: self.parse("rare_goods.ron")?,
            terrain: ground.terrain,
            deposits: ground.deposits,
            map_sizes: maps.sizes,
            map_kinds: maps.kinds,
            rules: self.parse("rules.ron")?,
            ai: self.parse("ai.ron")?,
            bots: self.parse("bots.ron")?,
            styles: self.parse("styles.ron")?,
            kits: self.parse("kits.ron")?,
            lessons: self.parse("lessons.ron")?,
            nations,
            roster,
        };
        data.validate()?;
        Ok(data)
    }

    fn nations(&self) -> Result<Vec<NationDef>, DataError> {
        let read = |(code, text): &(String, String)| {
            let wrong = |problem: String| DataError::Invalid { item: format!("nations/{code}.ron"), problem };
            let nation: NationDef = ron::from_str(text).map_err(|error| wrong(error.to_string()))?;
            if nation.code.as_str() == code { Ok(nation) } else { Err(wrong(format!("berisi bangsa {}", nation.code))) }
        };
        self.nations.iter().map(read).collect()
    }
}

#[cfg(feature = "tooling")]
impl GameData {
    /// Data yang ada di repo saat crate ini dikompilasi. Dipakai test.
    ///
    /// # Panics
    /// Kalau data di repo tidak sah, yang memang harus ketahuan.
    #[must_use]
    pub fn shipped() -> Self {
        Sources::shipped().build().expect("data di repo harus sah")
    }
}

#[cfg(feature = "tooling")]
impl Sources {
    /// Menambah semua file bangsa di satu folder. Folder yang belum ada berarti belum ada bangsa.
    pub fn with_folder(mut self, folder: &std::path::Path) -> std::io::Result<Self> {
        let Ok(files) = std::fs::read_dir(folder) else { return Ok(self) };
        for file in files {
            let path = file?.path();
            if path.extension().is_some_and(|extension| extension == "ron") {
                let code = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                self = self.with_nation(&code, std::fs::read_to_string(&path)?);
            }
        }
        Ok(self)
    }

    #[must_use]
    pub fn shipped() -> Self {
        let text = |file: &str| -> Result<String, std::convert::Infallible> {
            Ok(match file {
                "units.ron" => include_str!("../../../../assets/data/units.ron"),
                "matrix.ron" => include_str!("../../../../assets/data/matrix.ron"),
                "ages.ron" => include_str!("../../../../assets/data/ages.ron"),
                "buildings.ron" => include_str!("../../../../assets/data/buildings.ron"),
                "techs.ron" => include_str!("../../../../assets/data/techs.ron"),
                "rare_goods.ron" => include_str!("../../../../assets/data/rare_goods.ron"),
                "terrain.ron" => include_str!("../../../../assets/data/terrain.ron"),
                "maps.ron" => include_str!("../../../../assets/data/maps.ron"),
                "rules.ron" => include_str!("../../../../assets/data/rules.ron"),
                "ai.ron" => include_str!("../../../../assets/data/ai.ron"),
                "kits.ron" => include_str!("../../../../assets/data/kits.ron"),
                "styles.ron" => include_str!("../../../../assets/data/styles.ron"),
                "lessons.ron" => include_str!("../../../../assets/data/lessons.ron"),
                _ => include_str!("../../../../assets/data/bots.ron"),
            }
            .into())
        };
        let sources = match Self::read(text) {
            Ok(sources) => sources,
            Err(never) => match never {},
        };
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/nations");
        sources.with_folder(&folder).expect("folder bangsa di repo harus terbaca")
    }
}
