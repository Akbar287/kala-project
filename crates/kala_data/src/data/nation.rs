//! Bangsa (§7, §13.1). Satu bangsa adalah satu file data, dan kode tidak pernah menyebut nama bangsa.

use super::boon::{Bearer, check_ages};
use super::{
    Boon, BuildingDef, BuildingKind, DataError, Effect, FieldBoost, GameData, Heal, Hold, Knack, Missile, ProgramDef,
    Terrain, Travel, Tune, UnitClass, UnitDef, When, in_range, invalid,
};
use crate::sort_by_key;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Tahun yang dipakai memeriksa `BGS-11`. Dinaikkan setiap rilis.
pub const REFERENCE_YEAR: i32 = 2026;
/// Tokoh harus sudah wafat paling sedikit selama ini.
const AT_REST: i32 = 70;
/// Kekuatan terbanyak satu bangsa, dan sifat terbanyak satu unit atau bangunan. Simulasi menyimpan satu
/// bit untuk masing-masing.
pub const MAX_POWERS: usize = 16;
/// Pemain terbanyak di satu laga.
pub const SEATS: usize = 8;

/// Kode ISO 3166-1 alpha-3 (`BGS-1`). `GENERIC` adalah bangsa umum tanpa kekhasan, untuk pengujian.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Code([u8; 3]);

impl Code {
    pub const GENERIC: Self = Self([0; 3]);

    /// `None` kalau bukan tiga huruf besar. Teks kosong berarti bangsa umum.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        if text.is_empty() {
            return Some(Self::GENERIC);
        }
        let letters: [u8; 3] = text.as_bytes().try_into().ok()?;
        letters.iter().all(u8::is_ascii_uppercase).then_some(Self(letters))
    }

    #[must_use]
    pub fn is_generic(self) -> bool {
        self == Self::GENERIC
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        if self.is_generic() { "" } else { std::str::from_utf8(&self.0).unwrap_or("") }
    }
}

#[cfg(feature = "tooling")]
impl ts_rs::TS for Code {
    type WithoutGenerics = Self;
    type OptionInnerType = Self;

    fn name(_: &ts_rs::Config) -> String {
        "string".into()
    }

    fn inline(_: &ts_rs::Config) -> String {
        "string".into()
    }
}

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.is_generic() { "umum" } else { self.as_str() })
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::new(&text).ok_or_else(|| serde::de::Error::custom(format!("{text:?} bukan kode bangsa")))
    }
}

/// Bangsa tiap pemain di satu laga, menurut nomor pemain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Lineup(pub [Code; SEATS]);

impl Lineup {
    /// Semua pemain memakai bangsa umum.
    pub const GENERIC: Self = Self([Code::GENERIC; SEATS]);

    #[must_use]
    pub fn new(codes: &[Code]) -> Self {
        Self(std::array::from_fn(|seat| codes.get(seat).copied().unwrap_or_default()))
    }

    /// Bangsa yang ikut bermain, tanpa ganda, menurut urutan pemain. Urutan ini menentukan nomor unit.
    #[must_use]
    pub fn distinct(&self) -> Vec<Code> {
        let mut found = Vec::new();
        for code in self.0.iter().copied().filter(|code| !code.is_generic()) {
            if !found.contains(&code) {
                found.push(code);
            }
        }
        found
    }
}

/// Tingkat kelengkapan §7.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    A,
    B,
    C,
}

/// Gaya main untuk saringan di menu (`BGS-2`) dan untuk bot (`BOT-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    Maritime,
    Cavalry,
    Defensive,
    Trade,
    Science,
    Industry,
}

impl Style {
    pub const ALL: [Self; 6] =
        [Self::Maritime, Self::Cavalry, Self::Defensive, Self::Trade, Self::Science, Self::Industry];

    /// Kunci teksnya.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Maritime => "style-maritime",
            Self::Cavalry => "style-cavalry",
            Self::Defensive => "style-defensive",
            Self::Trade => "style-trade",
            Self::Science => "style-science",
            Self::Industry => "style-industry",
        }
    }
}

/// Isinya sudah diperiksa atau belum (`BGS-15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Status {
    #[default]
    Draft,
    Final,
}

/// Tambahan terhadap stat kelas, dalam persen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Edge {
    pub hp: i32,
    pub attack: i32,
    pub cost: i32,
    pub time: i32,
}

