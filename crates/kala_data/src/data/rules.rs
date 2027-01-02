use super::{
    Boon, BuildingKind, DataError, Effect, GameData, HeirloomKind, HeroRules, LakeRules, LandmarkRules, MilitiaRules,
    NativeRules, NomadRules, RoadRules, SpecialRules, UnitClass, boon::Bearer, in_range, invalid, unit::yes,
};
use crate::{Focus, Policy};
use serde::{Deserialize, Serialize};

/// Sumber daya §4.1 yang disimpan sebagai stok.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Resource {
    Food,
    Wood,
    Mineral,
    Wealth,
    Knowledge,
    Energy,
}

impl Resource {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] =
        [Self::Food, Self::Wood, Self::Mineral, Self::Wealth, Self::Knowledge, Self::Energy];

    /// Kunci untuk teks dan ikon.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Food => "food",
            Self::Wood => "wood",
            Self::Mineral => "mineral",
            Self::Wealth => "wealth",
            Self::Knowledge => "knowledge",
            Self::Energy => "energy",
        }
    }
}

/// Harga dalam sumber daya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cost {
    pub food: i32,
    pub wood: i32,
    pub mineral: i32,
    pub wealth: i32,
    pub knowledge: i32,
    pub energy: i32,
}

impl Cost {
    /// Menurut urutan [`Resource::ALL`].
    #[must_use]
    pub const fn amounts(&self) -> [i32; Resource::COUNT] {
        [self.food, self.wood, self.mineral, self.wealth, self.knowledge, self.energy]
    }

    #[must_use]
    pub const fn from_amounts([food, wood, mineral, wealth, knowledge, energy]: [i32; Resource::COUNT]) -> Self {
        Self { food, wood, mineral, wealth, knowledge, energy }
    }

    /// Setiap angka dikali `numerator / denominator`, dibulatkan setengah ke atas.
    #[must_use]
    pub fn scaled(&self, numerator: i64, denominator: i64) -> Self {
        let scale = |value: i32| ((i64::from(value) * numerator + denominator / 2) / denominator) as i32;
        Self::from_amounts(self.amounts().map(scale))
    }

    #[must_use]
    pub fn total(&self) -> i32 {
        self.amounts().iter().sum()
    }

    pub(crate) fn validate(&self, item: &str) -> Result<(), DataError> {
        self.amounts().iter().try_for_each(|value| in_range(item, "biaya", *value, 0, 100_000))
    }
}

/// Angka per zaman §3.2 dan §3.4.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeDef {
    pub id: String,
    /// Biaya dan lama riset untuk masuk ke zaman ini. Zaman 1 gratis.
    #[serde(default)]
    pub cost: Cost,
    #[serde(default)]
    pub research_seconds: i32,
    /// Hasil satu pekerja per menit.
    pub worker_rate: i32,
    /// Batas niaga per sumber daya per menit (`EKO-3`).
    pub commerce_cap: i32,
    pub population_cap: i32,
    pub city_limit: i32,
    /// Pengganda HP, serangan, dan armor, per seribu.
    pub power: i32,
    /// Pengganda biaya unit, per seribu.
    pub unit_cost: i32,
}

impl AgeDef {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        in_range(&self.id, "worker_rate", self.worker_rate, 1, 1_000)?;
        in_range(&self.id, "commerce_cap", self.commerce_cap, 1, 10_000)?;
        in_range(&self.id, "population_cap", self.population_cap, 1, 1_000)?;
        in_range(&self.id, "power", self.power, 1_000, 10_000)?;
        in_range(&self.id, "unit_cost", self.unit_cost, 1_000, 10_000)?;
        in_range(&self.id, "research_seconds", self.research_seconds, 0, 600)?;
        self.cost.validate(&self.id)
    }
}

/// Kategori riset `EKO-22`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Economy,
    Military,
    Civic,
}

/// Satu dari 12 barang langka (`EKO-11`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoodDef {
    pub id: String,
    /// Bisa dikumpulkan sejak zaman ini.
    pub age: u8,
    pub effects: Vec<Effect>,
    /// Hanya ditemukan di dekat air.
    #[serde(default)]
    pub coastal: bool,
}

impl GoodDef {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        in_range(&self.id, "zaman", self.age.into(), 1, GameData::AGES.into())?;
        if self.effects.is_empty() {
            return invalid(&self.id, "barang langka tanpa bonus");
        }
        self.effects.iter().try_for_each(|effect| effect.validate_plain(&self.id, data))
    }
}

