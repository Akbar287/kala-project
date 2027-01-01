//! Laga bot tanpa layar: `cargo xtask match --games 100`.

use crate::assets;
use crate::shell::{self, Result, root};
use kala_bot::{Bot, Student};
use kala_data::{
    BuildingKind, Checkpoint, Code, Command, GameData, Lineup, PlayerCommand, Replay, SEATS, Scenario, TICKS_PER_SECOND,
};
use kala_sim::{CHECKPOINT_EVERY, Ending, Event, World};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const MINUTE: u32 = 60 * TICKS_PER_SECOND;
/// Pengaman saja. Skor sudah menentukan pemenang di menit 75 (`PETA-9`).
const LIMIT_MINUTES: u32 = 80;

#[derive(Debug, Clone)]
struct Options {
    games: u64,
    players: u8,
    size: u8,
    seed: u64,
    /// Zaman awal dan zaman akhir (`ZMN-5`).
    ages: [u8; 2],
    /// Jenis peta (`PETA-2`) menurut namanya di `maps.ron`.
    kind: String,
    /// Bangsa tiap pemain, menurut kode ISO.
    nations: Vec<String>,
    /// Tingkat bot tiap pemain (§9). Yang terakhir berlaku untuk sisanya.
    levels: Vec<String>,
    verbose: bool,
}

/// Menit masuk tiap zaman menurut §3.1, mulai dari zaman 2.
pub const TEMPO: [i32; 9] = [3, 7, 11, 16, 21, 26, 31, 36, 41];
type AgeTicks = [Option<u32>; TEMPO.len()];

/// Pengaturan satu laga.
#[derive(Debug, Clone, Copy)]
pub struct Setup {
    seed: u64,
    size: u8,
    kind: u8,
    players: u8,
    ages: [u8; 2],
    nations: Lineup,
    levels: Levels,
}

/// Nomor tingkat bot tiap pemain di `bots.ron`.
pub type Levels = [usize; SEATS];

impl Setup {
    /// Dua pemain di peta terkecil, dari zaman pertama sampai terakhir.
    pub const fn duel(seed: u64, kind: u8, nations: Lineup, levels: Levels) -> Self {
        Self { seed, size: 0, kind, players: 2, ages: [1, GameData::AGES], nations, levels }
    }
}

/// Nomor satu tingkat bot menurut namanya.
pub fn level_index(data: &GameData, name: &str) -> Result<usize> {
    let known = || data.bots.iter().map(|level| level.id.as_str()).collect::<Vec<_>>();
    let found = data.bots.iter().position(|level| level.id == name);
    found.ok_or_else(|| format!("tingkat bot {name:?} tidak ada, pilih dari {:?}", known()).into())
}

/// Bot semua pemain, dan tambahan pemasukannya (§9).
fn seat_bots(data: &GameData, levels: &Levels, seed: u64) -> (Vec<Bot>, [u8; SEATS]) {
    let bots = levels.iter().enumerate().map(|(seat, level)| Bot::new(&data.bots[*level], seed, seat as u8));
    (bots.collect(), levels.map(|level| data.bots[level].income))
}

/// Satu laga: pemenang, lamanya, dan kapan tiap pemain masuk tiap zaman.
struct Outcome {
    seed: u64,
    winner: Option<u8>,
    ending: Option<Ending>,
    ticks: u32,
    ages: Vec<AgeTicks>,
    trace: String,
    /// Waktu terlama dan rata-rata semua bot berpikir, dalam milidetik per bot per tick.
    think: f64,
    /// Berapa kali tiap peristiwa Zaman AI dan perlombaan menang terjadi (§6, §8.3).
    future: BTreeMap<&'static str, u32>,
    /// Persen daratan dan Kejayaan tertinggi yang pernah dicapai satu pemain, dan Kejayaan yang dibutuhkan.
    peak: [i32; 2],
    goal: i32,
}

