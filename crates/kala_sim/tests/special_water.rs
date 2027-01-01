#![allow(clippy::unwrap_used, reason = "test")]
//! Aturan khusus bangsa (`BGS-19`) yang mengubah jalur kapal.

mod common;

use common::Game;
use kala_data::{
    BuildingKind, Clip, Command, EntityId, MarkView, Pact, Resource, SiteRefusal, Snapshot, TILE, Terrain, mark,
};
use kala_sim::World;

const CANAL: BuildingKind = BuildingKind::Canal;

fn start(rule: &str, age: u8) -> Game {
    let mut game = Game::nation(&if rule.is_empty() { String::new() } else { format!("(effect: Rule({rule}))") });
    game.world.set_age(0, age);
    game
}

fn ship(game: &mut Game, kind: &str, player: u8, (x, y): (i32, i32)) -> EntityId {
    let kind = game.kind(kind);
    game.unit(kind, player, x, y)
}

fn sail(game: &mut Game, player: u8, unit: EntityId, (x, y): (i32, i32)) {
    let (x, y) = (x * TILE + 512, y * TILE + 512);
    game.order(player, Command::Move { units: vec![unit], x, y, attack: false, queued: false });
}

fn at(game: &Game, unit: EntityId) -> (i32, i32) {
    let (x, y) = game.world.position(unit).unwrap();
    (x / TILE, y / TILE)
}

/// Yang tampil untuk pemain ini.
fn snapshot(game: &Game, viewer: u8) -> Snapshot {
    let (mut bytes, mut shown) = (Vec::new(), Snapshot::default());
    game.world.write_snapshot(Some(viewer), &mut bytes);
    shown.read(&bytes).unwrap();
    shown
}

fn terrain(game: &Game, (x, y): (i32, i32)) -> Terrain {
    game.world.map().terrain_at(game.world.map().cell(x, y).unwrap())
}

// Canal

/// Dua laut di dalam wilayah pemain 0, dipisahkan tiga baris daratan di baris 34 sampai 36.
fn isthmus(rule: &str) -> Game {
    let mut game = start(rule, 6);
    game.paint(Terrain::Deep, 0..60, 28..34);
    game.paint(Terrain::Deep, 0..60, 37..48);
    game.run(1);
    game
}

#[test]
fn bgs_19_a_canal_joins_two_seas_and_land_still_crosses_it() {
    let refusal = |game: &Game, x: i32, y: i32| game.world.site_refusal(0, CANAL, x, y);
    assert_eq!(refusal(&isthmus(""), 20, 34), Some(SiteRefusal::Unavailable));
    let mut game = isthmus("Canal");
    assert_eq!(refusal(&game, 20, 34), None);
    assert_eq!(refusal(&game, 20, 35), Some(SiteRefusal::Landlocked), "harus bersambung ke air");
    assert_eq!(refusal(&game, 20, 30), Some(SiteRefusal::Ground), "bukan di air");

    let galleon = ship(&mut game, "galleon", 0, (20, 31));
    sail(&mut game, 0, galleon, (20, 44));
    game.run(15);
    assert!(at(&game, galleon).1 < 34, "belum ada jalan: {:?}", at(&game, galleon));

    let (crew, stock) = (game.workers(0, 10, 18, 35), game.stock(0, Resource::Mineral));
    for (index, y) in (34..37).enumerate() {
        assert_eq!(refusal(&game, 20, y), None, "bersambung ke petak yang belum jadi");
        game.order(0, Command::Build { units: crew.clone(), kind: CANAL, x: 20, y: y as u16, queued: index > 0 });
    }
    assert_eq!(stock - game.stock(0, Resource::Mineral), 120, "40 Mineral per petak");
    game.run(40);
    let dug = game.world.building_ids(0, Some(CANAL));
    assert!(dug.len() == 3 && dug.iter().all(|id| game.built(*id)), "kanalnya tetap berdiri");
    assert!((34..37).all(|y| terrain(&game, (20, y)) == Terrain::Deep));

    sail(&mut game, 0, galleon, (20, 44));
    game.run(15);
    assert!(at(&game, galleon).1 >= 42, "kapal besar lewat kanal: {:?}", at(&game, galleon));
    let guard = ship(&mut game, "swordsman", 0, (14, 35));
    sail(&mut game, 0, guard, (26, 35));
    game.run(20);
    assert_eq!(at(&game, guard), (26, 35), "pasukan darat tetap bisa menyeberang");

    // Kanal yang hancur tertimbun lagi, dan kapal di dalamnya menyingkir.
    let stuck = ship(&mut game, "galleon", 0, (20, 35));
    game.world.hurt_building(dug[1], 100_000);
    game.run(1);
    assert_eq!(terrain(&game, (20, 35)), Terrain::Grass);
    assert_eq!(terrain(&game, at(&game, stuck)), Terrain::Deep);
    sail(&mut game, 0, galleon, (20, 30));
    game.run(15);
    assert!(at(&game, galleon).1 >= 36, "jalannya putus lagi");
}

