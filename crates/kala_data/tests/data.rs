#![allow(clippy::unwrap_used)]
//! Isi `assets/data/` dibandingkan dengan tabel di spesifikasi.

use kala_data::{BuildingKind, Cost, DataError, GameData, Resource, Source, Sources, UnitClass};

/// Mengubah satu file RON dan mengembalikan alasan penolakannya.
#[track_caller]
fn rejected(file: &str, from: &str, to: &str) -> String {
    let changed = Sources::shipped().with(file, |text| {
        assert!(text.contains(from), "{file} tidak memuat {from:?}");
        text.replacen(from, to, 1)
    });
    changed.build().map(|_| ()).expect_err("seharusnya ditolak").to_string()
}

#[test]
fn data_2_all_files_are_valid_and_survive_packing() {
    let data = GameData::shipped();
    assert_eq!(GameData::decode(&data.encode()).unwrap(), data);
    let decimal = Sources::shipped().with("units.ron", |text| text.replacen("speed: 1050", "speed: 1.05", 1)).build();
    assert!(matches!(decimal, Err(DataError::Ron { file: "units.ron", .. })));
}

#[test]
fn data_3_validator_rejects_bad_content() {
    assert!(rejected("units.ron", "\"scout\"", "\"worker\"").contains("lebih dari sekali"));
    assert!(rejected("units.ron", "age: 3, supply", "age: 11, supply").contains("zaman"));
    assert!(rejected("units.ron", "supply: 8", "supply: 80").contains("supply"));
    assert!(rejected("buildings.ron", "capacity: 10", "capacity: 0").contains("capacity"));
    assert!(rejected("units.ron", "speed: 1050", "speed: 0").contains("speed"));
    assert!(rejected("units.ron", "radius: 510", "radius: 5000").contains("radius"));
    assert!(rejected("buildings.ron", "kind: House", "kind: Farm").contains("lebih dari sekali"));
    // Pangkalan Udara tanpa satu pun pesawat.
    let grounded = Sources::shipped().with("units.ron", |text| text.replace("class: Air, age", "class: Nav, age"));
    assert!(grounded.build().map(|_| ()).expect_err("seharusnya ditolak").to_string().contains("yang tidak ada"));
    assert!(rejected("buildings.ron", "trains: [Sge]", "trains: [Nav]").contains("tepi air"));
    assert!(rejected("matrix.ron", "(Sge, (95", "(Nav, (95").contains("Sge"));
    assert!(rejected("matrix.ron", "(9, [", "(2, [").contains("urut"));
    assert!(rejected("units.ron", "replaces: \"healer\"", "replaces: \"wizard\"").contains("wizard"));
    assert!(rejected("units.ron", "(range: 3000)", "(range: 90000)").contains("grenadier"));
    assert!(rejected("techs.ron", "Gather(", "Unknown(").contains("techs.ron"));
    assert!(rejected("techs.ron", "food: 30", "food: 31").contains("EKO-22"));
    assert!(rejected("rules.ron", "queue_limit: 10", "queue_limit: 0").contains("queue_limit"));
}

/// Tujuan yang tidak akan tercapai membuat pemain baru terjebak di pelajaran, jadi datanya ditolak.
#[test]
fn s8_2_validator_rejects_lessons_that_cannot_be_finished() {
    assert!(rejected("lessons.ron", "size: \"small\"", "size: \"tiny\"").contains("peta tiny"));
    assert!(rejected("lessons.ron", "Age(2)", "Age(3)").contains("zaman"));
    assert!(rejected("lessons.ron", "Built(House, 1)", "Built(DataCenter, 1)").contains("belum terbuka"));
    assert!(rejected("lessons.ron", "Workers(9)", "Felled(1)").contains("jumlah"));
    assert!(rejected("lessons.ron", "Workers(9)", "Running(\"logistics\")").contains("programnya tidak ada"));
    assert!(rejected("lessons.ron", "(id: \"work\"", "(id: \"hunt\"").contains("lebih dari sekali"));
}