impl Edge {
    /// Dua tambahan dari kategori yang berbeda dikalikan (`TMP-1`).
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        const fn both(a: i32, b: i32) -> i32 {
            ((100 + a) * (100 + b) + 50) / 100 - 100
        }
        Self {
            hp: both(self.hp, other.hp),
            attack: both(self.attack, other.attack),
            cost: both(self.cost, other.cost),
            time: both(self.time, other.time),
        }
    }

    fn validate(self, item: &str) -> Result<(), DataError> {
        for (field, value) in [("hp", self.hp), ("attack", self.attack), ("cost", self.cost), ("time", self.time)] {
            in_range(item, field, value, -75, 1_000)?;
        }
        Ok(())
    }
}

/// Unit khas (`BGS-6`). Yang tidak ditulis mengikuti unit umum kelasnya di zaman yang sama.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeUnit {
    pub id: String,
    pub class: UnitClass,
    /// Hanya bisa dilatih di zaman ini.
    pub ages: (u8, u8),
    /// Rangka dan bagian badannya di resep seni.
    pub rig: String,
    pub parts: Vec<String>,
    pub status: Status,
    pub sources: Vec<String>,
    /// Rekaan untuk zaman 10, ditulis jelas di Pustaka.
    #[serde(default)]
    pub fiction: bool,
    /// Unit umum yang ditiru kalau bukan unit utama kelasnya.
    #[serde(default)]
    pub like: String,
    #[serde(default)]
    pub edge: Edge,
    #[serde(default)]
    pub tune: Tune,
    #[serde(default)]
    pub missile: Option<Missile>,
    #[serde(default)]
    pub at: Vec<BuildingKind>,
    #[serde(default)]
    pub heal: Option<Heal>,
    #[serde(default)]
    pub supply: Option<i32>,
    #[serde(default)]
    pub hold: Option<Hold>,
    #[serde(default)]
    pub travel: Option<Travel>,
    #[serde(default)]
    pub knack: Knack,
    #[serde(default)]
    pub traits: Vec<Boon>,
}

/// Peran tokoh (`BGS-8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Commander,
    Explorer,
    Scholar,
    Builder,
    Diplomat,
}

impl Role {
    pub const ALL: [Self; 5] = [Self::Commander, Self::Explorer, Self::Scholar, Self::Builder, Self::Diplomat];

    /// Kunci teksnya.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Commander => "role-commander",
            Self::Explorer => "role-explorer",
            Self::Scholar => "role-scholar",
            Self::Builder => "role-builder",
            Self::Diplomat => "role-diplomat",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeroDef {
    pub id: String,
    pub role: Role,
    pub age: u8,
    /// Tahun wafat, atau `None` untuk tokoh legenda (`BGS-11`).
    pub died: Option<i32>,
    pub status: Status,
    pub sources: Vec<String>,
    #[serde(default)]
    pub rig: String,
    #[serde(default)]
    pub parts: Vec<String>,
    /// Kelas badannya kalau bukan kelas bawaan perannya, misalnya komandan berkuda.
    #[serde(default)]
    pub class: Option<UnitClass>,
    #[serde(default)]
    pub missile: Missile,
    #[serde(default)]
    pub tune: Tune,
}

/// Landmark (`BGS-7`), satu per bangsa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandmarkDef {
    pub id: String,
    /// Zaman paling awal.
    pub age: u8,
    /// Resep modelnya.
    pub recipe: String,
    /// Situs ibadah yang masih dipakai: tidak bisa diserang, direbut, atau dihancurkan, juga selama
    /// dibangun (`BGS-13`).
    #[serde(default)]
    pub sacred: bool,
    pub status: Status,
    pub sources: Vec<String>,
}

/// Bangunan khas yang menggantikan satu bangunan umum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeBuilding {
    pub id: String,
    pub replaces: BuildingKind,
    /// Zaman pemakainya. Di luar itu bangunannya kembali ke bentuk umum.
    #[serde(default = "every_age")]
    pub ages: (u8, u8),
    /// Hanya yang pertama didirikan sepanjang laga. Berikutnya memakai bentuk umum.
    #[serde(default)]
    pub single: bool,
    pub recipe: String,
    pub status: Status,
    pub sources: Vec<String>,
    #[serde(default)]
    pub boost: Option<FieldBoost>,
    /// Radius suplai, petak.
    #[serde(default)]
    pub supply: i32,
    /// Pekerjaan yang dikerjakan sekaligus. 0 berarti satu.
    #[serde(default)]
    pub lanes: u8,
    /// Yang menyangkut bangunannya berlaku di bangunan ini saja. Yang lain, misalnya pangkat prajurit
    /// atau biaya tukar, terasa di seluruh negeri selama satu bangunan ini berdiri.
    #[serde(default)]
    pub traits: Vec<Boon>,
}

