//! Kalibrasi duel `UJI-3`: hasil sepuluh duel dibandingkan dengan §5.3.
//!
//! Pencariannya hanya mengubah ukuran badan, yang tidak disebut di spesifikasi. Hasilnya dicetak;
//! `units.ron` diubah oleh orang, bukan oleh perintah ini.

use crate::assets;
use crate::shell::Result;
use kala_data::{GameData, UnitClass};
use kala_sim::{DUELS, Pcg32, duel};
use std::time::{Duration, Instant};

const TOLERANCE: i32 = 10;

pub fn run() -> Result {
    let results = all_duels(&assets::game_data()?);
    println!("Sisa pasukan pertama dikurangi pasukan kedua, dalam persen:");
    for ((a, b, want), got) in DUELS.iter().zip(results) {
        let verdict = if (want - got).abs() > TOLERANCE { "DI LUAR" } else { "cocok" };
        println!("  {a:?} lawan {b:?}: {got:>4}, §5.3 meminta {want:>4}  {verdict}");
    }
    if distance(&results).0 > TOLERANCE { Err("UJI-3 belum lolos".into()) } else { Ok(()) }
}

fn all_duels(data: &GameData) -> [i32; DUELS.len()] {
    DUELS.map(|(a, b, _)| duel(data, a, b))
}

/// Selisih terbesar, lalu jumlah kuadrat selisih untuk membedakan calon yang setara.
fn distance(results: &[i32; DUELS.len()]) -> (i32, i32) {
    let gaps = DUELS.iter().zip(results).map(|((_, _, want), got)| (want - got).abs());
    (gaps.clone().max().unwrap_or(0), gaps.map(|gap| gap * gap).sum())
}

/// Jari-jari badan INF, ACV, RNG, CAV, SGE, seperseribu petak.
type Radii = [i32; 5];

fn with_radii(data: &GameData, radii: Radii) -> GameData {
    let mut data = data.clone();
    for (class, radius) in UnitClass::LAND.into_iter().zip(radii) {
        data.classes.iter_mut().filter(|stats| stats.class == class).for_each(|stats| stats.radius = radius);
    }
    data
}

pub fn search(seconds: &str) -> Result {
    let limit = Duration::from_secs(seconds.parse()?);
    let data = assets::game_data()?;
    let start = Instant::now();
    let threads = std::thread::available_parallelism()?.get().saturating_sub(1).max(1);
    let mut best: Vec<((i32, i32), Radii)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|seed| {
                let data = &data;
                scope.spawn(move || climb(data, seed as u64, start, limit))
            })
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("pencarian tidak boleh panic")).collect()
    });
    best.sort_unstable();
    best.dedup();
    for (score, radii) in best.iter().take(8) {
        println!(
            "selisih terbesar {:>2}, jumlah kuadrat {:>4}  {radii:?}  {:?}",
            score.0,
            score.1,
            all_duels(&with_radii(&data, *radii))
        );
    }
    Ok(())
}

/// Mendaki dari titik acak, dan mulai lagi kalau tidak ada kemajuan.
fn climb(data: &GameData, seed: u64, start: Instant, limit: Duration) -> Vec<((i32, i32), Radii)> {
    let mut rng = Pcg32::new(seed, 77);
    let mut found = Vec::new();
    let ranges = [(220, 460), (220, 460), (200, 460), (320, 620), (320, 700)];
    while start.elapsed() < limit {
        let mut pick = |(low, high): (i32, i32)| low + rng.below((high - low).cast_unsigned() / 10).cast_signed() * 10;
        let mut radii = ranges.map(&mut pick);
        let mut score = distance(&all_duels(&with_radii(data, radii)));
        let mut idle = 0;
        while idle < 40 && start.elapsed() < limit {
            let mut next = radii;
            for (value, (low, high)) in next.iter_mut().zip(ranges) {
                if rng.below(2) == 0 {
                    *value = (*value + rng.below(9).cast_signed() * 10 - 40).clamp(low, high);
                }
            }
            let candidate = distance(&all_duels(&with_radii(data, next)));
            idle += 1;
            if candidate < score {
                (score, radii, idle) = (candidate, next, 0);
            }
        }
        found.push((score, radii));
    }
    found
}
