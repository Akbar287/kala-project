#![allow(clippy::unwrap_used)]
//! Udara (`TMP-3`, `TMP-10`, §3.3, §4.5): pesawat, antiudara, Kapal Induk, pasukan payung, dan satelit.

mod common;

use common::Game;
use kala_data::{
    BuildingKind, Command, Cost, Deposit, EntityId, GameData, Missile, PointMode, Scenario, Stance, TILE, Terrain,
    Travel,
};
use kala_sim::{Event, World};

fn modern(age: u8) -> Game {
    prepare(Game::rich(), age)
}

fn prepare(mut game: Game, age: u8) -> Game {
    game.world.grant(0, &Cost { energy: 5000, ..Cost::default() });
    (0..2).for_each(|player| game.world.set_age(player, age));
    game
}

fn kind(world: &World, id: &str) -> u8 {
    world.data().unit_index(id).unwrap()
}

fn unit(game: &mut Game, id: &str, player: u8, x: i32, y: i32) -> EntityId {
    let kind = kind(&game.world, id);
    game.unit(kind, player, x, y)
}

fn go(game: &mut Game, id: EntityId, (x, y): (i32, i32)) {
    let (x, y) = (x * TILE + 512, y * TILE + 512);
    game.order(0, Command::Move { units: vec![id], x, y, attack: false, queued: false });
}

fn at(game: &Game, id: EntityId) -> (i32, i32) {
    let (x, y) = game.world.position(id).unwrap();
    (x / TILE, y / TILE)
}

fn hold_fire(game: &mut Game, player: u8, unit: EntityId) {
    game.order(player, Command::Stance { units: vec![unit], stance: Stance::HoldFire });
}

/// Sisa HP sasaran setelah diserang satu unit selama beberapa detik.
fn after_attack(attacker: &str, target: &str, seconds: u32) -> (i32, i32) {
    let mut game = modern(10);
    let target = unit(&mut game, target, 1, 45, 45);
    hold_fire(&mut game, 1, target);
    let attacker = unit(&mut game, attacker, 0, 45, 47);
    let before = game.world.hit_points(target).unwrap();
    game.order(0, Command::Attack { units: vec![attacker], target, queued: false });
    game.run(seconds);
    (before, game.world.hit_points(target).unwrap_or(0))
}

#[test]
fn tmp_3_only_some_units_can_hit_aircraft() {
    for (attacker, hits) in [
        ("rifle-infantry", false),
        ("exo-infantry", false),
        ("sharpshooter", false),
        ("machine-gun-squad", true),
        ("precision-shooter", true),
        ("anti-tank-team", false),
        ("missile-team", true),
        ("main-battle-tank", false),
        ("rocket-launcher", false),
        ("fighter", true),
        ("helicopter", true),
        ("bomber", false),
    ] {
        let (before, after) = after_attack(attacker, "drone-swarm", 6);
        assert_eq!(after < before, hits, "{attacker}: {before} menjadi {after}");
    }
}

#[test]
fn tmp_3_warships_hit_aircraft_from_age_8() {
    for (ship, hits) in [("ironclad", false), ("destroyer", true), ("uncrewed-ship", true)] {
        let mut game = modern(10);
        (40..60).for_each(|y| {
            (40..60).for_each(|x| {
                let cell = game.world.map().cell(x, y).unwrap();
                game.world.set_terrain(cell, Terrain::Deep);
            });
        });
        game.world.step();
        let plane = unit(&mut game, "fighter", 1, 48, 50);
        hold_fire(&mut game, 1, plane);
        unit(&mut game, ship, 0, 52, 50);
        let before = game.world.hit_points(plane).unwrap();
        game.run(5);
        assert_eq!(game.world.hit_points(plane).unwrap_or(0) < before, hits, "{ship}");
    }
}

