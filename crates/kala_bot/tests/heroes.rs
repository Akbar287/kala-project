#![allow(clippy::unwrap_used)]
//! Bot memakai tokoh dan landmark bangsanya (`BOT-4`), dan simpanan laga berbangsa berlanjut persis sama
//! (`TEK-17`).

use kala_bot::{Bot, Table};
use kala_data::{
    BuildingKind, Code, Command, Cost, EntityId, GameData, Lineup, PlayerCommand, Role, Scenario, Sources, TILE,
    fingerprint, sort_by_key,
};
use kala_sim::{Survey, World};

const NATION: &str = r#"(
    code: "ZZZ", kit: "oceania", level: C, styles: [Maritime],
    bonuses: [(effect: Gather(resource: Food, percent: 10))],
    units: [(id: "zzz_guard", class: Inf, ages: (4, 5), rig: "human", parts: [], status: Draft, sources: [])],
    heroes: [
        (id: "zzz_leader", role: Commander, age: 4, died: Some(1364), status: Draft, sources: []),
        (id: "zzz_finder", role: Explorer, age: 4, died: Some(1364), status: Draft, sources: []),
        (id: "zzz_reader", role: Scholar, age: 5, died: Some(1364), status: Draft, sources: []),
        (id: "zzz_envoy", role: Diplomat, age: 5, died: Some(1364), status: Draft, sources: []),
    ],
    landmark: (id: "zzz_hall", age: 4, recipe: "hall", status: Draft, sources: []),
    goods: [(id: "zzz_shell", category: Military, age: 2, status: Draft, sources: [])],
    shared_heritage: None,
)"#;

struct Game {
    saved: Table,
    data: GameData,
    seq: u32,
}

