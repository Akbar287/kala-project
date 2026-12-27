#![allow(clippy::unwrap_used, reason = "test")]
//! Bangunan khas dan unit yang bekerja (`BGS-6`, §7.4), diuji lewat laga sungguhan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, Cost, EntityId, Pact, PointMode, Resource, TILE, Terrain, UnitClass};
use kala_sim::Event;

const SIDE: u32 = 96;

/// Bangsa uji dengan bangunan khas ini.
fn builders(buildings: &str) -> Game {
    Game::nation_with(|text| text.replace("goods: [", &format!("buildings: [{buildings}], goods: [")))
}

/// Bangsa uji dengan satu unit khas. `fields` ditambahkan ke data unitnya.
fn army(class: &str, ages: &str, fields: &str) -> Game {
    Game::nation_with(|text| {
        let guard = format!("id: \"zzz_guard\", class: {class}, ages: {ages}, {fields}");
        text.replace("id: \"zzz_guard\", class: Inf, ages: (4, 5),", &guard)
    })
}

fn native(id: &str, replaces: BuildingKind, fields: &str) -> String {
    format!("(id: \"zzz_{id}\", replaces: {replaces:?}, recipe: \"hall\", status: Draft, sources: [], {fields})")
}

fn paint(game: &mut Game, terrain: Terrain, columns: std::ops::Range<u32>, rows: std::ops::Range<u32>) {
    for cell in rows.flat_map(|y| columns.clone().map(move |x| y * SIDE + x)) {
        game.world.set_terrain(cell, terrain);
    }
}

fn key(game: &Game, id: EntityId) -> String {
    game.shown(0, id).groups[0].key.clone()
}

/// Ladang berisi lima pekerja di petak ini.
fn farm(game: &mut Game, x: i32, y: i32) -> EntityId {
    let farm = game.place(0, BuildingKind::Farm, x, y);
    let crew = game.workers(0, 5, x, y + 4);
    game.work(0, &crew, farm);
    farm
}

/// Hasil satu bangunan per menit seperti yang tampil di panel.
fn output(game: &Game, id: EntityId) -> i32 {
    game.shown(0, id).output.unwrap().value
}

#[test]
fn bgs_6_a_native_building_teaches_the_whole_nation() {
    let fee = "traits: [(effect: MarketFee(percent: -50))]";
    let drill = "ages: (4, 6), traits: [(effect: Veterancy(who: (classes: [Inf]), percent: 100))]";
    let mut game = builders(&format!(
        "{}, {}",
        native("fair", BuildingKind::Market, fee),
        native("dojo", BuildingKind::Barracks, drill)
    ));
    game.world.set_age(0, 4);
    game.world.set_age(1, 4);
    game.run(2);
    assert_eq!(game.world.market_fee(0), 20, "pasarnya belum ada");
    let market = game.place(0, BuildingKind::Market, 26, 20);
    game.place(1, BuildingKind::Market, 76, 70);
    game.run(2);
    assert_eq!((game.world.market_fee(0), game.world.market_fee(1)), (10, 20));
    assert_eq!(key(&game, market), "zzz_fair");

    // Nilai lawan yang sama menaikkan pangkat dua kali lebih cepat, tetapi hanya selama Dojo berdiri.
    let rank = |dojo: bool, age: u8| {
        let mut game = builders(&native("dojo", BuildingKind::Barracks, drill));
        game.world.set_age(0, age);
        game.world.set_age(1, age);
        if dojo {
            game.place(0, BuildingKind::Barracks, 26, 20);
        }
        let kind = game.world.data().unit_in_line(UnitClass::Inf, age).unwrap();
        let soldier = game.unit(kind, 0, 40, 40);
        let prey = game.world.data().unit_in_line(UnitClass::Rng, age).unwrap();
        game.run(2);
        for _ in 0..4 {
            let prey = game.unit(prey, 1, 41, 40);
            game.world.hurt_unit(prey, game.hp(prey) - 1);
            game.order(0, Command::Attack { units: vec![soldier], target: prey, queued: false });
            game.run(8);
            assert_eq!(game.hp(prey), 0, "lawannya jatuh");
        }
        game.shown(0, soldier).rank
    };
    assert_eq!((rank(false, 5), rank(true, 5), rank(true, 7)), (0, 1, 0));
}

