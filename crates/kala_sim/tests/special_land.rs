#![allow(clippy::unwrap_used, reason = "test")]
//! Aturan khusus bangsa (`BGS-19`) untuk lahan, pantai, dan bangunan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Resource, SiteRefusal, TILE, Terrain};

fn start(rule: &str, age: u8) -> Game {
    let mut game = Game::nation(&if rule.is_empty() { String::new() } else { format!("(effect: Rule({rule}))") });
    game.world.set_age(0, age);
    game
}

fn refusal(game: &Game, kind: BuildingKind, x: i32, y: i32) -> Option<SiteRefusal> {
    game.world.site_refusal(0, kind, x, y)
}

fn terrain(game: &Game, x: i32, y: i32) -> Terrain {
    game.world.map().terrain_at(game.world.map().cell(x, y).unwrap())
}

/// Memesan bangunan lewat perintah biasa, dengan pekerja baru di dekat titik ini.
fn order(game: &mut Game, kind: BuildingKind, (x, y): (u16, u16), crew: (i32, i32)) -> EntityId {
    let units = game.workers(0, 10, crew.0, crew.1);
    game.order(0, Command::Build { units, kind, x, y, queued: false });
    *game.world.building_ids(0, Some(kind)).last().unwrap()
}

// BuildOnWater

#[test]
fn bgs_19_houses_and_docks_stand_in_the_shallows_near_the_shore() {
    let coast = |rule: &str| {
        let mut game = start(rule, 6);
        game.paint(Terrain::Shallow, 32..60, 0..60);
        game.run(1);
        game
    };
    let (plain, mut game) = (coast(""), coast("BuildOnWater"));
    for kind in [BuildingKind::House, BuildingKind::Dock] {
        assert_eq!(refusal(&plain, kind, 33, 20), Some(SiteRefusal::Ground), "{kind:?}");
        assert_eq!(refusal(&game, kind, 33, 20), None, "{kind:?}");
    }
    assert_eq!(refusal(&game, BuildingKind::House, 31, 20), None, "sebagian di darat");
    assert_eq!(refusal(&game, BuildingKind::House, 34, 20), None);
    assert_eq!(refusal(&game, BuildingKind::House, 35, 20), Some(SiteRefusal::Remote), "lebih dari empat petak");
    assert_eq!(refusal(&game, BuildingKind::Barracks, 32, 20), Some(SiteRefusal::Ground), "hanya rumah dan dermaga");
    assert_eq!(refusal(&game, BuildingKind::House, 26, 26), None, "di darat tetap bisa");

    let before = game.world.player(0).population().1;
    let house = order(&mut game, BuildingKind::House, (33, 20), (26, 20));
    game.run(20);
    assert!(game.built(house), "dikerjakan dari pantai");
    assert!(game.world.player(0).population().1 > before);
    assert_eq!(terrain(&game, 33, 20), Terrain::Shallow, "airnya tetap air");
    game.world.hurt_building(house, 100_000);
    game.run(2);
    assert!(!game.world.map().is_free_at(33 * TILE + 512, 20 * TILE + 512), "tidak meninggalkan daratan");
}

// AtollCity