pub(crate) const fn every_age() -> (u8, u8) {
    (1, GameData::AGES)
}

/// Kategori objek khas (`BGS-9`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeirloomKind {
    Economy,
    Food,
    Military,
    Science,
    Culture,
    Technology,
}

impl HeirloomKind {
    pub const ALL: [Self; 6] =
        [Self::Economy, Self::Food, Self::Military, Self::Science, Self::Culture, Self::Technology];

    /// Kunci teksnya.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Economy => "heirloom-economy",
            Self::Food => "heirloom-food",
            Self::Military => "heirloom-military",
            Self::Science => "heirloom-science",
            Self::Culture => "heirloom-culture",
            Self::Technology => "heirloom-technology",
        }
    }
}

/// Objek khas: benda atau hasil bumi yang muncul di ibu kota.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeirloomDef {
    pub id: String,
    pub category: HeirloomKind,
    #[serde(default = "second_age")]
    pub age: u8,
    #[serde(default)]
    pub recipe: String,
    pub status: Status,
    pub sources: Vec<String>,
}

const fn second_age() -> u8 {
    2
}

/// Satu bangsa, sesuai §13.1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NationDef {
    pub code: Code,
    /// Salah satu kit di `kits.ron` (`BGS-17`).
    pub kit: String,
    pub level: Level,
    pub styles: Vec<Style>,
    /// Kekuatan utama.
    pub bonuses: Vec<Boon>,
    /// Bonus tambahan tingkat B dan A.
    #[serde(default)]
    pub extras: Vec<Boon>,
    pub units: Vec<NativeUnit>,
    pub heroes: Vec<HeroDef>,
    pub landmark: LandmarkDef,
    #[serde(default)]
    pub buildings: Vec<NativeBuilding>,
    pub goods: Vec<HeirloomDef>,
    /// Program AI-nya sendiri, hanya di tingkat A (§7.2).
    #[serde(default)]
    pub program: Option<ProgramDef>,
    /// Alasan pemilihan kalau sebuah warisan diklaim beberapa bangsa (`BGS-5`).
    pub shared_heritage: Option<String>,
}

/// Asal satu kekuatan bangsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Kekuatan utamanya, yang diperbesar landmark (`BGS-7`).
    Main,
    Heirloom,
    Other,
}

/// Satu benda khas bangsa, apa pun jenisnya.
#[derive(Debug, Clone, Copy)]
pub struct Item<'a> {
    pub id: &'a str,
    pub status: Status,
    pub sources: &'a [String],
}

