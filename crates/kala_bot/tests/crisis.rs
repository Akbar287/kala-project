#![allow(clippy::unwrap_used, reason = "test")]
//! Bot dan senjata strategis (`TMP-8`), diuji lewat laga sungguhan.

use kala_bot::Bot;
use kala_data::{BuildingKind, Command, Cost, GameData, Lineup, PlayerCommand, Scenario, TILE, UnitClass};
use kala_sim::{Event, World};

/// Laga zaman 9 dengan Jam Krisis. Kedua pemain kaya dan punya Pangkalan Udara, dan masing-masing
/// sudah mengenal kota lawannya. Hanya pemain 0 yang dimainkan bot.
fn game(data: &GameData) -> (World, Bot) {
    let nations = Lineup::default();
    let scenario = Scenario::Match {
        seed: 11,
        size: 0,
        kind: 0,
        players: 2,
        ages: [9, 9],
        nations,
        crisis: true,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let mut world = World::new(data, &scenario);
    let plenty = Cost { food: 5000, wood: 5000, mineral: 9000, wealth: 5000, knowledge: 5000, energy: 9000 };
    (0..2).for_each(|player| world.grant(player, &plenty));
    let homes = [0, 1].map(|player| world.view(player).home().unwrap());
    for player in 0..2_u8 {
        place(&mut world, player, BuildingKind::AirBase, homes[usize::from(player)]);
    }
    // Pengintai di empat sisi kota lawannya, supaya kedua kota pernah dilihat.
    for (player, (x, y)) in [(0, homes[1]), (1, homes[0])] {
        for (dx, dy) in [(-6, 0), (6, 0), (0, -6), (0, 6)] {
            world.spawn(0, player, x + dx * TILE, y + dy * TILE);
        }
    }
    (0..11).for_each(|_| world.step());
    (world, Bot::new(data.bot("easy"), 11, 0))
}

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

/// Memainkan bot sekian detik. Hasilnya tempat senjata yang diluncurkannya.
fn play(world: &mut World, bot: &mut Bot, seconds: u32) -> Vec<(i32, i32)> {
    let mut launched = Vec::new();
    for _ in 0..seconds * 10 {
        if let Some(command) = bot.act(&world.view(0)) {
            world.queue(command);
        }
        world.step();
        launched.extend(world.events().iter().filter_map(|event| match event {
            Event::Launched { by: 0, at } => Some(*at),
            _ => None,
        }));
    }
    launched
}

fn launch(world: &mut World, (x, y): (i32, i32)) {
    world.queue(PlayerCommand { tick: world.tick() + 1, player: 1, seq: 0, command: Command::Launch { x, y } });
}

#[test]
fn tmp_8_the_bot_only_retaliates() {
    let data = GameData::shipped();
    let (mut world, mut bot) = game(&data);
    let rival = world.view(1).home().unwrap();
    assert_eq!(play(&mut world, &mut bot, 60), [], "bot menembak lebih dulu");
    let home = world.view(0).home().unwrap();
    launch(&mut world, home);
    let answer = play(&mut world, &mut bot, 60);
    let [at] = answer[..] else { panic!("satu balasan untuk satu serangan: {answer:?}") };
    let away = (at.0 - rival.0).abs().max((at.1 - rival.1).abs());
    assert!(away < 20 * TILE, "balasannya jatuh {} petak dari kota lawan", away / TILE);
    assert_eq!(world.crisis_clock(), Some(4));
    // Balasannya sekali saja, juga setelah jedanya habis.
    assert_eq!(play(&mut world, &mut bot, 200), []);
}

#[test]
fn zai_9_the_bot_never_fills_the_crisis_clock() {
    let data = GameData::shipped();
    let (mut world, mut bot) = game(&data);
    (0..6).for_each(|_| world.cause_incident(1));
    let home = world.view(0).home().unwrap();
    launch(&mut world, home);
    assert_eq!(play(&mut world, &mut bot, 60), [], "senjata ini akan mengakhiri laga tanpa pemenang");
    assert_eq!((world.crisis_clock(), world.is_over()), (Some(8), false));
}

#[test]
fn tmp_8_troops_leave_the_circle() {
    let data = GameData::shipped();
    let (mut world, mut bot) = game(&data);
    let home = world.view(0).home().unwrap();
    let at = (home.0, home.1 + 9 * TILE);
    let kind = data.unit_in_line(UnitClass::Inf, 9).unwrap();
    let spots = (0..16).map(|index| (at.0 + (index % 4 - 2) * TILE, at.1 + (index / 4 - 2) * TILE));
    let troops: Vec<_> = spots.filter_map(|(x, y)| world.spawn(kind, 0, x, y)).collect();
    assert!(troops.len() >= 10, "hanya {} yang dapat tempat", troops.len());
    launch(&mut world, at);
    play(&mut world, &mut bot, 17);
    let alive = troops.iter().filter(|id| world.owner(**id) == Some(0)).count();
    assert!(alive + 2 >= troops.len(), "{alive} dari {} yang selamat", troops.len());
}

/// Mineral paling sedikit yang pernah disisakan bot selama dua menit setelah ditembak.
fn least_mineral_after_a_strike(age: u8) -> i32 {
    let data = GameData::shipped();
    let nations = Lineup::default();
    let scenario = Scenario::Match {
        seed: 11,
        size: 0,
        kind: 0,
        players: 2,
        ages: [age, 10],
        nations,
        crisis: true,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let mut world = World::new(&data, &scenario);
    let plenty = Cost { food: 4000, wood: 4000, mineral: 1600, wealth: 4000, knowledge: 4000, energy: 1600 };
    world.grant(0, &plenty);
    world.grant(1, &Cost { mineral: 4000, energy: 4000, ..Cost::default() });
    world.set_age(1, 9);
    let homes = [0, 1].map(|player| world.view(player).home().unwrap());
    place(&mut world, 1, BuildingKind::AirBase, homes[1]);
    world.spawn(0, 1, homes[0].0 + 6 * TILE, homes[0].1);
    (0..11).for_each(|_| world.step());
    let mut bot = Bot::new(data.bot("easy"), 11, 0);
    launch(&mut world, (homes[0].0 + 7 * TILE, homes[0].1));
    let mut least = i32::MAX;
    for _ in 0..1200 {
        if let Some(order) = bot.act(&world.view(0)) {
            world.queue(order);
        }
        world.step();
        least = least.min(world.player(0).stock()[2]);
    }
    assert_eq!(world.crisis_clock(), Some(2), "senjatanya tidak jatuh");
    least
}

#[test]
fn tmp_8_the_bot_saves_for_revenge_only_when_it_can_launch() {
    let least = least_mineral_after_a_strike(7);
    assert!(least < 1000, "bot zaman 7 menahan {least} Mineral untuk senjata yang belum dikenalnya");
}
