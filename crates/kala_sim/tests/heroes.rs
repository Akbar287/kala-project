#![allow(clippy::unwrap_used, reason = "test")]
//! Tokoh (`BGS-8`, `TMP-6`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Resource, Stance, TILE, UnitClass};

/// Bangsa uji dengan tokoh-tokoh ini, semuanya terbuka di zaman 4 kecuali ditulis lain.
fn led_by(roles: &[&str]) -> Game {
    let heroes: Vec<String> = roles
        .iter()
        .map(|role| {
            let id = role.to_lowercase();
            format!("(id: \"zzz_{id}\", role: {role}, age: 4, died: Some(1364), status: Draft, sources: [])")
        })
        .collect();
    let mut game = Game::nation_with(|text| {
        let (before, rest) = text.split_once("heroes: [").unwrap();
        let (_, after) = rest.split_once("sources: [])],").unwrap();
        format!("{before}heroes: [{}],{after}", heroes.join(", "))
    });
    (0..3).for_each(|player| game.world.set_age(player, 4));
    game
}

fn hero(game: &mut Game, role: &str, x: i32, y: i32) -> EntityId {
    let kind = game.kind(&format!("zzz_{role}"));
    game.unit(kind, 0, x, y)
}

fn cast(game: &mut Game, unit: EntityId, x: i32, y: i32) {
    game.order(0, Command::Cast { unit, x: x * TILE, y: y * TILE });
}

/// Orang di dalam laga yang jenisnya ini.
fn alive(game: &Game, kind: u8) -> usize {
    game.world.ids().into_iter().filter(|id| game.world.kind_of(*id) == Some(kind)).count()
}

fn far(from: (i32, i32), to: (i32, i32)) -> i32 {
    let (x, y) = (i64::from(to.0 - from.0), i64::from(to.1 - from.1));
    (x * x + y * y).isqrt() as i32
}

#[test]
fn bgs_8_heroes_are_called_at_the_town_hall_or_a_fortress() {
    let mut game = led_by(&["Commander"]);
    let kind = game.kind("zzz_commander");
    let offered = |game: &Game, player: u8, at: BuildingKind| game.world.trainable(player, at).contains(&kind);
    assert!(offered(&game, 0, BuildingKind::TownCenter) && offered(&game, 0, BuildingKind::Fortress));
    assert!(!offered(&game, 0, BuildingKind::Barracks));
    assert!(!offered(&game, 1, BuildingKind::TownCenter), "milik bangsa lain");

    // Harganya setara empat unit kelasnya, dan mengikuti zaman pemain.
    let price = |game: &Game, kind: u8| game.world.unit_cost(0, kind).total();
    for age in [4, 6] {
        game.world.set_age(0, age);
        let plain = game.world.data().unit_in_line(UnitClass::Inf, age).unwrap();
        let ratio = price(&game, kind) * 100 / price(&game, plain);
        assert!((ratio - 400).abs() <= 6, "zaman {age}: {ratio}");
    }
    game.order(0, Command::Train { building: game.town(0), unit: kind });
    assert!(!offered(&game, 0, BuildingKind::TownCenter), "sudah dipanggil");
    game.run(120);
    assert_eq!(alive(&game, kind), 1);
    assert!(!offered(&game, 0, BuildingKind::TownCenter));

    // Tokoh menguat bersama zaman pemainnya, tanpa kehilangan persentase HP-nya.
    let mut game = led_by(&["Commander"]);
    let leader = hero(&mut game, "commander", 40, 40);
    game.run(1);
    let (hp, attack) = (game.hp(leader), game.shown(0, leader).attack);
    game.world.set_age(0, 6);
    game.run(2);
    assert!(game.hp(leader) > hp && game.shown(0, leader).attack > attack);
    assert_eq!(game.hp(leader), game.shown(0, leader).max_hp);
}

#[test]
fn tmp_6_two_at_a_time_and_the_fallen_return() {
    let mut game = led_by(&["Commander", "Explorer", "Builder"]);
    let kinds = ["zzz_commander", "zzz_explorer", "zzz_builder"].map(|id| game.kind(id));
    let town = game.town(0);
    game.order(0, Command::Train { building: town, unit: kinds[0] });
    game.order(0, Command::Train { building: town, unit: kinds[1] });
    game.order(0, Command::Train { building: town, unit: kinds[2] });
    game.run(180);
    assert_eq!(kinds.map(|kind| alive(&game, kind)), [1, 1, 0], "paling banyak dua");
    assert!(!game.world.trainable(0, BuildingKind::TownCenter).contains(&kinds[2]));

    let ids = game.world.ids();
    let leader = ids.into_iter().find(|id| game.world.kind_of(*id) == Some(kinds[0])).unwrap();
    game.world.shoot(leader, 100_000, 4);
    game.run(118);
    assert_eq!(alive(&game, kinds[0]), 0);
    assert!(!game.world.trainable(0, BuildingKind::TownCenter).contains(&kinds[2]), "tempatnya disimpan");
    let before = game.world.player(0).stock();
    game.run(4);
    assert_eq!(alive(&game, kinds[0]), 1, "kembali setelah 120 detik");
    assert!(before.iter().zip(game.world.player(0).stock()).all(|(old, now)| *old <= now), "tanpa biaya");
    let home = game.world.city_center(0).unwrap();
    let back = game.world.ids().into_iter().find(|id| game.world.kind_of(*id) == Some(kinds[0])).unwrap();
    assert!(far(home, game.world.position(back).unwrap()) < 6 * TILE);
}

