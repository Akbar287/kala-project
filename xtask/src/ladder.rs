//! Tangga tingkat bot (§9, §16): `cargo xtask ladder`.
//!
//! Tiap tingkat melawan tingkat di bawahnya di tiga jenis peta. Setiap peta dimainkan dua kali dengan tempat
//! dan bangsa yang ditukar, jadi yang terhitung hanya tingkatnya.

use crate::assets;
use crate::matches::{self, Setup};
use crate::shell::{self, Result, root};
use kala_data::GameData;
use std::time::Instant;

const MAPS: [&str; 3] = ["continent", "islands", "steppe"];
/// Kemenangan paling sedikit melawan tingkat di bawahnya, dalam persen (§16).
const WANTED: f64 = 70.0;

struct Options {
    /// Peta tiap pasangan di tiap jenis peta. Laganya dua kali lipat karena tempatnya ditukar.
    maps: u64,
    seed: u64,
    /// Yang diadu, dari yang kuat. Kosong berarti semua tingkat dengan tingkat di bawahnya.
    pair: Vec<String>,
}

pub fn run(args: &[&str]) -> Result {
    parse(args)?;
    shell::run(shell::cargo().args(["build", "--quiet", "--release", "--package", "xtask"]))?;
    let binary = root().join("target/release/xtask");
    shell::run(shell::program(&binary.to_string_lossy()).arg("ladder-run").args(args))
}

fn parse(args: &[&str]) -> Result<Options> {
    let mut options = Options { maps: 10, seed: 1, pair: Vec::new() };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or(format!("{flag} butuh nilai"))?;
        match *flag {
            "--maps" => options.maps = value.parse()?,
            "--seed" => options.seed = value.parse()?,
            "--pair" => options.pair = value.split(',').map(String::from).collect(),
            _ => return Err(format!("opsi tidak dikenal: {flag}").into()),
        }
    }
    if !matches!(options.pair.len(), 0 | 2) {
        return Err("--pair berisi dua tingkat, misalnya hard,normal".into());
    }
    Ok(options)
}

/// Yang kuat lebih dulu.
fn pairs(data: &GameData, wanted: &[String]) -> Result<Vec<[usize; 2]>> {
    if let [strong, weak] = wanted {
        return Ok(vec![[matches::level_index(data, strong)?, matches::level_index(data, weak)?]]);
    }
    let offered: Vec<usize> = (0..data.bots.len()).filter(|index| !data.bots[*index].hidden).collect();
    Ok(offered.windows(2).map(|pair| [pair[1], pair[0]]).collect())
}

pub fn measure(args: &[&str]) -> Result {
    let options = parse(args)?;
    let data = assets::game_data()?;
    let kind = |name: &str| matches::kind_index(&data, name);
    let kinds = MAPS.map(kind).into_iter().collect::<Result<Vec<_>>>()?;
    let random = ["random".to_owned(), "random".to_owned()];
    println!("{:>24}   semua   ±   {}   lama tengah", "", MAPS.map(|map| format!("{map:>9}")).join(" "));
    let mut weak = Vec::new();
    for [strong, below] in pairs(&data, &options.pair)? {
        let started = Instant::now();
        let mut setups = Vec::new();
        for (map, kind) in kinds.iter().enumerate() {
            for turn in 0..options.maps * 2 {
                let seed = options.seed + turn / 2;
                let seat = usize::from(turn % 2 == 1);
                let mut levels = [below; kala_data::SEATS];
                levels[seat] = strong;
                let nations = matches::lineup(&data, &random, seed)?;
                setups.push(((map, seat), Setup::duel(seed, *kind, nations, levels)));
            }
        }
        let results = matches::results(&data, &setups.iter().map(|(_, setup)| *setup).collect::<Vec<_>>());
        let mut wins = [0_u32; MAPS.len()];
        for (((map, seat), _), (winner, _)) in setups.iter().zip(&results) {
            wins[*map] += u32::from(winner.map(usize::from) == Some(*seat));
        }
        let each = f64::from(options.maps as u32 * 2);
        let total = each * MAPS.len() as f64;
        let share = f64::from(wins.iter().sum::<u32>()) / total;
        let spread = 196.0 * (share * (1.0 - share) / total).sqrt();
        let by_map = wins.map(|wins| format!("{:>8.0}%", 100.0 * f64::from(wins) / each)).join(" ");
        let mut lengths: Vec<f64> = results.iter().map(|(_, minutes)| *minutes).collect();
        lengths.sort_unstable_by(f64::total_cmp);
        let name = format!("{} lawan {}", data.bots[strong].id, data.bots[below].id);
        let seconds = started.elapsed().as_secs_f64();
        println!(
            "{name:>24}  {:>5.1}% {spread:>4.1}   {by_map}   {:.1} menit ({total} laga, {seconds:.0} detik)",
            100.0 * share,
            lengths[lengths.len() / 2]
        );
        if 100.0 * share < WANTED {
            weak.push(format!("{name} {:.1}%", 100.0 * share));
        }
    }
    if weak.is_empty() { Ok(()) } else { Err(format!("di bawah {WANTED}%: {}", weak.join(", ")).into()) }
}