#[test]
fn bgs_19_a_nation_digs_at_most_twenty_canal_squares() {
    let mut game = isthmus("Canal");
    for index in 0..20 {
        assert_eq!(game.world.site_refusal(0, CANAL, 30, 34), None, "{index}");
        game.place(0, CANAL, 5 + index, 34);
    }
    assert_eq!(game.world.site_refusal(0, CANAL, 30, 34), Some(SiteRefusal::Limit));
}

/// Kekayaan kedua pemain setelah kapal dagang pemain 0 sepuluh menit bolak-balik lewat kanal pemain 1.
fn canal_trade(pact: Pact) -> [i32; 2] {
    let mut game = Game::rival_nation("(effect: Rule(Canal))");
    game.world.set_age(1, 5);
    game.paint(Terrain::Shallow, 0..47, 60..64);
    game.paint(Terrain::Shallow, 50..96, 60..64);
    game.world.settle_pact(0, 1, pact);
    for x in 47..50 {
        game.place(1, CANAL, x, 61);
    }
    game.place(0, BuildingKind::Dock, 5, 57);
    let far = game.place(0, BuildingKind::Dock, 90, 57);
    game.run(1);
    let trader = ship(&mut game, "trade-ship", 0, (6, 61));
    game.order(0, Command::Route { units: vec![trader], to: far, queued: false });
    game.run(600);
    [0, 1].map(|player| game.stock(player, Resource::Wealth))
}

#[test]
fn bgs_19_foreign_merchants_pay_at_the_canal() {
    let (free, tolled) = (canal_trade(Pact::Alliance), canal_trade(Pact::Peace));
    let (paid, got) = (free[0] - tolled[0], tolled[1] - free[1]);
    assert!(got > 5, "hanya {got}");
    assert!((paid - got).abs() <= 1, "{paid} dibayar, {got} diterima");
}

// Portage

/// Daratan selebar ini di antara dua perairan, tegak lurus arah kapal.
fn narrows(rule: &str, width: u32, land: Terrain) -> Game {
    let mut game = start(rule, 5);
    game.paint(Terrain::Deep, 30..40, 30..60);
    game.paint(land, 40..40 + width, 0..96);
    game.paint(Terrain::Deep, 40 + width..60, 30..60);
    game.run(1);
    game
}

#[test]
fn bgs_19_small_boats_are_hauled_across_narrow_land() {
    let crossed = |mut game: Game, kind: &str, player: u8| {
        let boat = ship(&mut game, kind, player, (38, 46));
        sail(&mut game, player, boat, (54, 46));
        game.run(40);
        at(&game, boat).0 >= 50
    };
    assert!(!crossed(narrows("", 8, Terrain::Grass), "scout-boat", 0), "bangsa lain tidak bisa");
    assert!(crossed(narrows("Portage", 8, Terrain::Grass), "scout-boat", 0));
    assert!(!crossed(narrows("Portage", 9, Terrain::Grass), "scout-boat", 0), "terlalu lebar");
    for wild in [Terrain::Mountain, Terrain::Forest] {
        assert!(!crossed(narrows("Portage", 8, wild), "scout-boat", 0), "bukan lewat {wild:?}");
    }
    assert!(!crossed(narrows("Portage", 8, Terrain::Grass), "galleon", 0), "kapal besar terlalu berat");
    assert!(!crossed(narrows("Portage", 8, Terrain::Grass), "scout-boat", 1), "kapal lawan tidak bisa");
}

