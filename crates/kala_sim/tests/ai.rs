#![allow(clippy::unwrap_used, reason = "test")]
//! Komputasi dan program AI (`ZAI-1` sampai `ZAI-3`), diuji lewat laga sungguhan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Button, Command, Console, Cost, EntityId, Resource, SiteRefusal, UnitClass};

/// Semua pemain di zaman 10 dengan stok ini.
fn future(mut game: Game, energy: i32) -> Game {
    let plenty = Cost { food: 9000, wood: 9000, mineral: 9000, wealth: 9000, knowledge: 9000, energy };
    for player in 0..3 {
        game.world.grant(player, &plenty);
        game.world.set_age(player, 10);
    }
    game
}

/// Pusat data berjejer di wilayah pemain 0.
fn centers(game: &mut Game, count: i32) -> Vec<EntityId> {
    let sites: Vec<EntityId> =
        (0..count).map(|index| game.place(0, BuildingKind::DataCenter, 10 + index * 4, 10)).collect();
    game.run(1);
    sites
}

fn console(game: &Game) -> Console {
    game.world.panel(0, &[]).console.unwrap()
}

fn compute(game: &Game) -> [i32; 2] {
    console(game).compute
}

fn program(game: &Game, key: &str) -> Button {
    let list = console(game).programs;
    let found = list.iter().find(|button| button.key == key);
    found
        .unwrap_or_else(|| panic!("{key} tidak ada di {:?}", list.iter().map(|it| &it.key).collect::<Vec<_>>()))
        .clone()
}

/// Menekan tombol program seperti dari HUD.
fn press(game: &mut Game, key: &str) {
    let command = Command::from_hex(&program(game, key).command.unwrap()).unwrap();
    game.order(0, command);
}

/// Menyalakan program lalu menunggu sampai ia bekerja.
fn boot(game: &mut Game, key: &str) {
    press(game, key);
    game.run(21);
    assert!(program(game, key).active, "{key} belum menyala");
}

fn off(game: &Game, sites: &[EntityId]) -> Vec<bool> {
    sites.iter().map(|id| game.shown(0, *id).dark).collect()
}

