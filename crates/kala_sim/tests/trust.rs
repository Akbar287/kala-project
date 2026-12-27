#![allow(clippy::unwrap_used, reason = "test")]
//! Otonomi, kepercayaan publik, dan Insiden (`ZAI-5` sampai `ZAI-7`), diuji lewat laga sungguhan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Button, Command, Console, Cost, EntityId, Stance, Terrain, UnitClass};
use kala_sim::Event;

const MANUAL: u8 = 0;
const ASSISTED: u8 = 1;
const AUTONOMOUS: u8 = 2;

/// Pemain 0 di zaman 10 dengan sekian pusat data dan sekian lembaga.
fn future(mut game: Game, centers: i32, institutes: i32) -> Game {
    let plenty = Cost { food: 9000, wood: 9000, mineral: 9000, wealth: 9000, knowledge: 9000, energy: 90_000 };
    for player in 0..2 {
        game.world.grant(player, &plenty);
        game.world.set_age(player, 10);
    }
    for index in 0..centers {
        game.place(0, BuildingKind::DataCenter, 10 + index * 4, 10);
    }
    for index in 0..institutes {
        game.place(0, BuildingKind::SafetyInstitute, 10 + index * 4, 14);
    }
    game.run(1);
    game
}

fn console(game: &Game) -> Console {
    game.world.panel(0, &[]).console.unwrap()
}

/// Kepercayaan dan perubahannya per menit seperti di HUD.
fn trust(game: &Game) -> [i32; 2] {
    console(game).trust.unwrap()
}

fn control(game: &Game, key: &str) -> Button {
    console(game).controls.into_iter().find(|button| button.key == key).unwrap()
}

fn choose(game: &mut Game, level: u8) {
    game.order(0, Command::Autonomy { level });
}

#[test]
fn zai_5_autonomy_moves_public_trust() {
    for (level, key, rate) in
        [(MANUAL, "autonomy-manual", 1), (ASSISTED, "autonomy-assisted", -1), (AUTONOMOUS, "autonomy-autonomous", -4)]
    {
        let mut game = future(Game::rich(), 1, 0);
        assert_eq!(trust(&game), [70, 1], "mulai dari 70, dan manual sebelum memilih");
        if level != MANUAL {
            let button = control(&game, key);
            game.order(0, Command::from_hex(&button.command.unwrap()).unwrap());
        }
        game.run(1);
        assert_eq!((trust(&game)[1], control(&game, key).active), (rate, true));
        game.run(300);
        assert_eq!(trust(&game)[0], 70 + 5 * rate, "{key} setelah lima menit");
    }
    // Sebelum zaman 10 belum ada kepercayaan, dan perintahnya diabaikan.
    let mut game = Game::rich();
    game.world.set_age(0, 9);
    game.run(1);
    choose(&mut game, AUTONOMOUS);
    game.run(60);
    let early = console(&game);
    assert!(early.trust.is_none() && early.controls.is_empty());
    game.world.set_age(0, 10);
    game.run(1);
    assert_eq!(trust(&game), [70, 1]);
    // Tidak pernah melewati 100.
    game.run(35 * 60);
    assert_eq!(trust(&game)[0], 100);
}

#[test]
fn zai_5_autonomy_changes_at_most_twice_a_minute() {
    let mut game = future(Game::rich(), 1, 0);
    choose(&mut game, AUTONOMOUS);
    choose(&mut game, ASSISTED);
    assert!(control(&game, "autonomy-autonomous").active, "yang kedua terlalu cepat");
    let button = control(&game, "autonomy-manual");
    assert_eq!((button.enabled, button.reason), (false, Some("reason-autonomy-wait")));
    assert!((28..=30).contains(&button.seconds));
    game.run(30);
    choose(&mut game, ASSISTED);
    assert!(control(&game, "autonomy-assisted").active);
}

