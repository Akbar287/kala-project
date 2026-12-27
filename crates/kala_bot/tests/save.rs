#![allow(clippy::unwrap_used)]
//! Simpan dan muat (`TEK-17`).

use kala_bot::{Bot, Saved};
use kala_data::{Command, GameData, Lineup, PlayerCommand, SaveError, Scenario, TILE, fingerprint};
use kala_sim::World;

struct Table {
    saved: Saved,
    data: GameData,
    content: u64,
}

fn start(kind: u8, seed: u64, players: u8, ages: [u8; 2]) -> Table {
    let data = GameData::shipped();
    let world = World::new(
        &data,
        &Scenario::Match {
            seed,
            size: u8::from(players > 2),
            kind,
            players,
            ages,
            nations: Lineup::GENERIC,
            crisis: false,
        },
    );
    let bots = (0..players).map(|player| (player, Bot::new(&data.bots, 0, seed, player))).collect();
    Table { saved: Saved { world, bots, next_seq: 7 }, content: fingerprint(&data.encode()), data }
}

/// Menjalankan laga dan mencatat hash tiap tick beserta semua perintah bot.
fn run(saved: &mut Saved, ticks: u32) -> Vec<(u64, String)> {
    let mut log = Vec::new();
    for _ in 0..ticks {
        let mut orders = String::new();
        for (player, bot) in &mut saved.bots {
            if let Some(order) = bot.act(&saved.world.view(*player)) {
                orders += &format!("{order:?} ");
                saved.world.queue(order);
            }
        }
        saved.world.step();
        log.push((saved.world.state_hash(), orders));
    }
    log
}

fn continues_exactly(mut table: Table, stops: &[u32]) {
    for stop in stops {
        let ticks = stop - table.saved.world.tick();
        run(&mut table.saved, ticks);
        let file = table.saved.write(table.content);
        let mut loaded = Saved::read(&table.data, table.content, &file).unwrap();
        assert_eq!(loaded.next_seq, 7);
        assert_eq!(loaded.world.state_hash(), table.saved.world.state_hash(), "tick {stop}");
        let mut kept = table.saved.clone();
        let (ours, theirs) = (run(&mut kept, 900), run(&mut loaded, 900));
        let split = ours.iter().zip(&theirs).position(|(a, b)| a != b);
        assert_eq!(split, None, "berpisah sekian tick setelah dimuat di tick {stop}");
    }
}

#[test]
fn tek_17_a_loaded_match_continues_exactly_on_land() {
    continues_exactly(start(0, 5, 2, [1, 10]), &[50, 4003, 9007, 14_011, 20_013]);
}

#[test]
fn tek_17_a_loaded_match_continues_exactly_on_islands() {
    continues_exactly(start(1, 9, 2, [1, 10]), &[6001, 12_009, 18_003]);
}

#[test]
fn tek_17_a_loaded_match_continues_exactly_in_the_late_ages() {
    continues_exactly(start(3, 4, 4, [8, 10]), &[3001, 7007]);
}

#[test]
fn tek_17_the_file_says_what_is_inside() {
    let mut table = start(0, 5, 2, [3, 10]);
    run(&mut table.saved, 1200);
    let file = table.saved.write(table.content);
    let (info, _) = kala_data::read_save(table.content, &file).unwrap();
    assert_eq!((info.tick, info.age, info.map_kind, info.players), (1200, 3, 0, 2));
    assert!(file.len() < 1_000_000, "{} byte", file.len());
}

#[test]
fn tek_17_foreign_and_damaged_files_are_refused() {
    let table = start(0, 5, 2, [1, 10]);
    let file = table.saved.write(table.content);
    let read = |content: u64, file: &[u8]| Saved::read(&table.data, content, file).map(|_| ()).unwrap_err();
    assert_eq!(read(table.content, b""), SaveError::NotASave);
    assert_eq!(read(table.content, b"bukan simpanan sama sekali"), SaveError::NotASave);
    assert_eq!(read(table.content ^ 1, &file), SaveError::OtherContent, "data permainannya sudah berubah");
    assert_eq!(read(table.content, &file[..file.len() - 1]), SaveError::Damaged);
    for at in [20, file.len() / 2, file.len() - 1] {
        let mut broken = file.clone();
        broken[at] ^= 4;
        assert_eq!(read(table.content, &broken), SaveError::Damaged, "byte {at}");
    }
    let mut old = file;
    old[4] += 1;
    assert_eq!(read(table.content, &old), SaveError::OtherVersion(kala_data::SAVE_VERSION + 1));
}

/// Klik pemain di antara dua tick menunggu di antrean. Simpanan tidak boleh menelannya.
#[test]
fn tek_17_orders_still_waiting_are_kept() {
    let mut table = start(0, 5, 2, [1, 10]);
    run(&mut table.saved, 100);
    let quit = PlayerCommand { tick: 103, player: 1, seq: 9000, command: Command::Resign };
    table.saved.world.queue(quit);
    let file = table.saved.write(table.content);
    let mut loaded = Saved::read(&table.data, table.content, &file).unwrap();
    run(&mut loaded, 5);
    assert_eq!(loaded.world.winner(), Some(0));
}

/// Perintah berantai dari tombol Shift ikut tersimpan.
#[test]
fn tek_17_chained_orders_of_a_unit_are_kept() {
    let mut table = start(0, 5, 2, [1, 10]);
    table.saved.bots.clear();
    let scout = table.data.unit_index("scout").unwrap();
    let ids = table.saved.world.ids().into_iter();
    let mut own = ids.filter(|unit| table.saved.world.owner(*unit) == Some(0));
    let unit = own.find(|unit| table.saved.world.kind_of(*unit) == Some(scout)).unwrap();
    let (x, y) = table.saved.world.position(unit).unwrap();
    for (seq, step) in (0..).zip([4, -4]) {
        let command = Command::Move { units: vec![unit], x: x + step * TILE, y, attack: false, queued: seq > 0 };
        table.saved.world.queue(PlayerCommand { tick: 1, player: 0, seq, command });
    }
    run(&mut table.saved, 3);
    let mut loaded = Saved::read(&table.data, table.content, &table.saved.write(table.content)).unwrap();
    assert_eq!(run(&mut table.saved, 300), run(&mut loaded, 300));
    assert!(loaded.world.position(unit).unwrap().0 < x, "langkah keduanya dijalankan");
}
