#![allow(clippy::unwrap_used)]
//! Zaman 4 sampai 10: lini unit, rentang zaman, riset, dan bangunan barunya (§3 dan §4.5).

mod common;

use common::Game;
use kala_data::{
    BuildingKind, Command, Deposit, GameData, Lineup, Resource, Scenario, Snapshot, TILE, Terrain, UnitClass,
};
use kala_sim::{Survey, World};

fn kind(game: &Game, id: &str) -> u8 {
    game.world.data().unit_index(id).unwrap()
}

/// §5.2: senjata api menambah jangkauan, dan kendaraan zaman 8 ke atas memakai energi.
#[test]
fn tmp_1_firearms_reach_farther_and_vehicles_need_energy() {
    let game = Game::new();
    let range = |class, age| game.world.data().unit_in_line(class, age).map(|kind| game.world.reach_of(0, kind));
    let tiles = |count: i32| Some(count * TILE);
    assert!(range(UnitClass::Inf, 4) < tiles(1));
    assert_eq!([5, 10].map(|age| range(UnitClass::Inf, age)), [tiles(3); 2]);
    assert!(range(UnitClass::Acv, 6) < tiles(1));
    assert_eq!([7, 10].map(|age| range(UnitClass::Acv, age)), [tiles(3); 2]);
    assert!(range(UnitClass::Cav, 7) < tiles(1));
    assert_eq!([8, 10].map(|age| range(UnitClass::Cav, age)), [tiles(5); 2]);
    let energy = |id: &str| game.world.unit_cost(0, kind(&game, id)).energy;
    assert_eq!(["tank", "self-propelled-gun", "assault-infantry", "howitzer"].map(energy), [40, 40, 0, 0]);
}

#[test]
fn zmn_2_every_age_adds_one_unit_to_each_land_line() {
    let data = GameData::shipped();
    for class in UnitClass::LAND {
        for age in 4..=10 {
            let unit = &data.units[usize::from(data.unit_in_line(class, age).unwrap())];
            assert_eq!((unit.age, unit.offered), (age, true), "{class:?} zaman {age}");
        }
    }
}

/// Pendukung tidak punya peningkatan. Penggantinya langsung menggeser yang lama di daftar latih.
#[test]
fn zmn_2_support_units_are_replaced_by_their_successor() {
    let mut game = Game::rich();
    game.world.set_age(0, 5);
    let offered = |game: &Game, id: &str, at| game.world.trainable(0, at).contains(&kind(game, id));
    assert!(offered(&game, "supply-wagon", BuildingKind::TownCenter));
    assert!(offered(&game, "healer", BuildingKind::Hospital));
    game.world.set_age(0, 7);
    assert!(!offered(&game, "supply-wagon", BuildingKind::TownCenter));
    assert!(offered(&game, "supply-carriage", BuildingKind::TownCenter));
    assert!(!offered(&game, "healer", BuildingKind::Hospital));
    assert!(offered(&game, "medic", BuildingKind::Hospital));
    assert!(offered(&game, "scout", BuildingKind::TownCenter), "pengintai tidak punya pengganti");
}

fn span(first: u8, last: u8) -> World {
    let scenario = Scenario::Match {
        seed: 3,
        size: 0,
        kind: 0,
        players: 2,
        ages: [first, last],
        nations: Lineup::GENERIC,
        crisis: false,
        income: Scenario::EVEN,
        teams: Scenario::FREE,
    };
    World::new(&GameData::shipped(), &scenario)
}

#[test]
fn zmn_5_match_starts_and_ends_at_the_chosen_ages() {
    let plain = span(1, 10);
    let mut world = span(4, 5);
    assert_eq!((world.player(0).age(), world.player(1).age()), (4, 4));
    let total = |world: &World| world.player(0).stock().iter().sum::<i32>();
    assert!(total(&world) > total(&plain), "mulai belakangan berarti modal lebih besar");
    assert!(world.player(0).workers() > plain.player(0).workers());
    assert!(world.advance_cost(0).is_some());
    world.set_age(0, 9);
    assert_eq!(world.player(0).age(), 5, "zaman akhir tidak bisa dilewati");
    assert_eq!(world.advance_cost(0), None);
}

