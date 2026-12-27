#![allow(clippy::unwrap_used, reason = "test")]
//! Senjata strategis (`TMP-8`), Jam Krisis, dan AI Liar (`ZAI-9`), diuji lewat laga sungguhan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Button, Command, Cost, EntityId, PointMode, Resource, Snapshot, TILE, UnitClass};
use kala_sim::{Ending, Event};

const PRICE: i32 = 1500;

/// Semua pemain di zaman ini, kaya, dan pemain 0 punya Pangkalan Udara. Jam Krisis menyala.
fn crisis(age: u8) -> Game {
    let mut game = Game::rich();
    let plenty = Cost { food: 9000, wood: 9000, mineral: 9000, wealth: 9000, knowledge: 9000, energy: 20_000 };
    for player in 0..3 {
        game.world.grant(player, &plenty);
        game.world.set_age(player, age);
    }
    game.world.enable_crisis();
    game.place(0, BuildingKind::AirBase, 28, 28);
    game.run(1);
    game
}

fn base(game: &Game) -> EntityId {
    game.world.building_ids(0, Some(BuildingKind::AirBase))[0]
}

fn button(game: &Game) -> Option<Button> {
    let buttons = game.world.panel(0, &[base(game)]).buttons;
    buttons.into_iter().find(|button| button.key == "action-launch")
}

fn launch(game: &mut Game, player: u8, x: i32, y: i32) {
    game.order(player, Command::Launch { x: x * TILE, y: y * TILE });
}

fn clock(game: &Game) -> i32 {
    game.world.crisis_clock().unwrap()
}

/// Menaikkan Jam Krisis sebanyak ini lewat Insiden pemain 2.
fn incidents(game: &mut Game, count: i32) {
    (0..count).for_each(|_| game.world.cause_incident(2));
    game.run(1);
}

fn wild(game: &Game) -> Vec<EntityId> {
    let rogue = game.world.player_count() + 1;
    game.world.ids().into_iter().filter(|id| game.world.owner(*id) == Some(rogue)).collect()
}

#[test]
fn tmp_8_a_strategic_weapon_warns_everyone_and_then_strikes() {
    let mut game = crisis(8);
    let soldier = game.world.data().unit_in_line(UnitClass::Inf, 8).unwrap();
    let units: Vec<EntityId> = [50, 54, 57].map(|x| game.unit(soldier, 1, x, 50)).to_vec();
    let barracks = game.place(1, BuildingKind::Barracks, 49, 46);
    let distant = game.place(1, BuildingKind::Barracks, 49, 58);
    let full = game.hp(units[1]);
    let walls = game.world.building_health(barracks).unwrap();

    let ready = button(&game).unwrap();
    assert_eq!((ready.enabled, ready.mode, ready.radius), (true, Some(PointMode::Launch), Some(5)));
    let price: Vec<(&str, i32)> = ready.cost.iter().map(|cost| (cost.id, cost.value)).collect();
    assert_eq!(price, [("mineral", PRICE), ("energy", PRICE)]);
    let at = (50 * TILE + 512, 50 * TILE + 512);
    let click = game.world.point(0, &[base(&game)], PointMode::Launch, 0, at, EntityId(u32::MAX), false);
    assert_eq!(click, Some(Command::Launch { x: at.0, y: at.1 }));

    let before = [Resource::Mineral, Resource::Energy].map(|good| game.stock(0, good));
    game.order(0, click.unwrap());
    let after = [Resource::Mineral, Resource::Energy].map(|good| game.stock(0, good));
    assert_eq!([before[0] - after[0], before[1] - after[1]], [PRICE; 2]);
    assert!(game.world.events().iter().any(|event| matches!(event, Event::Launched { by: 0, .. })));
    // Semua pemain melihat tempat dan sisa waktunya, juga yang tidak ikut diserang.
    for player in 0..3 {
        let panel = game.world.panel(player, &[]);
        let warning = panel.countdowns.iter().find(|count| count.key == "count-weapon").unwrap();
        assert_eq!((warning.player, warning.at), (Some(0), Some([at.0, at.1])));
        assert!((14..=15).contains(&warning.seconds), "{}", warning.seconds);
    }
    assert_eq!(clock(&game), 2);
    // Jeda tiga menit.
    let wait = button(&game).unwrap();
    assert!(!wait.enabled && (178..=180).contains(&wait.seconds), "{}", wait.seconds);
    launch(&mut game, 0, 30, 60);
    assert_eq!(clock(&game), 2);

    game.run(14);
    assert_eq!(game.hp(units[0]), full, "belum jatuh");
    game.run(2);
    assert_eq!(game.hp(units[0]), 0, "yang di pusatnya hancur");
    let edge = game.hp(units[1]);
    assert!(edge > 0 && edge < full * 8 / 10, "di tepinya terluka: {edge} dari {full}");
    assert_eq!(game.hp(units[2]), full, "di luar lima petak");
    let left = game.world.building_health(barracks).unwrap() * 100 / walls;
    assert!((38..=60).contains(&left), "sisa {left}%");
    assert_eq!(game.world.building_health(distant).unwrap(), walls);
    assert!(game.world.panel(0, &[]).countdowns.is_empty());
}

