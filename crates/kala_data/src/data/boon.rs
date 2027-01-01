//! Kosakata kekuatan (§13.3): efek, kapan berlakunya, dan siapa yang mendapatkannya. Riset, barang
//! langka, bangsa, tokoh, landmark, dan sifat unit semuanya memakai kosakata yang sama.

use super::{
    BuildingDef, BuildingKind, Category, Cost, DataError, Deposit, GameData, Resource, TechDef, Terrain, UnitClass,
    UnitDef, in_range, invalid,
};
use crate::Formation;
use serde::{Deserialize, Serialize};

/// Satu sumber daya, atau semuanya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Goods {
    #[default]
    All,
    Food,
    Wood,
    Mineral,
    Wealth,
    Knowledge,
    Energy,
}

impl Goods {
    #[must_use]
    pub const fn covers(self, resource: Resource) -> bool {
        match self {
            Self::All => true,
            Self::Food => matches!(resource, Resource::Food),
            Self::Wood => matches!(resource, Resource::Wood),
            Self::Mineral => matches!(resource, Resource::Mineral),
            Self::Wealth => matches!(resource, Resource::Wealth),
            Self::Knowledge => matches!(resource, Resource::Knowledge),
            Self::Energy => matches!(resource, Resource::Energy),
        }
    }
}

/// Golongan unit yang tidak mengikuti kelasnya. Artinya di "Istilah di kolom kekuatan", Lampiran B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kin {
    /// Unit khas bangsa.
    Native,
    Hero,
    /// CAV dan SGE zaman 8 ke atas, serta truk suplai.
    Vehicle,
    /// Kapal perang, pesawat, dan kendaraan zaman 9 ke atas yang tidak berawak (`ZAI-4`).
    Autonomous,
    /// Nelayan, dagang, pengintai, dan NAV zaman 1 sampai 4.
    SmallShip,
    /// Semua kelas tempur.
    Army,
    Worker,
    /// Karavan dan kapal dagang.
    Trader,
    /// Penyembuh dan medis.
    Healer,
    /// Kapal yang mengangkut pasukan.
    Ferry,
    /// Kawanan drone (`ZAI-3`).
    Swarm,
}

/// Unit yang dimaksud sebuah efek: gabungan kelas, golongan, dan unit bernama. Kosong berarti semua.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Who {
    pub classes: Vec<UnitClass>,
    pub units: Vec<String>,
    pub kin: Vec<Kin>,
    /// Hanya unit yang lahir di zaman ini.
    pub ages: Option<(u8, u8)>,
}

impl Who {
    #[must_use]
    pub fn is_everyone(&self) -> bool {
        self.classes.is_empty() && self.units.is_empty() && self.kin.is_empty()
    }

    #[must_use]
    pub fn picks(&self, unit: &UnitDef) -> bool {
        self.ages.is_none_or(|(first, last)| (first..=last).contains(&unit.age))
            && (self.is_everyone()
                || self.classes.contains(&unit.class)
                || self.units.contains(&unit.id)
                || self.kin.iter().any(|kin| unit.is_kin(*kin)))
    }

    fn validate(&self, item: &str, data: &GameData) -> Result<(), DataError> {
        if let Some(id) = self.units.iter().find(|id| data.unit_index(id).is_none()) {
            return invalid(item, format!("efeknya menyebut unit {id} yang tidak ada"));
        }
        self.ages.map_or(Ok(()), |ages| check_ages(item, ages))
    }
}

