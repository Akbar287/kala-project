//! Keseimbangan antarbangsa (`UJI-8`, `BGS-20`): `cargo xtask balance`.
//!
//! Semua laga disusun dulu dari seed-nya: siapa melawan siapa, di peta mana. Jadi satu pengukuran bisa dibagi
//! ke banyak mesin, disambung setelah terputus, dan dibaca ulang dari daftar pemenangnya saja. Tiap peta
//! dimainkan dua kali dengan tempat awal yang ditukar, jadi keuntungan tempat tidak ikut terhitung.

use crate::assets;
use crate::matches::{self, Setup};
use crate::shell::{self, Result, root};
use kala_data::{Code, GameData, Lineup, SEATS, fingerprint};
use std::time::Instant;

const MAPS: [&str; 3] = ["continent", "islands", "steppe"];
/// `BGS-20`, dalam persen.
const WANTED: std::ops::RangeInclusive<f64> = 45.0..=55.0;
/// Laga di satu bagian saat diukur di laptop, sekitar dua menit. Yang sudah selesai tidak diulang kalau
/// terputus.
const CHUNK: usize = 200;
/// Tiga laga menjadi satu huruf, supaya hasil puluhan ribu laga muat di anotasi GitHub.
const LETTERS: &[u8; 27] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ_";
/// Batas satu anotasi GitHub adalah 4.096 huruf.
const NOTICE: usize = 3_900;

/// Pemenang satu laga: bangsa pertama, bangsa kedua, atau tidak ada.
type Winner = Option<usize>;

#[derive(Debug, Clone, Default)]
struct Options {
    /// Laga tiap bangsa yang diukur.
    games: usize,
    seed: u64,
    /// Kosong berarti semua bangsa. Kalau diisi, hanya mereka yang diukur, melawan bangsa mana pun.
    nations: Vec<String>,
    /// Hanya bangsa-bangsa ini yang bermain, misalnya tanpa bangsa tingkat C.
    among: Vec<String>,
    /// Tingkat kedua bot. Sulit, karena ia memakai kekuatan bangsanya lebih lengkap.
    level: String,
    /// Hanya satu bagian dari sekian, untuk dibagi ke banyak mesin.
    part: Option<(usize, usize)>,
    /// Menulis hasil bagian itu ke berkas ini.
    out: Option<String>,
    /// Membaca hasil yang sudah ada, tanpa bermain.
    read: Vec<String>,
    /// Menulis tiap laga sebagai satu baris ke berkas ini.
    games_to: Option<String>,
    /// Mencetak hasilnya sebagai anotasi GitHub.
    notices: bool,
    threads: Option<usize>,
}

pub fn run(args: &[&str]) -> Result {
    parse(args)?;
    shell::run(shell::cargo().args(["build", "--quiet", "--release", "--package", "xtask"]))?;
    let binary = root().join("target/release/xtask");
    shell::run(shell::program(&binary.to_string_lossy()).arg("balance-run").args(args))
}

fn parse(args: &[&str]) -> Result<Options> {
    let mut options = Options { games: 100, seed: 1, level: "hard".into(), ..Options::default() };
    let mut rest = args.iter().peekable();
    while let Some(flag) = rest.next() {
        if *flag == "--notices" {
            options.notices = true;
            continue;
        }
        let value = rest.next().ok_or(format!("{flag} butuh nilai"))?;
        let list = || value.split(',').map(String::from).collect();
        match *flag {
            "--games" => options.games = value.parse()?,
            "--seed" => options.seed = value.parse()?,
            "--level" => options.level = (*value).into(),
            "--nations" => options.nations = list(),
            "--among" => options.among = list(),
            "--part" => {
                let (part, of) = value.split_once('/').ok_or("--part ditulis seperti 3/20")?;
                let (part, of) = (part.parse()?, of.parse()?);
                if part >= of {
                    return Err(format!("--part {value}: bagiannya dihitung dari 0").into());
                }
                options.part = Some((part, of));
            }
            "--out" => options.out = Some((*value).into()),
            "--games-to" => options.games_to = Some((*value).into()),
            "--threads" => options.threads = Some(value.parse()?),
            "--read" => {
                options.read.push((*value).into());
                while let Some(more) = rest.next_if(|next| !next.starts_with("--")) {
                    options.read.push((*more).into());
                }
            }
            _ => return Err(format!("opsi tidak dikenal: {flag}").into()),
        }
    }
    Ok(options)
}

/// Satu laga yang direncanakan. `pair` adalah nomor bangsa di [`Plan::codes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Meeting {
    pair: [usize; 2],
    map: usize,
    seed: u64,
    swapped: bool,
}

