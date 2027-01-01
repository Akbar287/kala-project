use super::unit::yes;
use super::{Boon, Cost, DataError, Deposit, Heal, Hold, Resource, RuleId, Terrain, UnitClass, in_range, invalid};
use serde::{Deserialize, Serialize};

/// Menulis enum beserta daftar dan kunci teksnya dari satu tabel, supaya tidak ada yang tertinggal.
macro_rules! building_kinds {
    ($($kind:ident => $id:literal,)+) => {
        /// Bangunan umum §4.5 yang sudah ada di permainan. Urutannya menjadi nomor di snapshot, jadi
        /// yang baru ditambah di belakang.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum BuildingKind {
            $($kind,)+
        }

        impl BuildingKind {
            pub const ALL: [Self; [$($id),+].len()] = [$(Self::$kind),+];

            /// Kunci untuk teks dan aset, misalnya `town-center`.
            #[must_use]
            pub const fn id(self) -> &'static str {
                match self {
                    $(Self::$kind => $id,)+
                }
            }
        }
    };
}

building_kinds! {
    TownCenter => "town-center",
    House => "house",
    Farm => "farm",
    HuntersLodge => "hunters-lodge",
    LumberCamp => "lumber-camp",
    Mine => "mine",
    Barracks => "barracks",
    ArcheryRange => "archery-range",
    Stable => "stable",
    Ranch => "ranch",
    Reservoir => "reservoir",
    Tower => "tower",
    Wall => "wall",
    Market => "market",
    Plantation => "plantation",
    University => "university",
    SiegeWorkshop => "siege-workshop",
    CultureHall => "culture-hall",
    Hospital => "hospital",
    Fortress => "fortress",
    Factory => "factory",
    Station => "station",
    Rail => "rail",
    EnergyWell => "energy-well",
    HydroPlant => "hydro-plant",
    GeothermalPlant => "geothermal-plant",
    NuclearPlant => "nuclear-plant",
    WindFarm => "wind-farm",
    SolarFarm => "solar-farm",
    FusionPlant => "fusion-plant",
    Trench => "trench",
    Bunker => "bunker",
    Dock => "dock",
    Bridge => "bridge",
    OffshorePlatform => "offshore-platform",
    AirBase => "air-base",
    SpaceCenter => "space-center",
    RareGood => "rare-good",
    Ruins => "ruins",
    Camp => "mercenary-camp",
    Landmark => "landmark",
    Encampment => "encampment",
    DataCenter => "data-center",
    CyberCenter => "cyber-center",
    RobotFactory => "robot-factory",
    SafetyInstitute => "safety-institute",
    Polder => "polder",
    TradePost => "trade-post",
    Canal => "canal",
}

impl BuildingKind {
    /// Tempat di alam bebas (`EKO-11`, `EKO-15`, `EKO-21`): tidak bisa diserang, dibangun, atau direbut.
    #[must_use]
    pub const fn is_wild(self) -> bool {
        matches!(self, Self::RareGood | Self::Ruins | Self::Camp)
    }

    /// Rupanya tidak ikut berganti zaman: tempat di alam bebas, landmark, dan kamp pasukan zaman lama.
    #[must_use]
    pub const fn is_timeless(self) -> bool {
        self.is_wild() || matches!(self, Self::Landmark | Self::Encampment)
    }

    /// Bukan bangunan militer, menurut "Istilah di kolom kekuatan" di Lampiran B.
    #[must_use]
    pub const fn is_civil(self) -> bool {
        !matches!(
            self,
            Self::Barracks
                | Self::ArcheryRange
                | Self::Stable
                | Self::SiegeWorkshop
                | Self::Tower
                | Self::Wall
                | Self::Fortress
                | Self::Trench
                | Self::Bunker
                | Self::AirBase
        )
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
    /// Bisa menembak pesawat sejak zaman ini (`TMP-3`). 0 berarti tidak pernah.
    #[serde(default)]
    pub antiair: u8,
}

/// Penerjunan pasukan payung (`TMP-10`). Pasukannya dilatih di sini dan menunggu di dalam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Airdrop {
    pub classes: Vec<UnitClass>,
    /// Harga dibanding melatih di tempat biasa, persen.
    pub cost_percent: i32,
    /// Petak dari tengah bangunan ke titik terjun.
    pub radius: i32,
    /// Petak per detik.
    pub speed: i32,
    /// Detik sebelum pesawatnya berangkat.
    pub board_seconds: i32,
}

