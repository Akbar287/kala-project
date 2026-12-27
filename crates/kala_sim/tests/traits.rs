#![allow(clippy::unwrap_used, reason = "test")]
//! Unit khas dan sifatnya (`BGS-6`), diuji lewat laga sungguhan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Stance, TILE, Terrain, UnitClass};

const SIDE: u32 = 96;

/// Bangsa uji dengan satu unit khas. `fields` ditambahkan ke data unitnya.
fn army(class: &str, ages: &str, fields: &str) -> Game {
    Game::nation_with(|text| {
        let guard = format!("id: \"zzz_guard\", class: {class}, ages: {ages}, {fields}");
        text.replace("id: \"zzz_guard\", class: Inf, ages: (4, 5),", &guard)
    })
}

fn paint(game: &mut Game, terrain: Terrain, columns: std::ops::Range<u32>, rows: std::ops::Range<u32>) {
    for cell in rows.flat_map(|y| columns.clone().map(move |x| y * SIDE + x)) {
        game.world.set_terrain(cell, terrain);
    }
}

/// Unit khas pemain 0 di petak ini.
fn guard(game: &mut Game, x: i32, y: i32) -> EntityId {
    let kind = game.kind("zzz_guard");
    game.unit(kind, 0, x, y)
}

/// Lawan yang diam dan tidak membalas.
fn dummy(game: &mut Game, kind: &str, x: i32, y: i32) -> EntityId {
    let unit = game.unit(game.kind(kind), 1, x, y);
    game.order(1, Command::Stance { units: vec![unit], stance: Stance::HoldFire });
    unit
}

/// Kerusakan tiap pukulan `by` ke `target` selama sekian detik.
fn blows(game: &mut Game, player: u8, by: EntityId, target: EntityId, seconds: i32) -> Vec<i32> {
    let mut before = game.hp(target);
    let mut blows = Vec::new();
    game.order(player, Command::Attack { units: vec![by], target, queued: false });
    for _ in 0..seconds * 10 {
        if game.hp(target) != before {
            blows.push(before - game.hp(target));
            before = game.hp(target);
        }
        game.world.step();
    }
    blows
}

#[test]
fn bgs_6_native_units_are_trained_only_in_their_ages() {
    let mut game = army("Inf", "(4, 5)", "");
    let (first, second) = (game.kind("zzz_guard"), game.kind("zzz_guard@5"));
    let offers = |game: &Game, player: u8| {
        let kinds = game.world.trainable(player, BuildingKind::Barracks);
        (kinds.contains(&first), kinds.contains(&second))
    };
    let mut seen = Vec::new();
    for age in 3..=6 {
        game.world.set_age(0, age);
        game.world.set_age(1, age);
        seen.push(offers(&game, 0));
        assert_eq!(offers(&game, 1), (false, false), "bukan milik pemain 1");
    }
    assert_eq!(seen, [(false, false), (true, false), (false, true), (false, false)]);

    // 12% lebih kuat dan 10% lebih mahal daripada unit setara zamannya.
    let mut game = army("Inf", "(4, 5)", "");
    game.world.set_age(0, 4);
    game.run(1);
    let plain = game.world.data().unit_in_line(UnitClass::Inf, 4).unwrap();
    let (hp, attack, _) = game.world.fighting_numbers(0, plain);
    let (native_hp, native_attack, _) = game.world.fighting_numbers(0, first);
    assert!((native_hp * 100 / hp - 112).abs() <= 1, "{native_hp} dibanding {hp}");
    assert!((native_attack * 100 / attack - 112).abs() <= 2, "{native_attack} dibanding {attack}");
    let (cost, native) = (game.world.unit_cost(0, plain).total(), game.world.unit_cost(0, first).total());
    assert!((native * 100 / cost - 110).abs() <= 1, "{native} dibanding {cost}");
}

