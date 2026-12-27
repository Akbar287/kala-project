//! Keseimbangan antarbangsa (`UJI-8`, `BGS-20`): `cargo xtask balance`.
//!
//! Tiap pasangan bangsa bertemu di tiga jenis peta, dan setiap peta dimainkan dua kali dengan tempat awal
//! yang ditukar, jadi keuntungan tempat tidak ikut terhitung.

use crate::assets;
use crate::matches::{self, Setup};
use crate::shell::{self, Result, root};
use kala_data::{Code, GameData, Lineup, SEATS};
use std::time::Instant;

const MAPS: [&str; 3] = ["continent", "islands", "steppe"];
/// `BGS-20`, dalam persen.
const WANTED: std::ops::RangeInclusive<f64> = 45.0..=55.0;

/// Hasil satu pasangan di satu jenis peta.
struct Duel {
    pair: [Code; 2],
    map: usize,
    /// Kemenangan bangsa pertama dan kedua.
    wins: [u32; 2],
}

struct Options {
    /// Peta tiap pasangan di tiap jenis peta. Laganya dua kali lipat karena tempatnya ditukar.
    maps: u64,
    seed: u64,
    /// Kosong berarti semua bangsa. Kalau diisi, hanya laga yang melibatkan salah satunya.
    nations: Vec<String>,
    /// Hanya laga antara bangsa-bangsa ini, misalnya tanpa bangsa tingkat C.
    among: Vec<String>,
    /// Tingkat kedua bot. Sulit, karena ia memakai kekuatan bangsanya lebih lengkap.
    level: String,
}

pub fn run(args: &[&str]) -> Result {
    parse(args)?;
    shell::run(shell::cargo().args(["build", "--quiet", "--release", "--package", "xtask"]))?;
    let binary = root().join("target/release/xtask");
    shell::run(shell::program(&binary.to_string_lossy()).arg("balance-run").args(args))
}

fn parse(args: &[&str]) -> Result<Options> {
    let mut options = Options { maps: 15, seed: 1, nations: Vec::new(), among: Vec::new(), level: "hard".into() };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let value = rest.next().ok_or(format!("{flag} butuh nilai"))?;
        match *flag {
            "--maps" => options.maps = value.parse()?,
            "--seed" => options.seed = value.parse()?,
            "--level" => options.level = (*value).into(),
            "--nations" => options.nations = value.split(',').map(String::from).collect(),
            "--among" => options.among = value.split(',').map(String::from).collect(),
            _ => return Err(format!("opsi tidak dikenal: {flag}").into()),
        }
    }
    Ok(options)
}

pub fn measure(args: &[&str]) -> Result {
    let options = parse(args)?;
    let data = assets::game_data()?;
    let codes: Vec<Code> = data.nations.iter().map(|nation| nation.code).collect();
    if let Some(unknown) =
        options.nations.iter().chain(&options.among).find(|name| !codes.iter().any(|code| code.as_str() == **name))
    {
        return Err(format!("bangsa {unknown:?} belum punya data").into());
    }
    let listed = |names: &[String], code: &Code| names.iter().any(|name| name == code.as_str());
    let codes: Vec<Code> =
        codes.into_iter().filter(|code| options.among.is_empty() || listed(&options.among, code)).collect();
    let asked = |code: &Code| options.nations.is_empty() || listed(&options.nations, code);
    let pairs: Vec<[Code; 2]> = (0..codes.len())
        .flat_map(|first| (first + 1..codes.len()).map(move |second| (first, second)))
        .map(|(first, second)| [codes[first], codes[second]])
        .filter(|pair| pair.iter().any(asked))
        .collect();
    let started = Instant::now();
    let duels = play(&data, &pairs, &options)?;
    let games = duels.iter().map(|duel| duel.wins[0] + duel.wins[1]).sum::<u32>();
    let seconds = started.elapsed().as_secs_f64();
    println!("{games} laga bot {:?}, {seconds:.0} detik. Persen menang tiap bangsa:", options.level);
    report(&codes.into_iter().filter(asked).collect::<Vec<_>>(), &duels)
}

