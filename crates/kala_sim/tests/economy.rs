#![allow(clippy::unwrap_used)]
//! Ekonomi, bangunan, dan zaman (§3 dan §4).

mod common;

use common::{Game, WORKER};
use kala_data::{
    BuildingKind, Command, Cost, Deposit, EntityId, GameData, Lineup, Resource, Scenario, TILE, Terrain, UnitClass,
};
use kala_sim::{Map, World};

const SCOUT: u8 = 1;
const CLUBMAN: u8 = 4;
const AXEMAN: u8 = 5;

#[test]
fn eko_1_workers_produce_as_soon_as_they_arrive() {
    let mut game = Game::new();
    let farm = game.place(0, BuildingKind::Farm, 28, 20);
    let crew = game.workers(0, 7, 28, 25);
    game.work(0, &crew, farm);
    game.run(6);
    // Ladang menampung 5 pekerja, masing-masing 30 per menit di zaman 1.
    assert_eq!(game.income(0, Resource::Food), 150);
    let before = game.stock(0, Resource::Food);
    game.run(60);
    assert_eq!(game.stock(0, Resource::Food) - before, 150);
    assert_eq!(game.world.idle_workers(0).len(), 2);
}

#[test]
fn eko_2_worker_price_and_training_time() {
    let mut game = Game::rich();
    let town = game.town(0);
    game.workers(0, 6, 28, 20);
    game.run(1);
    assert_eq!(game.world.unit_cost(0, WORKER), Cost { food: 40 + 2 * 6, ..Cost::default() });
    let before = game.stock(0, Resource::Food);
    game.order(0, Command::Train { building: town, unit: WORKER });
    game.order(0, Command::Train { building: town, unit: WORKER });
    // Yang sedang dilatih ikut dihitung: 52 lalu 54.
    assert_eq!(before - game.stock(0, Resource::Food), 52 + 54);
    (0..117).for_each(|_| game.world.step());
    assert_eq!(game.world.player(0).workers(), 6);
    (0..4).for_each(|_| game.world.step());
    assert_eq!(game.world.player(0).workers(), 7, "12 detik per pekerja");
    game.run(12);
    assert_eq!(game.world.player(0).workers(), 8);
}

#[test]
fn eko_3_income_above_the_commerce_cap_is_lost() {
    let mut game = Game::new();
    for index in 0..3 {
        let farm = game.place(0, BuildingKind::Farm, 28 + 4 * index, 20);
        let crew = game.workers(0, 5, 28 + 4 * index, 24);
        game.work(0, &crew, farm);
    }
    game.run(8);
    assert_eq!(game.world.player(0).raw_income()[0], 450);
    assert_eq!(game.income(0, Resource::Food), 180, "batas niaga zaman 1");
    let before = game.stock(0, Resource::Food);
    game.run(60);
    assert_eq!(game.stock(0, Resource::Food) - before, 180);
}

/// Pemasukan Sangat Sulit (§9) tepat 15% lebih banyak, juga saat batas niaganya sudah tercapai. Modal awal
/// tidak ikut bertambah.
#[test]
fn eko_3_extra_income_comes_on_top_of_the_commerce_cap() {
    let earned = |farms: i32, income: [u8; 8]| {
        let (nations, crisis) = (Lineup::GENERIC, false);
        let scenario = Scenario::Match {
            seed: 5,
            size: 0,
            kind: 0,
            players: 2,
            ages: [1, 10],
            nations,
            crisis,
            income,
            teams: Scenario::FREE,
        };
        let mut game = Game { world: World::new(&GameData::shipped(), &scenario), seq: 0 };
        let (x, y) = game.world.city_center(0).map(|(x, y)| (x / TILE, y / TILE)).unwrap();
        let spots = (-12..12).flat_map(|dy| (-12..12).map(move |dx| (x + dx, y + dy)));
        for (x, y) in spots.step_by(5).collect::<Vec<_>>() {
            let built = game.world.building_ids(0, Some(BuildingKind::Farm)).len() as i32;
            if built < farms && game.world.can_place(0, BuildingKind::Farm, x, y) {
                let farm = game.place(0, BuildingKind::Farm, x, y);
                let crew = game.workers(0, 5, x, y);
                game.work(0, &crew, farm);
            }
        }
        game.run(12);
        let before = game.stock(0, Resource::Food);
        // Dua menit, karena 15% dari 150 tidak bulat.
        game.run(120);
        let raw = game.world.player(0).raw_income()[0];
        (raw, game.income(0, Resource::Food), game.stock(0, Resource::Food) - before)
    };
    let mut extra = Scenario::EVEN;
    extra[0] = 15;
    let (raw, plain, stored) = earned(1, Scenario::EVEN);
    assert!(raw == plain && stored == 2 * plain && plain < 180, "{raw} {plain} {stored}");
    assert_eq!(earned(1, extra), (raw, plain * 115 / 100, stored * 115 / 100));
    let (raw, plain, stored) = earned(3, Scenario::EVEN);
    assert!(raw > 180 && plain == 180 && stored == 360, "{raw} {plain} {stored}");
    assert_eq!(earned(3, extra), (raw, 207, 414));
    // Lawannya tidak kebagian.
    assert_eq!(earned(3, [0, 15, 0, 0, 0, 0, 0, 0]), (raw, 180, 360));
}