pub(crate) fn check_ages(item: &str, (first, last): (u8, u8)) -> Result<(), DataError> {
    in_range(item, "zaman awal", first.into(), 1, GameData::AGES.into())?;
    in_range(item, "zaman akhir", last.into(), first.into(), GameData::AGES.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stat {
    Hp,
    Attack,
    Armor,
    Range,
    Speed,
    Sight,
    /// Laju serang. +25% berarti jedanya menjadi 80%.
    Rate,
    /// Daya angkut.
    Capacity,
}

impl Stat {
    pub const COUNT: usize = 8;
}

/// Yang dibayar atau dikerjakan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Research,
    /// Riset satu kategori, atau riset milik zaman tertentu.
    Techs {
        #[serde(default)]
        category: Option<Category>,
        #[serde(default)]
        ages: Option<(u8, u8)>,
    },
    Training,
    Units(Who),
    Buildings(Vec<BuildingKind>),
    /// Bangunan yang terbuka di zaman ini.
    BuildingsOf(u8, u8),
    /// Semua bangunan selain bangunan militer.
    Civil,
    /// Tentara bayaran (`EKO-21`).
    Hires,
    /// Masa tunggu mengganti kebijakan (`EKO-8`).
    Policy,
}

/// Satu pembelian atau pekerjaan, untuk dicocokkan dengan [`What`].
#[derive(Debug, Clone, Copy)]
pub enum Order<'a> {
    Unit(&'a UnitDef),
    Building(&'a BuildingDef),
    Tech(&'a TechDef),
    /// Naik zaman atau meningkatkan lini unit.
    Progress,
    Hire,
    Policy,
}

impl What {
    #[must_use]
    pub fn covers(&self, order: &Order) -> bool {
        let within = |ages: (u8, u8), age: u8| (ages.0..=ages.1).contains(&age);
        match (self, order) {
            (Self::Research, Order::Tech(_) | Order::Progress)
            | (Self::Training, Order::Unit(_))
            | (Self::Hires, Order::Hire)
            | (Self::Policy, Order::Policy) => true,
            (Self::Techs { category, ages }, Order::Tech(tech)) => {
                category.is_none_or(|category| category == tech.category)
                    && ages.is_none_or(|ages| within(ages, tech.age))
            }
            (Self::Units(who), Order::Unit(unit)) => who.picks(unit),
            (Self::Buildings(kinds), Order::Building(def)) => kinds.is_empty() || kinds.contains(&def.kind),
            (Self::BuildingsOf(first, last), Order::Building(def)) => within((*first, *last), def.age),
            (Self::Civil, Order::Building(def)) => def.kind.is_civil(),
            _ => false,
        }
    }
}

/// Yang pulih lebih cepat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Healing {
    Units(Who),
    /// Bangunan ini sendiri. Kosong berarti semua.
    Buildings(Vec<BuildingKind>),
    /// Unit yang dirawat bangunan ini.
    By(Vec<BuildingKind>),
    /// Unit yang dirawat penyembuh dan medis.
    Medics,
}

/// Jalan yang ditempuh rute dagang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Route {
    Land,
    Sea,
    All,
    /// Rute bangsa lain yang singgah di sini.
    Guests,
}

/// Efek §13.3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    /// Hasil kumpul. `building` membatasinya ke satu jenis bangunan: Dermaga berarti ikan, dan
    /// `RareGood` berarti barang langka.
    Gather {
        #[serde(default, alias = "res")]
        resource: Goods,
        #[serde(default)]
        building: Option<BuildingKind>,
        #[serde(alias = "pct")]
        percent: i32,
    },
    /// Hasil rute dagang (`EKO-10`).
    TradeIncome {
        route: Route,
        #[serde(alias = "pct")]
        percent: i32,
    },
    /// Batas niaga (`EKO-3`).
    CommerceCap {
        #[serde(default, alias = "res")]
        resource: Goods,
        #[serde(alias = "pct")]
        percent: i32,
    },
    /// Yang diterima dari setiap penukaran di Pasar.
    MarketRate {
        percent: i32,
    },
    /// Potongan penukaran di Pasar, persen dari potongan semula.
    MarketFee {
        percent: i32,
    },
    /// Harga jual satu sumber daya di Pasar.
    Sell {
        resource: Goods,
        percent: i32,
    },
    /// Pemasukan tetap per menit: `amount`, ditambah hasil `workers` pekerja di zaman itu.
    FlatIncome {
        resource: Resource,
        #[serde(default)]
        amount: i32,
        #[serde(default)]
        workers: i32,
    },
    /// Bunga stok per menit, dengan batas `max`.
    Interest {
        resource: Resource,
        percent: i32,
        max: i32,
    },
    /// Bagian stok yang tidak bisa dijarah. `caravans` melindungi rute dagang dari hadiah penyerang.
    LootProtect {
        #[serde(default)]
        resource: Goods,
        percent: i32,
        #[serde(default)]
        caravans: bool,
    },
    /// Deposit bertahan lebih lama, atau tumbuh kembali lebih cepat.
    DepositLife {
        deposits: Vec<Deposit>,
        #[serde(default)]
        percent: i32,
        #[serde(default)]
        regrow: i32,
    },
    /// Hadiah reruntuhan (`EKO-15`).
    ExploreReward {
        percent: i32,
    },
    /// Batas populasi zaman (`EKO-4`).
    PopCap {
        #[serde(default)]
        flat: i32,
        #[serde(default)]
        percent: i32,
    },
    /// Daya tampung tiap Rumah.
    HousePop {
        flat: i32,
    },
    /// Kota terbanyak, menggantikan batas zaman kalau lebih kecil.
    CityLimit {
        max: i32,
    },
    /// Radius wilayah kota (`EKO-16`).
    Border {
        #[serde(default)]
        flat: i32,
        #[serde(default)]
        percent: i32,
    },
    /// Pengaruh ke kota netral (`EKO-12`).
    Influence {
        percent: i32,
    },
    /// Kota netral yang bergabung tidak bisa dipengaruhi lagi, dan lawan tidak menambah pengaruh di
    /// wilayah pemain ini.
    InfluenceImmune,
    /// Lama merebut kota pemain ini (`EKO-19`).
    CaptureTime {
        percent: i32,
    },
    /// Lama gejolak kota yang ia rebut (`EKO-19`).
    Unrest {
        percent: i32,
    },
    Cost {
        of: What,
        #[serde(default)]
        resource: Goods,
        percent: i32,
    },
    /// Lama pekerjaan. Angka negatif berarti lebih cepat.
    Time {
        of: What,
        percent: i32,
    },
    /// Bangunan ini terbuka sejak zaman yang lebih awal.
    Unlock {
        building: BuildingKind,
        age: u8,
    },
    /// Diberikan cuma-cuma. Syarat `Always` berarti sekali di awal laga.
    Grant {
        #[serde(default)]
        stock: Cost,
        #[serde(default)]
        units: Vec<(String, u8)>,
        /// Prajurit lini INF terbaru.
        #[serde(default)]
        soldiers: u8,
        /// Milisi (`TMP-11`).
        #[serde(default)]
        militia: u8,
    },
    /// Stat unit. `flat` ditambahkan sebelum pengganda zaman, `percent` sesudahnya.
    Stat {
        stat: Stat,
        #[serde(default)]
        who: Who,
        #[serde(default)]
        flat: i32,
        #[serde(default)]
        percent: i32,
    },
    /// Stat bangunan, semua jenis kalau `buildings` kosong. `Range` dan `Sight` memakai petak di `flat`.
    /// Dengan `versus`, `Attack` hanya berlaku terhadap unit itu: angkanya ditambahkan ke pengganda
    /// serangan, jadi 100 menggandakan menara dan membuat benteng bisa menembak mereka.
    BuildingStat {
        stat: Stat,
        #[serde(default)]
        buildings: Vec<BuildingKind>,
        #[serde(default)]
        flat: i32,
        #[serde(default)]
        percent: i32,
        #[serde(default)]
        versus: Vec<String>,
    },
    /// Serangan pertama setelah 10 detik di luar pertempuran.
    FirstStrike {
        #[serde(default)]
        who: Who,
        percent: i32,
    },
    /// Kerusakan yang diterima unit, atau bangunan kalau `buildings` diisi.
    DamageTaken {
        #[serde(default)]
        who: Who,
        #[serde(default)]
        buildings: Vec<BuildingKind>,
        /// Hanya dari kelas ini. Kosong berarti dari semuanya.
        #[serde(default)]
        from: Vec<UnitClass>,
        percent: i32,
    },
    /// Sasaran kehilangan sekian persen HP maksimumnya selama `seconds`.
    Poison {
        #[serde(default)]
        who: Who,
        percent: i32,
        seconds: i32,
    },
    /// Naik tingkat veteran lebih cepat (`TMP-5`).
    Veterancy {
        #[serde(default)]
        who: Who,
        percent: i32,
    },
    /// Pemulihan: `per_10k` HP maksimum per detik, dan `percent` lebih banyak dari setiap perawatan.
    /// Dengan syarat berupa kejadian, `per_10k` langsung diberikan sekali.
    Heal {
        of: Healing,
        #[serde(default)]
        per_10k: i32,
        #[serde(default)]
        percent: i32,
    },
    /// Tambahan serangan dari garnisun (`TMP-7`), dan pemulihan pasukan di dalamnya.
    Garrison {
        #[serde(default)]
        percent: i32,
        #[serde(default)]
        heal_per_10k: i32,
    },
    /// Hasil jarahan (`EKO-14`).
    Plunder {
        #[serde(default)]
        who: Who,
        percent: i32,
    },
    /// Atrisi lawan di wilayah pemain ini (`EKO-18`).
    Attrition {
        percent: i32,
    },
    /// Bebas dari semua atrisi, termasuk atrisi medan.
    AttritionImmune {
        #[serde(default)]
        who: Who,
    },
    /// Tidak melambat di medan ini.
    TerrainImmune {
        #[serde(default)]
        who: Who,
        terrain: Vec<Terrain>,
    },
    /// Radius suplai, detik tambahan sebelum atrisi mulai, atau tersuplai di mana pun.
    Supply {
        #[serde(default)]
        percent: i32,
        #[serde(default)]
        grace: i32,
        #[serde(default)]
        everywhere: bool,
    },
    /// Tidak terlihat dari jarak lebih dari sekian petak sampai menyerang.
    Stealth {
        #[serde(default)]
        who: Who,
        tiles: i32,
    },
    /// Peta terlihat. `seconds` 0 berarti hanya dikenal, seperti Peta Kuno.
    Reveal {
        #[serde(default)]
        seconds: i32,
        #[serde(default)]
        islands: bool,
    },
    Rule(RuleId),
    /// Komputasi pusat data (`ZAI-1`): tambahan tetap, dan persennya.
    Compute {
        #[serde(default)]
        flat: i32,
        #[serde(default)]
        percent: i32,
    },
    /// Energi yang dipakai bangunan ini selama bekerja.
    EnergyUse {
        buildings: Vec<BuildingKind>,
        percent: i32,
    },
    /// Memendekkan waktu lumpuh karena serangan siber.
    CyberResist {
        percent: i32,
    },
    /// Kepercayaan publik (`ZAI-5`): tambahan sekali saat terbuka, dan tambahan per menit.
    Trust {
        #[serde(default)]
        once: i32,
        #[serde(default)]
        per_minute: i32,
    },
}

