#![allow(clippy::unwrap_used, reason = "test")]
//! Aturan khusus bangsa (`BGS-19`) untuk perang dan dagang.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Formation, Pact, Resource, TILE, Terrain};

/// Bangsa uji di kursi 1. `hurt_building` selalu dianggap serangan pemain 0.
fn rival(rule: &str) -> Game {
    Game::rival_nation(&power(rule))
}

fn own(rule: &str) -> Game {
    Game::nation(&power(rule))
}

fn power(rule: &str) -> String {
    if rule.is_empty() { String::new() } else { format!("(effect: Rule({rule}))") }
}

/// Unit sejenis milik pemain ini yang masih hidup.
fn count(game: &Game, player: u8, kind: u8) -> usize {
    let own = |id: &EntityId| game.world.kind_of(*id) == Some(kind) && game.world.owner(*id) == Some(player);
    game.world.ids().into_iter().filter(own).count()
}

fn squad(game: &mut Game, kind: &str, player: u8, number: i32, (x, y): (i32, i32)) -> Vec<EntityId> {
    let kind = game.kind(kind);
    (0..number).map(|index| game.unit(kind, player, x + index % 4, y + index / 4)).collect()
}

fn go(game: &mut Game, player: u8, units: &[EntityId], (x, y): (i32, i32), attack: bool) {
    let (x, y) = (x * TILE + 512, y * TILE + 512);
    game.order(player, Command::Move { units: units.to_vec(), x, y, attack, queued: false });
}

/// Jarak unit ini dari satu petak, dalam petak.
fn away(game: &Game, unit: EntityId, at: (i32, i32)) -> i32 {
    let (x, y) = game.world.position(unit).unwrap();
    (x / TILE - at.0).abs().max((y / TILE - at.1).abs())
}

// SeaToll

/// Kekayaan kedua pemain setelah kapal dagang pemain 0 sepuluh menit bolak-balik lewat perairan pemain 1.
fn strait(rule: &str, sails: bool, pact: Pact) -> [i32; 2] {
    let mut game = rival(rule);
    game.world.set_age(1, 5);
    game.paint(Terrain::Shallow, 0..96, 60..64);
    game.world.settle_pact(0, 1, pact);
    game.place(0, BuildingKind::Dock, 5, 57);
    let far = game.place(0, BuildingKind::Dock, 90, 57);
    game.run(1);
    if sails {
        let kind = game.kind("trade-ship");
        let ship = game.unit(kind, 0, 6, 61);
        game.order(0, Command::Route { units: vec![ship], to: far, queued: false });
    }
    game.run(600);
    [0, 1].map(|player| game.stock(player, Resource::Wealth))
}

#[test]
fn bgs_19_foreign_ships_pay_a_tenth_of_their_cargo_in_the_strait() {
    let trade = strait("", true, Pact::Peace)[0] - strait("", false, Pact::Peace)[0];
    assert!(trade > 50, "hanya {trade}");
    let (free, tolled) = (strait("", true, Pact::Peace), strait("SeaToll", true, Pact::Peace));
    let (paid, got) = (free[0] - tolled[0], tolled[1] - free[1]);
    assert!((paid - got).abs() <= 1, "{paid} dibayar, {got} diterima");
    assert!((trade * 7 / 100..=trade * 12 / 100).contains(&got), "{got} dari muatan {trade}");
    assert_eq!(strait("SeaToll", true, Pact::Alliance), strait("", true, Pact::Alliance), "sekutu bebas tol");
}

// Guardians

#[test]
fn bgs_19_those_at_war_with_a_guarded_nation_earn_a_fifth_less() {
    let mut game = rival("Guardians");
    let mut plain = rival("");
    for game in [&mut game, &mut plain] {
        game.world.set_age(0, 5);
        game.run(5);
    }
    let full = plain.income(0, Resource::Wealth);
    assert!(full >= 20, "hanya {full}");
    assert!((game.income(0, Resource::Wealth) - full * 80 / 100).abs() <= 1, "perang");
    assert_eq!(game.income(0, Resource::Food), plain.income(0, Resource::Food), "yang lain tetap");
    assert!(game.shown(0, game.town(0)).notes.iter().any(|note| note.key == "note-guarded"), "lawannya diberi tahu");
    game.world.settle_pact(0, 1, Pact::Peace);
    game.run(55);
    assert!(game.income(0, Resource::Wealth) < full, "semenit setelah damai masih terasa");
    game.run(10);
    assert_eq!(game.income(0, Resource::Wealth), full);
}