#[test]
fn tmp_8_it_needs_the_modern_age_a_base_money_and_a_known_place() {
    let mut early = crisis(7);
    assert!(button(&early).is_none());
    launch(&mut early, 0, 50, 50);
    assert_eq!((clock(&early), early.world.panel(0, &[]).crisis), (0, None), "belum perlu tahu");

    let mut poor = crisis(8);
    let energy = poor.stock(0, Resource::Energy);
    poor.world.grant(0, &Cost { energy: 1000 - energy, ..Cost::default() });
    assert!(!button(&poor).unwrap().enabled);
    launch(&mut poor, 0, 50, 50);
    assert_eq!(clock(&poor), 0);

    let mut game = crisis(8);
    // Pemain 1 tidak punya Pangkalan Udara.
    launch(&mut game, 1, 30, 30);
    assert_eq!(clock(&game), 0);
    // Tempat yang belum dijelajahi, dan yang pernah terlihat.
    game.world.enable_fog();
    game.run(1);
    launch(&mut game, 0, 60, 60);
    assert_eq!(clock(&game), 0);
    let scout = game.unit(0, 0, 60, 60);
    game.run(1);
    game.world.despawn(scout);
    game.run(1);
    launch(&mut game, 0, 60, 60);
    assert_eq!(clock(&game), 2);
}

#[test]
fn tmp_8_sacred_places_and_peace_are_respected() {
    let sacred = "sacred: true, status: Draft";
    let mut game = Game::nation_with(|text| {
        text.replace("recipe: \"hall\", status: Draft", &format!("recipe: \"hall\", {sacred}"))
    });
    let plenty = Cost { mineral: 9000, energy: 20_000, ..Cost::default() };
    for player in 0..3 {
        game.world.grant(player, &plenty);
        game.world.set_age(player, 8);
    }
    game.world.enable_crisis();
    let temple = game.place(0, BuildingKind::Landmark, 30, 34);
    game.place(1, BuildingKind::AirBase, 60, 60);
    let full = game.world.building_health(temple).unwrap();
    launch(&mut game, 1, 32, 36);
    assert_eq!(clock(&game), 2);
    game.run(17);
    assert_eq!(game.world.building_health(temple).unwrap(), full);
}

#[test]
fn zai_9_at_ten_the_match_ends_without_a_winner() {
    let mut game = crisis(10);
    incidents(&mut game, 1);
    assert_eq!(game.world.panel(1, &[]).crisis, Some([1, 6, 10]), "Insiden menambah satu, dan angkanya milik bersama");
    incidents(&mut game, 7);
    launch(&mut game, 0, 50, 50);
    game.run(1);
    assert_eq!((game.world.ending(), game.world.winner()), (Some(Ending::Crisis), None));
    let panel = game.world.panel(1, &[]);
    assert_eq!((panel.ending, panel.winner, panel.won), (Some("ending-crisis"), None, false));
    // Laga benar-benar berhenti: perintah tidak lagi diterima, dan seluruh peta terbuka.
    let worker = game.unit(0, 1, 60, 60);
    let place = game.world.position(worker).unwrap();
    game.order(1, Command::Move { units: vec![worker], x: 40 * TILE, y: 60 * TILE, attack: false, queued: false });
    game.run(3);
    assert_eq!(game.world.position(worker).unwrap(), place);
    let (mut bytes, mut snapshot) = (Vec::new(), Snapshot::default());
    game.world.write_snapshot(Some(0), &mut bytes);
    snapshot.read(&bytes).unwrap();
    assert_ne!(snapshot.header.winner, 0, "tampilan tahu laganya selesai");
}

