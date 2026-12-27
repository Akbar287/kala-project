#![allow(clippy::unwrap_used)]
//! Simpan dan muat (`TEK-17`).

use kala_bot::{Bot, Table};
use kala_data::{
    BuildingKind, Command, Cost, GameData, Lineup, MatchSetup, PlayerCommand, SaveError, Scenario, TILE, fingerprint,
};
use kala_sim::World;

/// Sidik versi permainan yang menulis simpanannya.
const BUILD: u64 = 0x5afe;

struct Game {
    saved: Table,
    data: GameData,
    content: u64,
}

fn start(kind: u8, seed: u64, players: u8, ages: [u8; 2]) -> Game {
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
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = (0..players).map(|player| (player, Bot::new(data.bot("easy"), seed, player))).collect();
    Game { saved: Table::of(world, bots), content: fingerprint(&data.encode()), data }
}

/// Menjalankan laga dan mencatat hash tiap tick beserta semua perintah bot.
fn run(saved: &mut Table, ticks: u32) -> Vec<(u64, String)> {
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

fn continues_exactly(mut table: Game, stops: &[u32]) {
    for stop in stops {
        let ticks = stop - table.saved.world.tick();
        run(&mut table.saved, ticks);
        let file = table.saved.write(table.content, BUILD, 0);
        let mut loaded = Table::read(&table.data, table.content, BUILD, &file).unwrap();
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

/// Tiap bot membawa tingkat dan ingatannya sendiri: ancaman yang pernah dilihat dan rombongan yang mundur.
#[test]
fn tek_17_a_match_of_mixed_levels_continues_exactly() {
    let data = GameData::shipped();
    let levels = ["relaxed", "normal", "hard", "hardest"].map(|id| data.bot(id));
    let income = std::array::from_fn(|player| levels.get(player).map_or(0, |level| level.income));
    let (nations, crisis) = (Lineup::GENERIC, true);
    let scenario = Scenario::Match {
        seed: 11,
        size: 1,
        kind: 0,
        players: 4,
        ages: [4, 10],
        nations,
        crisis,
        income,
        teams: Scenario::FREE,
    };
    let bots = (0..).zip(levels).map(|(player, level)| (player, Bot::new(level, 11, player))).collect();
    let saved = Table::of(World::new(&data, &scenario), bots);
    let content = fingerprint(&data.encode());
    continues_exactly(Game { saved, content, data }, &[5003, 12_007]);
}

#[test]
fn tek_17_the_file_says_what_is_inside() {
    let mut table = start(0, 5, 2, [3, 10]);
    run(&mut table.saved, 1200);
    let file = table.saved.write(table.content, BUILD, 0);
    let (info, _) = kala_data::read_save(table.content, &file).unwrap();
    assert_eq!((info.tick, info.age, info.map_kind, info.players), (1200, 3, 0, 2));
    assert!(file.len() < 1_000_000, "{} byte", file.len());
}

#[test]
fn tek_17_foreign_and_damaged_files_are_refused() {
    let table = start(0, 5, 2, [1, 10]);
    let file = table.saved.write(table.content, BUILD, 0);
    let read = |content: u64, file: &[u8]| Table::read(&table.data, content, BUILD, file).map(|_| ()).unwrap_err();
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

/// Perintah lama yang dijalankan kode baru bisa berakhir berbeda, jadi laga seperti itu tidak direkam.
#[test]
fn tek_18_a_save_from_another_version_is_not_recorded() {
    let data = GameData::shipped();
    let content = fingerprint(&data.encode());
    let mut table = Table::start(
        &data,
        MatchSetup {
            seed: 5,
            size: 0,
            kind: 0,
            players: 2,
            ages: [1, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            teams: Scenario::FREE,
            levels: vec![String::new(), "easy".into()],
            stand_in: "normal".into(),
        },
    );
    run(&mut table, 50);
    let file = table.write(content, BUILD, 0);
    let read = |build: u64| Table::read(&data, content, build, &file).unwrap();
    assert!(read(BUILD).record(Vec::new(), 0).is_some());
    let mut later = read(BUILD + 1);
    assert_eq!(later.world.tick(), 50, "laganya sendiri tetap bisa dilanjutkan");
    assert!(later.record(Vec::new(), 0).is_none());
    run(&mut later, 5);
    let again = Table::read(&data, content, BUILD + 1, &later.write(content, BUILD + 1, 0)).unwrap();
    assert!(again.record(Vec::new(), 0).is_none(), "juga setelah disimpan lagi");
}

/// Klik pemain di antara dua tick menunggu di antrean. Simpanan tidak boleh menelannya.
#[test]
fn tek_17_orders_still_waiting_are_kept() {
    let mut table = start(0, 5, 2, [1, 10]);
    run(&mut table.saved, 100);
    let quit = PlayerCommand { tick: 103, player: 1, seq: 9000, command: Command::Resign };
    table.saved.world.queue(quit);
    let file = table.saved.write(table.content, BUILD, 0);
    let mut loaded = Table::read(&table.data, table.content, BUILD, &file).unwrap();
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
    let mut loaded =
        Table::read(&table.data, table.content, BUILD, &table.saved.write(table.content, BUILD, 0)).unwrap();
    assert_eq!(run(&mut table.saved, 300), run(&mut loaded, 300));
    assert!(loaded.world.position(unit).unwrap().0 < x, "langkah keduanya dijalankan");
}

/// Disimpan saat sebuah proyek berjalan, program AI menyala, dan senjata strategis masih di udara.
#[test]
fn tek_17_the_ai_age_continues_exactly() {
    let data = GameData::shipped();
    let nations = Lineup::GENERIC;
    let scenario = Scenario::Match {
        seed: 5,
        size: 0,
        kind: 2,
        players: 2,
        ages: [10, 10],
        nations,
        crisis: true,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    let mut world = World::new(&data, &scenario);
    let plenty = Cost { food: 9000, wood: 9000, mineral: 9000, wealth: 9000, knowledge: 9000, energy: 20_000 };
    (0..2).for_each(|player| world.grant(player, &plenty));
    let homes = [0, 1].map(|player| world.view(player).home().unwrap());
    let mut centers = Vec::new();
    for (player, home) in (0..2).zip(homes) {
        let kinds = [BuildingKind::DataCenter; 5].into_iter().chain([BuildingKind::AirBase]);
        for kind in kinds {
            let (cx, cy) = (home.0 / TILE, home.1 / TILE);
            let mut spots = (-16..=16).flat_map(|dy| (-16..=16).map(move |dx| (cx + dx, cy + dy)));
            // Jumlah pusat data dibatasi jumlah kota, jadi lahannya dicari untuk Universitas yang sama besarnya.
            let like = if kind == BuildingKind::AirBase { kind } else { BuildingKind::University };
            let (x, y) = spots.find(|(x, y)| world.view(player).can_place(like, *x, *y)).unwrap();
            centers.push(world.place_building(player, kind, x, y, true).unwrap());
        }
    }
    for (dx, dy) in [(-6, 0), (6, 0), (0, -6), (0, 6)] {
        world.spawn(0, 1, homes[0].0 + dx * TILE, homes[0].1 + dy * TILE);
    }
    (0..20).for_each(|_| world.step());
    let (x, y) = homes[0];
    let orders = [
        (0, Command::Project { building: centers[0] }),
        (1, Command::Program { program: 0, on: true }),
        (1, Command::Launch { x, y }),
    ];
    for (seq, (player, command)) in (0..).zip(orders) {
        world.queue(PlayerCommand { tick: world.tick() + 1, player, seq, command });
    }
    (0..60).for_each(|_| world.step());
    assert_eq!((world.projects().len(), world.warheads().len()), (1, 1));
    let bots = (0..2).map(|player| (player, Bot::new(data.bot("easy"), 5, player))).collect();
    let content = fingerprint(&data.encode());
    // Berhenti sebelum senjatanya jatuh, sesudahnya, dan setelah kedua pihak beberapa kali memutuskan.
    continues_exactly(Game { saved: Table::of(world, bots), content, data }, &[100, 400, 1500]);
}