/// Seluruh peta terlihat selama `seconds` tiap `every_seconds` (§4.5, Pusat Antariksa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Satellite {
    pub every_seconds: i32,
    pub seconds: i32,
}

/// Bonus hasil untuk lahan di sekitar, misalnya Waduk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldBoost {
    pub land: LandUse,
    pub radius: i32,
    pub percent: i32,
    #[serde(default)]
    pub wide: Option<Spring>,
    #[serde(default)]
    pub flood: Option<Flood>,
}

/// Jangkauan yang lebih jauh kalau salah satu medan ini ada dalam sekian petak, misalnya akuaduk yang
/// tersambung ke mata air gunung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spring {
    pub terrain: Vec<Terrain>,
    pub tiles: i32,
    pub radius: i32,
}

/// Luapan sungai yang datang berkala. Hanya lahan yang dekat dengan medan ini yang merasakannya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flood {
    pub terrain: Vec<Terrain>,
    pub tiles: i32,
    /// Tambahan hasil selama luapan.
    pub percent: i32,
    /// Jarak antara dua luapan dan lamanya, detik.
    pub every: i32,
    pub lasts: i32,
}

impl FieldBoost {
    /// Jangkauan terjauhnya, petak.
    #[must_use]
    pub fn farthest(&self) -> i32 {
        self.wide.as_ref().map_or(self.radius, |wide| wide.radius.max(self.radius))
    }

    pub(crate) fn validate(&self, name: &str) -> Result<(), DataError> {
        in_range(name, "boost", self.percent, 0, 200)?;
        in_range(name, "boost.radius", self.radius, 1, 30)?;
        if let Some(wide) = &self.wide {
            in_range(name, "boost.wide.tiles", wide.tiles, 0, 20)?;
            in_range(name, "boost.wide.radius", wide.radius, self.radius, 30)?;
        }
        if let Some(flood) = &self.flood {
            in_range(name, "boost.flood.tiles", flood.tiles, 0, 20)?;
            in_range(name, "boost.flood.percent", flood.percent, 1, 400)?;
            in_range(name, "boost.flood.every", flood.every, 10, 1_200)?;
            in_range(name, "boost.flood.lasts", flood.lasts, 1, flood.every)?;
        }
        Ok(())
    }
}

/// Tambahan hasil untuk semua bangunan di kota yang sama, misalnya Pabrik. Tidak bertumpuk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityBoost {
    pub resources: Vec<Resource>,
    pub percent: i32,
}

/// Medan yang harus ada di dekat tapak, misalnya tepi sungai untuk pembangkit air.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beside {
    pub terrain: Vec<Terrain>,
    /// Petak dari tepi tapak.
    pub radius: i32,
    /// Luas perairan tersambung paling sedikit, dalam petak. 0 berarti tidak diperiksa.
    #[serde(default)]
    pub waters: i32,
}

/// Halaman menu pekerja tempat bangunan ini ditawarkan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Menu {
    #[default]
    Economy,
    Military,
    Industry,
    /// Bangunan digital zaman 9 dan 10.
    Digital,
}

/// Perlindungan untuk unit pemiliknya yang berdiri di atas bangunan ini.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cover {
    pub classes: Vec<UnitClass>,
    /// Potongan kerusakan.
    pub percent: i32,
}

