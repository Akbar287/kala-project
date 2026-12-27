#![allow(clippy::unwrap_used, reason = "test")]
//! Tiga cara menang selain penaklukan dan skor (§8.3): Wilayah, Kejayaan, dan Superinteligensi Selaras.

mod common;

use common::Game;
use kala_data::{BuildingKind, Button, Command, Cost, Countdown, EntityId, GameData, Resource, TILE};
use kala_sim::{Ending, Event};

const CLUBMAN: u8 = 4;

fn countdown(game: &Game, key: &str) -> Option<Countdown> {
    // Semua pemain melihat hitung mundur yang sama.
    let [mine, theirs] = [0, 1].map(|viewer| game.world.panel(viewer, &[]).countdowns);
    assert_eq!(mine, theirs);
    mine.into_iter().find(|item| item.key == key)
}

/// Menjalankan laga sampai selesai, paling lama sekian detik. Hasilnya detik yang dibutuhkan.
fn run_until_over(game: &mut Game, most: u32) -> u32 {
    (0..most).find(|_| {
        game.run(1);
        game.world.is_over()
    });
    game.world.tick() / 10
}

// Wilayah.

/// Kota-kota pemain 0 menutupi hampir seluruh peta uji.
fn wide() -> Game {
    let mut game = Game::rich();
    for player in 0..3 {
        game.world.set_age(player, 5);
    }
    for (x, y) in [(20, 44), (20, 68), (44, 20), (44, 44), (44, 68), (68, 44), (82, 44), (8, 82), (44, 84), (8, 8)] {
        game.place(0, BuildingKind::TownCenter, x, y);
    }
    game
}

#[test]
fn peta_6_holding_most_of_the_land_for_five_minutes_wins() {
    let mut game = wide();
    game.run(2);
    let panel = game.world.panel(1, &[]);
    assert_eq!(panel.goals[0], 65);
    assert!(panel.players[0].land >= 65, "{}%", panel.players[0].land);
    let item = countdown(&game, "count-land").unwrap();
    assert_eq!((item.player, item.paused), (Some(0), false));
    assert!((297..=300).contains(&item.seconds), "{}", item.seconds);
    let seconds = run_until_over(&mut game, 310);
    assert!((299..=302).contains(&seconds), "menang di detik {seconds}");
    assert_eq!((game.world.winner(), game.world.ending()), (Some(0), Some(Ending::Land)));
    assert_eq!(game.world.panel(0, &[]).ending, Some("ending-land"));
}

#[test]
fn peta_6_losing_the_land_stops_the_countdown() {
    let mut game = wide();
    game.run(200);
    assert!(countdown(&game, "count-land").unwrap().seconds < 105);
    let center = game.world.building_ids(0, Some(BuildingKind::TownCenter))[4];
    // Kota di tengah peta direbut pemain 1.
    let spot = game.world.center_of(center).unwrap();
    for index in 0..4 {
        game.unit(CLUBMAN, 1, spot.0 / TILE - 2 + index, spot.1 / TILE + 4);
    }
    game.world.hurt_building(center, 1_000_000);
    game.run(16);
    assert!(game.world.panel(0, &[]).players[0].land < 65);
    assert_eq!(countdown(&game, "count-land"), None);
    game.run(120);
    assert!(!game.world.is_over(), "hitungannya mulai lagi dari awal");
}

/// Air dan gunung tidak dihitung sebagai daratan.
#[test]
fn peta_6_only_solid_ground_counts() {
    let share = |sea: bool| {
        let mut game = Game::rich();
        for cell in (0..96 * 96).filter(|cell| sea && cell % 96 >= 86) {
            game.world.set_terrain(cell, kala_data::Terrain::Deep);
        }
        game.place(0, BuildingKind::TownCenter, 20, 60);
        game.run(1);
        game.world.panel(0, &[]).players[0].land
    };
    let (dry, coast) = (share(false), share(true));
    assert!(coast > dry, "{dry}% lalu {coast}% setelah tepi timur menjadi laut");
}

// Kejayaan.

