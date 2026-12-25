//! Duel uji dua pasukan berbiaya sama (`TMP-2`, `UJI-3`).

use crate::units::{NONE, Task};
use crate::{Map, World};
use kala_data::{GameData, TILE, Terrain, UnitClass};

/// Biaya tiap pasukan menurut `TMP-2`.
pub const DUEL_BUDGET: i32 = 3360;
/// Zaman stat yang dipakai kalibrasi.
pub const DUEL_AGE: u8 = 3;
const MAP: i32 = 64;
/// Jarak dua garis depan dan jumlah unit per baris, dalam petak.
const GAP: i32 = 12;
const FRONT: i32 = 12;
const TIME_LIMIT: u32 = 3000;
/// Jeda antara dua perintah mendekat di duel pantai, dalam tick.
const REGROUP: u32 = 20;

/// Hasil duel yang diminta §5.3: penyerang, lawannya, dan sisa pasukan pertama dikurangi sisa pasukan
/// kedua, dalam persen.
pub const DUELS: [(UnitClass, UnitClass, i32); 10] = [
    (UnitClass::Inf, UnitClass::Acv, 44),
    (UnitClass::Inf, UnitClass::Rng, -35),
    (UnitClass::Inf, UnitClass::Cav, -20),
    (UnitClass::Inf, UnitClass::Sge, 12),
    (UnitClass::Acv, UnitClass::Rng, -50),
    (UnitClass::Acv, UnitClass::Cav, 51),
    (UnitClass::Acv, UnitClass::Sge, 0),
    (UnitClass::Rng, UnitClass::Cav, -51),
    (UnitClass::Rng, UnitClass::Sge, -85),
    (UnitClass::Cav, UnitClass::Sge, 61),
];

/// Hasil duel pantai yang diminta: sisa kapal dikurangi sisa pasukan darat berbiaya sama, paling sedikit
/// dan paling banyak, dalam persen. Tidak ada di spesifikasi, jadi [awal]: artileri menjaga pantai
/// karena jangkauannya 10 petak lawan 7, pemanah hampir mengimbangi, dan yang lain butuh kapal sendiri.
pub const SHORE_DUELS: [(UnitClass, i32, i32); 5] = [
    (UnitClass::Inf, 40, 100),
    (UnitClass::Acv, 40, 100),
    (UnitClass::Rng, 5, 45),
    (UnitClass::Cav, 40, 100),
    (UnitClass::Sge, -60, -15),
];

/// Hasil duel udara yang diminta sejak zaman yang disebut: sisa pesawat dikurangi sisa lawannya, paling
/// sedikit dan paling banyak, dalam persen. Tidak ada di spesifikasi, jadi [awal]: antiudara menang,
/// kapal berimbang, dan pasukan tanpa antiudara habis tanpa bisa membalas (`TMP-3`).
pub const AIR_DUELS: [(UnitClass, u8, i32, i32); 6] = [
    (UnitClass::Inf, 8, 60, 100),
    (UnitClass::Cav, 8, 60, 100),
    (UnitClass::Sge, 8, 60, 100),
    (UnitClass::Rng, 8, -50, -10),
    (UnitClass::Acv, 9, -90, -50),
    (UnitClass::Nav, 8, -25, 35),
];

/// Pesawat tempur melawan satu kelas (`TMP-3`). Kapal menunggu di laut, yang lain di daratan.
#[must_use]
pub fn air_duel(data: &GameData, age: u8, class: UnitClass) -> i32 {
    let mut map = Map::grassland(data, MAP as u16);
    if class == UnitClass::Nav {
        (0..map.cells() as u32).for_each(|cell| map.set_terrain(cell, Terrain::Deep));
    }
    clash(data, age, UnitClass::Air, class, map)
}

/// Sisa HP pasukan pertama dikurangi sisa pasukan kedua dalam persen, rata-rata dari dua arah.
#[must_use]
pub fn duel(data: &GameData, age: u8, a: UnitClass, b: UnitClass) -> i32 {
    let forward = fight(data, age, a, b);
    let backward = fight(data, age, b, a);
    (forward - backward) / 2
}

