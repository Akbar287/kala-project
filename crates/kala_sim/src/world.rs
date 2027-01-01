use crate::avoid::Grid;
use crate::buildings::{Buildings, Job};
use crate::crisis::Crisis;
use crate::diplomacy::Bond;
use crate::fog::Fog;
use crate::hash::Hasher;
use crate::heroes::Zone;
use crate::lesson::LessonRun;
use crate::neutral::Sway;
use crate::players::Player;
use crate::race::Races;
use crate::tables::Tables;
use crate::territory::Territory;
use crate::units::{Queues, Task, Units};
use crate::{FlowCache, Map, Pcg32};
use kala_data::{
    BuildingKind, Code, EntityId, GameData, Incident, Lineup, Missile, Pact, PlayerCommand, Resource, SEATS, Scenario,
    TICKS_PER_SECOND, TILE, Terrain, Travel, UnitClass, UnitDef,
};
use serde::{Deserialize, Serialize};

/// Hash keadaan dihitung tiap sekian tick (§12.4).
const HASH_EVERY: u32 = 10;

/// Kejadian selama satu tick. Hanya untuk tampilan dan bot, tidak memengaruhi simulasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Shot {
        from: (i32, i32),
        to: (i32, i32),
        missile: Missile,
        /// Penembak dan sasarannya sedang di udara.
        high: [bool; 2],
    },
    /// Unit gugur di sini.
    Fell {
        at: (i32, i32),
        kind: u8,
        owner: u8,
        face: (i8, i8),
    },
    Collapse {
        at: (i32, i32),
        kind: BuildingKind,
        owner: u8,
        founder: u8,
        age: u8,
        plain: bool,
    },
    /// Pusat data mati karena Energi pemiliknya habis (`ZAI-1`).
    Dark {
        player: u8,
        at: (i32, i32),
    },
    /// Insiden menimpa pemain ini (`ZAI-7`).
    Incident {
        player: u8,
        what: Incident,
    },
    /// Serangan siber mengenai tempat ini (`ZAI-4`).
    Struck {
        by: u8,
        at: (i32, i32),
        tiles: i32,
    },
    /// Sekian unit otonom pemain ini lumpuh (`ZAI-4`).
    Stunned {
        player: u8,
        by: u8,
        count: i32,
        at: (i32, i32),
    },
    /// Serangan siber ke pemain ini ditangkal (`ZAI-2`).
    Warded {
        player: u8,
        by: u8,
        at: (i32, i32),
    },
    /// Senjata strategis meluncur ke tempat ini (`TMP-8`).
    Launched {
        by: u8,
        at: (i32, i32),
    },
    /// Senjata strategis jatuh di sini.
    Blast {
        at: (i32, i32),
        tiles: i32,
    },
    /// Jam Krisis naik (`ZAI-9`).
    Clock {
        value: i32,
    },
    /// Rombongan AI Liar datang dari sini (`ZAI-9`).
    Invaded {
        at: (i32, i32),
    },
    /// Hitung mundur Wilayah atau Kejayaan pemain ini mulai atau berhenti.
    Race {
        player: u8,
        way: Ending,
        on: bool,
    },
    /// Proyek Superinteligensi Selaras dimulai di sini (`ZAI-8`).
    ProjectStarted {
        player: u8,
        at: (i32, i32),
    },
    ProjectFailed {
        player: u8,
    },
    /// Kota pemain ini dihancurkan AI Liar.
    Razed {
        player: u8,
        at: (i32, i32),
    },
    /// Program mati karena komputasinya kurang (`ZAI-2`).
    ProgramLost {
        player: u8,
        program: u8,
    },
    /// Isi satu bangunan lawan mulai terbaca (`BGS-6`).
    Read {
        by: u8,
        kind: BuildingKind,
        at: (i32, i32),
    },
    /// Bangunan `owner` dilumpuhkan unit `by` (`BGS-6`).
    Halted {
        by: u8,
        owner: u8,
        kind: BuildingKind,
        at: (i32, i32),
    },
    /// Prajurit baru bergabung di sini (`SafeReturn`).
    Recruited {
        player: u8,
        at: (i32, i32),
    },
    /// Pemain ini merampas muatan pengangkut barang (`EKO-10`).
    Raided {
        player: u8,
        amount: i32,
        at: (i32, i32),
    },
    /// Isi petak ini habis, atau medannya berubah.
    Ground {
        cell: u32,
    },
    Researched {
        player: u8,
        tech: u8,
    },
    Upgraded {
        player: u8,
        unit: u8,
    },
    Advanced {
        player: u8,
        age: u8,
    },
    Captured {
        by: u8,
        from: u8,
    },
    Defeated {
        player: u8,
    },
    /// Penerjun sampai di tanah.
    Dropped {
        unit: EntityId,
    },
    /// Pertandingan selesai, dan pemenangnya kalau ada.
    Over {
        player: Option<u8>,
    },
    /// Perjanjian ditawarkan, ditolak, disepakati, mulai diakhiri, dan berakhir (`EKO-13`).
    Offered {
        by: u8,
        to: u8,
        pact: Pact,
    },
    Declined {
        by: u8,
        to: u8,
    },
    Agreed {
        by: u8,
        with: u8,
        pact: Pact,
    },
    Ending {
        by: u8,
        with: u8,
        pact: Pact,
    },
    Lapsed {
        a: u8,
        b: u8,
        pact: Pact,
    },
    /// Upeti yang sampai, setelah dipotong.
    Tribute {
        from: u8,
        to: u8,
        resource: Resource,
        amount: i32,
    },
    /// Kota netral bergabung sukarela (`EKO-12`).
    Joined {
        player: u8,
        at: (i32, i32),
    },
    /// Isi reruntuhan ditemukan (`EKO-15`).
    Found {
        player: u8,
        at: (i32, i32),
        find: u8,
    },
    /// Tentara bayaran datang (`EKO-21`).
    Hired {
        player: u8,
        at: (i32, i32),
        unit: u8,
    },
    /// Kota yang diangkut tidak bisa dipasang di tempat yang dipilih.
    Unsettled {
        player: u8,
        at: (i32, i32),
    },
    /// Tokoh gugur, kembali, dan memakai kemampuannya (`TMP-6`, `BGS-8`).
    HeroFell {
        player: u8,
        unit: u8,
    },
    HeroBack {
        player: u8,
        unit: u8,
    },
    Cast {
        player: u8,
        at: (i32, i32),
        unit: u8,
    },
}