#[test]
fn peta_7_glory_comes_from_landmarks_towns_and_goods() {
    let mut game = Game::nation("");
    for player in 0..3 {
        game.world.set_age(player, 5);
    }
    let glory = |game: &Game| [0, 1].map(|player| game.world.panel(0, &[]).players[player].glory);
    game.run(1);
    assert_eq!(glory(&game), [0, 0]);
    assert_eq!(game.world.panel(0, &[]).goals[1], 60, "peta kecil");
    let site = game.world.place_building(0, BuildingKind::Landmark, 26, 26, false).unwrap();
    game.run(1);
    assert_eq!(glory(&game), [0, 0], "belum jadi");
    game.world.hurt_building(site, 1_000_000);
    game.place(0, BuildingKind::Landmark, 26, 26);
    game.run(1);
    assert_eq!(glory(&game), [20, 0], "landmark sendiri");
    // Dua tempat dengan barang yang sama dihitung satu jenis.
    for (index, content) in [0, 0, 2].into_iter().enumerate() {
        let x = 30 + 4 * index as i32;
        let good = game.world.place_site(BuildingKind::RareGood, x, 40, content).unwrap();
        let merchant = game.kind("merchant");
        let unit = game.unit(merchant, 0, x, 42);
        game.order(0, Command::Route { units: vec![unit], to: good, queued: false });
    }
    game.run(10);
    assert_eq!(glory(&game), [26, 0], "dua jenis barang langka");
    // Kotanya jatuh: landmark itu bernilai 15 untuk perebutnya, dan tidak lagi untuk pendirinya.
    let town = game.town(0);
    game.place(0, BuildingKind::TownCenter, 20, 60);
    let spot = game.world.center_of(town).unwrap();
    for index in 0..4 {
        game.unit(CLUBMAN, 1, spot.0 / TILE - 2 + index, spot.1 / TILE + 4);
    }
    game.world.hurt_building(town, 1_000_000);
    game.run(16);
    assert_eq!(game.world.owner(town), Some(1));
    assert_eq!(glory(&game), [6, 15]);
}

#[test]
fn peta_7_a_town_that_joined_brings_glory_but_a_conquered_one_does_not() {
    let mut game = Game::rich();
    let joined = game.world.place_neutral(BuildingKind::TownCenter, 40, 20).unwrap();
    (0..10).for_each(|index| {
        game.place(0, BuildingKind::CultureHall, 8 + index * 4, 34);
    });
    game.run(152);
    assert_eq!(game.world.owner(joined), Some(0));
    assert_eq!(game.world.panel(0, &[]).players[0].glory, 5);
    let taken = game.world.place_neutral(BuildingKind::TownCenter, 45, 70).unwrap();
    for index in 0..4 {
        game.unit(CLUBMAN, 0, 45 + index, 76);
    }
    game.world.hurt_building(taken, 1_000_000);
    game.run(16);
    assert_eq!(game.world.owner(taken), Some(0));
    assert_eq!(game.world.panel(0, &[]).players[0].glory, 5);
}

#[test]
fn peta_7_enough_glory_for_five_minutes_wins() {
    let mut data = GameData::shipped();
    data.map_sizes.iter_mut().for_each(|size| size.glory = 5);
    let mut game = Game::with(&data);
    let town = game.world.place_neutral(BuildingKind::TownCenter, 40, 20).unwrap();
    (0..10).for_each(|index| {
        game.place(1, BuildingKind::CultureHall, 40 + index * 4, 80);
    });
    let joins = (0..200).find(|_| {
        game.run(1);
        game.world.owner(town) == Some(1)
    });
    let joins = joins.unwrap() + 1;
    assert_eq!(countdown(&game, "count-glory").map(|item| item.player), Some(Some(1)));
    let seconds = run_until_over(&mut game, 310);
    let seconds = seconds - joins;
    assert!((299..=302).contains(&seconds), "menang {seconds} detik setelah kotanya bergabung");
    assert_eq!((game.world.winner(), game.world.ending()), (Some(1), Some(Ending::Glory)));
}

// Superinteligensi Selaras.

const MANUAL: u8 = 0;
const ASSISTED: u8 = 1;
const AUTONOMOUS: u8 = 2;

/// Pemain 0 di zaman 10 dengan lima pusat data, sekian lembaga, dan stok untuk proyeknya.
fn aligned(autonomy: u8, institutes: i32) -> (Game, EntityId) {
    let mut game = Game::rich();
    let plenty = Cost { wealth: 9000, knowledge: 9000, energy: 90_000, ..Cost::default() };
    for player in 0..2 {
        game.world.grant(player, &plenty);
        game.world.set_age(player, 10);
    }
    let centers: Vec<EntityId> =
        (0..5).map(|index| game.place(0, BuildingKind::DataCenter, 8 + index * 4, 10)).collect();
    for index in 0..institutes {
        game.place(0, BuildingKind::SafetyInstitute, 10 + index * 4, 14);
    }
    game.run(1);
    if autonomy != MANUAL {
        game.order(0, Command::Autonomy { level: autonomy });
        game.run(1);
    }
    game.world.set_trust(0, 70);
    (game, centers[2])
}

fn button(game: &Game, site: EntityId) -> Option<Button> {
    game.world.panel(0, &[site]).buttons.into_iter().find(|button| button.key == "action-project")
}

