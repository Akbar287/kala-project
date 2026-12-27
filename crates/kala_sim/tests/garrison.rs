#![allow(clippy::unwrap_used)]
//! Atrisi, suplai, dan garnisun (`EKO-18`, `TMP-7`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, PointMode, TILE, Terrain};

const SCOUT: u8 = 1;
const CLUBMAN: u8 = 4;

fn hp(game: &Game, id: EntityId) -> i32 {
    game.world.hit_points(id).unwrap()
}

/// Pasukan tahan tembak, supaya HP hanya berkurang karena atrisi.
fn peaceful() -> Game {
    let mut data = kala_data::GameData { max_age: 10, ..kala_data::GameData::shipped() };
    data.buildings.iter_mut().for_each(|building| building.attack = None);
    Game::with(&data)
}

#[test]
fn eko_18_enemies_wear_down_inside_a_third_age_border() {
    let mut game = peaceful();
    game.world.set_age(1, 3);
    let inside = game.unit(CLUBMAN, 0, 60, 72);
    let outside = game.unit(CLUBMAN, 0, 50, 72);
    let own = game.unit(CLUBMAN, 1, 74, 64);
    assert_eq!(game.world.territory_at(60, 72), Some(1));
    game.run(10);
    assert_eq!(hp(&game, inside), 110, "sepuluh detik pertama aman");
    game.run(20);
    assert_eq!(hp(&game, inside), 99, "0,5% dari 110 selama 20 detik");
    assert_eq!((hp(&game, outside), hp(&game, own)), (110, 110));
    game.run(200);
    assert!(game.world.hit_points(inside).is_none(), "bisa sampai gugur");
}

#[test]
fn eko_18_starts_in_the_third_age_of_the_defender() {
    let mut game = peaceful();
    game.world.set_age(0, 3);
    game.world.set_age(1, 2);
    let raider = game.unit(CLUBMAN, 0, 62, 72);
    game.run(30);
    assert_eq!(hp(&game, raider), 110);
}

#[test]
fn eko_18_supply_wagon_protects_within_8_tiles() {
    let mut game = peaceful();
    game.world.set_age(1, 3);
    let wagon_kind = game.world.data().unit_index("supply-wagon").unwrap();
    let wagon = game.unit(wagon_kind, 0, 62, 66);
    let near = game.unit(CLUBMAN, 0, 62, 73);
    let far = game.unit(CLUBMAN, 0, 62, 76);
    game.run(30);
    assert_eq!((hp(&game, near), hp(&game, wagon)), (110, 97));
    assert_eq!(hp(&game, far), 99);
    // Pemain diberi tahu sebabnya, lawannya tidak.
    let weary = |player: u8| game.world.panel(player, &[near, far]).selection.unwrap().weary;
    assert_eq!((weary(0), weary(1)), (1, 0));
}

#[test]
fn eko_18_desert_wears_down_everyone_away_from_home() {
    let mut game = peaceful();
    let map = |x: i32, y: i32| (y * 96 + x) as u32;
    for y in 45..50 {
        (45..50).for_each(|x| game.world.set_terrain(map(x, y), Terrain::Desert));
    }
    let lost = game.unit(CLUBMAN, 0, 47, 47);
    game.run(10);
    assert_eq!(hp(&game, lost), 110);
    game.run(40);
    assert_eq!(hp(&game, lost), 99, "0,25% dari 110 selama 40 detik");
}

#[test]
fn tmp_7_infantry_in_a_city_strengthens_its_fire() {
    let mut game = Game::new();
    let town = game.town(0);
    let attack = |game: &Game| game.world.panel(0, &[town]).selection.unwrap().attack;
    assert_eq!(attack(&game), 12);
    let foot: Vec<_> = (0..12).map(|index| game.unit(CLUBMAN, 0, 18 + index % 6, 26 + index / 6)).collect();
    let rider = game.world.data().unit_index("light-cavalry").unwrap();
    let horse = game.unit(rider, 0, 26, 27);
    let everyone: Vec<_> = foot.iter().copied().chain([horse]).collect();
    game.order(0, Command::Board { units: everyone, into: town, queued: false });
    game.run(12);
    assert_eq!(game.world.guests_of(town).len(), 10, "paling banyak sepuluh");
    assert!(!game.world.guests_of(town).contains(&horse), "hanya infanteri");
    assert_eq!(attack(&game), 18, "10 × 5%");
    assert_eq!(game.world.panel(0, &[town]).selection.unwrap().load, Some([10, 10]));
    assert_eq!(game.world.panel(0, &[]).population, 12 + 2, "tetap memakai tempat");
    game.order(0, Command::Unload { from: vec![town], x: -1, y: -1 });
    assert!(game.world.guests_of(town).is_empty());
    assert_eq!(attack(&game), 12);
    assert!(foot.iter().all(|id| {
        let (x, y) = game.world.position(*id).unwrap();
        game.world.map().is_free_at(x, y)
    }));
}

#[test]
fn tmp_7_guests_are_safe_until_the_city_falls() {
    let mut game = Game::new();
    let town = game.town(0);
    let guard = game.unit(CLUBMAN, 0, 21, 26);
    game.order(0, Command::Board { units: vec![guard], into: town, queued: false });
    game.run(5);
    assert_eq!(game.world.guests_of(town), [guard]);
    let raider = game.unit(CLUBMAN, 1, 21, 27);
    game.order(1, Command::Attack { units: vec![raider], target: guard, queued: false });
    game.run(3);
    assert_eq!(hp(&game, guard), 110, "tidak bisa diserang dari luar");
    game.world.hurt_building(town, 1_000_000);
    game.run(1);
    assert!(game.world.guests_of(town).is_empty(), "keluar saat kotanya jatuh");
    assert!(game.world.hit_points(guard).is_some());
}

#[test]
fn tmp_7_clicking_an_own_city_sends_infantry_inside() {
    let mut game = Game::new();
    let town = game.town(0);
    let guard = game.unit(CLUBMAN, 0, 24, 30);
    let click =
        |units: &[EntityId]| game.world.point(0, units, PointMode::Smart, 0, (22 * TILE, 22 * TILE), Some(town), false);
    assert!(matches!(click(&[guard]), Some(Command::Board { into, .. }) if into == town));
    let scout = game.world.clone().spawn(SCOUT, 0, 24 * TILE, 31 * TILE).unwrap();
    assert!(!matches!(click(&[scout]), Some(Command::Board { .. })));
    assert!(game.world.data().building(BuildingKind::House).unwrap().hold.is_none());
}