#[test]
fn tmp_3_towers_hit_aircraft_from_age_8() {
    for (age, hits) in [(7, false), (8, true)] {
        let mut game = modern(age);
        game.place(0, BuildingKind::Tower, 26, 20);
        let plane = unit(&mut game, "fighter", 1, 29, 21);
        hold_fire(&mut game, 1, plane);
        let before = game.world.hit_points(plane).unwrap();
        game.run(5);
        assert_eq!(game.world.hit_points(plane).unwrap_or(0) < before, hits, "zaman {age}");
    }
    // Balai Kota tidak menembak ke udara di zaman mana pun.
    let mut game = modern(10);
    let plane = unit(&mut game, "fighter", 1, 22, 25);
    hold_fire(&mut game, 1, plane);
    let before = game.world.hit_points(plane).unwrap();
    game.run(5);
    assert_eq!(game.world.hit_points(plane), Some(before));
}

/// HP yang hilang dari satu pesawat musuh setelah lima detik di dekat satu bangunan.
fn shot_down(by: BuildingKind, target: &str, shielded: bool) -> i32 {
    let mut game = modern(10);
    game.place(0, by, 26, 20);
    if shielded {
        let shield = game.world.data().techs.iter().position(|tech| tech.id == "drone-shield").unwrap();
        game.world.learn(0, shield as u8);
    }
    let plane = unit(&mut game, target, 1, 31, 21);
    hold_fire(&mut game, 1, plane);
    let before = game.world.hit_points(plane).unwrap();
    game.run(2);
    before - game.world.hit_points(plane).unwrap_or(0)
}

/// Perisai Drone §4.6: menara dan benteng +100% serangan ke drone. Benteng, yang biasanya tidak
/// menembak ke udara, jadi bisa menembak drone.
#[test]
fn eko_22_drone_shield_guards_towers_and_fortresses() {
    let (plain, shielded) =
        (shot_down(BuildingKind::Tower, "drone-swarm", false), shot_down(BuildingKind::Tower, "drone-swarm", true));
    assert!(plain > 0 && shielded >= plain * 2, "menara: {plain} lalu {shielded}");
    assert_eq!(shot_down(BuildingKind::Fortress, "drone-swarm", false), 0);
    assert!(shot_down(BuildingKind::Fortress, "drone-swarm", true) > 0, "benteng menembak drone");
    let planes = |shielded| shot_down(BuildingKind::Tower, "fighter", shielded);
    assert_eq!(planes(true), planes(false), "pesawat biasa tidak terpengaruh");
    assert_eq!(shot_down(BuildingKind::Fortress, "fighter", true), 0);
    assert_eq!(shot_down(BuildingKind::TownCenter, "drone-swarm", true), 0, "Balai Kota tidak ikut");
}

#[test]
fn tmp_3_units_without_antiair_ignore_aircraft() {
    let mut game = modern(8);
    let soldier = unit(&mut game, "assault-infantry", 0, 45, 45);
    let plane = unit(&mut game, "observation-balloon", 1, 45, 49);
    game.run(6);
    assert_eq!(at(&game, soldier), (45, 45), "infanteri mengejar balon");
    assert!(game.world.hit_points(plane).is_some());
    // Perintah serang langsung juga diabaikan, bukan membuat unit berlari di bawah pesawat.
    game.order(0, Command::Attack { units: vec![soldier], target: plane, queued: false });
    game.run(4);
    assert_eq!(at(&game, soldier), (45, 45));
}

#[test]
fn tmp_3_splash_stays_on_its_own_level() {
    let mut game = modern(9);
    let below = unit(&mut game, "clubman", 1, 45, 45);
    let above = unit(&mut game, "fighter", 1, 45, 45);
    let bystander = unit(&mut game, "clubman", 1, 46, 45);
    [below, above, bystander].into_iter().for_each(|id| hold_fire(&mut game, 1, id));
    let gun = unit(&mut game, "howitzer", 0, 45, 53);
    let before = game.world.hit_points(above).unwrap();
    game.order(0, Command::Attack { units: vec![gun], target: below, queued: false });
    game.run(8);
    assert!(game.world.hit_points(below).is_none(), "sasarannya sendiri kena");
    assert_eq!(game.world.hit_points(above), Some(before), "pesawat di atasnya tidak kena");
}