fn start(game: &mut Game, site: EntityId) {
    let button = button(game, site).unwrap();
    assert!(button.enabled, "{:?}", button.reason);
    game.order(0, Command::from_hex(&button.command.unwrap()).unwrap());
}

/// Tabel hasil §6.4, dihitung mulai dari kepercayaan 70. Yang gagal ditulis dalam sepersepuluh menit.
#[test]
fn zai_8_the_result_table_of_the_specification() {
    const TABLE: [(u8, [Result<i32, u32>; 3]); 3] = [
        (MANUAL, [Ok(64), Ok(76), Ok(88)]),
        (ASSISTED, [Ok(52), Ok(64), Ok(76)]),
        (AUTONOMOUS, [Err(34), Err(50), Ok(58)]),
    ];
    for (autonomy, row) in TABLE {
        for (institutes, expected) in row.into_iter().enumerate() {
            let case = format!("otonomi {autonomy}, {institutes} lembaga");
            let (mut game, site) = aligned(autonomy, institutes as i32);
            // Perkiraan di tombolnya sama dengan hasilnya nanti.
            let forecast = button(&game, site).unwrap().forecast.unwrap();
            let began = game.world.tick();
            start(&mut game, site);
            let mut failed = None;
            while failed.is_none() && !game.world.is_over() && game.world.tick() < began + 3700 {
                game.world.step();
                let gave_up = |event: &Event| matches!(event, Event::ProjectFailed { player: 0, .. });
                failed = game.world.events().iter().any(gave_up).then(|| game.world.tick() - began);
            }
            // Detik yang belum genap dihitung penuh, seperti jam di layar.
            let tenths = |ticks: u32| (ticks.div_ceil(10) * 10 + 30) / 60;
            match expected {
                Ok(trust) => {
                    assert_eq!((game.world.winner(), game.world.ending()), (Some(0), Some(Ending::Project)), "{case}");
                    assert_eq!(game.world.trust(0), Some(trust), "{case}");
                    assert_eq!((forecast.trust, forecast.fails_after), (trust, None), "{case}");
                    let minutes = tenths(game.world.tick() - began);
                    assert_eq!(minutes, 60, "{case}");
                }
                Err(minute) => {
                    assert_eq!(failed.map(tenths), Some(minute), "{case}");
                    let promised = forecast.fails_after.unwrap().cast_unsigned();
                    assert_eq!(tenths(promised * 10), minute, "{case}");
                    assert_eq!(game.world.winner(), None);
                    // Kegagalannya memicu Insiden, yang mengembalikan kepercayaan ke 45.
                    assert_eq!(game.world.trust(0), Some(45), "{case}");
                }
            }
        }
    }
}

#[test]
fn zai_8_starting_needs_trust_compute_and_money() {
    let (mut game, site) = aligned(MANUAL, 0);
    let price = |button: &Button| button.cost.iter().map(|cost| (cost.id, cost.value)).collect::<Vec<_>>();
    let ready = button(&game, site).unwrap();
    assert_eq!(price(&ready), [("wealth", 4000), ("knowledge", 3000), ("energy", 2000), ("compute", 60)]);
    assert_eq!(ready.seconds, 360);
    assert!(ready.cost.iter().all(|cost| !cost.short));
    // Komputasi yang sedang dipakai program akan disita proyek, jadi harganya tetap terbayar.
    for program in 0..3 {
        game.order(0, Command::Program { program, on: true });
    }
    game.run(1);
    let [used, total] = game.world.panel(0, &[]).console.unwrap().compute;
    assert!(total - used < 60 && total >= 60, "{used} dari {total}");
    let ready = button(&game, site).unwrap();
    assert!(ready.enabled && ready.cost.iter().all(|cost| !cost.short), "{:?}", ready.cost);
    game.world.set_trust(0, 59);
    let refused = button(&game, site).unwrap();
    assert_eq!((refused.enabled, refused.reason), (false, Some("reason-project-trust")));
    let before = game.stock(0, Resource::Knowledge);
    game.order(0, Command::Project { building: site });
    assert!(countdown(&game, "count-project").is_none() && game.stock(0, Resource::Knowledge) >= before);
    // Tiga pusat data menyala memberi 60, dua belum cukup.
    game.world.set_trust(0, 70);
    let centers = game.world.building_ids(0, Some(BuildingKind::DataCenter));
    centers[..2].iter().for_each(|id| game.world.hurt_building(*id, 1_000_000));
    game.run(1);
    assert!(button(&game, site).unwrap().enabled);
    game.world.hurt_building(centers[4], 1_000_000);
    game.run(1);
    let refused = button(&game, site).unwrap();
    assert_eq!(refused.reason, Some("reason-project-compute"));
    let short: Vec<&str> = refused.cost.iter().filter(|cost| cost.short).map(|cost| cost.id).collect();
    assert_eq!(short, ["compute"]);
    // Zaman 9 belum mengenalnya, dan bangunan lain tidak punya tombolnya.
    let mut early = Game::rich();
    early.world.set_age(0, 9);
    let site = early.place(0, BuildingKind::DataCenter, 10, 10);
    early.run(1);
    assert!(button(&early, site).is_none());
}