#[test]
fn bgs_6_veterans_of_an_old_age_join_the_line() {
    let mut game = army("Inf", "(4, 5)", "");
    game.world.set_age(0, 4);
    let barracks = game.place(0, BuildingKind::Barracks, 26, 22);
    let unit = guard(&mut game, 24, 28);
    let name = |game: &Game| game.shown(0, unit).groups[0].key.clone();
    game.run(25);
    assert_eq!(name(&game), "zzz_guard");
    let full = game.hp(unit);
    game.world.set_age(0, 5);
    game.run(25);
    assert_eq!(game.world.kind_of(unit), Some(game.kind("zzz_guard@5")), "tanpa membeli peningkatan");
    assert!(game.hp(unit) > full);
    game.world.set_age(0, 6);
    game.run(25);
    assert_eq!(game.world.kind_of(unit), Some(game.kind("zzz_guard@5")), "menunggu peningkatan lini");
    game.order(0, Command::Upgrade { building: barracks, class: UnitClass::Inf });
    game.run(80);
    let line = game.world.data().unit_in_line(UnitClass::Inf, 6);
    assert_eq!(game.world.kind_of(unit), line, "ikut lini umum setelah zaman terakhirnya");
}

#[test]
fn bgs_6_every_class_has_its_own_trait() {
    // INF: lima orang yang rapat menerima 10% lebih sedikit.
    let hurt = |mates: i32| {
        let mut game = army("Inf", "(1, 2)", "");
        let target = guard(&mut game, 40, 40);
        for index in 0..mates {
            guard(&mut game, 39 + index % 3, 41 + index / 3);
        }
        game.order(0, Command::Stance { units: game.world.soldiers(0), stance: Stance::HoldFire });
        let raider = game.unit(game.kind("stone-thrower"), 1, 40, 36);
        game.run(1);
        blows(&mut game, 1, raider, target, 6)[1]
    };
    let (alone, close) = (hurt(4), hurt(5));
    assert!((close * 100 / alone - 90).abs() <= 8 && close < alone, "{close} dibanding {alone}");

    // ACV: 15% lebih kuat melawan kavaleri.
    let hit = |class: &str, ages: &str, prey: &str| {
        let mut game = army(class, ages, "");
        let unit = guard(&mut game, 40, 40);
        // Supaya tidak menyerang sendiri sebelum diukur.
        game.order(0, Command::Stance { units: vec![unit], stance: Stance::HoldFire });
        let target = dummy(&mut game, prey, 41, 40);
        game.run(1);
        (game.shown(0, unit).attack, blows(&mut game, 0, unit, target, 8))
    };
    let (shown, versus) = hit("Acv", "(2, 2)", "light-cavalry");
    let data = kala_data::GameData::shipped();
    let matrix = data.matrix.versus_unit(2, UnitClass::Acv, UnitClass::Cav);
    let armor = Game::new().world.fighting_numbers(1, data.unit_index("light-cavalry").unwrap()).2;
    let plain = shown * matrix / 100 - armor;
    assert!((versus[1] * 100 / plain - 115).abs() <= 5, "{versus:?} dibanding {plain}");

    // RNG: menembak satu petak lebih jauh.
    let mut game = army("Rng", "(2, 2)", "");
    game.world.set_age(0, 2);
    let native = guard(&mut game, 40, 40);
    let archer = game.unit(game.kind("archer"), 0, 42, 40);
    game.run(1);
    assert_eq!(game.shown(0, native).range - game.shown(0, archer).range, 10, "sepersepuluh petak");

    // CAV: serangan pertama 25% lebih kuat, dan pulih setelah 10 detik di luar pertempuran.
    let (_, charge) = hit("Cav", "(2, 2)", "bronze-spearman");
    assert!((charge[0] * 100 / charge[1] - 125).abs() <= 12 && charge[0] > charge[1], "{charge:?}");
    assert_eq!(charge[1], charge[2]);

    // SGE: 20% lebih kuat terhadap bangunan.
    let siege = |own: bool| {
        let mut game = army("Sge", "(2, 2)", "edge: (hp: 0, attack: 0),");
        game.world.set_age(0, 2);
        let kind = if own { "zzz_guard" } else { "ram" };
        let unit = game.unit(game.kind(kind), 0, 58, 41);
        let wall = game.place(1, BuildingKind::Barracks, 60, 40);
        game.run(1);
        let attack = game.shown(0, unit).attack;
        (attack, blows(&mut game, 0, unit, wall, 8)[0])
    };
    let ((plain_attack, plain), (attack, strong)) = (siege(false), siege(true));
    let (plain, strong) = (plain * 1000 / plain_attack, strong * 1000 / attack);
    assert!((strong * 100 / plain - 120).abs() <= 4, "{strong} dibanding {plain}");

    // SUP: kawan di sekitarnya pulih setelah berhenti bertempur.
    let rest = |x: i32| {
        let mut game = army("Sup", "(1, 1)", "like: \"scout\",");
        guard(&mut game, 40, 40);
        let unit = game.unit(4, 0, x, 40);
        game.world.hurt_unit(unit, 50);
        game.run(1);
        let before = game.hp(unit);
        game.run(20);
        game.hp(unit) - before
    };
    assert!(rest(44) >= 10, "{}", rest(44));
    assert_eq!(rest(50), 0, "di luar 6 petak");
}