/// Peristiwa yang dihitung di laporan.
fn milestone(event: &Event) -> Option<&'static str> {
    Some(match event {
        Event::Struck { .. } => "serangan siber",
        Event::Warded { .. } => "ditangkal",
        Event::Halted { .. } => "bangunan dihentikan",
        Event::Incident { .. } => "Insiden",
        Event::Launched { .. } => "senjata strategis",
        Event::Invaded { .. } => "rombongan AI Liar",
        Event::Race { way: Ending::Land, on: true, .. } => "hitungan Wilayah dimulai",
        Event::Race { way: Ending::Glory, on: true, .. } => "hitungan Kejayaan dimulai",
        Event::ProjectStarted { .. } => "proyek dimulai",
        Event::ProjectFailed { .. } => "proyek gagal",
        _ => return None,
    })
}

/// `cargo xtask match` selalu mengukur dan bermain dengan build rilis.
pub fn run(args: &[&str]) -> Result {
    parse(args)?;
    shell::run(shell::cargo().args(["build", "--quiet", "--release", "--package", "xtask"]))?;
    let binary = root().join("target/release/xtask");
    shell::run(shell::program(&binary.to_string_lossy()).arg("match-run").args(args))
}

fn parse(args: &[&str]) -> Result<Options> {
    let mut options = Options {
        games: 20,
        players: 2,
        size: 0,
        seed: 1,
        ages: [1, GameData::AGES],
        kind: "continent".into(),
        nations: Vec::new(),
        levels: Vec::new(),
        verbose: false,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        if *flag == "--verbose" {
            options.verbose = true;
            continue;
        }
        let value = rest.next().ok_or(format!("{flag} butuh nilai"))?;
        match *flag {
            "--games" => options.games = value.parse()?,
            "--players" => options.players = value.parse()?,
            "--size" => options.size = value.parse()?,
            "--seed" => options.seed = value.parse()?,
            "--kind" => options.kind = (*value).into(),
            "--levels" => options.levels = value.split(',').map(String::from).collect(),
            "--ages" => {
                let (first, last) = value.split_once('-').ok_or("--ages ditulis seperti 4-8")?;
                options.ages = [first.parse()?, last.parse()?];
            }
            flag if seat(flag).is_some() => {
                let seat = seat(flag).unwrap_or_default();
                options.nations.resize(options.nations.len().max(seat + 1), String::new());
                options.nations[seat] = (*value).into();
            }
            _ => return Err(format!("opsi tidak dikenal: {flag}").into()),
        }
    }
    Ok(options)
}

/// `--p1` sampai `--p8` memilih bangsa pemain itu.
fn seat(flag: &str) -> Option<usize> {
    let number: usize = flag.strip_prefix("--p")?.parse().ok()?;
    (1..=kala_data::SEATS).contains(&number).then(|| number - 1)
}

/// Susunan bangsa satu laga. `random` memilih bangsa lain menurut seed-nya.
pub fn lineup(data: &GameData, wanted: &[String], seed: u64) -> Result<Lineup> {
    let named: Vec<&str> = wanted.iter().map(String::as_str).collect();
    let free: Vec<Code> =
        data.nations.iter().map(|it| it.code).filter(|code| !named.contains(&code.as_str())).collect();
    let pick = |(seat, name): (usize, &String)| -> Result<Code> {
        if name == "random" {
            let turn = (seed as usize).wrapping_mul(7).wrapping_add(seat);
            return free.get(turn % free.len().max(1)).copied().ok_or("tidak ada bangsa lain".into());
        }
        let code = Code::new(name).filter(|code| code.is_generic() || data.nation(*code).is_some());
        code.ok_or_else(|| format!("bangsa {name:?} belum punya data di assets/data/nations/").into())
    };
    let codes = wanted.iter().enumerate().map(pick).collect::<Result<Vec<_>>>()?;
    Ok(Lineup::new(&codes))
}

