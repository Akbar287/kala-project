//! Perencana laut (`BOT-2`): nelayan, armada, dan penyeberangan ke pulau lain.
//!
//! Penyeberangan berjalan dalam dua langkah: pasukan naik di pantai sendiri, lalu semua kapal berlayar
//! bersama. Pasukan yang sudah turun bertempur seperti di darat, dan rombongan berikutnya menyusul.

use crate::military::REPEAT_TICKS;
use crate::{Bot, gap, within};
use kala_data::{
    BotSkill, BuildingKind, Command, Cost, EntityId, TICKS_PER_SECOND, TILE, Travel, UnitClass, UnitDef, sort_by_key,
};
use kala_sim::{Duty, EnemyBuilding, OwnUnit, View};
use serde::{Deserialize, Serialize};

/// Paling lama menunggu pasukan naik ke kapal.
const BOARDING_TICKS: u32 = 60 * TICKS_PER_SECOND;
/// Paling lama satu pelayaran, lalu kapalnya disuruh merapat lagi.
const VOYAGE_TICKS: u32 = 60 * TICKS_PER_SECOND;
/// Pelayaran yang diulang sebanyak ini tanpa berhasil merapat dibatalkan.
const TRIES: u32 = 4;
/// Setelah satu penyeberangan gagal, bot menunggu selama ini.
const REST_TICKS: u32 = 40 * TICKS_PER_SECOND;
/// Kapal pengangkut terbanyak.
const FERRIES: i32 = 6;
/// Kapal musuh sejauh ini dari kota atau Dermaga dihadang, petak.
const PATROL: i32 = 22;
/// Kapal pengintai menunggu selama ini sebelum tujuan berikutnya.
const SCOUT_TICKS: u32 = 5 * TICKS_PER_SECOND;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Sea {
    crossing: Option<Crossing>,
    not_before: u32,
    fleet_order: u32,
    scout_order: u32,
    /// Satu bit per tempat yang sudah didatangi kapal pengintai.
    visited: u8,
    /// Masih ada pasukan di pulau lain saat terakhir dilihat.
    abroad: bool,
}

/// Satu rombongan yang menyeberang bersama.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Crossing {
    /// Kapal dan pasukan yang belum disuruh naik.
    waiting: Vec<(EntityId, Vec<EntityId>)>,
    ships: Vec<EntityId>,
    /// Tempat populasi yang seharusnya terisi.
    load: i32,
    target: (i32, i32),
    /// Batas waktu langkah sekarang.
    latest: u32,
    /// Berapa kali disuruh berlayar. 0 berarti masih memuat.
    sailed: u32,
}

/// Kekurangan tiap jenis kapal. Negatif berarti lebih dari cukup.
#[derive(Debug, Clone, Copy)]
struct Navy {
    fishers: i32,
    ferries: i32,
    /// Dalam populasi.
    fleet: i32,
}

/// Berapa banyak menurut zaman. Daftar yang lebih pendek memakai isi terakhirnya.
fn at_age(numbers: &[i32], age: u8) -> i32 {
    numbers[usize::from(age - 1).min(numbers.len() - 1)]
}

