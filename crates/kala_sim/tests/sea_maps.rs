#![allow(clippy::unwrap_used)]
//! Peta berair `PETA-2`: Kepulauan, Sungai Besar, serta Delta dan Bakau.

use kala_data::{BuildingKind, Deposit, GameData, Lineup, Resource, Scenario, TILE, Terrain, Travel};
use kala_sim::World;

fn start(id: &str, seed: u64, size: u8, players: u8) -> World {
    let data = GameData::shipped();
    let kind = data.map_kinds.iter().position(|kind| kind.id == id).unwrap() as u8;
    World::new(
        &data,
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

const WET: [&str; 3] = ["islands", "great-river", "delta"];
const SIZES: [(u8, u8); 3] = [(0, 2), (1, 4), (2, 8)];

fn towns(world: &World) -> Vec<(i32, i32)> {
    (0..world.player_count())
        .map(|player| world.city_center(player).map(|(x, y)| (x / TILE, y / TILE)).unwrap())
        .collect()
}

/// Petak yang terjangkau dari satu petak, lurus ke empat arah, untuk satu cara bergerak.
fn reach(world: &World, travel: Travel, from: (i32, i32)) -> Vec<bool> {
    let lane = world.map().lane(travel);
    let mut seen = vec![false; lane.cells()];
    let mut open = vec![lane.cell(from.0, from.1).unwrap()];
    while let Some(cell) = open.pop() {
        if std::mem::replace(&mut seen[cell as usize], true) {
            continue;
        }
        let (x, y) = lane.cell_xy(cell);
        let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter_map(|(dx, dy)| lane.cell(x + dx, y + dy));
        open.extend(sides.filter(|next| {
            let (x, y) = lane.cell_center(*next);
            lane.is_free_at(x, y)
        }));
    }
    seen
}

/// Petak bebas di depan Balai Kota.
fn door(world: &World, town: (i32, i32)) -> usize {
    world.map().lane(Travel::Land).cell(town.0, town.1 + 3).unwrap() as usize
}

#[test]
fn peta_2_islands_are_separated_by_navigable_sea() {
    for seed in 0..10 {
        for (size, players) in SIZES {
            let world = start("islands", seed, size, players);
            let towns = towns(&world);
            let land = reach(&world, Travel::Land, (towns[0].0, towns[0].1 + 3));
            let area = land.iter().filter(|seen| **seen).count();
            assert!(area > 900, "seed {seed}: pulau hanya {area} petak");
            for town in &towns[1..] {
                assert!(!land[door(&world, *town)], "seed {seed}: {town:?} bisa dicapai lewat darat");
            }
        }
    }
}

#[test]
fn peta_2_every_island_has_a_harbour_near_its_town() {
    for seed in 0..10 {
        for (size, players) in SIZES {
            let world = start("islands", seed, size, players);
            let mut harbours = Vec::new();
            for (player, town) in towns(&world).into_iter().enumerate() {
                let around = (-16..=16).flat_map(|dy| (-16..=16).map(move |dx| (town.0 + dx, town.1 + dy)));
                let docks: Vec<_> =
                    around.filter(|(x, y)| world.can_place(player as u8, BuildingKind::Dock, *x, *y)).collect();
                assert!(!docks.is_empty(), "seed {seed}, pemain {player}: tidak ada tempat Dermaga yang terlihat");
                harbours.push(docks[0]);
            }
            // Semua pelabuhan ada di laut yang sama, juga untuk kapal besar.
            let map = world.map();
            let deep = |(x, y): (i32, i32)| {
                let near = (-10..=12).flat_map(|dy| (-10..=12).map(move |dx| (x + dx, y + dy)));
                near.filter_map(|(x, y)| map.cell(x, y)).find(|cell| map.terrain_at(*cell) == Terrain::Deep).unwrap()
            };
            let seas = reach(&world, Travel::Ship, map.cell_xy(deep(harbours[0])));
            for harbour in harbours {
                assert!(seas[deep(harbour) as usize], "seed {seed}: laut terputus");
            }
        }
    }
}

#[test]
fn peta_2_rivers_can_be_crossed_on_foot() {
    for id in ["great-river", "delta"] {
        for seed in 0..10 {
            for (size, players) in SIZES {
                let world = start(id, seed, size, players);
                let towns = towns(&world);
                let land = reach(&world, Travel::Land, (towns[0].0, towns[0].1 + 3));
                for town in &towns {
                    assert!(land[door(&world, *town)], "{id}, seed {seed}: {town:?} terputus");
                }
            }
        }
    }
}

#[test]
fn peta_2_great_river_floats_big_ships_and_delta_mostly_small_ones() {
    let count = |world: &World, terrain| world.map().terrain().iter().filter(|here| **here == terrain).count();
    for seed in 0..6 {
        let (river, delta) = (start("great-river", seed, 0, 2), start("delta", seed, 0, 2));
        assert!(count(&river, Terrain::Deep) > 250, "seed {seed}: {}", count(&river, Terrain::Deep));
        assert!(count(&delta, Terrain::Shallow) > 2 * count(&delta, Terrain::Deep));
        assert!(count(&delta, Terrain::Swamp) > 500, "bakau");
    }
}

/// Isi satu jenis deposit di seluruh peta.
fn stored(world: &World, wanted: Deposit) -> i64 {
    let map = world.map();
    let found = (0..map.cells() as u32).filter_map(|cell| map.deposit_at(cell));
    found.filter(|(deposit, _)| *deposit == wanted).map(|(_, amount)| i64::from(amount)).sum()
}

/// Dengan empat pemain, Kayu dan Mineral habis sebelum ada yang menang, jadi pulaunya diisi lebih banyak.
/// Peta tiga dan empat pemain memakai bentuk yang sama.
#[test]
fn peta_2_crowded_islands_hold_more_wood_and_metal() {
    for seed in 0..6 {
        let [three, four] = [3, 4].map(|players| start("islands", seed, 1, players));
        for deposit in [Deposit::Forest, Deposit::Metal] {
            let [few, many] = [&three, &four].map(|world| stored(world, deposit));
            assert!(many * 100 >= few * 130, "seed {seed}: {deposit:?} {few} untuk tiga, {many} untuk empat pemain");
        }
        assert_eq!(
            stored(&three, Deposit::Gold),
            stored(&four, Deposit::Gold),
            "seed {seed}: emasnya tidak ikut berubah"
        );
    }
}

#[test]
fn peta_4_wet_maps_are_fair() {
    for id in WET {
        for seed in 0..8 {
            for (size, players) in [(0, 2), (1, 3), (1, 4), (2, 8)] {
                let world = start(id, seed, size, players);
                let mut totals = Vec::new();
                for (x, y) in towns(&world) {
                    let mut total = [0_i64; Deposit::ALL.len()];
                    for cell in 0..world.map().cells() as u32 {
                        let (cx, cy) = world.map().cell_xy(cell);
                        let (dx, dy) = (2 * (cx - x) + 1, 2 * (cy - y) + 1);
                        let near = dx * dx + dy * dy <= 50 * 50;
                        if let Some((deposit, amount)) = world.map().deposit_at(cell).filter(|_| near) {
                            total[deposit as usize] += i64::from(amount);
                        }
                    }
                    totals.push(total);
                }
                for deposit in Deposit::ALL {
                    let column = totals.iter().map(|total| total[deposit as usize]);
                    let (low, high) = (column.clone().min().unwrap(), column.max().unwrap());
                    let needed = deposit != Deposit::Fish || id == "islands";
                    assert!(low > 0 || !needed, "{id}, seed {seed}, {players} pemain: tidak ada {deposit:?}");
                    assert!(
                        (high - low) * 100 <= high * 5,
                        "{id}, seed {seed}, {players} pemain, {deposit:?}: {low} sampai {high}"
                    );
                }
            }
        }
    }
}

#[test]
fn peta_3_wet_maps_repeat_with_the_same_seed() {
    for id in WET {
        assert_eq!(start(id, 4, 0, 2).state_hash(), start(id, 4, 0, 2).state_hash());
        assert_ne!(start(id, 4, 0, 2).state_hash(), start(id, 5, 0, 2).state_hash());
    }
}

#[test]
fn eko_6_every_wet_map_has_fish() {
    for id in WET {
        let world = start(id, 2, 0, 2);
        let fish = (0..world.map().cells() as u32)
            .filter(|cell| matches!(world.map().deposit_at(*cell), Some((Deposit::Fish, _))))
            .count();
        assert!(fish >= 12, "{id}: {fish}");
        assert_eq!(world.data().deposit(Deposit::Fish).unwrap().resource, Resource::Food);
    }
}