#[test]
fn tek_7_aircraft_cross_water_rocks_and_walls() {
    let mut game = modern(8);
    for y in 0..96 {
        for x in 40..50 {
            let cell = game.world.map().cell(x, y).unwrap();
            game.world.set_terrain(cell, Terrain::Deep);
        }
    }
    (0..90).for_each(|y| {
        game.place(0, BuildingKind::Wall, 38, y);
    });
    for y in 40..60 {
        let cell = game.world.map().cell(54, y).unwrap();
        game.world.set_deposit(cell, Some(Deposit::Metal), 500);
    }
    let plane = unit(&mut game, "fighter", 0, 30, 50);
    go(&mut game, plane, (62, 50));
    // 32 petak dengan 4 petak per detik.
    game.run(8);
    assert!((60..=62).contains(&at(&game, plane).0), "sampai di {:?}", at(&game, plane));
}

#[test]
fn eko_19_aircraft_neither_hold_nor_take_a_city() {
    let mut game = modern(8);
    let city = game.world.building_ids(1, Some(BuildingKind::TownCenter))[0];
    game.world.hurt_building(city, 1_000_000);
    // Pesawat pemilik kota tidak menahannya.
    unit(&mut game, "fighter", 1, 72, 75);
    let plane = unit(&mut game, "bomber", 0, 70, 75);
    hold_fire(&mut game, 0, plane);
    game.run(17);
    assert_eq!(game.world.owner(city), Some(1), "pesawat tidak merebut");
    let men: Vec<EntityId> = (0..6).map(|index| unit(&mut game, "assault-infantry", 0, 68 + index, 75)).collect();
    men.into_iter().for_each(|man| hold_fire(&mut game, 0, man));
    game.run(17);
    assert_eq!(game.world.owner(city), Some(0));
}

#[test]
fn eko_18_aircraft_do_not_wear_down() {
    let mut game = modern(8);
    let plane = unit(&mut game, "observation-balloon", 0, 76, 80);
    let before = game.world.hit_points(plane).unwrap();
    game.run(30);
    assert_eq!(game.world.hit_points(plane), Some(before));
}

#[test]
fn eko_4_carrier_stores_and_repairs_aircraft() {
    let mut game = modern(9);
    (0..96).for_each(|y| {
        (40..64).for_each(|x| {
            let cell = game.world.map().cell(x, y).unwrap();
            game.world.set_terrain(cell, Terrain::Deep);
        });
    });
    game.world.step();
    let carrier = unit(&mut game, "aircraft-carrier", 0, 52, 50);
    let planes: Vec<EntityId> = (0..5).map(|index| unit(&mut game, "fighter", 0, 30, 46 + index)).collect();
    let man = unit(&mut game, "assault-infantry", 0, 38, 50);
    game.world.hurt_unit(planes[0], 200);
    let hurt = game.world.hit_points(planes[0]).unwrap();
    let mut all = planes.clone();
    all.push(man);
    game.order(0, Command::Board { units: all, into: carrier, queued: false });
    game.run(14);
    // Empat pesawat memenuhi 12 tempat, dan infanteri tidak diterima.
    assert_eq!(game.world.guests_of(carrier).len(), 4);
    assert!(!game.world.guests_of(carrier).contains(&man));
    let inside = game.world.guests_of(carrier);
    if inside.contains(&planes[0]) {
        assert!(game.world.hit_points(planes[0]).unwrap() > hurt, "diperbaiki di dalam");
    }
    // Turun di tengah laut: pesawat tidak butuh daratan.
    game.order(0, Command::Unload { from: vec![carrier], x: -1, y: -1 });
    game.run(1);
    assert!(game.world.guests_of(carrier).is_empty());
    let (x, y) = at(&game, inside[0]);
    assert!((46..58).contains(&x) && (44..57).contains(&y), "lepas landas di {x}, {y}");
}