/// Cara pertandingan berakhir (§8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ending {
    /// Semua lawan kehilangan seluruh kota (`PETA-5`).
    Conquest,
    /// Waktu habis dan skornya tertinggi (`PETA-9`).
    Score,
    /// Jam Krisis penuh. Tidak ada yang menang (`ZAI-9`).
    Crisis,
    /// Menguasai sebagian besar daratan (`PETA-6`).
    Land,
    /// Kejayaannya cukup (`PETA-7`).
    Glory,
    /// Proyek Superinteligensi Selaras selesai (`PETA-8`).
    Project,
}

impl Ending {
    pub const ALL: [Self; 6] = [Self::Conquest, Self::Score, Self::Crisis, Self::Land, Self::Glory, Self::Project];

    /// Kunci teks.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Conquest => "ending-conquest",
            Self::Score => "ending-score",
            Self::Crisis => "ending-crisis",
            Self::Land => "ending-land",
            Self::Glory => "ending-glory",
            Self::Project => "ending-project",
        }
    }
}

/// Seluruh keadaan satu pertandingan.
#[derive(Debug, Clone)]
pub struct World {
    pub(crate) tick: u32,
    pub(crate) rng: Pcg32,
    pub(crate) map: Map,
    pub(crate) tables: Tables,
    /// Bangsa tiap pemain. Menentukan isi `tables`.
    pub(crate) lineup: Lineup,
    /// Semua pemain, lalu pihak netral di urutan terakhir.
    pub(crate) players: Vec<Player>,
    /// Hubungan tiap pasangan pemain (`EKO-13`).
    pub(crate) bonds: Vec<Bond>,
    /// Tim tiap pemain dari lobi, atau semuanya nol di laga bebas (§8.2).
    pub(crate) teams: [u8; SEATS],
    /// Musuh tiap pihak, satu bit per pihak. Diturunkan dari `bonds` dan `anger`.
    pub(crate) foes: Vec<u16>,
    /// Kota netral bermusuhan dengan tiap pemain sampai tick ini (`EKO-12`).
    pub(crate) anger: Vec<u32>,
    pub(crate) sway: Vec<Sway>,
    pub(crate) units: Units,
    pub(crate) unit_queues: Queues,
    pub(crate) buildings: Buildings,
    pub(crate) building_queues: Vec<Vec<Job>>,
    pub(crate) fog: Fog,
    pub(crate) territory: Territory,
    /// Pertandingan sungguhan: kota bisa direbut dan ada yang menang.
    pub(crate) contest: bool,
    /// Nomor jenis peta di data.
    pub(crate) map_kind: u8,
    /// Zaman tertinggi yang bisa dicapai di laga ini (`ZMN-5`).
    pub(crate) last_age: u8,
    pub(crate) winner: Option<u8>,
    pub(crate) ending: Option<Ending>,
    pub(crate) pending: Vec<PlayerCommand>,
    pub(crate) last_hash: (u32, u64),
    /// Satu cache per lajur gerak.
    /// Peta jalan tiap lajur, termasuk yang dibuat untuk aturan khusus bangsa.
    pub(crate) flow: Vec<FlowCache>,
    pub(crate) events: Vec<Event>,
    /// Pekerja yang sedang bekerja di tiap bangunan, dihitung ulang tiap tick.
    pub(crate) crew: Vec<u8>,
    /// Garnisun di tiap bangunan, dihitung ulang tiap tick.
    pub(crate) guests: Vec<u8>,
    /// Kelompok rel tiap bangunan, dihitung ulang tiap detik dan sebelum kereta berangkat.
    pub(crate) rails: Vec<u16>,
    /// Petak yang terjangkau suplai, satu bit per pemain. Hanya buffer kerja.
    pub(crate) supplied: Vec<u16>,
    /// Tokoh dan unit yang memengaruhi sekitarnya. Hanya terisi selama `run_boons`.
    pub(crate) carriers: Vec<u32>,
    /// Tempat yang sedang dibuka penjelajah, dan gencatan senjata lokal (`BGS-8`).
    pub(crate) glimpses: Vec<Zone>,
    pub(crate) truces: Vec<Zone>,
    /// Jam Krisis dan senjata strategis yang sedang meluncur (`ZAI-9`, `TMP-8`).
    pub(crate) crisis: Crisis,
    /// Yang sedang menuju kemenangan (§8.3).
    pub(crate) races: Races,
    /// Pelajaran yang sedang berjalan (§8.2). Pelajaran tidak punya pemenang.
    pub(crate) lesson: Option<LessonRun>,
    // Buffer kerja. Isinya tidak pernah terbawa ke tick berikutnya.
    pub(crate) grid: Grid,
    pub(crate) next: Vec<(i32, i32)>,
    pub(crate) arrived: Vec<u32>,
    pub(crate) dying: Vec<u32>,
    pub(crate) scratch: Vec<u32>,
    pub(crate) cells: Vec<u32>,
}