/// Semua laga satu pengukuran, selalu sama untuk bangsa dan seed yang sama.
struct Plan {
    codes: Vec<String>,
    /// Bangsa yang diukur.
    asked: Vec<usize>,
    meetings: Vec<Meeting>,
}

/// Angka acak dari beberapa angka, tanpa keadaan (SplitMix64).
fn mix(parts: &[u64]) -> u64 {
    parts.iter().fold(0, |state, part| {
        let mut value = (state ^ part).wrapping_add(0x9E37_79B9_7F4A_7C15);
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    })
}

impl Plan {
    fn new(codes: Vec<String>, options: &Options) -> Result<Self> {
        let find = |name: &String| {
            codes.iter().position(|code| code == name).ok_or_else(|| format!("bangsa {name:?} belum bisa bermain"))
        };
        let asked = options.nations.iter().map(find).collect::<std::result::Result<Vec<_>, _>>()?;
        let asked = if asked.is_empty() { (0..codes.len()).collect() } else { asked };
        if codes.len() < 2 {
            return Err("butuh paling sedikit dua bangsa".into());
        }
        // Tiap jenis peta mendapat putaran yang sama banyak, dan satu putaran berisi dua laga tiap bangsa.
        let rounds = options.games.div_ceil(2).next_multiple_of(MAPS.len());
        let mut meetings = Vec::new();
        for round in 0..rounds {
            let pairs = if asked.len() == codes.len() {
                shuffled(codes.len(), mix(&[options.seed, round as u64]))
            } else {
                let rival = |own: usize| {
                    let pick = mix(&[options.seed, round as u64, own as u64]) as usize % (codes.len() - 1);
                    [own, (own + 1 + pick) % codes.len()]
                };
                asked.iter().map(|own| rival(*own)).collect()
            };
            for (index, pair) in pairs.into_iter().enumerate() {
                // Cukup pendek untuk ditulis ulang ke `cargo xtask match --seed`.
                let seed = mix(&[options.seed, round as u64, index as u64, 1]) % 1_000_000_000;
                let meeting = |swapped| Meeting { pair, map: round % MAPS.len(), seed, swapped };
                meetings.extend([false, true].map(meeting));
            }
        }
        Ok(Self { codes, asked, meetings })
    }

    /// Laga milik satu bagian, berurutan.
    fn part(&self, part: usize, of: usize) -> std::ops::Range<usize> {
        self.meetings.len() * part / of..self.meetings.len() * (part + 1) / of
    }
}

/// Pasangan acak dari sekian bangsa. Kalau jumlahnya ganjil, satu bangsa bermain dua kali.
fn shuffled(count: usize, seed: u64) -> Vec<[usize; 2]> {
    let mut order: Vec<usize> = (0..count).collect();
    for last in (1..count).rev() {
        order.swap(last, mix(&[seed, last as u64]) as usize % (last + 1));
    }
    order.chunks(2).map(|pair| [pair[0], *pair.get(1).unwrap_or(&order[0])]).collect()
}

/// Hasil satu pengukuran atau satu bagiannya: kepala yang sama untuk semua bagian, nomor bagiannya, lalu
/// pemenang tiap laga.
struct Report {
    head: String,
    part: (usize, usize),
    winners: Vec<Winner>,
}

impl Report {
    fn write(&self) -> String {
        let (part, of) = self.part;
        format!("{}\npart {part}/{of} {}\n{}\n", self.head, self.winners.len(), pack(&self.winners))
    }

    fn read(text: &str) -> Result<Self> {
        let (head, rest) = text.split_once("\npart ").ok_or("bukan hasil balance")?;
        let (part, packed) = rest.split_once('\n').ok_or("hasilnya terpotong")?;
        let (part, count) = part.split_once(' ').ok_or("jumlah laganya tidak tertulis")?;
        let (part, of) = part.split_once('/').ok_or("nomor bagiannya tidak tertulis")?;
        let winners = unpack(packed.trim(), count.parse()?)?;
        Ok(Self { head: head.into(), part: (part.parse()?, of.parse()?), winners })
    }

    /// Menyatukan semua bagian. Yang hilang atau berasal dari pengukuran lain ditolak.
    fn join(mut reports: Vec<Self>) -> Result<Self> {
        reports.sort_by_key(|report| report.part.0);
        let first = reports.first().ok_or("tidak ada hasil")?;
        let (head, of) = (first.head.clone(), first.part.1);
        let whole = reports.iter().enumerate().all(|(index, report)| report.head == head && report.part == (index, of));
        if !whole || reports.len() != of {
            let found: Vec<_> = reports.iter().map(|report| report.part).collect();
            return Err(format!("bagiannya tidak lengkap atau bercampur: {found:?}").into());
        }
        Ok(Self { head, part: (0, 1), winners: reports.into_iter().flat_map(|report| report.winners).collect() })
    }
}

