//! Kalibrasi duel `UJI-3`: hasil sepuluh duel dibandingkan dengan §5.3, di zaman 3 dan di setiap era
//! senjata sesudahnya.
//!
//! `--search` hanya mengubah ukuran badan, yang tidak disebut di spesifikasi. `--tune` mencari pengganda
//! matriks satu era. Hasilnya dicetak; berkas data diubah oleh orang, bukan oleh perintah ini.

use crate::assets;
use crate::shell::Result;
use kala_data::{GameData, Matrix, UnitClass};
use kala_sim::{AIR_DUELS, DUEL_AGE, DUELS, Pcg32, SHORE_DUELS, air_duel, duel, shore_duel};
use std::time::{Duration, Instant};

const TOLERANCE: i32 = 10;

/// Zaman yang diperiksa. Zaman 1 dan 2 belum punya semua kelas.
const AGES: std::ops::RangeInclusive<u8> = DUEL_AGE..=GameData::AGES;

pub fn run() -> Result {
    let data = assets::game_data()?;
    let results: Vec<[i32; DUELS.len()]> = std::thread::scope(|scope| {
        let runs: Vec<_> = AGES
            .map(|age| {
                let data = &data;
                scope.spawn(move || all_duels(data, age))
            })
            .collect();
        runs.into_iter().map(|run| run.join().expect("duel tidak boleh panic")).collect()
    });
    println!("Sisa pasukan pertama dikurangi pasukan kedua, dalam persen. Kolomnya zaman 3 sampai 10.");
    let mut worst = 0;
    for (index, (a, b, want)) in DUELS.iter().enumerate() {
        let row: Vec<i32> = results.iter().map(|results| results[index]).collect();
        worst = row.iter().map(|got| (want - got).abs()).fold(worst, i32::max);
        let shown: Vec<String> = row.iter().map(|got| format!("{got:>4}")).collect();
        println!("  {a:?} lawan {b:?}: §5.3 meminta {want:>4}, hasilnya {}", shown.join(" "));
    }
    println!("Selisih terbesar {worst} poin, batasnya {TOLERANCE}.");
    println!("Kapal lawan pasukan pantai berbiaya sama [awal]:");
    let mut out_of_range = false;
    for (class, low, high) in SHORE_DUELS {
        let row: Vec<i32> = AGES.map(|age| shore_duel(&data, age, class)).collect();
        out_of_range |= row.iter().any(|got| !(low..=high).contains(got));
        let shown: Vec<String> = row.iter().map(|got| format!("{got:>4}")).collect();
        println!("  Nav lawan {class:?}: diminta {low:>4} sampai {high:>4}, hasilnya {}", shown.join(" "));
    }
    println!("Pesawat lawan pasukan berbiaya sama [awal], sejak zaman 8 sampai 10:");
    for (class, first, low, high) in AIR_DUELS {
        let row: Vec<i32> = (first..=GameData::AGES).map(|age| air_duel(&data, age, class)).collect();
        out_of_range |= row.iter().any(|got| !(low..=high).contains(got));
        let shown: Vec<String> = row.iter().map(|got| format!("{got:>4}")).collect();
        println!("  Air lawan {class:?}: diminta {low:>4} sampai {high:>4}, hasilnya {:>14}", shown.join(" "));
    }
    if worst > TOLERANCE || out_of_range { Err("duel belum sesuai".into()) } else { Ok(()) }
}

fn all_duels(data: &GameData, age: u8) -> [i32; DUELS.len()] {
    DUELS.map(|(a, b, _)| duel(data, age, a, b))
}

/// Mencari pengganda untuk satu era, misalnya `8-10`. Tiap duel hanya bergantung pada dua angka di
/// matriks, jadi sepuluh duel dicari sendiri-sendiri: yang satu dinaikkan sebesar yang lain diturunkan.
pub fn tune(era: &str) -> Result {
    let (first, last) = era.split_once('-').unwrap_or((era, era));
    let era: Vec<u8> = (first.parse()?..=last.parse()?).collect();
    let data = assets::game_data()?;
    let found: Vec<_> = std::thread::scope(|scope| {
        let (data, era) = (&data, &era);
        let runs = DUELS.map(|(a, b, want)| scope.spawn(move || tune_pair(data, era, (a, b), want)));
        runs.into_iter().map(|run| run.join().expect("duel tidak boleh panic")).collect()
    });
    let mut tuned = data;
    for ((a, b, want), (ours, theirs, results)) in DUELS.into_iter().zip(found) {
        println!("  {a:?} lawan {b:?}: {ours} dan {theirs}, hasil {results:?}, diminta {want}");
        tuned = with_pair(&tuned, era[0], (a, b, ours), (b, a, theirs));
    }
    let shore: Vec<_> = std::thread::scope(|scope| {
        let (data, era) = (&tuned, &era);
        let runs = SHORE_DUELS.map(|(class, low, high)| scope.spawn(move || tune_shore(data, era, class, low, high)));
        runs.into_iter().map(|run| run.join().expect("duel tidak boleh panic")).collect()
    });
    for ((class, ..), (ours, theirs, results)) in SHORE_DUELS.into_iter().zip(shore) {
        println!("  Nav lawan {class:?}: {ours} dan {theirs}, hasil {results:?}");
        tuned = with_pair(&tuned, era[0], (UnitClass::Nav, class, ours), (class, UnitClass::Nav, theirs));
    }
    println!("        ({}, [", era[0]);
    for (class, row) in tuned.matrix.eras.last().map(|(_, rows)| rows).into_iter().flatten() {
        println!("            ({class:?}, {}),", format!("{row:?}").replace('[', "(").replace(']', ")"));
    }
    println!("        ]),");
    Ok(())
}