impl World {
    #[must_use]
    pub fn new(data: &GameData, scenario: &Scenario) -> Self {
        let mut world = match *scenario {
            Scenario::Crowd { seed, map_size, units } => Self::crowd(data, seed, map_size, units),
            Scenario::Battle { seed, map_size, units, players } => {
                Self::battle(data, seed, map_size, units, players, false)
            }
            Scenario::Combined { seed, map_size, units, players } => {
                Self::battle(data, seed, map_size, units, players, true)
            }
            Scenario::Match { seed, size, kind, players, ages, nations, crisis, income, teams } => {
                let mut world = Self::start_match(data, seed, size, kind, players, ages, &nations);
                world.crisis.on = crisis;
                world
                    .players
                    .iter_mut()
                    .take(players.into())
                    .zip(income)
                    .for_each(|(player, extra)| player.extra = extra);
                world.form_teams(teams);
                world
            }
            Scenario::Lesson { index } => Self::start_lesson(data, index),
        };
        world.census();
        world.last_hash = (0, world.state_hash());
        world
    }

    /// Kerumunan unit pemain 0 di tengah peta acak. Satu dari lima unit adalah CAV.
    fn crowd(data: &GameData, seed: u64, map_size: u16, units: u32) -> Self {
        let mut rng = Pcg32::new(seed, 1);
        let map = Map::scattered(map_size.clamp(16, 256), &mut rng);
        let mut world = Self::with_map(data, seed, map, 1);
        world.rng = rng;
        world.gather_crowd(0, world.map.center_cell(), units, &[UnitClass::Inf, UnitClass::Cav]);
        world
    }