fn pack(winners: &[Winner]) -> String {
    let digit = |winner: Option<&Winner>| winner.copied().flatten().map_or(0, |side| side + 1);
    let letter = |three: &[Winner]| LETTERS[digit(three.first()) * 9 + digit(three.get(1)) * 3 + digit(three.get(2))];
    winners.chunks(3).map(|three| char::from(letter(three))).collect()
}

fn unpack(text: &str, count: usize) -> Result<Vec<Winner>> {
    let mut winners = Vec::with_capacity(count + 2);
    for letter in text.bytes() {
        let value = LETTERS.iter().position(|known| *known == letter).ok_or("huruf hasilnya tidak dikenal")?;
        winners.extend([value / 9, value / 3 % 3, value % 3].map(|digit| digit.checked_sub(1)));
    }
    if winners.len() != count.next_multiple_of(3) {
        return Err(format!("berisi {} laga, seharusnya {count}", winners.len()).into());
    }
    winners.truncate(count);
    Ok(winners)
}

/// Kepala hasil: pengaturan yang menentukan rencananya, lalu sidik data dan program yang memainkannya.
fn head(options: &Options, codes: &[String], data: &GameData) -> Result<String> {
    let program = std::fs::read(std::env::current_exe()?)?;
    let nations = if options.nations.is_empty() { "-".into() } else { options.nations.join(",") };
    Ok(format!(
        "balance 1\ngames {}\nseed {}\nlevel {}\nnations {nations}\namong {}\nprint {:016x}",
        options.games,
        options.seed,
        options.level,
        codes.join(","),
        fingerprint(&data.encode()) ^ fingerprint(&program)
    ))
}

/// Kebalikan dari [`head`]: pengaturan dan bangsa yang bermain.
fn unhead(head: &str) -> Result<(Options, Vec<String>)> {
    let line = |name: &str| {
        let found = head.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(' '));
        found.ok_or_else(|| format!("kepala hasil tanpa {name}"))
    };
    let list = |text: &str| text.split(',').filter(|name| *name != "-").map(String::from).collect::<Vec<_>>();
    let options = Options {
        games: line("games")?.parse()?,
        seed: line("seed")?.parse()?,
        level: line("level")?.into(),
        nations: list(line("nations")?),
        ..Options::default()
    };
    Ok((options, list(line("among")?)))
}

pub fn measure(args: &[&str]) -> Result {
    let options = parse(args)?;
    if !options.read.is_empty() {
        let read = |file: &String| Report::read(&std::fs::read_to_string(file)?);
        return show(&Report::join(options.read.iter().map(read).collect::<Result<_>>()?)?, &options);
    }
    let data = assets::draft_data()?;
    let known = data.nations.iter().map(|nation| nation.code.to_string());
    let codes: Vec<String> = known.filter(|code| options.among.is_empty() || options.among.contains(code)).collect();
    if let Some(missing) = options.among.iter().find(|name| !codes.contains(name)) {
        return Err(format!("bangsa {missing:?} belum bisa bermain").into());
    }
    let plan = Plan::new(codes, &options)?;
    let head = head(&options, &plan.codes, &data)?;
    if let Some((part, of)) = options.part {
        let report = Report { winners: play(&data, &plan, plan.part(part, of), &options)?, head, part: (part, of) };
        let out = options.out.as_deref().ok_or("--part butuh --out")?;
        return Ok(std::fs::write(out, report.write())?);
    }
    let folder = format!("target/balance/{:016x}", fingerprint(head.as_bytes()));
    println!("{} laga bot {:?}, disimpan per bagian di {folder}/", plan.meetings.len(), options.level);
    let started = Instant::now();
    let parts = plan.meetings.len().div_ceil(CHUNK);
    let mut reports = Vec::new();
    for part in 0..parts {
        let file = format!("{folder}/{part}.txt");
        let known = shell::read(&file).ok().and_then(|text| Report::read(&text).ok());
        let report = match known {
            Some(report) => report,
            None => {
                let winners = play(&data, &plan, plan.part(part, parts), &options)?;
                let report = Report { head: head.clone(), part: (part, parts), winners };
                shell::write(&file, report.write().as_bytes())?;
                report
            }
        };
        reports.push(report);
    }
    println!("Selesai dalam {:.0} detik.", started.elapsed().as_secs_f64());
    show(&Report::join(reports)?, &options)
}

