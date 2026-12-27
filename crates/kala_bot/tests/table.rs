#![allow(clippy::unwrap_used)]
//! Meja laga: bot, bot pengganti, dan rekaman yang bisa ditonton ulang (`TEK-18`, `BOT-3`, `NET-5`).

use kala_bot::{Bot, Playback, Table};
use kala_data::{Command, Deed, GameData, Lineup, MatchSetup, Pact, Record, SEATS, SaveError};

const MINUTE: u32 = 600;
const BUILD: u64 = 77;

fn setup(levels: &[&str], teams: [u8; SEATS]) -> MatchSetup {
    MatchSetup {
        seed: 21,
        size: u8::from(levels.len() > 2),
        kind: 0,
        players: levels.len() as u8,
        ages: [1, 10],
        nations: Lineup::GENERIC,
        crisis: true,
        teams,
        levels: levels.iter().map(|level| (*level).to_owned()).collect(),
        stand_in: "normal".into(),
    }
}

/// Orang sungguhan digantikan bot yang perintahnya diberikan seperti klik.
struct People(Vec<(u8, Bot)>);

impl People {
    fn new(data: &GameData, seats: &[u8]) -> Self {
        Self(seats.iter().map(|seat| (*seat, Bot::new(data.bot("easy"), 900, *seat))).collect())
    }

    fn deeds(&mut self, table: &Table) -> Vec<(u8, Deed)> {
        let think = |(seat, bot): &mut (u8, Bot)| {
            let order = bot.act(&table.world.view(*seat))?;
            Some((*seat, Deed::Order(order.command)))
        };
        self.0.iter_mut().filter_map(think).collect()
    }
}

fn play(table: &mut Table, people: &mut People, ticks: u32) {
    for _ in 0..ticks {
        for (seat, deed) in people.deeds(table) {
            table.give(seat, deed);
        }
        table.step();
    }
}

#[test]
fn tek_18_a_record_plays_back_to_the_same_state() {
    let data = GameData::shipped();
    let mut table = Table::start(&data, setup(&["", "hard"], [0; SEATS]));
    let mut people = People::new(&data, &[0]);
    play(&mut table, &mut people, 8 * MINUTE);
    let record = table.record(vec!["Sari".into(), String::new()], 0).unwrap();
    assert_eq!((record.ticks, record.hash), (8 * MINUTE, table.world.state_hash()));
    assert!(record.acts.len() > 50 && record.acts.iter().all(|act| act.player == 0), "perintah bot tidak dicatat");

    let file = record.write(BUILD);
    assert!(file.len() < 60_000, "{} byte untuk delapan menit", file.len());
    let read = Record::read(BUILD, &file).unwrap();
    assert_eq!(read, record);
    let (mut playback, mut table) = Playback::open(&data, read);
    while playback.step(&mut table) {}
    assert_eq!(table.world.tick(), record.ticks);
    assert_eq!(table.world.state_hash(), record.hash);
    assert!(!playback.step(&mut table), "berhenti di tick terakhir yang direkam");
}

#[test]
fn tek_18_a_viewer_can_jump_back_and_forth() {
    let data = GameData::shipped();
    let mut table = Table::start(&data, setup(&["", "easy"], [0; SEATS]));
    let mut people = People::new(&data, &[0]);
    let mut hashes = Vec::new();
    for _ in 0..12 {
        play(&mut table, &mut people, MINUTE);
        hashes.push(table.world.state_hash());
    }
    let (mut playback, mut table) = Playback::open(&data, table.record(Vec::new(), 0).unwrap());
    for minute in [3, 11, 7, 2, 12, 10, 1, 40, 5] {
        playback.seek(&mut table, minute * MINUTE);
        let at = minute.min(12);
        assert_eq!(table.world.tick(), at * MINUTE);
        assert_eq!(table.world.state_hash(), hashes[at as usize - 1], "menit {minute}");
    }
    // Yang sudah pernah dilewati tidak dihitung ulang dari awal, ke belakang maupun ke depan.
    playback.approach(&mut table, 6 * MINUTE);
    assert_eq!(table.world.tick(), 5 * MINUTE);
    playback.approach(&mut table, 11 * MINUTE);
    assert_eq!(table.world.tick(), 10 * MINUTE);
    playback.approach(&mut table, 11 * MINUTE);
    assert_eq!(table.world.tick(), 10 * MINUTE, "penanda yang sudah dilewati tidak dimuat lagi");
    playback.seek(&mut table, 0);
    assert_eq!(table.world.tick(), 0);
}

