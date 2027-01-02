#![allow(clippy::unwrap_used)]
//! Bot bermain menurut gaya dan kekuatan bangsanya (`BOT-4`), semuanya dibaca dari data.

use kala_bot::Bot;
use kala_data::{BotLevel, BuildingKind, Code, Command, Cost, Lineup, Scenario, Sources, TILE, UnitClass};
use kala_sim::{Survey, World};

const PLENTY: Cost = Cost { food: 9000, wood: 9000, mineral: 9000, wealth: 9000, knowledge: 9000, energy: 0 };

struct Match {
    world: World,
    bot: Bot,
    log: Vec<Command>,
}

/// Pemain 0 dijalankan bot dengan bangsa uji. Lawannya diam.
fn start(style: &str, bonus: &str, ages: [u8; 2], kind: u8) -> Match {
    let nation = format!(
        r#"(
    code: "ZZZ", kit: "oceania", level: C, styles: [{style}],
    bonuses: [(effect: {bonus})],
    units: [(id: "zzz_guard", class: Inf, ages: (4, 5), rig: "human", parts: [], status: Draft, sources: [])],
    heroes: [(id: "zzz_leader", role: Commander, age: 4, died: Some(1364), status: Draft, sources: [])],
    landmark: (id: "zzz_hall", age: 4, recipe: "hall", status: Draft, sources: []),
    goods: [(id: "zzz_shell", category: Military, age: 2, status: Draft, sources: [])],
    shared_heritage: None,
)"#
    );
    let data = Sources::shipped().with_nation("ZZZ", nation).build().unwrap();
    let nations = Lineup::new(&[Code::new("ZZZ").unwrap()]);
    let world = World::new(
        &data,
        &Scenario::Match {
            seed: 5,
            size: 0,
            kind,
            players: 2,
            ages,
            nations,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    Match { world, bot: Bot::new(data.bot("easy"), 5, 0), log: Vec::new() }
}

const PLAIN: &str = "Gather(resource: Food, percent: 1)";

impl Match {
    fn run(&mut self, minutes: u32) {
        self.run_ticks(minutes * 600);
    }

    fn run_ticks(&mut self, ticks: u32) {
        for _ in 0..ticks {
            if let Some(order) = self.bot.act(&self.world.view(0)) {
                self.log.push(order.command.clone());
                self.world.queue(order);
            }
            self.world.step();
        }
    }

    fn trained(&self, fits: impl Fn(&kala_data::UnitDef) -> bool) -> usize {
        let units = self.log.iter().filter_map(|order| match order {
            Command::Train { unit, .. } => Some(&self.world.data().units[usize::from(*unit)]),
            _ => None,
        });
        units.filter(|unit| fits(unit)).count()
    }

    fn survey(&self) -> Survey {
        let mut survey = Survey::default();
        self.world.view(0).survey(&mut survey);
        survey
    }
}

#[test]
fn bot_4_the_army_follows_the_style_of_the_nation() {
    let riders = |style: &str| {
        let mut game = start(style, PLAIN, [3, 10], 0);
        game.world.grant(0, &PLENTY);
        game.run(9);
        // Bagian tiap kelas di data dihitung dalam populasi, dan satu penunggang memakan dua tempat.
        let place = |class: UnitClass| game.world.data().stats(class).unwrap().population;
        let of = |class: UnitClass| game.trained(|unit| unit.class == class && !unit.unarmed) as i32 * place(class);
        (of(UnitClass::Cav), of(UnitClass::Inf))
    };
    let (cavalry, science) = (riders("Cavalry"), riders("Science"));
    assert!(cavalry.0 > cavalry.1, "bangsa berkuda melatih {} kavaleri dan {} infanteri", cavalry.0, cavalry.1);
    assert!(science.0 < science.1, "yang lain melatih {} kavaleri dan {} infanteri", science.0, science.1);
}

#[test]
fn bot_4_trains_the_units_only_this_nation_has() {
    let mut game = start("Science", PLAIN, [4, 10], 0);
    game.world.grant(0, &PLENTY);
    game.run(6);
    let guards = game.trained(|unit| unit.id.starts_with("zzz_guard"));
    let others = game.trained(|unit| unit.class == UnitClass::Inf && unit.nation.is_none());
    assert!(guards > others, "{guards} unit khas dan {others} infanteri biasa");
}

#[test]
fn bot_4_builds_the_landmark_without_a_gift() {
    // Di kepulauan lawan yang diam tidak kalah sebelum landmarknya sempat berdiri.
    let mut game = start("Science", PLAIN, [3, 10], 1);
    game.run(20);
    let built = game.survey().buildings.iter().any(|site| site.kind == BuildingKind::Landmark);
    assert!(built, "zaman {} tanpa landmark", game.world.player(0).age());
}

/// Tingkat yang ekonominya lebih cepat menunggu lebih banyak pekerja, supaya tidak tertinggal karena landmark.
#[test]
fn bot_4_saves_for_the_landmark_once_its_level_has_enough_workers() {
    let hands_at_the_order = |wanted: i32| {
        let mut game = start("Science", PLAIN, [3, 10], 0);
        // Lawannya diam, jadi tanpa ini laganya selesai sebelum pekerjanya cukup.
        let first_attack_minute = 60;
        let hard = game.world.data().bot("hard").clone();
        let level = BotLevel { landmark_workers: wanted, first_attack_minute, ..hard };
        game.bot = Bot::new(&level, 5, 0);
        (0..25 * 60).find_map(|_| {
            game.run_ticks(10);
            let ordered = |order: &Command| matches!(order, Command::Build { kind: BuildingKind::Landmark, .. });
            game.log.iter().any(ordered).then(|| game.world.player(0).workers())
        })
    };
    let (early, late) = (hands_at_the_order(20).unwrap(), hands_at_the_order(64).unwrap());
    assert!(early < 60 && late >= 62, "pada {early} dan {late} pekerja");
}

/// Bangsa uji dengan kota kedua yang jauh dari kota pertama, di peta yang sudah terbuka seluruhnya.
/// Mengembalikan petak sudut dan titik tengah kota kedua itu.
fn with_second_city(bonus: &str) -> (Match, (i32, i32), (i32, i32)) {
    let mut game = start("Cavalry", bonus, [4, 10], 0);
    let home = game.world.city_center(0).unwrap();
    let side = game.world.view(0).map_size();
    let far = |x: i32, y: i32| (x - home.0 / TILE).abs().max((y - home.1 / TILE).abs());
    // Satelit membuka seluruh peta, jadi yang diuji hanya keputusannya.
    let around = (0..900).map(|index| (home.0 / TILE - 15 + index % 30, home.1 / TILE - 15 + index / 30));
    let mut around = around.filter(|(x, y)| far(*x, *y) > 5);
    let pad = around.find_map(|(x, y)| game.world.place_building(0, BuildingKind::SpaceCenter, x, y, true));
    assert!(pad.is_some());
    (0..1000).for_each(|_| game.world.step());
    let spots = (0..side * side).map(|cell| (cell % side, cell / side));
    let mut spots = spots.filter(|(x, y)| (24..34).contains(&far(*x, *y)));
    let corner = spots.find(|(x, y)| game.world.can_place(0, BuildingKind::TownCenter, *x, *y)).unwrap();
    let city = game.world.place_building(0, BuildingKind::TownCenter, corner.0, corner.1, true).unwrap();
    let middle = game.world.center_of(city).unwrap();
    (game, corner, middle)
}

impl Match {
    fn packs(&self) -> usize {
        self.log.iter().filter(|order| matches!(order, Command::Pack { .. })).count()
    }

    /// Pusat semua kota pemain 0 yang berdiri.
    fn towns(&self) -> Vec<(i32, i32)> {
        let sites = self.survey().buildings.into_iter();
        sites.filter(|site| site.kind == BuildingKind::TownCenter && site.done).map(|site| site.center).collect()
    }
}

/// Kota kedua yang hutannya habis dipindahkan ke tempat yang masih kaya. Kota yang tidak bisa berpindah
/// tetap di tempatnya.
#[test]
fn bot_4_moves_a_spent_city_to_better_land() {
    let play = |bonus: &str| {
        let (mut game, (x, y), old) = with_second_city(bonus);
        let side = game.world.view(0).map_size();
        // Semua yang ada di sekitarnya sudah ditebang dan digali.
        for cell in 0..side * side {
            if (cell % side - x).abs().max((cell / side - y).abs()) < 15 {
                game.world.set_deposit(cell as u32, None, 0);
            }
        }
        game.run(8);
        (game.packs(), game.towns(), old)
    };
    let (packs, towns, old) = play("Rule(MovableCity)");
    assert_eq!(packs, 1, "sekali saja, bukan berpindah-pindah terus");
    assert!(towns.len() >= 2 && !towns.contains(&old), "{old:?} seharusnya kosong: {towns:?}");
    let (packs, towns, old) = play(PLAIN);
    assert!(packs == 0 && towns.contains(&old));
}

/// Kota yang terluka dan kalah jumlah dibawa pergi sebelum direbut, asalkan masih ada kota lain.
#[test]
fn bot_4_carries_a_doomed_city_away() {
    let play = |bonus: &str, raiders: i32, wound: i32| {
        let (mut game, _, city) = with_second_city(bonus);
        let site = |game: &Match| game.survey().buildings.into_iter().find(|site| site.center == city).unwrap();
        while site(&game).health > 100 - wound {
            game.world.hurt_building(site(&game).id, 100);
        }
        let sword = game.world.data().unit_in_line(UnitClass::Inf, 4).unwrap();
        for index in 0..raiders {
            game.world.spawn(sword, 1, city.0 + (index % 8 - 4) * TILE, city.1 + (8 + index / 8) * TILE);
        }
        game.run(2);
        (game.packs(), game.towns().contains(&city))
    };
    assert_eq!(play("Rule(MovableCity)", 24, 40), (1, false));
    assert_eq!(play("Rule(MovableCity)", 24, 0), (0, true), "kota yang masih utuh ikut bertahan");
    assert_eq!(play("Rule(MovableCity)", 1, 40), (0, true), "satu perusuh bukan alasan pindah");
    assert_eq!(play(PLAIN, 24, 40).0, 0);
}

/// Di Kepulauan, bangsa maritim melaut lebih banyak.
#[test]
fn bot_4_maritime_nations_sail_more() {
    let ships = |style: &str| {
        let mut game = start(style, PLAIN, [4, 10], 1);
        game.world.grant(0, &PLENTY);
        game.run(9);
        game.trained(|unit| unit.travel.is_water() && (unit.fishes > 0 || unit.class == UnitClass::Nav))
    };
    let (sailors, scholars) = (ships("Maritime"), ships("Science"));
    assert!(sailors > scholars, "{sailors} kapal lawan {scholars}");
}