impl Effect {
    /// Yang bisa dikali 25% oleh landmark (`BGS-7`). Kekebalan dan aturan khusus tidak punya angka.
    #[must_use]
    pub const fn has_amount(&self) -> bool {
        !matches!(
            self,
            Self::InfluenceImmune
                | Self::AttritionImmune { .. }
                | Self::TerrainImmune { .. }
                | Self::Stealth { .. }
                | Self::Reveal { .. }
                | Self::CityLimit { .. }
                | Self::Unlock { .. }
                | Self::Rule(_)
        )
    }

    /// Terasa pada unit satu per satu, bukan pada pemain atau bangunannya.
    #[must_use]
    pub const fn is_personal(&self) -> bool {
        match self {
            Self::Stat { .. }
            | Self::FirstStrike { .. }
            | Self::Poison { .. }
            | Self::Veterancy { .. }
            | Self::Plunder { .. }
            | Self::AttritionImmune { .. }
            | Self::TerrainImmune { .. }
            | Self::Stealth { .. }
            | Self::Heal { of: Healing::Units(_), .. } => true,
            Self::DamageTaken { buildings, .. } => buildings.is_empty(),
            _ => false,
        }
    }

    /// Dibaca dari bangunan pembawanya saja. Sifat bangunan yang lain terasa di seluruh negeri selama
    /// bangunannya berdiri.
    #[must_use]
    pub const fn is_sited(&self) -> bool {
        match self {
            Self::Gather { .. }
            | Self::TradeIncome { .. }
            | Self::DepositLife { .. }
            | Self::BuildingStat { .. }
            | Self::Garrison { .. }
            | Self::Cost { .. }
            | Self::Time { .. }
            | Self::Heal { of: Healing::Buildings(_) | Healing::By(_), .. }
            | Self::Rule(_) => true,
            Self::DamageTaken { buildings, .. } => !buildings.is_empty(),
            _ => false,
        }
    }