impl NationDef {
    /// Semua item khasnya: unit, tokoh, landmark, bangunan, dan objek.
    pub fn items(&self) -> impl Iterator<Item = Item<'_>> {
        let landmark = Item { id: &self.landmark.id, status: self.landmark.status, sources: &self.landmark.sources };
        let units = self.units.iter().map(|it| Item { id: &it.id, status: it.status, sources: &it.sources });
        let heroes = self.heroes.iter().map(|it| Item { id: &it.id, status: it.status, sources: &it.sources });
        let buildings = self.buildings.iter().map(|it| Item { id: &it.id, status: it.status, sources: &it.sources });
        let goods = self.goods.iter().map(|it| Item { id: &it.id, status: it.status, sources: &it.sources });
        units.chain(heroes).chain([landmark]).chain(buildings).chain(goods)
    }

    /// Semua kekuatannya di laga: utama, tambahan, objek khas, lalu sifat bangunan yang terasa di seluruh
    /// negeri. Disertai asalnya dan sejak zaman berapa berlaku.
    #[must_use]
    pub fn powers(&self, heirlooms: &[(HeirloomKind, Vec<Boon>)]) -> Vec<(Boon, Origin, u8)> {
        let main = self.bonuses.iter().map(|boon| (boon.clone(), Origin::Main, 1));
        let extra = self.extras.iter().map(|boon| (boon.clone(), Origin::Other, 1));
        let gifts = self.goods.iter().flat_map(|good| {
            let boons = heirlooms.iter().filter(|(kind, _)| *kind == good.category).flat_map(|(_, boons)| boons);
            boons.map(|boon| (boon.clone(), Origin::Heirloom, good.age))
        });
        let taught = self.buildings.iter().flat_map(|building| {
            building.traits.iter().filter(|boon| !boon.effect.is_sited()).map(|boon| {
                let standing = When::PerBuilding { kinds: vec![building.replaces], every: 1, max: 1 };
                let ages = When::AgeRange(building.ages.0, building.ages.1);
                let when = boon.when.parts().cloned().chain([standing, ages]).collect();
                (Boon { when: When::All(when), ..boon.clone() }, Origin::Other, 1)
            })
        });
        main.chain(extra).chain(gifts).chain(taught).collect()
    }

    /// Kekuatan utamanya berupa kekebalan atau aturan khusus, jadi tidak bisa dikali (`BGS-7`).
    #[must_use]
    pub fn is_fixed(&self) -> bool {
        !self.bonuses.iter().any(|boon| boon.effect.has_amount())
    }

    /// Unit khas dan tokoh sebagai unit sungguhan, satu untuk tiap zaman.
    fn recruits(&self, nation: u8, data: &GameData) -> Result<Vec<UnitDef>, DataError> {
        let mut out = Vec::new();
        for unit in &self.units {
            check_ages(&unit.id, unit.ages)?;
            for age in unit.ages.0..=unit.ages.1 {
                let base = if unit.like.is_empty() {
                    data.unit_in_line(unit.class, age).filter(|_| unit.class.has_line())
                } else {
                    data.unit_index(&unit.like)
                };
                let Some(base) = base.map(|index| &data.units[usize::from(index)]) else {
                    return invalid(&unit.id, "tidak punya unit umum untuk ditiru, tulis namanya di like");
                };
                out.push(unit.enlist(nation, age, base, data));
            }
        }
        for hero in &self.heroes {
            out.push(hero.enlist(nation, data)?);
        }
        Ok(out)
    }

    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        let name = self.code.as_str();
        if self.code.is_generic() {
            return invalid("bangsa", "tanpa kode");
        }
        if !data.kits.iter().any(|kit| kit.id == self.kit) {
            return invalid(name, format!("kit budaya {:?} tidak ada di kits.ron", self.kit));
        }
        if self.styles.is_empty() || self.bonuses.is_empty() {
            return invalid(name, "gaya main dan kekuatan utama wajib diisi");
        }
        self.check_level(name)?;
        let prefix = format!("{}_", name.to_ascii_lowercase());
        for item in self.items() {
            let own = item.id.strip_prefix(&prefix).is_some_and(|rest| !rest.is_empty());
            if !own || !item.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
                return invalid(
                    item.id,
                    format!("ID item {name} harus diawali {prefix:?} dan berhuruf kecil (DATA-1)"),
                );
            }
            if item.status == Status::Final && item.sources.len() < 2 {
                return invalid(item.id, "berstatus Final tanpa dua sumber (DATA-4)");
            }
        }
        super::unique(&format!("item {name}"), self.items().map(|item| item.id))?;
        if let Some(program) = &self.program {
            if !program.id.starts_with(&prefix) || self.items().any(|item| item.id == program.id) {
                return invalid(&program.id, format!("ID program {name} harus diawali {prefix:?} dan tidak kembar"));
            }
            program.validate(data)?;
        }
        for hero in &self.heroes {
            in_range(&hero.id, "zaman", hero.age.into(), 1, GameData::AGES.into())?;
            if let Some(year) = hero.died.filter(|year| REFERENCE_YEAR - year < AT_REST) {
                return invalid(&hero.id, format!("wafat tahun {year}, kurang dari {AT_REST} tahun lalu (BGS-11)"));
            }
        }
        in_range(&self.landmark.id, "zaman", self.landmark.age.into(), 1, GameData::AGES.into())?;
        for good in &self.goods {
            in_range(&good.id, "zaman", good.age.into(), 1, GameData::AGES.into())?;
        }
        for building in &self.buildings {
            check_ages(&building.id, building.ages)?;
            in_range(&building.id, "supply", building.supply, 0, 30)?;
            in_range(&building.id, "lanes", building.lanes.into(), 0, 4)?;
            building.boost.as_ref().map_or(Ok(()), |boost| boost.validate(&building.id))?;
            in_range(&building.id, "jumlah sifat", building.traits.len() as i32, 0, MAX_POWERS as i32)?;
        }
        // Yang tidak dipilih tidak boleh tetap terasa, jadi sifatnya harus melekat di bangunannya sendiri.
        let lent = |own: &NativeBuilding| !own.single && own.traits.iter().all(|boon| boon.effect.is_sited());
        if self.follows(super::RuleId::BorrowedBuilding)
            && (self.buildings.len() < 2 || !self.buildings.iter().all(lent))
        {
            return invalid(
                name,
                "BorrowedBuilding butuh minimal dua bangunan khas yang sifatnya hanya di bangunannya",
            );
        }
        for (index, building) in self.buildings.iter().enumerate() {
            let twin = self.buildings[..index].iter().find(|other| {
                other.replaces == building.replaces
                    && other.ages.0 <= building.ages.1
                    && building.ages.0 <= other.ages.1
            });
            if let Some(twin) = twin {
                return invalid(&building.id, format!("menggantikan bangunan yang sama dengan {}", twin.id));
            }
        }
        // Syarat dan efeknya boleh menyebut unit khas bangsa ini sendiri.
        let mut own = GameData { units: data.units.clone(), ..data.hollow() };
        own.units.extend(self.recruits(0, data)?);
        for unit in &own.units[data.units.len()..] {
            unit.validate(&own)?;
        }
        in_range(name, "jumlah kekuatan", self.powers(&data.rules.heirlooms).len() as i32, 1, MAX_POWERS as i32)?;
        self.bonuses.iter().chain(&self.extras).try_for_each(|boon| boon.validate(name, Bearer::Nation, &own))?;
        for building in &self.buildings {
            building.traits.iter().try_for_each(|boon| boon.validate(&building.id, Bearer::Building, &own))?;
        }
        Ok(())
    }

    /// Isi minimal tiap tingkat (§7.2). `BGS-3`: tingkat menambah variasi, bukan kekuatan.
    fn check_level(&self, name: &str) -> Result<(), DataError> {
        let (extras, units, heroes, buildings, goods) = match self.level {
            Level::A => (2, 5, 3, 2, 2),
            Level::B => (1, 3, 2, 1, 1),
            Level::C => (0, 1, 1, 0, 1),
        };
        for (what, have, need) in [
            ("bonus tambahan", self.extras.len(), extras),
            ("unit khas", self.units.len(), units),
            ("tokoh", self.heroes.len(), heroes),
            ("bangunan khas", self.buildings.len(), buildings),
            ("objek khas", self.goods.len(), goods),
        ] {
            if have < need {
                return invalid(name, format!("tingkat {:?} butuh {need} {what}, baru ada {have}", self.level));
            }
        }
        if (self.level == Level::A) != self.program.is_some() {
            return invalid(name, "program AI sendiri hanya untuk tingkat A, dan wajib di sana (§7.2)");
        }
        if self.level == Level::C && !self.extras.is_empty() {
            return invalid(name, "tingkat C tidak punya bonus tambahan (§7.2)");
        }
        Ok(())
    }
}