#[test]
fn zai_8_everyone_learns_where_it_runs() {
    let (mut game, site) = aligned(MANUAL, 0);
    let place = game.world.center_of(site).unwrap();
    assert_eq!(game.stock(0, Resource::Wealth), 14_000);
    start(&mut game, site);
    assert_eq!(game.stock(0, Resource::Wealth), 10_000);
    let alert = |player: u8| {
        let alerts = game.world.alerts(player);
        alerts.into_iter().find(|alert| alert.key.starts_with("alert-project")).map(|alert| (alert.key, alert.at))
    };
    assert_eq!(alert(0), Some(("alert-project", Some([place.0, place.1]))));
    assert_eq!(alert(1), Some(("alert-project-rival", Some([place.0, place.1]))));
    let item = countdown(&game, "count-project").unwrap();
    assert_eq!((item.player, item.at, item.paused), (Some(0), Some([place.0, place.1]), false));
    assert!(button(&game, site).is_none(), "satu proyek pada satu waktu");
    // Tempatnya sempat terlihat, jadi lawan bisa membidik atau mendatanginya.
    game.run(1);
    assert!(game.world.sees(1, place.0, place.1));
    assert!(game.world.panel(1, &[site]).selection.is_some());
}

#[test]
fn zai_8_it_takes_compute_from_programs_and_pauses_without_it() {
    let (mut game, site) = aligned(MANUAL, 0);
    // Dua program memakai 50 dari 100, jadi proyek mengambil jatah program yang paling baru.
    game.order(0, Command::Program { program: 0, on: true });
    game.order(0, Command::Program { program: 2, on: true });
    game.world.set_trust(0, 70);
    start(&mut game, site);
    game.run(1);
    let console = game.world.panel(0, &[]).console.unwrap();
    assert_eq!(console.compute, [80, 100], "60 untuk proyek dan 20 untuk Logistik");
    assert_eq!(console.trust.unwrap()[1], -1, "manual +1, proyek −2");
    game.run(60);
    let left = countdown(&game, "count-project").unwrap().seconds;
    // Tiga pusat data lain hancur, tinggal 40: hitungannya berhenti, tetapi kepercayaan tetap turun.
    let centers = game.world.building_ids(0, Some(BuildingKind::DataCenter));
    for id in centers.into_iter().filter(|id| *id != site).take(3) {
        game.world.hurt_building(id, 1_000_000);
    }
    game.run(1);
    let trust = game.world.trust(0).unwrap();
    game.run(180);
    let item = countdown(&game, "count-project").unwrap();
    assert!(item.paused && left - item.seconds <= 2, "{left} lalu {}", item.seconds);
    assert_eq!(trust - game.world.trust(0).unwrap(), 3);
}

#[test]
fn zai_8_losing_the_data_center_ends_the_project() {
    let (mut game, site) = aligned(MANUAL, 0);
    start(&mut game, site);
    game.run(10);
    game.world.hurt_building(site, 1_000_000);
    let mut failed = false;
    for _ in 0..20 {
        game.world.step();
        failed |= game.world.events().iter().any(|event| matches!(event, Event::ProjectFailed { player: 0, .. }));
    }
    assert!(failed && countdown(&game, "count-project").is_none());
    assert!(game.world.trust(0).unwrap() > 60, "tanpa Insiden, karena kepercayaannya tidak jatuh");
    // Proyek baru bisa dimulai lagi di pusat data lain.
    let other = game.world.building_ids(0, Some(BuildingKind::DataCenter))[0];
    assert!(button(&game, other).unwrap().enabled);
}

#[test]
fn peta_6_a_countdown_does_not_reveal_an_unseen_capital() {
    let mut game = wide();
    game.world.enable_fog();
    game.run(2);
    let place = |player: u8| {
        let list = game.world.panel(player, &[]).countdowns;
        list.into_iter().find(|item| item.key == "count-land").unwrap().at
    };
    assert_eq!(place(0), game.world.city_center(0).map(|(x, y)| [x, y]));
    assert_eq!(place(1), None, "kota yang belum pernah dilihat tidak ditunjukkan");
}
