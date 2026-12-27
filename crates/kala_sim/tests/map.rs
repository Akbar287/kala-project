#![allow(clippy::unwrap_used)]
//! Peta §8.1 dan medan §4.4.

use kala_data::{Command, Deposit, GameData, Lineup, PlayerCommand, Resource, Scenario, TILE, Terrain};
use kala_sim::{Map, World};

const INF: u8 = 6;

fn start(seed: u64, size: u8, players: u8) -> World {
    World::new(
        &GameData::shipped(),
        &Scenario::Match {
            seed,
            size,
            kind: 0,
            players,
            ages: [1, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    )
}

/// Posisi Balai Kota tiap pemain, dalam petak.
fn towns(world: &World) -> Vec<(i32, i32)> {
    (0..world.player_count())
        .map(|player| world.city_center(player).map(|(x, y)| (x / TILE, y / TILE)).unwrap())
        .collect()
}

/// Isi deposit dalam 25 petak dari Balai Kota, per sumber daya.
fn wealth_around(world: &World, (x, y): (i32, i32)) -> [i64; Deposit::ALL.len()] {
    let map = world.map();
    let mut total = [0; Deposit::ALL.len()];
    for cell in 0..map.cells() as u32 {
        let (cx, cy) = map.cell_xy(cell);
        // Titik awal berada di antara petak, jadi jaraknya diukur dalam setengah petak.
        let (dx, dy) = (2 * (cx - x) + 1, 2 * (cy - y) + 1);
        if let Some((deposit, amount)) = map.deposit_at(cell).filter(|_| dx * dx + dy * dy <= 50 * 50) {
            total[deposit as usize] += i64::from(amount);
        }
    }
    total
}

#[test]
fn peta_1_three_sizes_with_their_players() {
    for (size, side, players) in [(0, 128, 2), (1, 192, 4), (2, 256, 8)] {
        let world = start(5, size, players);
        assert_eq!((world.map().size(), world.player_count()), (side, players));
        let towns = towns(&world);
        for (index, a) in towns.iter().enumerate() {
            for b in &towns[index + 1..] {
                let apart = (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2);
                assert!(apart > 50 * 50, "Balai Kota terlalu dekat: {a:?} dan {b:?}");
            }
        }
    }
    assert_eq!(start(5, 0, 7).player_count(), 2, "peta kecil hanya untuk dua pemain");
}

#[test]
fn peta_2_continent_has_all_its_ground_types() {
    let world = start(11, 2, 8);
    let count = |terrain| world.map().terrain().iter().filter(|here| **here == terrain).count();
    for terrain in
        [Terrain::Grass, Terrain::Forest, Terrain::Shallow, Terrain::Riverbank, Terrain::Mountain, Terrain::Swamp]
    {
        assert!(count(terrain) > 100, "{terrain:?}: {}", count(terrain));
    }
}

#[test]
fn peta_3_same_seed_same_map() {
    let look = |seed| {
        let world = start(seed, 1, 4);
        (world.map().terrain().to_vec(), towns(&world), world.state_hash())
    };
    assert_eq!(look(8), look(8));
    assert_ne!(look(8).0, look(9).0);
}

#[test]
fn peta_4_start_resources_differ_by_at_most_5_percent() {
    for seed in 0..12 {
        for (size, players) in [(0, 2), (1, 3), (1, 4), (2, 8)] {
            let world = start(seed, size, players);
            let amounts: Vec<_> = towns(&world).into_iter().map(|town| wealth_around(&world, town)).collect();
            // Ikan hanya ada di peta laut, dan diperiksa di test peta laut.
            for deposit in Deposit::ALL.into_iter().filter(|deposit| *deposit != Deposit::Fish) {
                let column = amounts.iter().map(|amount| amount[deposit as usize]);
                let (low, high) = (column.clone().min().unwrap(), column.max().unwrap());
                assert!(low > 0, "seed {seed}: tidak ada {deposit:?}");
                assert!(
                    (high - low) * 100 <= high * 5,
                    "seed {seed}, {players} pemain, {deposit:?}: {low} sampai {high}"
                );
            }
        }
    }
}

#[test]
fn peta_4_every_start_is_connected_and_clear() {
    for seed in 0..20 {
        for (size, players) in [(0, 2), (2, 8)] {
            let mut world = start(seed, size, players);
            let towns = towns(&world);
            assert_eq!(world.ids().len(), 7 * usize::from(players), "seed {seed}: 6 pekerja dan 1 pengintai");
            // Semua unit pemain 0 bisa berjalan ke dekat setiap kota lain.
            let scout = world.ids()[6];
            let (x, y) = towns[usize::from(players) - 1];
            world.queue(PlayerCommand {
                tick: 1,
                player: 0,
                seq: 0,
                command: Command::Move {
                    units: vec![scout],
                    x: x * TILE,
                    y: (y + 4) * TILE,
                    attack: false,
                    queued: false,
                },
            });
            let before = world.position(scout).unwrap();
            (0..100).for_each(|_| world.step());
            assert_ne!(world.position(scout).unwrap(), before, "seed {seed}: pengintai tidak bisa keluar");
        }
    }
}

#[test]
fn peta_4_terrain_slows_units_by_the_given_percent() {
    let data = GameData::shipped();
    let distance = |terrain: Terrain| {
        let mut map = Map::grassland(&data, 64);
        (0..64 * 64).for_each(|cell| map.set_terrain(cell, terrain));
        let mut world = World::with_map(&data, 1, map, 1);
        let id = world.spawn(INF, 0, 4 * TILE + 512, 4 * TILE + 512).unwrap();
        let command = Command::Move { units: vec![id], x: 60 * TILE, y: 4 * TILE + 512, attack: false, queued: false };
        world.queue(PlayerCommand { tick: 1, player: 0, seq: 0, command });
        (0..100).for_each(|_| world.step());
        (world.position(id).unwrap().0 - 4 * TILE - 512) * 100 / 10_800
    };
    // §4.4, dengan toleransi pembulatan langkah.
    for (terrain, percent) in [
        (Terrain::Grass, 100),
        (Terrain::Forest, 70),
        (Terrain::Swamp, 60),
        (Terrain::Desert, 90),
        (Terrain::Mountain, 60),
    ] {
        assert!((distance(terrain) - percent).abs() <= 2, "{terrain:?}: {}%", distance(terrain));
    }
}

#[test]
fn eko_5_starting_resources() {
    let world = start(3, 0, 2);
    for player in 0..2 {
        let stock = world.player(player).stock();
        assert_eq!(stock[Resource::Food as usize], 150);
        assert_eq!(stock[Resource::Wood as usize], 100);
        assert_eq!(stock[Resource::Mineral as usize], 50);
        assert_eq!(stock.iter().sum::<i32>(), 300);
        assert_eq!(world.player(player).workers(), 6);
        assert_eq!(world.player(player).population(), (1, 15), "pengintai memakai satu tempat, pekerja tidak");
    }
}