/// Kapal perang di laut melawan pasukan di pantai (`TMP-2`).
#[must_use]
pub fn shore_duel(data: &GameData, age: u8, class: UnitClass) -> i32 {
    let mut map = Map::grassland(data, MAP as u16);
    for y in 0..MAP / 2 {
        for x in 0..MAP {
            let terrain = if y < MAP / 2 - 2 { Terrain::Deep } else { Terrain::Shallow };
            map.set_terrain(map.cell(x, y).expect("petak di dalam peta"), terrain);
        }
    }
    clash(data, age, UnitClass::Nav, class, map)
}

/// Biaya satu unit di zaman 1. Energi tidak ikut pengganda zaman, jadi dikembalikan dulu (§5.2).
fn base_price(data: &GameData, kind: u8) -> i32 {
    let unit = &data.units[usize::from(kind)];
    let cost = data.unit_stats(unit).map_or_else(Default::default, |stats| stats.cost);
    let energy = cost.energy * 1000 / data.age(unit.age).unit_cost;
    (cost.total() - cost.energy + energy).max(1)
}

/// Pasukan `a` mulai dari utara, `b` dari selatan. Keduanya maju sambil menyerang, tanpa mikro.
fn fight(data: &GameData, age: u8, a: UnitClass, b: UnitClass) -> i32 {
    clash(data, age, a, b, Map::grassland(data, MAP as u16))
}

fn clash(data: &GameData, age: u8, a: UnitClass, b: UnitClass, map: Map) -> i32 {
    let mut world = World::with_map(data, 1, map, 2);
    let mut start = [0_i64; 2];
    for (owner, class) in [a, b].into_iter().enumerate() {
        let Some(kind) = data.unit_in_line(class, age) else { return 0 };
        let count = DUEL_BUDGET / base_price(data, kind);
        let away = if owner == 0 { -1 } else { 1 };
        let first = world.units.len();
        for index in 0..count {
            let (line, place) = (index / FRONT, index % FRONT);
            let in_line = (count - line * FRONT).min(FRONT);
            // Kapal lebih lebar, jadi berjarak dua petak.
            let space = if class == UnitClass::Nav { 2 * TILE } else { TILE };
            let x = MAP * TILE / 2 + (2 * place - in_line + 1) * space / 2;
            let y = MAP * TILE / 2 + away * (GAP * TILE / 2 + line * space);
            world.spawn(kind, owner as u8, x, y);
        }
        for row in first..world.units.len() {
            // Setiap unit maju lurus sampai melewati garis awal lawan.
            let to = (world.units.x[row], MAP * TILE / 2 - away * GAP * TILE);
            world.order_move(&[row], to, Task::AttackMove, false);
        }
        start[owner] = strength(&world, owner as u8);
    }
    let apart = matches!(a, UnitClass::Nav | UnitClass::Air);
    for _ in 0..TIME_LIMIT {
        world.step();
        // Garis pantai atau ketinggian memisahkan kedua barisan, jadi yang menganggur mendekati lawan terdekat.
        if apart && world.tick.is_multiple_of(REGROUP) {
            close_in(&mut world);
        }
        if (0..2).any(|owner| strength(&world, owner) == 0) {
            break;
        }
    }
    let left = |owner: u8| (strength(&world, owner) * 1000 / start[usize::from(owner)]) as i32;
    (left(0) - left(1)) / 10
}

fn close_in(world: &mut World) {
    let (units, mut orders) = (&world.units, Vec::new());
    for row in units.rows().filter(|row| units.task[*row] == Task::Idle && units.target[*row] == NONE) {
        let gap = |other: &usize| (units.x[*other] - units.x[row]).abs().max((units.y[*other] - units.y[row]).abs());
        let rivals = units.rows().filter(|other| units.owner[*other] != units.owner[row]);
        orders.extend(rivals.min_by_key(gap).map(|other| (row, (units.x[other], units.y[other]))));
    }
    orders.into_iter().for_each(|(row, at)| world.order_move(&[row], at, Task::AttackMove, false));
}

fn strength(world: &World, owner: u8) -> i64 {
    let rows = world.units.rows().filter(|row| world.units.owner[*row] == owner);
    rows.map(|row| i64::from(world.units.hp[row].max(0))).sum()
}
