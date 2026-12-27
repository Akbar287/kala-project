#![allow(clippy::unwrap_used)]
//! Peta darat `PETA-2`: Gurun dan Oasis, Stepa, Pegunungan, serta Utara Bersalju.

use kala_data::{BuildingKind, Deposit, GameData, Lineup, Scenario, TILE, Terrain, Travel};
use kala_sim::World;

const DRY: [&str; 4] = ["desert", "steppe", "mountains", "snow"];
const SIZES: [(u8, u8); 4] = [(0, 2), (1, 3), (1, 4), (2, 8)];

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
            ages: [2, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    )
}

fn towns(world: &World) -> Vec<(i32, i32)> {
    (0..world.player_count())
        .map(|player| world.city_center(player).map(|(x, y)| (x / TILE, y / TILE)).unwrap())
        .collect()
}

/// Bagian peta dengan medan ini, dalam persen.
fn share(world: &World, terrain: Terrain) -> usize {
    world.map().terrain().iter().filter(|here| **here == terrain).count() * 100 / world.map().cells()
}

fn cells_with(world: &World, deposit: Deposit) -> usize {
    let map = world.map();
    (0..map.cells() as u32).filter(|cell| map.deposit_at(*cell).is_some_and(|(kind, _)| kind == deposit)).count()
}

/// Ladang yang muat tanpa bertumpuk di dekat satu titik, di petak bermedan `on`.
fn farms_on(world: &World, on: Terrain, center: (i32, i32), radius: i32) -> usize {
    let size = i32::from(world.data().building(BuildingKind::Farm).unwrap().size);
    let mut taken: Vec<(i32, i32)> = Vec::new();
    for y in center.1 - radius..center.1 + radius {
        for x in center.0 - radius..center.0 + radius {
            let fertile = (0..size * size).all(|index| {
                let cell = world.map().cell(x + index % size, y + index / size);
                cell.is_some_and(|cell| world.map().terrain_at(cell) == on)
            });
            let free = taken.iter().all(|(tx, ty)| (tx - x).abs() >= size || (ty - y).abs() >= size);
            if fertile && free && world.can_place(0, BuildingKind::Farm, x, y) {
                taken.push((x, y));
            }
        }
    }
    taken.len()
}

#[test]
fn peta_2_dry_maps_have_their_own_ground() {
    for seed in 0..6 {
        let continent = start("continent", seed, 0, 2);
        let desert = start("desert", seed, 0, 2);
        assert!(share(&desert, Terrain::Desert) >= 60, "seed {seed}: {}% gurun", share(&desert, Terrain::Desert));
        assert!(share(&desert, Terrain::Oasis) >= 5, "seed {seed}: {}% oasis", share(&desert, Terrain::Oasis));

        let steppe = start("steppe", seed, 0, 2);
        assert!(share(&steppe, Terrain::Grass) >= 80, "seed {seed}: {}% rumput", share(&steppe, Terrain::Grass));
        assert!(cells_with(&steppe, Deposit::Game) * 10 >= cells_with(&continent, Deposit::Game) * 15);
        assert!(share(&steppe, Terrain::Forest) < share(&continent, Terrain::Forest));

        let mountains = start("mountains", seed, 0, 2);
        assert!(share(&mountains, Terrain::Mountain) >= 15, "{}% gunung", share(&mountains, Terrain::Mountain));
        let ore = (0..mountains.map().cells() as u32).filter(|cell| {
            let metal = matches!(mountains.map().deposit_at(*cell), Some((Deposit::Metal, _)));
            metal && mountains.map().terrain_at(*cell) == Terrain::Mountain
        });
        assert!(ore.count() >= 40, "seed {seed}: gunung kaya mineral (§4.4)");

        let snow = start("snow", seed, 0, 2);
        assert!(share(&snow, Terrain::Snow) >= 55, "seed {seed}: {}% salju", share(&snow, Terrain::Snow));
        assert!(share(&snow, Terrain::Forest) >= share(&steppe, Terrain::Forest));
    }
}

#[test]
fn peta_2_every_town_starts_on_fertile_ground() {
    for (id, ground) in [("desert", Terrain::Oasis), ("snow", Terrain::Grass)] {
        for seed in 0..10 {
            for (size, players) in SIZES {
                let world = start(id, seed, size, players);
                let farms = farms_on(&world, ground, towns(&world)[0], 14);
                assert!(farms >= 4, "{id}, seed {seed}, {players} pemain: hanya {farms} ladang subur");
            }
        }
    }
}

/// Punggung gunung di antara pemain punya celah, jadi pasukan tidak harus mendaki.
#[test]
fn peta_2_mountain_ranges_have_passes() {
    for seed in 0..10 {
        for (size, players) in SIZES {
            let world = start("mountains", seed, size, players);
            let map = world.map();
            let towns = towns(&world);
            let mut seen = vec![false; map.cells()];
            let mut open = vec![map.cell(towns[0].0, towns[0].1 + 3).unwrap()];
            while let Some(cell) = open.pop() {
                if std::mem::replace(&mut seen[cell as usize], true) {
                    continue;
                }
                let (x, y) = map.cell_xy(cell);
                let sides =
                    [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter_map(|(dx, dy)| map.cell(x + dx, y + dy));
                open.extend(sides.filter(|next| {
                    let (x, y) = map.cell_center(*next);
                    map.is_free_at(x, y) && map.terrain_at(*next) != Terrain::Mountain
                }));
            }
            for town in &towns[1..] {
                let door = map.cell(town.0, town.1 + 3).unwrap();
                assert!(seen[door as usize], "seed {seed}, {players} pemain: {town:?} hanya bisa dicapai lewat gunung");
            }
        }
    }
}

#[test]
fn peta_4_dry_maps_are_fair_and_connected() {
    for id in DRY {
        for seed in 0..8 {
            for (size, players) in SIZES {
                let world = start(id, seed, size, players);
                let map = world.map();
                let lane = map.lane(Travel::Land);
                let first = towns(&world)[0];
                let mut totals = Vec::new();
                for (x, y) in towns(&world) {
                    let door = lane.cell_center(map.cell(x, y + 3).unwrap());
                    let linked = world.view(0).can_walk_to(door, BuildingKind::TownCenter, (first.0 - 2, first.1 - 2));
                    assert!(linked, "{id}, seed {seed}: terputus");
                    let mut total = [0_i64; Deposit::ALL.len()];
                    for cell in 0..map.cells() as u32 {
                        let (cx, cy) = map.cell_xy(cell);
                        let (dx, dy) = (2 * (cx - x) + 1, 2 * (cy - y) + 1);
                        if let Some((deposit, amount)) = map.deposit_at(cell).filter(|_| dx * dx + dy * dy <= 50 * 50) {
                            total[deposit as usize] += i64::from(amount);
                        }
                    }
                    totals.push(total);
                }
                for deposit in Deposit::ALL.into_iter().filter(|deposit| *deposit != Deposit::Fish) {
                    let column = totals.iter().map(|total| total[deposit as usize]);
                    let (low, high) = (column.clone().min().unwrap(), column.max().unwrap());
                    assert!(low > 0, "{id}, seed {seed}, {players} pemain: tidak ada {deposit:?}");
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
fn peta_3_dry_maps_repeat_with_the_same_seed() {
    for id in DRY {
        assert_eq!(start(id, 4, 0, 2).state_hash(), start(id, 4, 0, 2).state_hash());
        assert_ne!(start(id, 4, 0, 2).state_hash(), start(id, 5, 0, 2).state_hash());
    }
}