#[test]
fn bgs_8_a_commander_inspires_and_rallies() {
    let mut game = led_by(&["Commander"]);
    let unit = game.unit(4, 0, 40, 40);
    game.run(1);
    let plain = game.shown(0, unit).attack;
    let leader = hero(&mut game, "commander", 46, 40);
    game.run(1);
    assert_eq!(game.shown(0, unit).attack, (plain * 110 + 50) / 100);
    game.world.despawn(leader);
    game.run(1);
    assert_eq!(game.shown(0, unit).attack, plain);

    // Seruan: +20% kecepatan selama 10 detik, jeda 90 detik.
    let gone = |rally: bool, wait: u32| {
        let mut game = led_by(&["Commander"]);
        let leader = hero(&mut game, "commander", 20, 44);
        let unit = game.unit(4, 0, 20, 40);
        game.run(1);
        if rally {
            cast(&mut game, leader, -1, -1);
        }
        game.run(wait);
        let from = game.world.position(unit).unwrap();
        game.order(0, Command::Move { units: vec![unit], x: 80 * TILE, y: 40 * TILE, attack: false, queued: false });
        game.run(6);
        far(from, game.world.position(unit).unwrap())
    };
    let ratio = gone(true, 0) * 100 / gone(false, 0);
    assert!((116..=122).contains(&ratio), "{ratio}");
    assert_eq!(gone(true, 12), gone(false, 12), "sudah lewat");

    let mut game = led_by(&["Commander"]);
    let leader = hero(&mut game, "commander", 20, 44);
    game.run(1);
    assert_eq!(game.world.ability_wait(leader), Some(0));
    cast(&mut game, leader, -1, -1);
    assert_eq!(game.world.ability_wait(leader), Some(90));
    game.run(89);
    assert!(game.world.ability_wait(leader).unwrap() > 0);
    game.run(2);
    assert_eq!(game.world.ability_wait(leader), Some(0));
}

#[test]
fn bgs_8_an_explorer_opens_the_map() {
    let mut game = led_by(&["Explorer"]);
    game.world.enable_fog();
    let scout = hero(&mut game, "explorer", 20, 40);
    game.run(2);
    let there = (80 * TILE, 40 * TILE);
    assert!(!game.world.sees(0, there.0, there.1));
    cast(&mut game, scout, 80, 40);
    game.run(1);
    assert!(game.world.sees(0, there.0, there.1));
    assert!(game.world.sees(0, 70 * TILE, 40 * TILE) && !game.world.sees(0, 66 * TILE, 40 * TILE), "12 petak");
    assert!(!game.world.sees(1, there.0, there.1), "hanya pemiliknya");
    game.run(12);
    assert!(!game.world.sees(0, there.0, there.1));
}

#[test]
fn bgs_8_a_scholar_speeds_research() {
    // Riset yang sama, dengan dan tanpa cendekia di dalam Universitas.
    let took = |inside: bool, insight: bool| {
        let mut game = led_by(&["Scholar"]);
        let university = game.place(0, BuildingKind::University, 26, 22);
        let sage = hero(&mut game, "scholar", 26, 26);
        if inside {
            game.order(0, Command::Board { units: vec![sage], into: university, queued: false });
            game.run(5);
            assert_eq!(game.world.host_of(sage), Some(university));
        }
        let town = game.town(0);
        game.run(1);
        let before = game.world.player(0).age();
        game.order(0, Command::AdvanceAge { building: town });
        if insight {
            cast(&mut game, sage, -1, -1);
        }
        (1_i32..2000).find(|_| {
            game.world.step();
            game.world.player(0).age() > before
        })
    };
    let plain = took(false, false).unwrap();
    let study = took(true, false).unwrap();
    assert!((study * 100 / plain - 90).abs() <= 1, "{study} dibanding {plain}");
    let flash = took(false, true).unwrap();
    assert!((plain - flash - 300).abs() <= 2, "{flash} dibanding {plain}");
}