fn tune_pair(data: &GameData, era: &[u8], (a, b): (UnitClass, UnitClass), want: i32) -> (i32, i32, Vec<i32>) {
    let (ours, theirs) = (data.matrix.versus_unit(era[0], a, b), data.matrix.versus_unit(era[0], b, a));
    // Dari 0,4 sampai 2,5 kali, langkahnya 2%.
    let attempt = |up: i32, down: i32| {
        let scaled = |base: i32, step: i32| (f64::from(base) * 1.02_f64.powi(step)).round() as i32;
        let (ours, theirs) = (scaled(ours, up), scaled(theirs, down));
        let tried = with_pair(data, era[0], (a, b, ours), (b, a, theirs));
        (ours, theirs, era.iter().map(|age| duel(&tried, *age, a, b)).collect())
    };
    let steps: Vec<(i32, i32, Vec<i32>)> = (-46..=46).map(|step| attempt(step, -step)).collect();
    let worst = |results: &[i32]| results.iter().map(|got| (got - want).abs()).max().unwrap_or(0);
    let gap = |index: usize| worst(&steps[index].2);
    // Yang tetangganya juga cocok lebih tahan terhadap perubahan kecil.
    let best = (1..steps.len() - 1)
        .min_by_key(|index| (gap(*index) * 3 + gap(index - 1) + gap(index + 1), index.abs_diff(steps.len() / 2)));
    let best = steps[best.unwrap_or(0)].clone();
    if worst(&best.2) <= TOLERANCE {
        return best;
    }
    // Kadang satu arah saja tidak cukup, misalnya karena percikan. Keduanya diubah sendiri-sendiri.
    let grid = (-40..=40_i32).step_by(4).flat_map(|up| (-40..=40_i32).step_by(4).map(move |down| (up, down)));
    let tries = grid.map(|(up, down)| (up.abs().max(down.abs()), attempt(up, down)));
    tries.min_by_key(|(away, tried)| (worst(&tried.2), *away)).map_or(best, |(_, tried)| tried)
}

/// Pengganda antara kapal dan satu kelas darat, sedekat mungkin dengan tengah rentang yang diminta.
fn tune_shore(data: &GameData, era: &[u8], class: UnitClass, low: i32, high: i32) -> (i32, i32, Vec<i32>) {
    let want = (low + high) / 2;
    let grid = (3..=9).flat_map(|ours| (2..=20).map(move |theirs| (ours * 20, theirs * 15)));
    let tries = grid.map(|(ours, theirs)| {
        let tried = with_pair(data, era[0], (UnitClass::Nav, class, ours), (class, UnitClass::Nav, theirs));
        (ours, theirs, era.iter().map(|age| shore_duel(&tried, *age, class)).collect::<Vec<i32>>())
    });
    // Yang dekat dengan 100 lebih mudah dipahami pemain.
    tries
        .min_by_key(|(ours, theirs, results)| {
            let gap = results.iter().map(|got| (got - want).abs()).max().unwrap_or(0);
            (gap * 4 + (ours - 100).abs() + (theirs - 100).abs() / 2, *ours, *theirs)
        })
        .expect("ada yang dicoba")
}

type Entry = (UnitClass, UnitClass, i32);

/// Matriks yang sama, dengan dua angka diganti untuk unit yang lahir sejak zaman ini.
fn with_pair(data: &GameData, age: u8, first: Entry, second: Entry) -> GameData {
    let mut data = data.clone();
    let rows = Matrix::COLUMNS.map(|class| {
        let mut row = std::array::from_fn(|column| match Matrix::COLUMNS.get(column) {
            Some(target) => data.matrix.versus_unit(age, class, *target),
            None => data.matrix.versus_building(age, class),
        });
        for (attacker, target, value) in [first, second] {
            if let Some(column) =
                Matrix::COLUMNS.iter().position(|other| *other == target).filter(|_| attacker == class)
            {
                row[column] = value;
            }
        }
        (class, row)
    });
    data.matrix.eras.retain(|(from, _)| *from < age);
    data.matrix.eras.push((age, rows.into()));
    data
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
            all_duels(&with_radii(&data, *radii), DUEL_AGE)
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
        let mut score = distance(&all_duels(&with_radii(data, radii), DUEL_AGE));
        let mut idle = 0;
        while idle < 40 && start.elapsed() < limit {
            let mut next = radii;
            for (value, (low, high)) in next.iter_mut().zip(ranges) {
                if rng.below(2) == 0 {
                    *value = (*value + rng.below(9).cast_signed() * 10 - 40).clamp(low, high);
                }
            }
            let candidate = distance(&all_duels(&with_radii(data, next), DUEL_AGE));
            idle += 1;
            if candidate < score {
                (score, radii, idle) = (candidate, next, 0);
            }
        }
        found.push((score, radii));
    }
    found
}