    /// Unit yang merasakannya, kalau efek ini memang tentang unit.
    #[must_use]
    pub const fn who(&self) -> Option<&Who> {
        match self {
            Self::Stat { who, .. }
            | Self::FirstStrike { who, .. }
            | Self::Poison { who, .. }
            | Self::Veterancy { who, .. }
            | Self::Plunder { who, .. }
            | Self::AttritionImmune { who }
            | Self::TerrainImmune { who, .. }
            | Self::Stealth { who, .. }
            | Self::DamageTaken { who, .. }
            | Self::Heal { of: Healing::Units(who), .. } => Some(who),
            _ => None,
        }
    }

    /// Riset dan barang langka berlaku untuk seluruh pemain, jadi yang butuh keadaan satu unit atau satu
    /// kejadian tidak akan pernah terasa dari sana.
    pub(crate) fn validate_plain(&self, item: &str, data: &GameData) -> Result<(), DataError> {
        let stat = matches!(self, Self::Stat { .. });
        if (self.is_personal() && !stat) || matches!(self, Self::Grant { .. } | Self::Reveal { .. } | Self::Rule(_)) {
            return invalid(item, "efek ini hanya untuk bangsa dan unit");
        }
        self.validate(item, data)
    }

    /// Syarat jenis ini dibaca simulasi untuk efek ini. Yang tidak dibaca ditolak, supaya tidak ada
    /// kekuatan yang diam-diam tidak berlaku.
    pub(super) fn reads(&self, bearer: Bearer, sort: Sort) -> bool {
        let strike = matches!(
            self,
            Self::Stat { stat: Stat::Attack, .. }
                | Self::Plunder { .. }
                | Self::FirstStrike { .. }
                | Self::Veterancy { .. }
        );
        // Armor dan daya angkut hanya dihitung sekali untuk seluruh pemain.
        let fixed = matches!(self, Self::Stat { stat: Stat::Armor | Stat::Capacity, .. });
        if fixed && (sort != Sort::Nation || bearer == Bearer::Unit) {
            return false;
        }
        match sort {
            Sort::Nation => true,
            Sort::Strike => strike,
            Sort::Body => self.is_personal() || bearer == Bearer::Unit,
            Sort::Place => {
                // Aturan khusus yang hanya untuk bangunan ini.
                matches!(self, Self::Rule(_))
                    || self.is_personal()
                    || bearer == Bearer::Unit
                    || matches!(
                        self,
                        Self::Gather { .. }
                            | Self::TradeIncome { .. }
                            | Self::DepositLife { .. }
                            | Self::BuildingStat { .. }
                            | Self::DamageTaken { .. }
                            | Self::Heal { .. }
                            | Self::Garrison { .. }
                            | Self::Attrition { .. }
                            | Self::Cost { .. }
                            | Self::Time { .. }
                    )
            }
            Sort::Order => matches!(self, Self::Cost { .. } | Self::Time { .. }),
            Sort::Event => {
                matches!(self, Self::Grant { .. } | Self::Reveal { .. } | Self::Heal { of: Healing::Units(_), .. })
                    && bearer == Bearer::Nation
            }
        }
    }

