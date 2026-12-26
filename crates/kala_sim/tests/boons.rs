#![allow(clippy::unwrap_used)]
//! Kekuatan bangsa: efek §13.3 dan syaratnya (`BGS-19`), diuji dengan bangsa buatan.

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, Cost, EntityId, Pact, Resource, TILE, Terrain, UnitClass};
use kala_sim::Survey;

const CLUBMAN: u8 = 4;
const SIDE: u32 = 96;

fn paint(game: &mut Game, terrain: Terrain, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) {
    for y in ys {
        xs.clone().for_each(|x| game.world.set_terrain(y * SIDE + x, terrain));
    }
}

/// Lima pekerja di satu ladang di zaman 3. Tanpa kekuatan hasilnya 180 Pangan per menit.
fn farming(game: &mut Game) -> EntityId {
    game.world.set_age(0, 3);
    let farm = game.place(0, BuildingKind::Farm, 26, 22);
    let crew = game.workers(0, 5, 26, 22);
    game.work(0, &crew, farm);
    game.run(8);
    farm
}

/// Hasil ladang itu dengan kekuatan ini, setelah petanya disiapkan.
#[track_caller]
fn harvest(bonuses: &str, prepare: impl FnOnce(&mut Game)) -> i32 {
    let mut game = Game::nation(bonuses);
    game.run(1);
    prepare(&mut game);
    farming(&mut game);
    game.income(0, Resource::Food)
}

fn nothing(_: &mut Game) {}

/// Efek 10% dengan syarat ini.
fn tenth(when: &str) -> String {
    format!("(effect: Gather(resource: Food, percent: 10), when: {when})")
}

#[test]
fn bgs_19_gather_raises_one_resource_or_all() {
    assert_eq!(harvest("(effect: Gather(percent: 30))", nothing), 234);
    assert_eq!(harvest("(effect: Gather(resource: Food, percent: 10))", nothing), 198);
    assert_eq!(harvest("(effect: Gather(resource: Wood, percent: 10))", nothing), 180);
    assert_eq!(harvest("(effect: Gather(resource: Food, building: Some(Farm), percent: 10))", nothing), 198);
    assert_eq!(harvest("(effect: Gather(resource: Food, building: Some(Ranch), percent: 10))", nothing), 180);
}

#[test]
fn bgs_19_conditions_of_the_place() {
    let plain = |game: &mut Game| paint(game, Terrain::Mountain, 60..64, 60..64);
    assert_eq!(harvest(&tenth("Terrain([Grass])"), plain), 198);
    assert_eq!(harvest(&tenth("Terrain([Mountain])"), plain), 180);
    assert_eq!(harvest(&tenth("NearTerrain([Mountain], 3)"), plain), 180);
    let ridge = |game: &mut Game| paint(game, Terrain::Mountain, 31..33, 20..26);
    assert_eq!(harvest(&tenth("NearTerrain([Mountain], 3)"), ridge), 198);
    let house = |x: i32| {
        move |game: &mut Game| {
            game.place(0, BuildingKind::House, x, 22);
        }
    };
    assert_eq!(harvest(&tenth("Near([House], 4)"), house(32)), 198);
    assert_eq!(harvest(&tenth("Near([House], 4)"), house(36)), 180);
    assert_eq!(harvest(&tenth("Near([Barracks], 4)"), house(32)), 180);
    assert_eq!(harvest(&tenth("OwnTerritory"), nothing), 198);
    assert_eq!(harvest(&tenth("HomeIsland"), nothing), 198);
    assert_eq!(harvest(&tenth("All([Terrain([Grass]), Near([House], 4)])"), nothing), 180);
}

#[test]
fn bgs_19_conditions_of_the_nation() {
    assert_eq!(harvest(&tenth("AgeRange(3, 4)"), nothing), 198);
    assert_eq!(harvest(&tenth("AgeRange(1, 2)"), nothing), 180);
    assert_eq!(harvest(&tenth("LastCity"), nothing), 198);
    let second = |game: &mut Game| {
        game.place(0, BuildingKind::TownCenter, 20, 60);
    };
    assert_eq!(harvest(&tenth("LastCity"), second), 180);
    assert_eq!(harvest(&tenth("PerAge(max: 9)"), nothing), 216, "dua kali naik zaman");
    assert_eq!(harvest(&tenth("PerAge(max: 1)"), nothing), 198);
    let mut game = Game::nation(&tenth("OnAgeUp(60)"));
    game.run(1);
    farming(&mut game);
    assert_eq!(game.income(0, Resource::Food), 198);
    game.run(60);
    assert_eq!(game.income(0, Resource::Food), 180);
}

#[test]
fn bgs_19_multipliers_count_what_the_nation_has() {
    let houses = |game: &mut Game| {
        (0..5).for_each(|index| {
            game.place(0, BuildingKind::House, 12 + index * 3, 30);
        });
    };
    assert_eq!(harvest(&tenth("PerBuilding(kinds: [House], max: 3)"), houses), 234);
    assert_eq!(harvest(&tenth("PerBuilding(kinds: [House], every: 2, max: 9)"), houses), 216);
    let cities = |game: &mut Game| {
        game.place(0, BuildingKind::TownCenter, 20, 44);
        game.place(0, BuildingKind::TownCenter, 20, 84);
    };
    assert_eq!(harvest(&tenth("PerCityNear(tiles: 30, max: 5)"), cities), 216, "kota ketiga terlalu jauh");
    assert_eq!(harvest(&tenth("PerIslandCity(max: 6)"), cities), 198, "semuanya di satu daratan");
    let islands = |game: &mut Game| {
        paint(game, Terrain::Deep, 0..SIDE, 40..42);
        cities(game);
    };
    assert_eq!(harvest(&tenth("PerIslandCity(max: 6)"), islands), 216);
    let river = |game: &mut Game| {
        paint(game, Terrain::Riverbank, 10..30, 16..17);
        cities(game);
    };
    assert_eq!(harvest(&tenth("PerRiverCity(max: 5)"), river), 198);
    let gold = |game: &mut Game| {
        game.world.set_deposit(30 * SIDE + 12, Some(kala_data::Deposit::Gold), 500);
        game.place(0, BuildingKind::Mine, 13, 30);
    };
    assert_eq!(harvest(&tenth("PerGoldMine(max: 6)"), gold), 198);
    let forest = |amount: u16| {
        move |game: &mut Game| {
            for cell in (28..34).flat_map(|y| (10..15).map(move |x| y * SIDE + x)) {
                game.world.set_deposit(cell, Some(kala_data::Deposit::Forest), amount);
            }
        }
    };
    assert_eq!(harvest(&tenth("PerForest(max: 5)"), forest(300)), 198, "30 petak yang utuh");
    assert_eq!(harvest(&tenth("PerForest(max: 5)"), forest(100)), 180, "sudah ditebang sebagian");
    let treaties = |game: &mut Game| {
        game.world.settle_pact(0, 1, Pact::Peace);
        game.world.settle_pact(0, 2, Pact::Alliance);
    };
    assert_eq!(harvest(&tenth("PerPact(max: 5)"), treaties), 216);
    assert_eq!(harvest(&tenth("PerPartner(max: 5)"), treaties), 198);
    assert_eq!(harvest(&tenth("PerAlliance(max: 3)"), treaties), 198);
}