/// Rute dagang (`EKO-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRules {
    /// Rute sejauh ini, dalam petak, menghasilkan sebanyak satu pekerja.
    pub tiles_per_worker: i32,
    pub min_tiles: i32,
    /// Jarak yang melebihi ini tidak menambah hasil.
    pub max_tiles: i32,
    /// Tambahan untuk rute ke bangsa lain, persen.
    pub foreign_percent: i32,
    /// Lama bongkar muat di tiap ujung.
    pub load_seconds: i32,
    /// Pengangkut barang yang dijatuhkan memberi penyerangnya hasil rute selama ini, detik.
    pub spoils_seconds: i32,
}

/// Perjanjian dan upeti (`EKO-13`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PactRules {
    /// Zaman kedua pihak yang membuka damai dan dagang, dan yang membuka aliansi.
    pub age: u8,
    pub alliance_age: u8,
    /// Tawaran yang tidak dijawab selama ini batal sendiri.
    pub offer_seconds: i32,
    /// Jeda antara mengakhiri perjanjian dan berlakunya.
    pub notice_seconds: i32,
    /// Potongan upeti, persen.
    pub tribute_fee: i32,
}

/// Kota netral (`EKO-12`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownRules {
    /// Radius wilayahnya selama masih netral, petak.
    pub radius: i32,
    /// Bergabung setelah pengaruhnya mencapai ini.
    pub joins_at: i32,
    /// Pengaruh per menit dari tiap rute dagang ke kota itu.
    pub per_route: i32,
    /// Bermusuhan dengan penyerangnya selama ini setelah serangan terakhir.
    pub anger_seconds: i32,
    /// HP yang pulih per detik setelah tidak diserang lagi, per seribu.
    pub heal_per_mille: i32,
}

/// Hadiah reruntuhan (`EKO-15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Find {
    /// Sumber daya, dikali zaman penemunya.
    Stock(Cost),
    /// Peta kuno: daerah sejauh ini di sekelilingnya langsung dikenal, petak.
    Chart(i32),
}

/// Tentara bayaran (`EKO-21`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HireRules {
    pub age: u8,
    /// Kekayaan dibanding total biaya unit biasa, persen.
    pub percent: i32,
    /// Tentara yang menunggu di satu kubu, dan detik sampai satu yang baru datang.
    pub stock: u8,
    pub refill_seconds: i32,
    pub classes: Vec<UnitClass>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechDef {
    pub id: String,
    pub age: u8,
    pub category: Category,
    pub at: BuildingKind,
    pub cost: Cost,
    pub seconds: i32,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// `false` untuk riset yang belum bermanfaat di versi ini.
    #[serde(default = "yes")]
    pub offered: bool,
}

impl TechDef {
    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        in_range(&self.id, "zaman", self.age.into(), 1, GameData::AGES.into())?;
        in_range(&self.id, "seconds", self.seconds, 30, 45)?;
        // `EKO-22`: 20% dari biaya naik ke zaman berikutnya, zaman 10 memakai angka zaman 9.
        let want = data.age((self.age + 1).min(GameData::AGES)).cost.total() / 5;
        if self.cost.total() != want {
            return invalid(&self.id, format!("biaya {} seharusnya {want} (EKO-22)", self.cost.total()));
        }
        if self.offered && self.effects.is_empty() {
            return invalid(&self.id, "ditawarkan tanpa efek");
        }
        self.effects.iter().try_for_each(|effect| effect.validate_plain(&self.id, data))?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketRules {
    /// Potongan tiap penukaran, persen.
    pub fee: i32,
    /// Pergeseran harga per 100 unit, persen.
    pub shift_per_100: i32,
    /// Persen yang pulih per menit.
    pub recover_per_minute: i32,
    /// Harga tidak pernah keluar dari rentang ini, persen dari harga awal.
    pub min_price: i32,
    pub max_price: i32,
}

/// Kemenangan Wilayah (`PETA-6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandRules {
    /// Bagian daratan yang harus dikuasai, dan berapa menit tanpa terputus.
    pub percent: i32,
    pub minutes: i32,
}

