//! Angka untuk aturan khusus bangsa (§7.7). Yang dibuat lebih dulu punya bagiannya sendiri di `rules.ron`:
//! `nomads`, `lakes`, dan `roads`.

use super::{BuildingKind, DataError, Hold, Resource, Terrain, UnitClass, Who, in_range, invalid, unique};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecialRules {
    pub terraces: TerraceRules,
    pub gifts: GiftRules,
    pub fund: FundRules,
    pub echo: EchoRules,
    pub local: LocalRules,
    pub toll: TollRules,
    pub guardians: GuardianRules,
    pub flag: FlagRules,
    pub ruins: RuinRules,
    pub levy: LevyRules,
    pub people: PeopleRules,
    pub squads: SquadRules,
    pub notice: NoticeRules,
    /// Tempat untuk pasukan sekutu di Dermaga sewaan (`BaseLease`).
    pub lease: Hold,
    pub tunnels: TunnelRules,
    pub wagons: WagonRules,
    pub stilts: StiltRules,
    pub atolls: AtollRules,
    pub posts: PostRules,
    pub loans: LoanRules,
    pub canals: CanalRules,
    pub hauls: HaulRules,
    pub chains: ChainRules,
}

/// Ladang di lereng (`TerraceFarm`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerraceRules {
    pub terrain: Vec<Terrain>,
    /// Hasil dasarnya dibanding padang rumput, persen.
    pub percent: i32,
}

/// Objek khas sendiri dan milik sekutu (`DoubleGood`, `SharedGoods`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GiftRules {
    /// Efek objek khas milik sendiri, persen dari biasanya.
    pub own_percent: i32,
    /// Bagian efek objek khas sekutu yang ikut terasa, persen.
    pub shared_percent: i32,
}

/// Dana abadi (`SovereignFund`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FundRules {
    /// Bagian hasil Energi yang disimpan, persen.
    pub share_percent: i32,
    /// Kekayaan per menit dari isinya, persen.
    pub yield_percent: i32,
}

/// Kota yang jatuh tetap bekerja lewat jaringan (`DigitalNation`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EchoRules {
    pub seconds: i32,
}

/// Bonus yang dipilih tiap kota (`LocalBonus`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalRules {
    pub percent: i32,
    /// Kunci teks tiap pilihan dan sumber daya yang ditambahnya.
    pub choices: Vec<(String, Vec<Resource>)>,
}

/// Tol di perairan sendiri (`SeaToll`, `Canal`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TollRules {
    /// Bagian nilai muatan satu perjalanan, persen.
    pub percent: i32,
}

/// Kekayaan yang hilang dari yang berperang dengannya (`Guardians`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardianRules {
    pub percent: i32,
    /// Masih terasa selama ini setelah damai.
    pub seconds: i32,
}

/// Bendera kapal dagang yang netral (`NeutralFlag`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlagRules {
    /// Lama benderanya hilang setelah kapal perangnya menyerang.
    pub seconds: i32,
}

/// Bangunan ekonomi yang hancur melukai musuh di sekitarnya (`ScorchedEarth`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuinRules {
    /// Di zaman 1. Zaman berikutnya dikalikan pengganda zaman.
    pub damage: i32,
    pub tiles: i32,
}

/// Pekerja yang bertempur di pegunungan (`MountainLevy`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevyRules {
    pub terrain: Vec<Terrain>,
    /// Sejauh ini dari medan itu masih berlaku, petak.
    pub tiles: i32,
}

/// Bangsa tanpa tentara tetap (`NoStandingArmy`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleRules {
    /// Bangunan yang terkunci, dan zaman terbukanya.
    pub locks: Vec<BuildingKind>,
    pub age: u8,
    /// Milisi untuk tiap kota yang diserang, dan jedanya dalam detik.
    pub militia: u8,
    pub wait: i32,
}

/// Regu yang pulang utuh (`SafeReturn`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SquadRules {
    pub size: i32,
    /// Yang sejauh ini dari pertempurannya masih satu regu, petak.
    pub tiles: i32,
    /// Jeda antarhadiah, detik.
    pub wait: i32,
}

/// Perang yang harus diumumkan lebih awal (`WarNotice`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticeRules {
    pub seconds: i32,
}

/// Terowongan antarbangunan (`Tunnels`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TunnelRules {
    pub joins: Vec<BuildingKind>,
    /// Daya muat bangunan yang biasanya tidak punya tempat, dan kelas yang muat di terowongannya.
    pub hold: Hold,
    pub tiles: i32,
    /// Sekali jalan, dan lamanya dalam detik.
    pub batch: u8,
    pub seconds: i32,
}

/// Benteng dari gerobak dan kendaraan (`WagonFort`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WagonRules {
    pub walls: Who,
    pub count: i32,
    /// Dindingnya dicari sejauh ini dari yang berlindung, petak.
    pub tiles: i32,
    /// Perubahan kerusakan di dalamnya, persen, dan kelas yang terlindungi.
    pub percent: i32,
    pub shelters: Vec<UnitClass>,
}

/// Bangunan bertiang di air dangkal (`BuildOnWater`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StiltRules {
    pub kinds: Vec<BuildingKind>,
    pub terrain: Vec<Terrain>,
    /// Paling jauh dari daratan, petak.
    pub tiles: i32,
}