#[test]
fn bgs_19_income_without_workers() {
    let wealth = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 3);
        game.run(3);
        game.income(0, Resource::Wealth)
    };
    let tax = 18;
    assert_eq!(wealth(""), tax);
    assert_eq!(wealth("(effect: FlatIncome(resource: Wealth, amount: 40))"), tax + 40);
    assert_eq!(wealth("(effect: FlatIncome(resource: Wealth, workers: 2))"), tax + 72);
    // 2% dari 5.000 adalah 100, dibatasi 60.
    assert_eq!(wealth("(effect: Interest(resource: Wealth, percent: 2, max: 60))"), tax + 60);
    assert_eq!(wealth("(effect: Interest(resource: Wealth, percent: 1, max: 60))"), tax + 50);
}

#[test]
fn bgs_19_commerce_cap_rises_for_one_resource_or_all() {
    let flood =
        "(effect: FlatIncome(resource: Wealth, amount: 9000)), (effect: FlatIncome(resource: Food, amount: 9000))";
    let capped = |cap: &str| {
        let mut game = Game::nation(&format!("{flood}, {cap}"));
        game.world.set_age(0, 3);
        game.run(3);
        (game.income(0, Resource::Wealth), game.income(0, Resource::Food))
    };
    assert_eq!(capped("(effect: CommerceCap(percent: 20))"), (660, 660));
    assert_eq!(capped("(effect: CommerceCap(resource: Food, percent: 10))"), (550, 605));
}

#[test]
fn bgs_19_the_market_pays_better() {
    let quote = |bonuses: &str, sell: Resource| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 2);
        game.run(1);
        game.world.quote(0, sell, Resource::Food, 100)
    };
    assert_eq!(quote("", Resource::Wood), 80);
    assert_eq!(quote("(effect: MarketRate(percent: 15))", Resource::Wood), 92);
    assert_eq!(quote("(effect: Sell(resource: Wood, percent: 25))", Resource::Wood), 100);
    assert_eq!(quote("(effect: Sell(resource: Wood, percent: 25))", Resource::Mineral), 80);
    assert_eq!(quote("(effect: MarketFee(percent: -50))", Resource::Wood), 90);
}

#[test]
fn bgs_19_population_and_city_limits() {
    let room = |bonuses: &str, age: u8, houses: i32| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, age);
        (0..houses).for_each(|index| {
            game.place(0, BuildingKind::House, 10 + index * 3, 30);
        });
        game.run(2);
        game.world.player(0).population().1
    };
    assert_eq!(room("", 1, 1), 25);
    assert_eq!(room("(effect: HousePop(flat: 2))", 1, 1), 27);
    assert_eq!(room("", 1, 4), 30, "batas zaman 1");
    assert_eq!(room("(effect: PopCap(flat: 5))", 1, 4), 35);
    assert_eq!(room("(effect: PopCap(percent: 10))", 1, 4), 33);
    let mut game = Game::nation("(effect: CityLimit(max: 2))");
    game.world.set_age(0, 5);
    game.run(1);
    assert_eq!(game.world.city_limit(0), 2);
    game.world.set_age(0, 2);
}

#[test]
fn bgs_19_borders_influence_and_ruins() {
    let mut game = Game::nation("(effect: Border(flat: 2))");
    assert_eq!((game.world.territory_at(37, 22), game.world.territory_at(38, 22)), (Some(0), None), "14 + 2 petak");
    game.world.set_age(0, 2);
    assert_eq!((game.world.territory_at(38, 22), game.world.territory_at(39, 22)), (Some(0), None));

    let mut game = Game::nation("(effect: Influence(percent: 50))");
    game.world.set_age(0, 3);
    let town = game.world.place_neutral(BuildingKind::TownCenter, 46, 46).unwrap();
    game.place(0, BuildingKind::CultureHall, 14, 28);
    game.run(2);
    assert_eq!(game.world.influence(town, 0).1, 6, "4 ditambah separuhnya");

    let mut game = Game::nation("(effect: ExploreReward(percent: 50))");
    game.run(1);
    let before = game.stock(0, Resource::Food);
    game.world.place_site(BuildingKind::Ruins, 45, 45, 0).unwrap();
    game.unit(CLUBMAN, 0, 46, 48);
    game.run(2);
    assert_eq!(game.stock(0, Resource::Food) - before, 120);
}

#[test]
fn bgs_19_influence_immunity_keeps_rivals_out() {
    let rate = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        (0..3).for_each(|player| game.world.set_age(player, 3));
        let town = game.world.place_neutral(BuildingKind::TownCenter, 32, 20).unwrap();
        game.place(1, BuildingKind::CultureHall, 70, 76);
        game.world.enable_fog();
        game.unit(CLUBMAN, 1, 34, 26);
        game.world.settle_pact(0, 1, Pact::Peace);
        game.run(3);
        game.world.influence(town, 1).1
    };
    assert_eq!(rate(""), 4);
    assert_eq!(rate("(effect: InfluenceImmune)"), 0);
}

fn seize(game: &mut Game, city: EntityId, by: u8, x: i32, y: i32, seconds: u32) {
    game.world.hurt_building(city, 1_000_000);
    (0..4).for_each(|index| {
        game.unit(5, by, x + index, y);
    });
    game.run(seconds);
}

