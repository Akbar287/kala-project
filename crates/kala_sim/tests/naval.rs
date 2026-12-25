#![allow(clippy::unwrap_used)]
//! Laut (§3.3, §4.4, §4.5): kapal, dermaga, nelayan, kapal angkut, jembatan, dan anjungan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, Cost, Deposit, EntityId, Resource, TILE, Terrain};

/// Laut selebar 24 petak di kolom 40 sampai 63, dengan dua petak dangkal di tiap tepinya.
/// Kota pemain 0 ada di barat, kota pemain 1 dan 2 di timur.
fn strait() -> Game {
    let mut game = Game::rich();
    game.world.grant(0, &Cost { energy: 5000, ..Cost::default() });
    for y in 0..96 {
        for x in 40..64 {
            let edge = !(42..62).contains(&x);
            sea(&mut game, x, y, if edge { Terrain::Shallow } else { Terrain::Deep });
        }
    }
    game.world.step();
    game
}

/// Kota kedua di dekat pantai, supaya wilayahnya sampai ke laut dalam.
fn harbour_town(game: &mut Game) {
    game.place(0, BuildingKind::TownCenter, 33, 20);
}

fn cell(game: &Game, x: i32, y: i32) -> u32 {
    game.world.map().cell(x, y).unwrap()
}

fn sea(game: &mut Game, x: i32, y: i32, terrain: Terrain) {
    let cell = cell(game, x, y);
    game.world.set_terrain(cell, terrain);
}

fn unit(game: &mut Game, id: &str, player: u8, x: i32, y: i32) -> EntityId {
    let kind = game.world.data().unit_index(id).unwrap();
    game.unit(kind, player, x, y)
}

fn at(game: &Game, id: EntityId) -> (i32, i32) {
    let (x, y) = game.world.position(id).unwrap();
    (x / TILE, y / TILE)
}

fn sail(game: &mut Game, player: u8, id: EntityId, (x, y): (i32, i32)) {
    let (x, y) = (x * TILE + 512, y * TILE + 512);
    game.order(player, Command::Move { units: vec![id], x, y, attack: false, queued: false });
}

fn ground(game: &Game, id: EntityId) -> Terrain {
    let (x, y) = at(game, id);
    game.world.map().terrain_at(cell(game, x, y))
}

#[test]
fn tek_7_small_ships_reach_the_shore_and_big_ships_stay_in_deep_water() {
    let mut game = strait();
    let (raft, galleon) = (unit(&mut game, "raft", 0, 50, 30), unit(&mut game, "galleon", 0, 50, 40));
    sail(&mut game, 0, raft, (63, 30));
    sail(&mut game, 0, galleon, (63, 40));
    game.run(20);
    assert_eq!((at(&game, raft), ground(&game, raft)), ((63, 30), Terrain::Shallow));
    assert_eq!((at(&game, galleon), ground(&game, galleon)), ((61, 40), Terrain::Deep));
}

#[test]
fn tek_7_ships_and_soldiers_stop_at_the_waterline() {
    let mut game = strait();
    let (raft, soldier) = (unit(&mut game, "raft", 0, 50, 30), unit(&mut game, "swordsman", 0, 30, 50));
    sail(&mut game, 0, raft, (80, 30));
    sail(&mut game, 0, soldier, (50, 50));
    game.run(40);
    assert_eq!(at(&game, raft), (63, 30));
    assert_eq!(at(&game, soldier), (39, 50));
    assert!(!game.world.is_moving(raft) && !game.world.is_moving(soldier), "keduanya selesai berjalan");
}

#[test]
fn tek_8_ships_sail_around_an_island() {
    let mut game = strait();
    (0..90).for_each(|y| (46..56).for_each(|x| sea(&mut game, x, y, Terrain::Grass)));
    game.world.step();
    let raft = unit(&mut game, "raft", 0, 43, 20);
    sail(&mut game, 0, raft, (60, 20));
    game.run(140);
    assert_eq!(at(&game, raft), (60, 20));
}

