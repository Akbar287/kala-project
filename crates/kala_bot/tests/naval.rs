#![allow(clippy::unwrap_used)]
//! Bot di Kepulauan (`BOT-2`, `PETA-2`): melaut, menangkap ikan, dan mendarat di pulau lawan.

use kala_bot::Bot;
use kala_data::{BuildingKind, Command, GameData, Lineup, Scenario, UnitClass};
use kala_sim::{Ending, Survey, World};

const MINUTE: u32 = 600;

fn islands(seed: u64) -> (World, Vec<Bot>) {
    let data = GameData::shipped();
    let kind = data.map_kinds.iter().position(|kind| kind.id == "islands").unwrap() as u8;
    let world = World::new(
        &data,
        &Scenario::Match {
            seed,
            size: 0,
            kind,
            players: 2,
            ages: [1, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = (0..2).map(|player| Bot::new(data.bot("easy"), seed, player)).collect();
    (world, bots)
}

fn advance(world: &mut World, bots: &mut [Bot], ticks: u32) {
    for _ in 0..ticks {
        if world.winner().is_some() {
            return;
        }
        let orders: Vec<_> =
            bots.iter_mut().enumerate().filter_map(|(player, bot)| bot.act(&world.view(player as u8))).collect();
        orders.into_iter().for_each(|order| world.queue(order));
        world.step();
    }
}

fn boats(world: &World, player: u8, id: &str) -> usize {
    let kind = world.data().unit_index(id).unwrap();
    let ids = world.ids().into_iter().filter(|unit| world.kind_of(*unit) == Some(kind));
    ids.filter(|unit| world.owner(*unit) == Some(player)).count()
}

#[test]
fn bot_2_fishes_and_builds_a_harbour_on_islands() {
    let (mut world, mut bots) = islands(3);
    advance(&mut world, &mut bots, 11 * MINUTE);
    for player in 0..2 {
        assert!(!world.building_ids(player, Some(BuildingKind::Dock)).is_empty(), "pemain {player}: tanpa Dermaga");
        assert!(boats(&world, player, "fishing-boat") >= 2, "pemain {player}: tanpa nelayan");
    }
}

#[test]
fn bot_2_lands_troops_on_the_enemy_island() {
    let (mut world, mut bots) = islands(3);
    let towns: Vec<_> = (0..2).map(|player| world.city_center(player).unwrap()).collect();
    let mut landed = false;
    for _ in 0..40 {
        advance(&mut world, &mut bots, MINUTE);
        landed |= (0..2_u8).any(|player| {
            let rival = towns[usize::from(1 - player)];
            let ashore = world.ids().into_iter().filter(|unit| {
                let infantry = world.data().units[usize::from(world.kind_of(*unit).unwrap())].class == UnitClass::Inf
                    && world.owner(*unit) == Some(player);
                let (x, y) = world.position(*unit).unwrap();
                infantry && (x - rival.0).abs().max((y - rival.1).abs()) < 24 * 1024
            });
            ashore.count() >= 4
        });
        if landed {
            break;
        }
    }
    assert!(landed, "tidak ada pendaratan dalam 40 menit");
}

#[test]
fn bot_2_conquers_across_the_sea() {
    let (mut world, mut bots) = islands(5);
    advance(&mut world, &mut bots, 76 * MINUTE);
    assert!(world.winner().is_some());
    assert_eq!(world.ending(), Some(Ending::Conquest), "menang lewat pendaratan, bukan skor");
}

/// Tambang di pulau lain tidak bisa dicapai dengan berjalan kaki, jadi perintahnya hanya membuang jatah.
#[test]
fn bot_2_never_sends_workers_to_another_island() {
    let (mut world, mut bots) = islands(122);
    let (mut survey, mut sent, mut lost) = (Survey::default(), 0, 0);
    while world.winner().is_none() && world.tick() < 40 * MINUTE {
        for (player, bot) in (0..).zip(&mut bots) {
            let Some(order) = bot.act(&world.view(player)) else { continue };
            if let Command::Work { units, building, .. } = &order.command {
                let view = world.view(player);
                view.survey(&mut survey);
                let site = survey.buildings.iter().find(|site| site.id == *building).unwrap();
                for worker in survey.units.iter().filter(|unit| units.contains(&unit.id)) {
                    sent += 1;
                    lost += i32::from(!view.can_walk_to(worker.at, site.kind, site.corner));
                }
            }
            world.queue(order);
        }
        world.step();
    }
    assert!(sent > 100, "hanya {sent} pekerja disuruh");
    assert_eq!(lost, 0, "pekerja disuruh ke tempat yang tidak bisa dicapai");
}