#[test]
fn bgs_19_capture_time_unrest_and_what_follows() {
    let taken = |bonuses: &str, seconds: u32| {
        let mut game = Game::rival_nation(bonuses);
        let city = game.place(1, BuildingKind::TownCenter, 70, 45);
        game.run(1);
        seize(&mut game, city, 0, 70, 50, seconds);
        game.world.owner(city) == Some(0)
    };
    assert!(taken("", 16));
    assert!(!taken("(effect: CaptureTime(percent: 100))", 28));
    assert!(taken("(effect: CaptureTime(percent: 100))", 31));

    let income = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let city = game.place(1, BuildingKind::TownCenter, 70, 45);
        let farm = game.place(1, BuildingKind::Farm, 76, 45);
        game.run(1);
        seize(&mut game, city, 0, 70, 50, 16);
        let crew = game.workers(0, 5, 76, 45);
        game.work(0, &crew, farm);
        game.run(5);
        game.income(0, Resource::Food)
    };
    assert_eq!(income(""), 75);
    assert_eq!(income("(effect: Unrest(percent: -100))"), 150);
    assert_eq!(income(&format!("(effect: Unrest(percent: -100)), {}", tenth("PerTakenIsland(max: 5)"))), 165);
}

#[test]
fn bgs_19_stock_can_be_protected_and_plundered() {
    let looted = |mut game: Game| {
        game.run(1);
        let farm = game.place(1, BuildingKind::Farm, 76, 72);
        let before = game.stock(0, Resource::Food);
        let raiders: Vec<EntityId> = (0..6).map(|index| game.unit(CLUBMAN, 0, 74 + index, 77)).collect();
        game.order(0, Command::Attack { units: raiders, target: farm, queued: false });
        game.run(20);
        assert!(!game.world.is_finished(farm));
        game.stock(0, Resource::Food) - before
    };
    assert_eq!(looted(Game::rich()), 750, "15% dari 5.000");
    assert_eq!(looted(Game::rival_nation("(effect: LootProtect(percent: 60))")), 300);
    assert_eq!(looted(Game::rival_nation("(effect: LootProtect(resource: Food, percent: 100))")), 0);
    assert_eq!(looted(Game::rival_nation("(effect: LootProtect(resource: Wood, percent: 100))")), 750);
    assert_eq!(looted(Game::nation("(effect: Plunder(who: (classes: [Inf]), percent: 100))")), 1500);
    assert_eq!(looted(Game::nation("(effect: Plunder(who: (classes: [Cav]), percent: 100))")), 750);
}

#[test]
fn bgs_19_deposits_last_longer_and_regrow_faster() {
    let dug = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let cell = 30 * SIDE + 16;
        game.world.set_deposit(cell, Some(kala_data::Deposit::Metal), 1000);
        let mine = game.place(0, BuildingKind::Mine, 17, 30);
        let crew = game.workers(0, 5, 17, 32);
        game.work(0, &crew, mine);
        game.run(60);
        assert_eq!(game.income(0, Resource::Mineral), 150);
        1000 - i32::from(game.world.map().deposit_at(cell).unwrap().1)
    };
    let plain = dug("");
    assert!((140..=150).contains(&plain), "{plain}");
    assert!((dug("(effect: DepositLife(deposits: [Metal], percent: 100))") * 2 - plain).abs() <= 2);
    assert_eq!(dug("(effect: DepositLife(deposits: [Oil], percent: 100))"), plain);
    assert!(
        (dug("(effect: DepositLife(deposits: [Metal], percent: 100), when: Terrain([Desert]))") - plain).abs() <= 1
    );

    let grown = |bonuses: &str, x: u32| {
        let mut game = Game::nation(bonuses);
        let cell = 30 * SIDE + x;
        game.world.set_deposit(cell, Some(kala_data::Deposit::Forest), 10);
        let period = game.world.data().deposit(kala_data::Deposit::Forest).unwrap().regrow_seconds;
        game.run(period as u32 * 4);
        i32::from(game.world.map().deposit_at(cell).unwrap().1) - 10
    };
    assert_eq!(grown("", 16), 4);
    assert_eq!(grown("(effect: DepositLife(deposits: [Forest], regrow: 100))", 16), 8);
    assert_eq!(grown("(effect: DepositLife(deposits: [Forest], regrow: 100))", 90), 4, "di luar wilayahnya");
}

#[test]
fn bgs_19_trade_routes_earn_more() {
    let earned = |mut game: Game, owner: u8| {
        (0..3).for_each(|player| game.world.set_age(player, 3));
        game.place(0, BuildingKind::Market, 20, 26);
        let town = if owner == 0 { game.place(0, BuildingKind::TownCenter, 20, 74) } else { game.town(owner) };
        game.world.settle_pact(0, 1, Pact::Trade);
        let cart = game.unit(game.kind("caravan"), 0, 24, 30);
        game.order(0, Command::Route { units: vec![cart], to: town, queued: false });
        game.run(100);
        (game.world.route_income(cart).unwrap(), game.income(1, Resource::Wealth))
    };
    let plain = earned(Game::rich(), 0).0;
    let near = |bonuses: &str, percent: i32| {
        let more = earned(Game::nation(bonuses), 0).0;
        assert!((more * 100 - plain * (100 + percent)).abs() <= 150, "{more} dibanding {plain}");
    };
    near("(effect: TradeIncome(route: Land, percent: 20))", 20);
    near("(effect: TradeIncome(route: Sea, percent: 20))", 0);
    near("(effect: TradeIncome(route: All, percent: 20), when: NearTerrain([Mountain], 3))", 0);
    let host = earned(Game::rich(), 1);
    let paid = earned(Game::rival_nation("(effect: TradeIncome(route: Guests, percent: 30))"), 1);
    assert_eq!(paid.0, host.0, "pemilik karavannya tidak dirugikan");
    assert!((paid.1 - host.1 - host.0 * 30 / 100).abs() <= 1, "{paid:?} dibanding {host:?}");
}

