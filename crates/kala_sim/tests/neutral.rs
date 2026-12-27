#![allow(clippy::unwrap_used)]
//! Kota netral, barang langka, reruntuhan, dan tentara bayaran (`EKO-11`, `EKO-12`, `EKO-15`, `EKO-21`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, EntityId, Pact, PointMode, Resource, TILE, UnitClass};
use kala_sim::Event;

const SCOUT: u8 = 1;
const CLUBMAN: u8 = 4;

/// Kota netral di tengah peta.
fn with_town(age: u8) -> (Game, EntityId) {
    let mut game = Game::rich();
    (0..3).for_each(|player| game.world.set_age(player, age));
    let town = game.world.place_neutral(BuildingKind::TownCenter, 46, 46).unwrap();
    game.world.place_neutral(BuildingKind::House, 52, 46).unwrap();
    (game, town)
}

#[test]
fn eko_12_neutral_towns_only_fight_back() {
    let (mut game, town) = with_town(1);
    let guest = game.unit(CLUBMAN, 0, 48, 52);
    let other = game.unit(CLUBMAN, 1, 42, 47);
    // Kedua tamu berdamai, jadi hanya kota yang bisa melukai mereka.
    game.world.settle_pact(0, 1, Pact::Peace);
    let full = game.world.hit_points(town).unwrap();
    game.run(15);
    assert_eq!(game.world.hit_points(guest), Some(110), "tamu tidak ditembak");
    assert_eq!(game.world.hit_points(town), Some(full), "dan tidak menyerang sendiri");
    game.order(0, Command::Attack { units: vec![guest], target: town, queued: false });
    game.run(6);
    assert!(game.world.hit_points(town).unwrap() < full);
    assert!(game.world.hit_points(guest).is_none_or(|hp| hp < 110));
    assert_eq!(game.world.hit_points(other), Some(110), "pemain lain tidak ikut kena marah");
    // Setelah tenang, kotanya pulih.
    game.world.despawn(guest);
    game.run(300);
    assert!(!game.world.is_foe(0, game.world.owner(town).unwrap()));
    assert_eq!(game.world.hit_points(town), Some(full));
}

#[test]
fn eko_12_influence_of_100_makes_a_town_join() {
    let (mut game, town) = with_town(3);
    (0..5).for_each(|index| {
        game.place(0, BuildingKind::CultureHall, 14 + index * 4, 28);
    });
    game.place(1, BuildingKind::CultureHall, 70, 76);
    game.run(240);
    assert_eq!((game.world.influence(town, 0), game.world.influence(town, 1)), ((80, 20), (16, 4)));
    game.run(58);
    assert_ne!(game.world.owner(town), Some(0));
    game.run(4);
    assert_eq!(game.world.owner(town), Some(0));
    let house = game.world.building_ids(0, Some(BuildingKind::House));
    assert_eq!(house.len(), 1, "rumah di kota itu ikut bergabung");
    assert_eq!(game.world.building_health(town), Some(100), "tanpa kerusakan");
    assert_eq!(game.world.city_count(0), 2);
}

#[test]
fn eko_12_attacking_a_town_forfeits_the_influence() {
    let (mut game, town) = with_town(3);
    game.place(0, BuildingKind::CultureHall, 20, 28);
    game.run(60);
    assert_eq!(game.world.influence(town, 0), (4, 4));
    let raider = game.unit(CLUBMAN, 0, 48, 52);
    game.order(0, Command::Attack { units: vec![raider], target: town, queued: false });
    game.run(3);
    assert_eq!(game.world.influence(town, 0), (0, 0));
}

#[test]
fn eko_12_neutral_towns_can_be_captured() {
    let (mut game, town) = with_town(1);
    game.world.place_site(BuildingKind::RareGood, 50, 53, 0).unwrap();
    let squad: Vec<EntityId> = (0..6).map(|index| game.unit(CLUBMAN, 0, 46 + index, 51)).collect();
    game.order(0, Command::Attack { units: squad, target: town, queued: false });
    game.world.hurt_building(town, 100_000);
    game.run(16);
    assert_eq!(game.world.owner(town), Some(0));
    assert_eq!(game.world.building_ids(0, Some(BuildingKind::RareGood)), [], "tempat liar tidak ikut direbut");
    assert_eq!(game.world.winner(), None);
    // Pihak netral bukan peserta: kota terakhirnya yang jatuh tidak menghapus tempat liar.
    let neutral = game.world.player_count();
    assert_eq!(game.world.building_ids(neutral, Some(BuildingKind::RareGood)).len(), 1);
}