#[test]
fn eko_4_aircraft_follow_a_moving_carrier() {
    let mut game = modern(9);
    (0..96).for_each(|y| {
        (40..64).for_each(|x| {
            let cell = game.world.map().cell(x, y).unwrap();
            game.world.set_terrain(cell, Terrain::Deep);
        });
    });
    game.world.step();
    let carrier = unit(&mut game, "aircraft-carrier", 0, 52, 20);
    let plane = unit(&mut game, "fighter", 0, 30, 20);
    go(&mut game, carrier, (52, 60));
    game.order(0, Command::Board { units: vec![plane], into: carrier, queued: false });
    game.run(12);
    assert_eq!(game.world.guests_of(carrier), [plane]);
}

#[test]
fn eko_1_air_base_trains_and_repairs_aircraft() {
    let mut game = modern(8);
    let base = game.place(0, BuildingKind::AirBase, 28, 28);
    let fighter = kind(&game.world, "fighter");
    let names = |game: &Game, building| -> Vec<String> {
        let list = game.world.trainable(0, building);
        list.into_iter().map(|unit| game.world.data().units[usize::from(unit)].id.clone()).collect()
    };
    assert_eq!(names(&game, BuildingKind::AirBase), ["assault-infantry", "fighter", "bomber"]);
    game.order(0, Command::Train { building: base, unit: fighter });
    let before = game.world.ids();
    game.run(30);
    let plane = game.world.ids().into_iter().find(|id| !before.contains(id)).unwrap();
    game.world.hurt_unit(plane, 100);
    let hurt = game.world.hit_points(plane).unwrap();
    game.run(5);
    assert!(game.world.hit_points(plane).unwrap() > hurt);
    // Balon dari Pabrik di zaman 7, lalu digantikan Drone Intai di Pangkalan Udara.
    assert!(names(&game, BuildingKind::Factory).contains(&"observation-balloon".to_owned()));
    game.world.set_age(0, 9);
    assert!(!names(&game, BuildingKind::Factory).contains(&"observation-balloon".to_owned()));
    assert!(names(&game, BuildingKind::AirBase).contains(&"recon-drone".to_owned()));
}

/// Pangkalan dengan dua pasukan payung yang siap terjun.
fn ready_to_drop() -> (Game, EntityId, Vec<EntityId>) {
    man_the_base(modern(8))
}

fn man_the_base(mut game: Game) -> (Game, EntityId, Vec<EntityId>) {
    let base = game.place(0, BuildingKind::AirBase, 28, 28);
    let trooper = kind(&game.world, "assault-infantry");
    (0..2).for_each(|_| game.order(0, Command::Train { building: base, unit: trooper }));
    game.run(30);
    let men = game.world.guests_of(base);
    assert_eq!(men.len(), 2, "menunggu di dalam pangkalan");
    (game, base, men)
}

fn drop_at(game: &mut Game, base: EntityId, (x, y): (i32, i32)) {
    game.order(0, Command::Unload { from: vec![base], x: x * TILE + 512, y: y * TILE + 512 });
}

#[test]
fn tmp_10_paratroopers_cost_half_again_as_much() {
    let game = modern(8);
    let trooper = kind(&game.world, "assault-infantry");
    let normal = game.world.unit_cost_at(0, BuildingKind::Barracks, trooper);
    let dropped = game.world.unit_cost_at(0, BuildingKind::AirBase, trooper);
    assert_eq!(dropped.food, (normal.food * 3 + 1) / 2);
    assert_eq!(dropped.mineral, (normal.mineral * 3 + 1) / 2);
}