#[test]
fn eko_4_population_is_limited_by_housing_and_age() {
    let mut game = Game::rich();
    game.run(1);
    assert_eq!(game.world.player(0).population(), (0, 15));
    let barracks = game.place(0, BuildingKind::Barracks, 28, 20);
    for index in 0..15 {
        game.unit(CLUBMAN, 0, 15 + index, 30);
    }
    game.order(0, Command::Train { building: barracks, unit: CLUBMAN });
    game.run(20);
    assert_eq!(game.world.player(0).population(), (15, 15), "menunggu rumah");
    game.place(0, BuildingKind::House, 15, 15);
    game.run(1);
    assert_eq!(game.world.player(0).population(), (16, 25));
    game.place(0, BuildingKind::House, 18, 15);
    game.place(0, BuildingKind::House, 21, 15);
    game.run(1);
    assert_eq!(game.world.player(0).population().1, 30, "batas zaman 1");
}

#[test]
fn eko_6_deposits_run_out_and_forests_grow_back() {
    let data = GameData::shipped();
    let mut map = Map::grassland(&data, 96);
    let forest: Vec<u32> = (0..6).map(|index| map.cell(28 + index, 26).unwrap()).collect();
    let full = data.deposit(Deposit::Forest).unwrap().amount;
    for cell in &forest {
        map.set_terrain(*cell, Terrain::Forest);
        map.set_deposit(*cell, Some(Deposit::Forest), full as u16);
    }
    let untouched = map.cell(60, 40).unwrap();
    map.set_terrain(untouched, Terrain::Forest);
    map.set_deposit(untouched, Some(Deposit::Forest), 40);
    let mut world = World::with_map(&data, 1, map, 1);
    world.place_building(0, BuildingKind::TownCenter, 20, 20, true).unwrap();
    let mut game = Game { world, seq: 0 };
    let camp = game.place(0, BuildingKind::LumberCamp, 30, 22);
    // Enam pekerja tepat di bawah batas niaga, jadi tidak ada kayu yang hilang.
    let crew = game.workers(0, 6, 28, 18);
    game.work(0, &crew, camp);
    game.run(60);
    let left = |game: &Game| {
        forest.iter().filter_map(|cell| game.world.map().deposit_at(*cell)).map(|(_, n)| i32::from(n)).sum::<i32>()
    };
    let taken = 6 * full - left(&game);
    let earned = game.stock(0, Resource::Wood);
    assert!((taken - earned).abs() <= 6, "diambil {taken}, diterima {earned}");
    // Lajunya 180 kayu per menit, jadi 6 petak habis dalam `6 × isi / 3` detik lebih sedikit.
    let seconds = 2 * full + 20;
    game.run(seconds as u32 - 60);
    assert_eq!(left(&game), 0);
    assert!(forest.iter().all(|cell| game.world.map().terrain_at(*cell) == Terrain::Grass));
    assert_eq!(game.world.idle_workers(0).len(), 6, "pekerja menganggur setelah hutannya habis");
    // Hutan yang masih ada isinya tumbuh satu satuan tiap 40 detik.
    let grown = game.world.map().deposit_at(untouched).unwrap().1;
    let expected = 40 + (seconds / 40) as u16;
    assert!((expected..=expected + 1).contains(&grown), "{seconds} detik dibagi 40, sekarang {grown}");
}

