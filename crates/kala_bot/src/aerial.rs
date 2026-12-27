//! Perencana udara (`BOT-2`, `TMP-3`): melatih pesawat, menghadang penyerang, dan membantu serangan.
//!
//! Pesawat tidak bisa merebut kota, jadi ia menyertai pasukan yang sedang menyerang. Kalau pasukannya
//! masih berkumpul, ia menyerang bangunan lawan yang jauh dari menara.

use crate::military::REPEAT_TICKS;
use crate::{Bot, gap, within};
use kala_data::{BuildingKind, Command, EntityId, UnitClass};
use kala_sim::{Duty, EnemyBuilding, OwnBuilding, OwnUnit, View};
use serde::{Deserialize, Serialize};

/// Pesawat dengan HP di bawah sekian persen pulang untuk diperbaiki, dan berangkat lagi di atas ini.
const DAMAGED: i32 = 45;
const REPAIRED: i32 = 90;
/// Pesawat sedekat ini dengan pangkalan sedang diperbaiki, dalam petak.
const APRON: i32 = 6;
/// Penyerang sejauh ini dari kota atau pangkalan dihadang, dalam petak.
const INTERCEPT: i32 = 24;
/// Bangunan sedekat ini dengan menara lawan dihindari, dalam petak.
const FLAK: i32 = 11;
/// Pesawat sudah sampai kalau sedekat ini dengan tujuannya, dalam petak.
const ARRIVED: i32 = 8;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Sky {
    last_order: u32,
}

impl Bot {
    fn planes(&self) -> impl Iterator<Item = &OwnUnit> {
        self.survey.units.iter().filter(|unit| unit.travel.is_air() && unit.armed)
    }

    fn air_bases(&self) -> impl Iterator<Item = &OwnBuilding> {
        self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::AirBase && site.works())
    }

    /// Populasi pesawat yang masih dikejar. Lawan yang punya banyak pesawat dibalas dengan lebih banyak.
    pub(crate) fn hangars(&self, view: &View<'_>) -> i32 {
        if self.level.air.is_empty() || self.air_bases().next().is_none() {
            return 0;
        }
        let rivals = self.seen[UnitClass::Air as usize] / 100;
        let wanted = Self::by_age(&self.level.air, view);
        let wanted = if wanted > 0 { wanted.max(rivals * 5 / 4) } else { 0 };
        (wanted - self.planes().map(|plane| plane.population).sum::<i32>()).max(0)
    }

    /// Pesawat tempur kalau lawannya terbang, selain itu berselang-seling dengan pembom dan helikopter.
    pub(crate) fn train_plane(&mut self, view: &View<'_>) -> Option<Command> {
        let (population, room) = view.me().population();
        if population >= room || self.hangars(view) == 0 {
            return None;
        }
        let base = self.air_bases().find(|base| base.queue < 2)?.id;
        let defs = &view.data().units;
        let mut kinds = view.trainable(BuildingKind::AirBase);
        kinds.retain(|kind| {
            let def = &defs[usize::from(*kind)];
            def.travel.is_air() && !def.unarmed && self.can_spend(view, &view.unit_cost(*kind))
        });
        let hunts = self.seen[UnitClass::Air as usize] > 0 || self.rng.below(2) == 0;
        let fits = |kind: &&u8| defs[usize::from(**kind)].side != hunts;
        let choices: Vec<u8> = kinds.iter().filter(fits).copied().collect();
        let choices = if choices.is_empty() { kinds } else { choices };
        let pick = self.rng.below((choices.len() as u32).max(1)) as usize;
        choices.get(pick).map(|unit| Command::Train { building: base, unit: *unit })
    }

    /// Memimpin semua pesawat: pulang kalau rusak, menghadang, menyertai pasukan, lalu menyerang sendiri.
    pub(crate) fn fly(&mut self, view: &View<'_>) -> Option<Command> {
        let now = view.tick();
        if now < self.sky.last_order + REPEAT_TICKS {
            return None;
        }
        let first = self.planes().next()?.at;
        let home = self.air_bases().map(|base| base.center).min_by_key(|at| (gap(*at, first), *at));
        let home = home.or_else(|| view.home())?;
        let command = self.send_home(home).or_else(|| self.sortie(view, home))?;
        self.sky.last_order = now;
        Some(command)
    }

    fn send_home(&self, home: (i32, i32)) -> Option<Command> {
        let hurt = self.planes().filter(|plane| plane.health < DAMAGED && !within(plane.at, home, APRON));
        let units: Vec<EntityId> = hurt.map(|plane| plane.id).collect();
        (!units.is_empty()).then_some(Command::Move { units, x: home.0, y: home.1, attack: false, queued: false })
    }

    fn sortie(&self, view: &View<'_>, home: (i32, i32)) -> Option<Command> {
        let fit = |plane: &&OwnUnit| {
            plane.duty != Duty::Fighting
                && plane.health >= if within(plane.at, home, APRON) { REPAIRED } else { DAMAGED }
        };
        let ready: Vec<&OwnUnit> = self.planes().filter(fit).collect();
        let from = ready.first()?.at;
        let send = |goal: (i32, i32)| {
            let late = ready.iter().filter(|plane| !within(plane.at, goal, ARRIVED));
            let units: Vec<EntityId> = late.map(|plane| plane.id).collect();
            (!units.is_empty()).then_some(Command::Move { units, x: goal.0, y: goal.1, attack: true, queued: false })
        };
        let guarded = |at: (i32, i32)| {
            let mut places = view.cities().into_iter().map(|(city, _)| city).chain([home]);
            places.any(|place| within(at, place, INTERCEPT))
        };
        let raiders = self.survey.enemies.iter().filter(|enemy| enemy.armed && guarded(enemy.at));
        if let Some(at) = raiders.map(|enemy| enemy.at).min_by_key(|at| (gap(*at, from), *at)) {
            return send(at);
        }
        if let Some(front) = self.front_line(home) {
            return send(front);
        }
        // Sendirian hanya kalau skuadronnya sudah lengkap.
        let target = self.soft_target(from).filter(|_| self.hangars(view) == 0)?;
        send(target.center).or_else(|| {
            let units = ready.iter().filter(|plane| plane.duty == Duty::Idle).map(|plane| plane.id).collect::<Vec<_>>();
            (!units.is_empty()).then_some(Command::Attack { units, target: target.id, queued: false })
        })
    }

    /// Prajurit yang paling jauh dari rumah di antara yang sedang menyerang.
    fn front_line(&self, home: (i32, i32)) -> Option<(i32, i32)> {
        let troops = self.soldiers().filter(|unit| self.war.marches(unit.id));
        troops.map(|unit| unit.at).max_by_key(|at| (gap(*at, home), *at)).filter(|at| !within(*at, home, INTERCEPT))
    }

    /// Bangunan lawan terdekat yang tidak dijaga menara. Tembok dan kota dilewati.
    fn soft_target(&self, from: (i32, i32)) -> Option<&EnemyBuilding> {
        let sites = &self.survey.enemy_buildings;
        let towers = || sites.iter().filter(|site| site.kind == BuildingKind::Tower);
        let open = |site: &&EnemyBuilding| {
            !matches!(site.kind, BuildingKind::TownCenter | BuildingKind::Wall)
                && !towers().any(|tower| within(tower.center, site.center, FLAK))
        };
        sites.iter().filter(open).min_by_key(|site| (self.urgency(site), gap(site.center, from), site.id))
    }
}
