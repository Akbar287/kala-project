//! Tokoh, kemampuannya, dan landmark (`BGS-7`, `BGS-8`). Bot tidak mengenal bangsanya: ia hanya membaca
//! peran tokoh dari data (`BOT-4`).

use crate::military::REPEAT_TICKS;
use crate::{Bot, gap, within};
use kala_data::{Ability, BuildingKind, Command, Cost, EntityId, Role};
use kala_sim::{Duty, OwnUnit, View};

/// Pasukan minimal sebelum tokoh pertama dipanggil, dalam populasi, dan tambahannya untuk yang kedua.
const FOLLOWERS: i32 = 10;
/// Unit sebanyak ini di sekitar komandan membuat seruannya berguna.
const CROWD: usize = 5;
/// Bangunan di bawah sekian persen HP pantas dipulihkan.
const WORN: i32 = 70;
/// Pekerja minimal sebelum landmark didirikan. Harganya 800 Kekayaan: bot yang membelinya di Zaman 3
/// tertinggal dari yang menunda sampai Zaman 5, dan menang 40% saja melawan dirinya sendiri.
const LANDMARK_HANDS: i32 = 44;

impl Bot {
    fn heroes(&self) -> impl Iterator<Item = &OwnUnit> {
        self.survey.units.iter().filter(|unit| unit.role.is_some())
    }

    /// Landmark yang ditabung bot: zamannya sudah terbuka, belum berdiri, dan ekonominya sudah jalan.
    pub(crate) fn landmark_price(&self, view: &View<'_>) -> Option<Cost> {
        let kind = BuildingKind::Landmark;
        let open = self.threat.is_none() && view.is_offered(kind) && view.opens_at(kind) <= view.me().age();
        (open && view.me().workers() >= LANDMARK_HANDS).then(|| view.building_cost(kind))
    }

    /// Landmark didirikan begitu harganya ada di stok, walaupun naik zaman jadi sedikit tertunda.
    pub(crate) fn wants_landmark(&self, view: &View<'_>) -> bool {
        self.landmark_price(view).is_some_and(|price| self.can_pay(view, &price))
    }

    /// Memanggil tokoh setelah ada pasukan yang bisa dibantunya.
    pub(crate) fn train_hero(&self, view: &View<'_>) -> Option<Command> {
        let army: i32 = self.soldiers().map(|unit| unit.population).sum();
        let have = self.heroes().count() as i32;
        let (population, room) = view.me().population();
        if self.threat.is_some() || population >= room || army < FOLLOWERS * (have + 1) {
            return None;
        }
        let halls = self.survey.buildings.iter().filter(|site| site.works() && site.queue < 2);
        halls.into_iter().find_map(|hall| {
            let mut options = view.trainable(hall.kind).into_iter();
            let unit = options.find(|unit| view.data().units[usize::from(*unit)].is_hero())?;
            self.can_spend(view, &view.unit_cost(unit)).then_some(Command::Train { building: hall.id, unit })
        })
    }

    /// Memakai kemampuan yang sudah siap, hanya saat ada gunanya. Cendekia dikirim ke Universitas.
    pub(crate) fn lead(&mut self, view: &View<'_>) -> Option<Command> {
        let ready: Vec<OwnUnit> = self.heroes().filter(|unit| unit.ready).copied().collect();
        ready.into_iter().find_map(|hero| self.use_ability(view, &hero)).or_else(|| self.study(view))
    }

    fn use_ability(&self, view: &View<'_>, hero: &OwnUnit) -> Option<Command> {
        let ability = view.data().rules.heroes.roles.iter().find(|def| Some(def.role) == hero.role)?.ability;
        let here = Command::Cast { unit: hero.id, x: -1, y: -1 };
        let foes = |tiles: i32| {
            let near = self.survey.enemies.iter().filter(move |enemy| enemy.armed && within(enemy.at, hero.at, tiles));
            near.map(|enemy| enemy.population).sum::<i32>()
        };
        let friends = |tiles: i32| self.soldiers().filter(move |unit| within(unit.at, hero.at, tiles));
        match ability {
            Ability::Rally { tiles, .. } => (friends(tiles).count() >= CROWD && foes(tiles + 6) > 0).then_some(here),
            // Mengintip tempat yang belum dikenal, atau kota lawan sebelum pasukannya sampai.
            Ability::Survey { .. } => {
                let start =
                    view.start_guesses().filter(|at| !view.is_explored(*at)).min_by_key(|at| (gap(*at, hero.at), *at));
                let cities = self.survey.enemy_buildings.iter().filter(|site| site.kind == BuildingKind::TownCenter);
                let city = cities.map(|city| city.center).min_by_key(|at| (gap(*at, hero.at), *at));
                let (x, y) = start.or_else(|| city.filter(|_| self.war.is_out()))?;
                Some(Command::Cast { unit: hero.id, x, y })
            }
            Ability::Insight { seconds } => view.research_left().is_some_and(|left| left >= seconds).then_some(here),
            Ability::Restore { tiles, .. } => {
                let worn = |site: &kala_sim::OwnBuilding| {
                    site.works() && site.health < WORN && within(site.center, hero.at, tiles)
                };
                self.survey.buildings.iter().any(worn).then_some(here)
            }
            // Menghentikan pertempuran yang sedang kalah.
            Ability::Truce { tiles, .. } => {
                let ours: i32 = friends(tiles).map(|unit| unit.population).sum();
                let losing = foes(tiles) > ours * 3 / 2;
                losing.then_some(here)
            }
        }
    }

    /// Cendekia yang menganggur di luar masuk ke Universitas terdekat yang kosong.
    fn study(&self, view: &View<'_>) -> Option<Command> {
        let scholar = self.heroes().find(|unit| unit.role == Some(Role::Scholar) && unit.duty == Duty::Idle)?;
        let schools = self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::University && site.works());
        let open = schools.filter(|site| view.may_study(scholar.id, site.id));
        let into: EntityId = open.min_by_key(|site| (gap(site.center, scholar.at), site.id))?.id;
        // Jalannya mungkin terhalang, jadi perintahnya tidak diulang terus.
        (view.tick() % REPEAT_TICKS < crate::LOOK_EVERY).then(|| Command::Board {
            units: vec![scholar.id],
            into,
            queued: false,
        })
    }
}
