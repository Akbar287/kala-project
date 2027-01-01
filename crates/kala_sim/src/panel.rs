//! Isi HUD (`UI-1`) dan arti klik di peta (`UI-3`). Semuanya dihitung di sini supaya HUD tidak perlu
//! mengenal aturan permainan.

use crate::buildings::{Job, JobKind};
use crate::units::Task;
use crate::world::{Ending, Event, World};
use kala_data::{
    Ability, Alert, Amount, BuildingKind, Button, Command, Console, Cost, Countdown, EntityId, Find, Focus, Formation,
    Group, Menu, NEUTRAL, Order, Pact, Panel, PlayerLine, PointMode, Policy, QueueItem, Resource, ResourceLine,
    Selection, Source, Stance, TICKS_PER_SECOND, TILE, UnitClass, sort_by_key,
};

/// Halaman kisi perintah pekerja.
const PAGE_ECONOMY: u8 = 1;
const PAGE_MILITARY: u8 = 2;
const PAGE_INDUSTRY: u8 = 5;
const PAGE_DIGITAL: u8 = 6;
/// Halaman spesialisasi dan kebijakan di Balai Kota.
const PAGE_FOCUS: u8 = 3;
const PAGE_POLICY: u8 = 4;
/// Halaman sambungan bernomor halaman pertamanya ditambah kelipatan ini.
const PAGE_STEP: u8 = 16;
/// Tempat di satu halaman kisi (`UI-1`).
const GRID: usize = 12;
/// Jumlah yang ditukar sekali tekan di Pasar.
const TRADE_AMOUNT: u16 = 100;
/// Upeti sekali tekan.
const TRIBUTE: u16 = 100;
/// Hitung mundur `PETA-9` tampil selama sekian detik terakhir.
const LAST_CALL: i32 = 600;