#[test]
fn zai_5_autonomy_speeds_production_and_strengthens_programs() {
    let run = |level: u8, program: bool| {
        let mut game = future(Game::rich(), 2, 0);
        let farm = game.place(0, BuildingKind::Farm, 26, 20);
        let hands = game.workers(0, 5, 26, 24);
        game.work(0, &hands, farm);
        if level != MANUAL {
            choose(&mut game, level);
        }
        if program {
            game.order(0, Command::Program { program: 0, on: true });
        }
        game.run(22);
        let barracks = game.place(0, BuildingKind::Barracks, 30, 26);
        let unit = game.world.data().unit_in_line(UnitClass::Inf, 10).unwrap();
        game.place(0, BuildingKind::House, 34, 20);
        game.order(0, Command::Train { building: barracks, unit });
        let mut ticks: i32 = 0;
        while !game.shown(0, barracks).queue.is_empty() {
            game.world.step();
            ticks += 1;
        }
        (game.shown(0, farm).output.unwrap().value, ticks)
    };
    let (food, train) = run(MANUAL, false);
    for (level, percent) in [(ASSISTED, 105), (AUTONOMOUS, 112)] {
        let (more, faster) = run(level, false);
        assert!((more * 100 / food - percent).abs() <= 1, "{more} dibanding {food}");
        assert!((train * 100 / faster - percent).abs() <= 2, "{faster} dibanding {train}");
    }
    // Logistik menambah 12%, dan pada tingkat otonom efeknya seperempat lebih besar.
    let (manual, _) = run(MANUAL, true);
    let (free, _) = run(AUTONOMOUS, true);
    assert!((manual * 100 / food - 112).abs() <= 1, "{manual} dibanding {food}");
    assert!((free * 100 / food - 127).abs() <= 1, "{free} dibanding {food}");
}

#[test]
fn zai_6_safety_institutes_raise_trust() {
    let game = future(Game::rich(), 2, 1);
    assert_eq!((trust(&game), console(&game).compute), ([70, 3], [15, 40]));
    let game = future(Game::rich(), 2, 2);
    assert_eq!((trust(&game), console(&game).compute), ([70, 5], [30, 40]));
    // Lembaga yang tidak kebagian komputasi tidak bekerja.
    let game = future(Game::rich(), 1, 2);
    assert_eq!((trust(&game)[1], console(&game).compute), (3, [15, 20]));
}

#[test]
fn zai_7_the_audit_raises_trust_once() {
    let mut game = future(Game::rich(), 1, 0);
    let university = game.place(0, BuildingKind::University, 26, 26);
    let audit = game.world.data().techs.iter().position(|tech| tech.id == "ai-audit").unwrap() as u8;
    assert!(game.world.researchable(0, BuildingKind::University).contains(&audit));
    game.order(0, Command::Research { building: university, tech: audit });
    game.run(50);
    let [value, rate] = trust(&game);
    assert!((80..=81).contains(&value) && rate == 1, "{value}, sekali saja dan bukan tiap menit");
}

#[test]
fn zai_7_incidents_come_in_a_fixed_order() {
    let mut game = future(Game::rich(), 3, 0);
    let swarm = game.world.data().unit_in_line(UnitClass::Air, 10).unwrap();
    let fleet: Vec<EntityId> = (0..6).map(|index| game.unit(swarm, 0, 24 + index, 34)).collect();
    game.world.enable_fog();
    choose(&mut game, AUTONOMOUS);
    let mut order = Vec::new();
    let mut low = i32::MAX;
    let mut astray = Vec::new();
    while order.len() < 4 {
        assert_eq!(
            console(&game).next_incident,
            Some(["incident-blackout", "incident-astray", "incident-exposed"][order.len() % 3])
        );
        let before = order.len();
        while order.len() == before {
            low = low.min(trust(&game)[0]);
            game.world.step();
            order.extend(game.world.events().iter().filter_map(|event| match event {
                Event::Incident { player: 0, what } => Some(what.id()),
                _ => None,
            }));
        }
        assert_eq!(trust(&game)[0], 45, "kembali ke 45");
        match order.len() {
            1 | 4 => {
                // Pusat data mati 30 detik.
                game.run(1);
                assert_eq!(console(&game).compute[1], 0);
                game.run(28);
                assert_eq!(console(&game).compute[1], 0);
                game.run(3);
                assert_eq!(console(&game).compute[1], 60);
            }
            2 => {
                // Sepersepuluh kawanan, paling sedikit satu, menjadi liar selama semenit.
                let lost = |game: &Game| {
                    fleet
                        .iter()
                        .filter(|id| game.world.owner(**id).is_some_and(|by| by != 0))
                        .copied()
                        .collect::<Vec<_>>()
                };
                astray = lost(&game);
                assert_eq!(astray.len(), 1);
                game.world.step();
                let stray = game.world.owner(astray[0]).unwrap();
                assert!((0..3).all(|player| game.world.is_foe(player, stray)), "memusuhi semua orang");
                game.run(61);
                assert!(lost(&game).is_empty() || game.world.owner(astray[0]).is_none());
            }
            _ => {
                // Peta terbuka bagi semua lawan selama 20 detik.
                game.run(1);
                let far = |game: &Game| game.world.sees(1, 21 * 1024, 21 * 1024);
                assert!(far(&game));
                game.run(21);
                assert!(!far(&game));
            }
        }
    }
    assert_eq!(order, ["incident-blackout", "incident-astray", "incident-exposed", "incident-blackout"]);
    assert_eq!(low, 25, "Insidennya datang tepat di 25");
    assert!(!astray.is_empty());
}