#[test]
fn bgs_19_costs_and_their_40_percent_floor() {
    let unit = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.run(1);
        let cost = game.world.unit_cost(0, CLUBMAN);
        (cost.food, cost.mineral)
    };
    assert_eq!(unit(""), (60, 20));
    assert_eq!(unit("(effect: Cost(of: Training, percent: -10))"), (54, 18));
    assert_eq!(unit("(effect: Cost(of: Units((classes: [Inf])), percent: -10))"), (54, 18));
    assert_eq!(unit("(effect: Cost(of: Units((classes: [Cav])), percent: -10))"), (60, 20));
    assert_eq!(unit("(effect: Cost(of: Units((ages: Some((2, 3)))), percent: -10))"), (60, 20));
    assert_eq!(unit("(effect: Cost(of: Training, resource: Food, percent: -10))"), (54, 20));
    let deep = "(effect: Cost(of: Training, percent: -30)), (effect: Cost(of: Units((classes: [Inf])), percent: -30))";
    assert_eq!(unit(deep), (36, 12), "TMP-1: paling banyak -40%");

    let building = |bonuses: &str, kind: BuildingKind| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 9);
        game.run(1);
        let cost = game.world.building_cost(0, kind);
        (cost.wood, cost.mineral)
    };
    let fifth = |of: &str| format!("(effect: Cost(of: {of}, percent: -20))");
    assert_eq!(building(&fifth("Buildings([House])"), BuildingKind::House), (48, 0));
    assert_eq!(building(&fifth("Buildings([])"), BuildingKind::Tower), (0, 80));
    assert_eq!(building(&fifth("Civil"), BuildingKind::House), (48, 0));
    assert_eq!(building(&fifth("Civil"), BuildingKind::Tower), (0, 100));
    assert_eq!(building(&fifth("BuildingsOf(1, 1)"), BuildingKind::House), (48, 0));
    assert_eq!(building(&fifth("BuildingsOf(2, 3)"), BuildingKind::House), (60, 0));

    let basket = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.run(1);
        game.world.research_cost(0, 0).food
    };
    assert_eq!(basket(&fifth("Research")), 24);
    assert_eq!(basket(&fifth("Techs(category: Some(Economy))")), 24);
    assert_eq!(basket(&fifth("Techs(category: Some(Military))")), 30);
    assert_eq!(basket(&fifth("Techs(ages: Some((2, 10)))")), 30);

    let hired = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 3);
        let camp = game.world.place_site(BuildingKind::Camp, 30, 40, 0).unwrap();
        game.unit(CLUBMAN, 0, 30, 44);
        game.run(1);
        let before = game.stock(0, Resource::Wealth);
        game.order(0, Command::Hire { camp, class: UnitClass::Inf });
        before - game.stock(0, Resource::Wealth)
    };
    let price = hired("");
    assert!(price > 0);
    assert_eq!(hired(&fifth("Hires")), (price * 80 + 50) / 100);
}

#[test]
fn bgs_19_some_buildings_are_free_or_cheaper_in_the_right_place() {
    let build = |game: &mut Game, kind: BuildingKind, x: u16, y: u16| {
        let before = game.stock(0, Resource::Wood);
        let crew = game.workers(0, 5, i32::from(x) + 4, i32::from(y) + 4);
        game.order(0, Command::Build { units: crew, kind, x, y, queued: false });
        before - game.stock(0, Resource::Wood)
    };
    let mut game = Game::nation("(effect: Cost(of: Buildings([House]), percent: -100), when: First)");
    game.run(1);
    assert_eq!(game.world.building_cost(0, BuildingKind::House), Cost::default());
    assert_eq!(build(&mut game, BuildingKind::House, 14, 30), 0, "yang pertama gratis, tanpa batas 40%");
    assert_eq!(build(&mut game, BuildingKind::House, 18, 30), 60);
    // Yang gratis tidak menghasilkan uang saat dibatalkan.
    let free = game.world.building_ids(0, Some(BuildingKind::House))[0];
    let before = game.stock(0, Resource::Wood);
    game.order(0, Command::Cancel { building: free, index: 0 });
    assert_eq!(game.stock(0, Resource::Wood), before);
    assert_eq!(game.world.building_cost(0, BuildingKind::House), Cost::default(), "boleh dicoba lagi");

    let mut game =
        Game::nation("(effect: Cost(of: Buildings([House]), percent: -30), when: NearTerrain([Mountain], 3))");
    paint(&mut game, Terrain::Mountain, 10..12, 28..34);
    game.run(1);
    assert_eq!(build(&mut game, BuildingKind::House, 13, 30), 42);
    assert_eq!(build(&mut game, BuildingKind::House, 26, 30), 60);
    let near = game.world.building_ids(0, Some(BuildingKind::House))[0];
    let before = game.stock(0, Resource::Wood);
    game.order(0, Command::Cancel { building: near, index: 0 });
    assert_eq!(game.stock(0, Resource::Wood) - before, 42, "kembali sebanyak yang dibayar");

    let rebuilt = "(effect: Cost(of: Buildings([]), percent: -40), when: Rebuilt)";
    let mut game = Game::nation(rebuilt);
    let old = game.place(0, BuildingKind::House, 14, 30);
    game.run(1);
    let full = game.world.building_cost(0, BuildingKind::House).wood;
    let raiders: Vec<EntityId> = (0..6).map(|index| game.unit(CLUBMAN, 1, 12 + index, 34)).collect();
    game.order(1, Command::Attack { units: raiders.clone(), target: old, queued: false });
    game.run(25);
    assert!(!game.world.is_finished(old));
    assert_eq!(game.world.building_cost(0, BuildingKind::House).wood, (full * 60 + 50) / 100);
    raiders.into_iter().for_each(|unit| {
        game.world.despawn(unit);
    });
    build(&mut game, BuildingKind::House, 14, 30);
    assert_eq!(game.world.building_cost(0, BuildingKind::House).wood, full, "satu pengganti untuk satu yang hancur");

    // Pasukan payung dilatih di Pangkalan Udara.
    let mut game = Game::nation("(effect: Cost(of: Units((classes: [Inf])), percent: -30), when: Inside([AirBase]))");
    game.world.set_age(0, 8);
    game.run(1);
    let kind = game.kind("assault-infantry");
    let at = |building: BuildingKind| game.world.unit_cost_at(0, building, kind).total();
    let full = Game::rich();
    let mut full = full;
    full.world.set_age(0, 8);
    let plain = |building: BuildingKind| full.world.unit_cost_at(0, building, kind).total();
    assert_eq!(at(BuildingKind::Barracks), plain(BuildingKind::Barracks));
    let ratio = at(BuildingKind::AirBase) * 100 / plain(BuildingKind::AirBase);
    assert!((69..=71).contains(&ratio), "{ratio}");
}