#[test]
fn eko_9_market_takes_a_fee_and_moves_prices() {
    let mut game = Game::rich();
    let trade = |sell, buy, amount| Command::Trade { sell, buy, amount };
    game.order(0, trade(Resource::Food, Resource::Wood, 100));
    assert_eq!(game.stock(0, Resource::Food), 5000, "butuh Pasar");
    game.place(0, BuildingKind::Market, 28, 20);
    game.order(0, trade(Resource::Food, Resource::Wood, 100));
    assert_eq!(game.stock(0, Resource::Food), 4900);
    assert_eq!(game.stock(0, Resource::Wood), 5080, "potongan 20%");
    assert_eq!(game.world.player(0).prices()[..2], [9_800, 10_200], "bergeser 2% per 100 unit");
    game.order(0, trade(Resource::Food, Resource::Wood, 100));
    assert_eq!(game.stock(0, Resource::Wood), 5080 + 76);
    game.run(60);
    assert_eq!(game.world.player(0).prices()[..2], [9_800, 10_200], "pulih 2% per menit");
    game.order(0, trade(Resource::Food, Resource::Knowledge, 100));
    assert_eq!(game.stock(0, Resource::Knowledge), 5000, "Pengetahuan tidak diperdagangkan");
}

#[test]
fn eko_9_one_big_trade_is_worth_the_same_as_many_small_ones() {
    let bought = |count: u16, amount: u16| {
        let mut game = Game::rich();
        game.place(0, BuildingKind::Market, 28, 20);
        for _ in 0..count {
            game.order(0, Command::Trade { sell: Resource::Food, buy: Resource::Wood, amount });
        }
        (game.stock(0, Resource::Wood), game.world.player(0).prices().to_vec())
    };
    let (small, big) = (bought(20, 100), bought(1, 2000));
    assert!((small.0 - big.0).abs() <= 1, "{} dibanding {}", small.0, big.0);
    // Selama dicicil, harganya sempat pulih sedikit.
    let apart = small.1.iter().zip(&big.1).map(|(a, b)| (a - b).abs()).max();
    assert!(apart <= Some(10), "harga akhirnya {:?} dan {:?}", small.1, big.1);
}

#[test]
fn eko_14_looting_takes_15_percent_of_the_related_stock() {
    let mut game = Game::rich();
    game.place(1, BuildingKind::Farm, 40, 40);
    let raiders: Vec<_> = (0..12).map(|index| game.unit(CLUBMAN, 0, 36 + index % 4, 45 + index / 4)).collect();
    let farm = game.world.building_ids(1, Some(BuildingKind::Farm))[0];
    game.order(0, Command::Attack { units: raiders, target: farm, queued: false });
    game.run(30);
    assert!(game.world.building_ids(1, Some(BuildingKind::Farm)).is_empty());
    assert_eq!(game.stock(1, Resource::Food), 4250);
    assert_eq!(game.stock(0, Resource::Food), 5750);
    assert_eq!(game.stock(1, Resource::Wood), 5000, "hanya stok yang terkait");
}

#[test]
fn eko_16_buildings_stay_inside_own_territory() {
    let mut game = Game::rich();
    let crew = game.workers(0, 1, 26, 26);
    let build = |x, y| Command::Build { units: crew.clone(), kind: BuildingKind::House, x, y, queued: false };
    // Balai Kota di (20,20) bersisi 4, jadi pusatnya (22,22). Radius zaman 1 adalah 14 petak.
    assert!(game.world.can_place(0, BuildingKind::House, 35, 21));
    assert!(!game.world.can_place(0, BuildingKind::House, 36, 21));
    assert!(!game.world.can_place(0, BuildingKind::House, 6, 21));
    game.order(0, build(36, 21));
    assert!(game.world.building_ids(0, Some(BuildingKind::House)).is_empty());
    assert_eq!(game.stock(0, Resource::Wood), 5000);
    game.order(0, build(35, 21));
    assert_eq!(game.world.building_ids(0, Some(BuildingKind::House)).len(), 1);
    assert_eq!(game.stock(0, Resource::Wood), 4940);
    let town = game.town(0);
    game.order(0, Command::AdvanceAge { building: town });
    game.run(31);
    assert_eq!(game.world.player(0).age(), 2);
    assert!(game.world.can_place(0, BuildingKind::House, 6, 21), "bertambah 1 petak per zaman");
}