#[test]
fn bgs_6_only_the_first_of_a_kind_can_be_the_native_one() {
    let library = "ages: (3, 3), single: true, traits: [(effect: Gather(resource: Knowledge, percent: 100))]";
    let mut game = builders(&native("library", BuildingKind::University, library));
    game.world.set_age(0, 3);
    game.run(2);
    let crew = game.workers(0, 10, 30, 40);
    let offer = |game: &Game| {
        let panel = game.world.panel(0, &crew[..1]);
        let wanted = |[kind, _]: [u8; 2]| kind == BuildingKind::University as u8;
        panel.buttons.iter().find(|button| button.build.is_some_and(wanted)).unwrap().key.clone()
    };
    assert_eq!(offer(&game), "zzz_library");
    // Tapak yang dibatalkan mengembalikan kesempatannya.
    let site = game.world.place_building(0, BuildingKind::University, 30, 20, false).unwrap();
    game.run(1);
    assert_eq!((key(&game, site).as_str(), offer(&game).as_str()), ("zzz_library", "building-university"));
    game.order(0, Command::Cancel { building: site, index: 0 });
    assert_eq!(offer(&game), "zzz_library");

    let first = game.place(0, BuildingKind::University, 30, 20);
    let second = game.place(0, BuildingKind::University, 30, 26);
    game.work(0, &crew[..5], first);
    game.work(0, &crew[5..], second);
    game.run(30);
    assert_eq!((key(&game, first).as_str(), key(&game, second).as_str()), ("zzz_library", "building-university"));
    let (rich, plain) = (output(&game, first), output(&game, second));
    assert!(rich >= plain * 2 - 1 && plain > 0, "{rich} dibanding {plain}");
    // Zaman berikutnya keduanya sama.
    game.world.set_age(0, 4);
    game.run(2);
    assert_eq!(output(&game, first), output(&game, second));
    assert_eq!(key(&game, first), "building-university");
}

#[test]
fn bgs_6_an_aqueduct_reaches_farther_beside_its_spring() {
    let spring = "boost: Some((land: Farm, radius: 6, percent: 40, wide: Some((terrain: [Mountain, Riverbank], tiles: 3, radius: 12))))";
    let gain = |hills: bool, away: i32| {
        let mut game = builders(&native("aqueduct", BuildingKind::Reservoir, spring));
        game.world.set_age(0, 3);
        if hills {
            paint(&mut game, Terrain::Mountain, 40..43, 30..33);
        }
        let farm = farm(&mut game, 37 - away, 30);
        game.run(20);
        let before = output(&game, farm);
        game.place(0, BuildingKind::Reservoir, 37, 30);
        game.run(3);
        (output(&game, farm) * 100 + before / 2) / before - 100
    };
    assert!((gain(false, 7) - 40).abs() <= 3, "dekat, tanpa sumber air");
    assert_eq!(gain(false, 13), 0, "jauh, tanpa sumber air");
    assert!((gain(true, 13) - 40).abs() <= 3, "jauh, tersambung ke gunung");
    assert_eq!(gain(true, 17), 0, "di luar jangkauan terjauhnya");
}

#[test]
fn bgs_6_the_river_floods_the_fields_beside_it() {
    let flood = "boost: Some((land: Farm, radius: 9, percent: 0, flood: Some((terrain: [Riverbank], tiles: 1, percent: 100, every: 40, lasts: 10))))";
    let mut game = builders(&native("gauge", BuildingKind::Reservoir, flood));
    game.world.set_age(0, 3);
    // Tepi sungai menyentuh ladang pertama saja.
    paint(&mut game, Terrain::Riverbank, 40..42, 20..40);
    let (wet, dry) = (farm(&mut game, 37, 24), farm(&mut game, 32, 30));
    game.place(0, BuildingKind::Reservoir, 34, 24);
    game.run(20);
    let (mut high, mut dries) = (0, Vec::new());
    let normal = output(&game, wet).min(output(&game, dry));
    for _ in 0..80 {
        game.run(1);
        high += i32::from(output(&game, wet) >= normal * 2 - 1);
        dries.push(output(&game, dry));
    }
    assert_eq!(high, 20, "sepuluh detik dari tiap empat puluh");
    assert!(dries.iter().all(|value| (value - normal).abs() <= 1), "ladang jauh dari sungai tidak ikut");
}