#[test]
fn bgs_19_work_takes_less_time() {
    let trained = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let barracks = game.place(0, BuildingKind::Barracks, 26, 22);
        let house = game.place(0, BuildingKind::House, 14, 30);
        game.run(1);
        assert!(game.world.is_finished(house));
        let before = game.world.ids().len();
        game.order(0, Command::Train { building: barracks, unit: CLUBMAN });
        (1_i32..400).find(|_| {
            game.world.step();
            game.world.ids().len() > before
        })
    };
    assert_eq!(trained(""), Some(119));
    assert_eq!(trained("(effect: Time(of: Training, percent: -50))"), Some(59));
    assert_eq!(trained("(effect: Time(of: Units((classes: [Inf])), percent: -50))"), Some(59));
    assert_eq!(trained("(effect: Time(of: Units((classes: [Cav])), percent: -50))"), Some(119));

    let built = |bonuses: &str, hands: i32| {
        let mut game = Game::nation(bonuses);
        let house = game.world.place_building(0, BuildingKind::Barracks, 14, 30, false).unwrap();
        let crew = game.workers(0, hands, 14, 34);
        game.run(1);
        game.work(0, &crew, house);
        (1_i32..900).find(|_| {
            game.world.step();
            game.world.is_finished(house)
        })
    };
    let (alone, five) = (built("", 1).unwrap(), built("", 5).unwrap());
    let quick = built("(effect: Time(of: Buildings([Barracks]), percent: -20))", 1).unwrap();
    assert!((quick - 10 - (alone - 10) * 80 / 100).abs() <= 8, "{quick} dibanding {alone}");
    // Gotong royong: lima pekerja atau lebih.
    let shared = "(effect: Time(of: Buildings([]), percent: -15), when: Builders(5))";
    assert_eq!(built(shared, 1), Some(alone));
    assert!(built(shared, 5).unwrap() < five);

    let mut game = Game::nation("(effect: Time(of: Policy, percent: -100))");
    game.world.set_age(0, 3);
    game.run(1);
    game.order(0, Command::Policy { policy: kala_data::Policy::Agrarian });
    game.order(0, Command::Policy { policy: kala_data::Policy::Trade });
    assert_eq!(game.world.player(0).policy(), Some(kala_data::Policy::Trade));
}

#[test]
fn bgs_19_buildings_unlock_early() {
    let mut game = Game::nation("(effect: Unlock(building: University, age: 2))");
    game.world.set_age(0, 2);
    game.world.set_age(1, 2);
    game.run(1);
    assert!(game.world.can_place(0, BuildingKind::University, 26, 22));
    assert!(!game.world.can_place(1, BuildingKind::University, 76, 72));
    let worker = game.workers(0, 1, 26, 30)[0];
    let offered = |game: &Game, player: u8, unit: EntityId| {
        game.world.panel(player, &[unit]).buttons.iter().any(|button| button.key == "building-university")
    };
    assert!(offered(&game, 0, worker), "tombolnya ikut muncul");
}

#[test]
fn bgs_19_unit_stats_and_the_60_percent_ceiling() {
    let numbers = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.run(1);
        game.world.fighting_numbers(0, CLUBMAN)
    };
    assert_eq!(numbers(""), (110, 11, 2));
    let stat = |stat: &str, change: &str| format!("(effect: Stat(stat: {stat}, who: (classes: [Inf]), {change}))");
    assert_eq!(numbers(&stat("Hp", "percent: 10")), (121, 11, 2));
    assert_eq!(numbers(&stat("Attack", "flat: 2")), (110, 13, 2));
    assert_eq!(numbers(&stat("Armor", "flat: 1")), (110, 11, 3));
    assert_eq!(numbers(&stat("Hp", "percent: 100")), (176, 11, 2), "TMP-1");
    assert_eq!(numbers("(effect: Stat(stat: Hp, who: (classes: [Cav]), percent: 10))"), (110, 11, 2));

    let mut game = Game::nation(&stat("Speed", "percent: 100"));
    game.run(1);
    let runner = game.unit(CLUBMAN, 0, 20, 40);
    let walker = game.unit(CLUBMAN, 2, 20, 44);
    for (player, unit, y) in [(0, runner, 40), (2, walker, 44)] {
        game.order(
            player,
            Command::Move { units: vec![unit], x: 60 * TILE, y: y * TILE, attack: false, queued: false },
        );
    }
    game.run(10);
    let gone = |unit| game.world.position(unit).unwrap().0 - 20 * TILE;
    let ratio = gone(runner) * 100 / gone(walker);
    assert!((155..=163).contains(&ratio), "kecepatan juga paling banyak +60%: {ratio}");

    let ferry = "(effect: Stat(stat: Capacity, who: (kin: [Ferry]), percent: 100))";
    let mut game = Game::nation(ferry);
    paint(&mut game, Terrain::Deep, 30..40, 30..40);
    let ship = game.unit(game.kind("transport-ship"), 0, 34, 34);
    game.run(1);
    assert_eq!(game.shown(0, ship).load, Some([0, 24]));
}

#[test]
fn bgs_19_a_faster_rate_shortens_the_pause() {
    let hits = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let unit = game.unit(CLUBMAN, 0, 60, 40);
        let wall = game.place(1, BuildingKind::Barracks, 61, 39);
        game.run(1);
        let full = game.hp(wall);
        game.order(0, Command::Attack { units: vec![unit], target: wall, queued: false });
        game.run(20);
        full - game.hp(wall)
    };
    let (plain, fast) = (hits(""), hits("(effect: Stat(stat: Rate, who: (classes: [Inf]), percent: 25))"));
    assert!((fast * 100 / plain - 125).abs() <= 7, "{fast} dibanding {plain}");
}

/// Serangan yang tampil di HUD untuk satu infanteri di (40, 40), setelah persiapan.
fn attack_with(bonuses: &str, prepare: impl FnOnce(&mut Game)) -> i32 {
    let mut game = Game::nation(bonuses);
    prepare(&mut game);
    let unit = game.unit(CLUBMAN, 0, 40, 40);
    game.run(2);
    game.shown(0, unit).attack
}

#[test]
fn bgs_19_unit_bonuses_depend_on_where_they_stand() {
    let half = |when: &str| format!("(effect: Stat(stat: Attack, percent: 50), when: {when})");
    let hills = |game: &mut Game| paint(game, Terrain::Swamp, 38..43, 38..43);
    assert_eq!(attack_with(&half("Terrain([Swamp])"), hills), 17, "11 ditambah separuhnya");
    assert_eq!(attack_with(&half("Terrain([Snow])"), hills), 11);
    let camp = |game: &mut Game| {
        game.place(0, BuildingKind::TownCenter, 40, 46);
    };
    assert_eq!(attack_with(&half("Near([TownCenter], 8)"), camp), 17);
    assert_eq!(attack_with(&half("Near([TownCenter], 8)"), nothing), 11);
    assert_eq!(attack_with(&half("OwnTerritory"), camp), 17);
    assert_eq!(attack_with(&half("OwnTerritory"), nothing), 11);
    assert_eq!(attack_with(&half("HomeIsland"), nothing), 17);
    let moat = |game: &mut Game| paint(game, Terrain::Deep, 0..SIDE, 30..32);
    assert_eq!(attack_with(&half("HomeIsland"), moat), 11);
    assert_eq!(attack_with(&half("InFormation(Line)"), nothing), 17);
    assert_eq!(attack_with(&half("InFormation(Box)"), nothing), 11);
    let friends = |count: i32| {
        move |game: &mut Game| {
            (0..count).for_each(|index| {
                game.unit(CLUBMAN, 0, 39 + index % 3, 41 + index / 3);
            });
        }
    };
    assert_eq!(attack_with(&half("Ranks(count: 5, tiles: 3)"), friends(5)), 17);
    assert_eq!(attack_with(&half("Ranks(count: 5, tiles: 3)"), friends(4)), 11);
    assert_eq!(attack_with(&half("AfterCityLost(120)"), nothing), 11);
}