#[test]
fn eko_16_illegal_building_orders_change_nothing() {
    let mut game = Game::rich();
    let crew = game.workers(0, 1, 26, 26);
    let soldier = game.unit(CLUBMAN, 0, 27, 27);
    let mut before = game.world.clone();
    let try_build = |units: Vec<EntityId>, kind, x, y| Command::Build { units, kind, x, y, queued: false };
    for command in [
        try_build(crew.clone(), BuildingKind::House, 21, 21),
        try_build(crew.clone(), BuildingKind::House, u16::MAX, 3),
        try_build(crew.clone(), BuildingKind::Stable, 28, 20),
        try_build(crew.clone(), BuildingKind::TownCenter, 28, 20),
        try_build(crew.clone(), BuildingKind::LumberCamp, 28, 20),
        try_build(vec![soldier], BuildingKind::House, 28, 20),
        Command::Train { building: EntityId(9), unit: 200 },
        Command::Train { building: game.town(0), unit: CLUBMAN },
        Command::Train { building: game.town(1), unit: WORKER },
        Command::Research { building: game.town(0), tech: 250 },
        Command::Research { building: game.town(0), tech: 5 },
        Command::Upgrade { building: game.town(0), class: UnitClass::Inf },
        Command::Cancel { building: game.town(0), index: 7 },
        Command::Work { units: crew.clone(), building: game.town(1), queued: true },
        Command::Rally { building: game.town(0), x: -5, y: 9 },
    ] {
        game.order(0, command);
        before.step();
    }
    assert_eq!(game.world.state_hash(), before.state_hash());
}

#[test]
fn eko_22_techs_cost_time_and_change_the_numbers() {
    let mut game = Game::rich();
    let town = game.town(0);
    let farm = game.place(0, BuildingKind::Farm, 28, 20);
    let crew = game.workers(0, 5, 28, 25);
    game.work(0, &crew, farm);
    let tech = |id: &str| GameData::shipped().techs.iter().position(|tech| tech.id == id).unwrap() as u8;
    game.order(0, Command::Research { building: town, tech: tech("woven-basket") });
    assert_eq!(game.stock(0, Resource::Wood), 4970);
    game.run(29);
    assert_eq!(game.income(0, Resource::Food), 150);
    game.run(3);
    assert_eq!(game.income(0, Resource::Food), 165, "Pangan +10%");
    // Riset yang sudah dimiliki tidak ditawarkan lagi.
    assert!(!game.world.researchable(0, BuildingKind::TownCenter).contains(&tech("woven-basket")));
    game.world.set_age(0, 2);
    let offered = game.world.researchable(0, BuildingKind::TownCenter);
    assert_eq!(offered, ["stone-point", "campfire", "plough", "bronze-forging", "wheel"].map(tech));
}

#[test]
fn eko_1_reservoir_and_river_help_farms() {
    let data = GameData::shipped();
    let mut map = Map::grassland(&data, 96);
    for (x, y) in (40..43).flat_map(|x| (20..23).map(move |y| (x, y))) {
        let cell = map.cell(x, y).unwrap();
        map.set_terrain(cell, Terrain::Riverbank);
    }
    let mut game = Game { world: World::with_map(&data, 1, map, 2), seq: 0 };
    game.place(0, BuildingKind::TownCenter, 20, 20);
    game.world.set_age(0, 2);
    let farms = [game.place(0, BuildingKind::Farm, 28, 20), game.place(0, BuildingKind::Farm, 40, 20)];
    let mut total = Vec::new();
    for (index, farm) in farms.into_iter().enumerate() {
        let crew = game.workers(0, 5, 28 + 12 * index as i32, 25);
        game.work(0, &crew, farm);
        game.run(8);
        total.push(game.world.player(0).raw_income()[0]);
    }
    // Zaman 2: 33 per pekerja. Tepi sungai +10%.
    assert_eq!(total, [165, 165 + 181]);
    game.place(0, BuildingKind::Reservoir, 25, 16);
    game.run(1);
    assert_eq!(game.world.player(0).raw_income()[0], 363, "Waduk hanya membantu ladang dalam 6 petak");
}

#[test]
fn zmn_1_only_one_age_research_at_a_time() {
    let mut game = Game::with(&GameData { max_age: 3, ..GameData::shipped() });
    game.world.grant(0, &Cost { food: 5000, wood: 5000, mineral: 5000, wealth: 5000, ..Cost::default() });
    let town = game.town(0);
    game.order(0, Command::AdvanceAge { building: town });
    game.order(0, Command::AdvanceAge { building: town });
    assert_eq!((game.stock(0, Resource::Food), game.stock(0, Resource::Wood)), (4800, 4900));
    (0..297).for_each(|_| game.world.step());
    assert_eq!(game.world.player(0).age(), 1);
    (0..3).for_each(|_| game.world.step());
    assert_eq!(game.world.player(0).age(), 2, "30 detik");
    game.order(0, Command::AdvanceAge { building: town });
    game.run(40);
    assert_eq!(game.world.player(0).age(), 3);
    game.order(0, Command::AdvanceAge { building: town });
    game.run(50);
    assert_eq!(game.world.player(0).age(), 3, "tidak melewati zaman terakhir pertandingan");
}

