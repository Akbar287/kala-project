//! Duel uji dua pasukan berbiaya sama (`TMP-2`, `UJI-3`).

use crate::units::Task;
use crate::{Map, World};
use kala_data::{GameData, TILE, UnitClass};

/// Biaya tiap pasukan menurut `TMP-2`.
pub const DUEL_BUDGET: i32 = 3360;
/// Zaman stat yang dipakai kalibrasi.
pub const DUEL_AGE: u8 = 3;
const MAP: i32 = 64;
/// Jarak dua garis depan dan jumlah unit per baris, dalam petak.
const GAP: i32 = 12;
const FRONT: i32 = 12;
const TIME_LIMIT: u32 = 3000;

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

/// Sisa HP pasukan pertama dikurangi sisa pasukan kedua dalam persen, rata-rata dari dua arah.
#[must_use]
pub fn duel(data: &GameData, age: u8, a: UnitClass, b: UnitClass) -> i32 {
    let forward = fight(data, age, a, b);
    let backward = fight(data, age, b, a);
    (forward - backward) / 2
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
    let mut world = World::with_map(data, 1, Map::grassland(data, MAP as u16), 2);
    let mut start = [0_i64; 2];
    for (owner, class) in [a, b].into_iter().enumerate() {
        let Some(kind) = data.unit_in_line(class, age) else { return 0 };
        let count = DUEL_BUDGET / base_price(data, kind);
        let away = if owner == 0 { -1 } else { 1 };
        let first = world.units.len();
        for index in 0..count {
            let (line, place) = (index / FRONT, index % FRONT);
            let in_line = (count - line * FRONT).min(FRONT);
            let x = MAP * TILE / 2 + (2 * place - in_line + 1) * TILE / 2;
            let y = MAP * TILE / 2 + away * (GAP * TILE / 2 + line * TILE);
            world.spawn(kind, owner as u8, x, y);
        }
        for row in first..world.units.len() {
            // Setiap unit maju lurus sampai melewati garis awal lawan.
            let to = (world.units.x[row], MAP * TILE / 2 - away * GAP * TILE);
            world.order_move(&[row], to, Task::AttackMove, false);
        }
        start[owner] = strength(&world, owner as u8);
    }
    for _ in 0..TIME_LIMIT {
        world.step();
        if (0..2).any(|owner| strength(&world, owner) == 0) {
            break;
        }
    }
    let left = |owner: u8| (strength(&world, owner) * 1000 / start[usize::from(owner)]) as i32;
    (left(0) - left(1)) / 10
}

fn strength(world: &World, owner: u8) -> i64 {
    let rows = world.units.rows().filter(|row| world.units.owner[*row] == owner);
    rows.map(|row| i64::from(world.units.hp[row].max(0))).sum()
}