pub fn play_all(args: &[&str]) -> Result {
    let options = parse(args)?;
    let data = assets::game_data()?;
    let kind = kind_index(&data, &options.kind)?;
    lineup(&data, &options.nations, 0)?;
    let started = Instant::now();
    let Options { size, players, ages, .. } = options;
    let named = if options.levels.is_empty() { &["easy".to_owned()][..] } else { &options.levels };
    let named = named.iter().map(|name| level_index(&data, name)).collect::<Result<Vec<_>>>()?;
    let levels = std::array::from_fn(|seat| named[seat.min(named.len() - 1)]);
    let setup = |index| {
        let seed = options.seed + index;
        let nations = lineup(&data, &options.nations, seed).expect("susunannya sudah diperiksa");
        Setup { seed, size, kind, players, ages, nations, levels }
    };
    let setups: Vec<Setup> = (0..options.games).map(setup).collect();
    let outcomes = play_each(&data, &setups, options.verbose, None);
    report(&outcomes, &options, started.elapsed().as_secs_f64())
}

/// Nomor satu jenis peta (`PETA-2`) menurut namanya di `maps.ron`.
pub fn kind_index(data: &GameData, name: &str) -> Result<u8> {
    let known: Vec<&str> = data.map_kinds.iter().map(|kind| kind.id.as_str()).collect();
    let found = known.iter().position(|kind| *kind == name).map(|kind| kind as u8);
    found.ok_or_else(|| format!("jenis peta {name:?} tidak ada, pilih dari {known:?}").into())
}

/// Pemenang dan lama tiap laga dalam menit, menurut urutan yang diminta.
pub fn results(data: &GameData, setups: &[Setup]) -> Vec<(Option<u8>, f64)> {
    let outcomes = play_each(data, setups, false, None).into_iter();
    outcomes.map(|outcome| (outcome.winner, f64::from(outcome.ticks) / f64::from(MINUTE))).collect()
}

/// Pemenang tiap laga, menurut urutan yang diminta.
pub fn winners(data: &GameData, setups: &[Setup], threads: Option<usize>) -> Vec<Option<u8>> {
    play_each(data, setups, false, threads).into_iter().map(|outcome| outcome.winner).collect()
}

/// Memainkan semua laga, biasanya di separuh inti mesin. Hasilnya menurut urutan `setups`.
fn play_each(data: &GameData, setups: &[Setup], verbose: bool, threads: Option<usize>) -> Vec<Outcome> {
    let next = AtomicUsize::new(0);
    let half = || std::thread::available_parallelism().map_or(2, usize::from).div_ceil(2);
    let threads = threads.unwrap_or_else(half);
    let mut outcomes: Vec<(usize, Outcome)> = std::thread::scope(|scope| {
        let worker = || {
            let mut done = Vec::new();
            loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(setup) = setups.get(index) else { return done };
                done.push((index, play(data, setup, verbose)));
            }
        };
        let running: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        running.into_iter().flat_map(|run| run.join().expect("laga tidak boleh panic")).collect()
    });
    outcomes.sort_by_key(|(index, _)| *index);
    outcomes.into_iter().map(|(_, outcome)| outcome).collect()
}