/// Kota yang menimbun pulaunya sendiri di atas karang (`AtollCity`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AtollRules {
    pub terrain: Vec<Terrain>,
    /// Lebar tanah di sekeliling Balai Kota, petak, dan medannya.
    pub rim: u8,
    pub land: Terrain,
}

/// Pos Dagang di tanah tak bertuan (`TradePost`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostRules {
    /// Kekayaan tiap pos per menit.
    pub wealth: i32,
}

/// Bangunan khas yang dipinjam dari budaya lain (`BorrowedBuilding`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoanRules {
    /// Zaman saat pilihannya terbuka.
    pub age: u8,
}

/// Air di antara dua perairan (`Canal`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanalRules {
    /// Medan petaknya setelah selesai digali.
    pub terrain: Terrain,
    /// Kapal dagang asing membayar tol sedekat ini, petak.
    pub tiles: i32,
}

/// Kapal kecil yang diseret lewat daratan (`Portage`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HaulRules {
    pub terrain: Vec<Terrain>,
    /// Daratan terlebar di antara dua perairan, petak.
    pub tiles: i32,
    /// Kecepatannya di darat dibanding di air, persen.
    pub percent: i32,
}

/// Rantai dari benteng ke seberang sungai (`RiverChain`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChainRules {
    pub kinds: Vec<BuildingKind>,
    /// Benteng paling jauh sekian petak dari tepi air.
    pub bank: i32,
    /// Sungai terlebar yang bisa ditutup, petak.
    pub tiles: i32,
}

impl SpecialRules {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = "rules.ron special";
        in_range(item, "terraces.percent", self.terraces.percent, 1, 300)?;
        in_range(item, "gifts.own_percent", self.gifts.own_percent, 100, 400)?;
        in_range(item, "gifts.shared_percent", self.gifts.shared_percent, 1, 100)?;
        in_range(item, "fund.share_percent", self.fund.share_percent, 1, 100)?;
        in_range(item, "fund.yield_percent", self.fund.yield_percent, 1, 100)?;
        in_range(item, "echo.seconds", self.echo.seconds, 1, 3_600)?;
        in_range(item, "local.percent", self.local.percent, 1, 100)?;
        unique("pilihan bonus lokal", self.local.choices.iter().map(|(id, _)| id))?;
        if self.local.choices.len() < 2 || self.local.choices.iter().any(|(_, goods)| goods.is_empty()) {
            return invalid(item, "bonus lokal butuh paling sedikit dua pilihan yang ada isinya");
        }
        in_range(item, "toll.percent", self.toll.percent, 1, 50)?;
        in_range(item, "guardians.percent", self.guardians.percent, 1, 50)?;
        in_range(item, "guardians.seconds", self.guardians.seconds, 0, 600)?;
        in_range(item, "flag.seconds", self.flag.seconds, 1, 600)?;
        in_range(item, "ruins.damage", self.ruins.damage, 1, 500)?;
        in_range(item, "ruins.tiles", self.ruins.tiles, 1, 8)?;
        in_range(item, "levy.tiles", self.levy.tiles, 0, 8)?;
        in_range(item, "people.age", self.people.age.into(), 1, 10)?;
        in_range(item, "people.militia", self.people.militia.into(), 1, 20)?;
        in_range(item, "people.wait", self.people.wait, 1, 600)?;
        in_range(item, "squads.size", self.squads.size, 1, 50)?;
        in_range(item, "squads.tiles", self.squads.tiles, 1, 40)?;
        in_range(item, "squads.wait", self.squads.wait, 1, 600)?;
        in_range(item, "notice.seconds", self.notice.seconds, 1, 600)?;
        in_range(item, "tunnels.tiles", self.tunnels.tiles, 1, 100)?;
        in_range(item, "tunnels.batch", self.tunnels.batch.into(), 1, 50)?;
        in_range(item, "tunnels.seconds", self.tunnels.seconds, 1, 120)?;
        in_range(item, "wagons.count", self.wagons.count, 3, 50)?;
        in_range(item, "wagons.tiles", self.wagons.tiles, 2, 20)?;
        in_range(item, "wagons.percent", self.wagons.percent, -90, -1)?;
        in_range(item, "stilts.tiles", self.stilts.tiles, 1, 10)?;
        in_range(item, "atolls.rim", self.atolls.rim.into(), 1, 6)?;
        in_range(item, "posts.wealth", self.posts.wealth, 1, 200)?;
        in_range(item, "loans.age", self.loans.age.into(), 1, 10)?;
        in_range(item, "canals.tiles", self.canals.tiles, 1, 8)?;
        in_range(item, "hauls.tiles", self.hauls.tiles, 1, 20)?;
        in_range(item, "hauls.percent", self.hauls.percent, 5, 100)?;
        in_range(item, "chains.bank", self.chains.bank, 0, 10)?;
        in_range(item, "chains.tiles", self.chains.tiles, 1, 30)?;
        self.lease.validate("rules.ron special.lease")?;
        self.tunnels.hold.validate("rules.ron special.tunnels")
    }
}