/// Poin Kejayaan (`PETA-7`). Yang dibutuhkan ada di ukuran petanya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GloryRules {
    pub minutes: i32,
    /// Landmark sendiri, dan landmark lawan yang kotanya dikuasai.
    pub landmark: i32,
    pub seized: i32,
    /// Tiap kota netral yang bergabung, dan tiap jenis barang langka.
    pub joined: i32,
    pub good: i32,
}

/// Skor saat waktu habis (`PETA-9`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreRules {
    /// Menit saat skor tertinggi menang.
    pub minutes: i32,
    pub per_city: i32,
    pub per_age: i32,
    /// Sumber daya senilai ini, dalam pasukan atau bangunan yang masih berdiri, bernilai satu poin.
    pub value_per_point: i32,
}

/// Spesialisasi kota (`EKO-7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusRules {
    /// Zaman yang membukanya.
    pub age: u8,
    pub percent: i32,
    pub change_seconds: i32,
}

/// Atrisi di wilayah musuh (`EKO-18`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttritionRules {
    /// Zaman pemilik wilayah yang memulainya.
    pub age: u8,
    /// HP maksimum yang hilang per detik, per sepuluh ribu.
    pub per_10k: i32,
    pub grace_seconds: i32,
}

/// Kebijakan nasional (`EKO-8`). Semua angka selain zaman dan waktu dalam persen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyRules {
    pub age: u8,
    pub industry_age: u8,
    pub wait_seconds: i32,
    pub food: i32,
    pub commerce: i32,
    pub research: i32,
    pub units: i32,
    pub industry: i32,
}

/// Modal tambahan kalau laga dimulai setelah zaman 1 (`ZMN-5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LateStart {
    /// Tambahan stok untuk tiap zaman yang dilewati.
    pub stock: Cost,
    pub workers: u8,
}

/// Kereta antarstasiun (§4.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RailRules {
    /// Petak per detik.
    pub speed: i32,
    pub board_seconds: i32,
}

/// Aturan permainan yang bukan milik satu unit atau bangunan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub start_stock: Cost,
    pub start_workers: u8,
    pub late_start: LateStart,
    /// Menara dan kota menembakkan peluru, bukan panah, sejak zaman ini. Hanya tampilan.
    pub firearms_age: u8,
    /// Bendera negara menggantikan panji pola sejak zaman ini (`BGS-16`). Hanya tampilan.
    pub flag_age: u8,
    /// Lama pergantian gaya bangunan setelah naik zaman (`ZMN-3`).
    pub restyle_seconds: i32,
    pub rail: RailRules,
    /// Harga pekerja: dasar + tambahan × jumlah pekerja (`EKO-2`).
    pub worker_cost_base: i32,
    pub worker_cost_step: i32,
    pub territory_radius: i32,
    pub territory_per_age: i32,
    /// Jarak terdekat antara dua Balai Kota, petak.
    pub city_spacing: i32,
    /// Peningkatan lini seharga sekian unit (`ZMN-2`).
    pub upgrade_cost_units: i32,
    pub upgrade_seconds: i32,
    pub upgrade_spread_seconds: i32,
    /// Potongan per lawan yang lebih maju dan batasnya, persen (`ZMN-4`).
    pub catch_up_percent: i32,
    pub catch_up_max: i32,
    pub market: MarketRules,
    pub loot_percent: i32,
    pub capture_seconds: i32,
    /// Petak dari tepi Balai Kota.
    pub capture_radius: i32,
    /// HP kota sesudah direbut, persen.
    pub capture_hp_percent: i32,
    pub unrest_seconds: i32,
    pub unrest_output: i32,
    /// Ambang veteran dalam jumlah unit setara (`TMP-5`).
    pub veteran_kills: [i32; 3],
    pub veteran_percent: i32,
    /// Batas total bonus satu stat dan total potongan biaya, persen (`TMP-1`).
    pub stat_bonus_max: i32,
    pub cost_cut_max: i32,
    /// Tambahan kecepatan bangun per pekerja kedua dan seterusnya, persen.
    pub extra_builder_percent: i32,
    /// HP yang dipulihkan satu pekerja per detik saat memperbaiki, per seribu HP maksimum.
    pub repair_per_mille: i32,
    pub queue_limit: u8,
    /// Jarak deposit dari tepi bangunan pengumpul, petak.
    pub gather_radius: i32,
    /// Detik sampai satu petak hutan tumbuh satu satuan.
    pub naval: NavalRules,
    /// Unit di hutan hanya terlihat dari jarak ini, petak (§4.4).
    pub forest_reveal: i32,
    pub score: ScoreRules,
    pub land: LandRules,
    pub glory: GloryRules,
    pub focus: FocusRules,
    pub policy: PolicyRules,
    pub attrition: AttritionRules,
    /// Tambahan serangan bangunan per unit garnisun, persen (`TMP-7`).
    pub garrison_percent: i32,
    pub city_tax: TaxRules,
    pub trade: TradeRules,
    pub pacts: PactRules,
    pub towns: TownRules,
    /// Isi reruntuhan, dibagikan bergiliran di tiap peta.
    pub ruins: Vec<Find>,
    pub hire: HireRules,
    pub natives: NativeRules,
    pub heroes: HeroRules,
    pub landmark: LandmarkRules,
    /// Efek objek khas tiap kategori (`BGS-9`).
    pub heirlooms: Vec<(HeirloomKind, Vec<Boon>)>,
    pub militia: MilitiaRules,
    pub nomads: NomadRules,
    pub lakes: LakeRules,
    pub roads: RoadRules,
    /// Aturan khusus bangsa lainnya (§7.7).
    pub special: SpecialRules,
}