#[test]
fn zai_9_rogue_ai_hunts_the_least_trusted_player() {
    let mut game = crisis(10);
    // Pemain 1 paling tidak dipercaya.
    game.order(1, Command::Autonomy { level: 2 });
    game.run(60);
    incidents(&mut game, 5);
    assert!(wild(&game).is_empty(), "belum muncul di angka lima");
    let trust = |game: &Game, player: u8| game.world.trust(player).unwrap();
    // Insiden pemain 2 mengembalikan kepercayaannya ke 45, jadi sekarang ia yang terendah.
    assert!(trust(&game, 2) < trust(&game, 1) && trust(&game, 1) < trust(&game, 0));
    incidents(&mut game, 1);
    let first = wild(&game);
    assert_eq!(first.len(), 6);
    let size = 96 * TILE;
    for id in &first {
        let (x, y) = game.world.position(*id).unwrap();
        let edge = [x, y, size - x, size - y].into_iter().min().unwrap();
        assert!(edge <= 10 * TILE, "datang dari tepi peta, bukan {} petak dari tepi", edge / TILE);
    }
    // Mereka menuju kota pemain 2 di (70, 20), dan rombongan berikutnya datang semenit kemudian.
    game.run(40);
    let near = |game: &Game, (tx, ty): (i32, i32), id: &EntityId| {
        let (x, y) = game.world.position(*id).unwrap_or((i32::MAX / 4, 0));
        (x / TILE - tx).abs().max((y / TILE - ty).abs())
    };
    let close = first.iter().filter(|id| near(&game, (72, 22), id) <= 30).count();
    assert!(close >= 1 || first.iter().all(|id| game.world.position(*id).is_none()), "tidak ada yang mendekat");
    game.run(25);
    assert!(wild(&game).len() > first.iter().filter(|id| game.world.position(**id).is_some()).count());
}

#[test]
fn zai_9_rogue_ai_grows_with_the_clock_and_razes_cities() {
    let mut game = crisis(10);
    incidents(&mut game, 8);
    assert_eq!(wild(&game).len(), 12, "tiga lebih banyak untuk tiap angka di atas enam");
    // Kota yang jatuh dihancurkan, bukan direbut, dan pemain tanpa kota kalah.
    let town = game.town(2);
    for _ in 0..12 {
        game.world.hurt_building(town, 100_000);
        game.run(20);
        if game.world.building_health(town).is_none() {
            break;
        }
    }
    assert!(game.world.building_health(town).is_none(), "kotanya masih berdiri");
    assert!(game.world.player(2).is_defeated());
    assert!(game.world.owner(town) != Some(game.world.player_count() + 1));
}

#[test]
fn zai_9_rogue_ai_leaves_earlier_ages_alone() {
    let mut game = crisis(8);
    for player in 0..3 {
        launch(&mut game, player, 50, 50);
        game.place(player, BuildingKind::AirBase, 30 + 10 * i32::from(player), 84);
        launch(&mut game, player, 50, 50);
    }
    assert_eq!(clock(&game), 6);
    game.run(70);
    assert!(wild(&game).is_empty(), "belum ada pemain di zaman 10");
}

#[test]
fn zai_9_the_clock_can_be_turned_off() {
    let mut game = Game::rich();
    game.world.grant(0, &Cost { mineral: 9000, energy: 20_000, ..Cost::default() });
    for player in 0..3 {
        game.world.set_age(player, 10);
    }
    game.place(0, BuildingKind::AirBase, 28, 28);
    game.run(1);
    (0..12).for_each(|_| game.world.cause_incident(1));
    launch(&mut game, 0, 50, 50);
    game.run(20);
    assert!(button(&game).is_none() && game.world.panel(0, &[]).crisis.is_none());
    assert!(game.world.ending().is_none() && wild(&game).is_empty());
}

#[test]
fn zai_9_rogue_ai_does_not_dig_up_ruins() {
    // Isi ketiga adalah peta sekitar, dan pihak liar tidak punya peta sendiri.
    let mut game = crisis(10);
    game.world.enable_fog();
    incidents(&mut game, 6);
    let (x, y) = game.world.position(wild(&game)[0]).unwrap();
    let ruins = game.world.place_site(BuildingKind::Ruins, x / TILE, y / TILE, 2).unwrap();
    game.run(2);
    assert!(game.world.building_health(ruins).is_some() || game.world.is_finished(ruins), "digali pihak liar");
}

#[test]
fn zmn_4_rogue_ai_is_not_a_player_ahead() {
    let mut game = crisis(9);
    game.world.set_age(2, 10);
    game.run(1);
    let price = game.world.advance_cost(0).unwrap().total();
    incidents(&mut game, 6);
    assert!(!wild(&game).is_empty());
    assert_eq!(game.world.advance_cost(0).unwrap().total(), price);
}

#[test]
fn tmp_8_a_halted_base_cannot_launch_and_says_so() {
    let mut game = crisis(10);
    let ready = button(&game).unwrap();
    assert!(ready.enabled);
    let team = game.unit(game.kind("cyber-team"), 1, 33, 30);
    game.order(1, Command::Sabotage { units: vec![team], target: base(&game), queued: false });
    game.run(3);
    let blocked = button(&game).unwrap();
    assert_eq!((blocked.enabled, blocked.reason), (false, Some("reason-halted")));
    assert!((1..=15).contains(&blocked.seconds), "{} detik lagi", blocked.seconds);
    launch(&mut game, 0, 50, 50);
    assert_eq!(clock(&game), 0);
}