    pub(crate) fn validate(&self, item: &str, data: &GameData) -> Result<(), DataError> {
        let percent = |value: i32| in_range(item, "percent", value, -100, 10_000);
        match self {
            Self::Stat { stat, who, flat, percent } => {
                in_range(item, "flat", *flat, -20_000, 20_000)?;
                in_range(item, "percent", *percent, -90, 1_000)?;
                if *flat != 0 && matches!(stat, Stat::Rate | Stat::Capacity) {
                    return invalid(item, format!("{stat:?} hanya memakai percent"));
                }
                if *flat == 0 && *percent == 0 {
                    return invalid(item, "efek tanpa angka");
                }
                who.validate(item, data)
            }
            Self::BuildingStat { stat, flat, percent, versus, .. } => {
                if let Some(id) = versus.iter().find(|id| data.unit_index(id).is_none()) {
                    return invalid(item, format!("efeknya menyebut unit {id} yang tidak ada"));
                }
                let used = match stat {
                    Stat::Sight | Stat::Range => (*flat != 0) != (*percent != 0) && versus.is_empty(),
                    Stat::Attack => *flat == 0 && *percent != 0,
                    Stat::Hp | Stat::Armor => *percent != 0 && versus.is_empty(),
                    Stat::Speed | Stat::Rate | Stat::Capacity => false,
                };
                if used { Ok(()) } else { invalid(item, "efek bangunan ini tidak dikenal simulasi") }
            }
            Self::Cost { of, percent: value, .. } | Self::Time { of, percent: value } => {
                percent(*value)?;
                match of {
                    What::Units(who) => who.validate(item, data),
                    What::Techs { ages: Some(ages), .. } => check_ages(item, *ages),
                    What::BuildingsOf(first, last) => check_ages(item, (*first, *last)),
                    _ => Ok(()),
                }
            }
            Self::Grant { units, .. } => match units.iter().find(|(id, _)| data.unit_index(id).is_none()) {
                Some((id, _)) => invalid(item, format!("efeknya menyebut unit {id} yang tidak ada")),
                None => Ok(()),
            },
            Self::FirstStrike { who, percent: value }
            | Self::Veterancy { who, percent: value }
            | Self::Plunder { who, percent: value }
            | Self::DamageTaken { who, percent: value, .. } => {
                percent(*value)?;
                who.validate(item, data)
            }
            Self::Poison { who, percent, seconds } => {
                in_range(item, "percent", *percent, 1, 50)?;
                in_range(item, "seconds", *seconds, 1, 60)?;
                who.validate(item, data)
            }
            Self::Heal { of, per_10k, percent: value } => {
                percent(*value)?;
                in_range(item, "per_10k", *per_10k, 0, 10_000)?;
                if let Healing::Units(who) = of { who.validate(item, data) } else { Ok(()) }
            }
            Self::AttritionImmune { who } | Self::TerrainImmune { who, .. } => who.validate(item, data),
            Self::Stealth { who, tiles } => {
                in_range(item, "tiles", *tiles, 1, 20)?;
                who.validate(item, data)
            }
            Self::Unlock { age, .. } => in_range(item, "age", i32::from(*age), 1, GameData::AGES.into()),
            Self::CityLimit { max } => in_range(item, "max", *max, 1, 10),
            Self::Gather { percent: value, .. }
            | Self::TradeIncome { percent: value, .. }
            | Self::CommerceCap { percent: value, .. }
            | Self::MarketRate { percent: value }
            | Self::MarketFee { percent: value }
            | Self::Sell { percent: value, .. }
            | Self::Interest { percent: value, .. }
            | Self::LootProtect { percent: value, .. }
            | Self::DepositLife { percent: value, .. }
            | Self::ExploreReward { percent: value }
            | Self::PopCap { percent: value, .. }
            | Self::Border { percent: value, .. }
            | Self::Influence { percent: value }
            | Self::CaptureTime { percent: value }
            | Self::Unrest { percent: value }
            | Self::Garrison { percent: value, .. }
            | Self::Attrition { percent: value }
            | Self::Supply { percent: value, .. } => percent(*value),
            Self::FlatIncome { .. }
            | Self::HousePop { .. }
            | Self::InfluenceImmune
            | Self::Reveal { .. }
            | Self::Rule(_) => Ok(()),
            Self::Compute { flat, percent: value } => {
                in_range(item, "flat", *flat, 0, 100)?;
                percent(*value)
            }
            Self::EnergyUse { percent: value, .. } | Self::CyberResist { percent: value } => percent(*value),
            Self::Trust { once, per_minute } => {
                in_range(item, "once", *once, -100, 100)?;
                in_range(item, "per_minute", *per_minute, -20, 20)
            }
        }
    }
}

