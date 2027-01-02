#![allow(clippy::unwrap_used)]
//! Test aturan bot §9.

use kala_bot::Bot;
use kala_data::{
    BotLevel, BuildingKind, Command, Cost, GameData, Lineup, PlayerCommand, Resource, Scenario, UnitClass,
};
use kala_sim::{Survey, World};

struct Match {
    world: World,
    bots: Vec<Bot>,
    log: Vec<PlayerCommand>,
}

fn start(seed: u64, players: u8, bots: impl IntoIterator<Item = u8>) -> Match {
    let data = GameData::shipped();
    let world = World::new(
        &data,
        &Scenario::Match {
            seed,
            size: 0,
            kind: 0,
            players,
            ages: [1, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = bots.into_iter().map(|player| Bot::new(data.bot("easy"), seed, player)).collect();
    Match { world, bots, log: Vec::new() }
}

impl Match {
    fn run(&mut self, first: u8, ticks: u32) {
        for _ in 0..ticks {
            for (index, bot) in self.bots.iter_mut().enumerate() {
                if let Some(command) = bot.act(&self.world.view(first + index as u8)) {
                    self.log.push(command.clone());
                    self.world.queue(command);
                }
            }
            self.world.step();
        }
    }
}

#[test]
fn bot_1_view_holds_only_what_the_player_sees() {
    let game = start(5, 2, []);
    let mut survey = Survey::default();
    game.world.view(0).survey(&mut survey);
    assert_eq!((survey.units.len(), survey.buildings.len()), (7, 1));
    assert!(survey.enemies.is_empty() && survey.enemy_buildings.is_empty());
}

#[test]
fn bot_3_keeps_to_its_command_allowance() {
    let mut game = start(5, 2, [0, 1]);
    game.run(0, 3000);
    for player in 0..2 {
        let ticks: Vec<u32> = game.log.iter().filter(|order| order.player == player).map(|order| order.tick).collect();
        assert!(ticks.len() > 30, "hanya {} perintah", ticks.len());
        for minute in 0..5 {
            let count = ticks.iter().filter(|tick| (minute * 600..(minute + 1) * 600).contains(*tick)).count();
            // Jatah 40 per menit, ditambah tabungan paling banyak tiga perintah.
            assert!(count <= 43, "{count} perintah di menit {minute}");
        }
    }
}

#[test]
fn bot_3_same_seed_gives_the_same_match() {
    let hash = || {
        let mut game = start(11, 2, [0, 1]);
        game.run(0, 2500);
        game.world.state_hash()
    };
    assert_eq!(hash(), hash());
}

#[test]
fn bot_2_builds_an_economy_and_reaches_the_third_age() {
    let mut game = start(8, 2, [0]);
    // Lawannya diam, jadi yang diuji hanya ekonominya.
    game.run(0, 9 * 600);
    let me = game.world.player(0);
    assert!(me.workers() >= 20, "{} pekerja", me.workers());
    assert!(me.age() >= 3, "masih zaman {}", me.age());
}

/// Kota kedua menunggu ekonominya siap dan harganya terbayar saat itu juga. Bot yang menabung untuk kota
/// kalah jumlah.
#[test]
fn bot_2_founds_a_second_city_only_when_it_can_afford_one() {
    let data = GameData::shipped();
    let level = data.bot("hard");
    let gift = |amount: i32| Cost { wood: amount, mineral: amount, ..Cost::default() };
    // Zaman, pekerja, dan menit saat kota kedua dipesan.
    let founded = |gift: Cost| {
        let mut game = start(8, 2, []);
        game.bots.push(Bot::new(level, 8, 0));
        let founds =
            |order: &PlayerCommand| matches!(order.command, Command::Build { kind: BuildingKind::TownCenter, .. });
        for minute in 0..20 {
            game.world.grant(0, &gift);
            for _ in 0..600 {
                let (age, workers) = (game.world.player(0).age(), game.world.player(0).workers());
                game.run(0, 1);
                if game.log.iter().any(founds) {
                    return Some((age, workers, minute));
                }
            }
        }
        None
    };
    assert_eq!(founded(gift(0)), None, "menabung untuk kota dan menghentikan pasukannya");
    let (age, workers, minute) = founded(gift(300)).expect("yang mampu mendirikan kota kedua");
    let wanted = level.workers[usize::from(age) - 1];
    assert!(age >= level.city.age, "menit {minute} masih zaman {age}");
    assert!(workers * 100 >= wanted * level.city.workers, "menit {minute} baru {workers} dari {wanted} pekerja");
}

#[test]
fn bot_2_defeats_an_opponent_who_does_nothing() {
    let mut game = start(3, 2, [0]);
    for _ in 0..30 {
        game.run(0, 600);
        if game.world.winner().is_some() {
            break;
        }
    }
    assert_eq!(game.world.winner(), Some(0));
}

#[test]
fn bot_2_answers_cavalry_with_spears() {
    let trained = |enemy: Option<UnitClass>| {
        let mut game = start(8, 2, [0]);
        game.world.set_age(0, 3);
        game.world.set_age(1, 3);
        let (x, y) = game.world.city_center(0).unwrap();
        // Gerobak suplai menjaga mereka dari atrisi di wilayah lawan (`EKO-18`).
        let wagon = game.world.data().units.iter().position(|unit| unit.supply > 0).unwrap() as u8;
        if enemy.is_some() {
            game.world.spawn(wagon, 1, x, y + 14 * 1024);
        }
        for index in 0..12 {
            if let Some(kind) = enemy.and_then(|class| game.world.data().unit_in_line(class, 3)) {
                let id = game.world.spawn(kind, 1, x + 1024 * (index - 6), y + 9 * 1024);
                // Hanya dipamerkan, supaya kotanya tidak jatuh.
                let units = id.into_iter().collect();
                let command = Command::Stance { units, stance: kala_data::Stance::HoldFire };
                game.world.queue(PlayerCommand { tick: 1, player: 1, seq: index as u32, command });
            }
        }
        game.run(0, 6 * 600);
        let count = |class| {
            let units = game.log.iter().filter(|order| match order.command {
                Command::Train { unit, .. } => game.world.data().units[usize::from(unit)].class == class,
                _ => false,
            });
            units.count()
        };
        (count(UnitClass::Acv), count(UnitClass::Inf))
    };
    let (spears, swords) = trained(Some(UnitClass::Cav));
    let (usual, _) = trained(None);
    assert!(spears > usual || spears > swords, "tombak {spears}, pedang {swords}, biasanya {usual}");
}

#[test]
fn bot_4_style_comes_from_data() {
    let spears = |army: [(UnitClass, i32); 2]| {
        let level = BotLevel { army: army.to_vec(), ..GameData::shipped().bot("easy").clone() };
        let mut game = start(8, 2, []);
        game.bots.push(Bot::new(&level, 8, 0));
        // Di menit awal hampir semuanya masuk ke ekonomi, jadi dilihat sampai pasukannya terbentuk.
        game.run(0, 14 * 600);
        let trained = game.log.iter().filter(|order| match order.command {
            Command::Train { unit, .. } => game.world.data().units[usize::from(unit)].class == UnitClass::Acv,
            _ => false,
        });
        trained.count()
    };
    let (many, few) =
        (spears([(UnitClass::Acv, 90), (UnitClass::Inf, 10)]), spears([(UnitClass::Acv, 10), (UnitClass::Inf, 90)]));
    assert!(many > few * 2, "tombak {many} lawan {few}");
}

/// `TMP-7`: infanteri yang kalah jumlah berlindung di Balai Kota, lalu keluar setelah aman.
#[test]
fn bot_2_shelters_infantry_when_outnumbered() {
    let mut game = start(8, 2, [0]);
    game.world.set_age(0, 3);
    game.world.set_age(1, 3);
    let (x, y) = game.world.city_center(0).unwrap();
    let sword = game.world.data().unit_in_line(UnitClass::Inf, 3).unwrap();
    let horse = game.world.data().unit_in_line(UnitClass::Cav, 3).unwrap();
    let ours: Vec<_> = (0..4).filter_map(|i| game.world.spawn(sword, 0, x + 1024 * (i - 2), y + 4 * 1024)).collect();
    let raiders: Vec<_> =
        (0..16).filter_map(|i| game.world.spawn(horse, 1, x + 1024 * (i - 8), y + 12 * 1024)).collect();
    let stance = Command::Stance { units: raiders.clone(), stance: kala_data::Stance::HoldFire };
    game.world.queue(PlayerCommand { tick: 1, player: 1, seq: 0, command: stance });
    game.run(0, 400);
    let hall = game.world.building_ids(0, Some(kala_data::BuildingKind::TownCenter))[0];
    assert!(!game.world.guests_of(hall).is_empty(), "infanteri tetap di luar");

    for raider in raiders {
        game.world.despawn(raider);
    }
    game.run(0, 400);
    assert!(game.world.guests_of(hall).is_empty(), "infanteri tidak keluar lagi");
    assert!(ours.iter().any(|id| game.world.position(*id).is_some()));
}

/// `ZMN-5`: laga yang dimulai di Zaman Industri memakai energi, pabrik, dan unit zaman itu.
#[test]
fn bot_2_uses_energy_and_factories_in_late_ages() {
    let data = GameData::shipped();
    let world = World::new(
        &data,
        &Scenario::Match {
            seed: 8,
            size: 0,
            kind: 0,
            players: 2,
            ages: [7, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = vec![Bot::new(data.bot("easy"), 8, 0)];
    let mut game = Match { world, bots, log: Vec::new() };
    game.run(0, 14 * 600);
    let built = |wanted: &[BuildingKind]| {
        game.log.iter().any(|order| matches!(order.command, Command::Build { kind, .. } if wanted.contains(&kind)))
    };
    let income = game.world.player(0).income()[Resource::Energy as usize];
    assert!(income > 0 || game.world.player(0).age() > 7, "energi {income} per menit");
    assert!(built(&[BuildingKind::EnergyWell, BuildingKind::HydroPlant, BuildingKind::GeothermalPlant]));
    assert!(built(&[BuildingKind::Factory]) && built(&[BuildingKind::Hospital]) && built(&[BuildingKind::Fortress]));
    let modern = game.log.iter().any(|order| match order.command {
        Command::Train { unit, .. } => data.units[usize::from(unit)].age >= 7,
        _ => false,
    });
    assert!(modern, "tidak ada unit Zaman Industri");
}

/// `UJI-4`: bot ekonomi mencapai Zaman Pertengahan tepat waktu tanpa pernah menyerang.
/// Sepuluh zaman dan 20 seed diukur `cargo xtask tempo`.
#[test]
fn uji_4_saving_bot_keeps_the_pace_of_table_3_1() {
    let data = GameData::shipped();
    let level = data.bots.iter().find(|bot| !bot.savings.is_empty()).expect("ada bot ekonomi");
    assert!(level.hidden, "bot ekonomi tidak ditawarkan di menu");
    let mut game = start(3, 2, []);
    game.bots.push(Bot::new(level, 3, 0));
    for (age, minute) in [(2_u8, 3_u32), (3, 7), (4, 11)] {
        while game.world.player(0).age() < age {
            game.run(0, 10);
            assert!(game.world.tick() * 100 <= minute * 600 * 115, "zaman {age} terlambat");
        }
        assert!(game.world.tick() * 100 >= minute * 600 * 85, "zaman {age} terlalu cepat");
    }
    assert!(!game.log.iter().any(|order| matches!(order.command, Command::Move { attack: true, .. })));
}

/// Hewan buruan cepat habis, jadi pangan zaman lanjut harus datang dari ladang.
#[test]
fn bot_2_late_start_never_runs_out_of_food_income() {
    let data = GameData::shipped();
    let world = World::new(
        &data,
        &Scenario::Match {
            seed: 3,
            size: 0,
            kind: 0,
            players: 2,
            ages: [7, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let mut game = Match { world, bots: vec![Bot::new(data.bot("easy"), 3, 0)], log: Vec::new() };
    let mut hungry = 0;
    for second in 0..10 * 60 {
        game.run(0, 10);
        let income = game.world.player(0).income()[Resource::Food as usize];
        hungry += u32::from(second >= 4 * 60 && income < 300);
    }
    assert!(hungry <= 20, "{hungry} detik dengan pangan di bawah 300 per menit");
}

/// Laga yang dimulai dari zaman akhir memberi puluhan pekerja sekaligus. Mereka tidak boleh berdiri diam.
#[test]
fn bot_2_late_start_puts_its_workers_to_work() {
    let data = GameData::shipped();
    for (seed, age) in [(1, 8), (2, 8), (3, 10), (4, 10), (5, 6)] {
        let world = World::new(
            &data,
            &Scenario::Match {
                seed,
                size: 0,
                kind: 0,
                players: 2,
                ages: [age, 10],
                nations: Lineup::GENERIC,
                crisis: false,
                income: Scenario::EVEN,
                teams: Scenario::FREE,
            },
        );
        let mut game = Match { world, bots: vec![Bot::new(data.bot("easy"), seed, 0)], log: Vec::new() };
        game.run(0, 75 * 10);
        let (idle, all) = (game.world.idle_workers(0).len(), game.world.player(0).workers() as usize);
        assert!(idle * 4 <= all, "seed {seed} zaman {age}: {idle} dari {all} pekerja menganggur setelah 75 detik");
    }
}

#[test]
fn bot_2_repairs_a_crippled_town_center() {
    let mut game = start(5, 2, [0]);
    game.run(0, 1200);
    let city = game.world.building_ids(0, Some(BuildingKind::TownCenter))[0];
    game.world.hurt_building(city, 100_000);
    assert_eq!(game.world.building_health(city), Some(0));
    game.run(0, 900);
    let percent = game.world.building_health(city).unwrap();
    assert!(percent > 60, "HP {percent}% setelah 90 detik");
}
