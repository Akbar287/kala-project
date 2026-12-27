//! Pelajaran singkat (§8.2): langkah, kemajuan, dan penunjuknya.
//!
//! HUD tidak mengenal aturan permainan, jadi apa yang harus dikerjakan berikutnya dihitung di sini
//! (`KEP-2`). Kalau pemain menyimpang dari urutannya, [`World::plan`] mencari jalan memutar, misalnya Rumah
//! dulu kalau penduduknya penuh.

use crate::World;
use crate::buildings::JobKind;
use crate::fog::EXPLORED;
use crate::hash::Hasher;
use crate::trust::TRUST_UNIT;
use crate::units::{NONE, Task};
use crate::world::Event;
use kala_data::{
    BuildingKind, Cost, EntityId, GameData, Goal, LessonPanel, LessonStep, Lineup, Prop, Skill, Source, Stance,
    TICKS_PER_SECOND, TILE, Thing, UnitClass, UnitDef,
};
use serde::{Deserialize, Serialize};

/// Pemain yang belajar. Pemain lain hanya isi yang ditempatkan.
const LEARNER: u8 = 0;
const FOE: u8 = 1;
/// Stok yang dijamin satu langkah ditambah lagi tiap sekian detik.
const REFILL_SECONDS: u32 = 30;
/// Tempat bangunan dicari sampai sejauh ini dari ibu kota, dalam petak.
const REACH: i32 = 48;
/// Pasukan yang lebih kecil dari ini dilengkapi dulu sebelum disuruh menyerang.
const LEAST_ARMY: usize = 5;
/// Setelah tempat pertama ditemukan, sekian lingkaran lagi ikut dibandingkan.
const CHOICES: i32 = 4;

/// Pelajaran yang sedang berjalan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LessonRun {
    /// Nomornya di data.
    index: u8,
    step: u8,
    felled: i32,
    captured: i32,
    joined: i32,
    strikes: i32,
    /// Tempat yang ditunjuk untuk bangunan berikutnya: jenis dan petak sudutnya.
    spot: Option<(BuildingKind, (i32, i32))>,
}

impl LessonRun {
    const fn new(index: u8) -> Self {
        Self { index, step: 0, felled: 0, captured: 0, joined: 0, strikes: 0, spot: None }
    }

    pub fn hash_into(&self, hasher: &mut Hasher) {
        hasher.word(u32::from(self.index) << 8 | u32::from(self.step));
        for count in [self.felled, self.captured, self.joined, self.strikes] {
            hasher.word(count.cast_unsigned());
        }
        if let Some((kind, (x, y))) = self.spot {
            [kind as u32, x.cast_unsigned(), y.cast_unsigned()].into_iter().for_each(|word| hasher.word(word));
        }
    }

    fn count(&mut self, events: &[Event], neutral: u8) {
        for event in events {
            match *event {
                Event::Fell { owner: FOE, .. } => self.felled += 1,
                Event::Captured { by: LEARNER, from } if from == neutral => self.joined += 1,
                Event::Captured { by: LEARNER, .. } => self.captured += 1,
                Event::Joined { player: LEARNER, .. } => self.joined += 1,
                Event::Struck { by: LEARNER, .. } => self.strikes += 1,
                _ => {}
            }
        }
    }
}

