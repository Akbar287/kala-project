//! Lawan komputer (§9).
//!
//! Bot memakai [`View`], jadi ia hanya tahu yang terlihat olehnya, dan keluarannya perintah biasa
//! (`BOT-1`). Semua keputusannya bilangan bulat dan dibatasi jumlah langkah per tick (`BOT-3`).

mod aerial;
mod commerce;
mod crisis;
mod economy;
mod future;
mod heroes;
mod influence;
mod military;
mod natives;
mod naval;
mod nomad;
mod race;
mod site;
mod student;
mod table;

use aerial::Sky;
use crisis::Feud;
use economy::Reserve;
use influence::Influence;
use kala_data::{BotLevel, BuildingKind, Command, Cost, PlayerCommand, UnitClass};
use kala_sim::{Duty, OwnUnit, Pcg32, Survey, View};
use military::{Threat, War};
use naval::Sea;
use nomad::Nomad;
use race::Prey;
use site::Search;

use serde::{Deserialize, Serialize};
pub use student::Student;
pub use table::{Playback, Table};

/// Satu perintah menghabiskan sekian jatah: 60 detik × 10 tick.
const COMMAND_COST: i32 = 600;
/// Jatah yang boleh ditabung, supaya bot tidak memberi puluhan perintah sekaligus.
const SAVED_COMMANDS: i32 = 3;
/// Kalau tidak ada yang perlu dikerjakan, bot melihat lagi setelah sekian tick.
const LOOK_EVERY: u32 = 5;
/// Penganggur sebanyak ini berarti tempat kerja jauh tertinggal dari pekerjanya. Tempat bangunan dicari
/// sekian kali lebih cepat, dan pembangunnya ditambah.
const CROWD: u32 = 8;
const HASTE: u32 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bot {
    level: BotLevel,
    /// `level` sudah disesuaikan dengan gaya bangsanya (`BOT-4`).
    styled: bool,
    rng: Pcg32,
    seq: u32,
    allowance: i32,
    rest_until: u32,
    /// Dibaca ulang setiap kali bot berpikir.
    #[serde(skip)]
    survey: Survey,
    search: Option<Search>,
    /// Pekerja yang menganggur saat terakhir dilihat.
    idle: u32,
    /// Jenis bangunan yang baru saja tidak menemukan tempat, dan kapan boleh dicoba lagi.
    no_room: Vec<u32>,
    /// Yang sedang ditabung.
    reserve: Reserve,
    /// Pemasukan yang disisihkan untuk naik zaman, dalam perseratus kali per menit.
    bank: i64,
    /// Tabungan itu dalam sumber daya.
    locked: Cost,
    threat: Option<Threat>,
    war: War,
    sea: Sea,
    sky: Sky,
    nomad: Nomad,
    /// Kapan paling cepat menawarkan perjanjian lagi (`EKO-13`).
    parley: u32,
    /// Kapan damai yang sekarang terlihat pertama kali.
    truce: Option<u32>,
    /// Populasi lawan yang pernah terlihat, per kelas. Perlahan dilupakan.
    seen: [i32; UnitClass::COUNT],
    /// Unit otonom lawan yang pernah terlihat, dalam perseratus. Perlahan dilupakan.
    robots: i32,
    influence: Influence,
    #[serde(skip)]
    sightings: Vec<i32>,
    /// Senjata strategis yang ditujukan kepadanya (`TMP-8`).
    feud: Feud,
    /// Lawan yang harus dihentikan (§8.3). Dibaca ulang setiap kali bot berpikir.
    #[serde(skip)]
    prey: Option<Prey>,
}

impl Bot {
    /// `level` dari `bots.ron`. Seed yang sama selalu menghasilkan bot yang sama.
    #[must_use]
    pub fn new(level: &BotLevel, seed: u64, player: u8) -> Self {
        Self {
            level: level.clone(),
            styled: false,
            rng: Pcg32::new(seed, 100 + u64::from(player)),
            seq: 0,
            allowance: COMMAND_COST,
            // Bot tidak semuanya berpikir di tick yang sama.
            rest_until: u32::from(player) % LOOK_EVERY,
            survey: Survey::default(),
            search: None,
            idle: 0,
            no_room: vec![0; BuildingKind::ALL.len()],
            reserve: Reserve::default(),
            bank: 0,
            locked: Cost::default(),
            threat: None,
            war: War::default(),
            sea: Sea::default(),
            sky: Sky::default(),
            nomad: Nomad::default(),
            // Tawaran para bot tidak datang bersamaan.
            parley: u32::from(player) * 30 * kala_data::TICKS_PER_SECOND,
            truce: None,
            seen: [0; UnitClass::COUNT],
            robots: 0,
            influence: Influence::default(),
            sightings: Vec::new(),
            feud: Feud::default(),
            prey: None,
        }
    }

