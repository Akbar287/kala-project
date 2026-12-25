#![allow(clippy::unwrap_used)]
//! Kota, wilayah, dan akhir pertandingan (§4.3 dan §8.3).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, GameData, Resource};
use kala_sim::Ending;

#[test]
fn peta_9_highest_score_wins_when_time_runs_out() {
    let mut data = GameData::shipped();
    data.rules.score.minutes = 1;
    let mut game = Game::with(&data);
    assert_eq!(game.world.score(0), game.world.score(1), "keadaan sama berarti skor sama");
    game.place(1, BuildingKind::Barracks, 66, 66);
    let before = game.world.score(2);
    game.world.set_age(2, 2);
    assert!(game.world.score(2) > before, "naik zaman menambah skor");
    game.world.set_age(1, 2);
    assert!(game.world.score(1) > game.world.score(2));
    game.run(59);
    assert_eq!(game.world.winner(), None);
    game.run(1);
    assert_eq!((game.world.winner(), game.world.ending()), (Some(1), Some(Ending::Score)));
}

#[test]
fn peta_9_equal_scores_go_to_the_first_player() {
    let mut data = GameData::shipped();
    data.rules.score.minutes = 1;
    let mut game = Game::with(&data);
    game.run(60);
    assert_eq!(game.world.winner(), Some(0));
}

#[test]
fn peta_5_conquest_still_ends_the_match_early() {
    let mut game = Game::new();
    game.order(1, kala_data::Command::Resign);
    game.order(2, kala_data::Command::Resign);
    assert_eq!((game.world.winner(), game.world.ending()), (Some(0), Some(Ending::Conquest)));
}

#[test]
fn eko_16_each_city_claims_a_circle_that_grows_with_age() {
    let mut game = Game::new();
    // Pusat Balai Kota pemain 0 ada di petak 22, radiusnya 14.
    assert_eq!(game.world.territory_at(35, 22), Some(0));
    assert_eq!(game.world.territory_at(36, 22), None);
    game.world.set_age(0, 2);
    assert_eq!(game.world.territory_at(36, 22), Some(0), "bertambah satu petak tiap zaman");
    assert_eq!(game.world.territory_at(37, 22), None);
    assert!(game.world.can_place(0, BuildingKind::House, 33, 22));
    assert!(!game.world.can_place(0, BuildingKind::House, 38, 22), "di luar wilayah");
    assert!(!game.world.can_place(0, BuildingKind::House, 66, 66), "wilayah pemain lain");
}

/// Pemain diberi tahu sebabnya, bukan hanya bayangan merah.
#[test]
fn eko_16_a_refused_site_says_why() {
    use kala_data::{Deposit, SiteRefusal, Terrain};
    let mut game = Game::rich();
    let why = |game: &Game, kind, x, y| game.world.site_refusal(0, kind, x, y);
    let (house, town) = (BuildingKind::House, BuildingKind::TownCenter);
    assert_eq!(why(&game, house, 26, 26), None);
    assert_eq!(why(&game, house, 38, 22), Some(SiteRefusal::Outside));
    assert_eq!(why(&game, house, 21, 21), Some(SiteRefusal::Occupied), "sudah ada Balai Kota");
    assert_eq!(why(&game, house, -3, 21), Some(SiteRefusal::Ground), "di luar peta");
    let put = |game: &mut Game, x, y, terrain, deposit| {
        let cell = game.world.map().cell(x, y).unwrap();
        game.world.set_terrain(cell, terrain);
        game.world.set_deposit(cell, deposit, 500);
    };
    put(&mut game, 12, 21, Terrain::Deep, None);
    assert_eq!(why(&game, house, 12, 21), Some(SiteRefusal::Ground));
    put(&mut game, 30, 28, Terrain::Grass, Some(Deposit::Forest));
    assert_eq!(why(&game, house, 30, 28), Some(SiteRefusal::Occupied));
    assert_eq!(why(&game, BuildingKind::LumberCamp, 27, 28), None);
    assert_eq!(why(&game, BuildingKind::Mine, 27, 28), Some(SiteRefusal::Deposit));
    assert_eq!(why(&game, BuildingKind::Dock, 26, 28), Some(SiteRefusal::Shore));
    assert_eq!(why(&game, town, 45, 30), Some(SiteRefusal::CityLimit));
    assert_eq!(why(&game, BuildingKind::Fortress, 26, 26), Some(SiteRefusal::Unavailable), "zamannya belum tiba");
    game.world.set_age(0, 3);
    assert_eq!(why(&game, town, 30, 20), Some(SiteRefusal::CityClose));
    assert_eq!(why(&game, town, 62, 62), Some(SiteRefusal::Foreign));
    game.world.set_age(0, 8);
    assert_eq!(why(&game, BuildingKind::GeothermalPlant, 26, 26), Some(SiteRefusal::Beside));
}