#[test]
fn zmn_5_strange_ranges_are_put_in_order() {
    assert_eq!(span(8, 2).player(0).age(), 8);
    assert_eq!(span(0, 0).player(0).age(), 1);
    assert_eq!(span(99, 99).player(0).age(), 10);
}

/// Tampilan kota berganti satu demi satu selama 10 detik, bukan serentak.
#[test]
fn zmn_3_buildings_change_their_look_over_ten_seconds() {
    let mut game = Game::rich();
    game.world.set_age(0, 3);
    for index in 0..8 {
        game.place(0, BuildingKind::House, 12 + index * 2, 12);
    }
    game.run(12);
    let modern = |game: &Game| {
        let (mut bytes, mut snapshot) = (Vec::new(), Snapshot::default());
        game.world.write_snapshot(None, &mut bytes);
        snapshot.read(&bytes).unwrap();
        let own = snapshot.buildings.iter().filter(|building| building.owner == 0);
        own.map(|building| building.age).collect::<Vec<_>>()
    };
    assert!(modern(&game).iter().all(|age| *age == 3));
    game.world.set_age(0, 4);
    game.run(5);
    let changed = modern(&game).iter().filter(|age| **age == 4).count();
    assert!((1..9).contains(&changed), "{changed} dari 9 sudah berganti di detik ke-5");
    game.run(6);
    assert!(modern(&game).iter().all(|age| *age == 4));
}

#[test]
fn eko_22_later_research_works() {
    let mut game = Game::rich();
    game.world.set_age(0, 8);
    let tech = |game: &Game, id: &str| game.world.data().techs.iter().position(|tech| tech.id == id).unwrap() as u8;
    let gun = kind(&game, "machine-gun-squad");
    let before = game.world.reach_of(0, gun);
    let rifling = tech(&game, "rifled-barrel");
    game.world.learn(0, rifling);
    assert_eq!(game.world.reach_of(0, gun) - before, TILE, "Laras Berulir: +1 petak");
    let fee = |game: &Game| game.world.market_fee(0);
    assert_eq!(fee(&game), 20);
    let guild = tech(&game, "trade-guild");
    game.world.learn(0, guild);
    assert_eq!(fee(&game), 15, "Serikat Dagang: biaya pasar -25%");
}

#[test]
fn eko_6_energy_well_draws_energy_from_deposits() {
    let mut game = Game::rich();
    game.world.set_age(0, 7);
    let cell = game.world.map().cell(30, 30).unwrap();
    game.world.set_deposit(cell, Some(Deposit::Oil), 500);
    assert!(!game.world.can_place(0, BuildingKind::EnergyWell, 12, 12), "tidak ada energi di sini");
    let well = game.place(0, BuildingKind::EnergyWell, 28, 28);
    let hands = game.workers(0, 4, 26, 26);
    game.work(0, &hands, well);
    game.run(8);
    assert_eq!(game.income(0, Resource::Energy), 4 * 56);
}

/// §4.5: tiap pembangkit punya syarat tempat dan hasilnya sendiri.
#[test]
fn eko_1_power_plants_need_the_right_ground() {
    let mut game = Game::rich();
    game.world.set_age(0, 8);
    assert!(!game.world.can_place(0, BuildingKind::HydroPlant, 12, 12));
    assert!(!game.world.can_place(0, BuildingKind::GeothermalPlant, 12, 12));
    let bank = game.world.map().cell(12, 16).unwrap();
    game.world.set_terrain(bank, Terrain::Riverbank);
    assert!(game.world.can_place(0, BuildingKind::HydroPlant, 12, 12), "di tepi sungai");
    let hill = game.world.map().cell(16, 12).unwrap();
    game.world.set_terrain(hill, Terrain::Mountain);
    assert!(game.world.can_place(0, BuildingKind::GeothermalPlant, 12, 12), "di dekat pegunungan");
    let plant = game.place(0, BuildingKind::NuclearPlant, 30, 30);
    let hands = game.workers(0, 5, 28, 28);
    game.work(0, &hands, plant);
    game.run(8);
    let plain = 5 * 62;
    assert!(game.income(0, Resource::Energy) > plain, "nuklir menghasilkan lebih banyak per pekerja");
}