/// Yang perlu terjadi berikutnya, apa pun yang sedang dipilih pemain.
enum Plan {
    /// Menunggu, dengan kunci teks alasannya dan tempat yang ditunggu.
    Wait(&'static str, Option<Place>),
    /// Mendirikan bangunan ini.
    Build(BuildingKind),
    /// Melanjutkan bangunan yang ditinggalkan pekerjanya.
    Resume(usize),
    /// Pekerja yang menganggur diberi kerja di bangunan ini.
    Employ(usize),
    /// Memilih bangunan ini, lalu menekan tombol ini.
    Press(usize, String),
    /// Menekan tombol di panel Zaman AI.
    Console(String),
    /// Mengirim unit ini supaya titik itu terlihat.
    Watch(usize, (i32, i32)),
    /// Mengirim pengangkut barang ini ke kota itu.
    Route(usize, usize),
    /// Semua tentara maju sambil menyerang ke titik ini.
    March((i32, i32)),
    /// Semua tentara menyerang bangunan ini.
    Assault(usize),
    /// Serangan siber di titik ini.
    Strike((i32, i32)),
}

/// Lingkaran di peta: x, y, dan jari-jarinya dalam satuan simulasi.
type Place = [i32; 3];

/// Rencana, dan kunci teks penjelasannya kalau itu jalan memutar.
type Advice = (Plan, Option<&'static str>);

const STUCK: Advice = (Plan::Wait("lesson-stuck", None), None);

const fn wait(note: &'static str, at: Option<Place>) -> Advice {
    (Plan::Wait(note, at), None)
}

impl World {
    // Isi awal.

    /// Pelajaran bernomor ini. Nomor yang tidak ada menjadi pertandingan biasa di peta terkecil.
    pub(crate) fn start_lesson(data: &GameData, index: u8) -> Self {
        let lesson = data.lessons.get(usize::from(index));
        let Some((lesson, (size, kind))) = lesson.and_then(|lesson| Some((lesson, lesson.map_of(data)?))) else {
            return Self::start_match(data, 0, 0, 0, 2, [1, data.max_age], &Lineup::GENERIC);
        };
        let mut world = Self::start_match(data, lesson.seed, size, kind, 2, lesson.ages, &Lineup::GENERIC);
        world.lesson = Some(LessonRun::new(index));
        if let Some(home) = world.capital(LEARNER).map(|row| world.buildings.shape_of(row)) {
            for prop in &lesson.props {
                world.furnish(prop, (home.x / TILE, home.y / TILE));
            }
        }
        if lesson.charted {
            let (side, middle) = (i32::from(world.map.size()), world.map.center_cell());
            world.fog.stamp(LEARNER.into(), middle, side, EXPLORED);
            world.buildings.seen.iter_mut().for_each(|seen| *seen |= 1 << LEARNER);
        }
        (0..usize::from(world.player_count())).for_each(|player| world.reveal(player));
        world.enter_step();
        world
    }

    /// Menaruh satu isi awal di tempat kosong terdekat dari letak yang diminta.
    fn furnish(&mut self, prop: &Prop, home: (i32, i32)) {
        let owner = if prop.foe { FOE } else { LEARNER };
        let at = (home.0 + prop.at.0, home.1 + prop.at.1);
        match &prop.what {
            Thing::Building(kind) => {
                let Some(corner) = self.pick_site(*kind, at, |world, corner| {
                    world.is_clear(owner, *kind, corner) && world.has_source(*kind, corner)
                }) else {
                    return;
                };
                let Some(site) = self.place_building(owner, *kind, corner.0, corner.1, true) else { return };
                let hands: Vec<usize> =
                    self.idle_workers(LEARNER).iter().filter_map(|id| self.units.row(*id)).collect();
                let hands = &hands[..hands.len().min(prop.staff.into())];
                self.order_work(LEARNER, hands, site, false);
            }
            Thing::Units(id, count) => {
                let Some(kind) = self.tables.data.unit_index(id) else { return };
                let side = i32::from(self.map.size());
                let place = self.map.cell(at.0.clamp(0, side - 1), at.1.clamp(0, side - 1));
                for _ in 0..*count {
                    let Some(cell) = place.and_then(|cell| self.map.nearest_free(cell)) else { return };
                    // Satu unit per petak: yang sudah terisi dilewati.
                    let cell = self.vacant_near(cell);
                    let (x, y) = self.map.cell_center(cell);
                    let row = self.spawn(kind, owner, x, y).and_then(|unit| self.units.row(unit));
                    if let Some(row) = row.filter(|_| prop.calm) {
                        self.units.stance[row] = Stance::HoldFire;
                    }
                }
            }
        }
    }

    /// Petak kosong terdekat yang belum ditempati unit.
    fn vacant_near(&self, cell: u32) -> u32 {
        let center = self.map.cell_xy(cell);
        let taken = |cell: u32| {
            self.units.rows_out().any(|row| self.map.cell_at(self.units.x[row], self.units.y[row]) == Some(cell))
        };
        let open = self.map.disc(center, 8).filter(|other| self.map.is_free(*other) && !taken(*other));
        open.min_by_key(|other| (Self::gap(self.map.cell_xy(*other), center), *other)).unwrap_or(cell)
    }

    const fn gap(a: (i32, i32), b: (i32, i32)) -> i32 {
        (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
    }

    /// Bangunan bisa berdiri di sini menurut medannya, dan tidak menimpa unit yang sudah ada.
    fn is_clear(&self, owner: u8, kind: BuildingKind, corner: (i32, i32)) -> bool {
        let size = i32::from(self.tables.building(kind).size);
        let covers = |x: i32, y: i32| {
            (corner.0..corner.0 + size).contains(&(x / TILE)) && (corner.1..corner.1 + size).contains(&(y / TILE))
        };
        self.obstacle(owner, kind, corner).is_none()
            && !self.units.rows_out().any(|row| covers(self.units.x[row], self.units.y[row]))
    }

    fn has_source(&self, kind: BuildingKind, corner: (i32, i32)) -> bool {
        let digs = matches!(self.tables.building(kind).source, Source::Deposits(_));
        !digs || self.deposit_for(kind, corner).is_some()
    }

    /// Petak sudut terbaik di sekitar `at`: dekat, tidak menempel ke bangunan lain, dan kaya deposit kalau
    /// bangunannya menggali.
    fn pick_site(
        &self,
        kind: BuildingKind,
        at: (i32, i32),
        allowed: impl Fn(&Self, (i32, i32)) -> bool,
    ) -> Option<(i32, i32)> {
        let def = self.tables.building(kind);
        let size = i32::from(def.size);
        let middle = (at.0 - size / 2, at.1 - size / 2);
        let digs = matches!(def.source, Source::Deposits(_));
        let mut found = Vec::new();
        let mut last = REACH;
        let mut ring = 0;
        while ring <= last {
            for step in 0..(8 * ring).max(1) {
                let corner = on_ring(middle, ring, step);
                if !allowed(self, corner) {
                    continue;
                }
                last = last.min(ring + CHOICES);
                let around = crate::buildings::footprint((corner.0 - 1, corner.1 - 1), def.size + 2);
                let blocked = |(x, y): (i32, i32)| self.map.cell(x, y).is_none_or(|cell| !self.map.is_free(cell));
                let crowded = around.filter(|at| blocked(*at)).count() as i32;
                let rich = if digs { self.riches(kind, corner) } else { 0 };
                found.push((-rich, crowded, Self::gap(corner, middle), corner));
            }
            ring += 1;
        }
        found.into_iter().min().map(|(.., corner)| corner)
    }

    /// Petak deposit yang bisa digali dari sini.
    fn riches(&self, kind: BuildingKind, corner: (i32, i32)) -> i32 {
        let def = self.tables.building(kind);
        let Some(wanted) = self.deposit_for(kind, corner) else { return 0 };
        let cells = self.deposit_cells(corner, def.size);
        cells.filter(|(_, cell)| self.map.deposit_at(*cell).is_some_and(|(deposit, _)| deposit == wanted)).count()
            as i32
    }

    // Jalannya pelajaran.

    fn lesson_steps(&self) -> &[LessonStep] {
        let lesson = self.lesson.as_ref().and_then(|run| self.tables.data.lessons.get(usize::from(run.index)));
        lesson.map_or(&[], |lesson| &lesson.steps)
    }

    /// Nama pelajaran yang sedang berjalan.
    pub(crate) fn lesson_id(&self) -> Option<&str> {
        let run = self.lesson.as_ref()?;
        self.tables.data.lessons.get(usize::from(run.index)).map(|lesson| lesson.id.as_str())
    }

    fn lesson_step(&self) -> Option<&LessonStep> {
        self.lesson.as_ref().and_then(|run| self.lesson_steps().get(usize::from(run.step)))
    }

    /// Ini pelajaran, bukan pertandingan.
    #[must_use]
    pub const fn is_lesson(&self) -> bool {
        self.lesson.is_some()
    }

    /// Sekali tiap tick, setelah semua kejadian tick ini diketahui.
    pub(crate) fn run_lesson(&mut self) {
        let neutral = self.neutral();
        let Some(run) = &mut self.lesson else { return };
        run.count(&self.events, neutral);
        let mut moved = false;
        while let Some(step) = self.lesson_step() {
            let [done, needed] = self.lesson_progress(&step.goal);
            if done < needed {
                break;
            }
            if let Some(run) = &mut self.lesson {
                run.step += 1;
            }
            moved = true;
        }
        if moved || self.tick.is_multiple_of(REFILL_SECONDS * TICKS_PER_SECOND) {
            self.enter_step();
        } else if self.tick.is_multiple_of(TICKS_PER_SECOND) {
            self.mark_spot();
        }
        if self.tick.is_multiple_of(TICKS_PER_SECOND) {
            self.keep_step_open();
        }
    }

    /// Menjaga langkah ini tetap bisa diselesaikan, berapa lama pun pemain berlatih.
    fn keep_step_open(&mut self) {
        match self.lesson_step().map(|step| &step.goal) {
            Some(Goal::Project) => {
                let needed = self.tables.data.ai.project.trust * TRUST_UNIT;
                let state = &mut self.players[usize::from(LEARNER)].future;
                state.trust = state.trust.max(needed);
            }
            Some(Goal::Strikes(_)) if self.wired_foes().next().is_none() => self.furnish_foes(),
            _ => {}
        }
    }

    /// Unit otonom lawan yang masih hidup.
    fn wired_foes(&self) -> impl Iterator<Item = usize> + '_ {
        let alive = self.units.rows_out().filter(|row| self.units.owner[*row] == FOE && self.units.hp[*row] > 0);
        alive.filter(|row| self.is_wired(*row))
    }

    /// Pasukan lawan di isi awal didatangkan lagi, di tempat yang sama.
    fn furnish_foes(&mut self) {
        let lesson = self.lesson.as_ref().and_then(|run| self.tables.data.lessons.get(usize::from(run.index)));
        let units = |prop: &&Prop| prop.foe && matches!(prop.what, Thing::Units(..));
        let props: Vec<Prop> =
            lesson.map(|lesson| lesson.props.iter().filter(units).cloned().collect()).unwrap_or_default();
        let Some(home) = self.capital(LEARNER).map(|row| self.buildings.shape_of(row)) else { return };
        props.iter().for_each(|prop| self.furnish(prop, (home.x / TILE, home.y / TILE)));
    }

    /// Menjamin stok dan pengaruh langkah ini, lalu mencari tempat bangunannya.
    fn enter_step(&mut self) {
        if let Some(stock) = self.lesson_step().map(|step| step.stock) {
            let state = &mut self.players[usize::from(LEARNER)];
            let have = state.stock();
            let short = Cost::from_amounts(std::array::from_fn(|slot| (stock.amounts()[slot] - have[slot]).max(0)));
            state.receive(&short);
        }
        let lesson = self.lesson.as_ref().and_then(|run| self.tables.data.lessons.get(usize::from(run.index)));
        let least = lesson.map_or(0, |lesson| lesson.influence);
        if least > 0 && !self.is_foe(LEARNER, self.neutral()) {
            self.sway_at_least(LEARNER, least);
        }
        self.mark_spot();
    }

    /// Menyimpan tempat yang ditunjuk, supaya lingkarannya tidak berpindah-pindah selama masih boleh dipakai.
    fn mark_spot(&mut self) {
        let wanted = match self.plan().0 {
            Plan::Build(kind) => Some(kind),
            _ => None,
        };
        let old = self.lesson.as_ref().and_then(|run| run.spot);
        let kept = old.filter(|(kind, (x, y))| Some(*kind) == wanted && self.can_place(LEARNER, *kind, *x, *y));
        let spot = kept.or_else(|| {
            let kind = wanted?;
            let home = self.buildings.shape_of(self.capital(LEARNER)?);
            let region = self.crew_region();
            let allowed = |world: &Self, (x, y): (i32, i32)| {
                let near = world.map.cell(x, y).is_some_and(|cell| world.map.region(cell) == region);
                near && world.can_place(LEARNER, kind, x, y)
            };
            self.pick_site(kind, (home.x / TILE, home.y / TILE), allowed).map(|corner| (kind, corner))
        });
        if let Some(run) = &mut self.lesson {
            run.spot = spot;
        }
    }

    /// Daratan tempat pekerjanya berdiri.
    fn crew_region(&self) -> u16 {
        self.learners(|unit| unit.class == UnitClass::Civ).next().map_or(0, |row| self.region_of(row))
    }

    /// Yang sudah tercapai dan yang dibutuhkan.
    fn lesson_progress(&self, goal: &Goal) -> [i32; 2] {
        let Some(run) = &self.lesson else { return [0, 1] };
        let state = &self.players[usize::from(LEARNER)];
        let yes = |done: bool| [i32::from(done), 1];
        let [have, need] = match goal {
            Goal::Built(kind, count) => [self.ready_sites(*kind).count() as i32, *count],
            Goal::Working(count) => {
                let working = self.learners(|unit| unit.class == UnitClass::Civ);
                [working.filter(|row| self.units.task[*row] == Task::Work).count() as i32, *count]
            }
            Goal::Workers(count) => [self.learners(|unit| unit.class == UnitClass::Civ).count() as i32, *count],
            Goal::Age(age) => yes(state.age >= *age),
            Goal::Focused(_) => yes(self.cities(LEARNER).any(|row| self.buildings.focus[row].is_some())),
            Goal::Trading(count) => [self.carriers_out().filter(|row| self.units.traded[*row]).count() as i32, *count],
            Goal::Joined(count) => [run.joined, *count],
            Goal::Trained(class, count) => {
                [self.learners(|unit| unit.class == *class && !unit.unarmed).count() as i32, *count]
            }
            Goal::Felled(count) => [run.felled, *count],
            Goal::Captured(count) => [run.captured, *count],
            Goal::Running(id) => yes(self.runs_program(id) == Some(true)),
            Goal::Autonomy(id) => {
                let level = self.tables.data.ai.autonomy.get(usize::from(state.future.autonomy));
                yes(level.is_some_and(|level| level.id == *id))
            }
            Goal::Strikes(count) => [run.strikes, *count],
            Goal::Project => yes(self.project_of(LEARNER).is_some()),
        };
        [have.min(need), need]
    }

    // Yang dimiliki pemain.

    /// Unit pemain yang belajar dan cocok, di luar yang sudah gugur.
    fn learners<'a>(&'a self, fits: impl Fn(&UnitDef) -> bool + 'a) -> impl Iterator<Item = usize> + 'a {
        self.units.rows().filter(move |row| {
            self.units.owner[*row] == LEARNER
                && self.units.hp[*row] > 0
                && fits(&self.tables.data.units[usize::from(self.units.kind[*row])])
        })
    }

    fn own_sites(&self) -> impl Iterator<Item = usize> + '_ {
        self.buildings.rows().filter(|row| self.buildings.owner[*row] == LEARNER)
    }

    fn ready_sites(&self, kind: BuildingKind) -> impl Iterator<Item = usize> + '_ {
        self.own_sites().filter(move |row| self.buildings.kind[*row] == kind && self.buildings.done[*row])
    }