// NeutralFlag

#[test]
fn bgs_19_a_neutral_flag_protects_merchants_outside_enemy_waters() {
    let sea = |rule: &str, at: (i32, i32)| {
        let mut game = own(rule);
        game.paint(Terrain::Deep, 30..66, 40..66);
        let (trader, warship) = (game.kind("trade-ship"), game.kind("galley"));
        let cargo = game.unit(trader, 0, at.0, at.1);
        let hunter = game.unit(warship, 1, at.0 + 3, at.1);
        (game, cargo, hunter)
    };
    let open = (42, 46);
    let chased = |(mut game, cargo, hunter): (Game, EntityId, EntityId)| {
        let full = game.hp(cargo);
        game.run(8);
        game.order(1, Command::Attack { units: vec![hunter], target: cargo, queued: false });
        game.run(8);
        game.hp(cargo) < full
    };
    assert!(chased(sea("", open)), "bangsa lain tetap diserang");
    assert!(!chased(sea("NeutralFlag", open)), "aman di laut lepas");
    assert!(chased(sea("NeutralFlag", (61, 64))), "tidak di perairan musuh");

    // Kapal perangnya menyerang lebih dulu, jadi benderanya hilang semenit.
    let (mut game, cargo, _) = sea("NeutralFlag", open);
    let full = game.hp(cargo);
    let (raider, prey) = (game.kind("galley"), game.kind("fishing-boat"));
    let raider = game.unit(raider, 0, 34, 60);
    let prey = game.unit(prey, 1, 36, 60);
    game.run(3);
    assert!(game.hp(prey) < 100_000 && game.hp(cargo) < full, "benderanya hilang");
    for id in [raider, prey] {
        game.world.despawn(id);
    }
    game.run(70);
    let now = game.hp(cargo);
    game.run(10);
    assert_eq!(game.hp(cargo), now, "berlaku lagi setelah semenit tenang");
}

// ScorchedEarth

#[test]
fn bgs_19_ruined_workplaces_hurt_the_raiders_around_them() {
    let ruin = |rule: &str, kind: BuildingKind| {
        let mut game = rival(rule);
        game.world.set_age(1, 3);
        let site = game.place(1, kind, 50, 40);
        let near = squad(&mut game, "swordsman", 0, 1, (49, 41))[0];
        let far = squad(&mut game, "swordsman", 0, 1, (58, 41))[0];
        let friend = squad(&mut game, "swordsman", 1, 1, (51, 39))[0];
        for units in [vec![near, far], vec![friend]] {
            let owner = game.world.owner(units[0]).unwrap();
            game.order(owner, Command::Stance { units, stance: kala_data::Stance::HoldFire });
        }
        let full = [near, far, friend].map(|unit| game.hp(unit));
        game.world.hurt_building(site, 100_000);
        game.world.step();
        let now = [near, far, friend].map(|unit| game.hp(unit));
        [0, 1, 2].map(|index| full[index] - now[index])
    };
    assert_eq!(ruin("", BuildingKind::LumberCamp), [0; 3]);
    let [near, far, friend] = ruin("ScorchedEarth", BuildingKind::LumberCamp);
    assert!(near >= 50, "hanya {near}");
    assert_eq!((far, friend), (0, 0), "dua petak, dan hanya musuh");
    assert_eq!(ruin("ScorchedEarth", BuildingKind::House), [0; 3], "hanya bangunan ekonomi");
}

// MountainLevy