/// Pajak kota §4.1: Kekayaan per kota dalam persen hasil satu pekerja.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaxRules {
    pub age: u8,
    pub percent: i32,
}

impl Rules {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = "rules.ron";
        for (field, value, min, max) in [
            ("start_workers", i32::from(self.start_workers), 1, 50),
            ("late_start.workers", i32::from(self.late_start.workers), 0, 10),
            ("flag_age", self.flag_age.into(), 1, 10),
            ("restyle_seconds", self.restyle_seconds, 0, 60),
            ("rail.speed", self.rail.speed, 1, 50),
            ("rail.board_seconds", self.rail.board_seconds, 0, 60),
            ("worker_cost_base", self.worker_cost_base, 0, 1_000),
            ("worker_cost_step", self.worker_cost_step, 0, 100),
            ("territory_radius", self.territory_radius, 4, 40),
            ("territory_per_age", self.territory_per_age, 0, 5),
            ("city_spacing", self.city_spacing, 5, 60),
            ("upgrade_seconds", self.upgrade_seconds, 1, 600),
            ("upgrade_spread_seconds", self.upgrade_spread_seconds, 1, 600),
            ("market.fee", self.market.fee, 0, 90),
            ("market.min_price", self.market.min_price, 1, 100),
            ("market.max_price", self.market.max_price, 100, 1_000),
            ("loot_percent", self.loot_percent, 0, 100),
            ("capture_seconds", self.capture_seconds, 1, 600),
            ("capture_radius", self.capture_radius, 1, 20),
            ("capture_hp_percent", self.capture_hp_percent, 1, 100),
            ("queue_limit", i32::from(self.queue_limit), 1, 30),
            ("gather_radius", self.gather_radius, 1, 12),
            ("naval.fish_search", self.naval.fish_search, 1, 60),
            ("naval.launch_radius", self.naval.launch_radius, 1, 30),
            ("naval.launch_gap", self.naval.launch_gap, 0, self.naval.launch_radius),
            ("naval.shore_reach", self.naval.shore_reach, 1, 20),
            ("naval.landing_reach", self.naval.landing_reach, 1, 10),
            ("forest_reveal", self.forest_reveal, 1, 20),
            ("stat_bonus_max", self.stat_bonus_max, 0, 100),
            ("cost_cut_max", self.cost_cut_max, 0, 90),
            ("landmark.power_percent", self.landmark.power_percent, 0, 100),
            ("landmark.city_percent", self.landmark.city_percent, 0, 100),
            ("militia.hp_percent", self.militia.hp_percent, 1, 100),
            ("militia.seconds", self.militia.seconds, 1, 600),
            ("land.percent", self.land.percent, 1, 100),
            ("land.minutes", self.land.minutes, 1, 60),
            ("glory.minutes", self.glory.minutes, 1, 60),
            ("glory.landmark", self.glory.landmark, 0, 100),
            ("glory.seized", self.glory.seized, 0, 100),
            ("glory.joined", self.glory.joined, 0, 100),
            ("glory.good", self.glory.good, 0, 100),
            ("score.minutes", self.score.minutes, 1, 600),
            ("score.per_city", self.score.per_city, 0, 10_000),
            ("score.per_age", self.score.per_age, 0, 10_000),
            ("focus.percent", self.focus.percent, 0, 100),
            ("focus.change_seconds", self.focus.change_seconds, 0, 600),
            ("policy.wait_seconds", self.policy.wait_seconds, 0, 600),
            ("attrition.per_10k", self.attrition.per_10k, 0, 1_000),
            ("attrition.grace_seconds", self.attrition.grace_seconds, 0, 600),
            ("garrison_percent", self.garrison_percent, 0, 100),
            ("city_tax.age", self.city_tax.age.into(), 1, 10),
            ("city_tax.percent", self.city_tax.percent, 0, 1_000),
            ("policy.food", self.policy.food, 0, 100),
            ("policy.commerce", self.policy.commerce, 0, 100),
            ("policy.research", self.policy.research, 0, 90),
            ("policy.units", self.policy.units, 0, 90),
            ("policy.industry", self.policy.industry, 0, 90),
            ("score.value_per_point", self.score.value_per_point, 1, 10_000),
            ("trade.tiles_per_worker", self.trade.tiles_per_worker, 1, 500),
            ("trade.min_tiles", self.trade.min_tiles, 1, self.trade.max_tiles),
            ("trade.max_tiles", self.trade.max_tiles, 1, 400),
            ("trade.foreign_percent", self.trade.foreign_percent, 0, 200),
            ("trade.load_seconds", self.trade.load_seconds, 0, 60),
            ("trade.spoils_seconds", self.trade.spoils_seconds, 0, 600),
            ("pacts.age", self.pacts.age.into(), 1, 10),
            ("pacts.alliance_age", self.pacts.alliance_age.into(), self.pacts.age.into(), 10),
            ("pacts.offer_seconds", self.pacts.offer_seconds, 1, 600),
            ("pacts.notice_seconds", self.pacts.notice_seconds, 0, 600),
            ("pacts.tribute_fee", self.pacts.tribute_fee, 0, 100),
            ("towns.radius", self.towns.radius, 4, 40),
            ("towns.joins_at", self.towns.joins_at, 1, 10_000),
            ("towns.per_route", self.towns.per_route, 0, 1_000),
            ("towns.anger_seconds", self.towns.anger_seconds, 1, 600),
            ("towns.heal_per_mille", self.towns.heal_per_mille, 0, 1_000),
            ("hire.age", self.hire.age.into(), 1, 10),
            ("hire.percent", self.hire.percent, 100, 1_000),
            ("hire.stock", self.hire.stock.into(), 1, 50),
            ("hire.refill_seconds", self.hire.refill_seconds, 1, 600),
        ] {
            in_range(item, field, value, min, max)?;
        }
        for find in &self.ruins {
            match find {
                Find::Stock(stock) => stock.validate(item)?,
                Find::Chart(radius) => in_range(item, "ruins", *radius, 1, 100)?,
            }
        }
        if self.ruins.is_empty() || !self.hire.classes.iter().all(|class| class.has_line()) {
            return invalid(item, "reruntuhan harus berisi dan tentara bayaran harus dari kelas berlini");
        }
        for kind in HeirloomKind::ALL {
            if !self.heirlooms.iter().any(|(known, boons)| *known == kind && !boons.is_empty()) {
                return invalid(item, format!("objek khas {kind:?} belum punya efek"));
            }
        }
        self.late_start.stock.validate(item)?;
        self.start_stock.validate(item)
    }

    /// Bagian yang menyebut unit, jadi diperiksa setelah daftar unitnya sah.
    pub(crate) fn validate_boons(&self, data: &GameData) -> Result<(), DataError> {
        self.natives.validate(data)?;
        self.nomads.validate(data)?;
        self.lakes.validate()?;
        self.roads.validate()?;
        self.special.validate()?;
        self.heroes.validate(data)?;
        self.heirlooms
            .iter()
            .flat_map(|(_, boons)| boons)
            .try_for_each(|boon| boon.validate("rules.ron heirlooms", Bearer::Nation, data))
    }
}