#[test]
fn bgs_6_an_aura_reaches_friends_and_does_not_stack() {
    let aura = "traits: [(effect: Stat(stat: Attack, who: (classes: [Cav]), percent: 10), reach: 6)],";
    let attack = |guards: i32, x: i32, kind: &str, player: u8| {
        let mut game = army("Cav", "(2, 2)", aura);
        (0..guards).for_each(|index| {
            guard(&mut game, 40, 40 + index);
        });
        let unit = game.unit(game.kind(kind), player, x, 40);
        game.order(player, Command::Stance { units: vec![unit], stance: Stance::HoldFire });
        game.run(1);
        game.shown(player, unit).attack
    };
    let plain = attack(0, 44, "light-cavalry", 0);
    let near = attack(1, 44, "light-cavalry", 0);
    assert_eq!(near, (plain * 110 + 50) / 100);
    assert_eq!(attack(3, 44, "light-cavalry", 0), near, "tidak bertumpuk");
    assert_eq!(attack(1, 48, "light-cavalry", 0), plain, "terlalu jauh");
    assert_eq!(attack(1, 44, "clubman", 0), attack(0, 44, "clubman", 0), "bukan kavaleri");

    // Pengaruh yang ditujukan ke lawan.
    let dread = "traits: [(effect: Stat(stat: Speed, percent: -20), reach: 6, foes: true)],";
    let gone = |player: u8| {
        let mut game = army("Inf", "(1, 1)", dread);
        let near = guard(&mut game, 30, 43);
        game.order(0, Command::Stance { units: vec![near], stance: Stance::HoldFire });
        let unit = game.unit(game.kind("scout"), player, 28, 40);
        game.run(1);
        game.order(
            player,
            Command::Move { units: vec![unit], x: 60 * TILE, y: 40 * TILE, attack: false, queued: false },
        );
        game.run(2);
        game.world.position(unit).unwrap().0 - 28 * TILE
    };
    let ratio = gone(1) * 100 / gone(0);
    assert!((76..=88).contains(&ratio), "{ratio}");
}

#[test]
fn bgs_6_near_a_city_or_a_hero_counts_once() {
    let trait_ = "traits: [(effect: Stat(stat: Hp, percent: 20), when: Any([Near([TownCenter], 8), NearHero(8)]))],";
    let mut game = army("Inf", "(4, 4)", trait_);
    game.world.set_age(0, 4);
    let (home, away) = (guard(&mut game, 26, 26), guard(&mut game, 60, 45));
    let most = |game: &Game, unit: EntityId| game.shown(0, unit).max_hp;
    game.run(2);
    let plain = most(&game, away);
    let near = most(&game, home);
    assert!((near * 100 / plain - 120).abs() <= 1, "{near} dibanding {plain}");
    let leader = game.kind("zzz_leader");
    game.unit(leader, 0, 27, 27);
    game.unit(leader, 0, 61, 45);
    game.run(2);
    assert_eq!(most(&game, home), near, "Balai Kota dan tokoh tidak bertumpuk");
    assert_eq!(most(&game, away), near, "tokoh saja sudah cukup");
}