    /// Pasukan campuran semua pemain yang langsung bertemu di tengah, untuk mengukur beban tempur.
    /// `combined` menambah danau di tengah, armada, dan pesawat.
    fn battle(data: &GameData, seed: u64, map_size: u16, units: u32, players: u8, combined: bool) -> Self {
        let mut rng = Pcg32::new(seed, 1);
        let mut map = Map::scattered(map_size.clamp(64, 256), &mut rng);
        let lake = i32::from(map.size()) / 10;
        if combined {
            map.apply_terrain_rules(data);
            let water: Vec<u32> = map.disc(map.cell_xy(map.center_cell()), lake).collect();
            water.into_iter().for_each(|cell| map.set_terrain(cell, Terrain::Deep));
        }
        let mut world = Self::with_map(data, seed, map, players.clamp(2, 8));
        world.rng = rng;
        world.fog = Fog::new(world.map.size(), world.player_count().into());
        let side = i32::from(world.map.size());
        for player in 0..usize::from(world.player_count()) {
            let turn = if world.player_count() == 2 { player * 2 } else { player };
            let (dx, dy) = crate::generate::direction(turn);
            let at = |way: i32| side / 2 + way * side * 3 / 8 / 1000;
            let start = world.map.cell(at(dx), at(dy)).and_then(|cell| world.map.nearest_free(cell));
            let classes =
                [UnitClass::Inf, UnitClass::Rng, UnitClass::Acv, UnitClass::Inf, UnitClass::Cav, UnitClass::Sge];
            let before = world.units.len();
            let away = if combined { units * 3 / 20 } else { 0 };
            world.gather_crowd(player as u8, start.unwrap_or(0), units - away * 2, &classes);
            if combined {
                let berth = |way: i32| side / 2 + way * lake * 7 / 10 / 1000;
                let berth = world.map.cell(berth(dx), berth(dy)).unwrap_or(0);
                world.gather_fleet(player as u8, Travel::Ship, berth, away);
                world.gather_fleet(player as u8, Travel::Air, start.unwrap_or(0), away);
            }
            let rows: Vec<usize> = (before..world.units.len()).collect();
            world.order_move(&rows, (side * TILE / 2, side * TILE / 2), Task::AttackMove, false);
        }
        (0..usize::from(world.player_count())).for_each(|player| world.reveal(player));
        world
    }

    /// Kapal atau pesawat zaman tertinggi yang terbuka, semua jenisnya berselang-seling.
    fn gather_fleet(&mut self, owner: u8, travel: Travel, start: u32, count: u32) {
        let data = &self.tables.data;
        let fits = |unit: &UnitDef| {
            let newest = data.unit_in_line(unit.class, data.max_age);
            let current = unit.side || newest.is_some_and(|kind| data.units[usize::from(kind)].id == unit.id);
            unit.travel == travel && !unit.unarmed && unit.class.has_line() && current
        };
        let kinds: Vec<u8> = (0..data.units.len()).filter(|kind| fits(&data.units[*kind])).map(|at| at as u8).collect();
        let mut cells = Vec::new();
        self.flow[travel as usize].nearest_cells(self.map.lane(travel), start, count as usize, &mut cells);
        for (cell, kind) in cells.into_iter().zip(kinds.into_iter().cycle()) {
            let (x, y) = self.map.cell_center(cell);
            self.spawn(kind, owner, x, y);
        }
    }