fn play(data: &GameData, plan: &Plan, range: std::ops::Range<usize>, options: &Options) -> Result<Vec<Winner>> {
    let kinds = MAPS.map(|name| matches::kind_index(data, name)).into_iter().collect::<Result<Vec<_>>>()?;
    let levels = [matches::level_index(data, &options.level)?; SEATS];
    let setup = |meeting: &Meeting| {
        let [first, second] = meeting.pair.map(|nation| Code::new(&plan.codes[nation]).unwrap_or_default());
        let seats = if meeting.swapped { [second, first] } else { [first, second] };
        Setup::duel(meeting.seed, kinds[meeting.map], Lineup::new(&seats), levels)
    };
    let meetings = &plan.meetings[range];
    let setups: Vec<Setup> = meetings.iter().map(setup).collect();
    let winners = matches::winners(data, &setups, options.threads).into_iter().zip(meetings);
    Ok(winners.map(|(winner, meeting)| winner.map(|seat| usize::from((seat == 1) != meeting.swapped))).collect())
}

/// Kemenangan dan jumlah laga yang ada pemenangnya.
#[derive(Clone, Copy, Default)]
struct Tally {
    wins: u32,
    games: u32,
}

impl Tally {
    fn percent(self) -> f64 {
        100.0 * f64::from(self.wins) / f64::from(self.games.max(1))
    }

    /// Kira-kira 95% yakin kalau tiap laga berdiri sendiri.
    fn error(self) -> f64 {
        let share = self.percent() / 100.0;
        196.0 * (share * (1.0 - share) / f64::from(self.games.max(1))).sqrt()
    }
}

fn show(report: &Report, options: &Options) -> Result {
    let (planned, codes) = unhead(&report.head)?;
    let plan = Plan::new(codes, &planned)?;
    if plan.meetings.len() != report.winners.len() {
        return Err(format!("{} hasil untuk {} laga", report.winners.len(), plan.meetings.len()).into());
    }
    let games: Vec<(&Meeting, usize)> =
        plan.meetings.iter().zip(&report.winners).filter_map(|(game, winner)| Some((game, (*winner)?))).collect();
    if let Some(file) = &options.games_to {
        let line = |(game, winner): &(&Meeting, usize)| {
            let [first, second] = game.pair.map(|nation| plan.codes[nation].as_str());
            format!("{first} {second} {} {winner} {} {}\n", MAPS[game.map], u8::from(game.swapped), game.seed)
        };
        std::fs::write(file, games.iter().map(line).collect::<String>())?;
    }
    if options.notices {
        notices(report);
    }
    let tally = |nation: usize, fits: &dyn Fn(&Meeting) -> bool| {
        let mut found = Tally::default();
        for (game, winner) in games.iter().filter(|(game, _)| game.pair.contains(&nation) && fits(game)) {
            found.games += 1;
            found.wins += u32::from(game.pair[*winner] == nation);
        }
        found
    };
    let few = plan.codes.len() <= 12;
    let foes = if few { plan.codes.iter().map(|code| format!("{code:>4}")).collect() } else { String::new() };
    println!("        semua    ±  laga   {}  {foes}", MAPS.map(|map| format!("{map:>9}")).join(" "));
    let mut rows: Vec<(Tally, usize)> = plan.asked.iter().map(|own| (tally(*own, &|_| true), *own)).collect();
    rows.sort_by(|a, b| b.0.percent().total_cmp(&a.0.percent()));
    let mut outside = Vec::new();
    for (whole, own) in rows {
        let code = &plan.codes[own];
        let maps = (0..MAPS.len()).map(|map| format!("{:>8.0}%", tally(own, &|game| game.map == map).percent()));
        let faced = (0..if few { plan.codes.len() } else { 0 }).map(|foe| {
            let met = tally(own, &|game| foe != own && game.pair.contains(&foe));
            if met.games == 0 { "   -".into() } else { format!("{:>4.0}", met.percent()) }
        });
        let mark = if WANTED.contains(&whole.percent()) { ' ' } else { '*' };
        println!(
            "  {code}{mark} {:5.1}% {:4.1} {:>5}   {}  {}",
            whole.percent(),
            whole.error(),
            whole.games,
            maps.collect::<Vec<_>>().join(" "),
            faced.collect::<String>()
        );
        if mark == '*' {
            outside.push(format!("{code} {:.1}%", whole.percent()));
        }
    }
    let silent = report.winners.len() - games.len();
    println!("{} laga, {silent} tanpa pemenang.", report.winners.len());
    println!(
        "{} dari {} bangsa di dalam {}-{}%.",
        plan.asked.len() - outside.len(),
        plan.asked.len(),
        WANTED.start(),
        WANTED.end()
    );
    if outside.is_empty() {
        Ok(())
    } else {
        Err(format!("di luar {}-{}% (BGS-20): {}", WANTED.start(), WANTED.end(), outside.join(", ")).into())
    }
}