fn play(data: &GameData, pairs: &[[Code; 2]], options: &Options) -> Result<Vec<Duel>> {
    let kinds = MAPS.map(|name| matches::kind_index(data, name)).into_iter().collect::<Result<Vec<_>>>()?;
    let levels = [matches::level_index(data, &options.level)?; SEATS];
    let mut setups = Vec::new();
    for (index, pair) in pairs.iter().enumerate() {
        for (map, kind) in kinds.iter().enumerate() {
            for turn in 0..options.maps * 2 {
                let [first, second] = if turn % 2 == 0 { *pair } else { [pair[1], pair[0]] };
                let seed = options.seed + turn / 2;
                let nations = Lineup::new(&[first, second]);
                setups.push(((index, map, turn % 2 == 1), Setup::duel(seed, *kind, nations, levels)));
            }
        }
    }
    let mut duels: Vec<Duel> =
        pairs.iter().flat_map(|pair| (0..MAPS.len()).map(|map| Duel { pair: *pair, map, wins: [0; 2] })).collect();
    let winners = matches::winners(data, &setups.iter().map(|(_, setup)| *setup).collect::<Vec<_>>());
    for (((pair, map, swapped), _), winner) in setups.iter().zip(winners) {
        let Some(winner) = winner else { continue };
        duels[pair * MAPS.len() + map].wins[usize::from((winner == 1) != *swapped)] += 1;
    }
    Ok(duels)
}

/// Kemenangan dan jumlah laga satu bangsa di laga yang cocok.
fn tally(duels: &[Duel], code: Code, fits: impl Fn(&Duel) -> bool) -> (u32, u32) {
    let of = |duel: &Duel| {
        duel.pair.iter().position(|it| *it == code).map(|side| (duel.wins[side], duel.wins[0] + duel.wins[1]))
    };
    duels.iter().filter(|duel| fits(duel)).filter_map(of).fold((0, 0), |sum, it| (sum.0 + it.0, sum.1 + it.1))
}

fn percent((wins, games): (u32, u32)) -> f64 {
    100.0 * f64::from(wins) / f64::from(games.max(1))
}

fn report(codes: &[Code], duels: &[Duel]) -> Result {
    let foes: Vec<Code> = duels.iter().flat_map(|duel| duel.pair).fold(Vec::new(), |mut found, code| {
        if !found.contains(&code) {
            found.push(code);
        }
        found
    });
    println!(
        "       semua   ±   {}   lawan {}",
        MAPS.map(|map| format!("{map:>9}")).join(" "),
        foes.iter().map(|code| format!("{code:>4}")).collect::<String>()
    );
    let mut outside = Vec::new();
    for code in codes.iter().copied() {
        let whole = tally(duels, code, |_| true);
        let share = percent(whole);
        // Kira-kira 95% yakin kalau tiap laga berdiri sendiri.
        let error = 196.0 * (share / 100.0 * (1.0 - share / 100.0) / f64::from(whole.1.max(1))).sqrt();
        let maps = (0..MAPS.len()).map(|map| format!("{:>8.0}%", percent(tally(duels, code, |duel| duel.map == map))));
        let faced = foes.iter().map(|foe| {
            let met = tally(duels, code, |duel| *foe != code && duel.pair.contains(foe));
            if met.1 == 0 { "   -".into() } else { format!("{:>4.0}", percent(met)) }
        });
        let mark = if WANTED.contains(&share) { ' ' } else { '*' };
        println!(
            "  {code}{mark} {share:5.1}% {error:4.1}  {}         {}",
            maps.collect::<Vec<_>>().join(" "),
            faced.collect::<String>()
        );
        if mark == '*' {
            outside.push(format!("{code} {share:.1}%"));
        }
    }
    if outside.is_empty() {
        Ok(())
    } else {
        Err(format!("di luar {}-{}% (BGS-20): {}", WANTED.start(), WANTED.end(), outside.join(", ")).into())
    }
}