#[test]
fn eko_16_dock_needs_a_coast_but_not_own_territory() {
    let game = strait();
    let fits = |x, y| game.world.can_place(0, BuildingKind::Dock, x, y);
    assert!(fits(37, 80), "pantai di luar wilayah sendiri");
    assert!(!fits(30, 80), "jauh dari air");
    assert!(!fits(45, 80), "di laut");
    assert!(!fits(64, 72), "wilayah lawan");
}

#[test]
fn eko_16_dock_needs_more_than_a_pond() {
    let mut game = Game::rich();
    (30..33).for_each(|x| sea(&mut game, x, 30, Terrain::Shallow));
    game.world.step();
    assert!(!game.world.can_place(0, BuildingKind::Dock, 30, 31));
}

#[test]
fn eko_1_dock_launches_ships_into_the_water() {
    let mut game = strait();
    let dock = game.place(0, BuildingKind::Dock, 37, 30);
    for name in ["raft", "fishing-boat", "scout-boat", "transport-ship"] {
        let unit = game.world.data().unit_index(name).unwrap();
        assert!(game.world.trainable(0, BuildingKind::Dock).contains(&unit), "{name}");
        game.order(0, Command::Train { building: dock, unit });
    }
    let before = game.world.ids();
    game.run(110);
    let ships: Vec<EntityId> = game.world.ids().into_iter().filter(|id| !before.contains(id)).collect();
    assert_eq!(ships.len(), 4);
    for ship in ships {
        // Kapal yang muncul di petak yang sama saling mendorong, jadi sebagian bergeser ke laut dalam.
        let (x, y) = at(&game, ship);
        assert!((40..46).contains(&x) && (27..36).contains(&y), "muncul di {x}, {y}");
        // Tidak menempel, supaya tidak tertutup atap dermaga dan mudah diklik.
        assert!(x >= 41 || !(29..34).contains(&y), "tertutup dermaga di {x}, {y}");
    }
}

#[test]
fn eko_6_fishing_boats_bring_food_and_fish_come_back() {
    let mut game = strait();
    let shoal = cell(&game, 45, 30);
    game.world.set_deposit(shoal, Some(Deposit::Fish), 200);
    let boat = unit(&mut game, "fishing-boat", 0, 50, 30);
    let before = game.stock(0, Resource::Food);
    sail(&mut game, 0, boat, (45, 30));
    game.run(60);
    let caught = game.stock(0, Resource::Food) - before;
    let left = i32::from(game.world.map().deposit_at(shoal).unwrap().1);
    assert!((40..=80).contains(&caught), "dapat {caught}");
    // Selama ditangkap, ikannya tetap tumbuh satu tiap empat detik.
    let grown = 60 / 4;
    assert!((200 + grown - left - caught).abs() <= 3, "tersisa {left}, dapat {caught}");
    assert!(left < 200);
    // Setelah kapalnya pergi, ikannya bertambah lagi.
    sail(&mut game, 0, boat, (60, 60));
    game.run(5);
    let low = game.world.map().deposit_at(shoal).unwrap().1;
    game.run(60);
    assert!(game.world.map().deposit_at(shoal).unwrap().1 > low);
}

#[test]
fn eko_6_fishing_boats_move_on_when_a_shoal_is_empty() {
    let mut game = strait();
    for (x, amount) in [(45, 3), (50, 200)] {
        let cell = cell(&game, x, 30);
        game.world.set_deposit(cell, Some(Deposit::Fish), amount);
    }
    let boat = unit(&mut game, "fishing-boat", 0, 44, 30);
    sail(&mut game, 0, boat, (45, 30));
    game.run(40);
    assert_eq!(at(&game, boat), (50, 30));
    assert!(game.income(0, Resource::Food) > 0);
}

