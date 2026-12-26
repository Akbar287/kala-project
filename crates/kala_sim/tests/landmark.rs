#![allow(clippy::unwrap_used, reason = "test")]
//! Landmark (`BGS-7`, `EKO-20`) dan objek khas (`BGS-9`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Resource, TILE};

const CLUBMAN: u8 = 4;
const HALL: BuildingKind = BuildingKind::Landmark;

/// Ladang berisi lima pekerja, dan pendapatannya per menit.
fn harvest(game: &mut Game) -> i32 {
    game.run(3);
    game.income(0, Resource::Food)
}

fn farm(game: &mut Game) {
    let farm = game.place(0, BuildingKind::Farm, 26, 22);
    let crew = game.workers(0, 5, 26, 26);
    game.work(0, &crew, farm);
    game.run(5);
}

/// Merebut kota ini dengan infanteri pemain `by`.
fn seize(game: &mut Game, city: EntityId, by: u8) {
    let spot = game.world.center_of(city).unwrap();
    for index in 0..4 {
        game.unit(CLUBMAN, by, spot.0 / TILE - 2 + index, spot.1 / TILE + 4);
    }
    game.world.hurt_building(city, 1_000_000);
    game.run(16);
}

#[test]
fn bgs_7_one_landmark_per_player() {
    let mut game = Game::nation("");
    game.world.set_age(0, 3);
    assert!(!game.world.can_place(0, HALL, 26, 26), "terbuka di zaman 4");
    game.world.set_age(0, 4);
    game.world.set_age(1, 4);
    assert!(game.world.can_place(0, HALL, 26, 26));
    assert!(!game.world.can_place(1, HALL, 76, 76), "bangsa umum tidak punya landmark");
    let price = |age: u8, game: &Game| 800 * game.world.data().age(age).unit_cost / 1000;
    assert_eq!(game.world.building_cost(0, HALL).wealth, price(4, &game));

    let crew = game.workers(0, 5, 24, 30);
    let button =
        |game: &Game| game.world.panel(0, &[crew[0]]).buttons.into_iter().find(|button| button.key == "zzz_hall");
    assert!(button(&game).unwrap().enabled);
    game.order(0, Command::Build { units: crew.clone(), kind: HALL, x: 26, y: 26, queued: false });
    assert_eq!(game.world.building_ids(0, Some(HALL)).len(), 1);
    assert!(button(&game).is_none(), "sudah berdiri");
    assert!(!game.world.can_place(0, HALL, 14, 26));
    // Yang dibatalkan boleh dibangun lagi.
    let site = game.world.building_ids(0, Some(HALL))[0];
    game.order(0, Command::Cancel { building: site, index: 0 });
    assert!(game.world.can_place(0, HALL, 26, 26));
}

#[test]
fn bgs_7_the_main_power_grows_and_so_does_the_land() {
    let food = |power: &str, landmark: bool| {
        let mut game = Game::nation(power);
        game.world.set_age(0, 4);
        farm(&mut game);
        if landmark {
            game.place(0, HALL, 14, 26);
        }
        harvest(&mut game)
    };
    let main = "(effect: Gather(resource: Food, percent: 20))";
    let (plain, power, with) = (food("", false), food(main, false), food(main, true));
    assert_eq!(power, plain * 120 / 100);
    assert_eq!(with, plain * 125 / 100, "20% menjadi 25%");
    // Kekuatan utama yang tidak punya angka diganti pendapatan kota.
    let ruled = "(effect: AttritionImmune())";
    assert_eq!(food(ruled, false), plain);
    assert_eq!(food(ruled, true), plain * 105 / 100);

    let reach = |landmark: bool| {
        let mut game = Game::nation("");
        game.world.set_age(0, 4);
        if landmark {
            game.place(0, HALL, 14, 26);
        }
        (0..60).filter(|x| game.world.territory_at(*x, 21) == Some(0)).max().unwrap()
    };
    assert_eq!(reach(true) - reach(false), 3);
}

#[test]
fn eko_20_a_landmark_stands_but_sleeps_in_foreign_hands() {
    let mut game = Game::nation("(effect: Gather(resource: Food, percent: 20))");
    game.world.set_age(0, 4);
    farm(&mut game);
    // Landmark berdiri di kota kedua, supaya pemain 0 belum kalah saat kota itu jatuh.
    let second = game.place(0, BuildingKind::TownCenter, 20, 60);
    let hall = game.place(0, HALL, 14, 66);
    let with = harvest(&mut game);
    let raider = game.unit(CLUBMAN, 1, 14, 72);
    game.order(1, Command::Attack { units: vec![raider], target: hall, queued: false });
    let full = game.hp(hall);
    game.run(10);
    assert_eq!(game.hp(hall), full, "tidak bisa diserang");
    game.world.hurt_building(hall, 1_000_000);
    assert_eq!(game.hp(hall), full, "tidak bisa dihancurkan");

    seize(&mut game, second, 1);
    assert_eq!(game.world.owner(hall), Some(1));
    let without = harvest(&mut game);
    assert_eq!(without, with * 120 / 125, "nonaktif di tangan lawan");
    game.world.set_age(0, 5);
    assert!(!game.world.can_place(0, HALL, 26, 26), "tidak bisa membangun yang kedua");
    let guards: Vec<EntityId> = game.world.soldiers(1);
    guards.into_iter().for_each(|unit| {
        game.world.despawn(unit);
    });
    seize(&mut game, second, 0);
    assert_eq!(game.world.owner(hall), Some(0));
    game.world.set_age(1, 1);
    assert!(harvest(&mut game) > without, "berlaku lagi setelah direbut kembali");
}