impl NativeUnit {
    fn enlist(&self, nation: u8, age: u8, base: &UnitDef, data: &GameData) -> UnitDef {
        let natives = &data.rules.natives;
        let inborn = natives.traits.iter().filter(|(class, _)| *class == self.class).flat_map(|(_, boons)| boons);
        let ship = self.class == UnitClass::Nav && base.hold.is_none();
        UnitDef {
            id: variant(&self.id, age, self.ages.0),
            label: self.id.clone(),
            nation: Some(nation),
            until: self.ages.1,
            class: self.class,
            age,
            tune: self.tune.over(&base.tune),
            edge: natives.edge.with(self.edge),
            missile: self.missile.unwrap_or(base.missile),
            at: if self.at.is_empty() { base.at.clone() } else { self.at.clone() },
            replaces: String::new(),
            heal: self.heal.or(base.heal),
            supply: self.supply.unwrap_or(base.supply),
            hold: self.hold.clone().or_else(|| base.hold.clone()).or_else(|| ship.then(|| natives.hold.clone())),
            travel: self.travel.unwrap_or(base.travel),
            trades: if ship { natives.trades } else { base.trades },
            knack: self.knack,
            traits: inborn.chain(&self.traits).cloned().collect(),
            side: false,
            offered: true,
            ..base.clone()
        }
    }
}

/// ID unit per zaman. Zaman pertamanya memakai ID itemnya sendiri.
fn variant(id: &str, age: u8, first: u8) -> String {
    if age == first { id.to_owned() } else { format!("{id}@{age}") }
}

impl HeroDef {
    fn enlist(&self, nation: u8, data: &GameData) -> Result<UnitDef, DataError> {
        let heroes = &data.rules.heroes;
        let Some(role) = heroes.roles.iter().find(|role| role.role == self.role) else {
            return invalid(&self.id, format!("peran {:?} tidak ada di rules.ron", self.role));
        };
        let class = self.class.unwrap_or(role.class);
        Ok(UnitDef {
            label: self.id.clone(),
            nation: Some(nation),
            role: Some(self.role),
            until: GameData::AGES,
            tune: self.tune,
            edge: heroes.edge,
            missile: self.missile,
            at: heroes.at.clone(),
            traits: role.passive.clone(),
            ..UnitDef::plain(self.id.clone(), class, self.age)
        })
    }
}