fn play(data: &GameData, setup: &Setup, verbose: bool) -> Outcome {
    let Setup { seed, size, kind, players, ages, nations, levels } = *setup;
    let (mut bots, income) = seat_bots(data, &levels, seed);
    let scenario =
        Scenario::Match { seed, size, kind, players, ages, nations, crisis: true, income, teams: Scenario::FREE };
    let mut world = World::new(data, &scenario);
    let count = world.player_count();
    bots.truncate(count.into());
    let mut ages = vec![[None; TEMPO.len()]; count.into()];
    let (mut think, mut trace, mut future) = (0.0, String::new(), BTreeMap::new());
    let mut peak = [0; 2];
    while !world.is_over() && world.tick() < LIMIT_MINUTES * MINUTE {
        let start = Instant::now();
        let orders: Vec<_> =
            bots.iter_mut().enumerate().filter_map(|(player, bot)| bot.act(&world.view(player as u8))).collect();
        think += start.elapsed().as_secs_f64() * 1000.0;
        if verbose {
            for order in &orders {
                let text = format!("{:?}", order.command);
                trace += &format!("{:>6} p{} {:.6000}\n", world.tick(), order.player, text);
            }
        }
        orders.into_iter().for_each(|order| world.queue(order));
        world.step();
        for event in world.events() {
            if let Event::Advanced { player, age } = event {
                ages[usize::from(*player)][usize::from(*age) - 2] = Some(world.tick());
            }
            if let Some(what) = milestone(event) {
                *future.entry(what).or_default() += 1;
            }
            if verbose && !matches!(event, Event::Shot { .. } | Event::Ground { .. }) {
                trace += &format!("{:>6} {event:?}\n", world.tick());
            }
        }
        if world.tick().is_multiple_of(TICKS_PER_SECOND) {
            for player in 0..count {
                peak = [peak[0].max(world.land_share(player)), peak[1].max(world.glory(player))];
            }
        }
        if verbose && world.tick().is_multiple_of(MINUTE) {
            for player in 0..count {
                let me = world.player(player);
                trace += &format!(
                    "== menit {} p{player}: zaman {} pekerja {} (menganggur {}) populasi {:?} stok {:?} masuk {:?} komputasi {:?}\n",
                    world.tick() / MINUTE,
                    me.age(),
                    me.workers(),
                    world.idle_workers(player).len(),
                    me.population(),
                    me.stock(),
                    me.income(),
                    me.compute()
                );
                trace += &format!(
                    "   wilayah {}%, kejayaan {} dari {}, kepercayaan {:?}\n",
                    world.land_share(player),
                    world.glory(player),
                    world.glory_goal(),
                    world.trust(player)
                );
                let mut kinds = BTreeMap::<&str, usize>::new();
                for id in world.ids().into_iter().filter(|id| world.owner(*id) == Some(player)) {
                    let kind = world.kind_of(id).expect("unit yang ada punya jenis");
                    *kinds.entry(&world.data().units[usize::from(kind)].id).or_default() += 1;
                }
                let cities = world.building_ids(player, Some(BuildingKind::TownCenter)).len();
                trace += &format!("   {cities} kota, {kinds:?}\n");
            }
        }
    }
    let think = think / f64::from(world.tick().max(1)) / f64::from(count);
    let (winner, ending, ticks, goal) = (world.winner(), world.ending(), world.tick(), world.glory_goal());
    Outcome { seed, winner, ending, ticks, ages, trace, think, future, peak, goal }
}

