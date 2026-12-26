#![allow(clippy::unwrap_used)]
//! `MovableCity` (§7.7): kota yang bisa dibongkar, diangkut, lalu dipasang di tempat lain.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, PointMode, Selection, SiteRefusal, TILE, UnitClass};
use kala_sim::World;

/// Bangsa uji yang kotanya bisa berpindah.
fn nomads() -> Game {
    Game::nation("(effect: Rule(MovableCity))")
}

fn cart(game: &Game, player: u8) -> Option<EntityId> {
    let kind = game.world.data().unit_index("city-cart").unwrap();
    game.world
        .ids()
        .into_iter()
        .find(|id| game.world.kind_of(*id) == Some(kind) && game.world.owner(*id) == Some(player))
}

/// Bangunan pemain 0 yang sudut kiri atasnya di petak ini.
fn site_at(game: &Game, x: i32, y: i32) -> Option<EntityId> {
    let half = |kind: BuildingKind| i32::from(game.world.data().building(kind).unwrap().size) * TILE / 2;
    BuildingKind::ALL.into_iter().find_map(|kind| {
        let middle = (x * TILE + half(kind), y * TILE + half(kind));
        game.world.building_ids(0, Some(kind)).into_iter().find(|id| game.world.center_of(*id) == Some(middle))
    })
}

/// Membongkar kota pertama pemain 0 dan mengembalikan gerobaknya.
fn pack(game: &mut Game) -> EntityId {
    let town = game.town(0);
    game.order(0, Command::Pack { building: town });
    game.run(20);
    cart(game, 0).expect("kota yang dibongkar menjadi gerobak")
}

fn unpack(game: &mut Game, unit: EntityId, x: u16, y: u16) {
    game.order(0, Command::Unpack { unit, x, y });
}

#[test]
fn movable_city_packs_in_twenty_seconds_and_stands_again_elsewhere() {
    let mut game = nomads();
    let town = game.town(0);
    game.world.hurt_building(town, 200);
    let before = game.shown(0, town);
    game.order(0, Command::Pack { building: town });
    game.run(19);
    assert!(cart(&game, 0).is_none() && site_at(&game, 20, 20).is_some(), "belum 20 detik");
    game.run(1);
    let wagon = cart(&game, 0).unwrap();
    assert_eq!(site_at(&game, 20, 20), None);
    assert_eq!(game.world.territory_at(22, 22), None, "kota yang berjalan tidak punya wilayah");
    unpack(&mut game, wagon, 34, 34);
    // Berjalan ke sana, lalu dipasang selama 20 detik.
    let mut walk = 0;
    while cart(&game, 0).is_some() {
        game.run(1);
        walk += 1;
        assert!(walk < 90, "gerobaknya tidak pernah sampai");
    }
    let site = site_at(&game, 34, 34).unwrap();
    assert!(!game.world.is_finished(site));
    game.run(18);
    assert!(!game.world.is_finished(site), "belum 20 detik");
    game.run(3);
    assert!(game.world.is_finished(site));
    assert_eq!(game.world.territory_at(36, 36), Some(0));
    let after = game.shown(0, site);
    let share = |shown: &Selection| shown.hp * 100 / shown.max_hp;
    assert!((share(&before) - share(&after)).abs() <= 1, "luka kotanya tidak sembuh karena pindah");
}

#[test]
fn movable_city_needs_the_rule_and_an_idle_hall() {
    let mut plain = Game::nation("");
    let town = plain.town(0);
    plain.order(0, Command::Pack { building: town });
    plain.run(25);
    assert!(cart(&plain, 0).is_none(), "bangsa lain tidak bisa");
    assert!(!plain.world.panel(0, &[town]).buttons.iter().any(|button| button.verb == "action-pack"));

    let mut game = nomads();
    let town = game.town(0);
    let button = |game: &Game, verb: &str| {
        let panel = game.world.panel(0, &[town]);
        panel.buttons.into_iter().find(|button| button.verb == verb || button.key == verb)
    };
    assert!(button(&game, "action-pack").unwrap().enabled);
    game.order(0, Command::Train { building: town, unit: common::WORKER });
    assert_eq!(button(&game, "action-pack").unwrap().reason, Some("reason-pack-queue"));
    game.order(0, Command::Pack { building: town });
    game.run(25);
    assert!(cart(&game, 0).is_none(), "antreannya masih berjalan saat diperintah");
    // Perintah yang sama sekali lagi membatalkannya.
    game.order(0, Command::Pack { building: town });
    game.run(10);
    assert_eq!(button(&game, "action-unpack").map(|button| button.seconds), None);
    let stop = button(&game, "action-pack-stop").unwrap();
    assert_eq!(stop.seconds, 10);
    game.order(0, Command::Pack { building: town });
    game.run(20);
    assert!(cart(&game, 0).is_none(), "dibatalkan");
}