#[test]
fn bgs_8_a_builder_speeds_and_restores() {
    let built = |near: bool| {
        let mut game = led_by(&["Builder"]);
        let site = game.world.place_building(0, BuildingKind::Barracks, 26, 22, false).unwrap();
        let crew = game.workers(0, 1, 26, 26);
        hero(&mut game, "builder", if near { 31 } else { 50 }, 26);
        game.run(1);
        game.work(0, &crew, site);
        (1_i32..900)
            .find(|_| {
                game.world.step();
                game.world.is_finished(site)
            })
            .unwrap()
    };
    let (alone, helped) = (built(false), built(true));
    assert!((helped * 100 / alone - 75).abs() <= 4, "{helped} dibanding {alone}");

    let mut game = led_by(&["Builder"]);
    let near = game.place(0, BuildingKind::Barracks, 26, 22);
    let away = game.place(0, BuildingKind::Barracks, 12, 30);
    let mason = hero(&mut game, "builder", 27, 27);
    game.run(1);
    let full = game.hp(near);
    game.world.hurt_building(near, full / 2);
    game.world.hurt_building(away, full / 2);
    let (hurt, other) = (game.hp(near), game.hp(away));
    cast(&mut game, mason, -1, -1);
    assert_eq!(game.hp(near) - hurt, full / 4);
    assert_eq!(game.hp(away), other, "lebih dari 6 petak");
}

#[test]
fn bgs_8_a_diplomat_persuades_and_calls_a_truce() {
    let rate = |guest: bool| {
        let mut game = led_by(&["Diplomat"]);
        let town = game.world.place_neutral(BuildingKind::TownCenter, 46, 46).unwrap();
        (0..2).for_each(|index| {
            game.place(0, BuildingKind::CultureHall, 14 + index * 4, 28);
        });
        if guest {
            hero(&mut game, "diplomat", 22, 26);
        }
        game.run(3);
        game.world.influence(town, 0).1
    };
    let (plain, better) = (rate(false), rate(true));
    assert_eq!(better, plain * 125 / 100, "dari {plain}");

    let income = |guest: bool| {
        let mut game = led_by(&["Diplomat"]);
        let market = game.place(0, BuildingKind::Market, 26, 22);
        let far = game.place(0, BuildingKind::TownCenter, 20, 60);
        let caravan = game.unit(game.kind("caravan"), 0, 28, 28);
        if guest {
            hero(&mut game, "diplomat", 22, 26);
        }
        game.run(1);
        game.order(0, Command::Route { units: vec![caravan], to: far, queued: false });
        let _ = market;
        game.run(90);
        game.world.route_income(caravan).unwrap()
    };
    let (plain, better) = (income(false), income(true));
    assert_eq!(better, plain * 110 / 100, "dibanding {plain}");

    // Gencatan senjata lokal menahan semua pihak.
    let mut game = led_by(&["Diplomat"]);
    let envoy = hero(&mut game, "diplomat", 40, 38);
    let mine = game.unit(4, 0, 40, 40);
    let theirs = game.unit(4, 1, 41, 40);
    game.order(0, Command::Stance { units: vec![mine], stance: Stance::Aggressive });
    cast(&mut game, envoy, -1, -1);
    let before = (game.hp(mine), game.hp(theirs));
    game.run(14);
    assert_eq!((game.hp(mine), game.hp(theirs)), before);
    game.run(6);
    assert!(game.hp(mine) < before.0 && game.hp(theirs) < before.1);
}

#[test]
fn bgs_8_the_panel_offers_the_ability() {
    let mut game = led_by(&["Commander", "Explorer"]);
    let leader = hero(&mut game, "commander", 40, 40);
    let scout = hero(&mut game, "explorer", 44, 40);
    game.run(1);
    let button = |game: &Game, unit: EntityId, key: &str| {
        game.world.panel(0, &[unit]).buttons.into_iter().find(|button| button.key == key).unwrap()
    };
    let rally = button(&game, leader, "ability-rally");
    let command = Command::from_hex(rally.command.as_deref().unwrap()).unwrap();
    assert_eq!(command, Command::Cast { unit: leader, x: -1, y: -1 });
    game.order(0, command);
    let rally = button(&game, leader, "ability-rally");
    assert_eq!((rally.enabled, rally.reason), (false, Some("reason-ability-wait")));
    assert_eq!(rally.seconds, 90);
    // Penjelajah memilih tempatnya di peta.
    let survey = button(&game, scout, "ability-survey");
    assert_eq!((survey.mode, survey.command), (Some(kala_data::PointMode::Cast), None));
    let there = (60 * TILE, 50 * TILE);
    let command = game.world.point(0, &[scout], kala_data::PointMode::Cast, 0, there, EntityId(u32::MAX), false);
    assert_eq!(command, Some(Command::Cast { unit: scout, x: there.0, y: there.1 }));
    let _ = Resource::Food;
}
