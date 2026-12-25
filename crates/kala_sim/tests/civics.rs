#![allow(clippy::unwrap_used)]
//! Spesialisasi kota dan kebijakan nasional (`EKO-7`, `EKO-8`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, Focus, Policy, Resource};

const CLUBMAN: u8 = 4;

/// Satu ladang berisi lima pekerja di wilayah kota pertama pemain 0, di zaman 3.
fn farming() -> Game {
    let mut game = Game::rich();
    game.world.set_age(0, 3);
    let farm = game.place(0, BuildingKind::Farm, 26, 22);
    let crew = game.workers(0, 5, 26, 22);
    game.work(0, &crew, farm);
    game.run(8);
    assert_eq!(game.income(0, Resource::Food), 180, "5 pekerja × 36");
    game
}

#[test]
fn eko_7_focus_adds_15_percent_inside_its_own_city() {
    let mut game = farming();
    let town = game.town(0);
    let far = game.place(0, BuildingKind::TownCenter, 20, 60);
    game.order(0, Command::Specialize { city: far, focus: Focus::Farming });
    game.run(2);
    assert_eq!(game.income(0, Resource::Food), 180, "kota lain tidak ikut");
    game.order(0, Command::Specialize { city: town, focus: Focus::Farming });
    game.run(2);
    assert_eq!(game.income(0, Resource::Food), 207);
    game.order(0, Command::Specialize { city: town, focus: Focus::Science });
    game.run(2);
    assert_eq!(game.income(0, Resource::Food), 180, "bonus lama langsung hilang");
}

#[test]
fn eko_7_changing_focus_takes_a_minute() {
    let mut game = farming();
    let town = game.town(0);
    game.order(0, Command::Specialize { city: town, focus: Focus::Science });
    game.order(0, Command::Specialize { city: town, focus: Focus::Farming });
    game.run(58);
    assert_eq!(game.income(0, Resource::Food), 180);
    game.run(4);
    assert_eq!(game.income(0, Resource::Food), 207);
}

#[test]
fn eko_7_starts_in_the_third_age_and_only_for_own_cities() {
    let mut game = Game::rich();
    let (own, other) = (game.town(0), game.town(1));
    game.world.set_age(0, 2);
    game.order(0, Command::Specialize { city: own, focus: Focus::Farming });
    assert_eq!(game.world.focus_of(own), None);
    game.world.set_age(0, 3);
    game.order(0, Command::Specialize { city: other, focus: Focus::Farming });
    assert_eq!(game.world.focus_of(other), None);
    game.order(0, Command::Specialize { city: own, focus: Focus::Farming });
    assert_eq!(game.world.focus_of(own), Some(Focus::Farming));
}

#[test]
fn eko_7_military_focus_trains_faster() {
    let mut game = Game::rich();
    game.world.set_age(0, 3);
    let town = game.town(0);
    let barracks = game.place(0, BuildingKind::Barracks, 28, 20);
    game.order(0, Command::Specialize { city: town, focus: Focus::Military });
    let kind = game.world.trainable(0, BuildingKind::Barracks)[0];
    game.order(0, Command::Train { building: barracks, unit: kind });
    // 12 detik ÷ 1,15 = 104 tick.
    (0..102).for_each(|_| game.world.step());
    assert_eq!(game.world.soldiers(0).len(), 0);
    (0..2).for_each(|_| game.world.step());
    assert_eq!(game.world.soldiers(0).len(), 1);
}

#[test]
fn eko_8_each_policy_changes_its_own_numbers() {
    let mut game = farming();
    let rate = |game: &Game| game.world.panel(0, &[]).resources[0].cap;
    let research = |game: &Game| game.world.research_cost(0, 0).total();
    let advance = |game: &Game| game.world.advance_cost(0).unwrap().total();
    let build = |game: &Game| game.world.building_cost(0, BuildingKind::Barracks).total();
    let unit = |game: &Game| game.world.unit_cost(0, CLUBMAN).total();
    let before = (rate(&game), research(&game), advance(&game), build(&game), unit(&game));
    assert_eq!(before, (550, 60, 1300, 100, 80));

    let mut choose = |policy| {
        game.order(0, Command::Policy { policy });
        game.run(2);
        let now = (rate(&game), research(&game), advance(&game), build(&game), unit(&game));
        let food = game.income(0, Resource::Food);
        game.run(120);
        (now, food)
    };
    assert_eq!(choose(Policy::Agrarian), (before, 198));
    assert_eq!(choose(Policy::Trade), ((605, 60, 1300, 100, 80), 180));
    assert_eq!(choose(Policy::Science), ((550, 54, 1170, 100, 80), 180));
    assert_eq!(choose(Policy::Military), ((550, 60, 1300, 100, 73), 180));
    // Industri baru terbuka di zaman 7, jadi yang lama tetap berlaku.
    assert_eq!(choose(Policy::Industry), ((550, 60, 1300, 100, 73), 180));
}

#[test]
fn eko_8_policy_waits_two_minutes_before_changing() {
    let mut game = farming();
    game.order(0, Command::Policy { policy: Policy::Trade });
    game.run(60);
    game.order(0, Command::Policy { policy: Policy::Agrarian });
    assert_eq!(game.world.player(0).policy(), Some(Policy::Trade));
    game.run(60);
    game.order(0, Command::Policy { policy: Policy::Agrarian });
    assert_eq!(game.world.player(0).policy(), Some(Policy::Agrarian));
}

#[test]
fn eko_8_industry_policy_makes_buildings_and_vehicles_cheaper() {
    let mut game = Game::rich();
    game.world.set_age(0, 7);
    let ballista = game.world.data().unit_index("ballista").unwrap();
    let before = game.world.unit_cost(0, ballista).total();
    game.order(0, Command::Policy { policy: Policy::Industry });
    assert_eq!(game.world.building_cost(0, BuildingKind::Barracks).total(), 90);
    // 113 Kayu dan 113 Mineral, masing-masing dikurangi 10% lalu dibulatkan.
    assert_eq!((before, game.world.unit_cost(0, ballista).total()), (226, 204));
    assert_eq!(game.world.unit_cost(0, CLUBMAN).total(), 80, "infanteri bukan kendaraan");
}
