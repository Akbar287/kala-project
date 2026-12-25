#![allow(clippy::unwrap_used)]
//! Rute dagang darat dan laut (`EKO-10`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Pact, Resource, Terrain};

/// Pemain 0 dengan pasar di kota pertamanya, di zaman 3.
fn with_market() -> (Game, EntityId) {
    let mut game = Game::rich();
    (0..3).for_each(|player| game.world.set_age(player, 3));
    let market = game.place(0, BuildingKind::Market, 20, 26);
    (game, market)
}

fn caravan(game: &mut Game, to: EntityId) -> EntityId {
    let caravan = game.unit(game.kind("caravan"), 0, 24, 30);
    game.order(0, Command::Route { units: vec![caravan], to, queued: false });
    caravan
}

#[test]
fn eko_10_income_grows_with_distance() {
    // Dari pasar di (21, 27): 24 petak ke selatan, lalu 48.
    let income = |y: i32| {
        let (mut game, _) = with_market();
        let far = game.place(0, BuildingKind::TownCenter, 20, y);
        let cart = caravan(&mut game, far);
        assert_eq!(game.world.route_income(cart), Some(0), "belum ada barang yang sampai");
        game.run(60);
        game.world.route_income(cart).unwrap()
    };
    let (near, far) = (income(50), income(74));
    let rate = 36;
    assert_eq!(near, rate * 24 / 40);
    assert_eq!(far, rate * 48 / 40);
}

#[test]
fn eko_10_wealth_flows_while_the_caravan_lives() {
    let (mut game, _) = with_market();
    game.run(1);
    let tax = game.income(0, Resource::Wealth);
    let town = game.place(0, BuildingKind::TownCenter, 44, 25);
    let cart = caravan(&mut game, town);
    game.run(60);
    let earned = game.income(0, Resource::Wealth);
    assert!(earned > 2 * tax, "pajak dua kota ditambah rute: {earned}");
    // Ia bolak-balik, bukan diam di tujuan.
    let place = game.world.position(cart).unwrap();
    game.run(12);
    assert_ne!(game.world.position(cart).unwrap(), place);
    game.world.despawn(cart);
    game.run(2);
    assert_eq!(game.income(0, Resource::Wealth), 2 * tax);
}

#[test]
fn eko_10_foreign_routes_earn_25_percent_more_and_need_a_treaty() {
    let (mut game, _) = with_market();
    // Kota pemain 1 berpusat di (72, 72), 67 petak dari pasar.
    let town = game.town(1);
    let cart = caravan(&mut game, town);
    assert_eq!(game.world.route_income(cart), None, "belum ada perjanjian");
    game.world.settle_pact(0, 1, Pact::Trade);
    game.order(0, Command::Route { units: vec![cart], to: town, queued: false });
    game.run(100);
    let tiles = 68;
    let expected = 36 * tiles * 125 / (40 * 100);
    let earned = game.world.route_income(cart).unwrap();
    assert!((earned - expected).abs() <= 1, "{earned} bukan {expected}");
    // Setelah perjanjian berakhir, rutenya ikut berakhir.
    game.world.settle_pact(0, 1, Pact::Peace);
    game.run(2);
    assert_eq!(game.world.route_income(cart), None);
}

#[test]
fn eko_10_neutral_towns_trade_and_grow_fond_of_visitors() {
    let (mut game, _) = with_market();
    let town = game.world.place_neutral(BuildingKind::TownCenter, 46, 46).unwrap();
    let cart = caravan(&mut game, town);
    game.run(60);
    assert!(game.world.route_income(cart).unwrap() > 0);
    // Tiap rute memberi 6 pengaruh per menit (`EKO-12`).
    assert_eq!(game.world.influence(town, 0).1, 6);
}

#[test]
fn eko_10_one_city_is_not_a_route() {
    let (mut game, _) = with_market();
    let town = game.town(0);
    let cart = caravan(&mut game, town);
    assert_eq!(game.world.route_income(cart), None);
}

#[test]
fn eko_10_a_market_serves_five_routes() {
    let (mut game, market) = with_market();
    let far = game.place(0, BuildingKind::TownCenter, 44, 25);
    let carts: Vec<EntityId> = (0..7).map(|_| caravan(&mut game, far)).collect();
    let trading = |game: &Game| carts.iter().filter(|cart| game.world.route_income(**cart).is_some()).count();
    assert_eq!(trading(&game), 5);
    game.place(0, BuildingKind::Market, 26, 20);
    for cart in &carts {
        if game.world.route_income(*cart).is_none() {
            game.order(0, Command::Route { units: vec![*cart], to: far, queued: false });
        }
    }
    assert_eq!(trading(&game), 7);
    // Kalau satu pasar runtuh, karavannya pindah sejauh masih ada tempat.
    game.world.hurt_building(market, 100_000);
    game.run(2);
    assert_eq!(trading(&game), 5);
}

#[test]
fn eko_10_new_caravans_find_the_best_route_themselves() {
    let (mut game, market) = with_market();
    game.place(0, BuildingKind::TownCenter, 44, 25);
    let far = game.place(0, BuildingKind::TownCenter, 46, 46);
    let kind = game.kind("caravan");
    game.order(0, Command::Train { building: market, unit: kind });
    game.run(80);
    let cart = game.world.ids()[0];
    let near_rate = 36 * 24 / 40;
    assert!(game.world.route_income(cart).unwrap() > near_rate, "memilih yang lebih jauh, ke {far:?}");
}

#[test]
fn eko_10_wheel_speeds_up_caravans_by_10_percent() {
    let (mut game, _) = with_market();
    let far = game.place(0, BuildingKind::TownCenter, 20, 74);
    let cart = caravan(&mut game, far);
    game.run(60);
    let before = game.world.route_income(cart).unwrap();
    let wheel = game.world.data().techs.iter().position(|tech| tech.id == "wheel").unwrap() as u8;
    game.world.learn(0, wheel);
    assert!((game.world.route_income(cart).unwrap() * 10 - before * 11).abs() <= 10);
}

#[test]
fn eko_10_trade_ships_sail_between_docks() {
    let (mut game, _) = with_market();
    for y in 30..40 {
        for x in 0..96 {
            game.world.set_terrain(y * 96 + x, Terrain::Deep);
        }
    }
    game.run(1);
    let here = game.place(0, BuildingKind::Dock, 10, 27);
    let there = game.place(0, BuildingKind::Dock, 50, 27);
    let ship = game.unit(game.kind("trade-ship"), 0, 12, 34);
    game.order(0, Command::Route { units: vec![ship], to: there, queued: false });
    game.run(60);
    let earned = game.world.route_income(ship).unwrap();
    assert_eq!(earned, 36 * 40 * 120 / (40 * 100));
    let navigation = game.world.data().techs.iter().position(|tech| tech.id == "ocean-navigation").unwrap() as u8;
    game.world.learn(0, navigation);
    assert!((game.world.route_income(ship).unwrap() * 100 - earned * 115).abs() <= 100);
    assert!(game.world.is_finished(here));
    // Kapal tidak melayani pasar.
    let market = game.world.building_ids(0, Some(BuildingKind::Market))[0];
    let second = game.unit(game.kind("trade-ship"), 0, 14, 34);
    game.order(0, Command::Route { units: vec![second], to: market, queued: false });
    assert_eq!(game.world.route_income(second), None);
}