/// Kapan bot mendirikan kota berikutnya. Balai Kota semahal sepasukan kecil, jadi bot yang terburu-buru
/// kalah jumlah.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityPlan {
    /// Zaman paling awal.
    pub age: u8,
    /// Persen dari pekerja yang dikejar di zaman itu.
    pub workers: i32,
    /// Persen dari pasukan yang dikumpulkan sebelum menyerang.
    #[serde(default)]
    pub army: i32,
}

/// Satu tingkat bot (§9). Gaya mainnya data, bukan kode (`BOT-4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BotLevel {
    pub id: String,
    pub commands_per_minute: i32,
    pub reaction_ticks: i32,
    /// Pekerja yang dikejar per zaman, sampai zaman tertinggi yang terbuka.
    pub workers: Vec<i32>,
    /// Pasukan yang dikumpulkan sebelum menyerang, dalam populasi, per zaman.
    pub army_to_attack: Vec<i32>,
    /// Pasukan darat paling banyak, dalam populasi, per zaman. Kosong berarti sampai batas penduduknya.
    #[serde(default)]
    pub army_limit: Vec<i32>,
    /// Menit paling awal menyerang.
    pub first_attack_minute: i32,
    /// Zaman paling awal menyerang (§9).
    #[serde(default)]
    pub first_attack_age: u8,
    /// Pembagian pekerja per sumber daya, per zaman. Hanya perbandingannya yang dipakai.
    pub gather: Vec<Cost>,
    /// Pembagian pasukan per kelas sebelum disesuaikan dengan pasukan lawan.
    pub army: Vec<(UnitClass, i32)>,
    /// Pekerja minimal sebelum menabung untuk landmark bangsanya. Terlalu dini membuatnya tertinggal.
    pub landmark_workers: i32,
    pub city: CityPlan,
    /// Bangunan selain tempat kerja: jenis, pekerja minimal, dan jumlah yang dikejar.
    pub buildings: Vec<(BuildingKind, i32, u8)>,
    /// Persen pemasukan yang ditabung untuk naik zaman, per zaman. Kosong berarti naik zaman
    /// didahulukan begitu ekonominya siap.
    #[serde(default)]
    pub savings: Vec<i32>,
    /// Spesialisasi kota pertama, kedua, dan seterusnya. Kota yang direbut ikut giliran berikutnya.
    pub focus: Vec<Focus>,
    /// Kebijakan nasional sejak zaman tertentu, urut dari zaman yang paling awal.
    pub policies: Vec<(u8, Policy)>,
    /// Yang dikejar di peta yang lawannya hanya bisa dicapai dengan kapal.
    pub sea: SeaPlan,
    /// Pesawat yang dikejar per zaman, dalam populasi. Kosong berarti tidak pernah membuat pesawat.
    #[serde(default)]
    pub air: Vec<i32>,
    /// Dagang, tentara bayaran, dan perundingan.
    #[serde(default)]
    pub trade: TradePlan,
    /// Membalas senjata strategis dengan senjata strategis (`TMP-8`). Tidak pernah menembak lebih dulu.
    #[serde(default)]
    pub retaliates: bool,
    /// Memulai proyek Superinteligensi Selaras kalau perkiraannya aman (`ZAI-8`).
    #[serde(default)]
    pub projects: bool,
    /// Tambahan pemasukan dalam persen (§9). Selalu ditulis di layar pemilihan.
    #[serde(default)]
    pub income: u8,
    /// Yang bisa dilakukan tingkat ini di luar permainan dasarnya.
    #[serde(default)]
    pub skills: Vec<BotSkill>,
    /// Hanya untuk pengukuran, tidak ditawarkan di menu.
    #[serde(default)]
    pub hidden: bool,
}