    /// Unit zaman tertinggi yang terbuka, berselang-seling menurut kelas. INF empat kali lebih banyak
    /// kalau hanya ada dua kelas, sama seperti kerumunan di M0.
    fn gather_crowd(&mut self, owner: u8, start: u32, count: u32, classes: &[UnitClass]) {
        let mut cells = Vec::new();
        self.flow[Travel::Land as usize].nearest_cells(&self.map, start, count as usize, &mut cells);
        for (index, cell) in cells.into_iter().enumerate() {
            let (x, y) = self.map.cell_center(cell);
            let class =
                if classes.len() == 2 { classes[usize::from(index % 5 == 4)] } else { classes[index % classes.len()] };
            if let Some(kind) = self.tables.data.unit_in_line(class, self.tables.data.max_age) {
                self.spawn(kind, owner, x, y);
            }
        }
    }

    /// Dunia kosong di peta ini, tanpa kabut dan tanpa pemenang. Semua pemainnya bangsa umum.
    #[must_use]
    pub fn with_map(data: &GameData, seed: u64, map: Map, players: u8) -> Self {
        Self::with_nations(data, seed, map, players, &Lineup::GENERIC)
    }

    /// Dunia kosong dengan bangsa tiap pemain (`TEK-19`).
    #[must_use]
    pub fn with_nations(data: &GameData, seed: u64, mut map: Map, players: u8, lineup: &Lineup) -> Self {
        let tables = Tables::new(data.joined(lineup));
        map.refresh_regions();
        let flow = Self::flows(&map);
        let seats = usize::from(players);
        let mut world = Self {
            tick: 0,
            rng: Pcg32::new(seed, 1),
            // Pihak netral di urutan terakhir selalu bangsa umum.
            players: (0..=seats)
                .map(|seat| {
                    let code = lineup.0.get(seat).filter(|_| seat < seats).copied().unwrap_or_default();
                    Player::new(&tables, tables.data.nation_index(code))
                })
                .collect(),
            lineup: *lineup,
            bonds: vec![Bond::default(); seats * seats],
            teams: Scenario::FREE,
            foes: Vec::new(),
            anger: vec![0; seats],
            sway: Vec::new(),
            tables,
            units: Units::default(),
            unit_queues: Queues::new(),
            buildings: Buildings::default(),
            building_queues: Vec::new(),
            fog: Fog::default(),
            territory: Territory::default(),
            contest: false,
            map_kind: 0,
            last_age: data.max_age,
            winner: None,
            ending: None,
            pending: Vec::new(),
            last_hash: (0, 0),
            flow,
            events: Vec::new(),
            crew: Vec::new(),
            guests: Vec::new(),
            supplied: Vec::new(),
            carriers: Vec::new(),
            glimpses: Vec::new(),
            truces: Vec::new(),
            crisis: Crisis::default(),
            races: Races::default(),
            lesson: None,
            rails: Vec::new(),
            grid: Grid::default(),
            next: Vec::new(),
            arrived: Vec::new(),
            dying: Vec::new(),
            scratch: Vec::new(),
            cells: Vec::new(),
            map,
        };
        world.refresh_foes();
        (0..seats).for_each(|player| world.refresh_gains(player));
        world.open_in_peace();
        world
    }

    pub fn spawn(&mut self, kind: u8, owner: u8, x: i32, y: i32) -> Option<EntityId> {
        let hp = self.players.get(usize::from(owner))?.fighters.get(usize::from(kind))?.hp[0];
        if !self.map.lane(self.tables.kinds[usize::from(kind)].travel).is_free_at(x, y) {
            return None;
        }
        self.recruit(kind, owner, (x, y), hp)
    }