/// Detik sampai pekerjaan terdepan bangunan ini selesai.
fn seconds_to(game: &mut Game, building: EntityId, kind: u8) -> u32 {
    game.order(0, Command::Train { building, unit: kind });
    assert_eq!(game.shown(0, building).queue.len(), 1, "pesanannya diterima");
    let start = game.world.tick();
    while !game.shown(0, building).queue.is_empty() {
        game.world.step();
        assert!(game.world.tick() < start + 3000, "tidak pernah selesai");
    }
    (game.world.tick() - start) / 10
}

#[test]
fn bgs_6_a_unit_can_be_trained_faster_near_a_place() {
    let traits = "traits: [(effect: Time(of: Training, percent: -40), when: Near([TownCenter], 8))],";
    let mut game = army("Rng", "(6, 6)", traits);
    game.world.set_age(0, 6);
    let kind = game.kind("zzz_guard");
    let near = game.place(0, BuildingKind::ArcheryRange, 26, 20);
    let far = game.place(0, BuildingKind::ArcheryRange, 45, 45);
    let (quick, slow) = (seconds_to(&mut game, near, kind), seconds_to(&mut game, far, kind));
    assert!((quick * 100 / slow).abs_diff(60) <= 5, "{quick} dibanding {slow} detik");
}

#[test]
fn bgs_6_workers_inside_a_factory_speed_up_its_vehicles() {
    let traits = "like: \"scout\", traits: [(effect: Time(of: Units((kin: [Vehicle])), percent: -50), when: Inside([Factory]))],";
    let time = |helpers: i32| {
        let mut game = army("Sup", "(8, 8)", traits);
        game.world.set_age(0, 8);
        game.world.grant(0, &Cost { energy: 1000, ..Cost::default() });
        let factory = game.place(0, BuildingKind::Factory, 30, 20);
        let hands: Vec<EntityId> = (0..helpers).map(|at| game.unit(game.kind("zzz_guard"), 0, 35, 21 + at)).collect();
        game.order(0, Command::Board { units: hands.clone(), into: factory, queued: false });
        game.run(5);
        let inside = game.world.guests_of(factory).len();
        let tank = game.world.data().unit_in_line(UnitClass::Cav, 8).unwrap();
        (seconds_to(&mut game, factory, tank), inside)
    };
    let ((alone, none), (helped, one), (_, two)) = (time(0), time(1), time(2));
    assert_eq!((none, one, two), (0, 1, 1), "yang sejenis tidak bertumpuk, jadi cukup satu");
    assert!((helped * 100 / alone).abs_diff(50) <= 5, "{helped} dibanding {alone} detik");

    // Prajurit biasa tetap tidak bisa masuk ke pabrik, dan pekerjanya bisa diturunkan lagi.
    let mut game = army("Sup", "(8, 8)", traits);
    game.world.set_age(0, 8);
    let factory = game.place(0, BuildingKind::Factory, 30, 20);
    let soldier = game.unit(game.world.data().unit_in_line(UnitClass::Inf, 8).unwrap(), 0, 35, 21);
    let helper = game.unit(game.kind("zzz_guard"), 0, 35, 23);
    game.order(0, Command::Board { units: vec![soldier, helper], into: factory, queued: false });
    game.run(5);
    assert_eq!(game.world.guests_of(factory), [helper]);
    game.order(0, Command::Unload { from: vec![factory], x: -1, y: -1 });
    assert!(game.world.guests_of(factory).is_empty());
}

#[test]
fn bgs_6_a_ship_can_hasten_a_landmark_by_the_water() {
    let traits = "traits: [(effect: Time(of: Buildings([Landmark]), percent: -50), reach: 8)],";
    let time = |ship: bool| {
        let mut game = army("Nav", "(4, 4)", traits);
        game.world.set_age(0, 4);
        paint(&mut game, Terrain::Shallow, 36..60, 0..96);
        if ship {
            let kind = game.kind("zzz_guard");
            game.unit(kind, 0, 38, 30);
        }
        let hall = game.world.place_building(0, BuildingKind::Landmark, 28, 28, false).unwrap();
        let crew = game.workers(0, 5, 24, 34);
        game.work(0, &crew, hall);
        let start = game.world.tick();
        while game.shown(0, hall).built < 100 {
            game.world.step();
            assert!(game.world.tick() < start + 6000);
        }
        (game.world.tick() - start) / 10
    };
    let (alone, helped) = (time(false), time(true));
    assert!((helped * 100 / alone).abs_diff(53) <= 7, "{helped} dibanding {alone} detik");
}