#[test]
fn movable_city_keeps_fifteen_tiles_from_other_cities() {
    let mut game = nomads();
    game.world.set_age(0, 3);
    let town = BuildingKind::TownCenter;
    let wagon = pack(&mut game);
    // Kota biasa butuh 18 petak dari kota lain, kota yang dipasang lagi 15 petak.
    game.place(0, town, 20, 60);
    let refusal = |x: i32| game.world.ghost_refusal(0, &[wagon], town, x, 60);
    assert_eq!(refusal(34), Some(SiteRefusal::CityClose));
    assert_eq!(refusal(35), None);
    assert_eq!(game.world.site_refusal(0, town, 40, 40), Some(SiteRefusal::CityLimit), "gerobaknya tetap satu kota");
    // Dari klik di peta: mode bangunan dengan gerobak yang dipilih.
    let order =
        game.world.point(0, &[wagon], PointMode::Build, town as u8, (40 * TILE, 40 * TILE), EntityId(u32::MAX), false);
    assert_eq!(order, Some(Command::Unpack { unit: wagon, x: 40, y: 40 }));
    let button =
        game.world.panel(0, &[wagon]).buttons.into_iter().find(|button| button.verb == "action-unpack").unwrap();
    assert_eq!((button.mode, button.build), (Some(PointMode::Build), Some([town as u8, 4])));
}

#[test]
fn movable_city_loses_only_when_the_cart_falls() {
    let mut game = nomads();
    let hall = game.place(0, BuildingKind::Barracks, 14, 20);
    let wagon = pack(&mut game);
    game.run(5);
    assert!(!game.world.player(0).is_defeated(), "rombongannya masih ada");
    // Bangunan yang ditinggal tetap bekerja, dan penduduknya tetap punya tempat.
    assert_eq!(game.world.player(0).population(), (0, 15));
    let sword = game.world.trainable(0, BuildingKind::Barracks)[0];
    game.order(0, Command::Train { building: hall, unit: sword });
    game.run(60);
    let soldier = |id: &EntityId| game.world.class_of(*id) == Some(UnitClass::Inf);
    assert!(game.world.ids().iter().any(soldier));
    game.world.shoot(wagon, 100_000, 4);
    game.run(1);
    assert!(game.world.player(0).is_defeated());
}

#[test]
fn movable_city_can_be_destroyed_while_it_is_set_up_or_picked_up_again() {
    let mut game = nomads();
    let wagon = pack(&mut game);
    unpack(&mut game, wagon, 26, 26);
    while cart(&game, 0).is_some() {
        game.run(1);
    }
    let site = site_at(&game, 26, 26).unwrap();
    // Membatalkan pemasangan mengembalikan gerobaknya, bukan menghilangkan kotanya.
    game.order(0, Command::Cancel { building: site, index: 0 });
    let wagon = cart(&game, 0).unwrap();
    unpack(&mut game, wagon, 26, 26);
    while cart(&game, 0).is_some() {
        game.run(1);
    }
    let site = site_at(&game, 26, 26).unwrap();
    game.world.hurt_building(site, 100_000);
    game.run(1);
    assert!(game.world.player(0).is_defeated(), "dihancurkan sebelum berdiri");
}

#[test]
fn movable_city_takes_the_ranch_along() {
    // Bangunan lain ikut berpindah kalau bangsanya punya bonus itu.
    let mut plain = nomads();
    let ranch = plain.place(0, BuildingKind::Ranch, 25, 20);
    plain.order(0, Command::Pack { building: ranch });
    plain.run(25);
    assert!(cart(&plain, 0).is_none());

    let mut game = Game::nation("(effect: Rule(MovableCity)), (effect: Rule(MovableCity), when: Near([Ranch], 0))");
    let ranch = game.place(0, BuildingKind::Ranch, 25, 20);
    game.order(0, Command::Pack { building: ranch });
    game.run(20);
    let wagon = cart(&game, 0).unwrap();
    assert!(!game.world.player(0).is_defeated());
    let refusal = |x: i32, y: i32| game.world.ghost_refusal(0, &[wagon], BuildingKind::Ranch, x, y);
    assert_eq!(refusal(50, 50), Some(SiteRefusal::Outside), "peternakan tetap di wilayah sendiri");
    assert_eq!(refusal(16, 25), None);
    unpack(&mut game, wagon, 16, 25);
    game.run(60);
    let site = site_at(&game, 16, 25).unwrap();
    assert!(game.world.is_finished(site));
    assert!(game.world.building_ids(0, Some(BuildingKind::Ranch)).contains(&site));
}

#[test]
fn movable_city_remembers_its_focus_and_age() {
    let mut game = nomads();
    game.world.set_age(0, 3);
    let town = game.town(0);
    game.order(0, Command::Specialize { city: town, focus: kala_data::Focus::Trade });
    let wagon = pack(&mut game);
    unpack(&mut game, wagon, 30, 30);
    game.run(80);
    let site = site_at(&game, 30, 30).unwrap();
    let panel = game.world.panel(0, &[site]);
    let focus = panel.buttons.iter().find(|button| button.key == "focus-trade").unwrap();
    assert!(focus.active);
}

#[test]
fn movable_city_survives_saving_on_the_road() {
    let data = common::nation_data(&common::NATION.replace("bonuses: []", "bonuses: [(effect: Rule(MovableCity))]"));
    let mut game = nomads();
    let wagon = pack(&mut game);
    unpack(&mut game, wagon, 34, 34);
    // Disimpan saat berjalan, lalu saat sedang dipasang.
    for seconds in [3, 25] {
        game.run(seconds);
        let mut copy = World::load(&data, &game.world.save()).unwrap();
        (0..400).for_each(|_| {
            copy.step();
            game.world.step();
        });
        assert_eq!(copy.state_hash(), game.world.state_hash());
    }
}