#[test]
fn bgs_19_losing_a_city_steels_the_army() {
    let mut game = Game::nation("(effect: Stat(stat: Attack, percent: 20), when: AfterCityLost(30))");
    let city = game.place(0, BuildingKind::TownCenter, 20, 60);
    game.run(1);
    seize(&mut game, city, 1, 20, 65, 16);
    assert_eq!(game.world.owner(city), Some(1));
    game.run(2);
    assert_eq!(game.world.fighting_numbers(0, CLUBMAN).1, 13);
    game.run(30);
    assert_eq!(game.world.fighting_numbers(0, CLUBMAN).1, 11);
}

#[test]
fn bgs_19_landing_troops_strike_harder_for_a_while() {
    let mut game = Game::nation("(effect: Stat(stat: Attack, percent: 50), when: JustLanded(20))");
    paint(&mut game, Terrain::Deep, 30..40, 30..40);
    let ship = game.unit(game.kind("transport-ship"), 0, 32, 34);
    let unit = game.unit(CLUBMAN, 0, 28, 34);
    game.order(0, Command::Board { units: vec![unit], into: ship, queued: false });
    game.run(8);
    assert_eq!(game.world.guests_of(ship), [unit]);
    game.order(0, Command::Unload { from: vec![ship], x: -1, y: -1 });
    game.run(2);
    assert_eq!(game.shown(0, unit).attack, 17);
    game.run(20);
    assert_eq!(game.shown(0, unit).attack, 11);
}

#[test]
fn bgs_19_enemies_can_be_slowed_on_home_ground() {
    let gone = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        paint(&mut game, Terrain::Swamp, 0..SIDE, 28..32);
        let raider = game.unit(CLUBMAN, 1, 10, 30);
        game.world.settle_pact(0, 1, Pact::War);
        game.run(1);
        game.order(1, Command::Move { units: vec![raider], x: 40 * TILE, y: 30 * TILE, attack: false, queued: false });
        game.run(8);
        game.world.position(raider).unwrap().0 - 10 * TILE
    };
    let slow = "(effect: Stat(stat: Speed, percent: -20), when: All([Terrain([Swamp]), OwnTerritory]), foes: true)";
    let ratio = gone(slow) * 100 / gone("");
    assert!((76..=84).contains(&ratio), "{ratio}");
}

#[test]
fn bgs_19_damage_taken_and_first_strike() {
    let lost = |bonuses: &str, kind: &str| {
        let mut game = Game::nation(bonuses);
        let unit = game.unit(CLUBMAN, 0, 40, 40);
        game.run(2);
        let before = game.hp(unit);
        game.world.shoot(unit, 40, game.kind(kind));
        before - game.hp(unit)
    };
    let plain = lost("", "clubman");
    assert_eq!(plain, 38);
    assert_eq!(lost("(effect: DamageTaken(percent: -50))", "clubman"), 19);
    let bolts = "(effect: DamageTaken(from: [Rng], percent: -50))";
    assert_eq!((lost(bolts, "clubman"), lost(bolts, "archer") * 2), (38, lost("", "archer")));
    // HP bersyarat terasa sebagai kerusakan yang lebih kecil.
    assert_eq!(lost("(effect: Stat(stat: Hp, percent: 25), when: OwnTerritory)", "clubman"), 38);
    assert_eq!(lost("(effect: Stat(stat: Hp, percent: 25), when: HomeIsland)", "clubman"), 30);

    let fort = |bonuses: &str, kind: &str| {
        let mut game = Game::rival_nation(bonuses);
        game.world.set_age(1, 4);
        let fort = game.place(1, BuildingKind::Fortress, 60, 40);
        let gun = game.unit(game.kind(kind), 0, 57, 41);
        game.world.set_age(0, 2);
        game.run(1);
        let full = game.hp(fort);
        game.order(0, Command::Attack { units: vec![gun], target: fort, queued: false });
        game.run(1);
        full - game.hp(fort)
    };
    let shield = "(effect: DamageTaken(buildings: [Fortress], from: [Sge], percent: -50))";
    let (ram, less) = (fort("", "ram"), fort(shield, "ram"));
    assert!(ram > 0 && (less * 2 - ram).abs() <= 1, "{less} dibanding {ram}");

    let blows = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let unit = game.unit(CLUBMAN, 0, 60, 40);
        let wall = game.place(1, BuildingKind::Barracks, 61, 39);
        game.run(1);
        let mut blows = Vec::new();
        let mut before = game.hp(wall);
        game.order(0, Command::Attack { units: vec![unit], target: wall, queued: false });
        for _ in 0..40 {
            game.world.step();
            if game.hp(wall) != before {
                blows.push(before - game.hp(wall));
                before = game.hp(wall);
            }
        }
        blows
    };
    let blows = blows("(effect: FirstStrike(who: (classes: [Inf]), percent: 100))");
    assert!(blows[0] > blows[1] && blows[1] == blows[2], "{blows:?}");
}

#[test]
fn bgs_19_poison_wears_the_target_down() {
    let mut game = Game::nation("(effect: Poison(who: (classes: [Rng]), percent: 10, seconds: 5))");
    let thrower = game.unit(game.kind("stone-thrower"), 0, 60, 40);
    let target = game.unit(CLUBMAN, 1, 63, 40);
    game.run(1);
    game.world.despawn(thrower);
    let struck = game.hp(target);
    assert!(struck < 110);
    game.run(8);
    assert_eq!(struck - game.hp(target), 11, "10% dari 110");
}

#[test]
fn bgs_19_veterans_rise_faster() {
    let rank = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let hero = game.unit(CLUBMAN, 0, 40, 40);
        game.run(1);
        for index in 0..4 {
            let prey = game.unit(CLUBMAN, 1, 41, 40 + index % 2);
            game.world.hurt_unit(prey, 1000);
            game.run(3);
        }
        game.world.rank_of(hero)
    };
    assert_eq!(rank(""), Some(0), "butuh lima unit");
    assert_eq!(rank("(effect: Veterancy(who: (classes: [Inf]), percent: 25))"), Some(1));
}