/// Bangsa uji dengan satu unit pendukung di zaman ini.
fn helper(age: u8, fields: &str) -> Game {
    let mut game = army("Sup", &format!("({age}, {age})"), &format!("like: \"scout\", {fields}"));
    game.world.set_age(0, age);
    game.world.set_age(1, age);
    game.run(2);
    game
}

#[test]
fn bgs_6_a_repairing_unit_mends_but_never_builds() {
    let mut game = helper(5, "knack: (repairs: true),");
    let kind = game.kind("zzz_guard");
    let house = game.place(0, BuildingKind::House, 30, 20);
    let site = game.world.place_building(0, BuildingKind::House, 30, 26, false).unwrap();
    let farm = game.place(0, BuildingKind::Farm, 34, 20);
    let medic = game.unit(kind, 0, 29, 24);
    game.world.hurt_building(house, 200);
    let before = game.hp(house);
    // Klik cerdas pada bangunan rusak berarti memperbaiki, sedangkan pada tapak hanya berjalan.
    let click = |game: &Game, target: EntityId| {
        game.world.point(0, &[medic], PointMode::Smart, 0, (30 * TILE, 20 * TILE), Some(target), false).unwrap()
    };
    assert!(matches!(click(&game, house), Command::Work { .. }));
    assert!(matches!(click(&game, site), Command::Move { .. }));
    game.work(0, &[medic], house);
    game.run(60);
    assert!(game.hp(house) > before + 50, "{} dari {before}", game.hp(house));
    game.work(0, &[medic], site);
    game.work(0, &[medic], farm);
    game.run(20);
    assert_eq!((game.shown(0, site).built, game.shown(0, farm).staff), (0, Some([0, 5])));
    assert_eq!(game.world.player(0).workers(), 0, "bukan pekerja");
}

#[test]
fn bgs_6_an_eager_unit_finds_its_own_work() {
    let mut game = helper(5, "knack: (repairs: true, gathers: true, eager: true),");
    let kind = game.kind("zzz_guard");
    let farm = game.place(0, BuildingKind::Farm, 30, 30);
    let agents = [game.unit(kind, 0, 28, 28), game.unit(kind, 0, 28, 29)];
    game.run(15);
    assert_eq!(game.shown(0, farm).staff, Some([2, 5]), "ladang terdekat");
    let food = game.stock(0, Resource::Food);
    game.run(30);
    assert!(game.stock(0, Resource::Food) > food + 10);
    // Bangunan yang rusak didahulukan, lalu mereka kembali ke ladang.
    let house = game.place(0, BuildingKind::House, 34, 34);
    game.world.hurt_building(house, 100);
    game.run(40);
    assert_eq!(game.world.building_health(house), Some(100));
    assert_eq!(game.shown(0, farm).staff, Some([2, 5]));
    // Perintah jalan tetap dituruti.
    game.order(0, Command::Move { units: vec![agents[0]], x: 60 * TILE, y: 60 * TILE, attack: false, queued: false });
    game.run(1);
    assert!(game.world.is_moving(agents[0]));
}

#[test]
fn bgs_6_a_legion_raises_a_camp() {
    let mut game = army("Inf", "(3, 3)", "knack: (raises: Some(Encampment)),");
    game.world.set_age(0, 3);
    game.world.set_age(1, 3);
    game.run(2);
    let legion = game.unit(game.kind("zzz_guard"), 0, 45, 45);
    let line = game.world.data().unit_in_line(UnitClass::Inf, 3).unwrap();
    let plain = game.unit(line, 0, 45, 47);
    let worker = game.workers(0, 1, 45, 49)[0];
    let camp = BuildingKind::Encampment;
    let offered = |game: &Game, unit: EntityId| {
        let kinds = game.world.panel(0, &[unit]).buttons.into_iter().filter_map(|button| button.build);
        kinds.map(|[kind, _]| kind).any(|kind| kind == camp as u8)
    };
    assert_eq!([legion, plain, worker].map(|unit| offered(&game, unit)), [true, false, false]);
    let build = |units: Vec<EntityId>| Command::Build { units, kind: camp, x: 48, y: 45, queued: false };
    game.order(0, build(vec![plain, worker]));
    assert!(game.world.building_ids(0, Some(camp)).is_empty(), "hanya legiun yang bisa");
    game.order(0, build(vec![legion]));
    let id = game.world.building_ids(0, Some(camp))[0];
    game.run(40);
    assert_eq!(game.shown(0, id).built, 100);
    assert!(!game.world.is_moving(legion));
    // Prajurit yang terluka pulih di dekat kamp.
    game.world.hurt_unit(plain, 40);
    let hurt = game.hp(plain);
    game.run(15);
    assert!(game.hp(plain) > hurt + 10, "{} dari {hurt}", game.hp(plain));
    // Bangsa lain tidak pernah bisa.
    let rival = game.unit(line, 1, 60, 60);
    assert!(!game.world.panel(1, &[rival]).buttons.iter().any(|button| button.build.is_some()));
}