#[test]
fn bgs_19_workers_fight_like_infantry_in_their_own_mountains() {
    let mut game = own("MountainLevy");
    game.world.set_age(0, 4);
    game.paint(Terrain::Mountain, 26..32, 14..34);
    game.paint(Terrain::Mountain, 46..52, 40..50);
    game.run(1);
    let inf = game.kind("man-at-arms");
    let soldier = game.unit(inf, 0, 18, 30);
    let worker = game.workers(0, 1, 16, 30)[0];
    game.run(3);
    let (weak, strong) = (game.shown(0, worker), game.shown(0, soldier));
    assert!(weak.attack < strong.attack, "di padang rumput ia pekerja biasa");
    game.world.hurt_unit(worker, game.hp(worker) / 2);
    go(&mut game, 0, &[worker], (29, 24), false);
    game.run(25);
    let levied = game.shown(0, worker);
    assert_eq!((levied.attack, levied.armor, levied.max_hp), (strong.attack, strong.armor, strong.max_hp));
    assert!((levied.hp * 100 / levied.max_hp - 50).abs() <= 3, "persentase HP-nya tetap: {}", levied.hp);
    go(&mut game, 0, &[worker], (18, 32), false);
    game.run(25);
    let back = game.shown(0, worker);
    assert_eq!((back.attack, back.max_hp), (weak.attack, weak.max_hp), "kembali menjadi pekerja");
    let abroad = game.workers(0, 1, 48, 44)[0];
    game.run(3);
    assert_eq!(game.shown(0, abroad).attack, weak.attack, "hanya di wilayah sendiri");
}

#[test]
fn bgs_19_mountain_workers_drive_raiders_off_and_go_back_to_work() {
    let attacked = |rule: &str| {
        let mut game = own(rule);
        game.world.set_age(0, 4);
        // Di luar jangkauan panah Balai Kota.
        game.paint(Terrain::Mountain, 31..39, 20..30);
        let mine = game.place(0, BuildingKind::LumberCamp, 33, 23);
        let crew = game.workers(0, 5, 32, 26);
        game.work(0, &crew, mine);
        game.run(10);
        let raider = squad(&mut game, "clubman", 1, 1, (38, 26))[0];
        game.run(25);
        (game.world.position(raider).is_none(), game.world.crew_of(mine).len())
    };
    assert!(!attacked("").0);
    assert_eq!(attacked("MountainLevy"), (true, 5), "perampoknya gugur, dan mereka kembali bekerja");
}

// NoStandingArmy

#[test]
fn bgs_19_a_nation_without_an_army_calls_its_people() {
    let mut game = rival("NoStandingArmy");
    assert_eq!([0, 1].map(|player| game.world.opens_at(player, BuildingKind::Barracks)), [1, 4]);
    game.world.set_age(1, 3);
    let (town, inf) = (game.town(1), game.kind("swordsman"));
    game.world.hurt_building(town, 10);
    game.run(1);
    assert_eq!(count(&game, 1, inf), 4, "empat milisi");
    game.run(30);
    game.world.hurt_building(town, 10);
    game.run(1);
    assert!(count(&game, 1, inf) <= 4, "belum dua menit");
    game.run(95);
    assert_eq!(count(&game, 1, inf), 0, "bubar sendiri");
    game.world.hurt_building(town, 10);
    game.run(1);
    assert_eq!(count(&game, 1, inf), 4, "lagi setelah dua menit");
}

// SafeReturn

#[test]
fn bgs_19_a_squad_that_returns_whole_brings_a_recruit() {
    // Regu sebanyak ini mengalahkan satu lawan di tengah peta, lalu pulang. Yang pertama bisa sudah sekarat.
    let sortie = |rule: &str, size: i32, dying: bool| {
        let mut game = own(rule);
        game.world.set_age(0, 3);
        let inf = game.kind("swordsman");
        let troops = squad(&mut game, "swordsman", 0, size, (46, 46));
        if dying {
            game.world.hurt_unit(troops[0], 100_000);
        }
        squad(&mut game, "swordsman", 1, 1, (45, 45));
        game.run(25);
        let left = count(&game, 0, inf);
        let alive: Vec<EntityId> = troops.into_iter().filter(|id| game.world.position(*id).is_some()).collect();
        go(&mut game, 0, &alive, (24, 30), false);
        game.run(45);
        (game, left, inf)
    };
    let (mut game, left, inf) = sortie("SafeReturn", 8, false);
    assert_eq!((left, count(&game, 0, inf)), (8, 9), "pulang utuh");
    // Pertempuran kedua terlalu cepat menyusul.
    squad(&mut game, "clubman", 1, 1, (25, 32));
    game.run(20);
    assert_eq!(count(&game, 0, inf), 9, "jedanya 80 detik");
    let (game, left, inf) = sortie("SafeReturn", 9, true);
    assert_eq!((left, count(&game, 0, inf)), (8, 8), "ada yang gugur");
    let (game, _, inf) = sortie("SafeReturn", 7, false);
    assert_eq!(count(&game, 0, inf), 7, "regunya terlalu kecil");
    let (game, _, inf) = sortie("", 8, false);
    assert_eq!(count(&game, 0, inf), 8);
}