#[test]
fn bgs_6_they_shoot_while_moving() {
    let hit = |knack: &str| {
        let mut game = army("Cav", "(4, 4)", knack);
        let rider = guard(&mut game, 40, 40);
        let target = dummy(&mut game, "clubman", 46, 42);
        let full = game.hp(target);
        game.order(0, Command::Move { units: vec![rider], x: 60 * TILE, y: 40 * TILE, attack: false, queued: false });
        game.run(15);
        (full - game.hp(target), game.world.position(rider).unwrap().0 / TILE)
    };
    let shoots = "tune: (range: 4000), missile: Some(Arrow), knack: (moving_fire: true),";
    let (hurt, reached) = hit(shoots);
    assert!(hurt > 0);
    assert!((59..=60).contains(&reached), "tetap sampai di tujuannya: {reached}");
    assert_eq!(hit("tune: (range: 4000), missile: Some(Arrow),").0, 0, "yang lain hanya berjalan");
}

#[test]
fn bgs_6_some_ignore_armor_or_arrive_at_once() {
    let hit = |knack: &str| {
        let mut game = army("Inf", "(1, 1)", knack);
        game.world.set_age(1, 5);
        let unit = guard(&mut game, 40, 40);
        let target = dummy(&mut game, "pikeman", 41, 40);
        game.run(1);
        blows(&mut game, 0, unit, target, 5)[1]
    };
    let (plain, sharp) = (hit(""), hit("knack: (pierce: 2),"));
    assert_eq!(sharp - plain, 2);

    let arrives = |knack: &str| {
        let mut game = army("Inf", "(1, 1)", knack);
        let barracks = game.place(0, BuildingKind::Barracks, 26, 22);
        game.run(1);
        let before = game.world.ids().len();
        game.order(0, Command::Train { building: barracks, unit: game.kind("zzz_guard") });
        game.run(1);
        game.world.ids().len() - before
    };
    assert_eq!((arrives(""), arrives("knack: (instant: true),")), (0, 1));
}

#[test]
fn bgs_6_archers_fire_from_the_deck() {
    let hurt = |knack: &str| {
        let mut game = army("Rng", "(2, 2)", knack);
        paint(&mut game, Terrain::Deep, 0..SIDE, 30..44);
        let ship = game.unit(game.kind("transport-ship"), 0, 40, 40);
        let archer = guard(&mut game, 40, 44);
        game.order(0, Command::Board { units: vec![archer], into: ship, queued: false });
        game.run(5);
        assert_eq!(game.shown(0, ship).load.unwrap()[0], 1);
        // Kapalnya berlayar, dan pemanahnya ikut.
        game.order(0, Command::Move { units: vec![ship], x: 60 * TILE, y: 42 * TILE, attack: false, queued: false });
        game.run(20);
        let target = dummy(&mut game, "clubman", 60, 45);
        let full = game.hp(target);
        game.run(5);
        full - game.hp(target)
    };
    assert_eq!(hurt(""), 0);
    assert!(hurt("knack: (fires_aboard: true),") > 0);
}

#[test]
fn bgs_6_a_hidden_unit_and_a_drone_that_hops() {
    let mut game = army("Inf", "(1, 1)", "knack: (reveal: 3),");
    game.world.enable_fog();
    let unit = guard(&mut game, 40, 40);
    game.order(0, Command::Stance { units: vec![unit], stance: Stance::HoldFire });
    let watcher = dummy(&mut game, "clubman", 46, 40);
    game.run(2);
    let shot = |game: &mut Game| {
        game.order(1, Command::Attack { units: vec![watcher], target: unit, queued: false });
        let before = game.hp(unit);
        game.run(12);
        before - game.hp(unit)
    };
    assert_eq!(shot(&mut game), 0, "lawan tidak bisa menyerang yang tidak ia lihat");
    dummy(&mut game, "clubman", 41, 42);
    game.run(2);
    assert!(shot(&mut game) > 0, "ada yang cukup dekat untuk menunjukkannya");

    let mut game = army("Air", "(10, 10)", "knack: (hops: true),");
    game.world.set_age(0, 10);
    let truck = game.unit(game.kind("supply-truck"), 0, 40, 40);
    let drones: Vec<EntityId> = (0..3).map(|index| guard(&mut game, 41, 40 + index)).collect();
    game.run(1);
    game.order(0, Command::Board { units: drones.clone(), into: truck, queued: false });
    game.order(0, Command::Move { units: vec![truck], x: 60 * TILE, y: 40 * TILE, attack: false, queued: false });
    game.run(6);
    let aboard = |game: &Game| drones.iter().filter(|drone| game.world.host_of(**drone) == Some(truck)).count();
    assert_eq!(aboard(&game), 2, "tempatnya hanya dua");
    game.order(0, Command::Unload { from: vec![truck], x: -1, y: -1 });
    game.run(1);
    assert_eq!(aboard(&game), 0, "lepas selagi kendaraannya berjalan");
    let here = game.world.position(truck).unwrap().0;
    game.run(2);
    assert!(game.world.position(truck).unwrap().0 > here, "kendaraannya tetap berjalan");
}