    /// Unit baru tanpa memeriksa apakah tempatnya bisa dipijak.
    pub(crate) fn recruit(&mut self, kind: u8, owner: u8, (x, y): (i32, i32), hp: i32) -> Option<EntityId> {
        let id = self.units.spawn(kind, owner, x, y, hp)?;
        let row = id.slot() as usize;
        if self.unit_queues.len() <= row {
            self.unit_queues.resize(row + 1, Vec::new());
        }
        self.unit_queues[row].clear();
        if self.tables.kinds[usize::from(kind)].swarm {
            self.units.born[row] = self.tick;
        }
        let rank = self.tables.data.units[usize::from(kind)].knack.rank;
        if rank > 0 {
            self.promote(row, rank);
        }
        if self.is_national() {
            self.refresh_unit(row);
        }
        Some(id)
    }

    pub fn despawn(&mut self, id: EntityId) -> bool {
        self.units.despawn(id)
    }

    pub(crate) fn remove_unit(&mut self, row: usize, fell: bool) {
        if fell {
            self.events.push(Event::Fell {
                at: (self.units.x[row], self.units.y[row]),
                kind: self.units.kind[row],
                owner: self.units.owner[row],
                face: (self.units.face_x[row], self.units.face_y[row]),
            });
        }
        self.unit_queues[row].clear();
        self.mourn(row);
        let id = self.units.id(row);
        self.lose_cargo(id);
        self.units.despawn(id);
    }

    /// Menjadwalkan perintah. Perintah untuk tick yang sudah lewat diabaikan.
    pub fn queue(&mut self, command: PlayerCommand) {
        if command.tick > self.tick {
            self.pending.push(command);
        }
    }

    /// Memajukan simulasi satu tick dengan urutan §12.4.
    pub fn step(&mut self) {
        self.tick += 1;
        self.events.clear();
        self.map.refresh_regions();
        self.apply_commands();
        self.census();
        let every_second = self.tick.is_multiple_of(TICKS_PER_SECOND);
        if every_second {
            self.run_heroes();
            self.run_pacts();
            self.chart_waters();
            self.run_towns();
            self.refill_camps();
            self.run_economy();
        }
        self.run_moves();
        self.run_production();
        if every_second {
            self.refit_units();
            self.run_errands();
            self.lay_roads();
        }
        self.update_fog();
        self.grid.rebuild(&self.units, self.map.size());
        self.run_boons();
        if every_second {
            self.explore_ruins();
            self.finish_rides();
            self.heal_units();
            self.wear_down();
            self.run_squads();
        }
        self.carry_along();
        self.find_targets();
        self.attack();
        self.buildings_attack();
        self.end_attacks();
        self.move_units();
        self.board_units();
        self.capture_cities();
        self.land_warheads();
        self.bury();
        if every_second {
            self.run_ai();
            self.run_crisis();
            self.run_races();
        }
        self.check_victory();
        self.run_lesson();
        if self.tick.is_multiple_of(HASH_EVERY) {
            self.last_hash = (self.tick, self.state_hash());
        }
    }

    /// Perintah serang selesai setelah sasarannya hilang. Unit lain kembali ke tugasnya.
    fn end_attacks(&mut self) {
        for row in 0..self.units.len() {
            if self.units.alive[row]
                && self.units.task[row] == Task::Attack
                && self.shape(self.units.site[row]).is_none_or(|_| self.is_spent(self.units.site[row]))
            {
                self.next_step(row);
            }
        }
    }

    /// Kota ber-HP 0 tidak perlu diserang lagi.
    fn is_spent(&self, id: u32) -> bool {
        self.buildings.row(EntityId(id)).is_some_and(|row| self.buildings.hp[row] <= 0)
    }

    #[must_use]
    pub const fn tick(&self) -> u32 {
        self.tick
    }

    #[must_use]
    pub const fn map(&self) -> &Map {
        &self.map
    }

    #[must_use]
    pub const fn data(&self) -> &GameData {
        &self.tables.data
    }

    #[must_use]
    pub fn player(&self, player: u8) -> &Player {
        &self.players[usize::from(player)]
    }

    #[must_use]
    pub const fn player_count(&self) -> u8 {
        self.anger.len() as u8
    }

    /// Bangsa tiap pemain.
    #[must_use]
    pub fn nations(&self) -> &[Code] {
        &self.lineup.0[..usize::from(self.player_count())]
    }