#[test]
fn zai_1_data_centers_turn_energy_into_compute() {
    let mut game = future(Game::rich(), 602);
    let sites = centers(&mut game, 3);
    assert_eq!(compute(&game), [0, 60]);
    assert_eq!(console(&game).energy, 180, "60 Energi per menit untuk tiap pusat data");
    let before = game.stock(0, Resource::Energy);
    game.run(60);
    assert_eq!(before - game.stock(0, Resource::Energy), 180);
    // Energi yang kurang mematikan yang paling baru lebih dulu.
    let mut seen = Vec::new();
    for _ in 0..240 {
        game.run(1);
        let now = off(&game, &sites);
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert_eq!(seen.first(), Some(&vec![false, false, false]));
    assert_eq!(seen.get(1), Some(&vec![false, false, true]), "yang terbaru mati duluan: {seen:?}");
    assert_eq!(seen.last(), Some(&vec![true, true, true]));
    assert_eq!(compute(&game), [0, 0]);
    // Begitu ada Energi lagi, semuanya menyala.
    game.world.grant(0, &Cost { energy: 500, ..Cost::default() });
    game.run(2);
    assert_eq!((off(&game, &sites), compute(&game)), (vec![false; 3], [0, 60]));

    // Di zaman 9 komputasinya separuh, dan belum memakai Energi karena belum ada yang dijalankan.
    let mut game = Game::rich();
    game.world.set_age(0, 9);
    centers(&mut game, 2);
    assert_eq!((compute(&game), console(&game).energy), ([0, 20], 0));
    assert!(console(&game).programs.is_empty(), "program baru terbuka di zaman 10");
    // Sebelum zaman 9 panelnya tidak ada.
    assert!(game.world.panel(1, &[]).console.is_none());
}

#[test]
fn zai_1_one_center_per_city_and_one_more() {
    let mut game = future(Game::rich(), 5000);
    let crew = game.workers(0, 5, 24, 24);
    let build = |game: &mut Game, x: i32| {
        let before = game.world.building_ids(0, Some(BuildingKind::DataCenter)).len();
        let (x, y) = (x as u16, 10);
        let kind = BuildingKind::DataCenter;
        game.order(0, Command::Build { units: crew.clone(), kind, x, y, queued: false });
        game.world.building_ids(0, Some(kind)).len() > before
    };
    assert_eq!([build(&mut game, 10), build(&mut game, 14), build(&mut game, 18)], [true, true, false]);
    assert_eq!(game.world.site_refusal(0, BuildingKind::DataCenter, 18, 10), Some(SiteRefusal::Limit));
    let tools = game.world.panel(0, &crew).buttons;
    let button = tools.iter().find(|button| button.key == "building-data-center").unwrap();
    assert_eq!((button.enabled, button.reason), (false, Some("reason-limit")));
    // Lembaga Keselamatan paling banyak dua.
    let institute = BuildingKind::SafetyInstitute;
    game.place(0, institute, 26, 26);
    assert_eq!(game.world.site_refusal(0, institute, 30, 26), None);
    game.place(0, institute, 30, 26);
    assert_eq!(game.world.site_refusal(0, institute, 26, 30), Some(SiteRefusal::Limit));
}

#[test]
fn zai_2_three_programs_that_take_time_to_start() {
    let mut game = future(Game::rich(), 9000);
    let sites = centers(&mut game, 5);
    let keys: Vec<String> = console(&game).programs.iter().map(|button| button.key.clone()).collect();
    assert_eq!(
        keys,
        ["logistics", "foresight", "auto-research", "cyber-shield", "cyber-strike", "swarm-command"]
            .map(|id| format!("program-{id}"))
    );
    let price = |key: &str| program(&game, key).cost.first().map(|cost| (cost.id, cost.value));
    assert_eq!(price("program-logistics"), Some(("compute", 20)));
    assert_eq!(price("program-auto-research"), Some(("compute", 30)));

    press(&mut game, "program-logistics");
    let button = program(&game, "program-logistics");
    assert!(!button.active && (18..=20).contains(&button.seconds), "menyala dalam {} detik", button.seconds);
    assert_eq!(compute(&game), [20, 100], "komputasinya terpakai sejak dinyalakan");
    game.run(20);
    assert!(program(&game, "program-logistics").active);
    press(&mut game, "program-foresight");
    press(&mut game, "program-cyber-shield");
    let fourth = program(&game, "program-auto-research");
    assert_eq!((fourth.enabled, fourth.reason), (false, Some("reason-program-slots")));
    // Perintah yang tidak lewat tombol juga ditolak.
    game.order(0, Command::Program { program: 2, on: true });
    assert_eq!(compute(&game)[0], 55);
    // Mematikan seketika.
    press(&mut game, "program-foresight");
    assert_eq!(compute(&game)[0], 35);
    assert!(!program(&game, "program-foresight").active);
    press(&mut game, "program-auto-research");
    assert_eq!(compute(&game)[0], 65);

    // Pusat data yang hilang mematikan program yang paling baru dinyalakan.
    game.world.hurt_building(sites[0], 100_000);
    game.world.hurt_building(sites[1], 100_000);
    game.run(1);
    assert_eq!(compute(&game), [35, 60]);
    let running = |game: &Game| {
        let on = console(game).programs.into_iter().filter(|button| button.verb == "action-program-stop");
        on.map(|button| button.key).collect::<Vec<_>>()
    };
    assert_eq!(running(&game), ["program-logistics", "program-cyber-shield"]);
    let short = program(&game, "program-auto-research");
    assert_eq!((short.enabled, short.reason), (false, Some("reason-compute")));
}

#[test]
fn zai_2_logistics_gathers_more_and_finds_work() {
    let run = |on: bool| {
        let mut game = future(Game::rich(), 9000);
        centers(&mut game, 1);
        let farm = game.place(0, BuildingKind::Farm, 26, 20);
        let hands = game.workers(0, 5, 26, 24);
        let idle = game.workers(0, 3, 24, 28);
        let spare = game.place(0, BuildingKind::Farm, 30, 26);
        game.work(0, &hands, farm);
        if on {
            boot(&mut game, "program-logistics");
        } else {
            game.run(21);
        }
        game.run(20);
        (game.shown(0, farm).output.unwrap().value, game.shown(0, spare).staff.unwrap()[0], idle.len() as i32)
    };
    let ((plain, unstaffed, _), (faster, staffed, idle)) = (run(false), run(true));
    assert!((faster * 100 / plain - 112).abs() <= 1, "{faster} dibanding {plain}");
    assert_eq!((unstaffed, staffed), (0, idle), "pekerja yang menganggur mencari kerja sendiri");
}

#[test]
fn zai_2_automatic_research_is_a_quarter_faster() {
    let run = |on: bool| {
        let mut game = future(Game::rich(), 9000);
        centers(&mut game, 2);
        let university = game.place(0, BuildingKind::University, 26, 26);
        let tech = game.world.researchable(0, BuildingKind::University)[0];
        if on {
            boot(&mut game, "program-auto-research");
        }
        game.order(0, Command::Research { building: university, tech });
        let mut ticks: i32 = 0;
        while !game.shown(0, university).queue.is_empty() {
            game.world.step();
            ticks += 1;
        }
        ticks
    };
    let (plain, faster) = (run(false), run(true));
    assert!((faster * 100 / plain - 75).abs() <= 1, "{faster} dari {plain}");
}

#[test]
fn zai_3_swarms_need_compute() {
    let mut game = future(Game::rich(), 9000);
    let base = game.place(0, BuildingKind::AirBase, 26, 26);
    for x in 0..4 {
        game.place(0, BuildingKind::House, 6 + x * 3, 30);
    }
    let swarm = game.world.data().unit_in_line(UnitClass::Air, 10).unwrap();
    let train = |game: &Game| {
        let buttons = game.world.panel(0, &[base]).buttons;
        let button = buttons.into_iter().find(|it| it.key == "unit-drone-swarm" && it.verb == "action-train");
        button.map(|it| (it.enabled, it.reason))
    };
    assert_eq!(train(&game), Some((false, Some("reason-compute"))));
    let sites = centers(&mut game, 2);
    assert_eq!(train(&game), Some((true, None)));
    let fleet: Vec<EntityId> = (0..8).map(|x| game.unit(swarm, 0, 30 + x, 36)).collect();
    game.run(1);
    assert_eq!((compute(&game), console(&game).swarms), ([40, 40], [8, 8]));
    assert_eq!(train(&game), Some((false, Some("reason-swarm-limit"))));
    // Pusat data hilang: separuh kawanan yang paling baru mendarat dan berhenti bertempur.
    game.world.hurt_building(sites[1], 100_000);
    game.run(1);
    let down = |game: &Game| fleet.iter().filter(|id| game.shown(0, **id).down > 0).count();
    assert_eq!((compute(&game), down(&game)), ([20, 20], 4));
    assert_eq!((game.shown(0, fleet[0]).down, game.shown(0, fleet[7]).down), (0, 1));
    let here = game.world.position(fleet[7]).unwrap();
    let away = Command::Move { units: fleet.clone(), x: 60 * 1024, y: 40 * 1024, attack: false, queued: false };
    game.order(0, away);
    game.run(3);
    let moved = |id: EntityId| {
        let now = game.world.position(id).unwrap();
        (now.0 - here.0).abs() + (now.1 - here.1).abs() > 2048
    };
    assert!(moved(fleet[0]) && !moved(fleet[7]), "yang mendarat tidak bisa pergi");
}

#[test]
fn zai_2_swarm_command_makes_room_for_more() {
    let mut game = future(Game::rich(), 9000);
    centers(&mut game, 4);
    let swarm = game.world.data().unit_in_line(UnitClass::Air, 10).unwrap();
    let before = game.world.unit_cost(0, swarm);
    boot(&mut game, "program-swarm-command");
    assert_eq!(console(&game).swarms, [0, 12]);
    let now = game.world.unit_cost(0, swarm);
    assert!((now.wealth * 100 / before.wealth - 80).abs() <= 1, "{} dari {}", now.wealth, before.wealth);
    // Unit lain tidak ikut lebih murah.
    let tank = game.world.data().unit_in_line(UnitClass::Cav, 10).unwrap();
    let price = game.world.unit_cost(0, tank);
    press(&mut game, "program-swarm-command");
    assert_eq!(game.world.unit_cost(0, tank), price);
}

#[test]
fn zai_2_foresight_remembers_the_enemy() {
    let mut game = future(Game::rich(), 9000);
    game.world.enable_fog();
    centers(&mut game, 1);
    let guard = game.unit(game.kind("scout"), 0, 40, 40);
    let tank = game.unit(game.world.data().unit_in_line(UnitClass::Cav, 10).unwrap(), 1, 46, 40);
    game.order(1, Command::Stance { units: vec![tank], stance: kala_data::Stance::HoldFire });
    boot(&mut game, "program-foresight");
    assert!(game.world.traces(0).is_empty(), "yang terlihat tidak perlu diingat");
    let last = game.world.position(tank).unwrap();
    let away = Command::Move { units: vec![tank], x: 80 * 1024, y: 40 * 1024, attack: false, queued: false };
    game.order(1, away);
    let mut remembered = 0;
    for _ in 0..40 {
        game.run(1);
        let traces = game.world.traces(0);
        if let [trace] = traces[..] {
            remembered += 1;
            assert_eq!((trace.owner, trace.kind), (1, game.world.kind_of(tank).unwrap()));
            assert!(trace.at.0 > last.0 && trace.face.0 > 100, "arah jalannya ke timur: {trace:?}");
        }
    }
    assert!((14..=16).contains(&remembered), "terlihat {remembered} detik");
    let _ = guard;
    // Tanpa program tidak ada yang diingat.
    assert!(game.world.traces(1).is_empty());
}

/// Bangsa uji dengan program ini.
fn native(program: &str) -> Game {
    let game = Game::nation_with(|text| {
        let text = text.replace("level: C", "level: A").replace("shared_heritage: None,", &format!(
            "shared_heritage: None, program: Some((id: \"zzz_mind\", {program})),
             extras: [(effect: Gather(resource: Wealth, building: Some(RareGood), percent: 1)), (effect: Gather(resource: Wealth, building: Some(RareGood), percent: 1))],"
        ));
        // Tingkat A butuh isi minimal yang tidak berpengaruh di sini.
        let units = (0..4).map(|n| format!("(id: \"zzz_more{n}\", class: Inf, ages: (2, 2), rig: \"human\", parts: [], status: Draft, sources: []),"));
        let heroes = (0..2).map(|n| {
            format!("(id: \"zzz_hero{n}\", role: Builder, age: 9, died: Some(1364), status: Draft, sources: []),")
        });
        let sites = ["Trench", "Wall"].map(|kind| {
            format!(
                "(id: \"zzz_site_{}\", replaces: {kind}, recipe: \"hall\", status: Draft, sources: []),",
                kind.to_lowercase()
            )
        });
        text.replace("units: [", &format!("units: [{}", units.collect::<String>()))
            .replace("heroes: [", &format!("heroes: [{}", heroes.collect::<String>()))
            .replace("goods: [", &format!("buildings: [{}], goods: [(id: \"zzz_pot\", category: Military, age: 10, status: Draft, sources: []), ", sites.concat()))
    });
    future(game, 9000)
}

#[test]
fn zai_2_a_nation_brings_its_own_program() {
    let mut game = native("compute: 20, effects: [Gather(resource: Food, building: Some(Farm), percent: 50)]");
    centers(&mut game, 1);
    assert_eq!(console(&game).programs.len(), 7);
    let farm = game.place(0, BuildingKind::Farm, 26, 20);
    let hands = game.workers(0, 5, 26, 24);
    game.work(0, &hands, farm);
    game.run(10);
    let before = game.shown(0, farm).output.unwrap().value;
    boot(&mut game, "zzz_mind");
    let after = game.shown(0, farm).output.unwrap().value;
    assert!((after * 100 / before - 150).abs() <= 2, "{after} dari {before}");
    // Lawannya tidak punya.
    game.place(1, BuildingKind::DataCenter, 62, 62);
    game.run(1);
    assert_eq!(game.world.panel(1, &[]).console.unwrap().programs.len(), 6);
}

#[test]
fn zai_2_native_backup_keeps_programs_running() {
    let run = |program: &str| {
        let mut game = native(program);
        let sites = centers(&mut game, 2);
        boot(&mut game, "zzz_mind");
        boot(&mut game, "program-logistics");
        game.world.hurt_building(sites[1], 100_000);
        let mut seconds = 0;
        while program_is_on(&game, "program-logistics") && seconds < 100 {
            game.run(1);
            seconds += 1;
        }
        seconds
    };
    fn program_is_on(game: &Game, key: &str) -> bool {
        program(game, key).active
    }
    assert!(run("compute: 20, effects: [Gather(percent: 1)]") <= 2);
    let kept = run("compute: 20, skill: Some(Backup(seconds: 60))");
    assert!((58..=62).contains(&kept), "bertahan {kept} detik");
}

#[test]
fn zai_2_native_programs_that_grow_rent_and_pay() {
    // Kaizen: tambah satu persen tiap menit.
    let mut game = native("compute: 20, grows: 3, effects: [Gather(resource: Food, percent: 10)]");
    centers(&mut game, 1);
    let farm = game.place(0, BuildingKind::Farm, 26, 20);
    let hands = game.workers(0, 5, 26, 24);
    game.work(0, &hands, farm);
    game.run(10);
    let base = game.shown(0, farm).output.unwrap().value;
    boot(&mut game, "zzz_mind");
    let mut shares = Vec::new();
    for _ in 0..5 {
        shares.push((game.shown(0, farm).output.unwrap().value * 100 + base / 2) / base);
        game.run(60);
    }
    assert_eq!(shares, [100, 110, 120, 130, 130]);

    // Modal Ventura: membayar untuk komputasi sewaan selama dua menit.
    let mut game = native("compute: 0, lasts: 120, price: (wealth: 1000), skill: Some(Lease(compute: 20))");
    centers(&mut game, 1);
    let wealth = game.stock(0, Resource::Wealth);
    press(&mut game, "zzz_mind");
    assert!(wealth - game.stock(0, Resource::Wealth) >= 990);
    game.run(21);
    assert_eq!(compute(&game), [0, 40]);
    game.run(120);
    assert_eq!(compute(&game), [0, 20], "sewanya habis");

    // Milpa Cerdas: Ladang juga memberi Kekayaan.
    let mut game = native("compute: 20, skill: Some(Byproduct(building: Farm, resource: Wealth, percent: 20))");
    centers(&mut game, 1);
    let farm = game.place(0, BuildingKind::Farm, 26, 20);
    let hands = game.workers(0, 5, 26, 24);
    game.work(0, &hands, farm);
    game.run(10);
    let before = game.income(0, Resource::Wealth);
    boot(&mut game, "zzz_mind");
    game.run(2);
    let gain = game.income(0, Resource::Wealth) - before;
    let food = game.shown(0, farm).output.unwrap().value;
    assert!((gain * 100 / food - 20).abs() <= 1, "{gain} dari {food}");

    // Perpustakaan Hidup: riset yang dimiliki lawan lebih murah.
    let mut game = native("compute: 20, skill: Some(Library(percent: 15))");
    centers(&mut game, 1);
    let tech = game.world.researchable(0, BuildingKind::University)[0];
    game.world.learn(1, tech);
    let before = game.world.research_cost(0, tech).total();
    let other = game.world.research_cost(0, tech + 1).total();
    boot(&mut game, "zzz_mind");
    assert!((game.world.research_cost(0, tech).total() * 100 / before - 85).abs() <= 1);
    assert_eq!(game.world.research_cost(0, tech + 1).total(), other);

    // Bengkel Renaisans: tiga riset selesai memberi satu unit otonom.
    let mut game = native("compute: 20, skill: Some(Workshop(every: 3))");
    centers(&mut game, 1);
    boot(&mut game, "zzz_mind");
    let university = game.place(0, BuildingKind::University, 26, 26);
    let tank = game.world.data().unit_in_line(UnitClass::Cav, 10).unwrap();
    let tanks = |game: &Game| game.world.ids().into_iter().filter(|id| game.world.kind_of(*id) == Some(tank)).count();
    let mut counts = Vec::new();
    for _ in 0..4 {
        let tech = game.world.researchable(0, BuildingKind::University)[0];
        game.order(0, Command::Research { building: university, tech });
        game.run(60);
        counts.push(tanks(&game));
    }
    assert_eq!(counts, [0, 0, 1, 1]);
}

#[test]
fn zai_2_native_convoy_and_forecast() {
    // Komando Bergerak: pusat data yang sedang berjalan masih memberi separuh komputasinya.
    let mut game = native("compute: 20, skill: Some(Convoy(percent: 50))");
    let sites = centers(&mut game, 2);
    boot(&mut game, "zzz_mind");
    assert_eq!(compute(&game), [20, 40]);
    let pack = game.world.panel(0, &[sites[1]]).buttons.into_iter().find(|it| it.verb == "action-pack").unwrap();
    game.order(0, Command::from_hex(&pack.command.unwrap()).unwrap());
    game.run(22);
    assert_eq!(game.world.building_ids(0, Some(BuildingKind::DataCenter)).len(), 1);
    assert_eq!(compute(&game), [20, 30]);

    // Prakiraan Nil: harga pasar satu menit lagi.
    let mut game = native("compute: 20, skill: Some(Forecast(seconds: 60))");
    centers(&mut game, 1);
    let market = game.place(0, BuildingKind::Market, 26, 26);
    (0..10).for_each(|_| game.order(0, Command::Trade { sell: Resource::Wood, buy: Resource::Food, amount: 100 }));
    let trade = |game: &Game| {
        let buttons = game.world.panel(0, &[market]).buttons;
        buttons.into_iter().find(|it| it.verb == "action-trade" && it.key.starts_with("trade-food")).unwrap()
    };
    assert_eq!(trade(&game).later, None);
    boot(&mut game, "zzz_mind");
    let now = trade(&game);
    let quote: i32 = now.key.rsplit('-').next().unwrap().parse().unwrap();
    assert!(now.later.is_some_and(|later| later > quote), "{:?} dibanding {quote}", now.later);
    let promised = now.later.unwrap();
    game.run(60);
    let after: i32 = trade(&game).key.rsplit('-').next().unwrap().parse().unwrap();
    assert!((after - promised).abs() <= 1, "dijanjikan {promised}, ternyata {after}");
}

#[test]
fn zai_3_some_native_swarms_fly_without_compute() {
    let mut game = Game::nation_with(|text| {
        text.replace("class: Inf, ages: (4, 5),", "class: Air, ages: (10, 10), knack: (frugal: true),")
    });
    game = future(game, 5000);
    let kind = game.kind("zzz_guard");
    let flock = game.unit(kind, 0, 30, 30);
    game.run(2);
    assert_eq!(game.shown(0, flock).down, 0);
    assert!(game.world.panel(0, &[]).console.unwrap().compute[0] == 0);
}

#[test]
fn zai_3_landed_swarms_resume_their_attack() {
    let mut game = future(Game::rich(), 9000);
    let sites = centers(&mut game, 1);
    let wall = game.place(1, BuildingKind::Barracks, 50, 50);
    let swarm = game.unit(game.world.data().unit_in_line(UnitClass::Air, 10).unwrap(), 0, 48, 48);
    game.order(0, Command::Attack { units: vec![swarm], target: wall, queued: false });
    game.run(5);
    assert!(game.world.building_health(wall).unwrap() > 0);
    // Pusat datanya berhenti sebentar, lalu ada yang menggantikan.
    game.world.hurt_building(sites[0], 100_000);
    game.run(2);
    assert_eq!(game.shown(0, swarm).down, 1);
    let landed = game.world.building_health(wall).unwrap();
    game.run(3);
    assert_eq!(game.world.building_health(wall).unwrap(), landed);
    centers(&mut game, 1);
    game.run(5);
    assert_eq!(game.shown(0, swarm).down, 0);
    assert!(game.world.building_health(wall).unwrap() < landed, "serangannya dilanjutkan");
}

#[test]
fn zai_2_logistics_leaves_busy_workers_alone() {
    let mut game = future(Game::rich(), 9000);
    centers(&mut game, 1);
    let farm = game.place(0, BuildingKind::Farm, 26, 20);
    let hands = game.workers(0, 5, 26, 24);
    game.work(0, &hands, farm);
    boot(&mut game, "program-logistics");
    let barracks = game.place(0, BuildingKind::Barracks, 30, 26);
    game.world.hurt_building(barracks, 200);
    let hurt = game.world.building_health(barracks).unwrap();
    game.run(10);
    assert_eq!(game.shown(0, farm).staff.unwrap()[0], 5, "yang sedang bekerja tidak dipindahkan");
    assert_eq!(game.world.building_health(barracks).unwrap(), hurt);
    // Yang menganggur tetap memperbaiki.
    game.workers(0, 1, 33, 30);
    game.run(10);
    assert!(game.world.building_health(barracks).unwrap() > hurt);
}

#[test]
fn zai_1_a_data_center_on_the_road_still_counts() {
    let mut game = native("compute: 20, skill: Some(Convoy(percent: 50))");
    let sites = centers(&mut game, 2);
    boot(&mut game, "zzz_mind");
    let spot = (30, 30);
    assert_eq!(game.world.site_refusal(0, BuildingKind::DataCenter, spot.0, spot.1), Some(SiteRefusal::Limit));
    let pack = game.world.panel(0, &[sites[1]]).buttons.into_iter().find(|it| it.verb == "action-pack").unwrap();
    game.order(0, Command::from_hex(&pack.command.unwrap()).unwrap());
    game.run(22);
    assert_eq!(game.world.building_ids(0, Some(BuildingKind::DataCenter)).len(), 1);
    assert_eq!(game.world.site_refusal(0, BuildingKind::DataCenter, spot.0, spot.1), Some(SiteRefusal::Limit));
}

#[test]
fn zai_2_a_rented_program_is_not_the_first_to_go() {
    let mut game = native("compute: 0, lasts: 600, price: (wealth: 1000), skill: Some(Lease(compute: 20))");
    let sites = centers(&mut game, 2);
    boot(&mut game, "program-logistics");
    press(&mut game, "zzz_mind");
    game.run(21);
    boot(&mut game, "program-auto-research");
    assert_eq!(compute(&game), [50, 60]);
    // Mematikan yang tidak memakai komputasi tidak menolong. Riset Otomatis yang mati.
    press(&mut game, "zzz_mind");
    press(&mut game, "zzz_mind");
    game.run(21);
    game.world.hurt_building(sites[1], 100_000);
    game.run(3);
    let on = ["program-logistics", "program-auto-research", "zzz_mind"].map(|key| program(&game, key).active);
    assert_eq!((on, compute(&game)), ([true, false, true], [20, 40]));
}

#[test]
fn zai_2_foresight_does_not_reveal_deaths_out_of_sight() {
    let mut game = future(Game::rich(), 9000);
    game.world.enable_fog();
    centers(&mut game, 1);
    game.unit(game.kind("scout"), 0, 40, 40);
    let tank = game.unit(game.world.data().unit_in_line(UnitClass::Cav, 10).unwrap(), 1, 46, 40);
    game.order(1, Command::Stance { units: vec![tank], stance: kala_data::Stance::HoldFire });
    boot(&mut game, "program-foresight");
    game.order(1, Command::Move { units: vec![tank], x: 80 * 1024, y: 40 * 1024, attack: false, queued: false });
    while game.world.traces(0).is_empty() {
        game.run(1);
    }
    game.run(2);
    let guns = game.kind("drone-operator");
    game.world.shoot(tank, 100_000, guns);
    game.run(2);
    assert_eq!((game.world.position(tank), game.world.traces(0).len()), (None, 1), "pemain jadi tahu tank itu gugur");
}
