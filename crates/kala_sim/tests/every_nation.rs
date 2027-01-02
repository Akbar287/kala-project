#![allow(clippy::unwrap_used)]
//! Isi setiap bangsa yang datanya sudah ditulis memang sampai ke pemain (`BGS-4`, `UJI-5`).

mod common;

use common::Game;
use kala_data::{BuildingKind, Command, GameData, Lineup, NationDef, RuleId, Snapshot, Terrain, UnitClass};
use kala_sim::{Map, World};

/// Laga kecil: pemain 0 memakai bangsa ini, dengan semua bangunan pelatih dan sebuah danau untuk dermaga.
fn game_of(data: &GameData, nation: &NationDef) -> Game {
    let mut map = Map::grassland(data, 96);
    (60 * 96..80 * 96).for_each(|cell| map.set_terrain(cell, Terrain::Deep));
    let mut world = World::with_nations(data, 1, map, 2, &Lineup::new(&[nation.code]));
    world.place_building(0, BuildingKind::TownCenter, 20, 20, true).unwrap();
    world.place_building(1, BuildingKind::TownCenter, 70, 20, true).unwrap();
    world.start_contest();
    let mut game = Game { world, seq: 0 };
    for (kind, x, y) in [
        (BuildingKind::Barracks, 14, 20),
        (BuildingKind::ArcheryRange, 14, 25),
        (BuildingKind::Stable, 20, 26),
        (BuildingKind::SiegeWorkshop, 25, 26),
        (BuildingKind::AirBase, 30, 20),
        (BuildingKind::Dock, 20, 57),
        (BuildingKind::Fortress, 26, 14),
        (BuildingKind::Hospital, 14, 14),
    ] {
        game.place(0, kind, x, y);
    }
    game
}

#[test]
fn bgs_4_every_unique_unit_and_hero_can_be_trained_in_its_age() {
    let data = GameData { max_age: GameData::AGES, ..GameData::shipped() };
    assert!(data.nations.len() >= 2);
    for nation in &data.nations {
        let mut game = game_of(&data, nation);
        for age in 1..=GameData::AGES {
            game.world.set_age(0, age);
            let offered: Vec<String> = BuildingKind::ALL
                .into_iter()
                .filter(|kind| !game.world.building_ids(0, Some(*kind)).is_empty())
                .flat_map(|kind| game.world.trainable(0, kind))
                .map(|unit| game.world.data().units[usize::from(unit)].label.clone())
                .collect();
            for unit in &nation.units {
                let now = (unit.ages.0..=unit.ages.1).contains(&age);
                assert_eq!(offered.contains(&unit.id), now, "{} di zaman {age}", unit.id);
            }
            for hero in &nation.heroes {
                assert_eq!(offered.contains(&hero.id), hero.age <= age, "{} di zaman {age}", hero.id);
            }
        }
    }
}

#[test]
fn bgs_7_every_unique_building_is_built_by_its_own_name() {
    let data = GameData { max_age: GameData::AGES, ..GameData::shipped() };
    for nation in &data.nations {
        let mut game = game_of(&data, nation);
        let unit = game.workers(0, 1, 24, 24)[0];
        for age in 1..=GameData::AGES {
            game.world.set_age(0, age);
            let keys: Vec<String> = game.world.panel(0, &[unit]).buttons.into_iter().map(|button| button.key).collect();
            let landmark = &nation.landmark;
            assert_eq!(keys.contains(&landmark.id), landmark.age <= age, "{} di zaman {age}", landmark.id);
            // Yang dipinjam baru muncul setelah dipilih di ibu kota (`BorrowedBuilding`).
            let borrowed = nation.follows(RuleId::BorrowedBuilding);
            for building in &nation.buildings {
                // Tombol Balai Kota baru muncul saat zamannya mengizinkan kota kedua (`EKO-16`).
                let known = building.replaces != BuildingKind::TownCenter || data.age(age).city_limit > 1;
                let opens = data.building(building.replaces).unwrap().age.max(building.ages.0);
                let now = known && !borrowed && (opens..=building.ages.1).contains(&age);
                assert_eq!(keys.contains(&building.id), now, "{} di zaman {age}", building.id);
            }
        }
    }
}

