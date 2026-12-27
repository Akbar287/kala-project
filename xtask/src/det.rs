//! Uji determinisme `UJI-2`: replay emas di native dan Wasm harus menghasilkan hash yang sama.

use crate::shell::{self, Result, root};
use crate::{assets, matches, wasm};
use kala_data::{Code, Command, EntityId, GameData, Lineup, PlayerCommand, Replay, Scenario, TILE};
use kala_sim::{World, run_replay};

const FULL: [u8; 2] = [1, GameData::AGES];

pub fn run() -> Result {
    let data = assets::game_data()?;
    let replays = assets::golden_replays()?;
    if replays.is_empty() {
        return Err("tests/replays/ kosong, jadi tidak ada yang dibandingkan".into());
    }
    assets::write_generated()?;
    println!("Determinisme, {} replay emas:", replays.len());
    shell::together(vec![
        ("native", Box::new(|| native(&data, &replays))),
        ("Wasm (Node)", Box::new(|| in_wasm(&replays))),
    ])
}

/// Hanya sisi native, untuk cepat melihat replay mana yang berubah selagi mengerjakan simulasi.
pub fn run_native() -> Result {
    println!("{}", native(&assets::game_data()?, &assets::golden_replays()?)?);
    Ok(())
}

fn native(data: &GameData, replays: &[Replay]) -> Result<String> {
    // Satu thread per replay. Tiap simulasi berdiri sendiri, jadi hasilnya tidak berubah.
    let results: Vec<_> = std::thread::scope(|scope| {
        let running: Vec<_> = replays.iter().map(|replay| scope.spawn(|| run_replay(data, replay))).collect();
        running.into_iter().map(|run| run.join().expect("simulasi tidak boleh panic")).collect()
    });
    let mut summary = String::new();
    // Semua yang berbeda disebut sekaligus, supaya jelas laga mana yang terkena sebuah perubahan.
    let changed = replays.iter().zip(&results).filter_map(|(replay, result)| {
        replay.first_difference(result).map(|tick| format!("{}: hash berbeda mulai tick {tick}", replay.name))
    });
    let changed: Vec<String> = changed.collect();
    if !changed.is_empty() {
        return Err(changed.join("\n").into());
    }
    for (replay, result) in replays.iter().zip(&results) {
        let last = result.last().ok_or("replay tanpa hasil")?;
        summary += &format!("\n           {} tick {} {:016x}", replay.name, last.tick, last.hash);
    }
    Ok(summary)
}

fn in_wasm(replays: &[Replay]) -> Result<String> {
    let module = wasm::build_worker_for_node()?;
    let pkg = root().join("web/src/generated/pkg");
    let files = replays.iter().map(|replay| pkg.join("replays").join(format!("{}.bin", replay.name)));
    let mut node = shell::program("node");
    node.arg("web/scripts/det.mjs").arg(module).arg(pkg.join("whole.bin")).args(files);
    shell::capture(&mut node)
}

/// Mencatat ulang replay emas yang disebut, atau semuanya (`UJI-10`). Alasannya wajib ditulis di pesan commit.
pub fn record(names: &[&str]) -> Result {
    let data = assets::game_data()?;
    let known = scenarios(&data)?;
    if let Some(unknown) = names.iter().find(|name| !known.iter().any(|replay| replay.name == **name)) {
        return Err(format!("replay {unknown:?} tidak ada").into());
    }
    for mut replay in known.into_iter().filter(|replay| names.is_empty() || names.contains(&replay.name.as_str())) {
        replay.checkpoints = run_replay(&data, &replay);
        let path = format!("tests/replays/{}.ron", replay.name);
        shell::write(&path, to_ron(&replay)?.as_bytes())?;
        println!("{path}: {} hash", replay.checkpoints.len());
    }
    Ok(())
}