/// Landmark suci: tidak bisa diserang, direbut, atau dihancurkan, juga selama dibangun (`BGS-13`).
#[test]
fn bgs_13_a_sacred_landmark_is_never_touched() {
    let mut game = Game::nation_with(|text| {
        let text = text.replace("recipe: \"hall\",", "recipe: \"hall\", sacred: true,");
        text.replace("bonuses: [", "bonuses: [(effect: Gather(resource: Food, percent: 20)), ")
    });
    game.world.set_age(0, 4);
    farm(&mut game);
    let second = game.place(0, BuildingKind::TownCenter, 20, 60);
    let crew = game.workers(0, 5, 13, 72);
    game.order(0, Command::Build { units: crew.clone(), kind: HALL, x: 14, y: 66, queued: false });
    let hall = game.world.building_ids(0, Some(HALL))[0];

    // Selama dibangun.
    let raider = game.unit(CLUBMAN, 1, 14, 72);
    let start = game.hp(hall);
    game.order(1, Command::Attack { units: vec![raider], target: hall, queued: false });
    game.world.hurt_building(hall, 1_000_000);
    assert!(game.hp(hall) >= start && start > 0, "situs yang sedang dibangun tidak bisa diserang");
    game.world.despawn(raider);
    game.run(200);
    crew.into_iter().for_each(|unit| {
        game.world.despawn(unit);
    });
    assert_eq!(game.shown(0, hall).built, 100, "sudah jadi");
    let with = harvest(&mut game);

    // Kotanya jatuh: landmark tetap milik pendirinya, tetapi tidak bekerja.
    seize(&mut game, second, 1);
    assert_eq!(game.world.owner(second), Some(1));
    assert_eq!(game.world.owner(hall), Some(0), "tidak ikut direbut");
    let without = harvest(&mut game);
    assert_eq!(without, with * 120 / 125, "nonaktif selama kotanya di tangan lawan");
    let guards: Vec<EntityId> = game.world.soldiers(1);
    guards.into_iter().for_each(|unit| {
        game.world.despawn(unit);
    });
    seize(&mut game, second, 0);
    game.world.set_age(1, 1);
    assert!(harvest(&mut game) > without, "berlaku lagi setelah kotanya kembali");

    // Pemiliknya kalah: bangunan lain hilang, situsnya tetap berdiri.
    game.order(0, Command::Resign);
    assert_eq!(game.world.owner(hall), Some(0));
    assert!(game.world.building_ids(0, Some(BuildingKind::Farm)).is_empty());
}

#[test]
fn bgs_9_heirlooms_follow_their_category() {
    let at_age = |category: &str, age: u8| {
        let mut game = Game::nation_with(|text| {
            text.replace("category: Military, age: 10", &format!("category: {category}, age: 2"))
        });
        game.world.set_age(0, age);
        game.run(2);
        game
    };
    let nation = |category: &str| at_age(category, 3);
    // Hasil tambahannya dalam jumlah pekerja di zaman itu.
    let hands = |category: &str, resource: Resource, age: u8| {
        let income = |category: &str| {
            let game = at_age(category, age);
            (game.income(0, resource), game.world.data().age(age).worker_rate)
        };
        let ((more, rate), (base, _)) = (income(category), income("Culture"));
        (more - base) / rate
    };
    assert_eq!([2, 3].map(|age| hands("Food", Resource::Food, age)), [0, 2]);
    assert_eq!([4, 5].map(|age| hands("Economy", Resource::Wealth, age)), [0, 1]);
    assert_eq!([4, 5].map(|age| hands("Science", Resource::Knowledge, age)), [0, 1]);

    let guard = |category: &str| {
        let mut game = nation(category);
        game.world.set_age(0, 4);
        game.run(1);
        let kind = game.kind("zzz_guard");
        (game.world.fighting_numbers(0, kind).0, game.world.unit_cost(0, kind).total())
    };
    let ((hp, cost), (more, less)) = (guard("Food"), guard("Military"));
    assert!((more * 100 / hp - 105).abs() <= 1, "{more} dibanding {hp}");
    assert!((less * 100 / cost - 92).abs() <= 1, "{less} dibanding {cost}");

    let reach = |category: &str| {
        let game = nation(category);
        (0..60).filter(|x| game.world.territory_at(*x, 21) == Some(0)).max().unwrap()
    };
    assert_eq!(reach("Culture") - reach("Food"), 1);

    // Muncul di kota tertua, dan disebut di panelnya.
    let mut game = nation("Food");
    let second = game.place(0, BuildingKind::TownCenter, 20, 60);
    let first = game.town(0);
    game.run(1);
    assert_eq!(game.shown(0, first).heirlooms, ["zzz_shell"]);
    assert!(game.shown(0, second).heirlooms.is_empty());
    seize(&mut game, first, 1);
    assert!(game.shown(1, first).heirlooms.is_empty());
    assert_eq!(game.shown(0, second).heirlooms, ["zzz_shell"], "pindah ke kota yang tersisa");
}