#[test]
fn eko_1_factory_raises_wood_and_mineral_in_its_city() {
    let mut game = Game::rich();
    game.world.set_age(0, 7);
    for x in 24..30 {
        let cell = game.world.map().cell(x, 30).unwrap();
        game.world.set_deposit(cell, Some(Deposit::Metal), 900);
    }
    let mine = game.place(0, BuildingKind::Mine, 26, 27);
    let hands = game.workers(0, 5, 20, 27);
    game.work(0, &hands, mine);
    game.run(8);
    assert_eq!(game.income(0, Resource::Mineral), 5 * 56);
    game.place(0, BuildingKind::Factory, 12, 12);
    game.run(2);
    assert_eq!(game.income(0, Resource::Mineral), 5 * 56 * 120 / 100);
    game.place(0, BuildingKind::Factory, 12, 16);
    game.run(2);
    assert_eq!(game.income(0, Resource::Mineral), 5 * 56 * 120 / 100, "pabrik kedua di kota yang sama tidak menambah");
}

#[test]
fn eko_1_hospital_heals_nearby_soldiers() {
    let mut game = Game::rich();
    game.world.set_age(0, 4);
    game.place(0, BuildingKind::Hospital, 28, 28);
    let knight = kind(&game, "man-at-arms");
    let (near, far) = (game.unit(knight, 0, 32, 32), game.unit(knight, 0, 12, 12));
    let full = game.world.hit_points(near).unwrap();
    game.world.hurt_unit(near, 60);
    game.world.hurt_unit(far, 60);
    game.run(5);
    assert!(game.world.hit_points(near).unwrap() > full - 60);
    assert_eq!(game.world.hit_points(far).unwrap(), full - 60);
}

/// Bot membedakan pengintai dari unit yang menyertai pasukan (`EKO-18`, `BOT-2`).
#[test]
fn bot_2_survey_tells_support_units_from_scouts() {
    let mut game = Game::rich();
    let expected = [("scout", false), ("healer", true), ("medic", true), ("engineer", true), ("supply-wagon", true)];
    let ids = expected.map(|(name, _)| {
        let kind = kind(&game, name);
        game.unit(kind, 0, 30, 30)
    });
    let mut survey = Survey::default();
    game.world.view(0).survey(&mut survey);
    for (id, (name, support)) in ids.into_iter().zip(expected) {
        let unit = survey.units.iter().find(|unit| unit.id == id).unwrap();
        assert_eq!(unit.is_support(), support, "{name}");
    }
}

#[test]
fn tmp_7_fortress_holds_twenty_and_widens_the_border() {
    let mut game = Game::rich();
    game.world.set_age(0, 4);
    let radius = 22 + 14 + 3;
    assert_eq!(game.world.territory_at(radius, 22), None);
    let fort = game.place(0, BuildingKind::Fortress, 28, 22);
    assert_eq!(game.world.territory_at(radius, 22), Some(0), "wilayah +3 petak");
    let sword = kind(&game, "man-at-arms");
    let men: Vec<_> = (0..24).map(|index| game.unit(sword, 0, 24 + index % 8, 28 + index / 8)).collect();
    game.order(0, Command::Board { units: men, into: fort, queued: false });
    game.run(15);
    assert_eq!(game.world.guests_of(fort).len(), 20);
}

/// Parit mengurangi kerusakan infanteri di atasnya, dan bisa dilewati.
#[test]
fn tmp_1_trench_protects_infantry() {
    let lost = |trench: bool| {
        let mut game = Game::rich();
        game.world.set_age(0, 8);
        game.world.set_age(1, 8);
        let (soldier, gun) = (kind(&game, "assault-infantry"), kind(&game, "machine-gun-squad"));
        if trench {
            game.place(0, BuildingKind::Trench, 30, 30);
        }
        let target = game.unit(soldier, 0, 30, 30);
        let full = game.world.hit_points(target).unwrap();
        game.world.shoot(target, 200, gun);
        full - game.world.hit_points(target).unwrap()
    };
    let (open, covered) = (lost(false), lost(true));
    assert_eq!(covered, open * 70 / 100, "terbuka {open}, di parit {covered}");
}