/// Santai harus bisa dikalahkan pemain baru (§9): pasukannya terbatas, tetapi tetap cukup untuk berangkat.
#[test]
fn s9_only_the_easiest_bot_has_a_limited_army() {
    let data = GameData::shipped();
    let limited: Vec<_> =
        data.bots.iter().filter(|bot| !bot.army_limit.is_empty()).map(|bot| bot.id.as_str()).collect();
    assert_eq!(limited, ["relaxed"]);
    let limit = "army_limit: [4, 6, 8, 10, 12, 15, 18, 22, 26, 30]";
    assert!(rejected("bots.ron", limit, "army_limit: [4, 5]").contains("army_limit"));
    let steady = Sources::shipped().with("bots.ron", |text| text.replacen(limit, "army_limit: [40]", 1)).build();
    assert!(steady.is_ok(), "daftar yang lebih pendek memakai isi terakhirnya");
}

#[test]
fn tmp_1_class_stats_follow_table_5_2() {
    let data = GameData::shipped();
    let row = |class| {
        let stats = data.stats(class).unwrap();
        (stats.cost.total(), stats.hp, stats.attack, stats.cooldown, stats.range, stats.speed, stats.armor)
    };
    assert_eq!(row(UnitClass::Inf), (80, 110, 11, 10, 500, 1050, 2));
    assert_eq!(row(UnitClass::Acv), (80, 90, 10, 10, 800, 1050, 1));
    assert_eq!(row(UnitClass::Rng), (80, 60, 9, 12, 6000, 1100, 0));
    assert_eq!(row(UnitClass::Cav), (140, 175, 16, 10, 500, 1900, 2));
    assert_eq!(row(UnitClass::Sge), (180, 85, 44, 50, 10_000, 650, 0));
    assert_eq!(data.stats(UnitClass::Sge).unwrap().splash, 900);
    let trained = [UnitClass::Inf, UnitClass::Acv, UnitClass::Rng, UnitClass::Cav, UnitClass::Sge, UnitClass::Sup]
        .map(|class| data.stats(class).unwrap().train_seconds);
    assert_eq!(trained, [12, 12, 14, 20, 30, 15]);
}

#[test]
fn tmp_2_matrix_follows_table_5_3() {
    let matrix = GameData::shipped().matrix;
    let rows = UnitClass::LAND.map(|a| UnitClass::LAND.map(|b| matrix.versus_unit(3, a, b)));
    let expected = [
        [100, 95, 110, 75, 160],
        [90, 100, 65, 155, 185],
        [130, 80, 100, 105, 65],
        [75, 85, 125, 100, 230],
        [95, 95, 95, 55, 100],
    ];
    assert_eq!(rows, expected);
    assert_eq!(UnitClass::LAND.map(|class| matrix.versus_building(3, class)), [60, 40, 20, 40, 400]);
}

#[test]
fn zmn_1_age_costs_follow_table_3_2() {
    let data = GameData::shipped();
    let totals: Vec<i32> = data.ages.iter().map(|age| age.cost.total()).collect();
    assert_eq!(totals, [0, 300, 700, 1300, 2600, 3700, 4800, 6000, 7200, 8400]);
    let seconds: Vec<i32> = data.ages.iter().map(|age| age.research_seconds).collect();
    assert_eq!(seconds, [0, 30, 40, 45, 50, 55, 60, 60, 60, 60]);
}

#[test]
fn eko_3_numbers_per_age_follow_table_3_4() {
    let data = GameData::shipped();
    let column = |pick: fn(&kala_data::AgeDef) -> i32| data.ages.iter().map(pick).collect::<Vec<_>>();
    assert_eq!(column(|age| age.worker_rate), [30, 33, 36, 40, 45, 50, 56, 62, 70, 80]);
    assert_eq!(column(|age| age.commerce_cap), [180, 350, 550, 800, 1050, 1350, 1650, 1950, 2250, 2600]);
    assert_eq!(column(|age| age.population_cap), [30, 50, 75, 100, 120, 140, 160, 180, 200, 200]);
    assert_eq!(column(|age| age.city_limit), [1, 1, 2, 3, 3, 4, 4, 5, 5, 5]);
    assert_eq!(column(|age| age.power), [1000, 1180, 1392, 1643, 1939, 2288, 2700, 3185, 3759, 4435]);
    assert_eq!(column(|age| age.unit_cost), [1000, 1120, 1254, 1405, 1574, 1762, 1974, 2211, 2476, 2773]);
}