/// Kapan sebuah efek berlaku. Yang berupa pengali mengalikan angkanya, yang lain menyalakan atau
/// mematikannya.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum When {
    #[default]
    Always,
    /// Semua syaratnya sekaligus, dan semua pengalinya dikalikan.
    All(Vec<When>),
    /// Salah satu syarat tempat ini. Tidak bertumpuk kalau beberapa terpenuhi.
    Any(Vec<When>),
    AgeRange(u8, u8),

    // Tempat unit, bangunan, atau pangkal rute.
    Terrain(Vec<Terrain>),
    /// Salah satu medan ini ada dalam sekian petak.
    NearTerrain(Vec<Terrain>, i32),
    /// Bangunan sendiri ini ada dalam sekian petak.
    Near(Vec<BuildingKind>, i32),
    NearHero(i32),
    /// Berada di dalam bangunan ini.
    Inside(Vec<BuildingKind>),
    OwnTerritory,
    /// Di pulau yang punya kota sendiri.
    HomeIsland,

    // Keadaan unit.
    OutOfCombat,
    /// Baru turun dari kapal.
    JustLanded(i32),
    /// Sejumlah rekan sekelas dalam sekian petak.
    Ranks {
        count: i32,
        tiles: i32,
    },
    InFormation(Formation),
    /// Tidak berjalan selama sekian detik terakhir.
    Still(i32),
    /// Unit sendiri seperti ini ada dalam sekian petak.
    Beside(Who, i32),
    /// Sasaran serangannya.
    Against(Who),
    AgainstBuildings,

    // Kejadian. Untuk `Grant` dan pemulihan berarti saat itu juga.
    OnAgeUp(i32),
    AfterCityLost(i32),
    /// Kota sendiri diserang, paling sering sekali tiap sekian detik.
    CityAttacked {
        wait: i32,
    },
    CityTaken,
    TownJoined,
    Built(Vec<BuildingKind>),

    // Keadaan pemain.
    LastCity,
    /// Yang pertama dari jenisnya sepanjang laga.
    First,
    /// Mengganti bangunan sejenis yang dihancurkan lawan.
    Rebuilt,
    /// Dikerjakan pekerja sebanyak ini atau lebih.
    Builders(u8),
    /// Bangunan ini baru saja menyelesaikan unit yang sama.
    Repeat,

    // Pengali.
    PerIslandCity {
        max: i32,
    },
    PerRiverCity {
        max: i32,
    },
    /// Pulau yang kotanya direbut atau bergabung, dan pulau sekutu.
    PerTakenIsland {
        max: i32,
    },
    /// Kota sendiri yang punya kota sendiri lain dalam sekian petak.
    PerCityNear {
        tiles: i32,
        max: i32,
    },
    /// Tiap `every` bangunan ini.
    PerBuilding {
        kinds: Vec<BuildingKind>,
        #[serde(default = "one")]
        every: i32,
        max: i32,
    },
    PerGoldMine {
        max: i32,
    },
    /// Kelompok hutan utuh di wilayah sendiri.
    PerForest {
        max: i32,
    },
    /// Perjanjian damai atau lebih.
    PerPact {
        max: i32,
    },
    /// Bangsa mitra dagang.
    PerPartner {
        max: i32,
    },
    PerAlliance {
        max: i32,
    },
    PerRoute {
        route: Route,
        max: i32,
    },
    PerAge {
        max: i32,
    },
}

const fn one() -> i32 {
    1
}

impl When {
    /// Semua syarat sederhana di dalamnya.
    pub fn parts(&self) -> impl Iterator<Item = &Self> {
        match self {
            Self::All(parts) => parts.as_slice(),
            other => std::slice::from_ref(other),
        }
        .iter()
    }