    #[must_use]
    pub const fn winner(&self) -> Option<u8> {
        self.winner
    }

    /// Pertandingan sudah selesai, ada pemenangnya atau tidak.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.ending.is_some()
    }

    #[must_use]
    pub const fn ending(&self) -> Option<Ending> {
        self.ending
    }

    #[must_use]
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Titik tengah kota pertama pemain ini.
    #[must_use]
    pub fn city_center(&self, player: u8) -> Option<(i32, i32)> {
        self.cities(player).next().map(|row| self.buildings.shape_of(row)).map(|shape| (shape.x, shape.y))
    }

    #[must_use]
    pub fn position(&self, id: EntityId) -> Option<(i32, i32)> {
        self.units.row(id).map(|row| (self.units.x[row], self.units.y[row]))
    }

    #[must_use]
    pub fn owner(&self, id: EntityId) -> Option<u8> {
        self.owner_of(id.0)
    }

    #[must_use]
    pub fn hit_points(&self, id: EntityId) -> Option<i32> {
        if id.is_building() {
            self.buildings.row(id).map(|row| self.buildings.hp[row])
        } else {
            self.units.row(id).map(|row| self.units.hp[row])
        }
    }

    #[must_use]
    pub fn is_moving(&self, id: EntityId) -> bool {
        self.units.row(id).is_some_and(|row| self.units.goal[row] != crate::units::NO_GOAL)
    }

    #[must_use]
    pub fn ids(&self) -> Vec<EntityId> {
        self.units.rows().map(|row| self.units.id(row)).collect()
    }

    /// Nomor jenis unit ini di data.
    #[must_use]
    pub fn kind_of(&self, id: EntityId) -> Option<u8> {
        self.units.row(id).map(|row| self.units.kind[row])
    }

    /// Kendaraan atau bangunan tempat unit ini sedang menumpang.
    #[must_use]
    pub fn host_of(&self, id: EntityId) -> Option<EntityId> {
        let row = self.units.row(id)?;
        (!self.units.is_out(row)).then(|| EntityId(self.units.inside[row]))
    }

    /// Bangunan milik pemain ini, semua jenis kalau `kind` kosong.
    #[must_use]
    pub fn building_ids(&self, player: u8, kind: Option<BuildingKind>) -> Vec<EntityId> {
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        own.filter(|row| kind.is_none_or(|kind| self.buildings.kind[*row] == kind))
            .map(|row| self.buildings.id(row))
            .collect()
    }

    #[must_use]
    pub fn is_finished(&self, building: EntityId) -> bool {
        self.buildings.row(building).is_some_and(|row| self.buildings.done[row])
    }

    /// Pekerja yang tidak punya tugas.
    #[must_use]
    pub fn idle_workers(&self, player: u8) -> Vec<EntityId> {
        let own = self.units.rows_out().filter(|row| self.units.owner[*row] == player && self.is_worker(*row));
        own.filter(|row| self.units.task[*row] == Task::Idle).map(|row| self.units.id(row)).collect()
    }

    /// Menyiapkan keadaan untuk test dan laga uji: aturan menang dan kalah mulai berlaku.
    pub const fn start_contest(&mut self) {
        self.contest = true;
    }

    /// Menambah stok seorang pemain. Untuk test dan laga uji.
    pub fn grant(&mut self, player: u8, stock: &kala_data::Cost) {
        self.players[usize::from(player)].receive(stock);
    }

    /// Menaikkan pemain ke zaman ini. Untuk test dan laga uji.
    pub fn set_age(&mut self, player: u8, age: u8) {
        while self.players[usize::from(player)].age < age.min(self.last_age) {
            self.advance_age(player);
        }
    }

    /// Memberi riset tanpa biaya. Untuk test dan laga uji.
    pub fn learn(&mut self, player: u8, tech: u8) {
        self.players[usize::from(player)].techs |= 1 << tech;
        self.refresh_fighters(player.into());
    }

    /// Mengubah medan satu petak. Untuk test.
    pub fn set_terrain(&mut self, cell: u32, terrain: kala_data::Terrain) {
        self.map.set_terrain(cell, terrain);
    }

    /// Mengubah deposit satu petak. Untuk test.
    pub fn set_deposit(&mut self, cell: u32, deposit: Option<kala_data::Deposit>, amount: u16) {
        self.map.set_deposit(cell, deposit, amount);
    }

    /// Mengurangi HP bangunan tanpa penyerang. Untuk test dan laga uji.
    pub fn hurt_building(&mut self, id: EntityId, hit: i32) {
        self.damage_building(id.0, hit, 0, None);
    }

    /// Mengurangi HP unit tanpa penyerang. Untuk test dan laga uji.
    pub fn hurt_unit(&mut self, id: EntityId, hit: i32) {
        if let Some(row) = self.units.row(id) {
            self.units.hp[row] = (self.units.hp[row] - hit).max(1);
        }
    }

    /// Mengenai satu unit dengan serangan jenis unit ini. Untuk test.
    pub fn shoot(&mut self, target: EntityId, attack: i32, kind: u8) {
        let kind = self.tables.kinds[usize::from(kind)];
        self.wound(target.0, attack, &kind.against, Some(kind.class), None);
    }

    pub fn enable_fog(&mut self) {
        self.fog = Fog::new(self.map.size(), self.player_count().into());
    }

    /// HP, serangan, dan armor satu jenis unit milik pemain ini, tanpa pangkat veteran.
    #[must_use]
    pub fn fighting_numbers(&self, player: u8, kind: u8) -> (i32, i32, i32) {
        let fighter = &self.players[usize::from(player)].fighters[usize::from(kind)];
        (fighter.hp[0], fighter.attack[0], fighter.armor)
    }

    /// Jangkauan satu jenis unit milik pemain ini, dalam satuan posisi.
    #[must_use]
    pub fn reach_of(&self, player: u8, kind: u8) -> i32 {
        self.players[usize::from(player)].fighters[usize::from(kind)].range
    }

    /// HP bangunan dalam persen.
    #[must_use]
    pub fn building_health(&self, id: EntityId) -> Option<i32> {
        self.buildings.row(id).map(|row| self.buildings.hp[row] * 100 / self.building_max_hp(row))
    }

    /// Tingkat veteran (`TMP-5`).
    #[must_use]
    pub fn rank_of(&self, id: EntityId) -> Option<u8> {
        self.units.row(id).map(|row| self.units.rank[row])
    }

    /// Jumlah flow field yang pernah dibuat.
    #[must_use]
    pub fn flow_builds(&self) -> u32 {
        self.flow.iter().map(FlowCache::builds).sum()
    }

    #[must_use]
    pub fn state_hash(&self) -> u64 {
        let mut hasher = Hasher::new();
        hasher.word(self.tick);
        self.rng.parts().into_iter().for_each(|part| hasher.wide(part));
        hasher.word(self.winner.map_or(0, |player| u32::from(player) + 1));
        self.players.iter().for_each(|player| player.hash_into(&mut hasher));
        self.hash_pacts(&mut hasher);
        self.hash_towns(&mut hasher);
        self.crisis.hash_into(&mut hasher);
        self.races.hash_into(&mut hasher);
        if let Some(lesson) = &self.lesson {
            lesson.hash_into(&mut hasher);
        }
        let national = self.is_national();
        self.units.hash_into(&mut hasher, national);
        for queue in &self.unit_queues {
            hasher.word(queue.len() as u32);
            for step in queue {
                hasher.word(step.task as u32);
                hasher.word(step.site);
                hasher.word(step.goal);
                hasher.word(step.slot.0.cast_unsigned());
                hasher.word(step.slot.1.cast_unsigned());
            }
        }
        self.buildings.hash_into(&mut hasher, national);
        for queue in &self.building_queues {
            hasher.word(queue.len() as u32);
            queue.iter().for_each(|job| hasher.word(job.ticks));
        }
        self.map.hash_into(&mut hasher);
        self.fog.hash_into(&mut hasher);
        if national {
            self.hash_heroes(&mut hasher);
        }
        hasher.finish()
    }
}