#[test]
fn zmn_2_old_units_change_only_after_the_line_is_upgraded_and_at_home() {
    let mut game = Game::rich();
    let town = game.town(0);
    let barracks = game.place(0, BuildingKind::Barracks, 28, 20);
    let home: Vec<_> = (0..20).map(|index| game.unit(CLUBMAN, 0, 18 + index % 10, 28 + index / 10)).collect();
    let away = game.unit(CLUBMAN, 0, 50, 50);
    game.order(0, Command::AdvanceAge { building: town });
    game.run(32);
    assert_eq!(game.world.player(0).age(), 2);
    assert!(home.iter().all(|id| game.world.kind_of(*id) == Some(CLUBMAN)));
    assert_eq!(game.world.trainable(0, BuildingKind::Barracks)[0], CLUBMAN, "yang dilatih juga masih lini lama");
    let before = game.stock(0, Resource::Food);
    game.order(0, Command::Upgrade { building: barracks, class: UnitClass::Inf });
    // Dua unit zaman 2: 2 × 60 × 1,12 Pangan.
    assert_eq!(before - game.stock(0, Resource::Food), 134);
    game.run(20);
    assert_eq!(game.world.trainable(0, BuildingKind::Barracks)[0], AXEMAN);
    game.run(21);
    assert!(home.iter().all(|id| game.world.kind_of(*id) == Some(AXEMAN)), "selesai dalam 20 detik");
    assert_eq!(game.world.kind_of(away), Some(CLUBMAN), "di luar wilayah sendiri");
    assert_eq!(game.world.hit_points(home[0]), Some(130), "110 × 1,18");
}

#[test]
fn zmn_4_players_behind_pay_less() {
    let mut game = Game::rich();
    let full = game.world.advance_cost(0).unwrap().total();
    assert_eq!(full, 300);
    game.world.set_age(1, 2);
    assert_eq!(game.world.advance_cost(0).unwrap().total(), 285);
    game.world.set_age(2, 3);
    assert_eq!(game.world.advance_cost(0).unwrap().total(), 270);
    // 400, 150, dan 150 dikurangi 5%, dibulatkan per sumber daya: 380 + 143 + 143.
    assert_eq!(game.world.advance_cost(1).unwrap().total(), 666);
    assert_eq!(game.world.advance_cost(2).unwrap().total(), 1300);
}

#[test]
fn eko_1_building_takes_time_and_builders_stay_to_work() {
    let mut game = Game::rich();
    let crew = game.workers(0, 2, 28, 24);
    game.order(0, Command::Build { units: crew.clone(), kind: BuildingKind::Farm, x: 28, y: 20, queued: false });
    let farm = game.world.building_ids(0, Some(BuildingKind::Farm))[0];
    assert!(!game.world.is_finished(farm));
    game.run(14);
    assert!(game.world.is_finished(farm));
    game.run(2);
    assert_eq!(game.income(0, Resource::Food), 60);
    // Dengan Shift, pekerja membangun berurutan lalu menganggur.
    let builder = game.workers(0, 1, 15, 28);
    for (index, queued) in [(0, false), (1, true)] {
        let kind = BuildingKind::House;
        game.order(0, Command::Build { units: builder.clone(), kind, x: 14 + 3 * index, y: 30, queued });
    }
    game.run(45);
    let houses = game.world.building_ids(0, Some(BuildingKind::House));
    assert_eq!(houses.iter().filter(|id| game.world.is_finished(**id)).count(), 2);
    assert!(game.world.idle_workers(0).contains(&builder[0]));
}