    /// Golongan satu syarat sederhana.
    #[must_use]
    pub const fn sort(&self) -> Sort {
        match self {
            Self::Terrain(_)
            | Self::NearTerrain(..)
            | Self::Near(..)
            | Self::NearHero(_)
            | Self::OwnTerritory
            | Self::HomeIsland
            | Self::Any(_)
            | Self::OutOfCombat => Sort::Place,
            Self::JustLanded(_) | Self::Ranks { .. } | Self::InFormation(_) | Self::Still(_) | Self::Beside(..) => {
                Sort::Body
            }
            Self::Against(_) | Self::AgainstBuildings => Sort::Strike,
            Self::First | Self::Rebuilt | Self::Builders(_) | Self::Inside(_) | Self::Repeat => Sort::Order,
            Self::CityAttacked { .. } | Self::CityTaken | Self::TownJoined | Self::Built(_) | Self::OnAgeUp(0) => {
                Sort::Event
            }
            _ => Sort::Nation,
        }
    }

    /// Terjadi sekali, bukan keadaan yang bertahan.
    #[must_use]
    pub fn is_event(&self) -> bool {
        self.parts().any(|part| part.sort() == Sort::Event)
    }

    /// Berlaku sama untuk seluruh milik pemain.
    #[must_use]
    pub fn is_national(&self) -> bool {
        self.parts().all(|part| part.sort() == Sort::Nation)
    }

    pub(crate) fn validate(&self, item: &str, data: &GameData) -> Result<(), DataError> {
        for part in self.parts() {
            match part {
                Self::All(_) => return invalid(item, "syarat All tidak boleh bersarang"),
                Self::Any(parts) => {
                    let place = |part: &Self| part.sort() == Sort::Place && !matches!(part, Self::Any(_));
                    if parts.len() < 2 || !parts.iter().all(place) {
                        return invalid(item, "syarat Any berisi minimal dua syarat tempat");
                    }
                    parts.iter().try_for_each(|part| part.validate(item, data))?;
                }
                Self::AgeRange(first, last) => check_ages(item, (*first, *last))?,
                Self::NearTerrain(_, tiles) | Self::Near(_, tiles) | Self::NearHero(tiles) => {
                    in_range(item, "tiles", *tiles, 0, 30)?;
                }
                Self::Ranks { count, tiles } => {
                    in_range(item, "count", *count, 1, 50)?;
                    in_range(item, "tiles", *tiles, 1, 10)?;
                }
                Self::JustLanded(seconds) | Self::OnAgeUp(seconds) | Self::AfterCityLost(seconds) => {
                    in_range(item, "seconds", *seconds, 0, 600)?;
                }
                Self::Still(seconds) => in_range(item, "seconds", *seconds, 1, 60)?,
                Self::Beside(who, tiles) => {
                    in_range(item, "tiles", *tiles, 1, 10)?;
                    who.validate(item, data)?;
                }
                Self::PerIslandCity { max }
                | Self::PerRiverCity { max }
                | Self::PerTakenIsland { max }
                | Self::PerCityNear { max, .. }
                | Self::PerBuilding { max, .. }
                | Self::PerGoldMine { max }
                | Self::PerForest { max }
                | Self::PerPact { max }
                | Self::PerPartner { max }
                | Self::PerAlliance { max }
                | Self::PerRoute { max, .. }
                | Self::PerAge { max } => in_range(item, "max", *max, 1, 100)?,
                _ => {}
            }
        }
        Ok(())
    }
}

/// Yang membawa sebuah kekuatan. Syarat tempat dibaca dari tempat pembawanya.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bearer {
    Nation,
    Unit,
    Building,
}

/// Golongan syarat menurut kapan ia dihitung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// Sama untuk seluruh milik pemain.
    Nation,
    /// Tergantung tempat unit atau bangunan.
    Place,
    /// Tergantung keadaan satu unit.
    Body,
    /// Tergantung sasaran serangan.
    Strike,
    /// Ditentukan saat memesan bangunan, unit, atau riset.
    Order,
    /// Terjadi sekali.
    Event,
}

/// Satu kekuatan: efek, syaratnya, dan siapa yang mendapatkannya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boon {
    pub effect: Effect,
    #[serde(default)]
    pub when: When,
    /// Berlaku untuk unit dalam sekian petak dari pembawanya. 0 berarti untuk pembawanya sendiri.
    #[serde(default)]
    pub reach: i32,
    /// Mengenai lawan, bukan kawan.
    #[serde(default)]
    pub foes: bool,
}

impl Boon {
    pub(crate) fn validate(&self, item: &str, bearer: Bearer, data: &GameData) -> Result<(), DataError> {
        in_range(item, "reach", self.reach, 0, 30)?;
        self.when.validate(item, data)?;
        if let Some(part) = self.when.parts().find(|part| !self.effect.reads(bearer, part.sort())) {
            // Termasuk `Always` untuk efek yang tidak dikenal di pembawa ini.
            return invalid(item, format!("syarat {part:?} tidak dibaca untuk efek {:?}", self.effect));
        }
        if bearer != Bearer::Building && self.when.parts().any(|part| *part == When::Repeat) {
            return invalid(item, "syarat Repeat hanya untuk bangunan khas");
        }
        let spreads = matches!(self.effect, Effect::Stat { .. } | Effect::Heal { .. } | Effect::Time { .. })
            || (self.effect.is_personal() && matches!(self.effect, Effect::DamageTaken { .. }));
        if self.reach > 0 && (bearer != Bearer::Unit || !spreads) {
            return invalid(item, "hanya unit yang bisa memengaruhi sekitarnya, dan tidak dengan semua efek");
        }
        if self.foes && !matches!(self.effect, Effect::Stat { .. }) {
            return invalid(item, "hanya Stat yang bisa ditujukan ke lawan");
        }
        if let Effect::Rule(rule) = self.effect
            && !rule.is_ready()
        {
            return invalid(item, format!("aturan {rule:?} belum dibuat"));
        }
        self.effect.validate(item, data)
    }
}

