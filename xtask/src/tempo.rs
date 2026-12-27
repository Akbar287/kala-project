//! `cargo xtask tempo`: menit masuk tiap zaman oleh bot ekonomi, dibanding §3.1 (`UJI-4`).

use crate::assets;
use crate::matches::TEMPO;
use crate::shell::{self, Result, root};
use kala_bot::Bot;
use kala_data::{BotLevel, GameData, Lineup, Resource, Scenario, TICKS_PER_SECOND};
use kala_sim::{Event, World};

const MINUTE: u32 = 60 * TICKS_PER_SECOND;
const GAMES: u64 = 20;
const PLAYERS: u8 = 2;
/// Bot yang belum sampai zaman terakhir di menit ini dianggap macet.
const LIMIT: u32 = 60 * MINUTE;
/// Selisih terbesar yang diizinkan, dalam persen.
const TOLERANCE: f64 = 15.0;
const LEVEL: &str = "economy";

type Entered = [Option<u32>; TEMPO.len()];

/// Selalu diukur dengan build rilis, karena panjang simulasinya puluhan ribu tick.
pub fn run(args: &[&str]) -> Result {
    shell::run(shell::cargo().args(["build", "--quiet", "--release", "--package", "xtask"]))?;
    let binary = root().join("target/release/xtask");
    shell::run(shell::program(&binary.to_string_lossy()).arg("tempo-run").args(args))
}

pub fn measure(args: &[&str]) -> Result {
    let (games, verbose) = match args {
        [] => (GAMES, false),
        ["--games", count] => (count.parse()?, false),
        ["--verbose"] => (1, true),
        _ => return Err("pakai: cargo xtask tempo [--games N | --verbose]".into()),
    };
    let data = assets::game_data()?;
    let level = data.bots.iter().find(|bot| bot.id == LEVEL).ok_or("bots.ron tidak punya bot ekonomi")?;
    let seeds: Vec<u64> = (1..=games).collect();
    let threads = std::thread::available_parallelism().map_or(2, usize::from).div_ceil(2);
    let results: Vec<Entered> = std::thread::scope(|scope| {
        let work = |chunk: Vec<u64>| {
            let data = &data;
            scope.spawn(move || chunk.into_iter().flat_map(|seed| play(data, level, seed, verbose)).collect::<Vec<_>>())
        };
        let running: Vec<_> =
            (0..threads).map(|index| work(seeds.iter().copied().skip(index).step_by(threads).collect())).collect();
        running.into_iter().flat_map(|run| run.join().expect("simulasi tidak boleh panic")).collect()
    });
    println!("Tempo zaman, {games} seed, {} pemain (UJI-4, batas {TOLERANCE}%):", results.len());
    println!("  zaman  §3.1   tengah   selisih   tercepat   terlama");
    let mut late = Vec::new();
    for (slot, wanted) in TEMPO.into_iter().enumerate() {
        let mut times: Vec<f64> =
            results.iter().map(|entered| f64::from(entered[slot].unwrap_or(LIMIT)) / f64::from(MINUTE)).collect();
        times.sort_unstable_by(f64::total_cmp);
        let middle = f64::midpoint(times[(times.len() - 1) / 2], times[times.len() / 2]);
        let gap = (middle / f64::from(wanted) - 1.0) * 100.0;
        println!(
            "  {:>5}  {wanted:>4}  {middle:>7.1}  {gap:>+7.1}%  {:>9.1}  {:>8.1}",
            slot + 2,
            times[0],
            times[times.len() - 1]
        );
        if gap.abs() > TOLERANCE {
            late.push(format!("zaman {} meleset {gap:+.1}%", slot + 2));
        }
    }
    if late.is_empty() { Ok(()) } else { Err(late.join(", ").into()) }
}

fn play(data: &GameData, level: &BotLevel, seed: u64, verbose: bool) -> Vec<Entered> {
    let scenario = Scenario::Match {
        seed,
        size: 0,
        kind: 0,
        players: PLAYERS,
        ages: [1, GameData::AGES],
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let mut world = World::new(data, &scenario);
    let mut bots: Vec<Bot> = (0..PLAYERS).map(|player| Bot::new(level, seed, player)).collect();
    let mut entered = vec![[None; TEMPO.len()]; PLAYERS.into()];
    while world.tick() < LIMIT && entered.iter().any(|ages: &Entered| ages[TEMPO.len() - 1].is_none()) {
        for (player, bot) in bots.iter_mut().enumerate() {
            if let Some(order) = bot.act(&world.view(player as u8)) {
                world.queue(order);
            }
        }
        world.step();
        for event in world.events() {
            if let Event::Advanced { player, age } = event {
                entered[usize::from(*player)][usize::from(*age) - 2] = Some(world.tick());
            }
        }
        if verbose && world.tick().is_multiple_of(MINUTE) {
            let me = world.player(0);
            let list = |values: [i32; Resource::COUNT]| values.map(|value| format!("{value:>6}")).concat();
            println!(
                "  menit {:>2} zaman {:>2} pekerja {:>2} (menganggur {}) pasukan {:?}  stok{}  masuk{}",
                world.tick() / MINUTE,
                me.age(),
                me.workers(),
                world.idle_workers(0).len(),
                me.population(),
                list(me.stock()),
                list(me.income())
            );
        }
    }
    entered
}