#[test]
fn bgs_19_a_braced_unit_fires_faster() {
    // Tick sampai sasaran yang sama gugur, setelah penembaknya berdiri diam.
    let spent = |fields: &str| {
        let mut game = army("Rng", "(4, 5)", fields);
        game.world.set_age(0, 4);
        let archer = guard(&mut game, 40, 40);
        let target = dummy(&mut game, "long-spearman", 43, 40);
        game.run(3);
        game.order(0, Command::Attack { units: vec![archer], target, queued: false });
        let mut ticks: i32 = 0;
        while game.hp(target) > 0 {
            game.world.step();
            ticks += 1;
        }
        ticks
    };
    let (plain, braced) = (spent(""), spent("traits: [(effect: Stat(stat: Rate, percent: 50), when: Still(2))],"));
    assert!((60..=75).contains(&(braced * 100 / plain)), "{braced} dibanding {plain}");

    // Yang berjalan kehilangan sifatnya, lalu mendapatkannya lagi setelah diam.
    let mut game = army("Rng", "(4, 5)", "traits: [(effect: Stat(stat: Range, flat: 1000), when: Still(2))],");
    game.world.set_age(0, 4);
    let archer = guard(&mut game, 40, 40);
    game.run(3);
    let calm = game.shown(0, archer).range;
    let there = Command::Move { units: vec![archer], x: 50 * TILE, y: 40 * TILE, attack: false, queued: false };
    game.order(0, there);
    game.run(2);
    assert_eq!(game.shown(0, archer).range, calm - 10, "sedang berjalan");
    game.run(15);
    assert_eq!(game.shown(0, archer).range, calm, "sudah diam lagi");
}

#[test]
fn bgs_19_named_companions_lend_strength() {
    let trait_ = "traits: [(effect: Stat(stat: Attack, percent: 20), when: Beside((classes: [Rng]), 5))],";
    let mut game = army("Inf", "(4, 5)", trait_);
    game.world.set_age(0, 4);
    let alone = guard(&mut game, 40, 40);
    let base = game.shown(0, alone).attack;
    let friend = game.unit(game.kind("crossbowman"), 0, 43, 40);
    game.run(2);
    assert!((game.shown(0, alone).attack * 100 / base - 120).abs() <= 1, "{} dari {base}", game.shown(0, alone).attack);
    // Kawan yang jauh, kelas lain, dan milik lawan tidak dihitung.
    let away = Command::Move { units: vec![friend], x: 55 * TILE, y: 40 * TILE, attack: false, queued: false };
    game.order(0, away);
    game.unit(game.kind("knight"), 0, 42, 41);
    dummy(&mut game, "crossbowman", 41, 43);
    game.run(15);
    assert_eq!(game.shown(0, alone).attack, base);
}

#[test]
fn bgs_6_a_drilled_unit_starts_experienced() {
    let mut game = army("Inf", "(4, 5)", "knack: (rank: 1),");
    game.world.set_age(0, 4);
    let kind = game.kind("zzz_guard");
    let barracks = game.place(0, BuildingKind::Barracks, 30, 30);
    let before = game.world.ids();
    game.order(0, Command::Train { building: barracks, unit: kind });
    game.run(60);
    let fresh = game.world.ids().into_iter().find(|id| !before.contains(id)).unwrap();
    assert_eq!(game.world.rank_of(fresh), Some(1));
    assert_eq!(game.shown(0, fresh).hp, game.shown(0, fresh).max_hp, "HP-nya penuh menurut pangkatnya");
}
