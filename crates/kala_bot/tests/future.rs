#![allow(clippy::unwrap_used, reason = "test")]
//! Bot di Zaman AI (§6), diuji lewat laga sungguhan.

use kala_bot::Bot;
use kala_data::{BuildingKind, Code, Cost, GameData, Lineup, Scenario};
use kala_sim::World;

/// Laga dua bot sejak zaman 10, dengan modal supaya ekonominya langsung jalan.
fn game(data: &GameData, kind: u8, nations: &[&str]) -> (World, Vec<Bot>) {
    let nations = Lineup::new(&nations.iter().map(|code| Code::new(code).unwrap()).collect::<Vec<_>>());
    let scenario = Scenario::Match { seed: 11, size: 0, kind, players: 2, ages: [10, 10], nations };
    let mut world = World::new(data, &scenario);
    let plenty = Cost { food: 3000, wood: 3000, mineral: 3000, wealth: 3000, knowledge: 3000, energy: 1500 };
    (0..2).for_each(|player| world.grant(player, &plenty));
    let bots = (0..2).map(|player| Bot::new(&data.bots, 0, 11, player)).collect();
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