/// Hasil lengkap sebagai anotasi GitHub, yang bisa dibaca tanpa masuk ke akun.
fn notices(report: &Report) {
    let text = report.write();
    let pieces: Vec<String> =
        text.as_bytes().chunks(NOTICE).map(|piece| String::from_utf8_lossy(piece).replace('\n', "%0A")).collect();
    for (index, piece) in pieces.iter().enumerate() {
        println!("::notice title=ukur {}/{}::|{piece}|", index + 1, pieces.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(count: usize, games: usize, nations: &[&str]) -> Plan {
        let codes = (0..count).map(|index| format!("N{index:02}")).collect();
        let nations = nations.iter().map(|name| (*name).to_owned()).collect();
        Plan::new(codes, &Options { games, seed: 7, nations, ..Options::default() }).unwrap()
    }

    #[test]
    fn uji_8_every_nation_plays_its_share_on_every_map_from_both_places() {
        let plan = plan(195, 100, &[]);
        for nation in 0..195 {
            for map in 0..MAPS.len() {
                let own = plan.meetings.iter().filter(|game| game.map == map && game.pair.contains(&nation));
                let games: Vec<_> = own.collect();
                assert!(games.len() >= 34, "{nation} di {map}: {}", games.len());
                assert_eq!(games.iter().filter(|game| game.swapped).count() * 2, games.len());
            }
        }
        assert!(plan.meetings.iter().all(|game| game.pair[0] != game.pair[1]));
        // Lawannya sungguh beragam, dan tiap pertemuan memakai petanya sendiri.
        let mut faced: Vec<usize> = plan.meetings.iter().filter(|it| it.pair[0] == 5).map(|it| it.pair[1]).collect();
        faced.sort_unstable();
        faced.dedup();
        assert!(faced.len() > 15, "{faced:?}");
        let mut seeds: Vec<u64> = plan.meetings.iter().map(|game| game.seed).collect();
        seeds.sort_unstable();
        seeds.dedup();
        assert!(seeds.len() * 2 > plan.meetings.len() * 99 / 100);
    }

    #[test]
    fn uji_8_asked_nations_face_everyone_else() {
        let plan = plan(40, 60, &["N03", "N11"]);
        assert_eq!(plan.meetings.len(), 120);
        assert!(plan.meetings.iter().all(|game| [3, 11].contains(&game.pair[0]) && game.pair[0] != game.pair[1]));
    }

    #[test]
    fn uji_8_parts_join_into_the_same_measurement() {
        let plan = plan(9, 12, &[]);
        let winners: Vec<Winner> =
            (0..plan.meetings.len()).map(|index| [None, Some(0), Some(1)][index % 7 % 3]).collect();
        assert_eq!(unpack(&pack(&winners), winners.len()).unwrap(), winners);
        let part = |index| Report {
            head: "balance 1\nseed 7".into(),
            part: (index, 4),
            winners: winners[plan.part(index, 4)].to_vec(),
        };
        let read = |index| Report::read(&part(index).write()).unwrap();
        assert_eq!(Report::join(vec![read(2), read(0), read(3), read(1)]).unwrap().winners, winners);
        assert!(Report::join(vec![read(0), read(1), read(3)]).is_err(), "bagian 2 hilang");
        let other = Report { head: "balance 1\nseed 8".into(), ..read(2) };
        assert!(Report::join(vec![read(0), read(1), other, read(3)]).is_err(), "dari pengukuran lain");
    }

    #[test]
    fn uji_8_the_head_remembers_the_plan() {
        let codes: Vec<String> = ["IDN", "MNG", "JPN"].map(String::from).to_vec();
        let options = Options { games: 30, seed: 9, level: "hard".into(), ..Options::default() };
        let (read, known) = unhead(&head(&options, &codes, &GameData::shipped()).unwrap()).unwrap();
        assert_eq!((read.games, read.seed, read.level.as_str(), &known), (30, 9, "hard", &codes));
        assert_eq!(Plan::new(known, &read).unwrap().meetings, Plan::new(codes, &options).unwrap().meetings);
    }
}
