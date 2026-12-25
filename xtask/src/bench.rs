//! Anggaran §14.1: waktu tick dan ukuran file (`UJI-6`).

use crate::shell::{self, Result, root};
use crate::{assets, wasm};
use kala_data::{Command, PlayerCommand, Scenario, TILE};
use kala_sim::World;
use std::time::Instant;

const SCENARIO: Scenario = Scenario::Crowd { seed: 7, map_size: 256, units: 1600 };
const TICKS: u32 = 1500;

/// Ukuran berkas setelah Brotli: nama, pola di `dist/assets/`, target KB, batas gagal KB.
const SIZES: [(&str, &str, u32, u32); 3] = [
    ("Wasm klien", "^kala_client.*[.]wasm$", 1536, 2560),
    ("Wasm worker", "^kala_worker.*[.]wasm$", 512, 1024),
    ("HUD (JS dan CSS)", "[.](js|css)$", 200, 350),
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
    print!("  native  {native}");
    let data = root().join("web/src/generated/pkg/core.bin");
    let mut node = shell::program("node");
    node.arg("web/scripts/bench.mjs").arg(worker).arg(data);
    print!("  Wasm    {}", shell::capture(node.args(["7", "256", "1600", &TICKS.to_string()]))?);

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
    let average: f64 = report.split_whitespace().nth(1).ok_or("laporan tick kosong")?.parse()?;
    if average <= 8.0 { Ok(()) } else { Err(format!("tick rata-rata {average} ms melewati 8 ms").into()) }
}

/// Mengukur di proses rilis dan mencetak satu baris: rata-rata, persentil 99, terburuk.
pub fn native_tick() -> Result {
    let mut world = World::new(&assets::game_data()?, &SCENARIO);
    let units = world.ids();
    let mut snapshot = Vec::new();
    let mut times = Vec::with_capacity(TICKS as usize);
    let targets = [(220, 40), (30, 210), (200, 220), (40, 30), (128, 128)];
    for tick in 0..TICKS {
        if tick % 300 == 0 {
            let (x, y) = targets[(tick / 300) as usize % targets.len()];
            let command =
                Command::Move { units: units.clone(), x: x * TILE, y: y * TILE, attack: false, queued: false };
            world.queue(PlayerCommand { tick: tick + 1, player: 0, seq: tick, command });
        }
        let start = Instant::now();
        world.step();
        world.write_snapshot(None, &mut snapshot);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let average = times.iter().sum::<f64>() / times.len() as f64;
    times.sort_by(f64::total_cmp);
    let percentile = times[times.len() * 99 / 100];
    let worst = times[times.len() - 1];
    println!("rata-rata {average:.2} ms, persentil 99 {percentile:.2} ms, terburuk {worst:.2} ms");
    Ok(())
}