impl GameData {
    /// Data ini tanpa isi yang besar, untuk memeriksa satu bangsa.
    fn hollow(&self) -> Self {
        Self { units: Vec::new(), nations: Vec::new(), roster: Vec::new(), ..self.clone() }
    }

    /// Data untuk satu laga: hanya bangsa yang ikut bermain, dan unit mereka mendapat nomor (`TEK-19`).
    ///
    /// Semua yang memakai data laga harus melewati ini dengan susunan yang sama, karena nomor unitnya
    /// mengikuti urutan pemain. Bangsa yang datanya tidak ada diperlakukan sebagai bangsa umum.
    #[must_use]
    pub fn joined(&self, lineup: &Lineup) -> Self {
        let find = |code: Code| self.nations.iter().find(|nation| nation.code == code);
        let nations: Vec<NationDef> = lineup.distinct().into_iter().filter_map(find).cloned().collect();
        let mut data = Self { nations: Vec::new(), ..self.clone() };
        for (index, nation) in nations.iter().enumerate() {
            let recruits = nation.recruits(index as u8, self).expect("validator sudah memeriksa unit bangsa ini");
            data.units.extend(recruits);
        }
        data.nations = nations;
        data
    }

    /// Data umum tanpa isi bangsa. Bangsanya dimuat terpisah, sesuai laga (`TEK-19`).
    #[must_use]
    pub fn core(&self) -> Self {
        Self { nations: Vec::new(), ..self.clone() }
    }

    /// Menambah satu bangsa dari paketnya sendiri. Paket yang tidak cocok dengan data umumnya ditolak.
    pub fn enlist(&mut self, pack: &[u8]) -> Result<(), DataError> {
        let nation = NationDef::decode(pack)?;
        let known = self.roster.iter().find(|card| card.code == nation.code);
        if known.is_none_or(|card| card.pack != crate::fingerprint(pack)) {
            return invalid(nation.code.as_str(), "paketnya dari versi permainan yang lain");
        }
        nation.validate(self)?;
        self.nations.retain(|known| known.code != nation.code);
        self.nations.push(nation);
        sort_by_key(&mut self.nations, |nation| nation.code);
        Ok(())
    }

    #[must_use]
    pub fn nation(&self, code: Code) -> Option<&NationDef> {
        self.nations.iter().find(|nation| nation.code == code)
    }

    /// Tempat bangsa ini di data laga.
    #[must_use]
    pub fn nation_index(&self, code: Code) -> Option<u8> {
        self.nations.iter().position(|nation| nation.code == code).map(|index| index as u8)
    }

    /// Bentuk satu bangunan milik bangsa ini di zaman ini.
    #[must_use]
    pub fn native_building(&self, nation: Option<u8>, kind: BuildingKind, age: u8) -> Option<&NativeBuilding> {
        let nation = self.nations.get(usize::from(nation?))?;
        nation.buildings.iter().find(|it| it.replaces == kind && (it.ages.0..=it.ages.1).contains(&age))
    }

    /// Landmark atau bangunan pengganti bangsa ini untuk satu jenis bangunan, kalau ada.
    #[must_use]
    pub fn own_building(&self, nation: u8, kind: BuildingKind, age: u8) -> Option<&str> {
        if kind == BuildingKind::Landmark {
            return self.nations.get(usize::from(nation)).map(|nation| nation.landmark.id.as_str());
        }
        self.native_building(Some(nation), kind, age).map(|native| native.id.as_str())
    }

    /// Bangunan khas ini hanya untuk yang pertama didirikan.
    #[must_use]
    pub fn is_single(&self, nation: Option<u8>, kind: BuildingKind, age: u8) -> bool {
        self.native_building(nation, kind, age).is_some_and(|native| native.single)
    }

    /// Bangunan khas ini bisa juga didirikan dalam bentuk umumnya: hanya untuk yang pertama, atau pinjaman
    /// yang tidak dipilih (`BorrowedBuilding`).
    #[must_use]
    pub fn may_be_plain(&self, nation: u8, kind: BuildingKind, age: u8) -> bool {
        let borrows = || self.nations[usize::from(nation)].follows(super::RuleId::BorrowedBuilding);
        self.is_single(Some(nation), kind, age) || self.native_building(Some(nation), kind, age).is_some() && borrows()
    }

    /// Kunci teks dan rupa sebuah bangunan.
    #[must_use]
    pub fn building_key(&self, nation: Option<u8>, kind: BuildingKind, age: u8) -> String {
        let general = || format!("building-{}", self.building(kind).map_or(kind.id(), |def| def.name_at(age)));
        nation.and_then(|nation| self.own_building(nation, kind, age)).map_or_else(general, str::to_owned)
    }
}

