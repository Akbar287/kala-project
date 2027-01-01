//! Perencana militer (`BOT-2`): bertahan, memilih kelas dari matriks §5.3, dan menyerang.

use crate::{Bot, gap, within};
use kala_data::{
    BotLevel, BotSkill, BuildingKind, Command, Cost, EntityId, Formation, GameData, Role, TICKS_PER_SECOND, TILE,
    Travel, UnitClass, sort_by_key,
};
use kala_sim::{Duty, OwnUnit, View};
use serde::{Deserialize, Serialize};

/// Jarak dari Balai Kota yang masih dianggap wilayah yang harus dijaga, di luar radius wilayah.
const WATCH: i32 = 4;
/// Jeda sebelum mengulang perintah yang sama ke pasukan.
pub const REPEAT_TICKS: u32 = 8 * TICKS_PER_SECOND;
/// Setelah mundur, bot mengumpulkan pasukan lagi selama ini.
const REGROUP_TICKS: u32 = 60 * TICKS_PER_SECOND;
/// Infanteri sejauh ini dari kota masih sempat berlindung.
const SHELTER: i32 = 12;
/// Pasukan yang lebih dekat dari ini ke penyerang berjalan saja, tidak lewat terowongan.
const DIG: i32 = 16;
/// Gerobak suplai terbanyak, dan tabib terbanyak.
const SUPPORT: i32 = 2;
/// Jarak mereka di belakang garis depan, dalam petak.
const STANDOFF: i32 = 4;
/// Paling lama menunggu yang tertinggal sebelum menyerbu.
const GATHER_TICKS: u32 = 120 * TICKS_PER_SECOND;

/// Musuh bersenjata yang terlihat di dekat kota.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Threat {
    since: u32,
    answered: u32,
}

/// Menunggu selama ini masih wajar. Setelahnya bot makin berani tiap menit.
const PATIENCE_MINUTES: u32 = 4;