#[test]
fn eko_4_transport_carries_soldiers_across_the_sea() {
    let mut game = strait();
    let ship = unit(&mut game, "transport-ship", 0, 40, 50);
    let men: Vec<EntityId> = (0..6).map(|index| unit(&mut game, "swordsman", 0, 30 + index, 50)).collect();
    game.order(0, Command::Board { units: men.clone(), into: ship, queued: false });
    game.run(20);
    assert_eq!(game.world.guests_of(ship).len(), 6);
    let (x, y) = (66 * TILE, 50 * TILE);
    game.order(0, Command::Unload { from: vec![ship], x, y });
    game.run(30);
    assert_eq!(game.world.guests_of(ship).len(), 0);
    for man in men {
        let (x, _) = at(&game, man);
        assert!((64..=70).contains(&x), "mendarat di kolom {x}");
    }
}

#[test]
fn eko_4_everyone_boards_a_ship_that_lies_behind_its_dock() {
    for (x, y) in [(41, 31), (40, 29), (41, 34), (44, 32)] {
        let mut game = strait();
        harbour_town(&mut game);
        // Dermaga menutup pantai di depan kapal, seperti kapal yang baru selesai dibuat.
        game.place(0, BuildingKind::Dock, 37, 30);
        let ship = unit(&mut game, "transport-ship", 0, x, y);
        let men: Vec<EntityId> =
            (0..12).map(|index| unit(&mut game, "worker", 0, 33 + index % 3, 30 + index / 3)).collect();
        game.order(0, Command::Board { units: men, into: ship, queued: false });
        game.run(20);
        assert_eq!(game.world.guests_of(ship).len(), 12, "kapal di {x}, {y}, sekarang {:?}", at(&game, ship));
    }
}

/// Satu petak daratan menjorok ke laut, terkurung dermaga.
fn walled_in_harbour() -> (Game, EntityId) {
    let mut game = strait();
    harbour_town(&mut game);
    sea(&mut game, 40, 29, Terrain::Grass);
    game.place(0, BuildingKind::Dock, 37, 30);
    let ship = unit(&mut game, "transport-ship", 0, 41, 30);
    (game, ship)
}

#[test]
fn eko_4_nobody_waits_at_a_beach_that_cannot_be_reached() {
    let (mut game, ship) = walled_in_harbour();
    let men: Vec<EntityId> =
        (0..12).map(|index| unit(&mut game, "worker", 0, 33 + index % 3, 30 + index / 3)).collect();
    // Menutup jalan lewat utara, jadi petak yang menjorok itu tidak punya jalan masuk.
    game.place(0, BuildingKind::House, 38, 28);
    game.order(0, Command::Board { units: men, into: ship, queued: false });
    game.run(25);
    assert_eq!(game.world.guests_of(ship).len(), 12);
    // Turunnya juga di tempat yang lapang, bukan satu orang di petak yang terkurung.
    game.order(0, Command::Unload { from: vec![ship], x: -1, y: -1 });
    game.run(2);
    assert!(game.world.guests_of(ship).is_empty());
}

#[test]
fn eko_4_moving_a_loaded_transport_onto_land_unloads_it() {
    let mut game = strait();
    let ship = unit(&mut game, "transport-ship", 0, 40, 50);
    let man = unit(&mut game, "swordsman", 0, 39, 50);
    game.order(0, Command::Board { units: vec![man], into: ship, queued: false });
    game.run(5);
    // Di tengah laut tidak ada tempat turun, jadi muatannya tetap di dalam.
    sail(&mut game, 0, ship, (52, 50));
    game.run(15);
    game.order(0, Command::Unload { from: vec![ship], x: -1, y: -1 });
    game.run(2);
    assert_eq!(game.world.guests_of(ship), [man]);
    sail(&mut game, 0, ship, (75, 50));
    game.run(20);
    assert!(game.world.guests_of(ship).is_empty());
    assert!(at(&game, man).0 >= 64);
}

