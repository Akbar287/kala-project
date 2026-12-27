#![allow(clippy::unwrap_used, reason = "test")]
//! Bot di Zaman AI (§6), diuji lewat laga sungguhan.

use kala_bot::Bot;
use kala_data::{BuildingKind, Code, Command, Cost, GameData, Lineup, PlayerCommand, Scenario, TILE, UnitClass};
use kala_sim::{Event, World};

/// Laga dua bot sejak zaman 10, dengan modal supaya ekonominya langsung jalan.
fn game(data: &GameData, kind: u8, nations: &[&str]) -> (World, Vec<Bot>) {
    let nations = Lineup::new(&nations.iter().map(|code| Code::new(code).unwrap()).collect::<Vec<_>>());
    let scenario = Scenario::Match {
        seed: 11,
        size: 0,
        kind,
        players: 2,
        ages: [10, 10],
        nations,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let mut world = World::new(data, &scenario);
    let plenty = Cost { food: 3000, wood: 3000, mineral: 3000, wealth: 3000, knowledge: 3000, energy: 1500 };
    (0..2).for_each(|player| world.grant(player, &plenty));
    let bots = (0..2).map(|player| Bot::new(data.bot("easy"), 11, player)).collect();
    (world, bots)
}

fn play(world: &mut World, bots: &mut [Bot], seconds: u32, mut each: impl FnMut(&World)) {
    for _ in 0..seconds * 10 {
        for (player, bot) in bots.iter_mut().enumerate() {
            if let Some(command) = bot.act(&world.view(player as u8)) {
                world.queue(command);
            }
        }
        world.step();
        each(world);
    }
}

#[test]
fn zai_2_the_bot_builds_data_centers_and_runs_programs() {
    let data = GameData::shipped();
    // Bangsa umum, dan Meksiko yang programnya sendiri lebih berguna daripada yang umum.
    let (mut world, mut bots) = game(&data, 1, &["", "MEX"]);
    // Pusat data bisa hancur lagi, jadi yang dicatat yang terbanyak pernah berdiri.
    let (mut running, mut centers) = ([Vec::new(), Vec::new()], [0; 2]);
    play(&mut world, &mut bots, 14 * 60, |world| {
        if world.tick().is_multiple_of(50) {
            for (player, seen) in running.iter_mut().enumerate() {
                let active =
                    world.view(player as u8).programs().filter(|(.., on)| *on).map(|(_, def, _)| def.id.clone());
                seen.extend(active.collect::<Vec<_>>());
                seen.sort();
                seen.dedup();
                let now = world.building_ids(player as u8, Some(BuildingKind::DataCenter)).len();
                centers[player] = centers[player].max(now);
            }
        }
    });
    assert!(centers.iter().all(|count| *count >= 2), "pusat data terbanyak {centers:?}");
    assert!(running[0].contains(&"logistics".to_owned()), "{:?}", running[0]);
    assert!(running[1].contains(&"mex_milpa_cerdas".to_owned()), "{:?}", running[1]);
}

#[test]
fn zai_5_the_bot_keeps_public_trust() {
    let data = GameData::shipped();
    let (mut world, mut bots) = game(&data, 1, &["", ""]);
    let (mut lowest, mut levels) = ([100; 2], [0_u16; 2]);
    play(&mut world, &mut bots, 14 * 60, |world| {
        for player in 0..2_u8 {
            if let Some((trust, _, level)) = world.view(player).trust() {
                let seat = usize::from(player);
                lowest[seat] = lowest[seat].min(trust);
                levels[seat] |= 1 << level;
            }
        }
    });
    assert!(lowest.iter().all(|trust| *trust >= 45), "kepercayaan terendah {lowest:?}");
    assert!(levels.iter().all(|seen| *seen > 1), "bot hanya memakai otonomi manual: {levels:?}");
}

/// Mendirikan bangunan jadi di dekat titik ini, di tempat pertama yang cocok.
fn place(world: &mut World, player: u8, kind: BuildingKind, near: (i32, i32)) {
    let (cx, cy) = (near.0 / TILE, near.1 / TILE);
    let spots = (3..24).flat_map(|ring: i32| {
        let side = move |step: i32| [(step, -ring), (step, ring), (-ring, step), (ring, step)];
        (-ring..=ring).flat_map(side)
    });
    let view = world.view(player);
    let spot = spots.map(|(dx, dy)| (cx + dx, cy + dy)).find(|(x, y)| view.can_place(kind, *x, *y)).unwrap();
    world.place_building(player, kind, spot.0, spot.1, true).unwrap();
}

#[test]
fn zai_4_the_bot_strikes_gathered_robots_and_hacks_networks() {
    let data = GameData::shipped();
    // Di Benua, supaya Tim Siber bisa berjalan ke lawan.
    let (mut world, mut bots) = game(&data, 0, &["", ""]);
    let home = world.view(0).home().unwrap();
    let rival = world.view(1).home().unwrap();
    for _ in 0..2 {
        place(&mut world, 0, BuildingKind::DataCenter, home);
        place(&mut world, 1, BuildingKind::DataCenter, rival);
    }
    place(&mut world, 0, BuildingKind::CyberCenter, home);
    let tank = world.data().unit_in_line(UnitClass::Cav, 10).unwrap();
    // Pusat data lawan sudah dikenal.
    for (dx, dy) in [(-6, 0), (6, 0), (0, -6), (0, 6)] {
        world.spawn(0, 0, rival.0 + dx * TILE, rival.1 + dy * TILE);
    }
    // Dua pusat data belum cukup untuk semua program, jadi serangannya dinyalakan lebih dulu.
    let strike = Command::Program { program: 4, on: true };
    (0..11).for_each(|_| world.step());
    world.queue(PlayerCommand { tick: world.tick() + 1, player: 0, seq: 0, command: strike });
    let (mut strikes, mut stunned, mut hacked) = (0, 0, 0);
    for tick in 0..5 * 600 {
        if tick == 250 {
            // Rombongan robot lawan muncul di dekat kota setelah programnya siap.
            for index in 0..8 {
                world.spawn(tank, 1, home.0 + (8 + index % 4) * TILE, home.1 + (index / 4) * TILE);
            }
        }
        if let Some(command) = bots[0].act(&world.view(0)) {
            strikes += i32::from(matches!(command.command, Command::CyberStrike { .. }));
            world.queue(command);
        }
        world.step();
        for event in world.events() {
            match event {
                Event::Stunned { player: 1, count, .. } => stunned += count,
                Event::Halted { by: 0, .. } => hacked += 1,
                _ => {}
            }
        }
    }
    assert!(strikes > 0 && stunned >= 4, "{strikes} serangan, {stunned} robot lumpuh");
    assert!(hacked > 0, "Tim Siber tidak pernah bekerja");
}