/// Replay emas. Yang baru ditambah di sini, lalu dicatat dengan `det --record`.
fn scenarios(data: &GameData) -> Result<Vec<Replay>> {
    let replay = |name: &str, scenario, ticks, commands| Replay {
        name: name.into(),
        scenario,
        ticks,
        commands,
        checkpoints: Vec::new(),
    };
    let order = |tick, player, seq, units: &[EntityId], x: i32, y: i32| PlayerCommand {
        tick,
        player,
        seq,
        command: Command::Move {
            units: units.to_vec(),
            x: x * TILE + 100,
            y: y * TILE + 900,
            attack: false,
            queued: false,
        },
    };
    let ids = |scenario: &Scenario| World::new(data, scenario).ids();

    let small = Scenario::Crowd { seed: 4, map_size: 64, units: 100 };
    let units = ids(&small);
    let small_orders = vec![
        order(3, 0, 0, &units, 55, 8),
        order(80, 0, 1, &units[..50], 6, 55),
        order(80, 0, 2, &units[30..70], 32, 60),
        order(300, 0, 3, &units, 32, 32),
    ];

    let thousand = Scenario::Crowd { seed: 2026, map_size: 256, units: 1000 };
    let units = ids(&thousand);
    let thousand_orders = vec![
        order(5, 0, 0, &units, 210, 60),
        order(400, 0, 1, &units[..500], 40, 200),
        order(420, 0, 2, &units[500..], 128, 20),
        order(900, 0, 3, &units, 128, 128),
    ];

    let hostile = Scenario::Crowd { seed: 99, map_size: 96, units: 60 };
    let units = ids(&hostile);
    let unknown = [EntityId(5000), EntityId::new(3, 7), EntityId(u32::MAX), units[4]];
    let hostile_orders = vec![
        order(10, 0, 5, &units, 80, 80),
        order(10, 1, 0, &units, 5, 5),
        order(10, 0, 4, &units, 5, 5),
        order(0, 0, 0, &units, 5, 5),
        order(60, 0, 6, &unknown, 10, 90),
        order(61, 0, 7, &units, -1, 4),
        order(62, 0, 8, &units, 96, 4),
        order(63, 255, 9, &[], 4, 4),
    ];

    // Laga bot memuat ekonomi, bangunan, riset, kabut, dan pertempuran sekaligus. Perintah botnya ikut
    // direkam, jadi replay ini tetap sah walaupun botnya kelak berubah.
    let duel = Scenario::Match {
        seed: 1,
        size: 0,
        kind: 0,
        players: 2,
        ages: FULL,
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let four = Scenario::Match {
        seed: 2,
        size: 1,
        kind: 0,
        players: 4,
        ages: FULL,
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let late = Scenario::Match {
        seed: 3,
        size: 0,
        kind: 0,
        players: 2,
        ages: [7, GameData::AGES],
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let kind = |id: &str| data.map_kinds.iter().position(|kind| kind.id == id).expect("jenis peta ada") as u8;
    let sea = Scenario::Match {
        seed: 5,
        size: 0,
        kind: kind("islands"),
        players: 2,
        ages: FULL,
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    // Dipilih karena kedua pemainnya sampai zaman 10.
    let whole = Scenario::Match {
        seed: 2010,
        size: 0,
        kind: kind("great-river"),
        players: 2,
        ages: FULL,
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    // Dipilih karena memuat kota yang berpindah, kemampuan tokoh, landmark, dan unit khas kedua bangsa.
    let code = |code: &str| Code::new(code).expect("kode bangsa sah");
    let nations = Lineup::new(&[code("IDN"), code("MNG")]);
    let national = Scenario::Match {
        seed: 3021,
        size: 0,
        kind: 0,
        players: 2,
        ages: FULL,
        nations,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    // Delapan bangsa acuan sekaligus, sejak zaman tokoh dan unit khas mulai banyak.
    let eight = Lineup::new(&["IDN", "MNG", "JPN", "EGY", "ITA", "MEX", "MLI", "USA"].map(code));
    let crowded = Scenario::Match {
        seed: 8,
        size: 2,
        kind: 0,
        players: 8,
        ages: [4, GameData::AGES],
        nations: eight,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    // Zaman AI dengan satu pemain ceroboh. Seed-nya dipilih karena memuat semua peristiwa §6 dan proyek yang gagal.
    let wired = Lineup::new(&["JPN", "USA", "IDN", "MLI"].map(code));
    let ai_age = Scenario::Match {
        seed: 4078,
        size: 1,
        kind: 0,
        players: 4,
        ages: [9, GameData::AGES],
        nations: wired,
        crisis: true,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    // Empat tingkat sekaligus, masing-masing dengan tambahan pemasukannya sendiri (§9).
    let levels = ["relaxed", "normal", "hard", "hardest"];
    let mut income = Scenario::EVEN;
    for (seat, level) in levels.iter().enumerate() {
        income[seat] = data.bot(level).income;
    }
    let mixed = Scenario::Match {
        seed: 5120,
        size: 1,
        kind: kind("delta"),
        players: 4,
        ages: FULL,
        nations: Lineup::new(&["MNG", "EGY", "ITA", "IDN"].map(code)),
        crisis: true,
        income,
        teams: Scenario::FREE,
    };
    let battle = Scenario::Battle { seed: 5, map_size: 128, units: 150, players: 4 };
    let combined = Scenario::Combined { seed: 5, map_size: 128, units: 150, players: 4 };

    Ok(vec![
        matches::record(data, "m1_bot_match", duel, u32::MAX),
        matches::record(data, "m1_four_bots", four, 6000),
        matches::record(data, "m2_late_ages", late, u32::MAX),
        matches::record(data, "m2_islands", sea, u32::MAX),
        matches::record(data, "m2_ten_ages", whole, u32::MAX),
        matches::record(data, "m3_idn_mng", national, u32::MAX),
        matches::record(data, "m3_eight_nations", crowded, 9000),
        matches::record_reckless(data, "m4_ai_age", ai_age),
        matches::record_levels(data, "m5_mixed_levels", mixed, &levels, u32::MAX),
        matches::record_lesson(data, "m5_combat_lesson", "combat")?,
        replay("m1_battle", battle, 1200, Vec::new()),
        replay("m2_combined", combined, 1200, Vec::new()),
        replay("m0_small_groups", small, 700, small_orders),
        replay("m0_thousand_units", thousand, 1500, thousand_orders),
        replay("m0_illegal_commands", hostile, 500, hostile_orders),
    ])
}

/// Satu perintah dan satu hash per baris, supaya perubahan mudah dibaca di Git.
fn to_ron(replay: &Replay) -> Result<String> {
    let mut out = format!(
        "(\n    name: {:?},\n    scenario: {},\n    ticks: {},\n    commands: [\n",
        replay.name,
        ron::to_string(&replay.scenario)?,
        replay.ticks
    );
    for command in &replay.commands {
        out += &format!("        {},\n", ron::to_string(command)?);
    }
    out += "    ],\n    checkpoints: [\n";
    for point in &replay.checkpoints {
        out += &format!("        (tick: {}, hash: 0x{:016x}),\n", point.tick, point.hash);
    }
    out += "    ],\n)\n";
    Ok(out)
}