#[test]
fn eko_1_cancelling_returns_the_full_price() {
    let mut game = Game::rich();
    let town = game.town(0);
    let before = game.world.player(0).stock();
    game.order(0, Command::Train { building: town, unit: SCOUT });
    game.order(0, Command::AdvanceAge { building: town });
    game.order(0, Command::Cancel { building: town, index: 1 });
    game.order(0, Command::Cancel { building: town, index: 0 });
    assert_eq!(game.world.player(0).stock(), before);
    let crew = game.workers(0, 1, 28, 24);
    game.order(0, Command::Build { units: crew, kind: BuildingKind::Barracks, x: 28, y: 20, queued: false });
    let site = game.world.building_ids(0, Some(BuildingKind::Barracks))[0];
    game.order(0, Command::Cancel { building: site, index: 0 });
    assert_eq!(game.world.player(0).stock(), before);
    assert!(game.world.building_ids(0, Some(BuildingKind::Barracks)).is_empty());
}

/// Kayu awal yang habis tanpa Kamp Kayu tidak boleh membuat laga buntu.
#[test]
fn eko_5_first_lumber_camp_can_be_paid_with_food() {
    let mut game = Game::new();
    game.world.grant(0, &Cost { food: 150, wood: 100, ..Cost::default() });
    let price = |game: &Game| {
        let cost = game.world.building_cost(0, BuildingKind::LumberCamp);
        (cost.food, cost.wood)
    };
    assert_eq!((game.stock(0, Resource::Wood), price(&game)), (100, (0, 50)), "biasanya dibayar dengan Kayu");
    let cell = game.world.map().cell(30, 30).unwrap();
    game.world.set_deposit(cell, Some(Deposit::Forest), 500);
    let hands = game.workers(0, 2, 24, 24);
    let build = |game: &mut Game, kind, x, y| {
        game.order(0, Command::Build { units: hands.clone(), kind, x, y, queued: false });
        game.run(1);
    };
    build(&mut game, BuildingKind::House, 18, 25);
    assert_eq!(game.stock(0, Resource::Wood), 40);
    assert_eq!(price(&game), (50, 0), "Kayunya kurang, jadi Pangan");
    build(&mut game, BuildingKind::LumberCamp, 27, 27);
    assert_eq!((game.stock(0, Resource::Food), game.stock(0, Resource::Wood)), (100, 40));
    assert_eq!(price(&game), (0, 50), "yang kedua dibayar seperti biasa");
}

/// Membatalkan tapak yang dibayar dengan Pangan tidak boleh menjadi cara mendapat Kayu gratis.
#[test]
fn eko_5_cancelling_the_rescue_camp_gives_no_free_wood() {
    let mut game = Game::new();
    let cell = game.world.map().cell(30, 30).unwrap();
    game.world.set_deposit(cell, Some(Deposit::Forest), 500);
    let hands = game.workers(0, 1, 24, 24);
    let mut try_once = |wood: i32| {
        let had = game.stock(0, Resource::Wood);
        game.world.grant(0, &Cost { wood: wood - had, ..Cost::default() });
        let build =
            Command::Build { units: hands.clone(), kind: BuildingKind::LumberCamp, x: 27, y: 27, queued: false };
        game.order(0, build);
        let site = game.world.building_ids(0, Some(BuildingKind::LumberCamp))[0];
        game.order(0, Command::Cancel { building: site, index: 0 });
        assert!(game.world.building_ids(0, Some(BuildingKind::LumberCamp)).is_empty());
        game.stock(0, Resource::Wood)
    };
    assert_eq!(try_once(0), 0);
    assert_eq!(try_once(100), 100, "yang dibayar dengan Kayu tetap kembali penuh");
}

#[test]
fn eko_5_real_match_opening_is_playable() {
    // Modal awal cukup untuk pondok pemburu dan kamp kayu di dekat Balai Kota.
    for seed in 0..10 {
        let mut game = Game {
            world: World::new(
                &GameData::shipped(),
                &Scenario::Match {
                    seed,
                    size: 0,
                    kind: 0,
                    players: 2,
                    ages: [1, 10],
                    nations: Lineup::GENERIC,
                    crisis: false,
                    income: Scenario::EVEN,
                    teams: Scenario::FREE,
                },
            ),
            seq: 0,
        };
        let (x, y) = game.world.city_center(0).map(|(x, y)| (x / TILE, y / TILE)).unwrap();
        for kind in [BuildingKind::HuntersLodge, BuildingKind::LumberCamp, BuildingKind::Mine] {
            let spots = (-14..14).flat_map(|dy| (-14..14).map(move |dx| (x + dx, y + dy)));
            let fits = spots.filter(|(x, y)| game.world.can_place(0, kind, *x, *y)).count();
            assert!(fits > 5, "seed {seed}: {kind:?} hanya punya {fits} tempat");
        }
        game.run(1);
    }
}