// WarNotice

#[test]
fn bgs_19_war_with_a_neutral_nation_needs_ninety_seconds_notice() {
    let declared = |by: u8, with: u8| {
        let mut game = own("WarNotice");
        assert_eq!([(0, 1), (0, 2), (1, 2)].map(|(a, b)| game.world.pact(a, b)), [Pact::Peace, Pact::Peace, Pact::War]);
        game.order(by, Command::Pact { with, pact: Pact::War });
        let notice = game.world.panel(0, &[]).players[1].clone();
        game.run(88);
        let before = game.world.pact(by, with);
        game.run(3);
        (before, game.world.pact(by, with), notice)
    };
    let (before, after, notice) = declared(1, 0);
    assert_eq!((before, after), (Pact::Peace, Pact::War), "lawan menyatakan perang");
    assert!(format!("{notice:?}").contains("90"), "hitung mundurnya terlihat: {notice:?}");
    assert_eq!(declared(0, 1).0, Pact::Peace, "berlaku dua arah");

    // Yang lain tetap 20 detik.
    let mut game = own("WarNotice");
    game.world.settle_pact(1, 2, Pact::Peace);
    game.order(1, Command::Pact { with: 2, pact: Pact::War });
    game.run(21);
    assert_eq!(game.world.pact(1, 2), Pact::War);
}

#[test]
fn bgs_19_a_neutral_nation_is_warned_in_team_games_too() {
    let mut game = own("WarNotice");
    game.world.form_teams(std::array::from_fn(|seat| if seat == 0 { 1 } else { 2 }));
    assert_eq!(
        [(0, 1), (0, 2), (1, 2)].map(|(a, b)| game.world.pact(a, b)),
        [Pact::Peace, Pact::Peace, Pact::Alliance]
    );
    game.order(1, Command::Pact { with: 0, pact: Pact::War });
    game.order(1, Command::Pact { with: 2, pact: Pact::War });
    game.run(91);
    assert_eq!([(0, 1), (0, 2), (1, 2)].map(|(a, b)| game.world.pact(a, b)), [Pact::War, Pact::Peace, Pact::Alliance]);
    game.order(1, Command::Pact { with: 0, pact: Pact::Peace });
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    assert_eq!(game.world.pact(0, 1), Pact::War, "tim tidak bisa berdamai lagi");
}

// BaseLease

#[test]
fn bgs_19_allies_station_ten_units_at_a_leased_dock() {
    let mut game = rival("BaseLease");
    game.paint(Terrain::Shallow, 40..50, 50..56);
    let dock = game.place(1, BuildingKind::Dock, 44, 47);
    let troops = squad(&mut game, "swordsman", 0, 12, (40, 42));
    game.world.settle_pact(0, 1, Pact::Peace);
    game.order(0, Command::Board { units: troops.clone(), into: dock, queued: false });
    game.run(12);
    assert!(game.world.guests_of(dock).is_empty(), "hanya sekutu");
    game.world.settle_pact(0, 1, Pact::Alliance);
    game.order(0, Command::Board { units: troops, into: dock, queued: false });
    game.run(12);
    assert_eq!(game.world.guests_of(dock).len(), 10);
    let shown = game.world.panel(0, &[dock]);
    assert_eq!(shown.selection.unwrap().load, Some([10, 10]));
    assert!(shown.buttons.iter().any(|button| button.key == "action-unload"), "sekutu bisa mengeluarkannya");
    game.order(0, Command::Unload { from: vec![dock], x: -1, y: -1 });
    assert!(game.world.guests_of(dock).is_empty());

    // Sewanya berakhir bersama aliansinya.
    let troops = game.world.ids().into_iter().filter(|id| game.world.owner(*id) == Some(0) && !id.is_building());
    let troops: Vec<EntityId> = troops.collect();
    game.order(0, Command::Board { units: troops, into: dock, queued: false });
    game.run(12);
    assert_eq!(game.world.guests_of(dock).len(), 10);
    game.world.settle_pact(0, 1, Pact::Peace);
    game.run(2);
    assert!(game.world.guests_of(dock).is_empty(), "semua harus keluar");
}

