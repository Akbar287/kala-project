//! Isi HUD (`UI-1`) dan arti klik di peta (`UI-3`). Semuanya dihitung di sini supaya HUD tidak perlu
//! mengenal aturan permainan.

use crate::buildings::{Job, JobKind};
use crate::units::Task;
use crate::world::{Ending, Event, World};
use kala_data::{
    Alert, Amount, BuildingKind, Button, Command, Cost, EntityId, Focus, Formation, Group, Menu, Panel, PlayerLine,
    PointMode, Policy, QueueItem, Resource, ResourceLine, Selection, Source, Stance, TICKS_PER_SECOND, TILE, UnitClass,
};

/// Halaman kisi perintah pekerja.
const PAGE_ECONOMY: u8 = 1;
const PAGE_MILITARY: u8 = 2;
const PAGE_INDUSTRY: u8 = 5;
/// Halaman spesialisasi dan kebijakan di Balai Kota.
const PAGE_FOCUS: u8 = 3;
const PAGE_POLICY: u8 = 4;
/// Halaman sambungan bernomor halaman pertamanya ditambah kelipatan ini.
const PAGE_STEP: u8 = 16;
/// Tempat di satu halaman kisi (`UI-1`).
const GRID: usize = 12;
/// Jumlah yang ditukar sekali tekan di Pasar.
const TRADE_AMOUNT: u16 = 100;
/// Hitung mundur `PETA-9` tampil selama sekian detik terakhir.
const LAST_CALL: i32 = 600;

impl World {
    #[must_use]
    pub fn panel(&self, player: u8, selected: &[EntityId]) -> Panel {
        let state = self.player(player);
        let cap = self.commerce_cap(player);
        let resources = Resource::ALL.into_iter().filter(|resource| Self::is_open(*resource, state.age));
        let advancing = self.building_queues.iter().enumerate().find_map(|(row, queue)| {
            let running = queue.first().is_some_and(|job| job.what == JobKind::AdvanceAge);
            let own = self.buildings.alive[row] && self.buildings.owner[row] == player;
            (running && own).then(|| self.job_percent(row, &queue[0]))
        });
        let units: Vec<usize> = selected.iter().filter_map(|id| self.units.row(*id)).collect();
        let building = selected.first().and_then(|id| self.buildings.row(*id));
        let own_units: Vec<usize> = units.iter().copied().filter(|row| self.units.owner[*row] == player).collect();
        let mut buttons = Buttons { world: self, player, list: Vec::new() };
        if !state.defeated && self.winner.is_none() {
            if !own_units.is_empty() {
                buttons.for_units(&own_units);
            } else if let Some(row) = building.filter(|row| self.buildings.owner[*row] == player) {
                buttons.for_building(row);
            }
        }
        Panel {
            tick: self.tick,
            player,
            resources: resources
                .map(|resource| ResourceLine {
                    id: resource.id(),
                    stock: state.stock()[resource as usize],
                    income: state.income[resource as usize],
                    cap,
                    capped: state.raw_income[resource as usize] > cap,
                })
                .collect(),
            population: state.population,
            population_cap: state.population_cap,
            workers: state.workers,
            idle_workers: self.idle_workers(player).into_iter().map(|id| id.0).collect(),
            age: format!("age-{}", self.tables.data.age(state.age).id),
            age_number: state.age,
            advancing,
            players: self
                .players
                .iter()
                .zip(0..)
                .map(|(state, player)| PlayerLine {
                    age: state.age,
                    score: self.score(player),
                    defeated: state.defeated,
                })
                .collect(),
            selection: if units.is_empty() {
                building.map(|row| self.describe_building(player, row))
            } else {
                Some(self.describe_units(player, &units))
            },
            buttons: buttons.paged(),
            winner: self.winner,
            by_score: self.ending == Some(Ending::Score),
            time_left: self.seconds_left().filter(|left| *left <= LAST_CALL && self.winner.is_none()),
        }
    }