#[test]
fn bgs_6_a_saboteur_halts_one_building() {
    let mut game = helper(5, "knack: (sabotage: Some((20, 60)), reveal: 3),");
    let spy = game.unit(game.kind("zzz_guard"), 0, 60, 60);
    let barracks = game.place(1, BuildingKind::Barracks, 62, 60);
    let house = game.place(0, BuildingKind::House, 58, 62);
    let kind = game.world.data().unit_in_line(UnitClass::Inf, 5).unwrap();
    let ability = |game: &Game| {
        let mut buttons = game.world.panel(0, &[spy]).buttons.into_iter();
        buttons.find(|button| button.verb == "action-sabotage").unwrap()
    };
    assert_eq!((ability(&game).mode, ability(&game).enabled), (Some(PointMode::Sabotage), true));
    let point = |game: &Game, mode: PointMode, target: EntityId| {
        game.world.point(0, &[spy], mode, 0, (63 * TILE, 61 * TILE), Some(target), false)
    };
    assert_eq!(point(&game, PointMode::Sabotage, house), None, "bukan milik lawan");
    let command = point(&game, PointMode::Smart, barracks).unwrap();
    assert_eq!(Some(&command), point(&game, PointMode::Sabotage, barracks).as_ref());
    game.order(1, Command::Train { building: barracks, unit: kind });
    game.order(1, Command::Rally { building: barracks, x: 80 * TILE, y: 60 * TILE });
    game.run(2);
    let before = game.shown(1, barracks).queue[0].percent;
    game.order(0, command.clone());
    let mut halted = 0;
    for _ in 0..40 {
        game.run(1);
        halted += i32::from(game.shown(1, barracks).halted.is_some());
    }
    assert!((19..=21).contains(&halted), "berhenti {halted} detik");
    assert!(game.shown(1, barracks).queue.is_empty() || game.shown(1, barracks).queue[0].percent > before);
    let wait = ability(&game);
    assert!(!wait.enabled && (20..=45).contains(&wait.seconds), "menunggu {} detik", wait.seconds);
    // Selama menunggu, perintahnya diabaikan.
    game.order(0, command.clone());
    game.run(5);
    assert_eq!(game.shown(1, barracks).halted, None);
    game.run(40);
    game.order(0, command);
    game.run(5);
    assert!(game.shown(1, barracks).halted.is_some());
}

#[test]
fn eko_10_a_raided_caravan_leaves_its_goods() {
    let spoils = |protected: bool, greedy: bool, traded: bool| {
        let shield = "(effect: LootProtect(percent: 100, caravans: true))";
        let greed = "(effect: Plunder(percent: 100))";
        let mut game = match (protected, greedy) {
            (true, _) => Game::nation(shield),
            (_, true) => Game::rival_nation(greed),
            _ => Game::rich(),
        };
        (0..2).for_each(|player| game.world.set_age(player, 3));
        game.place(0, BuildingKind::Market, 26, 20);
        game.place(2, BuildingKind::Market, 66, 20);
        let caravan = game.unit(game.kind("caravan"), 0, 30, 24);
        let raider = game.unit(game.world.data().unit_in_line(UnitClass::Cav, 3).unwrap(), 1, 45, 45);
        game.world.settle_pact(0, 2, Pact::Trade);
        let fair = game.world.building_ids(2, Some(BuildingKind::Market))[0];
        game.order(0, Command::Route { units: vec![caravan], to: fair, queued: false });
        game.run(if traded { 70 } else { 5 });
        assert_eq!(game.world.route_income(caravan).is_some_and(|income| income > 0), traded);
        game.world.hurt_unit(caravan, 1000);
        game.order(1, Command::Attack { units: vec![raider], target: caravan, queued: false });
        // Pajak kota ikut mengalir ke stoknya, jadi hadiahnya dibaca dari kejadian.
        let mut goods = 0;
        for _ in 0..600 {
            let before = game.stock(1, Resource::Wealth);
            game.world.step();
            if let Some(Event::Raided { player: 1, amount, .. }) =
                game.world.events().iter().find(|event| matches!(event, Event::Raided { .. }))
            {
                goods = *amount;
                assert!(game.stock(1, Resource::Wealth) >= before + goods);
            }
            if game.hp(caravan) == 0 {
                break;
            }
        }
        assert_eq!(game.hp(caravan), 0, "karavannya terkejar");
        goods
    };
    let usual = spoils(false, false, true);
    assert!(usual > 5, "hadiahnya {usual}");
    assert_eq!(spoils(false, false, false), 0, "belum membawa barang");
    assert_eq!(spoils(true, false, true), 0, "karavannya kebal penjarahan");
    let more = spoils(false, true, true);
    assert!((more - usual * 2).abs() <= 1, "{more} dibanding {usual}");
}