#[test]
fn eko_4_soldiers_sink_with_their_transport() {
    let mut game = strait();
    let ship = unit(&mut game, "transport-ship", 0, 40, 50);
    let man = unit(&mut game, "swordsman", 0, 39, 50);
    game.order(0, Command::Board { units: vec![man], into: ship, queued: false });
    game.run(5);
    let cannon = game.world.data().unit_index("cannon").unwrap();
    game.world.shoot(ship, 100_000, cannon);
    game.run(1);
    assert!(game.world.position(ship).is_none() && game.world.position(man).is_none());
}

#[test]
fn eko_4_ships_do_not_board_other_ships_or_buildings() {
    let mut game = strait();
    let (ship, boat) = (unit(&mut game, "transport-ship", 0, 41, 50), unit(&mut game, "fishing-boat", 0, 42, 50));
    game.order(0, Command::Board { units: vec![boat], into: ship, queued: false });
    game.run(5);
    assert!(game.world.guests_of(ship).is_empty());
}

#[test]
fn eko_1_bridge_carries_soldiers_and_lets_ships_pass() {
    let mut game = Game::rich();
    game.world.set_age(0, 3);
    // Sungai lima petak di timur kota.
    (0..96).for_each(|y| (28..33).for_each(|x| sea(&mut game, x, y, Terrain::Deep)));
    game.world.step();
    let builders = game.workers(0, 4, 24, 21);
    for x in 28..33 {
        assert!(game.world.can_place(0, BuildingKind::Bridge, x, 21));
        let build =
            Command::Build { units: builders.clone(), kind: BuildingKind::Bridge, x: x as u16, y: 21, queued: x > 28 };
        game.order(0, build);
    }
    let soldier = unit(&mut game, "swordsman", 0, 26, 24);
    game.run(60);
    let spans = game.world.building_ids(0, Some(BuildingKind::Bridge));
    assert!(spans.len() == 5 && spans.iter().all(|span| game.world.is_finished(*span)));
    sail(&mut game, 0, soldier, (36, 21));
    game.run(20);
    assert_eq!(at(&game, soldier), (36, 21));
    let raft = unit(&mut game, "raft", 0, 30, 10);
    sail(&mut game, 0, raft, (30, 40));
    game.run(30);
    assert_eq!(at(&game, raft), (30, 40), "kapal lewat di bawah jembatan");
    // Jembatan putus, jadi tidak ada jalan pulang.
    game.world.hurt_building(spans[2], 100_000);
    sail(&mut game, 0, soldier, (26, 24));
    game.run(20);
    assert!(at(&game, soldier).0 > 30);
}

#[test]
fn eko_1_bridge_must_touch_land_or_another_bridge() {
    let mut game = strait();
    game.world.set_age(0, 3);
    harbour_town(&mut game);
    assert!(game.world.can_place(0, BuildingKind::Bridge, 40, 22));
    assert!(!game.world.can_place(0, BuildingKind::Bridge, 41, 22));
    assert!(!game.world.can_place(0, BuildingKind::Bridge, 38, 22), "tidak di daratan");
}

#[test]
fn eko_1_offshore_platform_gives_energy_from_deep_water() {
    let mut game = strait();
    game.world.set_age(0, 8);
    harbour_town(&mut game);
    let fits = |game: &Game, x| game.world.can_place(0, BuildingKind::OffshorePlatform, x, 22);
    assert!(fits(&game, 42) && !fits(&game, 40), "hanya di laut dalam");
    assert!(!fits(&game, 48), "terlalu jauh dari pantai untuk pekerja");
    let crew = game.workers(0, 3, 37, 21);
    let build = Command::Build { units: crew, kind: BuildingKind::OffshorePlatform, x: 42, y: 22, queued: false };
    game.order(0, build);
    game.run(60);
    assert!(game.income(0, Resource::Energy) > 0);
}