    /// Sumber daya baru ditampilkan sejak zamannya (§4.1).
    pub(crate) const fn is_open(resource: Resource, age: u8) -> bool {
        age >= match resource {
            Resource::Food | Resource::Wood | Resource::Mineral => 1,
            Resource::Wealth => 2,
            Resource::Knowledge => 3,
            Resource::Energy => 7,
        }
    }

    /// Kabar dari tick ini yang boleh diketahui pemain.
    #[must_use]
    pub fn alerts(&self, player: u8) -> Vec<Alert> {
        let alert = |key| Alert { key, item: None, player: None, at: None };
        let alerts = self.events.iter().filter_map(|event| {
            Some(match *event {
                Event::Researched { player: who, tech } if who == player => {
                    let item = Some(format!("tech-{}", self.tables.data.techs[usize::from(tech)].id));
                    Alert { item, ..alert("alert-researched") }
                }
                Event::Upgraded { player: who, unit } if who == player => {
                    Alert { item: Some(self.unit_key(unit)), ..alert("alert-upgraded") }
                }
                Event::Advanced { player: who, age } => {
                    let item = Some(format!("age-{}", self.tables.data.age(age).id));
                    let key = if who == player { "alert-advanced" } else { "alert-rival-advanced" };
                    Alert { item, player: Some(who), ..alert(key) }
                }
                Event::Defeated { player: who } if who != player => {
                    Alert { player: Some(who), ..alert("alert-defeated") }
                }
                Event::Collapse { at, kind, owner, .. } if owner == player => {
                    let item = Some(format!("building-{}", kind.id()));
                    Alert { item, at: Some([at.0, at.1]), ..alert("alert-building-lost") }
                }
                Event::Fell { at, owner, .. } if owner == player => {
                    Alert { at: Some([at.0, at.1]), ..alert("alert-attacked") }
                }
                _ => return None,
            })
        });
        let last_call = self.tick.is_multiple_of(TICKS_PER_SECOND)
            && self.winner.is_none()
            && self.seconds_left().is_some_and(|left| left == LAST_CALL || left == 60);
        let passes = self.tick.is_multiple_of(TICKS_PER_SECOND)
            && self.satellite_phase(player).is_some_and(|(second, _)| second == 0);
        let alerts = alerts.chain(last_call.then(|| alert("alert-last-call")));
        alerts.chain(passes.then(|| alert("alert-satellite"))).collect()
    }

    /// Sisa detik sampai skor menentukan pemenang.
    fn seconds_left(&self) -> Option<i32> {
        let left = self.deadline().saturating_sub(self.tick) / TICKS_PER_SECOND;
        self.contest.then_some(left.cast_signed())
    }

    fn job_percent(&self, row: usize, job: &Job) -> i32 {
        (self.buildings.progress[row] * 100 / job.ticks.max(1)).min(100).cast_signed()
    }

    fn describe_units(&self, viewer: u8, rows: &[usize]) -> Selection {
        let mut groups: Vec<(u8, i32)> = Vec::new();
        for row in rows {
            let kind = self.units.kind[*row];
            match groups.iter_mut().find(|(known, _)| *known == kind) {
                Some((_, count)) => *count += 1,
                None => groups.push((kind, 1)),
            }
        }
        groups.sort_unstable_by_key(|(kind, count)| (-count, *kind));
        let row = rows[0];
        let owner = self.units.owner[row];
        let fighter = &self.players[usize::from(owner)].fighters[usize::from(self.units.kind[row])];
        let rank = usize::from(self.units.rank[row]);
        let sum = |pick: &dyn Fn(usize) -> i32| rows.iter().map(|row| pick(*row)).sum::<i32>();
        Selection {
            groups: groups.into_iter().map(|(kind, count)| Group { key: self.unit_key(kind), count }).collect(),
            owner,
            hp: sum(&|row| self.units.hp[row]),
            max_hp: sum(&|row| {
                self.players[usize::from(self.units.owner[row])].fighters[usize::from(self.units.kind[row])].hp
                    [usize::from(self.units.rank[row])]
            }),
            attack: fighter.attack[rank],
            armor: fighter.armor,
            range: fighter.range * 10 / TILE,
            rank: self.units.rank[row],
            weary: if owner == viewer { sum(&|row| i32::from(self.units.exposed[row] > 0)) } else { 0 },
            load: self
                .hold_of(self.units.id(row))
                .filter(|_| rows.len() == 1)
                .map(|hold| [self.load_of(self.units.id(row)), i32::from(hold.capacity)]),
            built: 100,
            staff: None,
            output: None,
            queue: Vec::new(),
        }
    }