/// Aturan yang butuh kode sendiri (`BGS-19`). Daftarnya tertutup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleId {
    SeaToll,
    BuildOnWater,
    Tunnels,
    FreeFirstTech,
    MovableCity,
    AtollCity,
    BaseLease,
    DoubleGood,
    SharedGoods,
    NeutralFlag,
    DualSpecialization,
    AutoRoads,
    Guardians,
    TradePost,
    Polder,
    WarNotice,
    SafeReturn,
    SovereignFund,
    WagonFort,
    ScorchedEarth,
    MountainLevy,
    LakeFarm,
    Portage,
    NoStandingArmy,
    Canal,
    BorrowedBuilding,
    TerraceFarm,
    RiverChain,
    LocalBonus,
    DigitalNation,
}

impl RuleId {
    /// Sudah punya kodenya di simulasi.
    #[must_use]
    pub const fn is_ready(self) -> bool {
        matches!(
            self,
            Self::MovableCity
                | Self::AutoRoads
                | Self::LakeFarm
                | Self::TerraceFarm
                | Self::FreeFirstTech
                | Self::DoubleGood
                | Self::SharedGoods
                | Self::SovereignFund
                | Self::DigitalNation
                | Self::DualSpecialization
                | Self::LocalBonus
                | Self::SeaToll
                | Self::Guardians
                | Self::NeutralFlag
                | Self::ScorchedEarth
                | Self::MountainLevy
                | Self::NoStandingArmy
                | Self::SafeReturn
                | Self::WarNotice
                | Self::BaseLease
                | Self::Tunnels
                | Self::WagonFort
                | Self::BuildOnWater
                | Self::AtollCity
                | Self::Polder
                | Self::TradePost
                | Self::BorrowedBuilding
        )
    }
}

/// Kerja khusus sebuah unit yang bukan soal angka.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Knack {
    /// Menembak sambil bergerak.
    pub moving_fire: bool,
    /// Armor sasaran yang diabaikan, sebelum pengganda zaman.
    pub pierce: i32,
    /// Menembak dari atas kapal angkut.
    pub fires_aboard: bool,
    /// Datang begitu dibayar, tanpa dilatih.
    pub instant: bool,
    /// Bisa naik dan turun selagi pengangkutnya bergerak.
    pub hops: bool,
    /// Tetap berdagang selagi mengangkut pasukan.
    pub hauls_both: bool,
    /// Terlihat lebih dekat dari unit lain, petak. 0 berarti seperti biasa.
    pub reveal: i32,
    /// Menghentikan satu bangunan selama sekian detik, lalu menunggu sekian detik.
    pub sabotage: Option<(i32, i32)>,
    /// Menyusup lewat jaringan dari jarak sekian petak, jadi hanya ke bangunan berjaringan dan bisa ditahan
    /// pertahanan siber (`ZAI-4`). 0 berarti harus mendatanginya.
    pub remote: i32,
    /// Membaca antrean dan pandangan satu bangunan lawan selama sekian detik, lalu menunggu sekian detik.
    pub spies: Option<(i32, i32)>,
    /// Mengatur barisan dan mundur sendiri di semua tingkat otonomi (`ZAI-5`).
    pub selfguard: bool,
    /// Kawanan yang terbang tanpa memakai komputasi (`ZAI-3`).
    pub frugal: bool,
    /// Tingkat veteran saat selesai dilatih (`TMP-5`).
    pub rank: u8,
    /// Bisa memperbaiki bangunan seperti pekerja.
    pub repairs: bool,
    /// Bisa ditempatkan untuk memanen seperti pekerja.
    pub gathers: bool,
    /// Mencari pekerjaan sendiri selagi menganggur.
    pub eager: bool,
    /// Mendirikan bangunan ini, yang tidak bisa didirikan pekerja.
    pub raises: Option<BuildingKind>,
}

impl Knack {
    /// Lama kerja dan masa tunggu penyusup, apa pun yang ia lakukan di dalam.
    #[must_use]
    pub fn intrusion(&self) -> Option<(i32, i32)> {
        self.sabotage.or(self.spies)
    }
}