#[test]
fn tmp_10_paratroopers_land_behind_enemy_lines() {
    let (mut game, base, men) = ready_to_drop();
    drop_at(&mut game, base, (58, 40));
    game.run(1);
    assert_eq!(game.world.guests_of(base).len(), 2, "masih terbang");
    game.run(9);
    assert!(game.world.guests_of(base).is_empty());
    for man in men {
        let (x, y) = at(&game, man);
        assert!((56..=60).contains(&x) && (38..=42).contains(&y), "mendarat di {x}, {y}");
    }
}

#[test]
fn tmp_10_paratroopers_need_range_and_sight() {
    let (mut game, base, men) = ready_to_drop();
    // Lebih dari 40 petak dari pangkalan.
    drop_at(&mut game, base, (80, 60));
    game.run(12);
    assert_eq!(game.world.guests_of(base).len(), 2, "terlalu jauh");
    // Dalam jangkauan, tetapi belum terlihat.
    game.world.enable_fog();
    game.run(1);
    drop_at(&mut game, base, (58, 40));
    game.run(12);
    assert_eq!(game.world.guests_of(base).len(), 2, "tidak terlihat");
    unit(&mut game, "observation-balloon", 0, 58, 40);
    game.run(1);
    drop_at(&mut game, base, (58, 40));
    game.run(12);
    assert!(game.world.guests_of(base).is_empty(), "balon membuka pandangan");
    assert_eq!(men.len(), 2);
}

#[test]
fn tmp_10_paratroopers_do_not_drop_into_the_sea() {
    let (mut game, base, _) = ready_to_drop();
    for y in 30..50 {
        for x in 50..66 {
            let cell = game.world.map().cell(x, y).unwrap();
            game.world.set_terrain(cell, Terrain::Deep);
        }
    }
    drop_at(&mut game, base, (58, 40));
    game.run(12);
    assert_eq!(game.world.guests_of(base).len(), 2);
}

#[test]
fn tmp_10_ordinary_infantry_cannot_board_the_planes() {
    // Kalau boleh, INF biasa dari Barak bisa diterjunkan tanpa membayar 1,5 kali lipat.
    let mut game = modern(8);
    let base = game.place(0, BuildingKind::AirBase, 28, 28);
    let man = unit(&mut game, "assault-infantry", 0, 34, 30);
    game.order(0, Command::Board { units: vec![man], into: base, queued: false });
    game.run(8);
    assert!(game.world.guests_of(base).is_empty());
}

#[test]
fn tmp_10_paratroopers_in_the_air_survive_the_loss_of_their_base() {
    let mut data = GameData::shipped();
    data.buildings.iter_mut().filter(|def| def.kind == BuildingKind::AirBase).for_each(|def| def.hp = 5);
    let mut weak = Game::with(&data);
    weak.world.grant(0, &Cost { food: 5000, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 0, energy: 0 });
    let (mut game, base, men) = man_the_base(prepare(weak, 8));
    let tank = unit(&mut game, "tank", 1, 34, 30);
    drop_at(&mut game, base, (58, 40));
    game.order(1, Command::Attack { units: vec![tank], target: base, queued: false });
    game.run(2);
    assert!(game.world.building_health(base).is_none(), "pangkalannya hancur di tengah penerbangan");
    for man in men {
        let (x, y) = at(&game, man);
        assert!((56..=60).contains(&x) && (38..=42).contains(&y), "mendarat di {x}, {y}");
    }
}

#[test]
fn tmp_10_waiting_paratroopers_can_walk_out() {
    let (mut game, base, men) = ready_to_drop();
    game.order(0, Command::Unload { from: vec![base], x: -1, y: -1 });
    game.run(1);
    assert!(game.world.guests_of(base).is_empty());
    let (x, y) = at(&game, men[0]);
    assert!((26..=34).contains(&x) && (26..=36).contains(&y), "keluar di {x}, {y}");
}