    fn unit_key(&self, kind: u8) -> String {
        format!("unit-{}", self.tables.data.units[usize::from(kind)].id)
    }

    fn describe_building(&self, player: u8, row: usize) -> Selection {
        let def = self.tables.building(self.buildings.kind[row]);
        let owner = self.buildings.owner[row];
        let own = owner == player;
        let age = self.players[usize::from(owner)].age;
        let id = self.buildings.id(row);
        let queue = self.building_queues[row].iter().enumerate().filter(|_| own).map(|(index, job)| {
            let percent = if index == 0 { self.job_percent(row, job) } else { 0 };
            let key = match job.what {
                JobKind::Train(kind) | JobKind::Upgrade(_, kind) => self.unit_key(kind),
                JobKind::Research(tech) => format!("tech-{}", self.tables.data.techs[usize::from(tech)].id),
                JobKind::AdvanceAge => format!("age-{}", self.tables.data.age(age + 1).id),
            };
            let cancel = Command::Cancel { building: id, index: index as u8 }.to_hex();
            QueueItem { key, percent, waiting: percent == 100, cancel }
        });
        let needed = def.build_seconds * 100 * TICKS_PER_SECOND as i32;
        let resource = match &def.source {
            Source::None => None,
            Source::Land(resource, _) | Source::Indoor(resource) => Some(*resource),
            Source::Deposits(_) => {
                self.buildings.deposit[row].and_then(|kind| self.tables.data.deposit(kind)).map(|def| def.resource)
            }
        };
        let staffed = own && self.buildings.done[row] && def.workers > 0;
        Selection {
            groups: vec![Group { key: format!("building-{}", def.name_at(age)), count: 1 }],
            owner,
            hp: self.buildings.hp[row],
            max_hp: self.building_max_hp(row),
            attack: def
                .attack
                .map_or(0, |attack| self.tables.powered(attack.attack, age) * (100 + self.garrison_bonus(row)) / 100),
            armor: self.tables.powered(def.armor, age),
            range: def.attack.map_or(0, |attack| attack.range / 100),
            rank: 0,
            weary: 0,
            load: self.hold_of(id).filter(|_| own).map(|hold| [self.load_of(id), i32::from(hold.capacity)]),
            built: if self.buildings.done[row] { 100 } else { self.buildings.work[row] * 100 / needed.max(1) },
            staff: staffed.then(|| [i32::from(self.crew.get(row).copied().unwrap_or(0)), i32::from(def.workers)]),
            output: resource.filter(|_| staffed).map(|resource| Amount {
                id: resource.id(),
                value: i32::from(self.crew.get(row).copied().unwrap_or(0).min(def.workers))
                    * self.tables.data.age(age).worker_rate,
            }),
            queue: queue.collect(),
        }
    }