    /// Nama tingkatnya di `bots.ron`.
    #[must_use]
    pub fn level(&self) -> &str {
        &self.level.id
    }

    /// Satu langkah berpikir. Paling banyak satu perintah per tick.
    pub fn act(&mut self, view: &View<'_>) -> Option<PlayerCommand> {
        if view.me().is_defeated() || view.is_over() {
            return None;
        }
        // Bangsanya baru diketahui dari dunianya.
        if !self.styled {
            self.level = self.level.styled(&view.data().styles, view.styles());
            self.styled = true;
        }
        self.allowance = (self.allowance + self.level.commands_per_minute).min(COMMAND_COST * SAVED_COMMANDS);
        let turns = if self.is_crowded() { HASTE } else { 1 };
        if let Some(search) = &mut self.search {
            (0..turns).for_each(|_| search.advance(view));
        }
        self.nomad.advance(view);
        self.set_aside(view);
        if self.allowance < COMMAND_COST || view.tick() < self.rest_until {
            return None;
        }
        view.survey(&mut self.survey);
        self.remember();
        self.sense(view);
        self.watch_warheads(view);
        self.watch_races(view);
        let idle = |unit: &&OwnUnit| unit.class == UnitClass::Civ && unit.duty == Duty::Idle;
        self.idle = self.survey.units.iter().filter(idle).count() as u32;
        let Some(command) = self.decide(view) else {
            self.rest_until = view.tick() + LOOK_EVERY;
            return None;
        };
        if matches!(command, Command::AdvanceAge { .. }) {
            self.bank = 0;
        }
        self.allowance -= COMMAND_COST;
        self.seq += 1;
        Some(PlayerCommand { tick: view.tick() + 1, player: view.player(), seq: self.seq, command })
    }

    /// Yang paling mendesak lebih dulu.
    fn decide(&mut self, view: &View<'_>) -> Option<Command> {
        self.plan_savings(view);
        let defence = self.defend(view);
        self.dodge(view)
            .or_else(|| self.evacuate(view))
            .or_else(|| self.launch(view))
            .or_else(|| self.strike(view))
            .or(defence)
            .or_else(|| self.employ(view))
            .or_else(|| self.train_worker(view))
            .or_else(|| self.build(view))
            .or_else(|| self.advance(view))
            .or_else(|| self.begin_project(view))
            .or_else(|| self.govern(view))
            .or_else(|| self.tune_programs(view))
            .or_else(|| self.choose_autonomy(view))
            .or_else(|| self.wander(view))
            .or_else(|| self.negotiate(view))
            .or_else(|| self.upgrade(view))
            .or_else(|| self.lead(view))
            .or_else(|| self.train_hero(view))
            .or_else(|| self.direct_natives(view))
            .or_else(|| self.pitch_camp(view))
            .or_else(|| self.train_ship(view))
            .or_else(|| self.sail_fleet(view))
            .or_else(|| self.train_plane(view))
            .or_else(|| self.fly(view))
            .or_else(|| self.train_support(view))
            .or_else(|| self.train_native(view))
            .or_else(|| self.train_trader(view))
            .or_else(|| self.send_traders(view))
            .or_else(|| self.supply(view))
            .or_else(|| self.train_soldier(view))
            .or_else(|| self.hire(view))
            .or_else(|| self.attack(view))
            .or_else(|| self.research(view))
            .or_else(|| self.scout(view))
            .or_else(|| self.trade(view))
            .or_else(|| self.rebalance(view))
    }

    /// Angka tingkat bot untuk zaman ini, atau 0 kalau daftarnya kosong.
    fn by_age(numbers: &[i32], view: &View<'_>) -> i32 {
        let age = usize::from(view.me().age() - 1);
        numbers.get(age).or(numbers.last()).copied().unwrap_or(0)
    }

    /// Stoknya cukup untuk membeli ini tanpa memakai tabungan.
    fn can_spend(&self, view: &View<'_>, cost: &Cost) -> bool {
        let stock = view.me().stock();
        let needed = cost.amounts().into_iter().zip(self.reserve.amounts());
        stock.into_iter().zip(needed).all(|(have, (need, kept))| need == 0 || have >= need + kept)
    }

    /// Banyak pekerja menunggu tempat kerja, misalnya di awal laga yang mulai dari zaman akhir.
    const fn is_crowded(&self) -> bool {
        self.idle >= CROWD
    }

    fn count(&self, kind: BuildingKind) -> usize {
        self.survey.buildings.iter().filter(|building| building.kind == kind).count()
    }
}

/// Jarak kuadrat dalam satuan posisi.
fn gap(a: (i32, i32), b: (i32, i32)) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    dx * dx + dy * dy
}

/// Dua titik berjarak paling jauh sekian petak.
fn within(a: (i32, i32), b: (i32, i32), tiles: i32) -> bool {
    let reach = i64::from(tiles * kala_data::TILE);
    gap(a, b) <= reach * reach
}