#[test]
fn bgs_19_units_and_buildings_recover() {
    let gained = |bonuses: &str, wait: u32, prepare: &dyn Fn(&mut Game)| {
        let mut game = Game::nation(bonuses);
        prepare(&mut game);
        let unit = game.unit(CLUBMAN, 0, 40, 40);
        game.world.hurt_unit(unit, 100);
        game.run(wait);
        let before = game.hp(unit);
        game.run(10);
        game.hp(unit) - before
    };
    let none = |_: &mut Game| {};
    assert_eq!(gained("", 12, &none), 0);
    let mend = |when: &str| format!("(effect: Heal(of: Units(()), per_10k: 100), when: {when})");
    assert_eq!(gained(&mend("OutOfCombat"), 12, &none), 10, "1% dari 110 tiap detik");
    assert_eq!(gained(&mend("All([OwnTerritory, OutOfCombat])"), 12, &none), 0);
    let clinic = |game: &mut Game| {
        game.world.set_age(0, 4);
        game.place(0, BuildingKind::Hospital, 42, 40);
    };
    let plain = gained("", 1, &clinic);
    assert!(plain > 0);
    let better = |bonuses: &str| gained(bonuses, 1, &clinic);
    assert_eq!(better("(effect: Heal(of: Units(()), percent: 100))"), plain * 2);

    let mut game = Game::nation("(effect: Heal(of: Buildings([]), per_10k: 100), when: OutOfCombat)");
    let hall = game.place(0, BuildingKind::Barracks, 26, 22);
    game.run(1);
    game.world.hurt_building(hall, 300);
    let before = game.hp(hall);
    game.run(9);
    assert_eq!(game.hp(hall), before, "masih dianggap bertempur");
    game.run(12);
    assert!((80..=110).contains(&(game.hp(hall) - before)), "{}", game.hp(hall) - before);
}

#[test]
fn bgs_19_garrisons_fight_and_rest_better() {
    let town = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        let city = game.town(0);
        let squad: Vec<EntityId> = (0..10).map(|index| game.unit(CLUBMAN, 0, 20 + index % 5, 25 + index / 5)).collect();
        game.world.hurt_unit(squad[0], 60);
        game.order(0, Command::Board { units: squad.clone(), into: city, queued: false });
        game.run(8);
        let before = game.hp(squad[0]);
        game.run(5);
        (game.shown(0, city).attack, game.hp(squad[0]) - before)
    };
    assert_eq!(town(""), (18, 0), "12 ditambah 5% untuk tiap orang");
    assert_eq!(town("(effect: Garrison(percent: 100))"), (24, 0));
    assert_eq!(town("(effect: Garrison(heal_per_10k: 100))"), (18, 5));
}

#[test]
fn bgs_19_building_stats() {
    let tower = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        game.world.set_age(0, 2);
        let tower = game.place(0, BuildingKind::Tower, 26, 22);
        game.run(2);
        let shown = game.shown(0, tower);
        assert_eq!(shown.hp, shown.max_hp, "persentase HP-nya tetap");
        (shown.max_hp, shown.attack, shown.range)
    };
    let (hp, attack, range) = tower("");
    let stat = |stat: &str, change: &str| format!("(effect: BuildingStat(stat: {stat}, buildings: [Tower], {change}))");
    assert_eq!(tower(&stat("Hp", "percent: 20")), ((hp * 120 + 50) / 100, attack, range));
    assert_eq!(tower(&stat("Hp", "percent: 90")).0, (hp * 160 + 50) / 100, "TMP-1");
    assert_eq!(tower(&stat("Attack", "percent: 50")).1, (attack * 150 + 50) / 100);
    assert_eq!(tower(&stat("Range", "flat: 2")), (hp, attack, range + 20));
    let dry = "(effect: BuildingStat(stat: Hp, percent: 20), when: Terrain([Desert]))";
    assert_eq!(tower(dry).0, hp);
    assert_eq!(tower("(effect: BuildingStat(stat: Hp, buildings: [Fortress], percent: 20))").0, hp);

    // Syarat yang berubah di tengah laga mempertahankan persentase HP.
    let mut game = Game::nation("(effect: BuildingStat(stat: Hp, percent: 50), when: LastCity)");
    let city = game.town(0);
    game.run(2);
    let strong = game.shown(0, city).max_hp;
    game.world.hurt_building(city, strong / 2);
    game.place(0, BuildingKind::TownCenter, 20, 60);
    game.run(2);
    let shown = game.shown(0, city);
    assert_eq!(shown.max_hp, (strong * 2 + 1) / 3);
    assert_eq!(shown.hp * 100 / shown.max_hp, 50);
}

#[test]
fn bgs_19_attrition_and_supply() {
    // Unit pemain 0 di wilayah pemain 1 yang sudah di zaman 3, selama 20 detik.
    let worn = |mut game: Game, prepare: &dyn Fn(&mut Game)| {
        (0..3).for_each(|player| game.world.set_age(player, 3));
        prepare(&mut game);
        let raider = game.unit(CLUBMAN, 0, 70, 82);
        game.world.settle_pact(0, 1, Pact::War);
        game.run(20);
        110 - game.hp(raider)
    };
    let none = |_: &mut Game| {};
    let desert = |game: &mut Game| paint(game, Terrain::Desert, 66..75, 78..87);
    assert_eq!(worn(Game::rich(), &none), 5, "10 detik × 0,5%");
    assert_eq!(worn(Game::rival_nation("(effect: Attrition(percent: 100))"), &none), 11);
    assert_eq!(worn(Game::rival_nation("(effect: Attrition(percent: 100), when: Terrain([Desert]))"), &none), 5);
    let dunes = worn(Game::rich(), &desert);
    assert!(worn(Game::rival_nation("(effect: Attrition(percent: 100), when: Terrain([Desert]))"), &desert) > dunes);
    assert_eq!(worn(Game::nation("(effect: AttritionImmune())"), &none), 0);
    assert_eq!(worn(Game::nation("(effect: AttritionImmune(), when: Terrain([Desert]))"), &none), 5);
    assert_eq!(worn(Game::nation("(effect: AttritionImmune(), when: Terrain([Desert]))"), &desert), 0);
    assert_eq!(worn(Game::nation("(effect: Supply(grace: 60))"), &none), 0);
    assert_eq!(worn(Game::nation("(effect: Supply(everywhere: true), when: AgeRange(3, 4))"), &none), 0);
    let wagon = |game: &mut Game| {
        let kind = game.kind("supply-wagon");
        game.unit(kind, 0, 70, 92);
    };
    assert_eq!(worn(Game::rich(), &wagon), 5, "gerobaknya 10 petak jauhnya");
    assert_eq!(worn(Game::nation("(effect: Supply(percent: 50))"), &wagon), 0);
}

