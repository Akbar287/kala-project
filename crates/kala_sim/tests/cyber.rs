#![allow(clippy::unwrap_used, reason = "test")]
//! Serangan dan pertahanan siber (`ZAI-2`, `ZAI-4`), diuji lewat laga sungguhan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Button, Command, Cost, EntityId, PointMode, Stance, TILE, UnitClass};
use kala_sim::Event;

/// Nomor program di `ai.ron`.
const SHIELD: u8 = 3;
const STRIKE: u8 = 4;

/// Pemain 0 dan 1 di zaman 10, masing-masing dengan pusat data. Program ini sudah menyala.
fn future(mut game: Game, programs: &[(u8, u8)]) -> Game {
    let plenty = Cost { food: 9000, wood: 9000, mineral: 9000, wealth: 9000, knowledge: 9000, energy: 90_000 };
    for player in 0..2 {
        game.world.grant(player, &plenty);
        game.world.set_age(player, 10);
    }
    for index in 0..3 {
        game.place(0, BuildingKind::DataCenter, 10 + index * 4, 10);
        game.place(1, BuildingKind::DataCenter, 64 + index * 4, 80);
    }
    game.run(1);
    for (player, program) in programs {
        game.order(*player, Command::Program { program: *program, on: true });
    }
    game.run(21);
    game
}

fn line(game: &Game, class: UnitClass, age: u8) -> u8 {
    game.world.data().unit_in_line(class, age).unwrap()
}

/// Barisan lawan yang diam di sekitar petak ini.
fn rivals(game: &mut Game, classes: &[(UnitClass, u8)], x: i32, y: i32) -> Vec<EntityId> {
    let units: Vec<EntityId> = classes
        .iter()
        .enumerate()
        .map(|(index, (class, age))| game.unit(line(game, *class, *age), 1, x + 2 * index as i32, y))
        .collect();
    game.order(1, Command::Stance { units: units.clone(), stance: Stance::HoldFire });
    units
}

fn strike_button(game: &Game) -> Option<Button> {
    let controls = game.world.panel(0, &[]).console.unwrap().controls;
    controls.into_iter().find(|button| button.key == "action-strike")
}

fn strike(game: &mut Game, x: i32, y: i32) {
    game.order(0, Command::CyberStrike { x: x * TILE, y: y * TILE });
}

fn is_down(game: &Game, player: u8, id: EntityId) -> bool {
    game.shown(player, id).stunned > 0
}

/// Berapa tick unit ini lumpuh setelah diserang di tempatnya.
fn ticks_down(game: &mut Game, target: EntityId) -> i32 {
    let (x, y) = game.world.position(target).unwrap();
    game.order(0, Command::CyberStrike { x, y });
    let mut ticks = 0;
    while is_down(game, 1, target) {
        game.world.step();
        ticks += 1;
    }
    ticks
}

#[test]
fn zai_4_a_cyber_strike_stops_only_autonomous_units() {
    let mut game = future(Game::rich(), &[(0, STRIKE)]);
    let crowd =
        [(UnitClass::Cav, 10), (UnitClass::Sge, 10), (UnitClass::Inf, 10), (UnitClass::Rng, 10), (UnitClass::Cav, 9)];
    let near = rivals(&mut game, &crowd, 44, 50);
    let far = rivals(&mut game, &[(UnitClass::Cav, 10)], 44, 62);
    let button = strike_button(&game).unwrap();
    assert_eq!((button.enabled, button.mode), (true, Some(PointMode::Strike)));
    // Klik di peta menjadi perintahnya, tanpa memilih unit apa pun.
    let click = game.world.point(0, &[], PointMode::Strike, 0, (47 * TILE, 50 * TILE), EntityId(u32::MAX), false);
    assert_eq!(click, Some(Command::CyberStrike { x: 47 * TILE, y: 50 * TILE }));
    strike(&mut game, 47, 50);
    let down: Vec<bool> = near.iter().map(|id| is_down(&game, 1, *id)).collect();
    assert_eq!(down, [true, true, false, false, false], "Eksoskeleton, Operator Drone, dan unit lama tetap bergerak");
    assert!(!is_down(&game, 1, far[0]), "di luar enam petak");
    // Yang lumpuh tidak bergerak dan tidak menyerang.
    let before = game.world.position(near[0]).unwrap();
    let away = Command::Move { units: near.clone(), x: 80 * TILE, y: 50 * TILE, attack: false, queued: false };
    game.order(1, away);
    game.run(6);
    assert_eq!(game.world.position(near[0]).unwrap(), before);
    assert_ne!(game.world.position(near[4]).unwrap().0, 52 * TILE + 512);
    game.run(3);
    assert!(!is_down(&game, 1, near[0]));
    game.run(3);
    assert_ne!(game.world.position(near[0]).unwrap(), before, "perintahnya dilanjutkan setelah pulih");
    // Jeda 90 detik.
    let wait = strike_button(&game).unwrap();
    assert!(!wait.enabled && (76..=80).contains(&wait.seconds), "{} detik lagi", wait.seconds);
    strike(&mut game, 44, 62);
    assert!(!is_down(&game, 1, far[0]));
    game.run(80);
    strike(&mut game, 44, 62);
    assert!(is_down(&game, 1, far[0]));
}

