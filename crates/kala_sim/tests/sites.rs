#![allow(clippy::unwrap_used)]
//! Letak kota netral, barang langka, reruntuhan, dan kubu bayaran di semua jenis peta
//! (`EKO-11`, `EKO-12`, `EKO-15`, `EKO-21`, `PETA-4`).

use kala_data::{BuildingKind, EntityId, GameData, Lineup, MapSize, Scenario, TILE};
use kala_sim::World;

const SIZES: [(u8, u8); 3] = [(0, 2), (1, 4), (2, 8)];

fn start(kind: u8, seed: u64, size: u8, players: u8) -> World {
    World::new(
        &GameData::shipped(),
        &Scenario::Match {
            seed,
            size,
            kind,
            players,
            ages: [1, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    )
}

fn sites(world: &World, kind: BuildingKind) -> Vec<EntityId> {
    world.building_ids(world.player_count(), Some(kind))
}

fn center(world: &World, id: EntityId) -> (i32, i32) {
    world.center_of(id).unwrap()
}

fn away(a: (i32, i32), b: (i32, i32)) -> i32 {
    let gap = (i64::from(a.0 - b.0).pow(2) + i64::from(a.1 - b.1).pow(2)).isqrt();
    gap as i32 / TILE
}

/// Jumlah satu jenis tempat menurut ukuran peta.
type Wanted = fn(&MapSize) -> u8;

const WANTED: [(BuildingKind, Wanted); 4] = [
    (BuildingKind::TownCenter, |size| size.towns),
    (BuildingKind::Camp, |size| size.camps),
    (BuildingKind::RareGood, |size| size.goods),
    (BuildingKind::Ruins, |size| size.ruins),
];

#[test]
fn eko_12_every_map_has_neutral_places_away_from_the_players() {
    let data = GameData::shipped();
    for kind in 0..data.map_kinds.len() as u8 {
        for (size, players) in SIZES {
            for seed in 0..4 {
                let world = start(kind, seed, size, players);
                let homes: Vec<_> = (0..players).map(|player| world.city_center(player).unwrap()).collect();
                for (what, wanted) in WANTED {
                    let found = sites(&world, what);
                    let wanted = usize::from(wanted(&data.map_sizes[usize::from(size)]));
                    let name = format!("{what:?} di peta {kind} ukuran {size} seed {seed}");
                    // Peta yang sempit boleh kekurangan, tetapi tidak pernah kosong.
                    assert!(
                        found.len() * 2 >= wanted && found.len() <= wanted,
                        "{name}: {} dari {wanted}",
                        found.len()
                    );
                    let limit = if what == BuildingKind::TownCenter { 33 } else { 15 };
                    for site in found {
                        let nearest = homes.iter().map(|home| away(*home, center(&world, site))).min().unwrap();
                        assert!(nearest >= limit, "{name}: {nearest} petak dari kota pemain");
                    }
                }
            }
        }
    }
}

/// Dua pemain berhadapan mendapat jarak yang sama ke semua tempat netral.
#[test]
fn peta_4_neutral_places_are_equally_far_for_two_players() {
    let data = GameData::shipped();
    for kind in 0..data.map_kinds.len() as u8 {
        let world = start(kind, 3, 0, 2);
        let homes = [0, 1].map(|player| world.city_center(player).unwrap());
        for (what, _) in WANTED {
            let distances = homes.map(|home| {
                let mut list: Vec<i32> =
                    sites(&world, what).into_iter().map(|site| away(home, center(&world, site))).collect();
                list.sort_unstable();
                list
            });
            for (a, b) in distances[0].iter().zip(&distances[1]) {
                assert!((a - b).abs() <= 1, "{what:?} di peta {kind}: {distances:?}");
            }
        }
    }
}

#[test]
fn eko_11_a_small_map_deals_different_goods() {
    for seed in 0..10 {
        let world = start(0, seed, 0, 2);
        let mut goods: Vec<u8> =
            sites(&world, BuildingKind::RareGood).iter().map(|id| world.good_at(*id).unwrap()).collect();
        let count = goods.len();
        goods.sort_unstable();
        goods.dedup();
        assert!(count >= 8 && goods.len() + 1 >= count, "seed {seed}: {} jenis dari {count} tempat", goods.len());
    }
}

#[test]
fn eko_12_neutral_islands_have_a_dock() {
    let data = GameData::shipped();
    let kind = data.map_kinds.iter().position(|kind| kind.id == "islands").unwrap() as u8;
    let mut docks = 0;
    for seed in 0..8 {
        let world = start(kind, seed, 0, 2);
        docks += sites(&world, BuildingKind::Dock).len();
    }
    assert!(docks >= 12, "{docks} dermaga di 8 peta");
}

/// Tempat netral tidak menutup jalan: semua pemain tetap bisa saling mencapai.
#[test]
fn peta_4_neutral_places_do_not_block_the_way() {
    let data = GameData::shipped();
    for kind in (0..data.map_kinds.len() as u8).filter(|kind| !data.map_kinds[usize::from(*kind)].is_overseas()) {
        for (size, players) in SIZES {
            let mut world = start(kind, 5, size, players);
            world.step();
            let view = world.view(0);
            let door = |player: u8| {
                let (x, y) = world.city_center(player).unwrap();
                (x, y + 3 * TILE)
            };
            assert!((1..players).all(|player| view.is_linked(door(0), door(player))), "peta {kind} ukuran {size}");
        }
    }
}