    fn carriers_out(&self) -> impl Iterator<Item = usize> + '_ {
        self.learners(|unit| unit.trades > 0).filter(|row| self.units.task[*row] == Task::Trade)
    }

    /// Program ini menyala, sedang dinyalakan, atau mati (`None`).
    fn runs_program(&self, id: &str) -> Option<bool> {
        let index = self.tables.data.ai.programs.iter().position(|program| program.id == id)?;
        let running = &self.players[usize::from(LEARNER)].future.programs;
        running.iter().find(|it| usize::from(it.program) == index).map(|it| it.ready <= self.tick)
    }

    // Rencana.

    /// Apa yang perlu dikerjakan sekarang untuk langkah ini.
    fn plan(&self) -> Advice {
        let Some(step) = self.lesson_step() else { return STUCK };
        let state = &self.players[usize::from(LEARNER)];
        if state.defeated {
            return STUCK;
        }
        let is_worker = |unit: &UnitDef| unit.class == UnitClass::Civ;
        match &step.goal {
            Goal::Built(kind, _) => self.plan_building(*kind, None),
            Goal::Working(_) => self.plan_work(),
            Goal::Workers(count) => self.plan_training(is_worker, *count),
            Goal::Trained(class, count) => {
                let class = *class;
                self.plan_training(move |unit| unit.class == class && !unit.unarmed, *count)
            }
            Goal::Age(_) => {
                if self.is_queued(LEARNER, JobKind::AdvanceAge) {
                    return wait("lesson-wait-research", self.capital(LEARNER).map(|city| self.around(city)));
                }
                let Some((city, cost)) = self.capital(LEARNER).zip(self.advance_cost(LEARNER)) else { return STUCK };
                let next = self.tables.data.age(state.age + 1);
                self.when_paid(&cost, Plan::Press(city, format!("age-{}", next.id)))
            }
            Goal::Focused(focus) => {
                let open = state.age >= self.tables.data.rules.focus.age;
                let city = self.cities(LEARNER).filter(|_| open).max_by_key(|row| self.buildings.founded[*row]);
                city.map_or(STUCK, |city| (Plan::Press(city, focus.id().into()), None))
            }
            Goal::Trading(_) => self.plan_route(None),
            Goal::Joined(_) => {
                // Kota yang sudah didatangi karavan didahulukan, supaya ia tidak disuruh berpindah.
                let visited = |row: &usize| self.carriers_out().any(|unit| self.trades_with(unit, *row));
                let points = |row: &usize| self.influence(self.buildings.id(*row), LEARNER).0;
                let home = self.city_center(LEARNER).unwrap_or_default();
                let away = |row: &usize| std::cmp::Reverse((self.buildings.shape_of(*row).distance(home), *row));
                let open = |row: &usize| self.learners(|unit| unit.trades > 0).any(|unit| self.may_trade(unit, *row));
                let town = self.neutral_towns().max_by_key(|row| (visited(row), open(row), points(row), away(row)));
                town.map_or(STUCK, |town| self.plan_route(Some(town)))
            }
            Goal::Felled(_) => self.plan_march(),
            Goal::Captured(_) => self.plan_siege(),
            Goal::Running(id) => self.plan_program(id),
            Goal::Autonomy(id) => {
                if state.future.autonomy_until > self.tick {
                    return wait("lesson-wait-ready", None);
                }
                (Plan::Console(format!("autonomy-{id}")), None)
            }
            Goal::Strikes(_) => self.plan_strike(),
            Goal::Project => self.plan_project(),
        }
    }

    /// Rencana ini, atau menunggu stoknya cukup.
    fn when_paid(&self, cost: &Cost, plan: Plan) -> Advice {
        if self.players[usize::from(LEARNER)].can_pay(cost) { (plan, None) } else { wait("lesson-wait-stock", None) }
    }

    fn plan_building(&self, kind: BuildingKind, note: Option<&'static str>) -> Advice {
        let begun = self.own_sites().find(|row| self.buildings.kind[*row] == kind && !self.buildings.done[*row]);
        if let Some(site) = begun {
            let helped = self.staff(self.buildings.id(site).0) > 0;
            return if helped {
                wait("lesson-wait-build", Some(self.around(site)))
            } else {
                (Plan::Resume(site), note)
            };
        }
        if self.learners(|unit| unit.class == UnitClass::Civ).next().is_none() {
            return self.plan_training(|unit| unit.class == UnitClass::Civ, 1);
        }
        let (plan, waiting) = self.when_paid(&self.building_cost(LEARNER, kind), Plan::Build(kind));
        (plan, waiting.or(note))
    }

    /// Pekerja yang menganggur ke tempat kerja yang masih lowong.
    fn plan_work(&self) -> Advice {
        let room = |row: &usize| i32::from(self.def_of(*row).workers) - self.staff(self.buildings.id(*row).0) as i32;
        let open = self.own_sites().filter(|row| self.buildings.done[*row] && room(row) > 0);
        let site = open.max_by_key(|row| (room(row), std::cmp::Reverse(*row)));
        if self.idle_workers(LEARNER).is_empty() {
            let hands = self.learners(|unit| unit.class == UnitClass::Civ).count() as i32;
            return self.plan_training(|unit| unit.class == UnitClass::Civ, hands + 1);
        }
        site.map_or_else(
            || {
                // Tempat kerjanya hilang: dirikan lagi yang diajarkan di langkah sebelumnya.
                let taught = self.lesson_steps().iter().find_map(|step| match &step.goal {
                    Goal::Built(kind, _) if self.tables.building(*kind).workers > 0 => Some(*kind),
                    _ => None,
                });
                taught.map_or(STUCK, |kind| self.plan_building(kind, None))
            },
            |site| (Plan::Employ(site), None),
        )
    }

    /// Melatih unit yang cocok sampai jumlahnya `count`.
    fn plan_training(&self, fits: impl Fn(&UnitDef) -> bool, count: i32) -> Advice {
        let data = &self.tables.data;
        let suits = |kind: &u8| fits(&data.units[usize::from(*kind)]);
        let jobs = self.own_sites().flat_map(|row| self.building_queues[row].iter());
        let orders: Vec<u8> =
            jobs.filter_map(|job| if let JobKind::Train(kind) = job.what { Some(kind) } else { None }).collect();
        let state = &self.players[usize::from(LEARNER)];
        let space: i32 = orders.iter().map(|kind| self.tables.kinds[usize::from(*kind)].population).sum();
        let alive = self.learners(&fits).count() as i32;
        let coming = orders.iter().filter(|kind| suits(kind)).count() as i32;
        let crowded = |more: i32| space + more > 0 && state.population + space + more > state.population_cap;
        if alive + coming >= count {
            let hall = self.own_sites().find(|row| {
                let mut queue = self.building_queues[*row].iter();
                queue.any(|job| matches!(job.what, JobKind::Train(kind) if suits(&kind)))
            });
            let hall = hall.map(|row| self.around(row));
            return if crowded(0) { self.plan_house() } else { wait("lesson-wait-train", hall) };
        }
        let halls = self.own_sites().filter(|row| self.buildings.done[*row]);
        let hall =
            halls.into_iter().find_map(|row| Some((row, self.trainable_at(LEARNER, row).into_iter().find(suits)?)));
        let Some((hall, kind)) = hall else {
            let schools = BuildingKind::ALL
                .into_iter()
                .filter(|kind| self.is_offered(LEARNER, *kind) && self.opens_at(LEARNER, *kind) <= state.age);
            let school = schools.into_iter().find(|school| self.trainable(LEARNER, *school).iter().any(suits));
            return school.map_or(STUCK, |school| self.plan_building(school, Some("lesson-note-school")));
        };
        if crowded(self.tables.kinds[usize::from(kind)].population) {
            return self.plan_house();
        }
        let price = self.unit_cost_at(LEARNER, self.buildings.kind[hall], kind);
        self.when_paid(&price, Plan::Press(hall, format!("unit-{}", data.units[usize::from(kind)].id)))
    }

    /// Penduduknya penuh. Lewat batas zaman, Rumah tidak lagi menambah tempat.
    fn plan_house(&self) -> Advice {
        let state = &self.players[usize::from(LEARNER)];
        let grows = state.population_cap < self.tables.data.age(state.age).population_cap;
        if grows { self.plan_building(BuildingKind::House, Some("lesson-note-house")) } else { STUCK }
    }

    /// Satu rute dagang, ke kota ini atau ke mana saja.
    fn plan_route(&self, town: Option<usize>) -> Advice {
        let bound = |row: &usize| town.is_none_or(|town| self.trades_with(*row, town));
        if let Some(row) = self.carriers_out().find(bound) {
            let there = town.filter(|_| self.units.traded[row]);
            return there.map_or_else(
                || wait("lesson-wait-travel", Some(self.beside(row))),
                |town| wait("lesson-wait-influence", Some(self.around(town))),
            );
        }
        let Some(unit) = self.learners(|unit| unit.trades > 0).next() else {
            return self.plan_training(|unit| unit.trades > 0, 1);
        };
        // Tanpa Pasar, rutenya tidak punya pangkal.
        if self.ready_sites(BuildingKind::Market).next().is_none() {
            return self.plan_building(BuildingKind::Market, None);
        }
        let to = town.filter(|town| self.may_trade(unit, *town));
        let to = if town.is_none() { self.errand(unit) } else { to };
        // Pangkal yang terlalu dekat dengan semua tujuannya tidak bisa dipakai (`EKO-10`).
        to.map_or_else(
            || self.plan_building(BuildingKind::Market, Some("lesson-note-far")),
            |to| (Plan::Route(unit, to), None),
        )
    }

    /// Pengangkut barang ini bisa berdagang ke kota itu.
    fn may_trade(&self, unit: usize, town: usize) -> bool {
        self.best_route(LEARNER, self.units.kind[unit], self.region_of(unit), Some(town)).is_some()
    }

    fn army(&self) -> Vec<usize> {
        self.soldiers(LEARNER).into_iter().filter_map(|id| self.units.row(id)).collect()
    }

    /// Tentaranya sedang maju atau bertempur.
    fn is_marching(&self, army: &[usize]) -> bool {
        let busy = |row: &usize| {
            matches!(self.units.task[*row], Task::AttackMove | Task::Attack) || self.units.target[*row] != NONE
        };
        army.iter().filter(|row| busy(row)).count() * 2 > army.len()
    }

    /// Menyerang pasukan lawan yang paling dekat dari ibu kota.
    fn plan_march(&self) -> Advice {
        let home = self.city_center(LEARNER).unwrap_or_default();
        let foes = self.units.rows_out().filter(|row| self.units.owner[*row] == FOE && self.units.hp[*row] > 0);
        let armed =
            |row: &usize| self.players[usize::from(FOE)].fighters[usize::from(self.units.kind[*row])].attack[0] > 0;
        let place = |row: usize| (self.units.x[row], self.units.y[row]);
        let nearest = foes.min_by_key(|row| (!armed(row), Self::far(place(*row), home), *row));
        let Some(foe) = nearest else { return STUCK };
        let army = self.army();
        if self.is_marching(&army) {
            wait("lesson-wait-march", Some(self.beside(foe)))
        } else if army.len() < LEAST_ARMY {
            self.plan_army()
        } else {
            (Plan::March(place(foe)), None)
        }
    }

    /// Pasukannya terlalu sedikit: infanteri dulu.
    fn plan_army(&self) -> Advice {
        let (plan, note) = self.plan_training(|unit| unit.class == UnitClass::Inf, LEAST_ARMY as i32);
        (plan, note.or(Some("lesson-note-army")))
    }

    fn far(a: (i32, i32), b: (i32, i32)) -> i32 {
        crate::avoid::length(a.0 - b.0, a.1 - b.1)
    }

    /// Merebut kota lawan yang paling dekat: temboknya habis dulu, lalu infanteri masuk.
    fn plan_siege(&self) -> Advice {
        let home = self.city_center(LEARNER).unwrap_or_default();
        let city = self.cities(FOE).min_by_key(|row| (self.buildings.shape_of(*row).distance(home), *row));
        let Some(city) = city else { return STUCK };
        let army = self.army();
        let foot = |row: &usize| self.tables.kinds[usize::from(self.units.kind[*row])].class == UnitClass::Inf;
        let (shape, at) = (self.buildings.shape_of(city), Some(self.around(city)));
        let fallen = self.buildings.hp[city] <= 0;
        let radius = shape.half + self.tables.data.rules.capture_radius * TILE;
        let near = |row: &usize| Self::far((self.units.x[*row], self.units.y[*row]), (shape.x, shape.y)) <= radius;
        if fallen && army.iter().any(|row| foot(row) && near(row)) {
            wait("lesson-wait-capture", at)
        } else if self.is_marching(&army) {
            wait("lesson-wait-siege", at)
        } else if army.iter().filter(|row| foot(row)).count() < LEAST_ARMY {
            // Dikirim satu per satu, mereka habis ditembaki Balai Kota.
            self.plan_army()
        } else if fallen {
            (Plan::March((shape.x, shape.y)), None)
        } else {
            (Plan::Assault(city), None)
        }
    }

    fn plan_program(&self, id: &str) -> Advice {
        if self.runs_program(id).is_some() {
            return wait("lesson-wait-boot", None);
        }
        let (rules, state) = (&self.tables.data.ai, &self.players[usize::from(LEARNER)]);
        let Some(def) = rules.programs.iter().find(|program| program.id == id) else { return STUCK };
        if self.program_refusal(LEARNER, def).is_none() {
            return self.when_paid(&def.price, Plan::Console(format!("program-{id}")));
        }
        // Tempat atau komputasinya dipakai program lain.
        let other = state.future.programs.first().and_then(|it| rules.programs.get(usize::from(it.program)));
        if let Some(other) = other {
            return (Plan::Console(format!("program-{}", other.id)), Some("lesson-note-program"));
        }
        self.plan_compute()
    }

    /// Komputasinya kurang: Energi untuk Pusat Data yang mati, satu Pusat Data lagi, atau satu kota lagi kalau
    /// batasnya sudah tercapai (`ZAI-1`).
    fn plan_compute(&self) -> Advice {
        if self.ready_sites(BuildingKind::DataCenter).any(|row| self.buildings.dark[row]) {
            return wait("lesson-wait-energy", None);
        }
        let begun = self
            .own_sites()
            .any(|row| self.buildings.kind[row] == BuildingKind::DataCenter && !self.buildings.done[row]);
        if !begun && self.has_enough(LEARNER, BuildingKind::DataCenter) {
            return self.plan_building(BuildingKind::TownCenter, Some("lesson-note-city"));
        }
        self.plan_building(BuildingKind::DataCenter, Some("lesson-note-compute"))
    }

    fn plan_strike(&self) -> Advice {
        let programs = &self.tables.data.ai.programs;
        if self.blow(LEARNER).is_none() {
            let weapon = programs.iter().find(|program| matches!(program.skill, Some(Skill::Strike { .. })));
            return weapon.map_or(STUCK, |program| self.plan_program(&program.id));
        }
        if self.strike_wait(LEARNER) > 0 {
            return wait("lesson-wait-ready", None);
        }
        let home = self.city_center(LEARNER).unwrap_or_default();
        let place = |row: usize| (self.units.x[row], self.units.y[row]);
        let nearest = self
            .wired_foes()
            .map(place)
            .min_by_key(|at| (self.may_strike(LEARNER, *at).is_none(), Self::far(*at, home), *at));
        // Yang baru sebentar lagi datang.
        let Some(at) = nearest else { return wait("lesson-wait-ready", None) };
        if self.may_strike(LEARNER, at).is_some() {
            return (Plan::Strike(at), None);
        }
        // Sasarannya tidak terlihat: kirim yang paling dekat, sebisanya bukan pekerja yang sedang bekerja.
        let eyes = self.learners(|_| true).filter(|row| self.units.is_out(*row));
        let eyes = eyes.min_by_key(|row| (self.units.task[*row] == Task::Work, Self::far(place(*row), at), *row));
        match eyes {
            Some(row) if self.units.task[row] == Task::Move => wait("lesson-wait-walk", Some(self.beside(row))),
            Some(row) => (Plan::Watch(row, at), Some("lesson-note-watch")),
            None => self.plan_training(|unit| unit.class == UnitClass::Civ, 1),
        }
    }

    fn plan_project(&self) -> Advice {
        match self.project_refusal(LEARNER) {
            Some("reason-project-trust") => return wait("lesson-wait-trust", None),
            Some(_) => return self.plan_compute(),
            None => {}
        }
        let host = self.ready_sites(BuildingKind::DataCenter).find(|row| self.hosts_project(LEARNER, *row));
        let cost = self.tables.data.ai.project.cost;
        host.map_or_else(
            || self.plan_compute(),
            |host| self.when_paid(&cost, Plan::Press(host, "action-project".into())),
        )
    }

    // Penunjuk.

    /// Kartu langkah untuk HUD, menurut apa yang sedang dipilih pemain.
    pub(crate) fn lesson_panel(&self, player: u8, selected: &[EntityId]) -> Option<LessonPanel> {
        let run = self.lesson.as_ref().filter(|_| player == LEARNER)?;
        let lesson = self.tables.data.lessons.get(usize::from(run.index))?;
        let lost = self.players[usize::from(LEARNER)].defeated;
        let step = lesson.steps.get(usize::from(run.step));
        let mut panel = LessonPanel {
            id: lesson.id.clone(),
            step: (run.step + 1).min(lesson.steps.len() as u8),
            steps: lesson.steps.len() as u8,
            finished: step.is_none(),
            lost: lost && step.is_some(),
            ..LessonPanel::default()
        };
        let Some(step) = step else { return Some(panel) };
        panel.key = format!("lesson-{}-{}", lesson.id, step.id);
        panel.progress = self.lesson_progress(&step.goal);
        if !lost {
            let (plan, note) = self.plan();
            panel.note = note;
            self.point_out(&plan, selected, &mut panel);
        }
        Some(panel)
    }

    /// Menerjemahkan rencana menjadi apa yang harus dipilih, ditekan, dan diklik.
    fn point_out(&self, plan: &Plan, selected: &[EntityId], panel: &mut LessonPanel) {
        let units: Vec<usize> = selected.iter().filter_map(|id| self.units.row(*id)).collect();
        let own = |row: &usize| self.units.owner[*row] == LEARNER;
        match plan {
            Plan::Wait(note, at) => (panel.note, panel.look) = (Some(*note), *at),
            Plan::Build(kind) => {
                let spot = self.lesson.as_ref().and_then(|run| run.spot).filter(|(marked, _)| marked == kind);
                let half = i32::from(self.tables.building(*kind).size) * TILE / 2;
                let place = spot.map(|(_, (x, y))| [x * TILE + half, y * TILE + half, half]);
                if place.is_none() {
                    panel.note = Some("lesson-wait-place");
                } else if units.iter().any(|row| own(row) && self.is_worker(*row)) {
                    (panel.press, panel.place) = (Some(self.site_key(LEARNER, *kind)), place);
                } else {
                    let near = place.map_or((0, 0), |[x, y, _]| (x, y));
                    panel.pick = self.helper_near(near, false).map(|row| self.beside(row));
                }
            }
            Plan::Resume(site) | Plan::Employ(site) => {
                let idle = matches!(plan, Plan::Employ(_));
                let helps =
                    |row: &usize| own(row) && self.is_worker(*row) && (!idle || self.units.task[*row] == Task::Idle);
                if units.iter().any(helps) {
                    panel.place = Some(self.around(*site));
                } else {
                    let shape = self.buildings.shape_of(*site);
                    panel.pick = self.helper_near((shape.x, shape.y), idle).map(|row| self.beside(row));
                }
            }
            Plan::Press(site, key) => {
                if selected.first() == Some(&self.buildings.id(*site)) {
                    panel.press = Some(key.clone());
                } else {
                    panel.pick = Some(self.around(*site));
                }
            }
            Plan::Console(key) => panel.press = Some(key.clone()),
            Plan::Route(row, to) => {
                if units.contains(row) {
                    panel.place = Some(self.around(*to));
                } else {
                    panel.pick = Some(self.beside(*row));
                }
            }
            Plan::Watch(row, at) => {
                if units.contains(row) {
                    panel.place = Some([at.0, at.1, TILE]);
                } else {
                    panel.pick = Some(self.beside(*row));
                }
            }
            Plan::March(at) => {
                if self.has_army(&units) {
                    panel.press = Some("action-attack-move".into());
                    panel.place = Some([at.0, at.1, 2 * TILE]);
                } else {
                    panel.army = true;
                }
            }
            Plan::Assault(site) => {
                if self.has_army(&units) {
                    panel.place = Some(self.around(*site));
                } else {
                    panel.army = true;
                }
            }
            Plan::Strike(at) => {
                (panel.press, panel.place) = (Some("action-strike".into()), Some([at.0, at.1, TILE]));
            }
        }
    }

    /// Lingkaran di sekeliling satu bangunan.
    fn around(&self, row: usize) -> Place {
        let shape = self.buildings.shape_of(row);
        [shape.x, shape.y, shape.half + TILE / 2]
    }

    /// Lingkaran di sekeliling satu unit.
    fn beside(&self, row: usize) -> Place {
        [self.units.x[row], self.units.y[row], TILE]
    }

    /// Paling sedikit separuh tentaranya terpilih.
    fn has_army(&self, units: &[usize]) -> bool {
        let army = self.army();
        !army.is_empty() && army.iter().filter(|row| units.contains(row)).count() * 2 >= army.len()
    }

    /// Pekerja yang paling pantas dipilih: yang menganggur dulu, lalu yang paling dekat.
    fn helper_near(&self, at: (i32, i32), idle_only: bool) -> Option<usize> {
        let idle = |row: &usize| self.units.task[*row] == Task::Idle;
        let hands = self.learners(|unit| unit.class == UnitClass::Civ).filter(|row| self.units.is_out(*row));
        let hands = hands.filter(|row| !idle_only || idle(row));
        hands.min_by_key(|row| (!idle(row), Self::far((self.units.x[*row], self.units.y[*row]), at), *row))
    }
}

/// Petak ke-`step` di lingkaran persegi berjari-jari `ring` di sekitar `middle`.
const fn on_ring(middle: (i32, i32), ring: i32, step: i32) -> (i32, i32) {
    if ring == 0 {
        return middle;
    }
    let (side, along) = (step / (2 * ring), step % (2 * ring));
    let (dx, dy) = match side {
        0 => (along - ring, -ring),
        1 => (ring, along - ring),
        2 => (ring - along, ring),
        _ => (-ring, ring - along),
    };
    (middle.0 + dx, middle.1 + dy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kala_data::Scenario;

    /// Pelajaran tidak dinilai dengan skor (`PETA-9`), jadi hitung mundurnya tidak boleh muncul.
    #[test]
    fn s8_2_a_lesson_has_no_score_countdown() {
        let data = GameData::shipped();
        let mut world = World::new(&data, &Scenario::Lesson { index: 0 });
        world.tick = world.deadline() - 60 * TICKS_PER_SECOND;
        assert_eq!(world.panel(LEARNER, &[]).time_left, None);
        assert!(world.contest, "tanpa ini test-nya tidak membuktikan apa-apa");
    }
}