impl NativeBuilding {
    /// Bangunan umum dengan perubahan bangsa ini.
    #[must_use]
    pub fn applied(&self, base: &BuildingDef) -> BuildingDef {
        BuildingDef {
            boost: self.boost.clone().or_else(|| base.boost.clone()),
            supply: self.supply.max(base.supply),
            lanes: self.lanes.max(base.lanes),
            traits: base
                .traits
                .iter()
                .chain(self.traits.iter().filter(|boon| boon.effect.is_sited()))
                .cloned()
                .collect(),
            ..base.clone()
        }
    }
}

impl NationDef {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        postcard::from_bytes(bytes).map_err(DataError::Binary)
    }

    /// Ringkasannya untuk menu.
    #[must_use]
    pub fn card(&self) -> NationCard {
        NationCard {
            code: self.code,
            kit: self.kit.clone(),
            level: self.level,
            styles: self.styles.clone(),
            pack: crate::fingerprint(&self.encode()),
        }
    }

    /// Memakai satu aturan khusus (`BGS-19`).
    #[must_use]
    pub fn follows(&self, rule: super::RuleId) -> bool {
        let boons = self.bonuses.iter().chain(&self.extras);
        boons.chain(self.buildings.iter().flat_map(|it| &it.traits)).any(|boon| boon.effect == Effect::Rule(rule))
    }
}

/// Yang perlu diketahui menu tentang satu bangsa sebelum paketnya dimuat (`BGS-2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NationCard {
    pub code: Code,
    pub kit: String,
    pub level: Level,
    pub styles: Vec<Style>,
    /// Sidik paketnya. Simpanan memeriksa data umum, jadi lewat ini isi bangsa ikut terperiksa.
    pub pack: u64,
}

/// Satu dari 23 kit budaya (`BGS-17`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitDef {
    pub id: String,
    pub region: Region,
}

/// Wilayah untuk saringan di menu (`BGS-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Region {
    Asia,
    Africa,
    Europe,
    Americas,
    Oceania,
}

impl Region {
    pub const ALL: [Self; 5] = [Self::Asia, Self::Africa, Self::Europe, Self::Americas, Self::Oceania];

    /// Kunci teksnya.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Asia => "region-asia",
            Self::Africa => "region-africa",
            Self::Europe => "region-europe",
            Self::Americas => "region-americas",
            Self::Oceania => "region-oceania",
        }
    }
}

/// Templat unit khas (`BGS-6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeRules {
    pub edge: Edge,
    /// Sifat bawaan tiap kelas.
    pub traits: Vec<(UnitClass, Vec<Boon>)>,
    /// Muatan dan hasil dagang kapal khas.
    pub hold: Hold,
    pub trades: i32,
    /// Pesawat kecil yang bisa menumpang di satu kendaraan.
    pub perch: u8,
    /// Detik tanpa bertempur sebelum dihitung beristirahat.
    pub rest_seconds: i32,
    /// Petak paling sedikit untuk satu hutan yang utuh.
    pub grove_cells: i32,
    /// Unit yang bekerja tanpa diperintah mencari pekerjaan sejauh ini, petak.
    pub errand_tiles: i32,
    /// Kota sedekat ini dari tepi sungai dihitung kota sungai, petak.
    pub river_tiles: i32,
}

/// Kemampuan aktif tokoh (`BGS-8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ability {
    /// Unit kawan di sekitar bergerak lebih cepat.
    Rally { percent: i32, tiles: i32, seconds: i32 },
    /// Membuka kabut di satu tempat.
    Survey { tiles: i32, seconds: i32 },
    /// Memotong riset yang sedang berjalan.
    Insight { seconds: i32 },
    /// Memulihkan bangunan di sekitar.
    Restore { percent: i32, tiles: i32 },
    /// Semua pertempuran di sekitar berhenti.
    Truce { tiles: i32, seconds: i32 },
}

impl Ability {
    /// Kunci teksnya.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Rally { .. } => "ability-rally",
            Self::Survey { .. } => "ability-survey",
            Self::Insight { .. } => "ability-insight",
            Self::Restore { .. } => "ability-restore",
            Self::Truce { .. } => "ability-truce",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleDef {
    pub role: Role,
    /// Kelas badannya kalau tokohnya tidak menyebut kelas lain.
    pub class: UnitClass,
    pub passive: Vec<Boon>,
    pub ability: Ability,
    /// Jeda antara dua pemakaian, detik.
    pub wait: i32,
}

/// Aturan tokoh (`BGS-8`, `TMP-6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeroRules {
    /// Yang aktif sekaligus per pemain.
    pub limit: u8,
    pub return_seconds: i32,
    pub edge: Edge,
    pub at: Vec<BuildingKind>,
    pub roles: Vec<RoleDef>,
}

