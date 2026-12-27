#![allow(clippy::unwrap_used, reason = "test")]
//! Bot dan cara menang yang bisa dilihat mendekat (§8.3), diuji lewat laga sungguhan.

use kala_bot::Bot;
use kala_data::{
    BotLevel, BotSkill, BuildingKind, Command, Cost, EntityId, GameData, Lineup, PlayerCommand, Scenario, TILE,
    UnitClass,
};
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
        teams: Scenario::FREE,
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

/// Tempat senjata strategis yang ditembakkan bot selama dua menit setelah lawannya memulai proyek.
fn strikes_on_a_project(skills: Vec<BotSkill>, incidents: u32, project: bool) -> (Vec<(i32, i32)>, (i32, i32)) {
    let data = GameData::shipped();
    let (mut world, _, center) = game(&data, 1);
    let (home, rival) = (world.view(0).home().unwrap(), world.center_of(center).unwrap());
    place(&mut world, 0, BuildingKind::AirBase, home);
    // Pengintai di sekeliling proyeknya, supaya tempat itu pernah dilihat.
    for (dx, dy) in [(-8, 0), (8, 0), (0, -8), (0, 8)] {
        world.spawn(0, 0, rival.0 + dx * TILE, rival.1 + dy * TILE);
    }
    // Insiden milik bot sendiri, karena lawannya butuh kepercayaan publik untuk memulai proyek.
    (0..incidents).for_each(|_| world.cause_incident(0));
    if project {
        world.queue(PlayerCommand {
            tick: world.tick() + 1,
            player: 1,
            seq: 0,
            command: Command::Project { building: center },
        });
    }
    (0..11).for_each(|_| world.step());
    assert_eq!(!world.projects().is_empty(), project);
    let mut bot = Bot::new(&BotLevel { skills, ..data.bot("easy").clone() }, 11, 0);
    let mut shots = Vec::new();
    play(&mut world, &mut bot, 120, |world, _| {
        shots.extend(world.events().iter().filter_map(|event| match event {
            Event::Launched { by: 0, at } => Some(*at),
            _ => None,
        }));
        false
    });
    (shots, rival)
}

/// Sulit dan Sangat Sulit boleh menembak lebih dulu, tetapi hanya untuk menghentikan lawan yang hampir
/// menang, dan tidak pernah kalau tembakannya memenuhi Jam Krisis.
#[test]
fn tmp_8_only_a_skilled_bot_strikes_first_and_only_at_a_countdown() {
    let preempts = || vec![BotSkill::Preempt];
    let (shots, rival) = strikes_on_a_project(preempts(), 0, true);
    let [at] = shots[..] else { panic!("satu tembakan ke proyek: {shots:?}") };
    let radius = GameData::shipped().ai.weapon.tiles * TILE;
    assert!((at.0 - rival.0).abs().max((at.1 - rival.1).abs()) <= radius, "{at:?} jauh dari {rival:?}");
    assert_eq!(strikes_on_a_project(vec![], 0, true).0, [], "Mudah menembak lebih dulu");
    assert_eq!(strikes_on_a_project(preempts(), 0, false).0, [], "tidak ada yang menghitung mundur");
    assert_eq!(strikes_on_a_project(preempts(), 8, true).0, [], "tembakan ini mengakhiri laga tanpa pemenang");
}