/// Membagi pasukan ke kapal yang masih punya tempat: tiap kapal menjemput di satu pulau, dari pulau yang
/// pasukannya paling banyak. Kapal yang disuruh ke dua pantai sekaligus hanya menunggu.
///
/// Di satu pulau, setiap kelas dibagi rata ke semua kapalnya, jadi satu kapal yang tenggelam tidak
/// menghabiskan seluruh infanteri, satu-satunya yang bisa merebut kota (`EKO-19`).
fn seat(
    force: Vec<OwnUnit>,
    ferries: &[(EntityId, i32)],
    linked: impl Fn((i32, i32), (i32, i32)) -> bool,
) -> (Vec<(EntityId, Vec<EntityId>)>, i32) {
    let mut islands: Vec<Vec<OwnUnit>> = Vec::new();
    for unit in force {
        match islands.iter_mut().find(|troops| linked(unit.at, troops[0].at)) {
            Some(troops) => troops.push(unit),
            None => islands.push(vec![unit]),
        }
    }
    let size = |troops: &[OwnUnit]| troops.iter().map(|unit| unit.population.max(1)).sum::<i32>();
    sort_by_key(&mut islands, |troops| (-size(troops), troops[0].id));
    let mut free = ferries;
    let mut seated = Vec::with_capacity(ferries.len());
    let mut load = 0;
    for troops in islands {
        let mut room = 0;
        let enough = free.iter().take_while(|(_, seats)| {
            let short = room < size(&troops);
            room += seats;
            short
        });
        let (ships, rest) = free.split_at(enough.count());
        free = rest;
        let mut rank = [0; UnitClass::COUNT];
        let total: [i64; UnitClass::COUNT] =
            std::array::from_fn(|class| troops.iter().filter(|unit| unit.class as usize == class).count() as i64);
        let mut order: Vec<(i64, OwnUnit)> = Vec::with_capacity(troops.len());
        for unit in troops {
            let class = unit.class as usize;
            order.push((rank[class] * 1000 / total[class].max(1), unit));
            rank[class] += 1;
        }
        sort_by_key(&mut order, |(turn, unit)| (*turn, unit.id));
        let mut slots: Vec<(EntityId, i32, Vec<EntityId>)> =
            ships.iter().map(|(ship, seats)| (*ship, *seats, Vec::new())).collect();
        for (_, unit) in order {
            let size = unit.population.max(1);
            let Some(slot) = slots.iter_mut().filter(|slot| slot.1 >= size).max_by_key(|slot| slot.1) else { continue };
            slot.1 -= size;
            slot.2.push(unit.id);
            load += size;
        }
        seated.extend(slots.into_iter().filter(|slot| !slot.2.is_empty()).map(|(ship, _, units)| (ship, units)));
    }
    (seated, load)
}

impl Bot {
    /// Dermaga berikutnya, kalau pekerjanya sudah cukup.
    pub(crate) fn wants_dock(&self, view: &View<'_>) -> bool {
        let next = self.level.sea.docks.get(self.count(BuildingKind::Dock));
        view.is_overseas() && next.is_some_and(|hands| view.me().workers() >= *hands)
    }

    fn ships(&self) -> impl Iterator<Item = &OwnUnit> {
        self.survey.units.iter().filter(|unit| unit.is_ship())
    }

    /// Kapal yang dimiliki dan yang dikejar sekarang.
    fn navy(&self, view: &View<'_>) -> Navy {
        let age = view.me().age();
        let count = |fits: fn(&&OwnUnit) -> bool| self.ships().filter(fits).count() as i32;
        let army = self.landing_force(view).iter().map(|unit| unit.population).sum::<i32>();
        let seats = view.data().units.iter().filter(|def| def.is_ferry());
        let seats = seats.filter_map(|def| def.hold.as_ref()).map(|hold| i32::from(hold.capacity)).max().unwrap_or(1);
        let rivals = self.seen[UnitClass::Nav as usize] / 100;
        Navy {
            fishers: at_age(&self.level.sea.fishers, age) - count(|ship| ship.fishes),
            // Kapal pengangkut dibeli setelah pasukannya mulai terkumpul.
            ferries: ((army + seats / 2) / seats).min(FERRIES) - count(|ship| ship.is_ferry()),
            fleet: at_age(&self.level.sea.fleet, age).max(rivals * 5 / 4)
                - self.ships().filter(|ship| ship.armed).map(|ship| ship.population).sum::<i32>(),
        }
    }

    /// Tempat populasi yang tidak boleh diisi prajurit, supaya kapal yang tenggelam bisa diganti.
    pub(crate) fn berths(&self, view: &View<'_>) -> i32 {
        let ferries = self.ships().filter(|ship| ship.is_ferry()).count() as i32;
        let fleet = self.navy(view).fleet.max(0);
        if view.is_overseas() { FERRIES - ferries.min(FERRIES) + fleet } else { 0 }
    }