#[test]
fn tek_18_records_of_another_version_are_refused() {
    let data = GameData::shipped();
    let mut table = Table::start(&data, setup(&["", "easy"], [0; SEATS]));
    (0..50).for_each(|_| table.step());
    let file = table.record(Vec::new(), 0).unwrap().write(BUILD);
    assert_eq!(Record::read(BUILD + 1, &file), Err(SaveError::OtherContent));
    assert_eq!(Record::read(BUILD, &file[..file.len() - 3]), Err(SaveError::Damaged));
    assert_eq!(Record::read(BUILD, b"KALA"), Err(SaveError::NotASave), "simpanan bukan rekaman");
    let mut old = file;
    old[4] += 1;
    assert_eq!(Record::read(BUILD, &old), Err(SaveError::OtherVersion(kala_data::RECORD_VERSION + 1)));
}

/// Kota pemain yang terputus dijaga bot sampai ia kembali, dan semua perangkat melihat hal yang sama.
#[test]
fn net_5_a_stand_in_keeps_the_seat_warm() {
    let data = GameData::shipped();
    let start = || Table::start(&data, setup(&["", "", "easy"], [1, 2, 2, 0, 0, 0, 0, 0]));
    let mut table = start();
    let mut people = People::new(&data, &[0, 1]);
    play(&mut table, &mut people, 2 * MINUTE);
    assert_eq!(table.levels(), ["", "", "easy"]);

    // Pemain 1 pergi: hanya pemain 0 yang masih memberi perintah.
    let absent = people.0.pop().unwrap();
    table.give(1, Deed::Away);
    assert!(table.is_away(1) && !table.is_away(2));
    assert_eq!(table.levels(), ["", "", "easy"], "kursinya tetap milik orang");
    let before = table.world.player(1).workers();
    play(&mut table, &mut people, 4 * MINUTE);
    assert!(table.world.player(1).workers() > before, "botnya tidak bekerja");

    // Disalin ke perangkat lain di tengah jalan, seperti pemain yang kembali.
    let mut copy = Table::read(&data, 5, 9, &table.write(5, 9, 1)).unwrap();
    let mut same = People(people.0.clone());
    play(&mut table, &mut people, MINUTE);
    play(&mut copy, &mut same, MINUTE);
    assert_eq!(table.world.state_hash(), copy.world.state_hash());

    people.0.push(absent);
    table.give(1, Deed::Back);
    assert!(!table.is_away(1));
    play(&mut table, &mut people, 2 * MINUTE);
    let record = table.record(Vec::new(), 1).unwrap();
    let (mut playback, mut replayed) = Playback::open(&data, record.clone());
    while playback.step(&mut replayed) {}
    assert_eq!(replayed.world.state_hash(), record.hash, "pergi dan kembalinya ikut terekam");

    // Rekaman di perangkat yang menyalin sama lengkapnya dengan yang tidak pernah terputus.
    let copied = copy.record(Vec::new(), 1).unwrap();
    let shared = record.acts.iter().take_while(|act| act.tick <= copied.ticks).cloned().collect::<Vec<_>>();
    assert_eq!(copied.acts, shared);
}

/// Pesan yang aneh dari jaringan tidak boleh membuat panic (`TEK-5`).
#[test]
fn tek_5_strange_deeds_are_ignored() {
    let data = GameData::shipped();
    let mut table = Table::start(&data, setup(&["", "easy"], [0; SEATS]));
    let pact = || Deed::Order(Command::Pact { with: 200, pact: Pact::Alliance });
    for player in [0, 1, 2, 7, 8, 255] {
        for deed in [Deed::Back, Deed::Away, Deed::Away, pact(), Deed::Back, Deed::Back] {
            table.give(player, deed);
        }
    }
    let untouched = {
        let mut other = Table::start(&data, setup(&["", "easy"], [0; SEATS]));
        (0..300).for_each(|_| other.step());
        other.world.state_hash()
    };
    (0..300).for_each(|_| table.step());
    assert_eq!(table.world.state_hash(), untouched, "bot asli di kursi 1 tetap bermain sendiri");
}