/// Kereta membawa pasukan antarstasiun yang relnya tersambung.
#[test]
fn eko_1_trains_run_between_connected_stations() {
    let mut game = Game::rich();
    game.world.set_age(0, 7);
    let from = game.place(0, BuildingKind::Station, 12, 12);
    let to = game.place(0, BuildingKind::Station, 30, 12);
    let rifle = kind(&game, "rifle-infantry");
    let men: Vec<_> = (0..5).map(|index| game.unit(rifle, 0, 12 + index, 16)).collect();
    game.order(0, Command::Board { units: men.clone(), into: from, queued: false });
    game.run(8);
    assert_eq!(game.world.guests_of(from).len(), 5);
    let depart = Command::Unload { from: vec![from], x: 31 * TILE, y: 13 * TILE };
    game.order(0, depart.clone());
    game.run(10);
    assert_eq!(game.world.guests_of(from).len(), 5, "belum ada rel");
    for x in 15..30 {
        game.place(0, BuildingKind::Rail, x, 13);
    }
    game.order(0, depart);
    game.run(1);
    assert_eq!(game.world.guests_of(to).len(), 5, "dalam perjalanan");
    game.run(6);
    assert!(game.world.guests_of(to).is_empty());
    let (x, _) = game.world.position(men[0]).unwrap();
    assert!(x > 25 * TILE, "turun di stasiun tujuan");
}

#[test]
fn eko_1_rail_link_helps_a_mine() {
    let mut game = Game::rich();
    game.world.set_age(0, 7);
    let cell = game.world.map().cell(26, 30).unwrap();
    game.world.set_deposit(cell, Some(Deposit::Metal), 900);
    let mine = game.place(0, BuildingKind::Mine, 26, 27);
    let hands = game.workers(0, 5, 20, 27);
    game.work(0, &hands, mine);
    game.run(8);
    let plain = game.income(0, Resource::Mineral);
    for y in 21..27 {
        game.place(0, BuildingKind::Rail, 27, y);
    }
    game.run(2);
    assert_eq!(game.income(0, Resource::Mineral), plain, "rel tanpa stasiun belum berguna");
    game.place(0, BuildingKind::Station, 26, 18);
    game.run(2);
    assert_eq!(game.income(0, Resource::Mineral), plain * 120 / 100);
}

/// Insinyur memperbaiki bangunan dan kendaraan di sekitarnya, tabib hanya menyembuhkan orang.
#[test]
fn eko_1_engineer_repairs_machines_and_buildings() {
    let mut game = Game::rich();
    game.world.set_age(0, 8);
    let (tank, engineer, medic) = (kind(&game, "tank"), kind(&game, "engineer"), kind(&game, "medic"));
    let wrecks = [game.unit(tank, 0, 30, 30), game.unit(tank, 0, 12, 12)];
    let full = game.world.hit_points(wrecks[0]).unwrap();
    wrecks.iter().for_each(|id| game.world.hurt_unit(*id, 90));
    game.unit(engineer, 0, 31, 31);
    game.unit(medic, 0, 13, 13);
    let house = game.place(0, BuildingKind::House, 28, 28);
    game.world.hurt_building(house, 100);
    game.run(5);
    assert!(game.world.hit_points(wrecks[0]).unwrap() > full - 90, "insinyur");
    assert_eq!(game.world.hit_points(wrecks[1]).unwrap(), full - 90, "tabib tidak memperbaiki tank");
    assert!(game.world.building_health(house).unwrap() < 100);
    let before = game.world.building_health(house).unwrap();
    game.run(10);
    assert!(game.world.building_health(house).unwrap() > before);
}