#[test]
fn eko_5_building_costs_follow_table_4_5() {
    let data = GameData::shipped();
    let expected = [
        (BuildingKind::TownCenter, 1, (0, 400, 200, 0)),
        (BuildingKind::House, 1, (0, 60, 0, 0)),
        (BuildingKind::Farm, 1, (0, 50, 0, 0)),
        (BuildingKind::HuntersLodge, 1, (0, 40, 0, 0)),
        (BuildingKind::LumberCamp, 1, (0, 50, 0, 0)),
        (BuildingKind::Mine, 1, (0, 60, 0, 0)),
        (BuildingKind::Barracks, 1, (0, 100, 0, 0)),
        (BuildingKind::ArcheryRange, 2, (0, 120, 40, 0)),
        (BuildingKind::Stable, 2, (0, 120, 60, 0)),
        (BuildingKind::Ranch, 2, (0, 80, 0, 0)),
        (BuildingKind::Reservoir, 2, (0, 80, 60, 0)),
        (BuildingKind::Tower, 2, (0, 0, 100, 0)),
        (BuildingKind::Wall, 2, (0, 0, 5, 0)),
        (BuildingKind::Market, 2, (0, 150, 0, 0)),
        (BuildingKind::Plantation, 2, (0, 120, 0, 0)),
        (BuildingKind::University, 3, (0, 200, 0, 100)),
        (BuildingKind::SiegeWorkshop, 3, (0, 200, 150, 0)),
        (BuildingKind::CultureHall, 3, (0, 150, 0, 100)),
        (BuildingKind::Hospital, 4, (0, 150, 0, 100)),
        (BuildingKind::Fortress, 4, (0, 0, 500, 0)),
        (BuildingKind::Factory, 7, (0, 0, 400, 300)),
        (BuildingKind::Station, 7, (0, 0, 150, 0)),
        (BuildingKind::Rail, 7, (0, 0, 4, 0)),
        (BuildingKind::EnergyWell, 7, (0, 0, 250, 0)),
        (BuildingKind::Trench, 8, (0, 0, 30, 0)),
        (BuildingKind::Bunker, 8, (0, 0, 200, 0)),
    ];
    for (kind, age, (food, wood, mineral, wealth)) in expected {
        let building = data.building(kind).unwrap();
        assert_eq!(building.age, age, "{kind:?}");
        assert_eq!(building.cost, Cost { food, wood, mineral, wealth, ..Cost::default() }, "{kind:?}");
    }
}

#[test]
fn eko_5_power_plants_open_and_cost_as_in_table_4_5() {
    let data = GameData::shipped();
    let plants = [
        (BuildingKind::HydroPlant, 7),
        (BuildingKind::GeothermalPlant, 8),
        (BuildingKind::NuclearPlant, 8),
        (BuildingKind::WindFarm, 9),
        (BuildingKind::SolarFarm, 9),
        (BuildingKind::FusionPlant, 10),
    ];
    for (kind, age) in plants {
        let plant = data.building(kind).unwrap();
        assert_eq!((plant.age, plant.source == Source::Indoor(Resource::Energy)), (age, true), "{kind:?}");
        assert!((300..=800).contains(&plant.cost.mineral) && plant.cost.total() == plant.cost.mineral, "{kind:?}");
    }
}

#[test]
fn eko_22_each_age_offers_one_tech_per_category() {
    let data = GameData::shipped();
    for age in 1..=data.max_age {
        let techs: Vec<_> = data.techs.iter().filter(|tech| tech.age == age).collect();
        assert_eq!(techs.len(), 3, "zaman {age}");
        let halves: Vec<_> = techs.iter().map(|tech| tech.cost.amounts()).collect();
        // Separuh-separuh: Pangan dan Kayu di zaman 1 dan 2, lalu Kekayaan dan Pengetahuan.
        let (a, b) = if age < 3 { (Resource::Food, Resource::Wood) } else { (Resource::Wealth, Resource::Knowledge) };
        assert!(halves.iter().all(|cost| cost[a as usize] == cost[b as usize] && cost[a as usize] > 0));
    }
}