#[test]
fn eko_15_the_first_visitor_gets_the_ruins() {
    let mut game = Game::new();
    game.world.set_age(0, 2);
    let ruins = game.world.place_site(BuildingKind::Ruins, 45, 45, 0).unwrap();
    let before = game.stock(0, Resource::Food);
    game.run(2);
    assert!(game.world.is_finished(ruins));
    let scout = game.unit(SCOUT, 0, 45, 50);
    game.order(0, Command::Move { units: vec![scout], x: 46 * TILE, y: 47 * TILE, attack: false, queued: false });
    game.run(5);
    assert!(!game.world.is_finished(ruins), "hadiahnya sekali pakai");
    assert_eq!(game.stock(0, Resource::Food) - before, 160, "80 Pangan dikali zaman 2");
    let late = game.unit(SCOUT, 1, 46, 47);
    let (rival, _) = (game.stock(1, Resource::Food), late);
    game.run(3);
    assert_eq!(game.stock(1, Resource::Food), rival);
}

#[test]
fn eko_15_an_old_map_reveals_the_surroundings() {
    let mut game = Game::new();
    game.world.enable_fog();
    game.world.place_site(BuildingKind::Ruins, 45, 45, 2).unwrap();
    game.unit(SCOUT, 0, 46, 47);
    let known = |game: &Game| game.world.view(0).is_explored((46 * TILE, 68 * TILE));
    assert!(!known(&game));
    game.run(1);
    assert!(known(&game));
    assert!(!game.world.view(1).is_explored((46 * TILE, 60 * TILE)));
}

#[test]
fn eko_21_mercenaries_come_at_once_for_150_percent_in_wealth() {
    let mut game = Game::rich();
    game.place(0, BuildingKind::House, 30, 20);
    let camp = game.world.place_site(BuildingKind::Camp, 45, 45, 0).unwrap();
    let hire = Command::Hire { camp, class: UnitClass::Inf };
    game.world.set_age(0, 2);
    game.order(0, hire.clone());
    assert_eq!(game.world.ids().len(), 0, "baru sejak zaman 3");
    game.world.set_age(0, 3);
    let sword = game.kind("swordsman");
    let price = game.world.unit_cost(0, sword).total() * 3 / 2;
    let before = game.stock(0, Resource::Wealth);
    game.order(0, hire.clone());
    let hired = game.world.ids();
    assert_eq!((hired.len(), game.world.kind_of(hired[0])), (1, Some(sword)));
    let (x, y) = game.world.position(hired[0]).unwrap();
    assert!((44..=49).contains(&(x / TILE)) && (44..=49).contains(&(y / TILE)), "muncul di kubu");
    assert!((before - game.stock(0, Resource::Wealth) - price).abs() <= 1);
    assert_eq!(game.world.camp_stock(camp), 5);
    (0..9).for_each(|_| game.order(0, hire.clone()));
    assert_eq!((game.world.ids().len(), game.world.camp_stock(camp)), (6, 0), "kubunya bisa kosong");
    game.run(41);
    assert_eq!(game.world.camp_stock(camp), 2);
    game.run(200);
    assert_eq!(game.world.camp_stock(camp), 6, "kubu tidak pernah melebihi isi awalnya");
}

#[test]
fn eko_21_mercenaries_need_room_in_the_population() {
    let mut game = Game::rich();
    game.world.set_age(0, 3);
    let camp = game.world.place_site(BuildingKind::Camp, 45, 45, 0).unwrap();
    let (_, cap) = game.world.player(0).population();
    let count = 40;
    (0..count).for_each(|index| {
        game.unit(CLUBMAN, 0, 24 + index % 8, 26 + index / 8);
    });
    game.run(1);
    assert!(game.world.player(0).population().0 >= game.world.player(0).population().1, "sudah penuh: {cap}");
    game.order(0, Command::Hire { camp, class: UnitClass::Inf });
    assert_eq!(game.world.ids().len() as i32, count);
}

/// Pemain 0 dengan pasar dan satu pedagang.
fn with_merchant(age: u8) -> (Game, EntityId) {
    let mut game = Game::rich();
    game.world.set_age(0, age);
    game.place(0, BuildingKind::Market, 26, 26);
    let merchant = game.unit(game.kind("merchant"), 0, 45, 48);
    (game, merchant)
}

#[test]
fn eko_11_there_are_12_rare_goods() {
    assert_eq!(kala_data::GameData::shipped().goods.len(), 12);
}

#[test]
fn eko_11_a_merchant_earns_a_bonus_and_wealth() {
    let (mut game, merchant) = with_merchant(2);
    let base = game.income(0, Resource::Wealth);
    game.run(1);
    let tax = game.income(0, Resource::Wealth);
    let salt = game.world.place_site(BuildingKind::RareGood, 45, 45, 0).unwrap();
    game.order(0, Command::Route { units: vec![merchant], to: salt, queued: false });
    assert!(!game.world.player(0).has_good(0), "baru berlaku setelah sampai");
    game.run(4);
    assert!(game.world.player(0).has_good(0));
    let rate = game.world.data().age(2).worker_rate;
    assert_eq!((base, game.income(0, Resource::Wealth) - tax), (0, rate));
    // Garam: Pangan +5%.
    let farm = game.place(0, BuildingKind::Farm, 20, 26);
    let hands = game.workers(0, 4, 20, 26);
    game.work(0, &hands, farm);
    game.run(4);
    assert_eq!(game.income(0, Resource::Food), 4 * rate * 105 / 100);
    game.world.despawn(merchant);
    game.run(2);
    assert!(!game.world.player(0).has_good(0));
    assert_eq!(game.income(0, Resource::Food), 4 * rate);
}

