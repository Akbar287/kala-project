//! Peta pengaruh (`BOT-2`): kekuatan lawan yang pernah terlihat, per wilayah. Dari sini bot tahu kota mana
//! yang lemah, pasukan sebesar apa yang cukup, dan kapan lebih baik mundur.
//!
//! Kekuatan dihitung dalam perseratus populasi zaman 1. Unit zaman 10 bernilai sekitar empat kali lipatnya.

use crate::{Bot, gap, within};
use kala_data::{BotSkill, BuildingKind, GameData, TICKS_PER_SECOND, TILE};
use kala_sim::{Duty, EnemyBuilding, OwnUnit, View};
use serde::{Deserialize, Serialize};

/// Sisi satu wilayah, petak.
const CELL: i32 = 8;
const REFRESH_TICKS: u32 = TICKS_PER_SECOND;
/// Yang tidak terlihat lagi dilupakan sekian per seribu tiap detik: tinggal separuh setelah dua menit.
const FORGET: i32 = 6;
/// Penjaga sejauh ini dari satu kota ikut mempertahankannya, petak.
const GUARD: i32 = 16;
/// Bangunan bersenjata sejauh ini dari pusat kota ikut menembak penyerangnya, petak.
const COVER: i32 = 14;
/// Pasukan yang dibawa dibanding penjaganya, dalam persen.
const MARGIN: i32 = 140;
/// Sisa kekuatan dibanding lawan di sekitarnya, dalam persen, sebelum rombongan mundur.
const HOPELESS: i32 = 60;
/// Serangan terkecil, dalam populasi, ditambah sekian tiap zaman.
const LEAST: (i32, i32) = (8, 2);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Influence {
    /// Wilayah per sisi peta.
    side: i32,
    foes: Vec<i32>,
    next: u32,
}

impl Influence {
    fn cell(&self, at: (i32, i32)) -> usize {
        let place = |way: i32| (way / (CELL * TILE)).clamp(0, self.side - 1);
        (place(at.1) * self.side + place(at.0)).cast_unsigned() as usize
    }

    fn center(&self, cell: usize) -> (i32, i32) {
        let cell = cell as i32;
        let middle = |place: i32| (place * CELL + CELL / 2) * TILE;
        (middle(cell % self.side), middle(cell / self.side))
    }

    /// Kekuatan lawan di sekitar satu titik.
    pub fn around(&self, at: (i32, i32), tiles: i32) -> i32 {
        let near = |(cell, foes): (usize, &i32)| within(self.center(cell), at, tiles).then_some(*foes);
        self.foes.iter().enumerate().filter_map(near).sum()
    }
}

/// Nilai satu unit utuh.
fn power(data: &GameData, kind: u8, population: i32) -> i32 {
    population * data.age(data.units[usize::from(kind)].age).power / 10
}

/// Nilai bangunan bersenjata, dalam populasi zaman yang sama.
const fn cover(kind: BuildingKind) -> i32 {
    match kind {
        BuildingKind::TownCenter => 7,
        BuildingKind::Fortress => 9,
        BuildingKind::Tower | BuildingKind::Bunker => 3,
        _ => 0,
    }
}

impl Bot {
    /// Membaca ulang wilayah yang terlihat, dan melupakan sedikit yang tidak terlihat.
    pub(crate) fn sense(&mut self, view: &View<'_>) {
        if !self.level.can(BotSkill::Influence) || view.tick() < self.influence.next {
            return;
        }
        let map = &mut self.influence;
        map.next = view.tick() + REFRESH_TICKS;
        if map.foes.is_empty() {
            map.side = (view.map_size() + CELL - 1) / CELL;
            map.foes = vec![0; (map.side * map.side).cast_unsigned() as usize];
        }
        for cell in 0..map.foes.len() {
            let seen = view.is_visible(map.center(cell));
            map.foes[cell] = if seen { 0 } else { map.foes[cell] * (1000 - FORGET) / 1000 };
        }
        let mut now = std::mem::take(&mut self.sightings);
        now.clear();
        now.resize(map.foes.len(), 0);
        for enemy in self.survey.enemies.iter().filter(|enemy| enemy.armed && !enemy.travel.is_water()) {
            now[map.cell(enemy.at)] += power(view.data(), enemy.kind, enemy.population);
        }
        map.foes.iter_mut().zip(&now).for_each(|(known, now)| *known = (*known).max(*now));
        self.sightings = now;
    }