#[test]
fn zai_5_a_trusted_nation_starts_higher() {
    let game = future(Game::nation("(effect: Trust(once: 10))"), 1, 0);
    assert_eq!(trust(&game), [80, 1]);
    let game = future(Game::nation("(effect: Trust(per_minute: 2))"), 1, 0);
    assert_eq!(trust(&game), [70, 3]);
}

#[test]
fn zai_5_autonomous_units_look_after_themselves() {
    let run = |level: u8| {
        let mut game = future(Game::rich(), 1, 0);
        if level != MANUAL {
            choose(&mut game, level);
        }
        let tank = game.unit(game.world.data().unit_in_line(UnitClass::Cav, 10).unwrap(), 0, 50, 40);
        let crew = game.unit(game.world.data().unit_in_line(UnitClass::Inf, 10).unwrap(), 0, 50, 44);
        let foe = game.unit(game.world.data().unit_in_line(UnitClass::Inf, 10).unwrap(), 1, 53, 40);
        game.order(1, Command::Stance { units: vec![foe], stance: kala_data::Stance::HoldFire });
        for unit in [tank, crew] {
            let hp = game.hp(unit);
            game.world.hurt_unit(unit, hp * 8 / 10);
        }
        let before = [tank, crew].map(|unit| game.world.position(unit).unwrap().0);
        game.run(4);
        let after = [tank, crew].map(|unit| game.world.position(unit).unwrap().0);
        [0, 1].map(|index| before[index] - after[index] > 2 * 1024)
    };
    assert_eq!(run(MANUAL), [false, false]);
    assert_eq!(run(AUTONOMOUS), [true, false], "hanya unit otonom yang mundur sendiri");
}

#[test]
fn zai_5_some_native_robots_look_after_themselves_at_any_level() {
    let mut game = Game::nation_with(|text| {
        text.replace("class: Inf, ages: (4, 5),", "class: Inf, ages: (10, 10), knack: (selfguard: true),")
    });
    game = future(game, 1, 0);
    let robot = game.unit(game.kind("zzz_guard"), 0, 50, 40);
    let foe = game.unit(game.world.data().unit_in_line(UnitClass::Inf, 10).unwrap(), 1, 52, 40);
    game.order(1, Command::Stance { units: vec![foe], stance: kala_data::Stance::HoldFire });
    let hp = game.hp(robot);
    game.world.hurt_unit(robot, hp * 8 / 10);
    let before = game.world.position(robot).unwrap().0;
    game.run(5);
    assert!(before - game.world.position(robot).unwrap().0 > 2 * 1024);
}

#[test]
fn zai_7_drones_inside_a_carrier_do_not_go_astray() {
    let mut game = future(Game::rich(), 3, 0);
    for (x, y) in (0..96).flat_map(|y| (40..64).map(move |x| (x, y))) {
        let cell = game.world.map().cell(x, y).unwrap();
        game.world.set_terrain(cell, Terrain::Deep);
    }
    game.world.step();
    let swarm = game.world.data().unit_in_line(UnitClass::Air, 10).unwrap();
    let carrier = game.unit(game.kind("aircraft-carrier"), 0, 52, 50);
    let outside = game.unit(swarm, 0, 30, 34);
    let inside = game.unit(swarm, 0, 46, 48);
    game.order(0, Command::Board { units: vec![inside], into: carrier, queued: false });
    game.run(14);
    assert_eq!(game.world.guests_of(carrier), [inside]);
    // Insiden kedua membuat drone lepas kendali. Yang paling baru dipilih dulu, tetapi yang ini sedang di kapal.
    (0..2).for_each(|_| game.world.cause_incident(0));
    assert_eq!(game.world.owner(inside), Some(0));
    assert_ne!(game.world.owner(outside), Some(0));
}

#[test]
fn zai_7_hunters_of_a_lost_drone_get_new_orders() {
    // Yang dikejar menjadi milik pihak liar, yang tetap musuh, jadi serangannya dilanjutkan.
    let mut game = future(Game::rich(), 3, 0);
    let swarm = game.world.data().unit_in_line(UnitClass::Air, 10).unwrap();
    let prey = game.unit(swarm, 0, 40, 40);
    game.order(0, Command::Stance { units: vec![prey], stance: Stance::HoldFire });
    let hunter = game.unit(game.kind("drone-operator"), 1, 44, 40);
    game.order(1, Command::Attack { units: vec![hunter], target: prey, queued: false });
    game.run(1);
    (0..2).for_each(|_| game.world.cause_incident(0));
    let before = game.hp(prey);
    assert!(before > 0);
    game.run(8);
    assert!(game.hp(prey) < before, "pengejarnya diam saja");
}
