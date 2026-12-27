#![allow(clippy::unwrap_used, reason = "test")]
//! Gambar untuk penonton dan pemain yang sudah kalah (`TEK-18`, `PETA-5`).

use kala_data::{Command, GameData, Lineup, NEUTRAL, PlayerCommand, Scenario, Snapshot};
use kala_sim::World;

/// Tingkat kabut "terlihat sekarang" di dua bit bawah.
const VISIBLE: u8 = 2;

fn seen(world: &World, viewer: Option<u8>, full: bool) -> Snapshot {
    let mut bytes = Vec::new();
    if full {
        world.write_full_snapshot(viewer, &mut bytes);
    } else {
        world.write_snapshot(viewer, &mut bytes);
    }
    let mut snapshot = Snapshot::default();
    snapshot.read(&bytes).unwrap();
    snapshot
}

fn start(players: u8) -> World {
    let scenario = Scenario::Match {
        seed: 7,
        size: u8::from(players > 2),
        kind: 0,
        players,
        ages: [1, 10],
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    World::new(&GameData::shipped(), &scenario)
}

#[test]
fn tek_18_viewers_without_a_seat_see_the_whole_map() {
    let mut world = start(2);
    (0..30).for_each(|_| world.step());
    let own = seen(&world, Some(0), true);
    assert!(own.fog.contains(&0), "pemain masih punya kabut");
    let all = seen(&world, None, true);
    assert_eq!(all.fog.len(), own.fog.len());
    assert!(all.fog.iter().all(|level| level & 3 == VISIBLE));
    let owners = |snapshot: &Snapshot| {
        let mut owners = snapshot.fog.iter().map(|level| level >> 4).collect::<Vec<_>>();
        owners.sort_unstable();
        owners.dedup();
        owners
    };
    assert_eq!(owners(&own), [0, 1]);
    // Kota netral juga punya wilayah.
    assert_eq!(owners(&all), [0, 1, 2, NEUTRAL + 1], "wilayah semua pemain terlihat");
    assert!(all.units.len() > own.units.len());
}

#[test]
fn tek_18_a_jump_brings_its_own_fog() {
    let mut world = start(2);
    (0..31).for_each(|_| world.step());
    // Kabut biasanya bergilir, supaya snapshot-nya kecil. Setelah melompat, semuanya harus ikut.
    let turns = [0, 1].map(|player| seen(&world, Some(player), false).fog.len());
    assert!(turns.contains(&0) && turns.iter().any(|length| *length > 0), "{turns:?}");
    assert!([Some(0), Some(1), None].iter().all(|viewer| !seen(&world, *viewer, true).fog.is_empty()));
}

#[test]
fn peta_5_the_fog_lifts_for_a_defeated_player() {
    let mut world = start(3);
    (0..10).for_each(|_| world.step());
    world.queue(PlayerCommand { tick: world.tick() + 1, player: 0, seq: 0, command: Command::Resign });
    (0..3).for_each(|_| world.step());
    assert_eq!(world.winner(), None);
    let clear = (0..12).any(|_| {
        world.step();
        let fog = seen(&world, Some(0), false).fog;
        !fog.is_empty() && fog.iter().all(|level| level & 3 == VISIBLE)
    });
    assert!(clear);
}