    /// Kayu yang ditahan untuk kapal pengangkut berikutnya.
    pub(crate) fn ferry_price(&self, view: &View<'_>) -> Cost {
        let ferry = view.data().units.iter().position(UnitDef::is_ferry);
        let ferry = ferry.filter(|_| view.is_overseas() && self.count(BuildingKind::Dock) > 0);
        let ferry = ferry.filter(|_| self.navy(view).ferries > 0);
        ferry.map_or_else(Cost::default, |kind| view.unit_cost(kind as u8))
    }

    /// Nelayan dulu, lalu pengintai, pengangkut, dan kapal perang.
    pub(crate) fn train_ship(&self, view: &View<'_>) -> Option<Command> {
        let (population, room) = view.me().population();
        if !view.is_overseas() || population >= room {
            return None;
        }
        let docks = self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::Dock && site.works());
        let navy = self.navy(view);
        let hungry = self.ships().any(|ship| ship.fishes && ship.duty == Duty::Idle);
        let scouts = self.ships().any(|ship| ship.is_scout());
        let lost = !scouts && self.overseas_target(view).is_none();
        for dock in docks.filter(|dock| dock.queue < 2) {
            let kinds = view.trainable_at(dock.id);
            let find = |fits: fn(&UnitDef) -> bool| {
                kinds.iter().copied().rfind(|kind| fits(&view.data().units[usize::from(*kind)]))
            };
            // Nelayan menghasilkan pangan, jadi ia dibeli seperti pekerja.
            if navy.fishers > 0
                && !hungry
                && let Some(unit) = find(|def| def.fishes > 0).filter(|kind| self.can_pay(view, &view.unit_cost(*kind)))
            {
                return Some(Command::Train { building: dock.id, unit });
            }
            let ferry = find(UnitDef::is_ferry).filter(|_| navy.ferries > 0);
            if let Some(unit) = ferry.filter(|kind| self.can_pay(view, &view.unit_cost(*kind))) {
                return Some(Command::Train { building: dock.id, unit });
            }
            let scout =
                find(|def| def.class == UnitClass::Sup && def.fishes == 0 && def.trades == 0 && def.hold.is_none());
            let warship = find(|def| def.class == UnitClass::Nav && !def.side);
            let choices = [scout.filter(|_| lost), warship.filter(|_| navy.fleet > 0)];
            let affordable = |kind: &u8| self.can_spend(view, &view.unit_cost(*kind));
            if let Some(unit) = choices.into_iter().find_map(|kind| kind.filter(affordable)) {
                return Some(Command::Train { building: dock.id, unit });
            }
            if ferry.is_some() {
                // Kayunya mungkin tidak akan datang lagi: hutan di pulau bisa habis.
                return self.trade(view);
            }
        }
        None
    }

    /// Kota lawan terdekat yang diketahui, atau bangunan lain kalau kotanya belum terlihat.
    fn overseas_target(&self, view: &View<'_>) -> Option<&EnemyBuilding> {
        let home = view.home()?;
        if self.level.can(BotSkill::Influence)
            && let Some((city, _)) = self.weakest_city(view, home)
        {
            return Some(city);
        }
        let sites = self.survey.enemy_buildings.iter();
        let sites = sites.map(|site| (self.urgency(site), site));
        let first = sites.min_by_key(|(urgency, site)| {
            (*urgency, site.kind != BuildingKind::TownCenter, gap(site.center, home), site.id)
        });
        first.map(|(_, site)| site)
    }

    /// Prajurit dan gerobak yang bisa ikut menyeberang: yang ada di rumah, dan yang pulaunya sudah aman.
    fn landing_force(&self, view: &View<'_>) -> Vec<OwnUnit> {
        let walkers = self.survey.units.iter().filter(|unit| unit.travel == Travel::Land);
        let walkers = walkers.filter(|unit| unit.armed || unit.is_support());
        walkers.filter(|unit| self.front(view, unit.at).is_none()).copied().collect()
    }

    /// Bangunan lawan yang bisa dicapai dengan berjalan dari sini. Kota didahulukan.
    fn front(&self, view: &View<'_>, from: (i32, i32)) -> Option<&EnemyBuilding> {
        let sites = self.survey.enemy_buildings.iter().filter(|site| view.is_linked(site.center, from));
        sites.min_by_key(|site| {
            (self.urgency(site), site.kind != BuildingKind::TownCenter, gap(site.center, from), site.id)
        })
    }

    /// Kapal pengintai mengunjungi semua tempat yang mungkin menjadi pulau lawan, lalu berkeliling.
    pub(crate) fn scout_sea(&mut self, view: &View<'_>) -> Option<Command> {
        let scout = self.ships().find(|ship| {
            let scouts = ship.is_scout();
            scouts && ship.duty == Duty::Idle
        });
        let (id, at) = scout.map(|ship| (ship.id, ship.at))?;
        if view.tick() < self.sea.scout_order + SCOUT_TICKS {
            return None;
        }
        self.sea.scout_order = view.tick();
        let home = view.home()?;
        let guesses = view.start_guesses().enumerate();
        let left = guesses.filter(|(index, place)| self.sea.visited & (1 << index) == 0 && !within(*place, home, 20));
        let (x, y) = match left.min_by_key(|(index, place)| (gap(*place, at), *index)) {
            Some((index, place)) => {
                self.sea.visited |= 1 << index;
                place
            }
            None => self.anywhere(view),
        };
        Some(Command::Move { units: vec![id], x, y, attack: false, queued: false })
    }

    /// Armada menghadang kapal lawan di dekat rumah, mengawal penyeberangan, atau berjaga di Dermaga.
    pub(crate) fn sail_fleet(&mut self, view: &View<'_>) -> Option<Command> {
        let now = view.tick();
        if !view.is_overseas() || now < self.sea.fleet_order + REPEAT_TICKS {
            return None;
        }
        let fleet: Vec<&OwnUnit> = self.ships().filter(|ship| ship.armed).collect();
        let first = fleet.first()?;
        let ports = self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::Dock);
        let mut guarded: Vec<(i32, i32)> = ports.map(|port| port.center).collect();
        guarded.extend(view.home());
        let raiders = self.survey.enemies.iter().filter(|enemy| enemy.travel.is_water());
        let raiders = raiders.filter(|enemy| guarded.iter().any(|port| within(enemy.at, *port, PATROL)));
        let raider = raiders.map(|enemy| enemy.at).min_by_key(|at| (gap(*at, first.at), *at));
        let landing = self.sea.crossing.as_ref().map(|crossing| crossing.target);
        let landing =
            landing.or_else(|| self.overseas_target(view).filter(|_| self.sea.abroad).map(|site| site.center));
        let goal = raider.or(landing).or_else(|| guarded.first().copied())?;
        let idle = fleet.iter().filter(|ship| ship.duty == Duty::Idle && !within(ship.at, goal, 14));
        let units: Vec<EntityId> = idle.map(|ship| ship.id).collect();
        if units.is_empty() {
            return None;
        }
        self.sea.fleet_order = now;
        Some(Command::Move { units, x: goal.0, y: goal.1, attack: true, queued: false })
    }

    /// Perang di peta kepulauan: memimpin pasukan yang sudah mendarat, lalu mengirim rombongan baru.
    pub(crate) fn invade(&mut self, view: &View<'_>) -> Option<Command> {
        self.press_on(view).or_else(|| match self.sea.crossing.take() {
            Some(crossing) => self.cross(view, crossing),
            None => self.plan_crossing(view),
        })
    }

    /// Pasukan yang berada satu pulau dengan bangunan lawan menyerangnya.
    fn press_on(&mut self, view: &View<'_>) -> Option<Command> {
        let now = view.tick();
        let soldiers = self.soldiers();
        let (at, target) = soldiers.filter_map(|unit| Some((unit.at, *self.front(view, unit.at)?))).next().unzip();
        let Some((at, target)) = at.zip(target) else {
            // Yang mendarat sudah habis, atau pulaunya sudah bersih.
            if std::mem::take(&mut self.sea.abroad) {
                self.war.fail(now, 0);
            }
            self.war.disband();
            return None;
        };
        let troops: Vec<OwnUnit> = self.soldiers().filter(|unit| view.is_linked(unit.at, at)).copied().collect();
        let abroad = !view.home().is_some_and(|home| view.is_linked(home, at));
        let landed = !std::mem::replace(&mut self.sea.abroad, abroad) && abroad;
        self.war.enlist(&troops);
        if !landed && !self.war.may_order(now) {
            return None;
        }
        let (x, y) = target.center;
        let late = troops.iter().filter(|unit| unit.duty == Duty::Idle && !within(unit.at, target.center, 12));
        let late: Vec<EntityId> = late.map(|unit| unit.id).collect();
        let command = if !late.is_empty() {
            Some(Command::Move { units: late, x, y, attack: true, queued: false })
        } else if target.kind == BuildingKind::TownCenter {
            self.besiege(target.center, &troops)
        } else {
            let idle: Vec<EntityId> =
                troops.iter().filter(|unit| unit.duty == Duty::Idle).map(|unit| unit.id).collect();
            (!idle.is_empty()).then_some(Command::Attack { units: idle, target: target.id, queued: false })
        };
        if command.is_some() {
            self.war.ordered(now);
        }
        command
    }

    /// Membagi pasukan ke kapal yang kosong, kalau jumlahnya cukup.
    fn plan_crossing(&mut self, view: &View<'_>) -> Option<Command> {
        let now = view.tick();
        if now < self.sea.not_before
            || self.threat.is_some()
            || !self.war.is_time(&self.level, view.me().age(), now, self.prey.is_some())
        {
            return None;
        }
        let target = self.overseas_target(view)?.center;
        let force = self.landing_force(view);
        let ready: i32 = force.iter().filter(|unit| unit.armed).map(|unit| unit.population).sum();
        // Rombongan susulan boleh lebih kecil, supaya yang sudah mendarat tidak kehabisan tenaga.
        let share = if self.sea.abroad { 2 } else { 1 };
        let needed = if self.level.can(BotSkill::Influence) {
            // Kekuatan penjaganya diubah menjadi populasi pasukan yang ada sekarang.
            let might = Self::might(view, force.iter().filter(|unit| unit.armed)).max(1);
            let against = self.force_against(view, self.guard_of(view, target), self.war.waited(&self.level, now));
            (i64::from(against) * i64::from(ready) / i64::from(might)) as i32 / share
        } else {
            self.war.patience(&self.level, self.needed(view), now) / share
        };
        let mut ferries: Vec<(EntityId, i32)> =
            self.ships().filter(|ship| ship.is_ferry()).map(|ship| (ship.id, ship.capacity - ship.load)).collect();
        ferries.retain(|(_, room)| *room > 0);
        let room: i32 = ferries.iter().map(|(_, room)| room).sum();
        // Kalau semua kapalnya sudah ada, menunggu pasukan yang lebih besar dari muatannya percuma.
        let needed = if self.navy(view).ferries > 0 { needed } else { needed.min(room) };
        if ready < needed.max(1) || room < needed.min(ready) {
            return None;
        }
        let (waiting, load) = seat(force, &ferries, |a, b| view.is_linked(a, b));
        let ships = waiting.iter().map(|(ship, _)| *ship).collect();
        let crossing = Crossing { waiting, ships, load, target, latest: now + BOARDING_TICKS, sailed: 0 };
        self.war.ordered(now);
        self.cross(view, crossing)
    }

    /// Satu langkah penyeberangan. Yang belum selesai disimpan lagi.
    fn cross(&mut self, view: &View<'_>, mut crossing: Crossing) -> Option<Command> {
        let now = view.tick();
        if let Some((ship, units)) = crossing.waiting.pop() {
            self.sea.crossing = Some(crossing);
            return Some(Command::Board { units, into: ship, queued: false });
        }
        let ships: Vec<&OwnUnit> = self.ships().filter(|ship| crossing.ships.contains(&ship.id)).collect();
        let load: i32 = ships.iter().map(|ship| ship.load).sum();
        let late = now >= crossing.latest;
        if crossing.sailed == 0 {
            if load < crossing.load && !late {
                self.sea.crossing = Some(crossing);
                return None;
            }
        } else if !late {
            // Sudah turun semua, atau semuanya tenggelam.
            self.sea.crossing = (load > 0).then_some(crossing);
            return None;
        }
        if load == 0 || crossing.sailed >= TRIES {
            self.sea.not_before = now + REST_TICKS;
            return None;
        }
        let units = ships.iter().filter(|ship| ship.load > 0).map(|ship| ship.id).collect();
        crossing.sailed += 1;
        crossing.latest = now + VOYAGE_TICKS;
        let (x, y) = crossing.target;
        self.sea.crossing = Some(crossing);
        Some(Command::Move { units, x, y, attack: false, queued: false })
    }

    /// Satu titik acak di peta.
    pub(crate) fn anywhere(&mut self, view: &View<'_>) -> (i32, i32) {
        let side = view.map_size().cast_unsigned();
        let mut pick = || (self.rng.below(side - 8) + 4).cast_signed() * TILE;
        (pick(), pick())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use kala_data::{GameData, Lineup, Scenario};
    use kala_sim::World;

    /// Setelah merebut pulau lain, pasukannya tersebar. Tiap kapal menjemput di satu pulau saja.
    #[test]
    fn bot_2_each_ferry_picks_up_on_one_island() {
        let data = GameData::shipped();
        let nations = Lineup::GENERIC;
        let mut world = World::new(
            &data,
            &Scenario::Match {
                seed: 3,
                size: 1,
                kind: 1,
                players: 3,
                ages: [5, 10],
                nations,
                crisis: false,
                income: Scenario::EVEN,
                teams: Scenario::FREE,
            },
        );
        let sword = data.unit_in_line(UnitClass::Inf, 5).unwrap();
        for (player, count) in [(0, 12), (1, 9)] {
            let city = world.city_center(player).unwrap();
            let spots = (0..100).map(|index| (city.0 + (index % 10 - 5) * TILE, city.1 + (6 + index / 10) * TILE));
            let landed = spots.filter_map(|(x, y)| world.spawn(sword, 0, x, y)).take(count).count();
            assert_eq!(landed, count);
        }
        (0..11).for_each(|_| world.step());
        let view = world.view(0);
        let mut survey = kala_sim::Survey::default();
        view.survey(&mut survey);
        let force: Vec<OwnUnit> = survey.units.iter().filter(|unit| unit.kind == sword).copied().collect();
        let size = force.iter().map(|unit| unit.population).sum::<i32>();
        let ferries = [10, 10, 10, 10].map(|seats| seats * force[0].population);
        let ferries: Vec<_> =
            ferries.iter().enumerate().map(|(index, seats)| (EntityId(900 + index as u32), *seats)).collect();
        let at = |id: &EntityId| force.iter().find(|unit| unit.id == *id).unwrap().at;
        let (seated, load) = seat(force.clone(), &ferries, |a, b| view.is_linked(a, b));
        assert_eq!((seated.len(), load), (3, size));
        for (ship, units) in &seated {
            assert!(
                units.iter().all(|unit| view.is_linked(at(unit), at(&units[0]))),
                "{ship:?} menjemput di dua pulau"
            );
        }
        // Kalau kapalnya kurang, pulau dengan pasukan terbanyak didahulukan.
        let (seated, load) = seat(force.clone(), &ferries[..1], |a, b| view.is_linked(a, b));
        assert_eq!((seated.len(), load), (1, 10 * force[0].population));
        assert!(view.is_linked(at(&seated[0].1[0]), world.city_center(0).unwrap()));
    }
}