#[test]
fn bgs_9_heirlooms_wait_beside_the_oldest_city() {
    let data = GameData { max_age: GameData::AGES, ..GameData::shipped() };
    for nation in &data.nations {
        let mut game = game_of(&data, nation);
        game.world.set_age(0, GameData::AGES);
        game.run(2);
        let shown = game.shown(0, game.town(0)).heirlooms;
        let wanted: Vec<String> = nation.goods.iter().map(|good| good.id.clone()).collect();
        assert_eq!(shown, wanted);
    }
}

/// Tampilan tahu siapa pendiri tiap bangunan dan di kota mana objek khas berdiri.
#[test]
fn bgs_9_bgs_17_the_view_shows_founders_and_heirlooms() {
    let data = GameData { max_age: GameData::AGES, ..GameData::shipped() };
    for nation in &data.nations {
        let mut game = game_of(&data, nation);
        let newer = game.place(0, BuildingKind::TownCenter, 40, 40);
        let shown = |game: &Game| {
            let (mut bytes, mut snapshot) = (Vec::new(), Snapshot::default());
            game.world.write_snapshot(None, &mut bytes);
            snapshot.read(&bytes).unwrap();
            snapshot.buildings
        };
        for age in [1, 2] {
            game.world.set_age(0, age);
            let views = shown(&game);
            let goods = nation.goods.iter().enumerate().filter(|(_, good)| good.age <= age);
            let wanted = goods.fold(0, |mask, (index, _)| mask | (1 << index));
            for view in views {
                let oldest = view.kind == BuildingKind::TownCenter as u8 && view.owner == 0 && view.id != newer.0;
                assert_eq!(view.heirlooms, if oldest { wanted } else { 0 });
                assert_eq!(view.founder, view.owner, "belum ada yang direbut");
            }
        }
    }
}

/// Unit penangkal kavaleri Indonesia di zaman 8 bersenjata bambu, jadi ia harus maju ke dekat lawannya.
#[test]
fn bgs_6_sharpened_bamboo_is_not_a_gun() {
    let data = GameData { max_age: GameData::AGES, ..GameData::shipped() };
    let Some(nation) =
        data.nations.iter().find(|nation| nation.units.iter().any(|unit| unit.id == "idn_bambu_runcing"))
    else {
        return;
    };
    let mut game = game_of(&data, nation);
    game.world.set_age(0, 8);
    let kind = game.kind("idn_bambu_runcing");
    let gun = game.world.data().unit_in_line(UnitClass::Acv, 8).unwrap();
    let cost = |game: &Game, unit: u8| game.world.unit_cost(0, unit).total();
    assert!(cost(&game, kind) * 100 / cost(&game, gun) <= 75, "jauh lebih murah");
    let unit = game.unit(kind, 0, 24, 30);
    assert!(game.shown(0, unit).range <= 1500, "jarak tangan");
    game.order(0, Command::Stop { units: vec![unit] });
}

/// Tokoh dan unit khas menambah tombol di Balai Kota, tetapi tombol naik zaman tidak boleh tergeser ke
/// halaman lain (`ZMN-1`).
#[test]
fn zmn_1_the_next_age_stays_on_the_first_page() {
    let data = GameData { max_age: GameData::AGES, ..GameData::shipped() };
    for nation in &data.nations {
        let mut game = game_of(&data, nation);
        let city = game.world.building_ids(0, Some(BuildingKind::TownCenter))[0];
        for age in 1..GameData::AGES {
            game.world.set_age(0, age);
            let panel = game.world.panel(0, &[city]);
            let next = panel.buttons.iter().find(|button| button.verb == "action-advance").expect("ada tombolnya");
            assert_eq!(next.page, 0, "{} di zaman {age}", nation.code);
        }
    }
}
