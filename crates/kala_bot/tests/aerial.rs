#![allow(clippy::unwrap_used)]
//! Bot dan pesawat (`BOT-2`, `TMP-3`): membuat, memakai, dan melawan.

use kala_bot::Bot;
use kala_data::{
    BuildingKind, Command, GameData, Lineup, PlayerCommand, Resource, Scenario, Stance, TILE, Travel, UnitClass,
};
use kala_sim::{Survey, World};

const MINUTE: u32 = 600;

fn modern(seed: u64, bots: &[u8]) -> (World, Vec<(u8, Bot)>) {
    let data = GameData::shipped();
    let world = World::new(
        &data,
        &Scenario::Match {
            seed,
            size: 0,
            kind: 0,
            players: 2,
            ages: [8, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = bots.iter().map(|player| (*player, Bot::new(data.bot("easy"), seed, *player))).collect();
    (world, bots)
}

fn advance(world: &mut World, bots: &mut [(u8, Bot)], ticks: u32) {
    for _ in 0..ticks {
        if world.winner().is_some() {
            return;
        }
        let orders: Vec<_> = bots.iter_mut().filter_map(|(player, bot)| bot.act(&world.view(*player))).collect();
        orders.into_iter().for_each(|order| world.queue(order));
        world.step();
    }
}

fn planes(world: &World, player: u8) -> Vec<(i32, i32)> {
    let flies = |unit: &kala_data::EntityId| {
        world.data().units[usize::from(world.kind_of(*unit).unwrap())].travel == Travel::Air
    };
    let own = world.ids().into_iter().filter(|unit| world.owner(*unit) == Some(player));
    own.filter(flies).map(|unit| world.position(unit).unwrap()).collect()
}

#[test]
fn bot_2_builds_aircraft_and_sends_them_to_the_enemy() {
    let (mut world, mut bots) = modern(3, &[0, 1]);
    let towns = [0, 1].map(|player| world.city_center(player).unwrap());
    let (mut built, mut raided) = ([false; 2], false);
    for _ in 0..70 {
        advance(&mut world, &mut bots, MINUTE / 2);
        for player in 0..2_u8 {
            let flying = planes(&world, player);
            built[usize::from(player)] |= flying.len() >= 2;
            let rival = towns[usize::from(1 - player)];
            raided |= flying.iter().any(|(x, y)| (x - rival.0).abs().max((y - rival.1).abs()) < 22 * TILE);
        }
        if raided && built == [true; 2] {
            break;
        }
    }
    assert_eq!(built, [true; 2], "kedua bot punya pesawat");
    assert!(raided, "pesawatnya sampai ke kota lawan");
}

/// Bot di kursi 1 dengan sejumlah pesawat lawan yang berputar di dekat kotanya sejak awal.
fn watched(seed: u64, planes: i32) -> (World, Vec<(u8, Bot)>) {
    let (mut world, bots) = modern(seed, &[1]);
    world.set_age(1, 9);
    let jet = world.data().unit_index("jet").unwrap();
    let (x, y) = world.city_center(1).unwrap();
    let towards = if x > i32::from(world.map().size()) * TILE / 2 { -1 } else { 1 };
    // Hanya dipamerkan di tepi pandangan kota, tanpa menyerang.
    let ids = (0..planes).map(|index| world.spawn(jet, 0, x + towards * 11 * TILE, y + (index - 4) * TILE).unwrap());
    let units = ids.collect();
    let command = Command::Stance { units, stance: Stance::HoldFire };
    world.queue(PlayerCommand { tick: 1, player: 0, seq: 0, command });
    (world, bots)
}

/// Bagian ACV dan RNG dari prajurit darat yang dipesan bot, dalam persen.
fn antiair_share(seed: u64, planes: i32) -> usize {
    let (mut world, mut bots) = watched(seed, planes);
    let (mut useful, mut other) = (0, 0);
    for _ in 0..16 * MINUTE {
        if let Some(order) = bots[0].1.act(&world.view(1)) {
            // Prajurit sewaan (`EKO-21`) mengisi bagian pasukan yang sama dengan yang dilatih.
            let class = match order.command {
                Command::Train { unit, .. } => Some(world.data().units[usize::from(unit)].class),
                Command::Hire { class, .. } => Some(class),
                _ => None,
            };
            match class {
                Some(UnitClass::Acv | UnitClass::Rng) => useful += 1,
                Some(UnitClass::Inf | UnitClass::Cav | UnitClass::Sge) => other += 1,
                _ => {}
            }
            world.queue(order);
        }
        world.step();
    }
    // Barak baru jadi di menit ke-6. Terlalu sedikit prajurit belum menggambarkan pilihan bot.
    assert!(useful + other >= 40, "hanya {} prajurit dipesan", useful + other);
    useful * 100 / (useful + other)
}

#[test]
fn bot_2_answers_aircraft_with_antiaircraft_troops() {
    let total = |planes: i32| (1..=4).map(|seed| antiair_share(seed, planes)).sum::<usize>() / 4;
    let (attacked, usual) = (total(9), total(0));
    assert!(attacked >= usual + 20, "{attacked}% saat ada pesawat, biasanya {usual}%");
}

/// Saat terancam bot melepas tabungannya. Tanpa Kayu untuk Kamp Kayu dan tanpa Pasar, ia macet sampai
/// laga berakhir.
#[test]
fn bot_2_never_spends_the_wood_for_its_lumber_camp() {
    let mut survey = Survey::default();
    for seed in 1..=8 {
        let (mut world, mut bots) = watched(seed, 9);
        let mut stuck = 0;
        while world.winner().is_none() && world.tick() < 12 * MINUTE {
            advance(&mut world, &mut bots, 10);
            let view = world.view(1);
            view.survey(&mut survey);
            let source = survey.buildings.iter().any(|site| site.resource == Some(Resource::Wood));
            let broke = view.me().stock()[Resource::Wood as usize] < view.building_cost(BuildingKind::LumberCamp).wood;
            stuck = if broke && !source { stuck + 1 } else { 0 };
            assert!(stuck < 60, "seed {seed}: semenit tanpa Kayu dan tanpa Kamp Kayu");
        }
    }
}

/// Pasukan payung yang tidak pernah diterjunkan bot hanya membuang uang.
#[test]
fn bot_2_never_buys_paratroopers() {
    let (mut world, mut bots) = modern(5, &[0]);
    let (mut planes, mut troops) = (0, 0);
    for _ in 0..25 * MINUTE {
        if let Some(order) = bots[0].1.act(&world.view(0)) {
            if let Command::Train { building, unit } = order.command
                && world.building_ids(0, Some(BuildingKind::AirBase)).contains(&building)
            {
                let flies = world.data().units[usize::from(unit)].travel == Travel::Air;
                *(if flies { &mut planes } else { &mut troops }) += 1;
            }
            world.queue(order);
        }
        world.step();
    }
    assert!(planes > 0, "Pangkalan Udara dipakai");
    assert_eq!(troops, 0, "INF berharga 1,5 kali lipat dibeli di Pangkalan Udara");
}