    /// Kekuatan rombongan ini. Yang terluka dan yang lininya tertinggal dihitung lebih kecil.
    pub(crate) fn might<'a>(view: &View<'_>, units: impl IntoIterator<Item = &'a OwnUnit>) -> i32 {
        let worth = |unit: &OwnUnit| power(view.data(), unit.kind, unit.population) * (50 + unit.health / 2) / 100;
        units.into_iter().map(worth).sum()
    }

    /// Yang diketahui menjaga tempat ini: pasukan dan bangunan bersenjata.
    pub(crate) fn guard_of(&self, view: &View<'_>, at: (i32, i32)) -> i32 {
        let level = view.data().age(view.me().age()).power;
        let armed = self.survey.enemy_buildings.iter().filter(|site| !site.fallen && within(site.center, at, COVER));
        let armed: i32 = armed.map(|site| cover(site.kind)).sum();
        self.influence.around(at, GUARD) + armed * level / 10
    }

    /// Kota lawan yang paling pantas diserang, dan kekuatan penjaganya. Yang jauh sedikit dihindari.
    pub(crate) fn weakest_city(&self, view: &View<'_>, from: (i32, i32)) -> Option<(&EnemyBuilding, i32)> {
        let sites = self.survey.enemy_buildings.iter();
        let sites = sites.filter(|site| site.kind == BuildingKind::TownCenter || self.urgency(site) == 0);
        let sites = sites.map(|site| (site, self.guard_of(view, site.center)));
        let level = view.data().age(view.me().age()).power;
        // Tiap 16 petak perjalanan setara satu populasi penjaga.
        let cost = |site: &EnemyBuilding, guard: i32| {
            i64::from(guard) + gap(site.center, from).isqrt() * i64::from(level) / i64::from(10 * 16 * TILE)
        };
        sites.min_by_key(|(site, guard)| (self.urgency(site), cost(site, *guard), site.center))
    }

    /// Kekuatan yang cukup untuk menyerang penjaga sekuat ini. Bot yang menunggu lama makin berani, dan
    /// lawan yang hampir menang tidak ditunggu.
    pub(crate) fn force_against(&self, view: &View<'_>, guard: i32, waited: u32) -> i32 {
        let (age, (used, _)) = (view.me().age(), view.me().population());
        let numbers = view.data().age(age);
        let (power, room) = (numbers.power, numbers.population_cap);
        let least = (LEAST.0 + LEAST.1 * i32::from(age)) * power / 10;
        // Yang bukan prajurit tidak bisa digeser, jadi pasukan yang lebih besar dari sisanya tidak akan ada.
        let army: i32 = self.soldiers().map(|unit| unit.population).sum();
        let most = (room - (used - army)) * 8 / 10 * power / 10;
        let minutes = (waited / (60 * TICKS_PER_SECOND)).cast_signed();
        let bold = if self.prey.is_some() { 60 } else { 100 - ((minutes - 5).clamp(0, 5) * 10) };
        (guard * MARGIN / 100 * bold / 100).clamp(least, most.max(least))
    }

    /// Rombongan ini sudah pasti kalah di tempatnya sekarang, jadi lebih baik pulang.
    pub(crate) fn is_hopeless(&self, view: &View<'_>, troops: &[OwnUnit]) -> bool {
        if !self.level.can(BotSkill::Retreat) || self.prey.is_some() {
            return false;
        }
        // Yang paling depan sudah bertemu lawan.
        let Some(front) = troops.iter().find(|unit| unit.duty == Duty::Fighting).map(|unit| unit.at) else {
            return false;
        };
        let near = troops.iter().filter(|unit| within(unit.at, front, GUARD));
        Self::might(view, near) * 100 < self.guard_of(view, front) * HOPELESS
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test")]
    use super::*;
    use kala_data::{BotLevel, Command, Lineup, Scenario, UnitClass};
    use kala_sim::World;

    /// Laga zaman 3 dengan `ours` prajurit di kota sendiri dan `theirs` prajurit di kota lawan. Dengan `seen`,
    /// dua pengintai mengamati kota lawan dari luar jarak pandang prajuritnya.
    fn game(ours: i32, theirs: i32, seen: bool) -> (World, Bot, (i32, i32)) {
        let data = GameData::shipped();
        let (nations, crisis, income) = (Lineup::GENERIC, false, Scenario::EVEN);
        let scenario = Scenario::Match {
            seed: 5,
            size: 0,
            kind: 0,
            players: 2,
            ages: [3, 10],
            nations,
            crisis,
            income,
            teams: Scenario::FREE,
        };
        let mut world = World::new(&data, &scenario);
        let homes = [0, 1].map(|player| world.city_center(player).unwrap());
        for (player, count) in [(0, ours), (1, theirs)] {
            soldiers(&mut world, player, count, homes[usize::from(player)]);
        }
        if seen {
            let scout = data.units.iter().position(|unit| unit.id == "scout").unwrap() as u8;
            for side in [-4, 4] {
                world.spawn(scout, 0, homes[1].0 + side * TILE, homes[1].1 + 15 * TILE).unwrap();
            }
            // Kotanya sendiri cukup terlihat sekali, dari sisi lain.
            world.spawn(scout, 0, homes[1].0, homes[1].1 - 9 * TILE).unwrap();
        }
        (0..11).for_each(|_| world.step());
        let hard = data.bot("hard");
        assert!(hard.can(BotSkill::Influence) && hard.can(BotSkill::Retreat));
        let level = BotLevel { first_attack_minute: 0, ..hard.clone() };
        (world, Bot::new(&level, 5, 0), homes[1])
    }

    fn soldiers(world: &mut World, player: u8, count: i32, near: (i32, i32)) -> Vec<kala_data::EntityId> {
        let sword = world.data().unit_in_line(UnitClass::Inf, 3).unwrap();
        let spots = (0..100).map(|index| (near.0 + (index % 10 - 5) * TILE, near.1 + (4 + index / 10) * TILE));
        spots.filter_map(|(x, y)| world.spawn(sword, player, x, y)).take(count as usize).collect()
    }

    fn look(world: &World, bot: &mut Bot) {
        bot.influence.next = 0;
        world.view(0).survey(&mut bot.survey);
        bot.sense(&world.view(0));
    }

    /// Yang belum terlihat tidak pernah masuk ke peta, dan yang tidak terlihat lagi perlahan dilupakan.
    #[test]
    fn bot_1_influence_only_knows_what_was_seen() {
        let (world, mut bot, city) = game(0, 30, false);
        look(&world, &mut bot);
        assert_eq!(bot.influence.foes.iter().sum::<i32>(), 0, "bot tahu pasukan di balik kabut");
        let (world, mut bot, _) = game(0, 30, true);
        look(&world, &mut bot);
        let known = bot.influence.around(city, GUARD);
        assert!(known >= 30 * 100, "30 prajurit di depan mata dihitung {known}");
        // Pengintainya pergi, jadi ingatannya memudar tetapi tidak langsung hilang.
        let (blind, _, _) = game(0, 0, false);
        look(&blind, &mut bot);
        let faded = bot.influence.around(city, GUARD);
        assert!(faded < known && faded * 10 > known * 9, "{known} menjadi {faded}");
    }

    /// Kota yang dijaga kuat tidak diserang dengan pasukan yang sama besarnya dengan yang cukup untuk kota
    /// yang kosong.
    #[test]
    fn bot_2_attacks_the_weak_and_waits_for_the_strong() {
        let marches = |theirs: i32| {
            let (mut world, mut bot, _) = game(24, theirs, true);
            // Lebih lama dari jeda mengulang perintah.
            (0..100).for_each(|_| world.step());
            look(&world, &mut bot);
            bot.attack(&world.view(0)).is_some()
        };
        assert_eq!([0, 40].map(marches), [true, false]);
    }

    /// Rombongan kecil di tengah pasukan besar pulang. Yang masih seimbang tetap bertempur.
    #[test]
    fn bot_2_retreats_from_a_lost_battle() {
        let goes_home = |ours: i32| {
            let (mut world, mut bot, city) = game(0, 40, false);
            let troops = soldiers(&mut world, 0, ours, (city.0, city.1 + 4 * TILE));
            (0..11).for_each(|_| world.step());
            look(&world, &mut bot);
            let army: Vec<OwnUnit> = bot.soldiers().copied().collect();
            bot.war.enlist(&army);
            (0..100).for_each(|_| world.step());
            look(&world, &mut bot);
            let left = troops.iter().filter(|id| world.owner(**id) == Some(0)).count();
            let order = bot.attack(&world.view(0));
            (left > 0, matches!(order, Some(Command::Move { attack: false, .. })))
        };
        assert_eq!(goes_home(12), (true, true));
        assert_eq!(goes_home(60), (true, false));
    }
}