#[test]
fn tmp_1_swordsmen_ignore_ships_they_cannot_reach() {
    let mut game = strait();
    let man = unit(&mut game, "swordsman", 0, 36, 60);
    let galley = unit(&mut game, "galley", 1, 45, 60);
    let full = game.world.hit_points(man).unwrap();
    game.order(1, Command::Move { units: vec![galley], x: 42 * TILE, y: 60 * TILE, attack: true, queued: false });
    game.run(12);
    assert!(game.world.hit_points(man).is_none_or(|hp| hp < full), "galai menembak ke darat");
    if game.world.position(man).is_some() {
        assert_eq!(at(&game, man).0, 36, "tidak berlari ke pantai");
    }
}

#[test]
fn tmp_1_archers_fight_ships_in_range() {
    let mut game = strait();
    let galley = unit(&mut game, "galley", 1, 42, 60);
    let full = game.world.hit_points(galley).unwrap();
    (0..5).for_each(|index| {
        unit(&mut game, "composite-archer", 0, 38, 58 + index);
    });
    game.run(2);
    assert!(game.world.hit_points(galley).unwrap() < full);
}

#[test]
fn zmn_2_small_warships_wait_for_deep_water_before_they_grow() {
    let mut game = strait();
    game.world.set_age(0, 4);
    let dock = game.place(0, BuildingKind::Dock, 37, 25);
    game.world.set_age(0, 5);
    let (near, deep) = (unit(&mut game, "sailing-warship", 0, 40, 29), unit(&mut game, "sailing-warship", 0, 45, 29));
    let galleon = game.world.data().unit_index("galleon");
    harbour_town(&mut game);
    game.order(0, Command::Upgrade { building: dock, class: kala_data::UnitClass::Nav });
    game.run(45);
    assert_ne!(game.world.kind_of(near), galleon, "galiung tidak muat di perairan dangkal");
    assert_eq!(game.world.kind_of(deep), galleon);
}

#[test]
fn zmn_2_submarines_are_an_extra_choice_not_an_upgrade() {
    let mut game = strait();
    game.world.set_age(0, 9);
    game.place(0, BuildingKind::Dock, 37, 22);
    let index = |name| game.world.data().unit_index(name).unwrap();
    let (stealth, submarine) = (index("stealth-ship"), index("submarine"));
    let choices = game.world.trainable(0, BuildingKind::Dock);
    assert!(choices.contains(&stealth) && choices.contains(&submarine));
    let boat = game.unit(submarine, 0, 45, 24);
    game.world.set_age(0, 10);
    game.run(30);
    assert_eq!(game.world.kind_of(boat), Some(submarine));
}

#[test]
fn eko_18_ships_are_not_worn_down_by_enemy_territory() {
    let mut game = strait();
    game.world.set_age(1, 6);
    let raft = unit(&mut game, "raft", 0, 62, 85);
    let full = game.world.hit_points(raft);
    game.run(30);
    assert_eq!(game.world.hit_points(raft), full);
}

#[test]
fn eko_19_ships_do_not_hold_a_fallen_city() {
    let mut game = strait();
    // Kota pemain 1 di tepi laut, dengan kapal perangnya di air dangkal di sebelahnya.
    let city = game.place(1, BuildingKind::TownCenter, 65, 45);
    let _guard = unit(&mut game, "raft", 1, 63, 46);
    game.world.hurt_building(city, 100_000);
    assert_eq!(game.world.building_health(city), Some(0));
    let soldiers: Vec<EntityId> = (0..8).map(|step| unit(&mut game, "swordsman", 0, 70, 43 + step)).collect();
    game.run(16);
    assert!(soldiers.iter().any(|id| game.world.hit_points(*id).is_some()), "masih ada infanteri di kota");
    assert_eq!(game.world.owner(city), Some(0), "kapal tidak menahan kota");
}
