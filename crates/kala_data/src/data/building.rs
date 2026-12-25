use super::unit::yes;
use super::{Cost, DataError, Deposit, Hold, Resource, UnitClass, in_range, invalid};
use serde::{Deserialize, Serialize};

/// Bangunan umum §4.5 yang sudah ada di permainan. Urutannya menjadi nomor di snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BuildingKind {
    TownCenter,
    House,
    Farm,
    HuntersLodge,
    LumberCamp,
    Mine,
    Barracks,
    ArcheryRange,
    Stable,
    Ranch,
    Reservoir,
    Tower,
    Wall,
    Market,
    Plantation,
    University,
    SiegeWorkshop,
    CultureHall,
}

impl BuildingKind {
    pub const ALL: [Self; 18] = [
        Self::TownCenter,
        Self::House,
        Self::Farm,
        Self::HuntersLodge,
        Self::LumberCamp,
        Self::Mine,
        Self::Barracks,
        Self::ArcheryRange,
        Self::Stable,
        Self::Ranch,
        Self::Reservoir,
        Self::Tower,
        Self::Wall,
        Self::Market,
        Self::Plantation,
        Self::University,
        Self::SiegeWorkshop,
        Self::CultureHall,
    ];

    /// Kunci untuk teks dan aset, misalnya `town-center`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::TownCenter => "town-center",
            Self::House => "house",
            Self::Farm => "farm",
            Self::HuntersLodge => "hunters-lodge",
            Self::LumberCamp => "lumber-camp",
            Self::Mine => "mine",
            Self::Barracks => "barracks",
            Self::ArcheryRange => "archery-range",
            Self::Stable => "stable",
            Self::Ranch => "ranch",
            Self::Reservoir => "reservoir",
            Self::Tower => "tower",
            Self::Wall => "wall",
            Self::Market => "market",
            Self::Plantation => "plantation",
            Self::University => "university",
            Self::SiegeWorkshop => "siege-workshop",
            Self::CultureHall => "culture-hall",
        }
    }
}

/// Cara lahan dipakai, untuk mencari pengali hasilnya di `terrain.ron`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LandUse {
    Farm,
    Ranch,
    Plantation,
}

/// Asal hasil sebuah bangunan ekonomi.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Source {
    #[default]
    None,
    /// Tidak pernah habis. Pekerja berada di dalam lahannya dan lahannya bisa dilewati.
    Land(Resource, LandUse),
    /// Tidak pernah habis, dikerjakan dari dalam bangunan.
    Indoor(Resource),
    /// Diambil dari deposit di sekitar bangunan.
    Deposits(Vec<Deposit>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingAttack {
    pub attack: i32,
    pub cooldown: i32,
    /// Seperseribu petak, dari tepi bangunan.
    pub range: i32,
}

/// Bonus hasil untuk lahan di sekitar, misalnya Waduk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldBoost {
    pub land: LandUse,
    pub radius: i32,
    pub percent: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingDef {
    pub kind: BuildingKind,
    pub age: u8,
    pub cost: Cost,
    /// Sisi bangunan dalam petak.
    pub size: u8,
    pub hp: i32,
    #[serde(default)]
    pub armor: i32,
    /// Detik kalau dikerjakan satu pekerja.
    pub build_seconds: i32,
    pub sight: i32,
    #[serde(default)]
    pub housing: i32,
    /// Jumlah pekerja yang bisa ditempatkan.
    #[serde(default)]
    pub workers: u8,
    #[serde(default)]
    pub source: Source,
    #[serde(default)]
    pub trains: Vec<UnitClass>,
    #[serde(default)]
    pub attack: Option<BuildingAttack>,
    #[serde(default)]
    pub boost: Option<FieldBoost>,
    /// Garnisun (`TMP-7`).
    #[serde(default)]
    pub hold: Option<Hold>,
    /// Petak yang ditambahkan ke wilayah kota terdekat (§4.5).
    #[serde(default)]
    pub territory: i32,
    /// `false` untuk bangunan yang tidak bisa didirikan pemain di versi ini.
    #[serde(default = "yes")]
    pub offered: bool,
}

impl BuildingDef {
    /// Lahan terbuka tidak menghalangi jalan.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self.source, Source::Land(..))
    }

    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let name = self.kind.id();
        in_range(name, "zaman", self.age.into(), 1, 10)?;
        in_range(name, "size", self.size.into(), 1, 5)?;
        in_range(name, "hp", self.hp, 1, 100_000)?;
        in_range(name, "armor", self.armor, 0, 1_000)?;
        in_range(name, "build_seconds", self.build_seconds, 1, 600)?;
        in_range(name, "sight", self.sight, 1, 20)?;
        in_range(name, "housing", self.housing, 0, 200)?;
        in_range(name, "territory", self.territory, 0, 10)?;
        in_range(name, "workers", self.workers.into(), 0, 20)?;
        self.hold.as_ref().map_or(Ok(()), |hold| hold.validate(name))?;
        if let Some(attack) = self.attack {
            in_range(name, "attack", attack.attack, 1, 10_000)?;
            in_range(name, "cooldown", attack.cooldown, 1, 600)?;
            in_range(name, "range", attack.range, 1, 20_000)?;
        }
        if (self.workers > 0) != (self.source != Source::None) {
            return invalid(name, "pekerja dan asal hasil harus diisi berpasangan");
        }
        self.cost.validate(name)
    }
}