#[test]
fn bgs_19_a_hauled_boat_crawls_at_a_third_of_its_speed() {
    let mut game = narrows("Portage", 8, Terrain::Grass);
    let boat = ship(&mut game, "scout-boat", 0, (31, 46));
    sail(&mut game, 0, boat, (54, 46));
    let pace = |game: &mut Game| {
        let before = game.world.position(boat).unwrap().0;
        game.run(1);
        game.world.position(boat).unwrap().0 - before
    };
    let noted = |game: &Game| game.shown(0, boat).notes.iter().any(|note| note.key == "note-hauled");
    let clip = |game: &Game| snapshot(game, 0).units.iter().find(|unit| unit.id == boat.0).unwrap().clip;
    let afloat = pace(&mut game);
    assert!(!noted(&game) && clip(&game) != Clip::Idle as u8, "di air kapalnya berlayar");
    while at(&game, boat).0 < 42 {
        game.run(1);
    }
    let hauled = pace(&mut game);
    assert!((hauled * 100 / afloat - 30).abs() <= 3, "{hauled} dari {afloat}");
    assert!(noted(&game) && clip(&game) == Clip::Idle as u8, "di darat kapalnya tidak meninggalkan buih");
}

// RiverChain

/// Sungai selebar ini dari tepi ke tepi peta, dengan benteng pemain 0 di sisi kirinya.
fn river(rule: &str, width: u32) -> (Game, EntityId) {
    let mut game = start(rule, 5);
    game.paint(Terrain::Shallow, 30..30 + width, 0..96);
    let fort = game.place(0, BuildingKind::Fortress, 25, 40);
    game.run(2);
    (game, fort)
}

/// Kapal pemain ini selamat berlayar dari hulu ke hilir, melewati benteng.
fn passes(game: &mut Game, player: u8) -> bool {
    let boat = ship(game, "sailing-warship", player, (32, 20));
    sail(game, player, boat, (32, 70));
    game.run(40);
    game.world.position(boat).is_some_and(|(_, y)| y / TILE >= 65)
}

#[test]
fn bgs_19_a_fortress_closes_the_river_to_its_enemies() {
    assert!(passes(&mut river("", 6).0, 1), "benteng bangsa lain tidak menutup sungai");
    assert!(!passes(&mut river("RiverChain", 6).0, 1));
    assert!(!passes(&mut river("RiverChain", 12).0, 1));
    assert!(passes(&mut river("RiverChain", 13).0, 1), "terlalu lebar untuk satu rantai");
    assert!(passes(&mut river("RiverChain", 6).0, 0), "kapal sendiri lewat");

    let (mut game, _) = river("RiverChain", 6);
    game.world.settle_pact(0, 1, Pact::Peace);
    game.run(1);
    assert!(passes(&mut game, 1), "yang berdamai boleh lewat");

    let (mut game, fort) = river("RiverChain", 6);
    game.world.hurt_building(fort, 100_000);
    game.run(1);
    assert!(passes(&mut game, 1), "rantainya jatuh bersama bentengnya");
}

#[test]
fn bgs_19_ships_on_the_spot_move_aside_when_the_chain_goes_up() {
    let mut game = start("RiverChain", 5);
    game.paint(Terrain::Shallow, 30..36, 0..96);
    let boats: Vec<EntityId> = (40..44).map(|y| ship(&mut game, "scout-boat", 1, (32, y))).collect();
    game.place(0, BuildingKind::Fortress, 25, 40);
    game.run(2);
    let chain = chains(&game, 0);
    assert_eq!(chain.len(), 1);
    let (links, span) = (chain[0].y / TILE, i32::from(chain[0].kind));
    assert_eq!(span, 6);
    for boat in boats {
        assert_ne!(at(&game, boat).1, links, "masih di atas rantai");
        assert_eq!(terrain(&game, at(&game, boat)), Terrain::Shallow);
    }
}

/// Rantai yang tampil untuk pemain ini.
fn chains(game: &Game, viewer: u8) -> Vec<MarkView> {
    snapshot(game, viewer).marks.into_iter().filter(|mark| mark.what == mark::CHAIN).collect()
}

#[test]
fn bgs_19_a_chained_river_survives_saving() {
    let (mut game, _) = river("RiverChain", 6);
    let boat = ship(&mut game, "scout-boat", 1, (32, 20));
    sail(&mut game, 1, boat, (32, 70));
    game.run(3);
    let mut again = World::load(game.world.data(), &game.world.save()).unwrap();
    for _ in 0..300 {
        game.world.step();
        again.step();
        assert_eq!(game.world.state_hash(), again.state_hash());
    }
}