#[test]
fn zai_4_a_strike_needs_its_program_and_a_visible_place() {
    let mut game = future(Game::rich(), &[]);
    let tank = rivals(&mut game, &[(UnitClass::Cav, 10)], 44, 50)[0];
    assert!(strike_button(&game).is_none());
    strike(&mut game, 44, 50);
    assert!(!is_down(&game, 1, tank));
    let mut game = future(Game::rich(), &[(0, STRIKE)]);
    let tank = rivals(&mut game, &[(UnitClass::Cav, 10)], 44, 50)[0];
    game.world.enable_fog();
    game.run(1);
    strike(&mut game, 44, 50);
    assert!(!is_down(&game, 1, tank), "tempatnya tidak terlihat");
    game.unit(line(&game, UnitClass::Inf, 10), 0, 40, 50);
    game.run(1);
    strike(&mut game, 44, 50);
    assert!(is_down(&game, 1, tank));
}

#[test]
fn zai_2_cyber_defense_shortens_and_blocks_attacks() {
    // Tanpa pertahanan 8 detik, dengan Pusat Siber 20% lebih singkat.
    let mut game = future(Game::rich(), &[(0, STRIKE)]);
    let tank = rivals(&mut game, &[(UnitClass::Cav, 10)], 44, 50)[0];
    let plain = ticks_down(&mut game, tank);
    assert!((plain - 80).abs() <= 1, "{plain}");
    game.place(1, BuildingKind::CyberCenter, 74, 60);
    game.run(91);
    let centre = ticks_down(&mut game, tank);
    assert!((centre - 64).abs() <= 1, "{centre}");

    // Pertahanan Siber menangkal yang pertama, lalu memendekkan yang berikutnya 40%.
    let mut game = future(Game::rich(), &[(0, STRIKE), (1, SHIELD)]);
    let tank = rivals(&mut game, &[(UnitClass::Cav, 10)], 44, 50)[0];
    assert!(ticks_down(&mut game, tank) == 0);
    let blocked = game.world.events().iter().any(|event| matches!(event, Event::Warded { player: 1, .. }));
    assert!(blocked, "yang diserang diberi tahu");
    game.run(91);
    // Tangkisannya siap lagi setelah 60 detik, jadi serangan tiap 90 detik selalu tertangkal.
    assert!(ticks_down(&mut game, tank) == 0);

    // Bangsa yang tahan siber: 40% + 20% + 30% dibatasi 80%.
    let mut game = future(Game::rival_nation("(effect: CyberResist(percent: 90))"), &[(0, STRIKE)]);
    let tank = rivals(&mut game, &[(UnitClass::Cav, 10)], 44, 50)[0];
    let least = ticks_down(&mut game, tank);
    assert!((least - 16).abs() <= 1, "{least}");
}

#[test]
fn zai_4_a_cyber_team_shuts_down_powered_buildings_from_afar() {
    let mut game = future(Game::rich(), &[]);
    let team = game.unit(game.kind("cyber-team"), 0, 50, 50);
    let plant = game.place(1, BuildingKind::SolarFarm, 60, 49);
    let barracks = game.place(1, BuildingKind::Barracks, 60, 56);
    let point = |game: &Game, target: EntityId| {
        game.world.point(0, &[team], PointMode::Smart, 0, (61 * TILE, 50 * TILE), target, false)
    };
    assert_eq!(point(&game, plant), Some(Command::Sabotage { units: vec![team], target: plant, queued: false }));
    assert!(!matches!(point(&game, barracks), Some(Command::Sabotage { .. })), "barak tidak bergantung pada jaringan");
    game.order(0, Command::Sabotage { units: vec![team], target: barracks, queued: false });
    game.run(12);
    assert_eq!(game.shown(1, barracks).halted, None);
    game.order(0, Command::Sabotage { units: vec![team], target: plant, queued: false });
    let mut seconds = 0;
    while game.shown(1, plant).halted.is_none() && seconds < 20 {
        game.run(1);
        seconds += 1;
    }
    let away = (game.world.position(team).unwrap().0 - 60 * TILE).abs();
    assert!((4 * TILE..=7 * TILE).contains(&away), "melumpuhkan dari jarak {} petak", away / TILE);
    let mut halted = 0;
    while game.shown(1, plant).halted.is_some() {
        game.run(1);
        halted += 1;
    }
    assert!((14..=15).contains(&halted), "lumpuh {halted} detik");
    // Dilatih di Pusat Siber.
    game.place(0, BuildingKind::CyberCenter, 26, 26);
    let kind = game.kind("cyber-team");
    assert!(game.world.trainable(0, BuildingKind::CyberCenter).contains(&kind));
    assert!(!game.world.trainable(0, BuildingKind::TownCenter).contains(&kind));
}

#[test]
fn zai_4_an_attack_order_continues_after_recovering() {
    let mut game = future(Game::rich(), &[(0, STRIKE)]);
    let wall = game.place(0, BuildingKind::Barracks, 50, 50);
    let tank = game.unit(line(&game, UnitClass::Cav, 10), 1, 57, 51);
    game.order(1, Command::Attack { units: vec![tank], target: wall, queued: false });
    game.run(6);
    let hurt = game.world.building_health(wall).unwrap();
    let (x, y) = game.world.position(tank).unwrap();
    game.order(0, Command::CyberStrike { x, y });
    assert!(is_down(&game, 1, tank));
    game.run(1);
    let paused = game.world.building_health(wall).unwrap();
    assert!(paused < game.world.building_health(game.town(0)).unwrap() && hurt >= paused);
    game.run(7);
    assert_eq!(game.world.building_health(wall).unwrap(), paused, "yang lumpuh tidak menyerang");
    game.run(6);
    assert!(game.world.building_health(wall).unwrap() < paused, "serangannya dilanjutkan setelah pulih");
}