#[test]
fn bgs_19_a_city_on_the_reef_makes_its_own_island() {
    let reef = |rule: &str| {
        let mut game = start(rule, 5);
        game.paint(Terrain::Shallow, 40..80, 36..60);
        game.run(1);
        game
    };
    assert_eq!(refusal(&reef(""), BuildingKind::TownCenter, 42, 46), Some(SiteRefusal::Ground));
    let mut game = reef("AtollCity");
    assert_eq!(refusal(&game, BuildingKind::TownCenter, 42, 46), None);
    assert_eq!(refusal(&game, BuildingKind::TownCenter, 52, 46), Some(SiteRefusal::Remote), "jauh dari pekerjanya");
    assert_eq!(refusal(&game, BuildingKind::House, 42, 46), Some(SiteRefusal::Ground), "hanya kota dan ladang");

    let town = order(&mut game, BuildingKind::TownCenter, (42, 46), (34, 46));
    assert_eq!(terrain(&game, 42, 46), Terrain::Shallow, "baru menjadi pulau setelah selesai");
    let boat = game.kind("fishing-boat");
    let boat = game.unit(boat, 0, 46, 47);
    game.run(40);
    assert!(game.built(town));
    for (x, y) in [(42, 46), (45, 49), (41, 45), (46, 50)] {
        assert_ne!(terrain(&game, x, y), Terrain::Shallow, "{x}, {y}");
    }
    assert!(game.world.map().is_free_at(46 * TILE + 512, 47 * TILE + 512), "pulaunya bisa dipijak");
    assert_eq!(terrain(&game, 50, 47), Terrain::Shallow);
    let (x, y) = game.world.position(boat).unwrap();
    assert_eq!(terrain(&game, x / TILE, y / TILE), Terrain::Shallow, "kapal di sana menyingkir ke air");

    // Ladangnya menjadi tambak di air yang dangkal, asin atau tawar.
    assert_eq!(refusal(&game, BuildingKind::Farm, 47, 46), None);
    assert_eq!(refusal(&game, BuildingKind::Farm, 52, 46), Some(SiteRefusal::Adrift));
    let farm = order(&mut game, BuildingKind::Farm, (47, 46), (42, 50));
    game.run(40);
    assert!(game.built(farm));
    let shown = game.shown(0, farm);
    assert!(shown.output.unwrap().value > 0);
    assert_eq!(shown.groups[0].key, "building-pond");
}

// Polder

#[test]
fn bgs_19_polders_turn_the_shallows_into_land() {
    const POLDER: BuildingKind = BuildingKind::Polder;
    let coast = |rule: &str| {
        let mut game = start(rule, 3);
        game.paint(Terrain::Shallow, 30..50, 0..60);
        game.run(1);
        game
    };
    assert_eq!(refusal(&coast(""), POLDER, 30, 20), Some(SiteRefusal::Unavailable));
    let mut game = coast("Polder");
    assert_eq!(refusal(&game, POLDER, 30, 20), None);
    assert_eq!(refusal(&game, POLDER, 31, 20), Some(SiteRefusal::Detached), "harus menempel daratan");
    assert_eq!(refusal(&game, POLDER, 27, 27), Some(SiteRefusal::Ground), "bukan di darat");
    assert_eq!(refusal(&game, BuildingKind::House, 30, 20), Some(SiteRefusal::Ground));

    let (crew, stock) = (game.workers(0, 10, 24, 20), game.stock(0, Resource::Mineral));
    for (index, (x, y)) in [(30, 20), (31, 20), (30, 21), (31, 21)].into_iter().enumerate() {
        assert_eq!(refusal(&game, POLDER, x, y), None, "bersambung ke tanggul yang belum jadi");
        let (x, y) = (x as u16, y as u16);
        game.order(0, Command::Build { units: crew.clone(), kind: POLDER, x, y, queued: index > 0 });
    }
    assert_eq!(stock - game.stock(0, Resource::Mineral), 120, "30 Mineral per petak");
    game.run(30);
    assert!(game.world.building_ids(0, Some(POLDER)).is_empty(), "tidak tersisa sebagai bangunan");
    for (x, y) in [(30, 20), (31, 20), (30, 21), (31, 21)] {
        assert_eq!(terrain(&game, x, y), Terrain::Grass, "{x}, {y}");
    }
    assert_eq!(terrain(&game, 32, 20), Terrain::Shallow);
    assert_eq!(refusal(&game, BuildingKind::House, 30, 20), None, "tanah baru bisa dibangun");

    // Paling banyak 60 petak sepanjang laga, termasuk yang sudah menjadi daratan.
    for index in 0..56 {
        assert_eq!(refusal(&game, POLDER, 32, 20), None, "{index}");
        game.place(0, POLDER, 30 + index % 8, 30 + index / 8);
    }
    assert_eq!(refusal(&game, POLDER, 32, 20), Some(SiteRefusal::Limit));
}

