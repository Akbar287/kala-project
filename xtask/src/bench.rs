//! Anggaran §14.1: waktu tick dan ukuran file (`UJI-6`).

use crate::shell::{self, Result, root};
use crate::{assets, wasm};
use kala_bot::Bot;
use kala_data::{Command, Lineup, PlayerCommand, Scenario, TILE};
use kala_sim::World;
use std::time::Instant;

/// 1.600 unit yang berjalan bersama ke lima tujuan, lalu 1.600 unit dari delapan pemain yang bertempur.
const CROWD: Scenario = Scenario::Crowd { seed: 7, map_size: 256, units: 1600 };
const BATTLE: Scenario = Scenario::Battle { seed: 7, map_size: 256, units: 200, players: 8 };
/// Pertempuran yang sama dengan kapal dan pesawat.
const COMBINED: Scenario = Scenario::Combined { seed: 7, map_size: 256, units: 200, players: 8 };
const TICKS: u32 = 1500;
/// Laga delapan pemain untuk mengukur bot: 20 menit permainan.
const MATCH: Scenario = Scenario::Match {
    seed: 7,
    size: 2,
    kind: 0,
    players: 8,
    ages: [1, 10],
    nations: Lineup::GENERIC,
    crisis: false,
    income: Scenario::EVEN,
    teams: Scenario::FREE,
};
const MATCH_TICKS: u32 = 12_000;
/// Batas rencana M1 untuk semua bot dalam satu tick.
const BOT_LIMIT_MS: f64 = 1.0;

/// Ukuran berkas setelah Brotli: nama, pola di `dist/assets/`, target KB, batas gagal KB. Pola berkurung
/// mengelompokkan berkasnya, dan yang dihitung kelompok terbesar. Teks satu bangsa diunduh bersama paketnya, jadi
/// dihitung di sana dan bukan di HUD.
const SIZES: [(&str, &str, u32, u32); 5] = [
    ("Wasm klien", "^kala_client.*[.]wasm$", 1536, 2560),
    ("Wasm worker", "^kala_worker.*[.]wasm$", 512, 1024),
    ("HUD (JS dan CSS)", "^(?![A-Z]{3}-).*[.](?:js|css)$", 200, 350),
    ("Aset inti (data dan seni)", "^(?:core|art).*[.]bin$", 5120, 8192),
    ("Paket satu bangsa dan kitnya", "^([A-Z]{3})-.*[.](?:bin|js)$ + ^(?!core-|art-)([a-z_]+)-.*[.]bin$", 1024, 1536),
];

pub fn run() -> Result {
    assets::write_generated()?;
    // Waktu tick diukur setelah semua build selesai, supaya kompilasi tidak mengganggu angkanya.
    let binary = "target/release/xtask";
    let worker = std::thread::scope(|scope| -> Result<_> {
        let native = scope
            .spawn(|| shell::capture(shell::cargo().args(["build", "--quiet", "--release", "--package", "xtask"])));
        let worker = wasm::build_worker_for_node()?;
        native.join().expect("build tidak boleh panic")?;
        crate::build()?;
        Ok(worker)
    })?;
    println!("Waktu tick, 1.600 unit, peta 256×256. Target 4 ms, batas gagal 8 ms:");
    let native = shell::capture(shell::program(&root().join(binary).to_string_lossy()).arg("bench-tick"))?;
    print!("{native}");
    let data = root().join("web/src/generated/pkg/core.bin");
    let mut node = shell::program("node");
    node.arg("web/scripts/bench.mjs").arg(worker).arg(data).arg(TICKS.to_string());
    print!("{}", shell::capture(&mut node)?);

    println!("Ukuran setelah Brotli:");
    let mut node = shell::program("node");
    node.arg("web/scripts/size.mjs");
    for (name, pattern, target, limit) in SIZES {
        node.args([name, pattern, &target.to_string(), &limit.to_string()]);
    }
    print!("{}", shell::capture(&mut node)?);
    average_within_limit(&native)
}

/// Batas gagal di CI hanya berlaku untuk rata-rata native.
fn average_within_limit(report: &str) -> Result {
    let averages: Vec<f64> =
        report.lines().filter_map(|line| line.split_once("rata-rata ")?.1.split(' ').next()?.parse().ok()).collect();
    let [crowd, battle, combined, bots] = averages[..] else { return Err("laporan tick tidak lengkap".into()) };
    let slowest = crowd.max(battle).max(combined);
    if slowest > 8.0 {
        return Err(format!("tick rata-rata {slowest:.2} ms melewati 8 ms").into());
    }
    if bots > BOT_LIMIT_MS {
        Err(format!("bot rata-rata {bots:.2} ms melewati {BOT_LIMIT_MS} ms").into())
    } else {
        Ok(())
    }
}

/// Mengukur di proses rilis dan mencetak satu baris per skenario.
pub fn native_tick() -> Result {
    let data = assets::game_data()?;
    let mut snapshot = Vec::new();

    let mut world = World::new(&data, &CROWD);
    let units = world.ids();
    let targets = [(220, 40), (30, 210), (200, 220), (40, 30), (128, 128)];
    let mut times = Vec::new();
    for tick in 0..TICKS {
        if tick % 300 == 0 {
            let (x, y) = targets[(tick / 300) as usize % targets.len()];
            let command =
                Command::Move { units: units.clone(), x: x * TILE, y: y * TILE, attack: false, queued: false };
            world.queue(PlayerCommand { tick: tick + 1, player: 0, seq: tick, command });
        }
        times.push(timed_step(&mut world, &mut snapshot));
    }
    report("bergerak, native", &mut times);

    for (name, scenario) in [("bertempur", &BATTLE), ("darat, laut, udara", &COMBINED)] {
        let mut world = World::new(&data, scenario);
        let mut times: Vec<f64> = (0..TICKS).map(|_| timed_step(&mut world, &mut snapshot)).collect();
        report(&format!("{name}, native (tersisa {})", world.ids().len()), &mut times);
    }

    let mut world = World::new(&data, &MATCH);
    let mut bots: Vec<_> = (1..8).map(|player| (player, Bot::new(data.bot("hardest"), 7, player))).collect();
    let mut times = Vec::new();
    for _ in 0..MATCH_TICKS {
        let start = Instant::now();
        for (player, bot) in &mut bots {
            if let Some(command) = bot.act(&world.view(*player)) {
                world.queue(command);
            }
        }
        times.push(start.elapsed().as_secs_f64() * 1000.0);
        world.step();
    }
    report("tujuh bot Sangat Sulit, 20 menit", &mut times);
    Ok(())
}

fn timed_step(world: &mut World, snapshot: &mut Vec<u8>) -> f64 {
    let start = Instant::now();
    world.step();
    world.write_snapshot(None, snapshot);
    start.elapsed().as_secs_f64() * 1000.0
}

fn report(label: &str, times: &mut [f64]) {
    let average = times.iter().sum::<f64>() / times.len() as f64;
    times.sort_by(f64::total_cmp);
    let percentile = times[times.len() * 99 / 100];
    let worst = times[times.len() - 1];
    println!("  {label:<34} rata-rata {average:.3} ms, persentil 99 {percentile:.2} ms, terburuk {worst:.2} ms");
}