#[test]
fn eko_16_new_cities_are_limited_by_age_and_distance() {
    let mut game = Game::rich();
    let town = BuildingKind::TownCenter;
    game.world.set_age(0, 2);
    assert!(!game.world.can_place(0, town, 45, 30), "kota kedua baru di zaman 3");
    game.world.set_age(0, 3);
    assert!(game.world.can_place(0, town, 45, 30), "kota baru boleh di luar wilayah sendiri");
    assert!(!game.world.can_place(0, town, 30, 20), "terlalu dekat dengan kota sendiri");
    assert!(!game.world.can_place(0, town, 62, 62), "wilayah lawan");
    let crew = game.workers(0, 5, 44, 28);
    game.order(0, Command::Build { units: crew, kind: town, x: 45, y: 30, queued: false });
    assert_eq!(game.world.building_ids(0, Some(town)).len(), 2);
    assert_eq!(game.world.territory_at(47, 40), None, "kota yang belum jadi belum punya wilayah");
    assert!(!game.world.can_place(0, town, 20, 45), "tapak yang belum jadi ikut dihitung");
    game.run(60);
    assert_eq!(game.world.territory_at(47, 40), Some(0));
    assert!(game.world.can_place(0, BuildingKind::House, 47, 40));
    game.world.set_age(0, 4);
    assert!(game.world.can_place(0, town, 20, 45), "zaman 4 membuka kota ketiga");
}

#[test]
fn eko_17_the_stronger_influence_owns_the_cell() {
    let mut game = Game::new();
    // Kota ini berpusat di petak 42, jadi tengah antara keduanya ada di garis 32.
    let town = game.place(1, BuildingKind::TownCenter, 40, 20);
    assert_eq!((game.world.territory_at(31, 22), game.world.territory_at(32, 22)), (Some(0), Some(1)));
    game.world.set_age(1, 5);
    assert_eq!(game.world.territory_at(31, 22), Some(1), "zaman yang lebih maju mendorong batasnya");
    game.world.hurt_building(town, 1_000_000);
    assert_eq!(game.world.territory_at(31, 22), Some(1), "kota yang jatuh tetap berwilayah sampai direbut");
}

#[test]
fn eko_17_ties_go_to_the_older_city() {
    let mut game = Game::new();
    game.run(1);
    // Tapaknya selisih satu petak ganjil, jadi satu lajur petak berjarak sama dari keduanya.
    game.place(1, BuildingKind::TownCenter, 41, 20);
    let line: Vec<_> = (30..35).map(|x| game.world.territory_at(x, 22)).collect();
    assert_eq!(line, [Some(0), Some(0), Some(0), Some(1), Some(1)]);
}

#[test]
fn eko_16_culture_hall_widens_its_own_city() {
    let mut game = Game::new();
    game.world.set_age(0, 3);
    assert_eq!((game.world.territory_at(37, 22), game.world.territory_at(38, 22)), (Some(0), None));
    game.place(0, BuildingKind::CultureHall, 26, 24);
    assert_eq!((game.world.territory_at(39, 22), game.world.territory_at(40, 22)), (Some(0), None));
    game.place(0, BuildingKind::CultureHall, 26, 30);
    assert_eq!(game.world.territory_at(40, 22), None, "yang kedua tidak menambah lagi");
}

/// Merebut kota: HP-nya dihabiskan, lalu infanteri menunggu di sebelahnya.
fn seize(game: &mut Game, city: kala_data::EntityId, by: u8, x: i32, y: i32) {
    game.world.hurt_building(city, 1_000_000);
    (0..4).for_each(|index| {
        game.unit(5, by, x + index, y);
    });
    game.run(16);
}

#[test]
fn eko_19_buildings_follow_their_city() {
    let mut game = Game::new();
    let second = game.place(1, BuildingKind::TownCenter, 70, 45);
    let near = game.place(1, BuildingKind::Farm, 76, 45);
    let far = game.place(1, BuildingKind::Barracks, 78, 72);
    seize(&mut game, second, 0, 70, 50);
    let own = game.world.building_ids(0, None);
    assert!(own.contains(&second) && own.contains(&near), "ladang di wilayah kota ikut direbut");
    assert_eq!(game.world.building_ids(1, None).len(), 2);
    assert!(game.world.building_ids(1, None).contains(&far), "bangunan kota lain tetap");
    assert!(!game.world.player(1).is_defeated(), "masih punya satu kota");
    let crew = game.workers(0, 5, 76, 45);
    game.work(0, &crew, near);
    game.run(5);
    assert_eq!(game.income(0, Resource::Food), 75, "separuh hasil selama bergejolak");
}

#[test]
fn peta_5_an_unfinished_city_does_not_save_its_owner() {
    let mut game = Game::rich();
    game.world.set_age(1, 3);
    game.world.place_building(1, BuildingKind::TownCenter, 40, 70, false).unwrap();
    let city = game.town(1);
    seize(&mut game, city, 0, 70, 75);
    assert!(game.world.player(1).is_defeated());
}

/// §4.1: tiap kota memberi pajak setara setengah pekerja, sejak Kekayaan dikenal di zaman 2.
#[test]
fn eko_1_every_city_pays_a_small_tax() {
    let mut game = Game::new();
    game.run(2);
    assert_eq!(game.income(0, Resource::Wealth), 0, "Kekayaan belum dikenal di zaman 1");
    game.world.set_age(0, 2);
    game.run(2);
    assert_eq!(game.income(0, Resource::Wealth), 16, "setengah dari 33");
    game.world.set_age(0, 3);
    game.place(0, BuildingKind::TownCenter, 20, 45);
    game.run(2);
    assert_eq!(game.income(0, Resource::Wealth), 36, "dua kota, masing-masing setengah dari 36");
}