// TradePost

#[test]
fn bgs_19_trade_posts_pay_from_land_nobody_owns() {
    let mut game = start("TradePost", 3);
    let post = BuildingKind::TradePost;
    assert_eq!(refusal(&start("", 3), post, 46, 46), Some(SiteRefusal::Unavailable));
    assert_eq!(refusal(&game, post, 46, 46), None);
    assert_eq!(refusal(&game, post, 27, 27), Some(SiteRefusal::Claimed), "bukan di wilayah sendiri");
    assert_eq!(refusal(&game, post, 66, 66), Some(SiteRefusal::Claimed), "atau wilayah orang lain");
    game.run(2);
    let before = game.income(0, Resource::Wealth);
    for index in 0..5 {
        game.place(0, post, 42 + 3 * index, 46);
        game.run(2);
        assert_eq!(game.income(0, Resource::Wealth), before + 15 * (index + 1));
    }
    assert_eq!(refusal(&game, post, 46, 50), Some(SiteRefusal::Limit));
}

#[test]
fn bgs_19_trade_posts_of_a_coastal_nation_need_the_shore() {
    let mut game = Game::nation("(effect: Rule(TradePost), when: NearTerrain([Shallow, Deep], 3))");
    game.world.set_age(0, 3);
    assert_eq!(refusal(&game, BuildingKind::TradePost, 46, 46), Some(SiteRefusal::Shore));
    game.paint(Terrain::Shallow, 50..60, 40..56);
    game.run(1);
    assert_eq!(refusal(&game, BuildingKind::TradePost, 46, 46), None);
}

// BorrowedBuilding

#[test]
fn bgs_19_one_borrowed_building_is_chosen_once() {
    const LOANS: &str = r#"buildings: [
        (id: "zzz_mill", replaces: Farm, recipe: "zzz_mill", status: Draft, sources: []),
        (id: "zzz_fair", replaces: Market, recipe: "zzz_fair", status: Draft, sources: []),
    ], goods: ["#;
    let mut game = Game::nation_with(|text| {
        let (from, rest) = text.split_once("bonuses: [").unwrap();
        let rest = rest.split_once("],\n").unwrap().1;
        format!("{from}bonuses: [(effect: Rule(BorrowedBuilding))],\n{rest}").replace("goods: [", LOANS)
    });
    let old = game.place(0, BuildingKind::Market, 28, 20);
    let town = game.town(0);
    let choices = |game: &Game| -> Vec<(String, Option<String>)> {
        let buttons = game.world.panel(0, &[town]).buttons.into_iter();
        buttons.filter(|button| button.verb == "action-choose").map(|button| (button.key, button.command)).collect()
    };
    let key = |game: &Game, id: EntityId| game.shown(0, id).groups[0].key.clone();
    game.world.set_age(0, 3);
    assert!(choices(&game).is_empty(), "baru sejak zaman 4");
    game.order(0, Command::Choose { site: town, choice: 1 });
    game.world.set_age(0, 4);
    let offered: Vec<String> = choices(&game).into_iter().map(|(key, _)| key).collect();
    assert_eq!(offered, ["zzz_mill", "zzz_fair"]);

    game.order(0, Command::Choose { site: town, choice: 1 });
    assert!(choices(&game).is_empty(), "hanya sekali");
    let new = game.place(0, BuildingKind::Market, 28, 26);
    let farm = game.place(0, BuildingKind::Farm, 14, 20);
    assert_eq!([old, new, farm].map(|id| key(&game, id)), ["building-market", "zzz_fair", "building-farm"]);
    game.order(0, Command::Choose { site: town, choice: 0 });
    let farm = game.place(0, BuildingKind::Farm, 14, 26);
    assert_eq!(key(&game, farm), "building-farm", "pilihannya tetap");
    let landmark = game.place(0, BuildingKind::Landmark, 36, 20);
    assert_eq!(key(&game, landmark), "zzz_hall", "landmarknya milik sendiri, bukan pinjaman");
}