/// Aturan landmark (`BGS-7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandmarkRules {
    /// Kekuatan utama bangsa bertambah sekian persen.
    pub power_percent: i32,
    /// Gantinya kalau kekuatannya tidak bisa dikali: pendapatan kota tempat landmark berdiri, persen.
    pub city_percent: i32,
}

/// Milisi (`TMP-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MilitiaRules {
    pub hp_percent: i32,
    /// Bubar setelah sekian detik tanpa lawan.
    pub seconds: i32,
}

/// Bangunan yang bisa berpindah (`MovableCity`, §7.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NomadRules {
    /// Bangunan lain ditulis di bonus bangsanya: `Rule(MovableCity)` dengan syarat `Near([Ranch], 0)`.
    pub kinds: Vec<BuildingKind>,
    pub pack_seconds: i32,
    pub pitch_seconds: i32,
    /// Jarak paling dekat ke kota lain saat dipasang lagi, petak.
    pub apart: i32,
    /// Unit umum yang mengangkutnya.
    pub cart: String,
}

/// Ladang di danau dan sungai (`LakeFarm`, §7.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LakeRules {
    pub terrain: Vec<Terrain>,
    /// Hasil dasarnya dibanding padang rumput, persen.
    pub percent: i32,
    /// Perairan yang tersambung ke laut dalam seluas ini airnya asin, petak.
    pub sea_cells: i32,
}

impl LakeRules {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = "rules.ron lakes";
        in_range(item, "percent", self.percent, 1, 300)?;
        in_range(item, "sea_cells", self.sea_cells, 1, 65_536)
    }
}

/// Jalan yang muncul sendiri (`AutoRoads`, §7.7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadRules {
    /// Jeda setelah bangunannya jadi.
    pub delay_seconds: i32,
    /// Panjang jalan ke empat penjuru dari tepi kota, petak.
    pub street_tiles: i32,
    /// Tambahan kecepatan pemilik jalan dan sekutunya, persen.
    pub speed_percent: i32,
    /// Bangunan yang disambungkan ke kota terdekat.
    pub joins: Vec<BuildingKind>,
}

impl RoadRules {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = "rules.ron roads";
        in_range(item, "delay_seconds", self.delay_seconds, 0, 600)?;
        in_range(item, "street_tiles", self.street_tiles, 0, 40)?;
        in_range(item, "speed_percent", self.speed_percent, 0, 60)
    }
}

impl NomadRules {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        let item = "rules.ron nomads";
        in_range(item, "pack_seconds", self.pack_seconds, 1, 120)?;
        in_range(item, "pitch_seconds", self.pitch_seconds, 1, 120)?;
        in_range(item, "apart", self.apart, 5, 60)?;
        if data.unit_index(&self.cart).is_none() {
            return invalid(item, format!("unit {:?} tidak ada", self.cart));
        }
        Ok(())
    }
}

impl NativeRules {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        let item = "rules.ron natives";
        self.edge.validate(item)?;
        self.hold.validate(item)?;
        in_range(item, "trades", self.trades, 0, 1_000)?;
        in_range(item, "rest_seconds", self.rest_seconds, 1, 120)?;
        in_range(item, "grove_cells", self.grove_cells, 1, 1_000)?;
        in_range(item, "errand_tiles", self.errand_tiles, 1, 60)?;
        in_range(item, "river_tiles", self.river_tiles, 0, 30)?;
        self.traits.iter().flat_map(|(_, boons)| boons).try_for_each(|boon| boon.validate(item, Bearer::Unit, data))
    }
}

impl HeroRules {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        let item = "rules.ron heroes";
        in_range(item, "limit", self.limit.into(), 1, 10)?;
        in_range(item, "return_seconds", self.return_seconds, 1, 600)?;
        self.edge.validate(item)?;
        if self.at.is_empty() {
            return invalid(item, "tokoh tidak punya tempat latih");
        }
        super::unique("peran", self.roles.iter().map(|role| role.role))?;
        if let Some(missing) = Role::ALL.iter().find(|role| !self.roles.iter().any(|def| def.role == **role)) {
            return invalid(item, format!("peran {missing:?} belum punya data"));
        }
        for role in &self.roles {
            in_range(item, "wait", role.wait, 1, 600)?;
            role.passive.iter().try_for_each(|boon| boon.validate(item, Bearer::Unit, data))?;
        }
        Ok(())
    }
}