impl World {
    #[must_use]
    pub fn panel(&self, player: u8, selected: &[EntityId]) -> Panel {
        let state = self.player(player);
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
        if !state.defeated && !self.is_over() {
            if !own_units.is_empty() {
                buttons.for_units(&own_units);
            } else if let Some(row) = building.filter(|row| self.buildings.owner[*row] == player) {
                buttons.for_building(row);
            } else if let Some(row) = building.filter(|row| self.buildings.kind[*row] == BuildingKind::Camp) {
                buttons.for_camp(row);
            } else if let Some(row) = building {
                buttons.for_lease(row);
            }
        }
        Panel {
            tick: self.tick,
            player,
            resources: resources
                .map(|resource| (resource, self.commerce_cap(player, resource)))
                .map(|(resource, cap)| ResourceLine {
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
            players: (0..self.player_count()).map(|other| self.describe_player(player, other)).collect(),
            selection: if units.is_empty() {
                building.map(|row| self.describe_building(player, row))
            } else {
                Some(self.describe_units(player, &units))
            },
            buttons: buttons.paged(),
            winner: self.winner,
            won: self.is_victor(player),
            ending: self.ending.map(Ending::id),
            time_left: self.seconds_left().filter(|left| *left <= LAST_CALL && !self.is_over()),
            goals: [self.tables.data.rules.land.percent, self.glory_goal()],
            countdowns: self.countdowns(player),
            crisis: self
                .crisis_clock()
                .filter(|clock| *clock > 0 || self.knows_weapon(player))
                .map(|clock| [clock, self.tables.data.ai.crisis.rogues.from, self.tables.data.ai.crisis.limit]),
            console: self.console(player),
            lesson: self.lesson_panel(player, selected),
        }
    }

    /// Hitung mundur yang diketahui semua pemain. Ibu kota lawan yang belum pernah dilihat tidak ditunjukkan.
    fn countdowns(&self, viewer: u8) -> Vec<Countdown> {
        let left = |until: u32| until.saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND).cast_signed();
        let weapons = self.warheads().iter().map(|warhead| Countdown {
            key: "count-weapon",
            player: Some(warhead.by),
            seconds: left(warhead.lands),
            paused: false,
            at: Some([warhead.at.0, warhead.at.1]),
        });
        let projects = self.projects().iter().filter(|_| !self.is_over()).map(|project| Countdown {
            key: "count-project",
            player: Some(project.by),
            seconds: self.project_seconds() - project.work,
            paused: project.paused,
            at: self.center_of(project.site).map(|(x, y)| [x, y]),
        });
        let known = |(x, y): &(i32, i32)| self.map.cell_at(*x, *y).is_some_and(|at| self.fog.explored(viewer, at));
        let races = self.races().map(|(player, way, seconds)| Countdown {
            key: if way == Ending::Land { "count-land" } else { "count-glory" },
            player: Some(player),
            seconds,
            paused: false,
            at: self.city_center(player).filter(known).map(|(x, y)| [x, y]),
        });
        weapons.chain(projects).chain(races).collect()
    }

    /// Panel Zaman AI, sejak pemain bisa punya pusat data (§6).
    fn console(&self, player: u8) -> Option<Console> {
        let (state, rules) = (self.player(player), &self.tables.data.ai);
        let known = rules.centers.compute.first().is_some_and(|(age, _)| state.age >= *age);
        if !known || state.defeated {
            return None;
        }
        let mut programs = Buttons { world: self, player, list: Vec::new() };
        if self.has_ai(player) && !self.is_over() {
            programs.programs();
        }
        let mut controls = Buttons { world: self, player, list: Vec::new() };
        if self.has_ai(player) && !self.is_over() {
            controls.autonomy();
            controls.strike();
        }
        Some(Console {
            compute: [state.future.used, state.future.compute],
            energy: state.future.energy,
            dark: self.dark_centers(player),
            swarms: self.swarm_room(player),
            programs: programs.list,
            trust: self.trust(player).map(|trust| [trust, self.trust_rate(player)]),
            incident_at: rules.trust.incident_at,
            next_incident: self.trust(player).map(|_| self.next_incident(player).id()),
            controls: controls.list,
            forecast: self.trust(player).map(|_| self.project_forecast(player)),
        })
    }

    /// Satu pemain di bilah atas, dan yang bisa dilakukan terhadapnya (`EKO-13`).
    fn describe_player(&self, viewer: u8, other: u8) -> PlayerLine {
        let state = self.player(other);
        let mut line = PlayerLine {
            age: state.age,
            score: self.score(other),
            land: self.land_share(other),
            glory: self.glory(other),
            defeated: state.defeated,
            pact: None,
            offers: None,
            offered: None,
            ending: None,
            deals: Vec::new(),
        };
        if viewer == other || state.defeated {
            return line;
        }
        let (mine, theirs) = (self.bond(viewer, other), self.bond(other, viewer));
        line.pact = Some(mine.pact.id());
        line.offers = theirs.offer.map(Pact::id);
        line.offered = mine.offer.map(Pact::id);
        line.ending =
            (mine.lapse > self.tick).then(|| ((mine.lapse - self.tick).div_ceil(TICKS_PER_SECOND)).cast_signed());
        if !self.player(viewer).defeated && !self.is_over() {
            let mut buttons = Buttons { world: self, player: viewer, list: Vec::new() };
            buttons.for_rival(other);
            line.deals = buttons.list;
        }
        line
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
        let alert = |key| Alert { key, item: None, player: None, amount: None, at: None };
        let pact = |key, pact: Pact, who| Alert { item: Some(pact.id().into()), player: Some(who), ..alert(key) };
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
                Event::Captured { by, from } if from == player => {
                    Alert { player: Some(by), ..alert("alert-city-lost") }
                }
                Event::Captured { by, .. } if by == player => alert("alert-city-taken"),
                Event::Joined { player: who, at } => {
                    let key = if who == player { "alert-joined" } else { "alert-rival-joined" };
                    Alert { player: Some(who), at: (who == player).then_some([at.0, at.1]), ..alert(key) }
                }
                Event::Found { player: who, at, find } if who == player => {
                    let at = Some([at.0, at.1]);
                    match self.tables.data.rules.ruins[usize::from(find)] {
                        Find::Chart(_) => Alert { at, ..alert("alert-found-chart") },
                        Find::Stock(stock) => {
                            let best = Resource::ALL.into_iter().max_by_key(|good| stock.amounts()[*good as usize])?;
                            let amount = stock.amounts()[best as usize]
                                * i32::from(self.player(player).age)
                                * self.finders_share(player)
                                / 100;
                            Alert { item: Some(best.id().into()), amount: Some(amount), at, ..alert("alert-found") }
                        }
                    }
                }
                Event::Hired { player: who, at, unit } if who == player => {
                    Alert { item: Some(self.unit_key(unit)), at: Some([at.0, at.1]), ..alert("alert-hired") }
                }
                Event::Recruited { player: who, at } if who == player => {
                    Alert { at: Some([at.0, at.1]), ..alert("alert-recruited") }
                }
                Event::Unsettled { player: who, at } if who == player => {
                    Alert { at: Some([at.0, at.1]), ..alert("alert-unsettled") }
                }
                Event::HeroFell { player: who, unit } if who == player => {
                    Alert { item: Some(self.unit_key(unit)), ..alert("alert-hero-fell") }
                }
                Event::HeroBack { player: who, unit } if who == player => {
                    Alert { item: Some(self.unit_key(unit)), ..alert("alert-hero-back") }
                }
                Event::Tribute { from, to, resource, amount } if to == player => {
                    let item = Some(resource.id().into());
                    Alert { item, amount: Some(amount), player: Some(from), ..alert("alert-tribute") }
                }
                Event::Offered { by, to, pact: what } if to == player => pact("alert-offered", what, by),
                Event::Declined { by, to } if to == player => Alert { player: Some(by), ..alert("alert-declined") },
                Event::Agreed { by, with, pact: what } if by == player || with == player => {
                    pact("alert-agreed", what, if by == player { with } else { by })
                }
                Event::Ending { by, with, pact: what } if with == player => pact("alert-ending", what, by),
                Event::Lapsed { a, b, pact: what } if a == player || b == player => {
                    pact("alert-lapsed", what, if a == player { b } else { a })
                }
                Event::Halted { by, owner, kind, at } if by == player || owner == player => {
                    let key = if owner == player { "alert-halted" } else { "alert-halted-rival" };
                    let item = Some(format!("building-{}", kind.id()));
                    Alert { item, at: Some([at.0, at.1]), ..alert(key) }
                }
                Event::Launched { by, at } => {
                    let key = if by == player { "alert-launched" } else { "alert-launched-rival" };
                    Alert { player: Some(by), at: Some([at.0, at.1]), ..alert(key) }
                }
                Event::Race { player: who, way, on } => {
                    let key = match (way, on, who == player) {
                        (Ending::Land, true, true) => "alert-land",
                        (Ending::Land, true, false) => "alert-land-rival",
                        (Ending::Land, false, true) => "alert-land-over",
                        (Ending::Land, false, false) => "alert-land-over-rival",
                        (_, true, true) => "alert-glory",
                        (_, true, false) => "alert-glory-rival",
                        (_, false, true) => "alert-glory-over",
                        (_, false, false) => "alert-glory-over-rival",
                    };
                    Alert { player: Some(who), ..alert(key) }
                }
                Event::ProjectStarted { player: who, at } => {
                    let key = if who == player { "alert-project" } else { "alert-project-rival" };
                    Alert { player: Some(who), at: Some([at.0, at.1]), ..alert(key) }
                }
                Event::ProjectFailed { player: who } => {
                    let key = if who == player { "alert-project-failed" } else { "alert-project-failed-rival" };
                    Alert { player: Some(who), ..alert(key) }
                }
                Event::Clock { value } => Alert { amount: Some(value), ..alert("alert-clock") },
                Event::Invaded { at } => Alert { at: Some([at.0, at.1]), ..alert("alert-invaded") },
                Event::Razed { player: who, at } => {
                    let key = if who == player { "alert-razed" } else { "alert-razed-rival" };
                    Alert { player: Some(who), at: Some([at.0, at.1]), ..alert(key) }
                }
                Event::Stunned { player: who, by, count, at } if who == player || by == player => {
                    let key = if who == player { "alert-stunned" } else { "alert-stunned-rival" };
                    Alert { amount: Some(count), at: Some([at.0, at.1]), ..alert(key) }
                }
                Event::Warded { player: who, by, at } if who == player || by == player => {
                    let (key, other) = if who == player { ("alert-warded", by) } else { ("alert-warded-rival", who) };
                    Alert { player: Some(other), at: Some([at.0, at.1]), ..alert(key) }
                }
                Event::Dark { player: who, at } if who == player => {
                    let item = Some(format!("building-{}", BuildingKind::DataCenter.id()));
                    Alert { item, at: Some([at.0, at.1]), ..alert("alert-dark") }
                }
                Event::Incident { player: who, what } => {
                    let key = if who == player { "alert-incident" } else { "alert-incident-rival" };
                    Alert { item: Some(what.id().into()), player: Some(who), ..alert(key) }
                }
                Event::ProgramLost { player: who, program } if who == player => {
                    let general = self.tables.data.ai.programs.len();
                    let id = &self.program(player, program)?.id;
                    let own = usize::from(program) >= general;
                    let item = Some(if own { id.clone() } else { format!("program-{id}") });
                    Alert { item, ..alert("alert-program-lost") }
                }
                Event::Read { by, kind, at } if by == player => {
                    let item = Some(format!("building-{}", kind.id()));
                    Alert { item, at: Some([at.0, at.1]), ..alert("alert-spied") }
                }
                Event::Raided { player: who, amount, at } if who == player => {
                    Alert { amount: Some(amount), at: Some([at.0, at.1]), ..alert("alert-raided") }
                }
                _ => return None,
            })
        });
        let last_call = self.tick.is_multiple_of(TICKS_PER_SECOND)
            && !self.is_over()
            && self.seconds_left().is_some_and(|left| left == LAST_CALL || left == 60);
        let passes = self.tick.is_multiple_of(TICKS_PER_SECOND)
            && self.satellite_phase(player).is_some_and(|(second, _)| second == 0);
        let alerts = alerts.chain(last_call.then(|| alert("alert-last-call")));
        alerts.chain(passes.then(|| alert("alert-satellite"))).collect()
    }

    /// Sisa detik sampai skor menentukan pemenang.
    fn seconds_left(&self) -> Option<i32> {
        let left = self.deadline().saturating_sub(self.tick) / TICKS_PER_SECOND;
        // Pelajaran tidak dinilai dengan skor.
        (self.contest && self.lesson.is_none()).then_some(left.cast_signed())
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
        sort_by_key(&mut groups, |(kind, count)| (-count, *kind));
        let row = rows[0];
        let owner = self.units.owner[row];
        let fighter = &self.players[usize::from(owner)].fighters[self.form_of(row)];
        // HP bersyarat ditampilkan sebagai HP, walaupun simulasi menghitungnya sebagai ketahanan.
        let tough = |row: usize, hp: i32| {
            let (stout, full) = self.toughness(row);
            if stout == full { hp } else { (i64::from(hp) * i64::from(stout) / i64::from(full.max(1))) as i32 }
        };
        let sum = |pick: &dyn Fn(usize) -> i32| rows.iter().map(|row| pick(*row)).sum::<i32>();
        Selection {
            groups: groups.into_iter().map(|(kind, count)| Group { key: self.unit_key(kind), count }).collect(),
            owner: self.shown(owner),
            hp: sum(&|row| tough(row, self.units.hp[row])),
            max_hp: sum(&|row| self.toughness(row).0),
            attack: self.attack_of(row, None),
            armor: fighter.armor,
            range: self.range_of(row) * 10 / TILE,
            rank: self.units.rank[row],
            weary: if owner == viewer { sum(&|row| i32::from(self.units.exposed[row] > 0)) } else { 0 },
            load: self
                .capacity_of(self.units.id(row))
                .filter(|_| rows.len() == 1)
                .map(|capacity| [self.load_of(self.units.id(row)), capacity]),
            built: 100,
            staff: None,
            output: self.trade_output(viewer, rows),
            influence: None,
            hirable: None,
            holder: None,
            dark: false,
            down: if owner == viewer { sum(&|row| i32::from(self.units.grounded[row])) } else { 0 },
            stunned: sum(&|row| i32::from(self.is_stunned(row))),
            halted: None,
            exposed: None,
            queue: Vec::new(),
            heirlooms: Vec::new(),
            notes: self.notes_on(row),
        }
    }

    /// Hasil semua rute dagang yang dipilih per menit (`EKO-10`).
    fn trade_output(&self, viewer: u8, rows: &[usize]) -> Option<Amount> {
        let own = rows.iter().filter(|row| self.units.owner[**row] == viewer);
        let routes: Vec<i32> = own.filter_map(|row| self.route_income(self.units.id(*row))).collect();
        (!routes.is_empty()).then(|| Amount { id: Resource::Wealth.id(), value: routes.iter().sum(), short: false })
    }

    fn unit_key(&self, kind: u8) -> String {
        self.tables.data.units[usize::from(kind)].key()
    }

    fn describe_building(&self, player: u8, row: usize) -> Selection {
        let def = self.def_of(row);
        let owner = self.buildings.owner[row];
        let own = owner == player;
        let age = self.players[usize::from(owner)].age;
        let id = self.buildings.id(row);
        let exposed = self.exposed_to(player, row);
        let shown = own || exposed.is_some();
        let queue = self.building_queues[row].iter().enumerate().filter(|_| shown).map(|(index, job)| {
            let percent = if index == 0 { self.job_percent(row, job) } else { 0 };
            let key = match job.what {
                JobKind::Train(kind) | JobKind::Upgrade(_, kind) => self.unit_key(kind),
                JobKind::Research(tech) => format!("tech-{}", self.tables.data.techs[usize::from(tech)].id),
                JobKind::AdvanceAge => format!("age-{}", self.tables.data.age(age + 1).id),
            };
            let cancel = own.then(|| Command::Cancel { building: id, index: index as u8 }.to_hex());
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
        let kind = self.buildings.kind[row];
        let key = if kind == BuildingKind::RareGood {
            format!("good-{}", self.tables.data.goods[usize::from(self.buildings.content[row])].id)
        } else if self.is_pond(row) {
            "building-pond".into()
        } else {
            self.tables.data.building_key(self.origin_of(row), kind, age)
        };
        let needed_influence = self.tables.data.rules.towns.joins_at;
        let neutral_town = owner == self.neutral() && self.is_city(row);
        let holder = self.units.row(EntityId(self.buildings.holder[row]));
        Selection {
            groups: vec![Group { key, count: 1 }],
            owner: self.shown(owner),
            hp: if kind.is_wild() { 0 } else { self.buildings.hp[row] },
            max_hp: if kind.is_wild() { 0 } else { self.building_max_hp(row) },
            attack: self.firepower(row),
            armor: self.building_armor(id.0),
            range: self.gun_range(row) / 100,
            rank: 0,
            weary: 0,
            load: self
                .hold_of(id)
                .filter(|_| self.admits(player, id))
                .map(|hold| [self.load_of(id), i32::from(hold.capacity)]),
            built: if self.buildings.done[row] { 100 } else { self.buildings.work[row] * 100 / needed.max(1) },
            staff: staffed.then(|| [i32::from(self.crew.get(row).copied().unwrap_or(0)), i32::from(def.workers)]),
            output: resource
                .filter(|_| staffed)
                .map(|resource| (resource, self.output_of(row)))
                .or_else(|| {
                    let paid = self.post_income(row).filter(|_| own && self.buildings.done[row]);
                    paid.map(|wealth| (Resource::Wealth, wealth))
                })
                .map(|(resource, value)| Amount { id: resource.id(), value, short: false }),
            influence: neutral_town.then(|| {
                let (points, rate) = self.influence(id, player);
                [points, rate, needed_influence]
            }),
            hirable: (kind == BuildingKind::Camp).then(|| self.buildings.store[row].into()),
            holder: holder.map(|unit| self.units.owner[unit]),
            dark: own && self.buildings.dark[row],
            down: 0,
            stunned: 0,
            halted: self.halted_for(row),
            exposed,
            queue: queue.collect(),
            heirlooms: if self.capital(owner) == Some(row) { self.heirlooms(owner) } else { Vec::new() },
            notes: if own { self.notes_for(row) } else { Vec::new() },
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
        target: Option<EntityId>,
        queued: bool,
    ) -> Option<Command> {
        if mode == PointMode::Strike {
            return self.may_strike(player, (x, y)).map(|_| Command::CyberStrike { x, y });
        }
        if mode == PointMode::Launch {
            return self.may_aim(player, (x, y)).then_some(Command::Launch { x, y });
        }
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
                if let Some(unit) = self.cart_among(player, &units, kind) {
                    return Some(Command::Unpack { unit, x, y });
                }
                Some(Command::Build { units, kind, x, y, queued })
            }
            PointMode::Attack => Some(Command::Move { units, x, y, attack: true, queued }),
            PointMode::Rally | PointMode::Drop | PointMode::Strike | PointMode::Launch => None,
            PointMode::Sabotage => {
                let target = target?;
                let spies = self.spies_among(&units, target);
                let ready = !spies.is_empty() && self.can_halt(player, target);
                ready.then_some(Command::Sabotage { units: spies, target, queued })
            }
            PointMode::Cast => {
                let mut heroes = units.into_iter().filter(|id| self.ability_wait(*id).is_some());
                heroes.next().map(|unit| Command::Cast { unit, x, y })
            }
            PointMode::Smart => {
                let alive = target.filter(|id| self.owner_of(id.0).is_some());
                let target = alive.or_else(|| self.building_under(player, x, y));
                match target.map(|target| (target, self.owner_of(target.0))) {
                    Some((to, _)) if self.wants_trade(&units, to) => Some(Command::Route { units, to, queued }),
                    // Penyusup tidak bersenjata, jadi klik di bangunan lawan berarti melumpuhkannya.
                    Some((target, _)) if self.can_halt(player, target) && self.all_spies(&units, target) => {
                        Some(Command::Sabotage { units, target, queued })
                    }
                    Some((target, Some(owner))) if owner != player && self.wants_fight(&units, target, owner) => {
                        Some(Command::Attack { units, target, queued })
                    }
                    Some((building, _)) if building.is_building() && self.wants_hands(&units, building) => {
                        Some(Command::Work { units, building, queued })
                    }
                    Some((into, _)) if self.wants_guests(&units, into) => Some(Command::Board { units, into, queued }),
                    _ => Some(Command::Move { units, x, y, attack: false, queued }),
                }
            }
        }
    }

    /// Unit terpilih yang bisa melumpuhkan bangunan ini sekarang.
    fn spies_among(&self, units: &[EntityId], target: EntityId) -> Vec<EntityId> {
        let ready = |id: &&EntityId| {
            let row = self.units.row(**id);
            row.is_some_and(|row| self.can_enter(row, target) && self.sabotage_wait(row) == 0)
        };
        units.iter().filter(ready).copied().collect()
    }

    fn all_spies(&self, units: &[EntityId], target: EntityId) -> bool {
        units.iter().filter_map(|id| self.units.row(*id)).all(|row| self.can_enter(row, target))
    }

    /// Bangunan sendiri di petak ini, misalnya ladang yang diklik di sela-sela pekerjanya.
    fn building_under(&self, player: u8, x: i32, y: i32) -> Option<EntityId> {
        let id = self.map.cell_at(x, y).and_then(|cell| self.map.building_at(cell)).map(EntityId)?;
        self.own_building(player, id).map(|_| id)
    }

    /// Klik di stasiun lain memberangkatkan penumpang stasiun yang sedang dipilih. Begitu juga terowongan.
    fn is_station_under(&self, player: u8, from: EntityId, x: i32, y: i32) -> bool {
        let is_station = |id: EntityId| {
            let row = self.own_building(player, id).filter(|row| self.buildings.done[*row]);
            row.map(|row| self.def_of(row)).is_some_and(|def| def.track && def.hold.is_some())
        };
        let under = self.building_under(player, x, y).filter(|to| *to != from);
        let linked = is_station(from) && under.is_some_and(is_station);
        self.load_of(from) > 0 && (linked || self.tunnel_end(from, (x, y)).is_some())
    }

    /// Ada unit terpilih yang bisa masuk ke sini.
    fn wants_guests(&self, units: &[EntityId], into: EntityId) -> bool {
        let own = units.iter().filter_map(|id| self.units.row(*id));
        self.admits(self.units_owner(units), into) && own.into_iter().any(|row| self.fits(row, into))
    }

    /// Pedagang atau pengangkut barang yang menunjuk tujuan dagangnya (`EKO-10`, `EKO-11`).
    fn wants_trade(&self, units: &[EntityId], to: EntityId) -> bool {
        let Some(site) = self.buildings.row(to) else { return false };
        let kind = self.buildings.kind[site];
        let fair = matches!(kind, BuildingKind::Market | BuildingKind::TownCenter | BuildingKind::Dock);
        units.iter().filter_map(|id| self.units.row(*id)).any(|row| {
            let def = &self.tables.data.units[usize::from(self.units.kind[row])];
            (def.trades > 0 && fair) || (def.collects > 0 && kind == BuildingKind::RareGood)
        })
    }

    /// Klik di milik pihak lain berarti menyerang. Kota netral hanya diserang pasukan bersenjata.
    fn wants_fight(&self, units: &[EntityId], target: EntityId, owner: u8) -> bool {
        let wild = self.is_untouchable(target);
        let armed = units.iter().filter_map(|id| self.units.row(*id)).any(|row| self.can_harm(row, target));
        !wild && (self.is_foe(self.units_owner(units), owner) || (owner == self.neutral() && armed))
    }

    fn units_owner(&self, units: &[EntityId]) -> u8 {
        units.iter().find_map(|id| self.units.row(*id)).map_or(NEUTRAL, |row| self.units.owner[row])
    }

    fn wants_hands(&self, units: &[EntityId], building: EntityId) -> bool {
        let Some(row) = self.buildings.row(building) else { return false };
        let has_hands = units.iter().filter_map(|id| self.units.row(*id)).any(|unit| self.can_serve(unit, row));
        let useful = !self.buildings.done[row]
            || self.buildings.hp[row] < self.building_max_hp(row)
            || self.def_of(row).workers > 0;
        has_hands && useful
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

/// Harga ini, dengan tanda pada bagian yang belum terbayar oleh stok itu.
fn amounts(cost: &Cost, stock: [i32; Resource::COUNT]) -> Vec<Amount> {
    let pairs = Resource::ALL.into_iter().zip(cost.amounts()).filter(|(_, value)| *value > 0);
    let short = |resource: Resource, value: i32| stock[resource as usize] < value;
    pairs.map(|(resource, value)| Amount { id: resource.id(), value, short: short(resource, value) }).collect()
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
            later: None,
            radius: None,
            forecast: None,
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
        let state = self.world.player(self.player);
        let affordable = state.can_pay(cost);
        let button = self.list.last_mut().expect("dipanggil setelah push");
        (button.cost, button.seconds) = (amounts(cost, state.stock()), seconds);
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
            let player = self.player;
            let open = |def: &&kala_data::BuildingDef| {
                // Kota kedua baru dikenal setelah zamannya mengizinkan (`EKO-16`).
                let known = def.kind != BuildingKind::TownCenter || city_limit > 1;
                world.is_offered(player, def.kind) && world.opens_at(player, def.kind) <= state.age && known
            };
            for (menu, key, page) in
                [(Menu::Industry, "menu-industry", PAGE_INDUSTRY), (Menu::Digital, "menu-digital", PAGE_DIGITAL)]
            {
                if world.tables.data.buildings.iter().any(|def| open(&def) && def.menu == menu) {
                    self.push(0, key, "action-open").open = Some(page);
                }
            }
            for def in world.tables.data.buildings.iter().filter(open) {
                let page = match def.menu {
                    Menu::Economy => PAGE_ECONOMY,
                    Menu::Military => PAGE_MILITARY,
                    Menu::Industry => PAGE_INDUSTRY,
                    Menu::Digital => PAGE_DIGITAL,
                };
                let button = self.push(page, world.site_key(self.player, def.kind), "action-build");
                (button.mode, button.build) = (Some(PointMode::Build), Some([def.kind as u8, def.size]));
                self.price(&world.building_cost(self.player, def.kind), def.build_seconds);
                if def.kind == BuildingKind::TownCenter && cities >= city_limit {
                    let button = self.list.last_mut().expect("baru saja ditambah");
                    (button.enabled, button.reason) = (false, Some("reason-city-limit"));
                } else if world.has_enough(self.player, def.kind) {
                    let button = self.list.last_mut().expect("baru saja ditambah");
                    (button.enabled, button.reason) = (false, Some("reason-limit"));
                }
            }
        }
        if let Some(kind) = rows.iter().find_map(|row| world.raises(*row)) {
            let def = world.tables.building(kind);
            let button = self.push(0, world.site_key(self.player, kind), "action-build");
            (button.mode, button.build) = (Some(PointMode::Build), Some([kind as u8, def.size]));
            self.price(&world.building_cost(self.player, kind), def.build_seconds);
        }
        let agents = rows.iter().filter(|row| world.sabotage_of(**row).is_some());
        let agents = agents.map(|row| {
            let knack = world.knack_of(*row);
            let key = match (knack.spies, knack.remote) {
                (Some(_), _) => "ability-spy",
                (None, 0) => "ability-sabotage",
                (None, _) => "ability-breach",
            };
            (world.sabotage_wait(*row), key)
        });
        if let Some((wait, key)) = agents.min() {
            let button = self.push(0, key, "action-sabotage");
            (button.mode, button.seconds) = (Some(PointMode::Sabotage), wait);
            if wait > 0 {
                (button.enabled, button.reason) = (false, Some("reason-ability-wait"));
            }
        }
        if armed {
            self.push(0, "action-attack-move", "action-order").mode = Some(PointMode::Attack);
        }
        self.push(0, "action-stop", "action-order").command = Some(Command::Stop { units: ids.clone() }.to_hex());
        for row in rows.iter().copied() {
            self.ability(row);
        }
        for kind in world.movable_kinds(self.player) {
            if world.cart_among(self.player, &ids, kind).is_some() {
                let size = world.tables.building(kind).size;
                let key = world.tables.data.building_key(state.nation, kind, state.age);
                let seconds = world.tables.data.rules.nomads.pitch_seconds;
                let button = self.push(0, key, "action-unpack");
                (button.mode, button.build) = (Some(PointMode::Build), Some([kind as u8, size]));
                button.seconds = seconds;
            }
        }
        self.seeks_trade(rows, &ids);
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
            let formations = [
                ("formation-line", Formation::Line),
                ("formation-box", Formation::Box),
                ("formation-spread", Formation::Spread),
            ];
            let wagons = world.may_circle(self.player, rows).then_some(("formation-wagon", Formation::WagonFort));
            for (key, formation) in formations.into_iter().chain(wagons) {
                let button = self.push(0, key, "action-formation");
                button.active = world.units.formation[first] == formation;
                button.command = Some(Command::Formation { units: ids.clone(), formation }.to_hex());
            }
        }
    }

    /// Kemampuan satu tokoh, atau berapa lama lagi ia siap (`BGS-8`).
    fn ability(&mut self, row: usize) {
        let world = self.world;
        let unit = world.units.id(row);
        let Some((ability, wait)) = world.ability_of(row).zip(world.ability_wait(unit)) else { return };
        let idle = matches!(ability, Ability::Insight { .. }) && world.longest_research(self.player).is_none();
        let button = self.push(0, ability.id(), "action-ability");
        if matches!(ability, Ability::Survey { .. }) {
            button.mode = Some(PointMode::Cast);
        } else {
            button.command = Some(Command::Cast { unit, x: -1, y: -1 }.to_hex());
        }
        button.seconds = wait;
        if wait > 0 {
            (button.enabled, button.reason) = (false, Some("reason-ability-wait"));
        } else if idle {
            (button.enabled, button.reason) = (false, Some("reason-ability-research"));
        }
    }

    /// Semua program AI yang bisa dipakai bangsa ini (`ZAI-2`).
    fn programs(&mut self) {
        let world = self.world;
        let state = world.player(self.player);
        for (index, def) in world.tables.programs(state.nation) {
            let own = index >= world.tables.data.ai.programs.len();
            let running = state.future.programs.iter().find(|running| usize::from(running.program) == index);
            let key = if own { def.id.clone() } else { format!("program-{}", def.id) };
            self.push(0, key, if running.is_some() { "action-program-stop" } else { "action-program" });
            self.price(&def.price, world.tables.data.ai.boot_seconds);
            let button = self.list.last_mut().expect("baru saja ditambah");
            button.command = Some(Command::Program { program: index as u8, on: running.is_none() }.to_hex());
            if def.compute > 0 {
                let short = running.is_none() && def.compute > state.future.compute - state.future.used;
                button.cost.insert(0, Amount { id: "compute", value: def.compute, short });
            }
            if let Some(running) = running {
                (button.enabled, button.reason) = (true, None);
                button.active = running.ready <= world.tick;
                button.seconds = running.ready.saturating_sub(world.tick).div_ceil(TICKS_PER_SECOND).cast_signed();
            } else if let Some(reason) = world.program_refusal(self.player, def) {
                (button.enabled, button.reason) = (false, Some(reason));
            }
        }
    }

    /// Pilihan otonomi (`ZAI-5`).
    fn autonomy(&mut self) {
        let world = self.world;
        let state = &world.player(self.player).future;
        for (index, level) in world.tables.data.ai.autonomy.iter().enumerate() {
            let button = self.push(0, format!("autonomy-{}", level.id), "action-autonomy");
            button.active = usize::from(state.autonomy) == index;
            button.command = Some(Command::Autonomy { level: index as u8 }.to_hex());
            if !button.active && state.autonomy_until > world.tick {
                (button.enabled, button.reason) = (false, Some("reason-autonomy-wait"));
                button.seconds = (state.autonomy_until - world.tick).div_ceil(TICKS_PER_SECOND).cast_signed();
            }
        }
    }

    /// Serangan siber, selama programnya menyala (`ZAI-4`).
    fn strike(&mut self) {
        let Some(blow) = self.world.blow(self.player) else { return };
        let wait = self.world.strike_wait(self.player);
        let button = self.push(0, "action-strike", "action-strike");
        (button.mode, button.seconds) = (Some(PointMode::Strike), wait);
        button.radius = Some(blow.tiles);
        if wait > 0 {
            (button.enabled, button.reason) = (false, Some("reason-ability-wait"));
        }
    }

    /// Perjanjian dan upeti dengan satu pemain lain (`EKO-13`).
    fn for_rival(&mut self, other: u8) {
        let (world, me) = (self.world, self.player);
        let (mine, theirs) = (world.bond(me, other), world.bond(other, me));
        let deal = |pact| Some(Command::Pact { with: other, pact }.to_hex());
        if let Some(offer) = theirs.offer {
            self.push(0, offer.id(), "action-accept").command = deal(offer);
            self.push(0, offer.id(), "action-decline").command = deal(mine.pact);
        }
        // Perjanjian di laga tim tidak bisa berubah, dan upeti hanya untuk rekan (§8.2).
        if world.has_teams() && !world.is_teammate(me, other) {
            return;
        }
        let open = |pact: &Pact| !world.has_teams() && *pact > mine.pact && theirs.offer != Some(*pact);
        let closer = Pact::ALL.into_iter().filter(open);
        for pact in closer {
            let allowed = world.may_agree(me, other, pact);
            let button = self.push(0, pact.id(), "action-offer");
            (button.command, button.active, button.enabled) = (deal(pact), mine.offer == Some(pact), allowed);
            if !allowed {
                let old = world.may_agree(me, other, Pact::Trade) && pact == Pact::Alliance;
                let alone = old
                    && [me, other]
                        .iter()
                        .all(|player| world.player(*player).age >= world.tables.data.rules.pacts.alliance_age);
                button.reason = Some(match (pact, alone) {
                    (Pact::Alliance, true) => "reason-pact-rival",
                    (Pact::Alliance, false) => "reason-pact-alliance",
                    _ => "reason-pact-age",
                });
            }
        }
        if mine.pact > Pact::War && mine.lapse == 0 && !world.has_teams() {
            self.push(0, Pact::War.id(), "action-break").command = deal(Pact::War);
        }
        let ages = [me, other].map(|player| world.player(player).age);
        for resource in Resource::ALL.into_iter().filter(|good| ages.iter().all(|age| World::is_open(*good, *age))) {
            let price =
                Cost::from_amounts(std::array::from_fn(|i| if i == resource as usize { TRIBUTE.into() } else { 0 }));
            self.push(0, resource.id(), "action-tribute").command =
                Some(Command::Tribute { to: other, resource, amount: TRIBUTE }.to_hex());
            self.price(&price, 0);
        }
    }

    /// Pasukan sendiri di dermaga sewaan milik sekutu (`BaseLease`).
    fn for_lease(&mut self, row: usize) {
        let (world, id) = (self.world, self.world.buildings.id(row));
        let mut guests = world.units.rows().filter(|guest| world.units.inside[*guest] == id.0);
        if guests.any(|guest| world.units.owner[guest] == self.player) {
            self.push(0, "action-unload", "action-order").command =
                Some(Command::Unload { from: vec![id], x: -1, y: -1 }.to_hex());
        }
    }

    /// Tentara bayaran di satu kubu (`EKO-21`).
    fn for_camp(&mut self, row: usize) {
        let world = self.world;
        let state = world.player(self.player);
        let camp = world.buildings.id(row);
        let hire = &world.tables.data.rules.hire;
        for class in &hire.classes {
            let Some((unit, price)) = world.mercenary(self.player, *class) else { continue };
            self.push(0, world.unit_key(unit), "action-hire").command =
                Some(Command::Hire { camp, class: *class }.to_hex());
            self.price(&price, 0);
            let needed = world.tables.kinds[usize::from(unit)].population;
            let button = self.list.last_mut().expect("baru saja ditambah");
            if state.population + needed > state.population_cap {
                (button.enabled, button.reason) = (false, Some("reason-hire-population"));
            } else if world.buildings.store[row] == 0 {
                (button.enabled, button.reason) = (false, Some("reason-hire-empty"));
            }
        }
    }

    /// Mencarikan rute dagang atau barang langka untuk unit yang dipilih.
    fn seeks_trade(&mut self, rows: &[usize], ids: &[EntityId]) {
        let world = self.world;
        let def = |row: usize| &world.tables.data.units[usize::from(world.units.kind[row])];
        let carrier = rows.iter().copied().find(|row| def(*row).trades > 0);
        if let Some(row) = carrier {
            self.push(0, "action-seek-route", "action-order");
            self.send_to(world.errand(row), ids, "reason-no-route");
        }
        let merchant = rows.iter().copied().find(|row| def(*row).collects > 0);
        if let Some(row) = merchant {
            self.push(0, "action-seek-good", "action-order");
            self.send_to(world.errand(row), ids, "reason-no-good");
        }
    }

    /// Tombol terakhir mengirim unit ke `site`, atau menjelaskan kenapa belum bisa.
    fn send_to(&mut self, site: Option<usize>, ids: &[EntityId], reason: &'static str) {
        let to = site.map(|site| self.world.buildings.id(site));
        let button = self.list.last_mut().expect("baru saja ditambah");
        match to {
            Some(to) => button.command = Some(Command::Route { units: ids.to_vec(), to, queued: false }.to_hex()),
            None => (button.enabled, button.reason) = (false, Some(reason)),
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
        let until = world.buildings.shift[row];
        if until > 0 {
            // Selama dibongkar tidak ada yang lain yang bisa dikerjakan di sini.
            let button = self.push(0, "action-pack-stop", "action-order");
            button.command = Some(Command::Pack { building: id }.to_hex());
            button.seconds = until.saturating_sub(world.tick).div_ceil(TICKS_PER_SECOND).cast_signed();
            return;
        }
        let lead =
            |seconds: i32, order: &Order| world.lead_time(row, seconds, order).div_ceil(TICKS_PER_SECOND).cast_signed();
        for unit in world.trainable_at(self.player, row) {
            let seconds = world.training_time(row, unit).div_ceil(TICKS_PER_SECOND).cast_signed();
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
            if let Some(reason) = world.swarm_refusal(self.player, unit) {
                (button.enabled, button.reason) = (false, Some(reason));
            }
        }
        for class in data.building(kind).map_or(&[][..], |def| &def.trains) {
            if let Some(unit) = world.upgrade_for(self.player, *class) {
                self.push(0, world.unit_key(unit), "action-upgrade").command =
                    Some(Command::Upgrade { building: id, class: *class }.to_hex());
                self.price(&world.upgrade_cost(self.player, unit), lead(data.rules.upgrade_seconds, &Order::Progress));
            }
        }
        if kind == BuildingKind::TownCenter
            && let Some(cost) = world.advance_cost(self.player)
        {
            let next = data.age(world.player(self.player).age + 1);
            self.push(0, format!("age-{}", next.id), "action-advance").command =
                Some(Command::AdvanceAge { building: id }.to_hex());
            self.price(&cost, lead(next.research_seconds, &Order::Progress));
        }
        for tech in world.researchable(self.player, kind) {
            let def = &data.techs[usize::from(tech)];
            self.push(0, format!("tech-{}", def.id), "action-research").command =
                Some(Command::Research { building: id, tech }.to_hex());
            self.price(&world.research_cost(self.player, tech), lead(def.seconds, &Order::Tech(def)));
        }
        if let Some(hero) = world.hero_inside(id) {
            self.ability(hero);
        }
        if world.is_launch_base(self.player, id) && world.knows_weapon(self.player) {
            let (rules, wait) = (&data.ai.weapon, world.launch_wait(self.player));
            self.push(0, "action-launch", "action-launch");
            self.price(&rules.cost, wait);
            let button = self.list.last_mut().expect("baru saja ditambah");
            (button.mode, button.radius) = (Some(PointMode::Launch), Some(rules.tiles));
            if wait > 0 {
                (button.enabled, button.reason) = (false, Some("reason-ability-wait"));
            } else if !world.has_launch_base(self.player) {
                (button.enabled, button.reason) = (false, Some("reason-halted"));
                button.seconds = world.halted_for(row).unwrap_or(0);
            }
        }
        if world.hosts_project(self.player, row) {
            let rules = &data.ai.project;
            self.push(0, "action-project", "action-project").command = Some(Command::Project { building: id }.to_hex());
            self.price(&rules.cost, world.project_seconds());
            let short = !world.has_project_compute(self.player);
            let button = self.list.last_mut().expect("baru saja ditambah");
            button.cost.push(Amount { id: "compute", value: rules.compute, short });
            button.forecast = Some(world.project_forecast(self.player));
            if let Some(reason) = world.project_refusal(self.player) {
                (button.enabled, button.reason) = (false, Some(reason));
            }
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
            self.choices(row);
            self.civics(row);
        }
        if world.is_movable(row) {
            let key = data.building_key(world.player(self.player).nation, kind, world.player(self.player).age);
            let button = self.push(0, key, "action-pack");
            button.command = Some(Command::Pack { building: id }.to_hex());
            button.seconds = data.rules.nomads.pack_seconds;
            button.reason = world.pack_refusal(row);
            button.enabled = button.reason.is_none();
        }
        if !world.trainable(self.player, kind).is_empty() {
            self.push(0, "action-rally", "action-order").mode = Some(PointMode::Rally);
        }
    }

    /// Pilihan sekali seumur laga untuk aturan khusus bangsanya (§7.7).
    fn choices(&mut self, row: usize) {
        let world = self.world;
        if world.may_pick_local(row) {
            let site = world.buildings.id(row);
            for (choice, (key, _)) in (0..).zip(&world.tables.data.rules.special.local.choices) {
                self.push(0, key.clone(), "action-choose").command = Some(Command::Choose { site, choice }.to_hex());
            }
        }
        if world.capital(self.player) == Some(row) {
            let site = world.buildings.id(row);
            for (choice, loan) in (0..).zip(world.loans(self.player)) {
                let command = Command::Choose { site, choice };
                self.push(0, loan.id.clone(), "action-choose").command = Some(command.to_hex());
            }
        }
    }

    /// Halaman spesialisasi kota dan kebijakan nasional (`EKO-7`, `EKO-8`).
    fn civics(&mut self, row: usize) {
        let world = self.world;
        let (state, rules) = (world.player(self.player), &world.tables.data.rules);
        if state.age >= rules.focus.age {
            self.push(0, "menu-focus", "action-open").open = Some(PAGE_FOCUS);
            let current = world.focuses(row);
            for focus in Focus::ALL {
                let command = Command::Specialize { city: world.buildings.id(row), focus };
                let button = self.push(PAGE_FOCUS, focus.id(), "action-focus");
                let chosen = current.into_iter().flatten().find(|(own, _)| *own == focus);
                button.active = chosen.is_some();
                button.command = Some(command.to_hex());
                if chosen.is_some_and(|(_, from)| from > world.tick) {
                    button.reason = Some("reason-focus-pending");
                } else if current[usize::from(world.takes_second(row))].is_some() && !button.active {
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
        let foresight = self.world.foresees_prices(self.player);
        for sell in &open {
            for buy in open.iter().filter(|buy| *buy != sell) {
                let bought = self.world.quote(self.player, *sell, *buy, TRADE_AMOUNT);
                let later =
                    foresight.map(|seconds| self.world.quote_later(self.player, *sell, *buy, TRADE_AMOUNT, seconds));
                let price = Cost::from_amounts(std::array::from_fn(|i| {
                    if i == *sell as usize { i32::from(TRADE_AMOUNT) } else { 0 }
                }));
                let button = self.push(0, format!("trade-{}-{bought}", buy.id()), "action-trade");
                button.command = Some(Command::Trade { sell: *sell, buy: *buy, amount: TRADE_AMOUNT }.to_hex());
                button.later = later;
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
