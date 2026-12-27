#![allow(clippy::unwrap_used, reason = "test")]
//! `RuleId::AutoRoads` (`BGS-19`): jalan muncul 30 detik setelah kota berdiri.

mod common;

use common::Game;
use kala_data::{
    BuildingKind, Code, Command, EntityId, FOG_ROAD, Lineup, Pact, Scenario, Snapshot, TILE, Terrain, UnitClass,
};
use kala_sim::World;

const SIDE: i32 = 96;
const RULE: &str = "(effect: Rule(AutoRoads))";

fn paint(game: &mut Game, terrain: Terrain, columns: std::ops::Range<i32>, rows: std::ops::Range<i32>) {
    for cell in rows.flat_map(|y| columns.clone().map(move |x| y * SIDE + x)) {
        game.world.set_terrain(cell as u32, terrain);
    }
}

fn roads(game: &Game, player: u8) -> Vec<(i32, i32)> {
    let cells = (0..SIDE * SIDE).map(|cell| (cell % SIDE, cell / SIDE));
    cells.filter(|(x, y)| game.world.has_road(player, *x, *y)).collect()
}

/// Semua petak jalan yang tersambung lewat sisi dengan petak ini.
fn joined(all: &[(i32, i32)], from: (i32, i32)) -> Vec<(i32, i32)> {
    let mut found = vec![from];
    let mut at = 0;
    while let Some((x, y)) = found.get(at).copied() {
        at += 1;
        for next in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if all.contains(&next) && !found.contains(&next) {
                found.push(next);
            }
        }
    }
    found
}

fn beside(all: &[(i32, i32)], (x, y): (i32, i32), size: i32) -> bool {
    all.iter().any(|(rx, ry)| (x - 1..=x + size).contains(rx) && (y - 1..=y + size).contains(ry))
}

#[test]
fn bgs_19_streets_appear_thirty_seconds_after_a_city_stands() {
    let mut game = Game::nation(RULE);
    game.run(29);
    assert!(roads(&game, 0).is_empty(), "belum 30 detik");
    game.run(2);
    let streets = roads(&game, 0);
    assert!(streets.len() >= 16, "{streets:?}");
    let middle = |(x, y): &(i32, i32)| (20..24).contains(x) || (20..24).contains(y);
    assert!(streets.iter().all(middle), "dua jalan yang bersilangan di kota: {streets:?}");
    assert!(roads(&game, 1).is_empty(), "bangsa lain tidak punya");
}

#[test]
fn bgs_19_a_new_city_is_joined_to_the_nearest_one() {
    let mut game = Game::nation(RULE);
    // Pegunungan memaksa jalannya memutar atau lewat celah, dan danau tidak pernah dilewati.
    paint(&mut game, Terrain::Shallow, 32..34, 0..40);
    game.run(31);
    let before = roads(&game, 0).len();
    game.place(0, BuildingKind::TownCenter, 46, 30);
    game.run(31);
    let all = roads(&game, 0);
    assert!(all.len() > before + 20);
    let whole = |from: &(i32, i32)| {
        let road = joined(&all, *from);
        beside(&road, (20, 20), 4) && beside(&road, (46, 30), 4)
    };
    assert!(all.iter().any(whole), "tersambung dari kota ke kota");
    assert!(all.iter().all(|(x, y)| !(32..34).contains(x) || *y >= 40), "tidak ada jalan di atas air");
}

/// Detik yang dipakai prajurit pemain ini dari kota pertama ke kota kedua.
fn march(mut game: Game, player: u8) -> u32 {
    let kind = game.world.data().unit_in_line(UnitClass::Inf, 2).unwrap();
    let soldier = game.unit(kind, player, 26, 23);
    let start = game.world.tick();
    let (x, y) = (54 * TILE, 33 * TILE);
    game.order(player, Command::Move { units: vec![soldier], x, y, attack: false, queued: false });
    let far = |game: &Game, id: EntityId| {
        let (ux, uy) = game.world.position(id).unwrap();
        (ux - x).abs().max((uy - y).abs()) > 2 * TILE
    };
    while far(&game, soldier) {
        game.world.step();
        assert!(game.world.tick() < start + 3000);
    }
    game.world.tick() - start
}

#[test]
fn bgs_19_only_friends_walk_faster_on_a_road() {
    let country = |rule: &str| {
        let mut game = Game::nation(rule);
        game.place(0, BuildingKind::TownCenter, 56, 32);
        game.world.settle_pact(0, 1, Pact::Peace);
        game.world.settle_pact(0, 2, Pact::Alliance);
        game.run(40);
        game
    };
    let normal = march(country(""), 0);
    let [own, foe, friend] = [0, 1, 2].map(|player| march(country(RULE), player));
    // Di jalan lamanya 100 / (100 + bonus). Ujung-ujung perjalanannya tidak beraspal, jadi sedikit lebih lama.
    let paved = 10_000 / (100 + kala_data::GameData::shipped().rules.roads.speed_percent.cast_unsigned());
    assert!((paved - 1..=paved + 5).contains(&(own * 100 / normal)), "{own} dibanding {normal} tick");
    assert_eq!(own, friend, "sekutu ikut cepat");
    // Jalurnya boleh sedikit lebih lurus, karena semua pencari jalur lebih suka jalan.
    assert!(foe * 100 / normal >= 97, "{foe} dibanding {normal} tick: lawan tidak mendapat bonus");
}

#[test]
fn tek_17_roads_survive_a_save() {
    let mut game = Game::nation(RULE);
    game.run(31);
    let mut copy = World::load(
        &common::nation_data(&common::NATION.replace("bonuses: []", &format!("bonuses: [{RULE}]"))),
        &game.world.save(),
    )
    .unwrap();
    (0..300).for_each(|_| {
        copy.step();
        game.world.step();
    });
    assert_eq!(copy.state_hash(), game.world.state_hash());
    assert!(copy.has_road(0, 24, 21) || copy.has_road(0, 24, 22));
}

/// Jalan sendiri selalu tampil, jalan lawan hanya selama petaknya sedang terlihat.
#[test]
fn bgs_19_roads_are_shown_only_to_those_who_see_them() {
    let data = common::nation_data(&common::NATION.replace("bonuses: []", &format!("bonuses: [{RULE}]")));
    let nations = Lineup::new(&[Code::new("ZZZ").unwrap()]);
    let mut world = World::new(
        &data,
        &Scenario::Match {
            seed: 5,
            size: 0,
            kind: 0,
            players: 2,
            ages: [1, 10],
            nations,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    (0..320).for_each(|_| world.step());
    let paved = |world: &World, viewer: Option<u8>| {
        let (mut out, mut snapshot) = (Vec::new(), Snapshot::default());
        world.write_snapshot(viewer, &mut out);
        snapshot.read(&out).unwrap();
        snapshot.fog.iter().filter(|level| **level & FOG_ROAD != 0).count()
    };
    let roads = (0..128 * 128).filter(|cell| world.has_road(0, cell % 128, cell / 128)).count();
    assert!(roads >= 16);
    let mut shown = [0; 2];
    for _ in 0..2 {
        world.step();
        for viewer in 0..2 {
            shown[usize::from(viewer)] = shown[usize::from(viewer)].max(paved(&world, Some(viewer)));
        }
    }
    assert_eq!(shown, [roads, 0]);
}