fn report(outcomes: &[Outcome], options: &Options, seconds: f64) -> Result {
    let minutes = |ticks: u32| f64::from(ticks) / f64::from(MINUTE);
    if options.verbose {
        outcomes.iter().for_each(|outcome| print!("{}", outcome.trace));
    }
    let finished: Vec<&Outcome> = outcomes.iter().filter(|outcome| outcome.winner.is_some()).collect();
    println!("{} laga di {}, {} pemain, {:.0} detik", outcomes.len(), options.kind, options.players, seconds);
    println!("  selesai dengan pemenang: {} dari {}", finished.len(), outcomes.len());
    for ending in Ending::ALL {
        let times = outcomes.iter().filter(|outcome| outcome.ending == Some(ending)).count();
        println!("  {}: {times} laga", ending.id());
    }
    for (way, name) in ["wilayah", "kejayaan"].into_iter().enumerate() {
        let mut peaks: Vec<i32> = outcomes.iter().map(|outcome| outcome.peak[way]).collect();
        peaks.sort_unstable();
        let goal = outcomes.first().map_or(0, |outcome| outcome.goal);
        let unit = if way == 0 { "%".into() } else { format!(" dari {goal}") };
        let (middle, most) = (peaks[peaks.len() / 2], peaks[peaks.len() - 1]);
        println!("  {name} tertinggi tiap laga: tengah {middle}{unit}, terbanyak {most}{unit}");
    }
    for player in 0..options.players {
        let wins = finished.iter().filter(|outcome| outcome.winner == Some(player)).count();
        let nation = options.nations.get(usize::from(player)).map_or("umum", String::as_str);
        let level = options.levels.get(usize::from(player)).or(options.levels.last());
        let level = level.map(|level| format!(", {level}")).unwrap_or_default();
        println!("  pemain {} ({nation}{level}) menang {wins} kali", player + 1);
    }
    let mut lengths: Vec<u32> = finished.iter().map(|outcome| outcome.ticks).collect();
    lengths.sort_unstable();
    if let (Some(first), Some(last)) = (lengths.first(), lengths.last()) {
        let middle = lengths[lengths.len() / 2];
        println!("  lama: {:.1} sampai {:.1} menit, tengah {:.1}", minutes(*first), minutes(*last), minutes(middle));
    }
    for (slot, wanted) in TEMPO.into_iter().enumerate() {
        let mut times: Vec<u32> = outcomes.iter().flat_map(|o| o.ages.iter().filter_map(|ages| ages[slot])).collect();
        times.sort_unstable();
        let total = outcomes.len() * usize::from(options.players);
        match times.get(times.len() / 2) {
            Some(middle) => println!(
                "  zaman {}: dicapai {} dari {total} pemain, tengah menit {:.1} (§3.1: {wanted})",
                slot + 2,
                times.len(),
                minutes(*middle)
            ),
            None => println!("  zaman {}: tidak pernah dicapai", slot + 2),
        }
    }
    let mut future = BTreeMap::<&str, [u32; 2]>::new();
    for (what, times) in outcomes.iter().flat_map(|outcome| &outcome.future) {
        let total = future.entry(what).or_default();
        (total[0], total[1]) = (total[0] + times, total[1] + 1);
    }
    for (what, [times, games]) in future {
        println!("  {what}: {times} kali di {games} laga");
    }
    let think = outcomes.iter().map(|outcome| outcome.think).fold(0.0, f64::max);
    println!("  bot berpikir paling lama {think:.3} ms per tick (target BOT-3: 1 ms)");
    let unfinished: Vec<u64> = outcomes.iter().filter(|o| o.ending.is_none()).map(|o| o.seed).collect();
    if unfinished.is_empty() {
        Ok(())
    } else {
        Err(format!("laga yang belum selesai setelah {LIMIT_MINUTES} menit, seed: {unfinished:?}").into())
    }
}

/// Merekam satu laga bot sebagai replay emas, sampai ada pemenang atau sampai `limit` tick.
pub fn record(data: &GameData, name: &str, scenario: Scenario, limit: u32) -> Replay {
    record_with(data, name, scenario, &["easy"], limit, |_, _| None).0
}

/// Seperti `record`, dengan satu tingkat tiap pemain (§9).
pub fn record_levels(data: &GameData, name: &str, scenario: Scenario, levels: &[&str], limit: u32) -> Replay {
    record_with(data, name, scenario, levels, limit, |_, _| None).0
}

/// Merekam satu pelajaran yang diselesaikan murid buatan, satu tindakan tiap detik (§8.2).
pub fn record_lesson(data: &GameData, name: &str, lesson: &str) -> Result<Replay> {
    let index = data.lessons.iter().position(|known| known.id == lesson).ok_or("pelajarannya tidak ada")?;
    let scenario = Scenario::Lesson { index: index as u8 };
    let mut world = World::new(data, &scenario);
    let mut student = Student::default();
    let mut commands = Vec::new();
    while world.panel(0, &[]).lesson.is_some_and(|lesson| !lesson.finished) {
        if world.tick() > 20 * 60 * TICKS_PER_SECOND {
            return Err(format!("pelajaran {lesson} tidak selesai dalam 20 menit").into());
        }
        if let Some(order) = student.act(&world)? {
            commands.push(order.clone());
            world.queue(order);
        }
        (0..TICKS_PER_SECOND).for_each(|_| world.step());
    }
    let ticks = world.tick().next_multiple_of(CHECKPOINT_EVERY);
    Ok(Replay { name: name.into(), scenario, ticks, commands, checkpoints: Vec::new() })
}

