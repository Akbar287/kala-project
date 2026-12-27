#![allow(clippy::unwrap_used, reason = "test")]
//! `RuleId::LakeFarm` (`BGS-19`): ladang di perairan dangkal air tawar.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Resource, SiteRefusal, TILE, Terrain};
use kala_sim::World;

const SIDE: u32 = 96;
const RULE: &str = "(effect: Rule(LakeFarm)), (effect: Gather(resource: Food, building: Some(Farm), percent: 15), when: Terrain([Shallow]))";

fn paint(game: &mut Game, terrain: Terrain, columns: std::ops::Range<u32>, rows: std::ops::Range<u32>) {
    for cell in rows.flat_map(|y| columns.clone().map(move |x| y * SIDE + x)) {
        game.world.set_terrain(cell, terrain);
    }
}

/// Danau 12 × 8 petak di timur kota pemain 0.
fn lake(bonuses: &str) -> Game {
    let mut game = Game::nation(bonuses);
    paint(&mut game, Terrain::Shallow, 28..40, 18..26);
    game.run(1);
    game
}

fn output(game: &Game, id: EntityId) -> i32 {
    game.shown(0, id).output.unwrap().value
}

/// Ladang yang dipesan lewat perintah biasa dan dikerjakan lima pekerja.
fn build(game: &mut Game, x: u16, y: u16) -> EntityId {
    let crew = game.workers(0, 5, 23, 26);
    game.order(0, Command::Build { units: crew, kind: BuildingKind::Farm, x, y, queued: false });
    *game.world.building_ids(0, Some(BuildingKind::Farm)).last().unwrap()
}

#[test]
fn bgs_19_lake_farms_need_the_rule_a_shore_and_fresh_water() {
    let refusal = |game: &Game, x, y| game.world.site_refusal(0, BuildingKind::Farm, x, y);
    assert_eq!(refusal(&lake(""), 28, 20), Some(SiteRefusal::Ground), "bangsa lain tetap tidak bisa");
    let mut game = lake(RULE);
    assert_eq!(refusal(&game, 28, 20), None, "menempel ke tepi danau");
    assert_eq!(refusal(&game, 27, 20), None, "sebagian di darat");
    assert_eq!(refusal(&game, 32, 20), Some(SiteRefusal::Adrift), "tidak terjangkau pekerja");
    assert!(game.world.can_place(0, BuildingKind::Farm, 24, 20), "di padang rumput tetap bisa");
    assert_eq!(refusal(&game, 28, 20), None);
    assert!(!game.world.can_place(0, BuildingKind::House, 28, 20), "hanya ladang yang boleh di air");

    // Ladang berikutnya bersambung ke ladang yang sudah ada.
    game.place(0, BuildingKind::Farm, 28, 20);
    game.run(1);
    assert_eq!(refusal(&game, 31, 20), None);

    // Laut yang luas dan air yang dalam bukan danau.
    let mut game = Game::nation(RULE);
    paint(&mut game, Terrain::Deep, 34..96, 0..96);
    paint(&mut game, Terrain::Shallow, 31..34, 0..96);
    game.run(1);
    assert_eq!(refusal(&game, 31, 20), Some(SiteRefusal::Ground), "air asin");
    let mut game = Game::nation(RULE);
    paint(&mut game, Terrain::Deep, 28..34, 18..26);
    game.run(1);
    assert_eq!(refusal(&game, 28, 20), Some(SiteRefusal::Ground), "terlalu dalam");
}

#[test]
fn bgs_19_a_lake_farm_is_built_worked_and_harvested_like_any_other() {
    let mut game = lake(RULE);
    let farm = build(&mut game, 28, 20);
    game.run(40);
    assert!(game.world.panel(0, &[farm]).selection.unwrap().built >= 100, "pekerja sampai dan membangunnya");
    let wet = output(&game, farm);

    let mut plain = lake("");
    let dry = plain.place(0, BuildingKind::Farm, 24, 28);
    let crew = plain.workers(0, 5, 23, 26);
    plain.work(0, &crew, dry);
    plain.run(20);
    let normal = output(&plain, dry);
    assert!((wet * 100 / normal).abs_diff(115) <= 2, "{wet} dibanding {normal} per menit");
    assert!(game.income(0, Resource::Food) > 0);

    // Pekerjanya berdiri di atas ladang, dan kembali ke darat kalau ladangnya hilang.
    let on_water = |world: &World| {
        let map = world.map();
        let cells = world.ids().into_iter().filter_map(|id| world.position(id)).filter_map(|(x, y)| map.cell_at(x, y));
        cells.filter(|cell| map.terrain_at(*cell) == Terrain::Shallow).count()
    };
    assert_eq!(on_water(&game.world), 5);
    game.world.hurt_building(farm, 100_000);
    game.run(2);
    assert_eq!(on_water(&game.world), 0);
    assert!(!game.world.map().is_free_at(29 * TILE, 21 * TILE), "airnya kembali seperti semula");
}

#[test]
fn bgs_19_every_map_kind_knows_its_lakes_from_its_sea() {
    let data = common::nation_data(&common::NATION.replace("bonuses: []", &format!("bonuses: [{RULE}]")));
    let lineup = kala_data::Lineup::new(&[kala_data::Code::new("ZZZ").unwrap()]);
    let kinds = data.map_kinds.iter().map(|kind| kind.id.clone()).collect::<Vec<_>>();
    for (kind, id) in kinds.iter().enumerate() {
        for size in 0..3 {
            let players = [2, 4, 8][usize::from(size)];
            let scenario = kala_data::Scenario::Match {
                seed: 5,
                size,
                kind: kind as u8,
                players,
                ages: [1, 10],
                nations: lineup,
                crisis: false,
                income: kala_data::Scenario::EVEN,
                teams: kala_data::Scenario::FREE,
            };
            let world = World::new(&data, &scenario);
            let (mut shallow, mut fresh) = (0, 0);
            for cell in (0..world.map().cells() as u32).filter(|cell| world.map().terrain_at(*cell) == Terrain::Shallow)
            {
                shallow += 1;
                fresh += u32::from(world.map().is_fresh(cell));
            }
            match id.as_str() {
                "islands" => assert!(fresh * 20 < shallow, "{id} {size}: {fresh} dari {shallow}"),
                _ => assert_eq!(fresh, shallow, "{id} {size}"),
            }
        }
    }
}