/// Pasukan yang diminta setelah menunggu selama `waited` tick. Tanpa ini, bot yang sumber dayanya
/// habis menunggu pasukan yang tidak akan pernah terkumpul, dan laganya tidak pernah selesai.
fn patient(needed: i32, waited: u32) -> i32 {
    let late = (waited / (60 * TICKS_PER_SECOND)).saturating_sub(PATIENCE_MINUTES).min(7).cast_signed();
    needed * (10 - late) / 10
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct War {
    /// Pasukan yang sedang menyerang dan populasinya saat berangkat. Kosong berarti di rumah.
    troops: Vec<EntityId>,
    strength: i32,
    /// Titik kumpul di depan kota lawan, dan kapan paling lambat menyerbu. Unit cepat menunggu
    /// yang lambat di sana.
    rally: Option<((i32, i32), u32)>,
    last_order: u32,
    not_before: u32,
    /// Serangan yang gagal. Yang berikutnya selalu lebih besar.
    failed: i32,
    last_scout: u32,
}

impl War {
    /// Menit dan zaman paling awal menyerang sudah lewat, dan pasukan sudah pulih dari kegagalan terakhir.
    /// Lawan yang hampir menang (`urgent`) tidak ditunggu, tetapi zaman paling awalnya tetap berlaku (§9).
    pub fn is_time(&self, level: &BotLevel, age: u8, now: u32, urgent: bool) -> bool {
        let early = level.first_attack_minute.cast_unsigned() * 60 * TICKS_PER_SECOND;
        age >= level.first_attack_age && (urgent || now >= self.not_before.max(early))
    }

    /// Lama menunggu sejak perintah terakhir, dalam tick.
    pub fn waited(&self, level: &BotLevel, now: u32) -> u32 {
        let early = level.first_attack_minute.cast_unsigned() * 60 * TICKS_PER_SECOND;
        now.saturating_sub(self.last_order.max(self.not_before).max(early))
    }

    /// Pasukan yang diminta setelah menunggu sejak perintah terakhir.
    pub fn patience(&self, level: &BotLevel, needed: i32, now: u32) -> i32 {
        patient(needed, self.waited(level, now))
    }

    pub const fn may_order(&self, now: u32) -> bool {
        now >= self.last_order + REPEAT_TICKS
    }

    pub const fn ordered(&mut self, now: u32) {
        self.last_order = now;
    }

    /// Serangan ini gagal. Yang berikutnya lebih besar, setelah `rest` tick.
    pub const fn fail(&mut self, now: u32, rest: u32) {
        self.failed += 1;
        self.not_before = now + rest;
    }

    pub fn enlist(&mut self, troops: &[OwnUnit]) {
        self.troops.clear();
        self.troops.extend(troops.iter().map(|unit| unit.id));
    }

    /// Unit ini ikut rombongan yang sedang menyerang.
    pub fn marches(&self, id: EntityId) -> bool {
        self.troops.contains(&id)
    }

    /// Pasukannya sedang di luar.
    pub const fn is_out(&self) -> bool {
        !self.troops.is_empty()
    }

    pub fn disband(&mut self) {
        self.troops.clear();
    }
}

impl Bot {
    /// Mengingat kelas lawan yang terlihat, dan pelan-pelan melupakannya.
    pub(crate) fn remember(&mut self) {
        let mut now = [0; UnitClass::COUNT];
        for enemy in self.survey.enemies.iter().filter(|enemy| enemy.armed) {
            now[enemy.class as usize] += enemy.population * 100;
        }
        for (seen, now) in self.seen.iter_mut().zip(now) {
            *seen = (*seen * 199 / 200).max(now);
        }
        let robots = self.survey.enemies.iter().filter(|enemy| enemy.wired).count() as i32;
        self.robots = (self.robots * 199 / 200).max(robots * 100);
    }

    /// Pasukan darat. Kapal perang dan pesawat diurus perencana laut dan udara.
    pub(crate) fn soldiers(&self) -> impl Iterator<Item = &OwnUnit> {
        self.survey.units.iter().filter(|unit| unit.armed && unit.travel == Travel::Land)
    }

    /// Kelas ini bisa menembak pesawat di zaman sekarang (`TMP-3`).
    fn hits_aircraft(view: &View<'_>, class: UnitClass) -> bool {
        view.data().matrix.versus_unit(view.me().age(), class, UnitClass::Air) > 0
    }

    /// Menghadang penyerang dengan semua pasukan yang ada di rumah, setelah jeda reaksi.
    pub(crate) fn defend(&mut self, view: &View<'_>) -> Option<Command> {
        // Penyerang yang paling dekat dengan salah satu kota sendiri.
        let raiders = self.survey.enemies.iter().filter(|enemy| enemy.armed && !enemy.travel.is_water());
        let base = view.home()?;
        // Kota di pulau lain tidak bisa dibantu dari sini. Pasukan yang ada di sana bertahan sendiri.
        let cities = view.cities().into_iter().filter(|(city, _)| view.is_linked(*city, base));
        let near = cities.flat_map(|(city, radius)| {
            let close = raiders.clone().filter(move |enemy| within(enemy.at, city, radius + WATCH));
            close.map(move |enemy| (enemy.travel.is_air(), gap(enemy.at, city), enemy.at, city, radius + WATCH))
        });
        let Some((airborne, _, at, home, watch)) = near.min() else {
            self.threat = None;
            return self.leave_shelter(view).or_else(|| self.break_camp());
        };
        let now = view.tick();
        let threat = self.threat.get_or_insert(Threat { since: now, answered: 0 });
        let reaction = self.level.reaction_ticks.cast_unsigned();
        if now < threat.since + reaction || (threat.answered > 0 && now < threat.answered + REPEAT_TICKS) {
            return None;
        }
        threat.answered = now;
        // Kota kedua dan seterusnya juga dibantu pasukan dari kota pertama.
        let close = |unit: &&OwnUnit| within(unit.at, home, watch + 10) || within(unit.at, base, watch + 10);
        // Kalau penyerangnya hanya pesawat, yang tidak bisa menembaknya tetap di tempat.
        let useful = |unit: &&OwnUnit| !airborne || Self::hits_aircraft(view, unit.class);
        let guards = self.soldiers().filter(close).filter(useful);
        let guards: Vec<OwnUnit> = guards.filter(|unit| !self.war.troops.contains(&unit.id)).copied().collect();
        let ours: i32 = guards.iter().map(|unit| unit.population).sum();
        let raiders = self.survey.enemies.iter().filter(|enemy| enemy.armed && within(enemy.at, at, 12));
        let theirs: i32 = raiders.map(|enemy| enemy.population).sum();
        // Kalau kalah jumlah, bertahan di bawah tembakan Balai Kota, bukan maju satu per satu.
        let strong = ours * 4 >= theirs * 3;
        let meet = strong || within(at, home, 9);
        if let Some(order) = self.dig(view, at, &guards) {
            return Some(order);
        }
        // Benteng gerobak yang sudah berdiri bertahan sampai pasukannya cukup kuat.
        let fort = !strong && guards.iter().any(|unit| unit.planted);
        let order = if meet && !fort {
            self.leave_shelter(view).or_else(|| self.break_camp())
        } else {
            self.take_shelter(&guards).or_else(|| self.circle(view, home, &guards))
        };
        if order.is_some() || fort {
            return order;
        }
        let useful = |unit: &&OwnUnit| {
            if meet { unit.duty != Duty::Fighting } else { !within(unit.at, home, 6) }
        };
        let units: Vec<EntityId> = guards.iter().filter(useful).map(|unit| unit.id).collect();
        let (x, y) = if meet { at } else { (home.0, home.1 + 4 * TILE) };
        (!units.is_empty()).then_some(Command::Move { units, x, y, attack: meet, queued: false })
    }

    /// Pasukan jalan kaki yang jauh dari penyerang menyusul lewat terowongan (`Tunnels`): masuk dulu, lalu
    /// berangkat ke ujung yang paling dekat dengannya.
    fn dig(&self, view: &View<'_>, at: (i32, i32), guards: &[OwnUnit]) -> Option<Command> {
        let sites = self.survey.buildings.iter().filter(|site| !within(site.center, at, DIG));
        let sites = sites.filter_map(|site| view.tunnel_toward(site.id, at).map(|exit| (site, exit)));
        // Jalan pintas yang tidak banyak menghemat jarak hanya memperlambat.
        let short: Vec<_> = sites.filter(|(site, exit)| gap(*exit, at) * 4 <= gap(site.center, at)).collect();
        if let Some((site, (x, y))) = short.iter().find(|(site, _)| site.load > 0) {
            return Some(Command::Unload { from: vec![site.id], x: *x, y: *y });
        }
        short.into_iter().find_map(|(site, _)| {
            let foot =
                guards.iter().filter(|unit| matches!(unit.class, UnitClass::Inf | UnitClass::Acv | UnitClass::Rng));
            let near = foot.filter(|unit| unit.duty != Duty::Fighting && within(unit.at, site.center, DIG / 2));
            let units: Vec<EntityId> = near.take(site.room.max(0) as usize).map(|unit| unit.id).collect();
            (!units.is_empty()).then_some(Command::Board { units, into: site.id, queued: false })
        })
    }

    /// Kalah jumlah: gerobak di rumah melingkar, lalu pasukan jalan kaki berlindung di tengahnya
    /// (`WagonFort`).
    fn circle(&self, view: &View<'_>, home: (i32, i32), guards: &[OwnUnit]) -> Option<Command> {
        let walls: Vec<&OwnUnit> = guards.iter().filter(|unit| unit.planted).collect();
        if walls.is_empty() {
            let units: Vec<EntityId> =
                guards.iter().filter(|unit| within(unit.at, home, SHELTER)).map(|unit| unit.id).collect();
            let formation = Formation::WagonFort;
            return view.may_circle(&units).then_some(Command::Formation { units, formation });
        }
        let count = walls.len() as i32;
        let x = walls.iter().map(|unit| unit.at.0 / count).sum();
        let y = walls.iter().map(|unit| unit.at.1 / count).sum();
        let foot = guards.iter().filter(|unit| matches!(unit.class, UnitClass::Inf | UnitClass::Acv | UnitClass::Rng));
        let units: Vec<EntityId> = foot.filter(|unit| !within(unit.at, (x, y), 2)).map(|unit| unit.id).collect();
        (!units.is_empty()).then_some(Command::Move { units, x, y, attack: false, queued: false })
    }

    /// Benteng gerobak dibongkar setelah keadaan aman.
    fn break_camp(&self) -> Option<Command> {
        let walls = self.survey.units.iter().filter(|unit| unit.planted);
        let units: Vec<EntityId> = walls.map(|unit| unit.id).collect();
        (!units.is_empty()).then_some(Command::Formation { units, formation: Formation::Line })
    }

    /// Infanteri yang kalah jumlah masuk ke kota terdekat dan memperkuat tembakannya (`TMP-7`).
    fn take_shelter(&self, guards: &[OwnUnit]) -> Option<Command> {
        let open = self.survey.buildings.iter().filter(|site| site.room > 0);
        let (hall, units) = open
            .map(|site| {
                let foot = guards.iter().filter(|unit| matches!(unit.class, UnitClass::Inf | UnitClass::Acv));
                let mut near: Vec<&OwnUnit> = foot.filter(|unit| within(unit.at, site.center, SHELTER)).collect();
                sort_by_key(&mut near, |unit| (gap(unit.at, site.center), unit.id));
                near.truncate(site.room.cast_unsigned() as usize);
                (site.id, near.into_iter().map(|unit| unit.id).collect::<Vec<_>>())
            })
            .max_by_key(|(id, units)| (units.len(), std::cmp::Reverse(*id)))?;
        (!units.is_empty()).then_some(Command::Board { units, into: hall, queued: false })
    }

    /// Semua yang berlindung keluar lagi begitu keadaan aman atau jumlahnya cukup. Yang bekerja di dalam,
    /// misalnya Cendekia di Universitas, tetap di tempatnya.
    fn leave_shelter(&self, view: &View<'_>) -> Option<Command> {
        let sheltering = self.survey.buildings.iter().filter(|site| site.load > 0 && !view.is_staffed(site.id));
        let from: Vec<EntityId> = sheltering.map(|site| site.id).collect();
        (!from.is_empty()).then_some(Command::Unload { from, x: -1, y: -1 })
    }

    /// Kelas yang paling dibutuhkan: pembagian dasar dari data, digeser oleh pasukan lawan yang
    /// terlihat.
    pub(crate) fn next_class(&self, data: &GameData, age: u8, open: &[UnitClass]) -> Option<UnitClass> {
        let enemies: i32 = self.seen.iter().sum();
        let share = |class: UnitClass, base: i32| {
            let edge: i32 = UnitClass::LAND
                .into_iter()
                .chain([UnitClass::Air])
                .map(|enemy| {
                    let (ours, theirs) =
                        (data.matrix.versus_unit(age, class, enemy), data.matrix.versus_unit(age, enemy, class));
                    self.seen[enemy as usize] / 10 * (ours - theirs)
                })
                .sum();
            let shift = if enemies == 0 { 0 } else { (edge * 10 / enemies).clamp(-60, 100) };
            base * (100 + shift)
        };
        let have = |class| self.soldiers().filter(|unit| unit.class == class).map(|unit| unit.population).sum::<i32>();
        // Yang bagiannya paling jauh dari terpenuhi: jumlah sekarang dibagi bagian yang diinginkan.
        let choices = self.level.army.iter().filter(|(class, _)| open.contains(class));
        choices
            .map(|(class, base)| (*class, share(*class, *base).max(1)))
            .min_by_key(|(class, share)| ((have(*class) + 1) * 100_000 / share, *class as u8))
            .map(|(class, _)| class)
    }

    /// Pasukan daratnya sudah sebanyak yang dibolehkan tingkat ini (§9).
    pub(crate) fn is_large_enough(&self, view: &View<'_>) -> bool {
        let drills = |kind| {
            view.data().building(kind).is_some_and(|def| def.trains.iter().any(|class| UnitClass::LAND.contains(class)))
        };
        let schools = self.survey.buildings.iter().filter(|site| site.queue > 0 && drills(site.kind));
        let coming: usize = schools.map(|site| site.queue).sum();
        let army = self.soldiers().map(|unit| unit.population).sum::<i32>() + coming as i32;
        !self.level.army_limit.is_empty() && army >= Self::by_age(&self.level.army_limit, view)
    }

    /// Melatih kelas yang paling dibutuhkan. Kalau belum terbeli, kelas lain hanya dilatih selama tidak
    /// memakai bahan yang sedang kurang itu, supaya gayanya tidak ditentukan harga.
    pub(crate) fn train_soldier(&self, view: &View<'_>) -> Option<Command> {
        let (population, room) = view.me().population();
        if population + self.berths(view) + self.hangars(view) >= room || self.is_large_enough(view) {
            return None;
        }
        let mut options = Vec::new();
        for school in self.survey.buildings.iter().filter(|site| site.works() && site.queue < 2) {
            // Unit khas didahulukan dari unit umum sekelasnya (`BOT-4`).
            let mut kinds = view.trainable(school.kind);
            sort_by_key(&mut kinds, |unit| view.data().units[usize::from(*unit)].nation.is_none());
            for unit in kinds {
                let def = &view.data().units[usize::from(unit)];
                let class = def.class;
                // Pasukan payung jauh lebih mahal, dan bot tidak menerjunkannya.
                let dropped = view.data().building(school.kind).is_some_and(|def| def.drops(class).is_some());
                if class.has_line() && def.travel == Travel::Land && !dropped {
                    options.push((class, school.id, unit, view.unit_cost(unit)));
                }
            }
        }
        let classes = |options: &[(UnitClass, EntityId, u8, Cost)]| -> Vec<UnitClass> {
            options.iter().map(|(class, ..)| *class).collect()
        };
        // Kelas yang bahannya tidak lagi masuk, misalnya setelah hutan habis, tidak pantas ditunggu.
        let (stock, income) = (view.me().stock(), view.me().income());
        let hopeful =
            |cost: &Cost| (0..stock.len()).all(|slot| income[slot] > 0 || stock[slot] >= cost.amounts()[slot]);
        options.retain(|(.., cost)| hopeful(cost));
        let wanted = self.next_class(view.data(), view.me().age(), &classes(&options))?;
        let price = options.iter().find(|(class, ..)| *class == wanted).map(|(.., cost)| *cost)?;
        // Bahan yang masih kurang untuk kelas itu tidak boleh dipakai kelas lain.
        let kept = self.reserve.amounts();
        let short = |slot: usize| stock[slot] < price.amounts()[slot] + kept[slot];
        let harmless = |cost: &Cost| (0..stock.len()).all(|slot| cost.amounts()[slot] == 0 || !short(slot));
        options.retain(|(class, .., cost)| self.can_spend(view, cost) && (*class == wanted || harmless(cost)));
        let class = self.next_class(view.data(), view.me().age(), &classes(&options))?;
        let (_, building, unit, _) = options.into_iter().find(|(option, ..)| *option == class)?;
        Some(Command::Train { building, unit })
    }

    /// Gerobak suplai dan tabib yang menyertai pasukan (`EKO-18`).
    pub(crate) fn train_support(&self, view: &View<'_>) -> Option<Command> {
        let army: i32 = self.soldiers().map(|unit| unit.population).sum();
        let wants = |healers: bool| {
            let have = self.survey.units.iter().filter(|unit| if healers { unit.heal > 0 } else { unit.supply > 0 });
            let have = have.count() as i32;
            // Tabib baru berguna setelah pasukannya cukup besar.
            let per_unit = if healers { 20 } else { 10 };
            have < SUPPORT && army >= per_unit * (have + 1)
        };
        let (wagon, healer) = (wants(false), wants(true) && self.count(BuildingKind::Hospital) > 0);
        if !wagon && !healer {
            return None;
        }
        self.survey.buildings.iter().filter(|site| site.works() && site.queue == 0).find_map(|school| {
            let fits = |unit: &u8| {
                let def = &view.data().units[usize::from(*unit)];
                let heals = def.heal.as_ref().is_some_and(|heal| !heal.machines);
                (wagon && def.supply > 0) || (healer && heals)
            };
            let unit = view.trainable(school.kind).into_iter().rfind(fits)?;
            let affordable = self.can_spend(view, &view.unit_cost(unit));
            affordable.then_some(Command::Train { building: school.id, unit })
        })
    }

    /// Gerobak dan tabib yang tertinggal mengikuti pasukan yang paling depan.
    pub(crate) fn supply(&self, view: &View<'_>) -> Option<Command> {
        let home = view.home()?;
        let troops = self.soldiers().filter(|unit| self.war.troops.contains(&unit.id));
        let front =
            troops.max_by_key(|unit| (gap(unit.at, home), unit.id)).map_or((home.0, home.1 + 5 * TILE), |u| u.at);
        let helpers = self.survey.units.iter().filter(|unit| unit.is_support() && unit.duty == Duty::Idle);
        // Berhenti sedikit di belakang garis depan, di sisi rumah.
        let away = gap(front, home).isqrt().max(1);
        let behind = i64::from(STANDOFF * TILE).min(away);
        let back = |front: i32, home: i32| front + (i64::from(home - front) * behind / away) as i32;
        let (x, y) = (back(front.0, home.0), back(front.1, home.1));
        let helpers = helpers.filter(|unit| view.is_linked(unit.at, front));
        let late: Vec<EntityId> =
            helpers.filter(|unit| !within(unit.at, (x, y), STANDOFF)).map(|unit| unit.id).collect();
        (!late.is_empty()).then_some(Command::Move { units: late, x, y, attack: false, queued: false })
    }

    /// Kelas pertama yang lininya tertinggal zaman, bangunannya, dan unit barunya (`ZMN-2`).
    pub(crate) fn outdated(&self, view: &View<'_>) -> Option<(EntityId, UnitClass, u8)> {
        let schools = self.survey.buildings.iter().filter(|site| site.works() && site.queue < 3);
        schools.into_iter().find_map(|school| {
            let trains = &view.data().building(school.kind)?.trains;
            trains.iter().find_map(|class| view.upgrade_for(*class).map(|kind| (school.id, *class, kind)))
        })
    }

    pub(crate) fn upgrade(&self, view: &View<'_>) -> Option<Command> {
        let (building, class, kind) = self.outdated(view).filter(|_| self.threat.is_none())?;
        let affordable = Self::keeps_wood(view, &view.upgrade_cost(kind));
        affordable.then_some(Command::Upgrade { building, class })
    }

    /// Kota lawan terdekat yang sudah diketahui, atau tempat yang mungkin menjadi titik awalnya.
    fn target(&mut self, view: &View<'_>, from: (i32, i32)) -> Option<(i32, i32)> {
        if self.level.can(BotSkill::Influence)
            && let Some((site, _)) = self.weakest_city(view, from)
        {
            return Some(site.center);
        }
        let sites = self.survey.enemy_buildings.iter();
        let sites = sites.filter(|site| site.kind == BuildingKind::TownCenter || self.urgency(site) == 0);
        let known = sites.min_by_key(|site| (self.urgency(site), gap(site.center, from), site.center));
        known.map(|site| site.center).or_else(|| self.unexplored(view, from))
    }

    fn unexplored(&mut self, view: &View<'_>, from: (i32, i32)) -> Option<(i32, i32)> {
        let guesses: Vec<_> = view.start_guesses().filter(|at| !view.is_explored(*at)).collect();
        if guesses.is_empty() {
            // Semua tempat sudah dilihat: berkeliling secara acak.
            return Some(self.anywhere(view));
        }
        guesses.into_iter().min_by_key(|at| (gap(*at, from), *at))
    }

    /// Populasi yang dibutuhkan sebelum berangkat. Setiap kegagalan membuat serangan berikutnya lebih
    /// besar, dan lawan yang terlihat lemah tidak dibiarkan pulih.
    pub(crate) fn needed(&self, view: &View<'_>) -> i32 {
        let usual = Self::by_age(&self.level.army_to_attack, view);
        let usual = (usual + 8 * self.war.failed).min(view.me().population().1 * 8 / 10);
        // Menunggu pasukan yang lebih besar dari batasnya percuma.
        let limit = if self.level.army_limit.is_empty() { usual } else { Self::by_age(&self.level.army_limit, view) };
        let usual = usual.min(limit);
        // Lawan yang hampir menang tidak menunggu pasukan yang lengkap.
        let usual = if self.prey.is_some() { usual * 6 / 10 } else { usual };
        let known = UnitClass::LAND.into_iter().map(|class| self.seen[class as usize]).sum::<i32>() / 100;
        if self.war.last_order == 0 { usual } else { usual.min(known * 2 + 18) }
    }

    /// Kekuatan yang siap berangkat dan yang dibutuhkan, dalam satuan yang sama. Dengan peta pengaruh, yang
    /// dihitung penjaga sasarannya. Tanpa itu, atau kalau sasarannya belum dikenal, jumlah menurut zaman.
    fn muster(&self, view: &View<'_>, reserve: &[OwnUnit], front: (i32, i32), waited: u32) -> (i32, i32) {
        if self.level.can(BotSkill::Influence)
            && let Some((_, guard)) = self.weakest_city(view, front)
        {
            return (Self::might(view, reserve), self.force_against(view, guard, waited));
        }
        (reserve.iter().map(|unit| unit.population).sum(), patient(self.needed(view), waited))
    }

    /// Mengumpulkan pasukan, menyerang kota lawan bersama-sama, dan mundur kalau terlalu banyak yang
    /// gugur. Bala bantuan ikut setelah jumlahnya cukup, bukan satu per satu.
    pub(crate) fn attack(&mut self, view: &View<'_>) -> Option<Command> {
        if view.is_overseas() {
            return self.invade(view);
        }
        let home = view.home()?;
        let now = view.tick();
        let young = view.me().age() < self.level.first_attack_age;
        if young || now < self.war.not_before || now < self.war.last_order + REPEAT_TICKS {
            return None;
        }
        // Lawan yang menghitung mundur tidak menunggu menit serangan pertama (§8.3).
        let early = self.level.first_attack_minute.cast_unsigned() * 60 * TICKS_PER_SECOND;
        let early = if self.prey.is_some() { 0 } else { early };
        let since = self.war.last_order.max(self.war.not_before).max(early);
        let waited = now.saturating_sub(since);
        let troops: Vec<OwnUnit> = self.soldiers().filter(|unit| self.war.troops.contains(&unit.id)).copied().collect();
        let strength: i32 = troops.iter().map(|unit| unit.population).sum();
        let lost = strength * 3 < self.war.strength;
        if !troops.is_empty() && (lost || self.is_hopeless(view, &troops)) {
            self.war.troops.clear();
            self.war.failed += 1;
            self.war.not_before = now + REGROUP_TICKS;
            let units = troops.iter().map(|unit| unit.id).collect();
            return Some(Command::Move { units, x: home.0, y: home.1 + 5 * TILE, attack: false, queued: false });
        }
        let reserve: Vec<OwnUnit> =
            self.soldiers().filter(|unit| !self.war.troops.contains(&unit.id)).copied().collect();
        let ready: i32 = reserve.iter().map(|unit| unit.population).sum();
        let front = troops.first().map_or(home, |unit| unit.at);
        let (force, needed) = self.muster(view, &reserve, front, waited);
        if troops.is_empty() && (now < early || force < needed || self.threat.is_some()) {
            return None;
        }
        let target = self.target(view, front)?;
        if troops.is_empty() || (force * 2 >= needed && self.threat.is_none()) {
            // Berkumpul dulu 20 petak di depan sasaran.
            let away = (home.0 - target.0, home.1 - target.1);
            let far = i64::from(away.0.abs().max(away.1.abs())).max(1);
            let part = |way: i32| (i64::from(way) * i64::from(20 * TILE) / far) as i32;
            let camp = (target.0 + part(away.0), target.1 + part(away.1));
            if troops.is_empty() {
                self.war.rally = Some((camp, now + GATHER_TICKS));
            }
            self.war.last_order = now;
            self.war.strength = strength + ready;
            self.war.troops = troops.iter().chain(&reserve).map(|unit| unit.id).collect();
            let units = reserve.iter().map(|unit| unit.id).collect();
            let (x, y) = if self.war.rally.is_some() { camp } else { target };
            return Some(Command::Move { units, x, y, attack: true, queued: false });
        }
        if let Some((camp, latest)) = self.war.rally {
            let here = troops.iter().filter(|unit| within(unit.at, camp, 9)).map(|unit| unit.population).sum::<i32>();
            if here * 4 < strength * 3 && now < latest {
                return None;
            }
            self.war.rally = None;
            self.war.last_order = now;
            let units = troops.iter().map(|unit| unit.id).collect();
            return Some(Command::Move { units, x: target.0, y: target.1, attack: true, queued: false });
        }
        let command = self.besiege(target, &troops);
        self.war.last_order = if command.is_some() { now } else { self.war.last_order };
        command
    }

    /// Mengarahkan pasukan yang sudah sampai: ke lawan dulu, lalu kotanya, lalu mendudukinya.
    pub(crate) fn besiege(&self, target: (i32, i32), troops: &[OwnUnit]) -> Option<Command> {
        let mut sites = self.survey.enemy_buildings.iter();
        let city = sites
            .find(|site| site.center == target && (site.kind == BuildingKind::TownCenter || self.urgency(site) == 0));
        let near: Vec<&OwnUnit> = troops.iter().filter(|unit| within(unit.at, target, 12)).collect();
        let ours: i32 = near.iter().map(|unit| unit.population).sum();
        let guards = self.survey.enemies.iter().filter(|enemy| enemy.armed && within(enemy.at, target, 14));
        let theirs: i32 = guards.map(|enemy| enemy.population).sum();
        let ids = |units: &[&OwnUnit]| units.iter().map(|unit| unit.id).collect::<Vec<_>>();
        let march = |units: Vec<EntityId>| {
            (!units.is_empty()).then_some(Command::Move {
                units,
                x: target.0,
                y: target.1,
                attack: true,
                queued: false,
            })
        };
        if let Some(city) = city.filter(|_| !near.is_empty()) {
            if city.fallen {
                // Hanya infanteri yang bisa merebut (`EKO-19`).
                let foot = |units: &mut dyn Iterator<Item = &OwnUnit>| -> Vec<EntityId> {
                    units.filter(|unit| unit.class == UnitClass::Inf).map(|unit| unit.id).collect()
                };
                // Kalau yang di dekatnya tidak ada, infanteri lain dalam rombongan dipanggil.
                let close = foot(&mut near.iter().copied());
                return march(if close.is_empty() { foot(&mut troops.iter()) } else { close });
            }
            // Selama masih ada penjaga, maju sambil menyerang jauh lebih kuat daripada menembaki kota.
            if theirs * 8 <= ours {
                // Yang di dekatnya sudah menyerang, jadi giliran memanggil yang berhenti di kejauhan.
                // Kalau tidak, satu unit bisa menggempur kota sendirian sampai laga berakhir.
                let busy = near.iter().all(|unit| unit.duty == Duty::Fighting);
                let far = troops.iter().filter(|unit| unit.duty == Duty::Idle && !within(unit.at, target, 12));
                let far: Vec<&OwnUnit> = far.filter(|_| busy).collect();
                if !far.is_empty() {
                    return march(ids(&far));
                }
                return Some(Command::Attack { units: ids(&near), target: city.id, queued: false });
            }
        }
        let idle: Vec<&OwnUnit> = troops.iter().filter(|unit| unit.duty == Duty::Idle).collect();
        march(ids(&idle))
    }

    /// Pengintai mengunjungi reruntuhan yang dikenal (`EKO-15`), lalu tempat yang belum dilihat.
    pub(crate) fn scout(&mut self, view: &View<'_>) -> Option<Command> {
        if view.is_overseas() {
            return self.scout_sea(view);
        }
        let scout = self.survey.units.iter().find(|unit| {
            let scouts = unit.class == UnitClass::Sup
                && unit.role.is_none_or(|role| role == Role::Explorer)
                && !unit.armed
                && !unit.is_support()
                && !unit.is_ship();
            let free = !unit.trades && !unit.collects && unit.freight.is_none() && !Self::has_errand(view, unit);
            scouts && free && unit.duty == Duty::Idle
        });
        let (id, at) = scout.map(|unit| (unit.id, unit.at)).filter(|_| view.tick() >= self.war.last_scout + 50)?;
        self.war.last_scout = view.tick();
        let ruins = view.ruins(at).into_iter().min_by_key(|site| (gap(*site, at), *site));
        let (x, y) = ruins.or_else(|| self.unexplored(view, at))?;
        Some(Command::Move { units: vec![id], x, y, attack: false, queued: false })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use kala_data::{Lineup, PlayerCommand, Scenario};
    use kala_sim::World;

    /// Satu unit yang sudah sampai tidak boleh menggempur kota sendirian sementara sisanya diam di kejauhan.
    #[test]
    fn bot_2_calls_the_rest_of_the_army_to_the_siege() {
        let data = GameData::shipped();
        let mut world = World::new(
            &data,
            &Scenario::Match {
                seed: 5,
                size: 0,
                kind: 0,
                players: 2,
                ages: [3, 10],
                nations: Lineup::GENERIC,
                crisis: false,
                income: Scenario::EVEN,
                teams: Scenario::FREE,
            },
        );
        let sword = data.unit_in_line(UnitClass::Inf, 3).unwrap();
        let city = world.city_center(1).unwrap();
        let near = world.spawn(sword, 0, city.0, city.1 + 6 * TILE).unwrap();
        let spots = (0..100).map(|index| (city.0 + (index % 10 - 5) * TILE, city.1 + (16 + index / 10) * TILE));
        let far: Vec<EntityId> = spots.filter_map(|(x, y)| world.spawn(sword, 0, x, y)).take(20).collect();
        assert!(far.len() >= 10);
        // Kabut dibuka sekali per detik.
        (0..11).for_each(|_| world.step());
        let mut bot = Bot::new(data.bot("easy"), 5, 0);
        let mut order = |world: &World| {
            world.view(0).survey(&mut bot.survey);
            bot.survey.enemies.clear();
            let troops: Vec<OwnUnit> = bot.soldiers().copied().collect();
            bot.besiege(city, &troops).unwrap()
        };
        // Yang dekat sudah bertempur, jadi yang jauh dipanggil dulu, lalu kotanya digempur.
        let called = order(&world);
        let all = |units: &[EntityId]| far.iter().all(|id| units.contains(id));
        assert!(matches!(&called, Command::Move { units, .. } if all(units)), "{called:?}");
        world.queue(PlayerCommand { tick: world.tick() + 1, player: 0, seq: 1, command: called });
        (0..5).for_each(|_| world.step());
        let siege = order(&world);
        assert!(matches!(&siege, Command::Attack { units, .. } if units.contains(&near)), "{siege:?}");
    }

    /// Santai tidak menyerang sebelum zaman 3 (§9), sebesar apa pun pasukannya.
    #[test]
    fn bot_2_relaxed_level_stays_home_until_age_3() {
        let data = GameData::shipped();
        let marches = |age: u8| {
            let (nations, crisis, income) = (Lineup::GENERIC, false, Scenario::EVEN);
            let ages = [age, 10];
            let scenario = Scenario::Match {
                seed: 5,
                size: 0,
                kind: 0,
                players: 2,
                ages,
                nations,
                crisis,
                income,
                teams: Scenario::FREE,
            };
            let mut world = World::new(&data, &scenario);
            let home = world.city_center(0).unwrap();
            let sword = data.unit_in_line(UnitClass::Inf, age).unwrap();
            let spots = (0..100).map(|index| (home.0 + (index % 10 - 5) * TILE, home.1 + (6 + index / 10) * TILE));
            for (x, y) in spots {
                world.spawn(sword, 0, x, y);
            }
            // Lebih lama dari jeda mengulang perintah.
            (0..100).for_each(|_| world.step());
            let mut level = data.bot("relaxed").clone();
            level.first_attack_minute = 0;
            let mut bot = Bot::new(&level, 5, 0);
            world.view(0).survey(&mut bot.survey);
            bot.attack(&world.view(0)).is_some()
        };
        assert_eq!([2, 3].map(marches), [false, true]);
    }

    /// Tingkat yang dibatasi pasukannya berhenti melatih di batasnya, walaupun stoknya berlimpah.
    #[test]
    fn s9_a_limited_army_stops_growing() {
        let data = GameData::shipped();
        let (nations, crisis, income) = (Lineup::GENERIC, false, Scenario::EVEN);
        let ages = [3, 3];
        let army = |limit: Vec<i32>| {
            let scenario = Scenario::Match {
                seed: 5,
                size: 0,
                kind: 0,
                players: 2,
                ages,
                nations,
                crisis,
                income,
                teams: Scenario::FREE,
            };
            let mut world = World::new(&data, &scenario);
            let level = BotLevel { army_limit: limit, first_attack_minute: 60, ..data.bot("easy").clone() };
            let mut bot = Bot::new(&level, 5, 0);
            for tick in 0..10 * 60 * TICKS_PER_SECOND {
                if tick % 600 == 0 {
                    world.grant(0, &Cost::from_amounts([2000; 6]));
                }
                if let Some(order) = bot.act(&world.view(0)) {
                    world.queue(order);
                }
                world.step();
            }
            world.view(0).survey(&mut bot.survey);
            bot.soldiers().map(|unit| unit.population).sum::<i32>()
        };
        let (free, small) = (army(Vec::new()), army(vec![12]));
        assert!(free > 24, "tanpa batas hanya {free}");
        assert!((10..=14).contains(&small), "batasnya 12, jadinya {small}");
    }

    /// Santai tidak menyerang sebelum zaman 3 (§9), lewat darat maupun laut, juga kalau lawannya hampir menang.
    #[test]
    fn s9_an_urgent_target_does_not_lift_the_first_attack_age() {
        let data = GameData::shipped();
        let (level, war) = (data.bot("relaxed"), War::default());
        let early = level.first_attack_minute.cast_unsigned() * 60 * TICKS_PER_SECOND;
        assert!(early > 0);
        assert_eq!([2, 3].map(|age| war.is_time(level, age, early, true)), [false, true]);
        assert_eq!([2, 3].map(|age| war.is_time(level, age, early, false)), [false, true]);
        assert_eq!([true, false].map(|urgent| war.is_time(level, 3, early - 1, urgent)), [true, false]);
    }

    #[test]
    fn bot_2_waits_a_while_then_attacks_with_what_it_has() {
        let minutes = |count: u32| count * 60 * TICKS_PER_SECOND;
        assert_eq!(patient(60, 0), 60);
        assert_eq!(patient(60, minutes(4)), 60);
        assert_eq!(patient(60, minutes(6)), 48);
        assert_eq!(patient(60, minutes(9)), 30);
        // Paling sedikit tiga persepuluh, supaya tidak berangkat hampir sendirian.
        assert_eq!(patient(60, minutes(60)), 18);
    }
}