#[test]
fn bgs_19_the_same_order_again_goes_faster() {
    let line = "traits: [(effect: Time(of: Units((classes: [Inf])), percent: -25), when: Repeat)]";
    let mut game = builders(&native("yard", BuildingKind::Barracks, line));
    (0..2).for_each(|player| game.world.set_age(player, 4));
    let kinds = [UnitClass::Inf, UnitClass::Acv].map(|class| game.world.data().unit_in_line(class, 4).unwrap());
    let barracks = game.place(0, BuildingKind::Barracks, 30, 30);
    game.place(0, BuildingKind::House, 30, 40);
    let mut spent = |unit: u8| {
        game.order(0, Command::Train { building: barracks, unit });
        let mut ticks: i32 = 1;
        while !game.shown(0, barracks).queue.is_empty() {
            game.world.step();
            ticks += 1;
        }
        ticks
    };
    let (first, second, other, again) = (spent(kinds[0]), spent(kinds[0]), spent(kinds[1]), spent(kinds[0]));
    assert!((second * 100 / first - 75).abs() <= 1, "{second} dari {first}");
    assert_eq!(again, first, "terputus oleh jenis lain yang memakan {other} tick");
}

#[test]
fn bgs_6_a_spy_reads_one_building() {
    let mut game = helper(5, "knack: (spies: Some((20, 60)), reveal: 3),");
    game.world.enable_fog();
    let spy = game.unit(game.kind("zzz_guard"), 0, 60, 60);
    let barracks = game.place(1, BuildingKind::Barracks, 62, 60);
    let kind = game.world.data().unit_in_line(UnitClass::Inf, 5).unwrap();
    // Prajurit yang baru jadi langsung pergi, supaya mata-matanya tidak ketahuan.
    game.order(1, Command::Rally { building: barracks, x: 85 * TILE, y: 60 * TILE });
    game.order(1, Command::Train { building: barracks, unit: kind });
    game.order(1, Command::Train { building: barracks, unit: kind });
    game.run(2);
    assert!(game.shown(0, barracks).queue.is_empty(), "antrean lawan biasanya tidak terlihat");
    let button = |game: &Game| {
        let mut buttons = game.world.panel(0, &[spy]).buttons.into_iter();
        buttons.find(|button| button.verb == "action-sabotage").unwrap()
    };
    assert_eq!((button(&game).key.as_str(), button(&game).mode), ("ability-spy", Some(PointMode::Sabotage)));
    game.order(0, Command::Sabotage { units: vec![spy], target: barracks, queued: false });
    game.run(4);
    let seen = game.shown(0, barracks);
    assert_eq!(seen.halted, None, "bangunannya tetap bekerja");
    assert!(seen.queue.len() == 2 && seen.queue.iter().all(|item| item.cancel.is_none()), "{:?}", seen.queue);
    assert!(seen.exposed.is_some_and(|left| (14..=20).contains(&left)), "{:?}", seen.exposed);
    // Pemain lain tidak ikut membaca, dan setelah 20 detik penyadapannya selesai.
    assert_eq!((game.shown(2, barracks).exposed, game.shown(2, barracks).queue.len()), (None, 0));
    game.run(22);
    assert_eq!((game.shown(0, barracks).exposed, game.shown(0, barracks).queue.len()), (None, 0));
    let wait = button(&game);
    assert!(!wait.enabled && (20..=50).contains(&wait.seconds), "menunggu {} detik", wait.seconds);
}
