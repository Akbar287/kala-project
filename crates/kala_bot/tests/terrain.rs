#![allow(clippy::unwrap_used)]
//! Bot di peta darat selain Benua (`BOT-2`, `PETA-2`).

use kala_bot::Bot;
use kala_data::{BuildingKind, GameData, Lineup, Scenario, TILE};
use kala_sim::{OwnBuilding, Survey, World};

const MINUTE: u32 = 600;

/// Rata-rata kesuburan Ladang di sekitar kota pertama kedua bot, dalam persen. Kota berikutnya bisa saja
/// tidak punya lahan subur sama sekali.
fn farm_yield(id: &str, seed: u64, minutes: u32) -> i32 {
    let data = GameData::shipped();
    let kind = data.map_kinds.iter().position(|kind| kind.id == id).unwrap() as u8;
    let mut world = World::new(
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
    let mut bots: Vec<_> = (0..2).map(|player| Bot::new(data.bot("easy"), seed, player)).collect();
    let homes = [0, 1].map(|player| world.city_center(player).unwrap());
    for _ in 0..minutes * MINUTE {
        let orders: Vec<_> =
            bots.iter_mut().enumerate().filter_map(|(player, bot)| bot.act(&world.view(player as u8))).collect();
        orders.into_iter().for_each(|order| world.queue(order));
        world.step();
    }
    let size = i32::from(data.building(BuildingKind::Farm).unwrap().size);
    let mut yields = Vec::new();
    let mut survey = Survey::default();
    let mut farms = Vec::new();
    for player in 0..2 {
        world.view(player).survey(&mut survey);
        let home = homes[usize::from(player)];
        let near = |site: &&OwnBuilding| (site.center.0 - home.0).abs().max((site.center.1 - home.1).abs()) < 16 * TILE;
        let own = survey.buildings.iter().filter(|site| site.kind == BuildingKind::Farm);
        farms.extend(own.filter(near).map(|site| site.corner));
    }
    for (x, y) in farms {
        let cells = (0..size * size).map(|index| world.map().cell(x + index % size, y + index / size).unwrap());
        yields.extend(cells.map(|cell| data.terrain(world.map().terrain_at(cell)).unwrap().farm));
    }
    assert!(!yields.is_empty(), "{id}: tanpa Ladang");
    yields.iter().sum::<i32>() / yields.len() as i32
}

#[test]
fn bot_2_farms_on_the_fertile_ground() {
    for id in ["desert", "snow"] {
        let yields: Vec<i32> = (1..=3).map(|seed| farm_yield(id, seed, 25)).collect();
        assert!(yields.iter().all(|value| *value >= 97), "{id}: {yields:?}%");
    }
}