    /// Mengubah klik di peta menjadi perintah untuk yang sedang dipilih (`UI-3`).
    #[must_use]
    #[expect(clippy::too_many_arguments, reason = "satu klik memang membawa semua keterangan ini")]
    pub fn point(
        &self,
        player: u8,
        selected: &[EntityId],
        mode: PointMode,
        kind: u8,
        (x, y): (i32, i32),
        target: EntityId,
        queued: bool,
    ) -> Option<Command> {
        let units: Vec<EntityId> = selected
            .iter()
            .copied()
            .filter(|id| self.units.row(*id).is_some_and(|row| self.units.owner[row] == player))
            .collect();
        if units.is_empty() {
            let building = selected.iter().copied().find(|id| self.own_building(player, *id).is_some())?;
            if mode == PointMode::Smart && self.is_station_under(player, building, x, y) {
                return Some(Command::Unload { from: vec![building], x, y });
            }
            if mode == PointMode::Drop {
                return self.can_drop(building, (x, y)).then(|| Command::Unload { from: vec![building], x, y });
            }
            return matches!(mode, PointMode::Smart | PointMode::Rally).then_some(Command::Rally { building, x, y });
        }
        match mode {
            PointMode::Build => {
                let kind = *BuildingKind::ALL.get(usize::from(kind))?;
                let (x, y) = (u16::try_from(x / TILE).ok()?, u16::try_from(y / TILE).ok()?);
                Some(Command::Build { units, kind, x, y, queued })
            }
            PointMode::Attack => Some(Command::Move { units, x, y, attack: true, queued }),
            PointMode::Rally | PointMode::Drop => None,
            PointMode::Smart => {
                let target =
                    self.owner_of(target.0).map_or_else(|| self.building_under(player, x, y), |_| Some(target));
                match target.map(|target| (target, self.owner_of(target.0))) {
                    Some((target, Some(owner))) if owner != player => Some(Command::Attack { units, target, queued }),
                    Some((building, _)) if building.is_building() && self.wants_hands(&units, building) => {
                        Some(Command::Work { units, building, queued })
                    }
                    Some((into, _)) if self.wants_guests(&units, into) => Some(Command::Board { units, into, queued }),
                    _ => Some(Command::Move { units, x, y, attack: false, queued }),
                }
            }
        }
    }

    /// Bangunan sendiri di petak ini, misalnya ladang yang diklik di sela-sela pekerjanya.
    fn building_under(&self, player: u8, x: i32, y: i32) -> Option<EntityId> {
        let id = self.map.cell_at(x, y).and_then(|cell| self.map.building_at(cell)).map(EntityId)?;
        self.own_building(player, id).map(|_| id)
    }

    /// Klik di stasiun lain memberangkatkan penumpang stasiun yang sedang dipilih.
    fn is_station_under(&self, player: u8, from: EntityId, x: i32, y: i32) -> bool {
        let is_station = |id: EntityId| {
            let row = self.own_building(player, id).filter(|row| self.buildings.done[*row]);
            row.map(|row| self.tables.building(self.buildings.kind[row]))
                .is_some_and(|def| def.track && def.hold.is_some())
        };
        let under = self.building_under(player, x, y).filter(|to| *to != from);
        self.load_of(from) > 0 && is_station(from) && under.is_some_and(is_station)
    }

    /// Ada unit terpilih yang bisa masuk ke sini.
    fn wants_guests(&self, units: &[EntityId], into: EntityId) -> bool {
        units.iter().filter_map(|id| self.units.row(*id)).any(|row| self.fits(row, into))
    }

    fn wants_hands(&self, units: &[EntityId], building: EntityId) -> bool {
        let Some(row) = self.buildings.row(building) else { return false };
        let has_worker = units.iter().filter_map(|id| self.units.row(*id)).any(|unit| self.is_worker(unit));
        let useful = !self.buildings.done[row]
            || self.buildings.hp[row] < self.building_max_hp(row)
            || self.tables.building(self.buildings.kind[row]).workers > 0;
        has_worker && useful
    }

    /// Semua tentara pemain ini, untuk tombol "pilih semua tentara".
    #[must_use]
    pub fn soldiers(&self, player: u8) -> Vec<EntityId> {
        let own = self.units.rows_out().filter(|row| self.units.owner[*row] == player);
        let armed = own
            .filter(|row| self.players[usize::from(player)].fighters[usize::from(self.units.kind[*row])].attack[0] > 0);
        armed.map(|row| self.units.id(row)).collect()
    }
}

fn amounts(cost: &Cost) -> Vec<Amount> {
    let pairs = Resource::ALL.into_iter().zip(cost.amounts());
    pairs.filter(|(_, value)| *value > 0).map(|(resource, value)| Amount { id: resource.id(), value }).collect()
}