#[test]
fn eko_1_satellite_reveals_the_map_now_and_then() {
    let mut game = modern(9);
    game.world.enable_fog();
    let far = (70 * TILE, 75 * TILE);
    game.run(100);
    assert!(!game.world.sees(0, far.0, far.1));
    game.place(0, BuildingKind::SpaceCenter, 28, 28);
    let rules = game.world.data().building(BuildingKind::SpaceCenter).unwrap().satellite.unwrap();
    let mut seen = 0;
    for _ in 0..rules.every_seconds {
        game.run(1);
        seen += i32::from(game.world.sees(0, far.0, far.1));
        assert!(!game.world.sees(1, 28 * TILE, 40 * TILE), "hanya untuk pemiliknya");
    }
    assert!((seen - rules.seconds).abs() <= 1, "terlihat {seen} dari {} detik", rules.every_seconds);
}

/// Skenario ukur gabungan memang berisi ketiganya, dan mereka saling bertempur.
#[test]
fn uji_6_combined_battle_has_land_sea_and_air() {
    let data = GameData::shipped();
    let scenario = Scenario::Combined { seed: 5, map_size: 128, units: 60, players: 2 };
    let mut world = World::new(&data, &scenario);
    let count = |world: &World, travel: Travel| {
        let kinds = world.ids().into_iter().filter_map(|id| world.kind_of(id));
        kinds.filter(|kind| data.units[usize::from(*kind)].travel == travel).count()
    };
    assert_eq!([Travel::Land, Travel::Ship, Travel::Air].map(|travel| count(&world, travel)), [84, 18, 18]);
    (0..600).for_each(|_| world.step());
    assert!(world.ids().len() < 110, "tersisa {}", world.ids().len());
}

#[test]
fn tmp_10_drop_button_shows_only_while_troops_are_waiting() {
    let (mut game, base, _) = ready_to_drop();
    let button = |game: &Game| {
        let panel = game.world.panel(0, &[base]);
        panel.buttons.into_iter().find(|button| button.key == "action-drop").map(|button| button.mode)
    };
    assert_eq!(button(&game), Some(Some(PointMode::Drop)));
    let click = |game: &Game, x: i32| {
        game.world.point(0, &[base], PointMode::Drop, 0, (x * TILE, 40 * TILE), EntityId(0), false)
    };
    assert!(matches!(click(&game, 58), Some(Command::Unload { .. })));
    assert_eq!(click(&game, 90), None, "terlalu jauh, jadi HUD bisa memberi tahu pemain");
    drop_at(&mut game, base, (58, 40));
    assert_eq!(button(&game), None, "semuanya sudah terbang");
}

#[test]
fn eko_1_satellite_pass_is_announced_once() {
    let mut game = modern(9);
    game.place(0, BuildingKind::SpaceCenter, 28, 28);
    let every = game.world.data().building(BuildingKind::SpaceCenter).unwrap().satellite.unwrap().every_seconds;
    let mut heard = [0; 2];
    for _ in 0..every * 10 {
        game.world.step();
        for player in 0..2 {
            let alerts = game.world.alerts(player);
            heard[usize::from(player)] += alerts.iter().filter(|alert| alert.key == "alert-satellite").count();
        }
    }
    assert_eq!(heard, [1, 0]);
}

/// Bom jatuh dari dekat, tetapi tetap harus terlihat pemain.
#[test]
fn tmp_3_falling_bombs_are_announced() {
    let mut game = modern(8);
    let target = unit(&mut game, "rifle-infantry", 1, 45, 45);
    let bomber = unit(&mut game, "bomber", 0, 45, 49);
    game.order(0, Command::Attack { units: vec![bomber], target, queued: false });
    let mut bombs = 0;
    for _ in 0..60 {
        game.world.step();
        let dropped = |event: &&Event| matches!(event, Event::Shot { missile: Missile::Bomb, high: [true, false], .. });
        bombs += game.world.events().iter().filter(dropped).count();
    }
    assert!(bombs >= 1);
}