// Tunnels

#[test]
fn bgs_19_infantry_tunnels_between_barracks_five_at_a_time() {
    let dig = |rule: &str, to: (i32, i32)| {
        let mut game = own(rule);
        let from = game.place(0, BuildingKind::Barracks, 28, 20);
        let end = game.place(0, BuildingKind::Barracks, to.0, to.1);
        let troops = squad(&mut game, "swordsman", 0, 10, (28, 25));
        game.order(0, Command::Board { units: troops.clone(), into: from, queued: false });
        game.run(8);
        let inside = game.world.guests_of(from).len();
        let (x, y) = ((to.0 + 1) * TILE + 512, (to.1 + 1) * TILE + 512);
        let click = game.world.point(0, &[from], kala_data::PointMode::Smart, 0, (x, y), Some(end), false);
        game.order(0, Command::Unload { from: vec![from], x, y });
        let there = |game: &Game| {
            let out = troops.iter().filter(|id| game.world.host_of(**id).is_none());
            out.filter(|id| away(game, **id, to) <= 8).count()
        };
        let mut arrived = Vec::new();
        for _ in 0..3 {
            game.run(8);
            arrived.push(there(&game));
        }
        (inside, arrived, matches!(click, Some(Command::Unload { .. })))
    };
    assert_eq!(dig("", (28, 50)).0, 0, "barak bangsa lain tidak bisa dimasuki");
    assert_eq!(dig("Tunnels", (28, 50)), (10, vec![0, 5, 10], true));
    assert_eq!(dig("Tunnels", (28, 66)), (10, vec![0; 3], false), "paling jauh 40 petak");
}

// WagonFort

#[test]
fn bgs_19_six_wagons_shelter_the_infantry_inside_them() {
    let camp = |rule: &str, wagons: i32| {
        let mut game = own(rule);
        let fort = squad(&mut game, "trebuchet", 0, wagons, (44, 44));
        game.order(0, Command::Formation { units: fort.clone(), formation: Formation::WagonFort });
        game.run(12);
        let places: Vec<(i32, i32)> = fort.iter().map(|id| game.world.position(*id).unwrap()).collect();
        let sum = places.iter().fold((0, 0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
        let middle = (sum.0 / wagons / TILE, sum.1 / wagons / TILE);
        let inside = squad(&mut game, "swordsman", 0, 1, middle)[0];
        let outside = squad(&mut game, "swordsman", 0, 1, (middle.0 + 14, middle.1))[0];
        game.run(3);
        let archer = game.kind("crossbowman");
        let loss = [inside, outside].map(|unit| {
            let full = game.hp(unit);
            game.world.shoot(unit, 60, archer);
            full - game.hp(unit)
        });
        // Perintah jalan diabaikan selama formasinya masih ini.
        go(&mut game, 0, &fort, (60, 44), false);
        game.run(6);
        let still = fort.iter().zip(&places).all(|(id, at)| game.world.position(*id) == Some(*at));
        (game, fort, loss, still)
    };
    let (mut game, fort, [inside, outside], still) = camp("WagonFort", 6);
    assert!((inside * 100 / outside - 70).abs() <= 3, "{inside} dibanding {outside}");
    assert!(still, "benteng gerobak tidak bergerak");
    let start = game.world.position(fort[0]).unwrap();
    game.order(0, Command::Formation { units: fort.clone(), formation: Formation::Line });
    go(&mut game, 0, &fort, (60, 44), false);
    game.run(6);
    assert_ne!(game.world.position(fort[0]), Some(start), "bubar lalu jalan lagi");
    let (_, _, [inside, outside], _) = camp("WagonFort", 5);
    assert_eq!(inside, outside, "kurang satu gerobak");
    let (_, _, [inside, outside], still) = camp("", 6);
    assert!(inside == outside && !still, "bangsa lain tidak punya formasi ini");
}