/// Kecakapan bot (`BOT-2`). Tingkat yang tidak menyebutnya bermain seperti sebelum kecakapan itu ada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BotSkill {
    /// Menghitung kekuatan yang terlihat per wilayah: menyerang yang lemah dan menghindari yang kuat.
    Influence,
    /// Rombongan yang pasti kalah pulang, bukan bertempur sampai habis. Butuh `Influence`.
    Retreat,
    /// Menembakkan senjata strategis lebih dulu, hanya ke lawan yang sedang menghitung mundur.
    Preempt,
}

/// Rencana dagang satu tingkat bot. Kosong berarti tidak pernah berdagang lewat rute.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradePlan {
    /// Karavan dan kapal dagang per zaman.
    pub carriers: Vec<i32>,
    /// Hasil per menit yang membuat satu rute layak dibuka.
    pub least_route: i32,
    /// Pedagang barang langka per zaman.
    pub merchants: Vec<i32>,
    /// Tentara baru disewa kalau Kekayaannya sebanyak ini.
    pub hire_above: i32,
    /// Jeda antara dua tawaran perjanjian.
    pub parley_minutes: i32,
    /// Zaman terakhir bot menawarkan damai sendiri. Tawaran pemain tetap ia pertimbangkan.
    #[serde(default)]
    pub parley_age: u8,
    /// Bot mengakhiri damai dan dagang setelah sekian menit. 0 berarti tidak pernah.
    #[serde(default)]
    pub truce_minutes: i32,
}