/// Seperti `record`, tetapi pemain pertama ceroboh. Bot sendiri tidak pernah memicu Insiden atau menembak
/// lebih dulu, jadi tanpa ini Jam Krisis dan AI Liar tidak ikut terekam (`ZAI-7`, `ZAI-9`, `TMP-8`).
pub fn record_reckless(data: &GameData, name: &str, scenario: Scenario) -> Replay {
    let (replay, seen) = record_with(data, name, scenario, &["easy"], u32::MAX, reckless);
    println!("{name}: {seen:?}");
    // Kalau aturannya berubah dan laganya direkam ulang, cakupannya tidak boleh menyusut diam-diam.
    let wanted = [
        "Insiden",
        "senjata strategis",
        "rombongan AI Liar",
        "serangan siber",
        "bangunan dihentikan",
        "proyek dimulai",
    ];
    let missing: Vec<_> = wanted.into_iter().filter(|what| !seen.contains_key(what)).collect();
    assert!(missing.is_empty(), "{name} tidak lagi memuat {missing:?}, pilih seed lain di det.rs");
    replay
}

/// Otonomi selalu penuh, dan menembak lawan selama Jam Krisisnya masih di bawah separuh.
fn reckless(world: &World, order: &Command) -> Option<Command> {
    let view = world.view(0);
    let (rules, stock) = (&view.data().ai, view.me().stock());
    let full = Command::Autonomy { level: (rules.autonomy.len() - 1) as u8 };
    if view.trust().is_some_and(|(.., level)| Command::Autonomy { level } != full) && view.may_change_autonomy() {
        return Some(full);
    }
    if view.may_launch() && world.crisis_clock().is_some_and(|clock| clock * 2 < rules.crisis.limit) {
        if stock.into_iter().zip(rules.weapon.cost.amounts()).all(|(have, need)| have >= need) {
            let targets = (1..world.player_count()).flat_map(|rival| world.building_ids(rival, None));
            if let Some((x, y)) = targets.filter_map(|id| world.center_of(id)).find(|at| view.may_aim(*at)) {
                return Some(Command::Launch { x, y });
            }
        } else if matches!(order, Command::Train { .. } | Command::Build { .. } | Command::Research { .. }) {
            // Menabung. Memilih otonomi yang sama tidak mengubah apa pun.
            return Some(full);
        }
    }
    // Botnya sendiri akan menurunkan otonominya lagi.
    matches!(order, Command::Autonomy { .. }).then_some(full)
}

/// `levels` tingkat tiap pemain, dan yang terakhir berlaku untuk sisanya. `instead` boleh mengganti perintah
/// pemain pertama.
fn record_with(
    data: &GameData,
    name: &str,
    scenario: Scenario,
    levels: &[&str],
    limit: u32,
    instead: impl Fn(&World, &Command) -> Option<Command>,
) -> (Replay, BTreeMap<&'static str, u32>) {
    let mut world = World::new(data, &scenario);
    let seed = match scenario {
        Scenario::Match { seed, .. }
        | Scenario::Battle { seed, .. }
        | Scenario::Combined { seed, .. }
        | Scenario::Crowd { seed, .. } => seed,
        Scenario::Lesson { index } => data.lessons[usize::from(index)].seed,
    };
    let level = |player: u8| levels.get(usize::from(player)).or(levels.last()).expect("minimal satu tingkat");
    let mut bots: Vec<Bot> =
        (0..world.player_count()).map(|player| Bot::new(data.bot(level(player)), seed, player)).collect();
    let mut commands: Vec<PlayerCommand> = Vec::new();
    let mut seen = BTreeMap::new();
    while !world.is_over() && world.tick() < limit {
        for (player, bot) in bots.iter_mut().enumerate() {
            if let Some(mut order) = bot.act(&world.view(player as u8)) {
                if player == 0
                    && let Some(other) = instead(&world, &order.command)
                {
                    order.command = other;
                }
                commands.push(order.clone());
                world.queue(order);
            }
        }
        world.step();
        for what in world.events().iter().filter_map(milestone) {
            *seen.entry(what).or_default() += 1;
        }
    }
    let ticks = world.tick().next_multiple_of(CHECKPOINT_EVERY);
    (Replay { name: name.into(), scenario, ticks, commands, checkpoints: Vec::<Checkpoint>::new() }, seen)
}