#[test]
fn eko_11_one_merchant_holds_each_place() {
    let (mut game, first) = with_merchant(2);
    let salt = game.world.place_site(BuildingKind::RareGood, 45, 45, 0).unwrap();
    game.order(0, Command::Route { units: vec![first], to: salt, queued: false });
    game.run(4);
    let rival = game.unit(game.kind("merchant"), 1, 44, 48);
    game.world.set_age(1, 2);
    game.order(1, Command::Route { units: vec![rival], to: salt, queued: false });
    game.run(4);
    assert!(game.world.player(0).has_good(0) && !game.world.player(1).has_good(0));
    game.world.despawn(first);
    game.order(1, Command::Route { units: vec![rival], to: salt, queued: false });
    game.run(4);
    assert!(game.world.player(1).has_good(0));
}

#[test]
fn eko_11_late_goods_wait_for_their_age() {
    let (mut game, merchant) = with_merchant(2);
    let goods = &game.world.data().goods;
    let uranium = goods.iter().position(|good| good.id == "uranium").unwrap() as u8;
    let site = game.world.place_site(BuildingKind::RareGood, 45, 45, uranium).unwrap();
    game.order(0, Command::Route { units: vec![merchant], to: site, queued: false });
    game.run(4);
    assert!(!game.world.player(0).has_good(uranium.into()));
    game.world.set_age(0, 8);
    game.order(0, Command::Route { units: vec![merchant], to: site, queued: false });
    game.run(4);
    assert!(game.world.player(0).has_good(uranium.into()));
}

#[test]
fn eko_11_new_merchants_look_for_goods_themselves() {
    let (mut game, _) = with_merchant(2);
    game.world.place_site(BuildingKind::RareGood, 34, 34, 0).unwrap();
    let market = game.world.building_ids(0, Some(BuildingKind::Market))[0];
    let kind = game.kind("merchant");
    game.order(0, Command::Train { building: market, unit: kind });
    game.run(30);
    assert!(game.world.player(0).has_good(0));
}

#[test]
fn eko_11_wild_places_cannot_be_attacked() {
    let mut game = Game::new();
    let salt = game.world.place_site(BuildingKind::RareGood, 45, 45, 0).unwrap();
    let man = game.unit(CLUBMAN, 0, 45, 48);
    game.order(0, Command::Attack { units: vec![man], target: salt, queued: false });
    game.run(5);
    assert_eq!(game.world.building_health(salt), Some(100));
    assert!(!game.world.events().iter().any(|event| matches!(event, Event::Collapse { .. })));
}

#[test]
fn ui_1_camp_offers_mercenaries_to_everyone_who_knows_it() {
    let mut game = Game::rich();
    game.place(0, BuildingKind::House, 30, 20);
    let camp = game.world.place_site(BuildingKind::Camp, 45, 45, 0).unwrap();
    assert!(game.world.panel(0, &[camp]).buttons.is_empty());
    game.world.set_age(0, 3);
    game.run(1);
    let panel = game.world.panel(0, &[camp]);
    assert_eq!(panel.selection.unwrap().hirable, Some(6));
    let keys: Vec<_> = panel.buttons.iter().map(|button| (button.key.as_str(), button.verb)).collect();
    assert_eq!(keys[0], ("unit-swordsman", "action-hire"));
    let command = Command::from_hex(panel.buttons[0].command.as_deref().unwrap()).unwrap();
    game.order(0, command);
    assert_eq!(game.world.ids().len(), 1);
}

#[test]
fn ui_3_a_click_sends_merchants_and_spares_neutral_towns() {
    let (mut game, town) = with_town(2);
    let salt = game.world.place_site(BuildingKind::RareGood, 40, 40, 0).unwrap();
    let [merchant, cart, man, worker] =
        [game.kind("merchant"), game.kind("caravan"), CLUBMAN, common::WORKER].map(|kind| game.unit(kind, 0, 30, 40));
    let click = |unit: EntityId, target: EntityId| {
        let at = game.world.center_of(target).unwrap();
        game.world.point(0, &[unit], PointMode::Smart, 0, at, Some(target), false).unwrap()
    };
    assert!(matches!(click(merchant, salt), Command::Route { to, .. } if to == salt));
    assert!(matches!(click(cart, town), Command::Route { to, .. } if to == town));
    assert!(matches!(click(man, town), Command::Attack { target, .. } if target == town));
    assert!(matches!(click(worker, town), Command::Move { .. }));
    assert!(matches!(click(man, salt), Command::Move { .. }));
    let selection = game.world.panel(0, &[town]).selection.unwrap();
    assert_eq!((selection.owner, selection.influence), (kala_data::NEUTRAL, Some([0, 0, 100])));
    assert_eq!(game.world.panel(0, &[salt]).selection.unwrap().groups[0].key, "good-salt");
}