struct Buttons<'a> {
    world: &'a World,
    player: u8,
    list: Vec<Button>,
}

impl Buttons<'_> {
    fn push(&mut self, page: u8, key: impl Into<String>, verb: &'static str) -> &mut Button {
        let slot = self.list.iter().filter(|button| button.page == page).count() as u8;
        self.list.push(Button {
            page,
            slot,
            key: key.into(),
            verb,
            cost: Vec::new(),
            seconds: 0,
            enabled: true,
            reason: None,
            active: false,
            command: None,
            mode: None,
            build: None,
            open: None,
        });
        self.list.last_mut().expect("baru saja ditambah")
    }

    /// Membagi tombol ke kisi 12 tempat. Halaman selain yang pertama selalu punya tombol kembali, dan
    /// yang kepenuhan disambung ke halaman berikutnya.
    fn paged(self) -> Vec<Button> {
        let mut pages: Vec<(u8, Vec<Button>)> = Vec::new();
        for button in self.list {
            match pages.iter_mut().find(|(page, _)| *page == button.page) {
                Some((_, list)) => list.push(button),
                None => pages.push((button.page, vec![button])),
            }
        }
        let mut out = Buttons { world: self.world, player: self.player, list: Vec::new() };
        for (first, list) in pages {
            let (mut page, mut left) = (first, list.len());
            let mut buttons = list.into_iter();
            loop {
                // Satu tempat untuk "kembali", satu lagi untuk "berikutnya" kalau belum muat semua.
                let back = usize::from(page > 0);
                let room = if left <= GRID - back { left } else { GRID - 1 - back };
                for (slot, button) in buttons.by_ref().take(room).enumerate() {
                    out.list.push(Button { page, slot: slot as u8, ..button });
                }
                left -= room;
                if left > 0 {
                    out.push(page, "menu-more", "action-open").open = Some(page + PAGE_STEP);
                }
                if back > 0 {
                    out.push(page, "menu-back", "action-open").open = Some(page.saturating_sub(PAGE_STEP));
                }
                if left == 0 {
                    break;
                }
                page += PAGE_STEP;
            }
        }
        out.list
    }

    /// Mengisi biaya, dan mematikan tombol kalau stoknya kurang.
    fn price(&mut self, cost: &Cost, seconds: i32) {
        let affordable = self.world.player(self.player).can_pay(cost);
        let button = self.list.last_mut().expect("dipanggil setelah push");
        (button.cost, button.seconds) = (amounts(cost), seconds);
        if !affordable {
            (button.enabled, button.reason) = (false, Some("reason-cost"));
        }
    }

    fn for_units(&mut self, rows: &[usize]) {
        let world = self.world;
        let ids: Vec<EntityId> = rows.iter().map(|row| world.units.id(*row)).collect();
        let state = world.player(self.player);
        let armed = rows.iter().any(|row| state.fighters[usize::from(world.units.kind[*row])].attack[0] > 0);
        if rows.iter().any(|row| world.is_worker(*row)) {
            self.push(0, "menu-economy", "action-open").open = Some(PAGE_ECONOMY);
            self.push(0, "menu-military", "action-open").open = Some(PAGE_MILITARY);
            let (cities, city_limit) = (world.city_count(self.player), world.city_limit(self.player));
            let open = |def: &&kala_data::BuildingDef| {
                // Kota kedua baru dikenal setelah zamannya mengizinkan (`EKO-16`).
                let known = def.kind != BuildingKind::TownCenter || city_limit > 1;
                def.offered && def.age <= state.age && known
            };
            if world.tables.data.buildings.iter().any(|def| open(&def) && def.menu == Menu::Industry) {
                self.push(0, "menu-industry", "action-open").open = Some(PAGE_INDUSTRY);
            }
            for def in world.tables.data.buildings.iter().filter(open) {
                let page = match def.menu {
                    Menu::Economy => PAGE_ECONOMY,
                    Menu::Military => PAGE_MILITARY,
                    Menu::Industry => PAGE_INDUSTRY,
                };
                let button = self.push(page, format!("building-{}", def.name_at(state.age)), "action-build");
                (button.mode, button.build) = (Some(PointMode::Build), Some([def.kind as u8, def.size]));
                self.price(&world.building_cost(self.player, def.kind), def.build_seconds);
                if def.kind == BuildingKind::TownCenter && cities >= city_limit {
                    let button = self.list.last_mut().expect("baru saja ditambah");
                    (button.enabled, button.reason) = (false, Some("reason-city-limit"));
                }
            }
        }
        if armed {
            self.push(0, "action-attack-move", "action-order").mode = Some(PointMode::Attack);
        }
        self.push(0, "action-stop", "action-order").command = Some(Command::Stop { units: ids.clone() }.to_hex());
        let loaded: Vec<EntityId> = ids.iter().copied().filter(|id| world.load_of(*id) > 0).collect();
        if !loaded.is_empty() {
            self.push(0, "action-unload", "action-order").command =
                Some(Command::Unload { from: loaded, x: -1, y: -1 }.to_hex());
        }
        if armed {
            let first = rows[0];
            for (key, stance) in [
                ("stance-aggressive", Stance::Aggressive),
                ("stance-defensive", Stance::Defensive),
                ("stance-hold-fire", Stance::HoldFire),
            ] {
                let button = self.push(0, key, "action-stance");
                button.active = world.units.stance[first] == stance;
                button.command = Some(Command::Stance { units: ids.clone(), stance }.to_hex());
            }
            for (key, formation) in [
                ("formation-line", Formation::Line),
                ("formation-box", Formation::Box),
                ("formation-spread", Formation::Spread),
            ] {
                let button = self.push(0, key, "action-formation");
                button.active = world.units.formation[first] == formation;
                button.command = Some(Command::Formation { units: ids.clone(), formation }.to_hex());
            }
        }
    }

    fn for_building(&mut self, row: usize) {
        let world = self.world;
        let id = world.buildings.id(row);
        let kind = world.buildings.kind[row];
        if !world.buildings.done[row] {
            self.push(0, "action-demolish", "action-order").command =
                Some(Command::Cancel { building: id, index: 0 }.to_hex());
            return;
        }
        let data = &world.tables.data;
        for unit in world.trainable_at(self.player, row) {
            let seconds = world.tables.kinds[usize::from(unit)].train_seconds;
            self.push(0, world.unit_key(unit), "action-train").command =
                Some(Command::Train { building: id, unit }.to_hex());
            self.price(&world.unit_cost_at(self.player, kind, unit), seconds);
            let state = world.player(self.player);
            let needed = world.tables.kinds[usize::from(unit)].population;
            let button = self.list.last_mut().expect("baru saja ditambah");
            if needed > 0 && state.population + needed > state.population_cap && button.enabled {
                // Tetap bisa diantrekan; unitnya menunggu tempat.
                button.reason = Some("reason-population");
            }
        }
        for class in data.building(kind).map_or(&[][..], |def| &def.trains) {
            if let Some(unit) = world.upgrade_for(self.player, *class) {
                self.push(0, world.unit_key(unit), "action-upgrade").command =
                    Some(Command::Upgrade { building: id, class: *class }.to_hex());
                self.price(&world.upgrade_cost(unit), data.rules.upgrade_seconds);
            }
        }
        for tech in world.researchable(self.player, kind) {
            let def = &data.techs[usize::from(tech)];
            self.push(0, format!("tech-{}", def.id), "action-research").command =
                Some(Command::Research { building: id, tech }.to_hex());
            self.price(&world.research_cost(self.player, tech), def.seconds);
        }
        if kind == BuildingKind::TownCenter
            && let Some(cost) = world.advance_cost(self.player)
        {
            let next = data.age(world.player(self.player).age + 1);
            self.push(0, format!("age-{}", next.id), "action-advance").command =
                Some(Command::AdvanceAge { building: id }.to_hex());
            self.price(&cost, next.research_seconds);
        }
        if world.is_ready_to_drop(id) {
            self.push(0, "action-drop", "action-order").mode = Some(PointMode::Drop);
        }
        if world.load_of(id) > 0 {
            self.push(0, "action-unload", "action-order").command =
                Some(Command::Unload { from: vec![id], x: -1, y: -1 }.to_hex());
        }
        if kind == BuildingKind::Market {
            self.trades();
        }
        if kind == BuildingKind::TownCenter {
            self.civics(row);
        }
        if !data.building(kind).is_none_or(|def| def.trains.is_empty()) {
            self.push(0, "action-rally", "action-order").mode = Some(PointMode::Rally);
        }
    }

    /// Halaman spesialisasi kota dan kebijakan nasional (`EKO-7`, `EKO-8`).
    fn civics(&mut self, row: usize) {
        let world = self.world;
        let (state, rules) = (world.player(self.player), &world.tables.data.rules);
        if state.age >= rules.focus.age {
            self.push(0, "menu-focus", "action-open").open = Some(PAGE_FOCUS);
            let current = world.buildings.focus[row];
            for focus in Focus::ALL {
                let command = Command::Specialize { city: world.buildings.id(row), focus };
                let button = self.push(PAGE_FOCUS, focus.id(), "action-focus");
                button.active = current == Some(focus);
                button.command = Some(command.to_hex());
                if button.active && world.buildings.focus_from[row] > world.tick {
                    button.reason = Some("reason-focus-pending");
                } else if current.is_some() && !button.active {
                    button.reason = Some("reason-focus-wait");
                }
            }
        }
        if state.age >= rules.policy.age {
            self.push(0, "menu-policy", "action-open").open = Some(PAGE_POLICY);
            for policy in Policy::ALL.into_iter().filter(|policy| state.age >= world.policy_age(*policy)) {
                let button = self.push(PAGE_POLICY, policy.id(), "action-policy");
                button.active = state.policy == Some(policy);
                button.command = Some(Command::Policy { policy }.to_hex());
                if !button.active && state.policy_until > world.tick {
                    (button.enabled, button.reason) = (false, Some("reason-policy-wait"));
                    button.seconds = (state.policy_until - world.tick).div_ceil(TICKS_PER_SECOND).cast_signed();
                }
            }
        }
    }

    /// Setiap barang bisa ditukar dengan setiap barang lain yang sudah dikenal.
    fn trades(&mut self) {
        let age = self.world.player(self.player).age;
        let open = Resource::ALL.into_iter().filter(|good| World::is_traded(*good) && World::is_open(*good, age));
        let open: Vec<Resource> = open.collect();
        for sell in &open {
            for buy in open.iter().filter(|buy| *buy != sell) {
                let bought = self.world.quote(self.player, *sell, *buy, TRADE_AMOUNT);
                let price = Cost::from_amounts(std::array::from_fn(|i| {
                    if i == *sell as usize { i32::from(TRADE_AMOUNT) } else { 0 }
                }));
                let button = self.push(0, format!("trade-{}-{bought}", buy.id()), "action-trade");
                button.command = Some(Command::Trade { sell: *sell, buy: *buy, amount: TRADE_AMOUNT }.to_hex());
                self.price(&price, 0);
            }
        }
    }
}

/// Unit yang sedang bekerja di bangunan, dipakai tampilan untuk menyorot.
impl World {
    #[must_use]
    pub fn crew_of(&self, building: EntityId) -> Vec<EntityId> {
        let crew =
            self.units.rows().filter(|row| self.units.task[*row] == Task::Work && self.units.site[*row] == building.0);
        crew.map(|row| self.units.id(row)).collect()
    }

    /// Kelas unit ini, untuk bot dan tampilan.
    #[must_use]
    pub fn class_of(&self, id: EntityId) -> Option<UnitClass> {
        self.units.row(id).map(|row| self.tables.kinds[usize::from(self.units.kind[row])].class)
    }
}