#[test]
fn bgs_19_familiar_ground_does_not_slow_them() {
    let gone = |bonuses: &str| {
        let mut game = Game::nation(bonuses);
        paint(&mut game, Terrain::Swamp, 0..SIDE, 38..43);
        let unit = game.unit(CLUBMAN, 0, 20, 40);
        game.run(1);
        game.order(0, Command::Move { units: vec![unit], x: 60 * TILE, y: 40 * TILE, attack: false, queued: false });
        game.run(8);
        game.world.position(unit).unwrap().0 - 20 * TILE
    };
    let (plain, sure) = (gone(""), gone("(effect: TerrainImmune(terrain: [Swamp]))"));
    assert!(sure * 100 / plain > 120, "{sure} dibanding {plain}");
    assert_eq!(gone("(effect: TerrainImmune(terrain: [Snow]))"), plain);
    assert_eq!(gone("(effect: TerrainImmune(who: (classes: [Cav]), terrain: [Swamp]))"), plain);
}

fn spotted(game: &Game, player: u8) -> usize {
    let mut survey = Survey::default();
    game.world.view(player).survey(&mut survey);
    survey.enemies.len()
}

#[test]
fn bgs_19_hidden_until_close_or_fighting() {
    let mut game = Game::nation("(effect: Stealth(tiles: 2), when: Terrain([Swamp]))");
    paint(&mut game, Terrain::Swamp, 38..46, 38..43);
    game.world.enable_fog();
    let hidden = game.unit(CLUBMAN, 0, 40, 40);
    // Tentara yang agresif akan menyerang dan membuka dirinya sendiri.
    game.order(0, Command::Stance { units: vec![hidden], stance: kala_data::Stance::HoldFire });
    game.unit(1, 1, 45, 40);
    game.run(2);
    assert_eq!(spotted(&game, 1), 0, "5 petak jauhnya");
    let close = game.unit(1, 1, 41, 41);
    game.run(2);
    assert_eq!(spotted(&game, 1), 1);
    game.world.despawn(close);
    game.run(12);
    assert_eq!(spotted(&game, 1), 0);
    // Menyerang membuka persembunyiannya.
    let camp = game.place(1, BuildingKind::House, 41, 39);
    game.order(0, Command::Attack { units: vec![hidden], target: camp, queued: false });
    game.run(2);
    assert_eq!(spotted(&game, 1), 1);
}

#[test]
fn bgs_19_grants_come_with_their_event() {
    let soldiers = |game: &Game, player: u8| game.world.soldiers(player).len();
    let mut game = Game::nation("(effect: Grant(units: [(\"worker\", 3)]), when: OnAgeUp(0))");
    game.run(1);
    let before = game.world.player(0).workers();
    game.world.set_age(0, 2);
    game.run(1);
    assert_eq!(game.world.player(0).workers(), before + 3);
    game.run(5);
    assert_eq!(game.world.player(0).workers(), before + 3, "hanya sekali");

    let mut game = Game::nation("(effect: Grant(units: [(\"trade-ship\", 1)]), when: Built([Dock]))");
    paint(&mut game, Terrain::Deep, 24..40, 28..36);
    game.world.set_age(0, 2);
    let dock = game.world.place_building(0, BuildingKind::Dock, 21, 30, false).unwrap();
    let crew = game.workers(0, 5, 15, 30);
    game.work(0, &crew, dock);
    let units = game.world.ids().len();
    game.run(60);
    assert!(game.world.is_finished(dock));
    assert_eq!(game.world.ids().len(), units + 1);

    let mut game = Game::nation("(effect: Grant(soldiers: 3), when: TownJoined)");
    game.world.set_age(0, 3);
    game.world.place_neutral(BuildingKind::TownCenter, 46, 46).unwrap();
    (0..5).for_each(|index| {
        game.place(0, BuildingKind::CultureHall, 14 + index * 4, 28);
    });
    game.run(290);
    assert_eq!(soldiers(&game, 0), 0);
    game.run(20);
    assert_eq!(soldiers(&game, 0), 3);

    let mut game = Game::nation("(effect: Heal(of: Units((classes: [Inf])), per_10k: 5000), when: CityTaken)");
    let city = game.place(1, BuildingKind::TownCenter, 70, 45);
    let hurt = game.unit(CLUBMAN, 0, 30, 40);
    game.world.hurt_unit(hurt, 100);
    seize(&mut game, city, 0, 70, 50, 16);
    assert_eq!(game.hp(hurt), 65, "10 ditambah separuh dari 110");
}

#[test]
fn tmp_11_militia_defend_for_free_and_go_home() {
    let mut game = Game::nation("(effect: Grant(militia: 3), when: CityAttacked(wait: 90))");
    let city = game.town(0);
    game.run(1);
    let (population, _) = game.world.player(0).population();
    let raider = game.unit(CLUBMAN, 1, 26, 22);
    game.order(1, Command::Attack { units: vec![raider], target: city, queued: false });
    game.run(4);
    let militia = game.world.soldiers(0);
    assert_eq!(militia.len(), 3);
    assert!(game.hp(militia[0]) <= 66, "60% HP");
    assert_eq!(game.world.player(0).population().0, population, "tidak memakan populasi");
    game.run(8);
    assert_eq!(game.world.soldiers(1).len(), 0, "penyerangnya kalah");
    game.run(65);
    assert_eq!(game.world.soldiers(0).len(), 0, "bubar setelah 60 detik tanpa lawan");
    let raider = game.unit(CLUBMAN, 1, 26, 22);
    game.order(1, Command::Attack { units: vec![raider], target: city, queued: false });
    game.run(5);
    assert_eq!(game.world.soldiers(0).len(), 0, "jedanya belum lewat");
}

#[test]
fn bgs_19_the_map_opens_up() {
    let mut game = Game::nation("(effect: Reveal(seconds: 10), when: OnAgeUp(0))");
    game.world.enable_fog();
    game.unit(CLUBMAN, 1, 60, 60);
    game.run(1);
    assert_eq!(spotted(&game, 0), 0);
    game.world.set_age(0, 2);
    game.run(2);
    assert_eq!(spotted(&game, 0), 1);
    game.run(12);
    assert_eq!(spotted(&game, 0), 0);
}