const fn hundred() -> i32 {
    100
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingDef {
    pub kind: BuildingKind,
    pub age: u8,
    #[serde(default)]
    pub menu: Menu,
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
    /// Hasil per pekerja dibanding pekerja biasa, persen.
    #[serde(default = "hundred")]
    pub output: i32,
    #[serde(default)]
    pub city_boost: Option<CityBoost>,
    #[serde(default)]
    pub beside: Option<Beside>,
    /// Hanya di medan ini. Kosong berarti di daratan yang boleh dibangun.
    #[serde(default)]
    pub on: Vec<Terrain>,
    /// Boleh di luar wilayah sendiri, asal bukan wilayah orang lain (`EKO-16`).
    #[serde(default)]
    pub outside: bool,
    /// Hanya di tanah yang bukan wilayah siapa pun.
    #[serde(default)]
    pub unclaimed: bool,
    /// Hanya ditawarkan kepada bangsa yang memakai aturan khusus ini (§7.7).
    #[serde(default)]
    pub rule: Option<RuleId>,
    /// Setelah selesai, tapaknya menjadi medan ini dan bangunannya hilang.
    #[serde(default)]
    pub becomes: Option<Terrain>,
    /// Dilewati unit darat di atas air, dan harus menyentuh daratan atau jembatan lain.
    #[serde(default)]
    pub bridge: bool,
    #[serde(default)]
    pub heal: Option<Heal>,
    /// Bisa dilewati, seperti rel dan parit.
    #[serde(default)]
    pub open: bool,
    /// Ditarik sepanjang garis dengan satu seretan, seperti tembok.
    #[serde(default)]
    pub line: bool,
    /// Bagian jaringan rel. Yang punya `hold` adalah stasiunnya.
    #[serde(default)]
    pub track: bool,
    /// Tambahan hasil kalau tersambung rel ke stasiun, persen.
    #[serde(default)]
    pub rail_boost: i32,
    /// Hanya melatih kendaraan dan mesin perang dari kelas di `trains`.
    #[serde(default)]
    pub machines: bool,
    /// Hanya melatih unit otonom dari kelas di `trains`.
    #[serde(default)]
    pub robots: bool,
    /// Bekerja lewat jaringan, jadi bisa dilumpuhkan dari jauh (`ZAI-4`).
    #[serde(default)]
    pub wired: bool,
    /// Terbanyak yang boleh dimiliki satu pemain. 0 berarti tanpa batas, dan Pusat Data mengikuti kotanya.
    #[serde(default)]
    pub most: u8,
    /// Komputasi yang dipakai selama berdiri, dan kepercayaan yang ditambahnya per menit (`ZAI-6`).
    #[serde(default)]
    pub compute: i32,
    #[serde(default)]
    pub trust: i32,
    #[serde(default)]
    pub cover: Option<Cover>,
    /// Nama baru sejak zaman tertentu, misalnya Kandang menjadi Garasi (§4.5).
    #[serde(default)]
    pub renamed: Option<(u8, String)>,
    #[serde(default)]
    pub trains: Vec<UnitClass>,
    #[serde(default)]
    pub attack: Option<BuildingAttack>,
    #[serde(default)]
    pub boost: Option<FieldBoost>,
    /// Garnisun (`TMP-7`).
    #[serde(default)]
    pub hold: Option<Hold>,
    #[serde(default)]
    pub airdrop: Option<Airdrop>,
    #[serde(default)]
    pub satellite: Option<Satellite>,
    /// Petak yang ditambahkan ke wilayah kota terdekat (§4.5).
    #[serde(default)]
    pub territory: i32,
    /// Pengaruh per menit ke semua kota netral yang dikenal pemiliknya (`EKO-12`).
    #[serde(default)]
    pub influence: i32,
    /// Rute dagang yang bisa berpangkal di sini (`EKO-10`).
    #[serde(default)]
    pub routes: u8,
    /// Radius suplai yang menghentikan atrisi, petak (`EKO-18`).
    #[serde(default)]
    pub supply: i32,
    /// Pekerjaan yang dikerjakan sekaligus. 0 berarti satu.
    #[serde(default)]
    pub lanes: u8,
    /// Kekuatan bangunan ini sendiri.
    #[serde(default)]
    pub traits: Vec<Boon>,
    /// `false` untuk bangunan yang tidak bisa didirikan pemain di versi ini.
    #[serde(default = "yes")]
    pub offered: bool,
}

impl BuildingDef {
    /// Lahan terbuka tidak menghalangi jalan.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open || matches!(self.source, Source::Land(..))
    }

    /// Kunci teks di zaman ini, tanpa awalan.
    #[must_use]
    pub fn name_at(&self, age: u8) -> &str {
        self.renamed.as_ref().filter(|(from, _)| age >= *from).map_or(self.kind.id(), |(_, name)| name)
    }

    /// Kelas ini dilatih di sini sebagai pasukan payung.
    #[must_use]
    pub fn drops(&self, class: UnitClass) -> Option<&Airdrop> {
        self.airdrop.as_ref().filter(|drop| drop.classes.contains(&class))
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
        in_range(name, "influence", self.influence, 0, 100)?;
        in_range(name, "routes", self.routes.into(), 0, 50)?;
        if self.kind.is_wild() && self.offered {
            return invalid(name, "tempat di alam bebas tidak bisa didirikan pemain");
        }
        self.hold.as_ref().map_or(Ok(()), |hold| hold.validate(name))?;
        in_range(name, "output", self.output, 10, 400)?;
        in_range(name, "rail_boost", self.rail_boost, 0, 100)?;
        if let Some(cover) = &self.cover {
            in_range(name, "cover", cover.percent, 1, 90)?;
        }
        if let Some(boost) = &self.city_boost {
            in_range(name, "city_boost", boost.percent, 1, 100)?;
        }
        self.boost.as_ref().map_or(Ok(()), |boost| boost.validate(name))?;
        if let Some(beside) = &self.beside {
            in_range(name, "beside", beside.radius, 1, 10)?;
            in_range(name, "waters", beside.waters, 0, 10_000)?;
        }
        if let Some(attack) = self.attack {
            in_range(name, "attack", attack.attack, 1, 10_000)?;
            in_range(name, "cooldown", attack.cooldown, 1, 600)?;
            in_range(name, "range", attack.range, 1, 20_000)?;
            in_range(name, "antiair", attack.antiair.into(), 0, 10)?;
        }
        if let Some(drop) = &self.airdrop {
            in_range(name, "cost_percent", drop.cost_percent, 100, 400)?;
            in_range(name, "radius", drop.radius, 1, 200)?;
            in_range(name, "speed", drop.speed, 1, 40)?;
            in_range(name, "board_seconds", drop.board_seconds, 0, 60)?;
            let room = |class: &UnitClass| self.hold.as_ref().is_some_and(|hold| hold.classes.contains(class));
            if !drop.classes.iter().all(room) {
                return invalid(name, "pasukan payungnya tidak muat di dalam");
            }
        }
        if let Some(satellite) = self.satellite {
            in_range(name, "seconds", satellite.seconds, 1, satellite.every_seconds)?;
            in_range(name, "every_seconds", satellite.every_seconds, 1, 3_600)?;
        }
        if self.unclaimed && !self.outside {
            return invalid(name, "hanya di tanah tak bertuan berarti juga boleh di luar wilayah sendiri");
        }
        if self.becomes.is_some() && (self.on.is_empty() || self.workers > 0) {
            return invalid(name, "yang menjadi medan harus menyebut medan asalnya dan tidak punya pekerja");
        }
        if (self.workers > 0) != (self.source != Source::None) {
            return invalid(name, "pekerja dan asal hasil harus diisi berpasangan");
        }
        self.cost.validate(name)
    }
}