/// Rencana laut satu tingkat bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeaPlan {
    /// Dermaga ke sekian didirikan setelah pekerjanya sebanyak ini.
    pub docks: Vec<i32>,
    /// Kapal nelayan per zaman.
    pub fishers: Vec<i32>,
    /// Kapal perang per zaman, dalam populasi.
    pub fleet: Vec<i32>,
}

impl BotLevel {
    #[must_use]
    pub fn can(&self, skill: BotSkill) -> bool {
        self.skills.contains(&skill)
    }

    pub(crate) fn validate(&self) -> Result<(), DataError> {
        in_range(&self.id, "income", self.income.into(), 0, 100)?;
        if self.can(BotSkill::Retreat) && !self.can(BotSkill::Influence) {
            return invalid(&self.id, "Retreat butuh Influence");
        }
        in_range(&self.id, "commands_per_minute", self.commands_per_minute, 1, 1_000)?;
        in_range(&self.id, "reaction_ticks", self.reaction_ticks, 0, 600)?;
        if self.workers.is_empty() || self.army_to_attack.is_empty() {
            return invalid(&self.id, "workers dan army_to_attack tidak boleh kosong");
        }
        in_range(&self.id, "landmark_workers", self.landmark_workers, 1, 500)?;
        in_range(&self.id, "city.age", self.city.age.into(), 1, GameData::AGES.into())?;
        in_range(&self.id, "city.workers", self.city.workers, 0, 100)?;
        in_range(&self.id, "city.army", self.city.army, 0, 100)?;
        self.army_limit.iter().try_for_each(|limit| in_range(&self.id, "army_limit", *limit, 1, 500))?;
        // Pasukan yang tidak pernah cukup besar untuk berangkat hanya akan diam di kotanya.
        let of_age = |list: &[i32], age: usize| list.get(age).or(list.last()).copied();
        let out_of_reach = |age| of_age(&self.army_limit, age) < of_age(&self.army_to_attack, age);
        if !self.army_limit.is_empty() && (0..usize::from(GameData::AGES)).any(out_of_reach) {
            return invalid(&self.id, "army_limit lebih kecil dari army_to_attack");
        }
        if self.gather.iter().any(|share| share.total() <= 0) || self.gather.is_empty() {
            return invalid(&self.id, "gather harus berisi pembagian pekerja tiap zaman");
        }
        self.savings.iter().try_for_each(|percent| in_range(&self.id, "savings", *percent, 1, 100))?;
        if self.focus.is_empty() {
            return invalid(&self.id, "focus harus berisi minimal satu spesialisasi");
        }
        if self.sea.docks.is_empty() || self.sea.fishers.is_empty() || self.sea.fleet.is_empty() {
            return invalid(&self.id, "sea harus berisi docks, fishers, dan fleet");
        }
        if self.army.is_empty() || self.army.iter().any(|(class, share)| !class.has_line() || *share <= 0) {
            return invalid(&self.id, "army hanya boleh berisi kelas tempur dengan angka positif");
        }
        Ok(())
    }
}

/// Aturan laut yang tidak ada angkanya di spesifikasi. Semuanya dalam petak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavalRules {
    /// Sejauh ini kapal nelayan mencari ikan sendiri.
    pub fish_search: i32,
    /// Kapal baru muncul paling jauh sejauh ini dari tepi Dermaga.
    pub launch_radius: i32,
    /// Jarak ini dari tepi Dermaga paling disukai, supaya kapal baru tidak tertutup atapnya.
    pub launch_gap: i32,
    /// Pekerja membangun dan mengurus bangunan di air dari pantai sejauh ini.
    pub shore_reach: i32,
    /// Jarak naik dan turun antara kapal dan daratan.
    pub landing_reach: i32,
}
