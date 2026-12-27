#![allow(clippy::unwrap_used, reason = "test")]
//! Bot dan cara menang yang bisa dilihat mendekat (§8.3), diuji lewat laga sungguhan.

use kala_bot::Bot;
use kala_data::{BuildingKind, Command, Cost, EntityId, GameData, Lineup, PlayerCommand, Scenario, TILE, UnitClass};
use kala_sim::{Ending, Event, World};

/// Laga zaman 10 di Stepa. Pemain di `labs` sudah punya lima pusat data. Hanya pemain 0 yang dimainkan bot.
fn game(data: &GameData, labs: u8) -> (World, Bot, EntityId) {
    let nations = Lineup::default();
    let scenario = Scenario::Match {
        seed: 11,
        size: 0,
        kind: 2,
        players: 2,
        ages: [10, 10],
        nations,
        crisis: true,
        income: Scenario::EVEN,
    };
    let mut world = World::new(data, &scenario);
    let plenty = Cost { food: 6000, wood: 6000, mineral: 6000, wealth: 9000, knowledge: 9000, energy: 20_000 };
    (0..2).for_each(|player| world.grant(player, &plenty));
    let home = world.view(labs).home().unwrap();
    let centers: Vec<EntityId> = (0..5).map(|_| place(&mut world, labs, BuildingKind::DataCenter, home)).collect();
    (0..11).for_each(|_| world.step());
    (world, Bot::new(data.bot("easy"), 11, 0), centers[0])
}

/// Mendirikan bangunan jadi di dekat titik ini, di tempat pertama yang cocok.
fn place(world: &mut World, player: u8, kind: BuildingKind, near: (i32, i32)) -> EntityId {
    let (cx, cy) = (near.0 / TILE, near.1 / TILE);
    let spots = (3..24).flat_map(|ring: i32| {
        let side = move |step: i32| [(step, -ring), (step, ring), (-ring, step), (ring, step)];
        (-ring..=ring).flat_map(side)
    });
    let view = world.view(player);
    // Jumlah pusat data dibatasi jumlah kota, jadi lahannya dicari untuk Universitas yang sama besarnya.
    let fits = |x: i32, y: i32| view.can_place(BuildingKind::University, x, y);
    let spot = spots.map(|(dx, dy)| (cx + dx, cy + dy)).find(|(x, y)| fits(*x, *y)).unwrap();
    world.place_building(player, kind, spot.0, spot.1, true).unwrap()
}

/// Memainkan bot sekian detik, atau sampai `stop`.
fn play(
    world: &mut World,
    bot: &mut Bot,
    seconds: u32,
    mut stop: impl FnMut(&World, Option<&Command>) -> bool,
) -> bool {
    (0..seconds * 10).any(|_| {
        let command = bot.act(&world.view(0));
        let order = command.as_ref().map(|command| command.command.clone());
        command.into_iter().for_each(|command| world.queue(command));
        world.step();
        stop(world, order.as_ref())
    })
}

fn begins(world: &World, _: Option<&Command>) -> bool {
    world.events().iter().any(|event| matches!(event, Event::ProjectStarted { player: 0, .. }))
}

#[test]
fn zai_8_the_bot_finishes_a_project_it_can_afford() {
    let data = GameData::shipped();
    let (mut world, mut bot, _) = game(&data, 0);
    assert!(play(&mut world, &mut bot, 240, begins), "proyeknya tidak pernah dimulai");
    assert!(play(&mut world, &mut bot, 420, |world, _| world.is_over()), "{:?}", world.projects());
    assert_eq!((world.winner(), world.ending()), (Some(0), Some(Ending::Project)));
}

#[test]
fn zai_8_the_bot_does_not_start_a_project_that_would_fail() {
    let data = GameData::shipped();
    // Otonomi baru boleh diganti setelah 30 detik. Yang penuh menurunkan kepercayaan 6 poin per menit, jadi
    // proyeknya pasti gagal. Yang manual aman, dan dimulai dalam waktu yang sama.
    for (level, starts) in [(2, false), (0, true)] {
        let (mut world, mut bot, _) = game(&data, 0);
        world.queue(PlayerCommand { tick: world.tick() + 1, player: 0, seq: 0, command: Command::Autonomy { level } });
        world.step();
        assert_eq!(play(&mut world, &mut bot, 28, begins), starts, "otonomi {level}");
    }
}

#[test]
fn zai_8_the_bot_marches_on_a_rival_project() {
    let data = GameData::shipped();
    let (mut world, mut bot, site) = game(&data, 1);
    let place = world.center_of(site).unwrap();
    let home = world.view(0).home().unwrap();
    let soldier = data.unit_in_line(UnitClass::Inf, 10).unwrap();
    for index in 0..40 {
        world.spawn(soldier, 0, home.0 + (index % 8 - 4) * TILE, home.1 + (5 + index / 8) * TILE);
    }
    world.queue(PlayerCommand {
        tick: world.tick() + 1,
        player: 1,
        seq: 0,
        command: Command::Project { building: site },
    });
    let near = |x: i32, y: i32| (x - place.0).abs().max((y - place.1).abs()) <= 21 * TILE;
    let goes = play(&mut world, &mut bot, 300, |_, order| match order {
        Some(Command::Move { units, x, y, attack: true, .. }) => units.len() >= 5 && near(*x, *y),
        Some(Command::Attack { target, .. }) => *target == site,
        _ => false,
    });
    assert!(goes, "bot membiarkan proyek lawannya");
}