fn start(seed: u64, ages: [u8; 2], bots: &[u8]) -> Game {
    let data = Sources::shipped().with_nation("ZZZ", NATION).build().unwrap();
    let data = GameData { max_age: GameData::AGES, ..data };
    let own = Code::new("ZZZ").unwrap();
    let nations = Lineup::new(&[own, own]);
    let world = World::new(
        &data,
        &Scenario::Match {
            seed,
            size: 0,
            kind: 0,
            players: 2,
            ages,
            nations,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = bots.iter().map(|player| (*player, Bot::new(data.bot("easy"), seed, *player))).collect();
    Game { saved: Table::of(world, bots), data, seq: 9000 }
}

impl Game {
    fn order(&mut self, player: u8, command: Command) {
        self.seq += 1;
        let tick = self.saved.world.tick() + 1;
        self.saved.world.queue(PlayerCommand { tick, player, seq: self.seq, command });
    }

    fn hero(&mut self, id: &str, player: u8, away: (i32, i32)) -> EntityId {
        let (x, y) = self.saved.world.city_center(player).unwrap();
        self.near(id, player, (x + away.0 * TILE, y + away.1 * TILE))
    }

    /// Unit baru di petak kosong yang paling dekat dari titik ini.
    fn near(&mut self, id: &str, player: u8, (x, y): (i32, i32)) -> EntityId {
        let kind = self.saved.world.data().unit_index(id).unwrap();
        let mut spots: Vec<(i32, i32)> = (0..49).map(|index| (index % 7 - 3, index / 7 - 3)).collect();
        sort_by_key(&mut spots, |(dx, dy)| dx * dx + dy * dy);
        let world = &mut self.saved.world;
        spots.into_iter().find_map(|(dx, dy)| world.spawn(kind, player, x + dx * TILE, y + dy * TILE)).unwrap()
    }
}

/// Menjalankan laga dan mencatat hash tiap tick beserta semua perintah bot.
fn run(saved: &mut Table, ticks: u32) -> Vec<(u64, String)> {
    let step = |_| {
        let mut orders = String::new();
        for (player, bot) in &mut saved.bots {
            if let Some(order) = bot.act(&saved.world.view(*player)) {
                orders += &format!("{order:?} ");
                saved.world.queue(order);
            }
        }
        saved.world.step();
        (saved.world.state_hash(), orders)
    };
    (0..ticks).map(step).collect()
}

#[test]
fn tek_17_heroes_waiting_to_return_and_truces_survive_a_save() {
    let mut table = start(5, [5, 10], &[0, 1]);
    run(&mut table.saved, 100);
    let leader = table.hero("zzz_leader", 0, (0, 6));
    let finder = table.hero("zzz_finder", 0, (2, 6));
    let envoy = table.hero("zzz_envoy", 1, (0, 6));
    let rival = table.saved.world.city_center(1).unwrap();
    table.saved.world.shoot(leader, 100_000, 4);
    table.order(0, Command::Cast { unit: finder, x: rival.0, y: rival.1 });
    table.order(1, Command::Cast { unit: envoy, x: -1, y: -1 });
    run(&mut table.saved, 5);
    assert!(table.saved.world.ability_wait(finder).unwrap() > 0 && table.saved.world.ability_wait(envoy).unwrap() > 0);
    assert_eq!(table.saved.world.position(leader), None);
    let content = fingerprint(&table.data.encode());
    let mut loaded = Table::read(&table.data, content, 0, &table.saved.write(content, 0, 0)).unwrap();
    assert_eq!(loaded.world.state_hash(), table.saved.world.state_hash());
    let (ours, theirs) = (run(&mut table.saved, 1500), run(&mut loaded, 1500));
    assert_eq!(ours.iter().zip(&theirs).position(|(a, b)| a != b), None, "berpisah setelah dimuat");
    let mut survey = Survey::default();
    loaded.world.view(0).survey(&mut survey);
    assert!(survey.units.iter().any(|unit| unit.role == Some(Role::Commander)), "komandan kembali setelah dimuat");
}

#[test]
fn bot_4_calls_heroes_and_raises_the_landmark() {
    let mut table = start(5, [4, 10], &[0]);
    let gift = Cost { food: 4000, wood: 3000, mineral: 3000, wealth: 6000, knowledge: 2000, energy: 0 };
    table.saved.world.grant(0, &gift);
    let log = run(&mut table.saved, 9 * 600);
    let landmark = log.iter().any(|(_, orders)| orders.contains("kind: Landmark"));
    assert!(landmark, "landmark tidak pernah dibangun");
    let mut survey = Survey::default();
    table.saved.world.view(0).survey(&mut survey);
    assert!(survey.buildings.iter().any(|site| site.kind == BuildingKind::Landmark && site.done));
    let heroes = survey.units.iter().filter(|unit| unit.role.is_some()).count();
    assert!((1..=2).contains(&heroes), "{heroes} tokoh");
}

#[test]
fn bot_4_uses_the_abilities_when_they_help() {
    let mut table = start(5, [5, 10], &[0]);
    let finder = table.hero("zzz_finder", 0, (0, 6));
    let log = run(&mut table.saved, 100);
    let casts = |log: &[(u64, String)]| log.iter().filter(|(_, orders)| orders.contains("Cast")).count();
    assert_eq!(casts(&log), 1, "penjelajah membuka tempat yang belum dikenal sekali, lalu menunggu jedanya");
    assert!(table.saved.world.ability_wait(finder).unwrap() > 0);
    // Komandan tanpa lawan di dekatnya menyimpan seruannya.
    let mut calm = start(5, [5, 10], &[0]);
    calm.hero("zzz_leader", 0, (0, 6));
    let (x, y) = calm.saved.world.city_center(0).unwrap();
    for index in 0..8 {
        calm.near("zzz_guard", 0, (x + (index - 4) * TILE, y + 7 * TILE));
    }
    assert_eq!(casts(&run(&mut calm.saved, 100)), 0);
    for index in 0..4 {
        calm.near("zzz_guard", 1, (x + (index - 2) * TILE, y + 12 * TILE));
    }
    assert_eq!(casts(&run(&mut calm.saved, 100)), 1, "lawan datang");
}
