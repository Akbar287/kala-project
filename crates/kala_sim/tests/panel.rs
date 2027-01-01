#![allow(clippy::unwrap_used)]
//! Isi HUD dan arti klik di peta (`UI-1`, `UI-3`).

use kala_data::{
    BuildingKind, Command, EntityId, GameData, Lineup, PlayerCommand, PointMode, Scenario, TILE, UnitClass, to_json,
};
use kala_sim::World;

fn start() -> World {
    let mut world = World::new(
        &GameData::shipped(),
        &Scenario::Match {
            seed: 6,
            size: 0,
            kind: 0,
            players: 2,
            ages: [1, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    world.step();
    world
}

fn workers(world: &World) -> Vec<EntityId> {
    world.idle_workers(0)
}

#[test]
fn ui_1_top_bar_shows_resources_population_and_age() {
    let world = start();
    let panel = world.panel(0, &[]);
    let ids: Vec<_> = panel.resources.iter().map(|line| (line.id, line.stock, line.cap)).collect();
    assert_eq!(ids, [("food", 150, 180), ("wood", 100, 180), ("mineral", 50, 180)], "Kekayaan baru ada di zaman 2");
    assert_eq!((panel.population, panel.population_cap, panel.workers), (1, 15, 6));
    assert_eq!((panel.age.as_str(), panel.idle_workers.len()), ("age-stone", 6));
    assert!(panel.selection.is_none() && panel.buttons.is_empty());
}

#[test]
fn ui_1_command_grid_never_needs_more_than_12_slots() {
    let mut world = start();
    world.set_age(0, 3);
    let (x, y) = world.city_center(0).unwrap();
    let soldier = world.spawn(6, 0, x, y + 3 * TILE).unwrap();
    let mut selections = vec![workers(&world), vec![soldier], [workers(&world), vec![soldier]].concat()];
    let (tx, ty) = (x / TILE, y / TILE);
    // Polder yang selesai sudah menjadi tanah, jadi tidak ada yang bisa dipilih.
    let lasting = |kind: &BuildingKind| world.data().building(*kind).is_some_and(|def| def.becomes.is_none());
    for (index, kind) in BuildingKind::ALL.into_iter().filter(lasting).collect::<Vec<_>>().into_iter().enumerate() {
        let index = index as i32;
        selections.extend(
            world.place_building(0, kind, tx - 14 + 5 * (index % 6), ty + 5 + 4 * (index / 6), true).map(|id| vec![id]),
        );
    }
    selections.push(world.building_ids(0, Some(BuildingKind::TownCenter)));
    for selected in selections {
        let panel = world.panel(0, &selected);
        assert!(panel.buttons.iter().all(|button| button.slot < 12), "{:?}", panel.selection);
        assert!(!panel.buttons.is_empty() || panel.selection.is_some());
    }
}

#[test]
fn ui_1_long_lists_continue_on_the_next_page() {
    let mut world = start();
    world.set_age(0, 3);
    let panel = world.panel(0, &workers(&world));
    let opens = |page: u8| panel.buttons.iter().filter(move |button| button.page == page).filter_map(|b| b.open);
    // Dari halaman pertama bisa mencapai semua halaman, dan dari setiap halaman bisa kembali.
    let mut known = vec![0];
    while let Some(next) = known.iter().flat_map(|page| opens(*page)).find(|page| !known.contains(page)) {
        known.push(next);
    }
    assert!(panel.buttons.iter().all(|button| known.contains(&button.page)));
    assert!(
        known
            .iter()
            .filter(|page| **page > 0)
            .all(|page| { panel.buttons.iter().any(|button| button.page == *page && button.key == "menu-back") })
    );
    let farm = panel.buttons.iter().filter(|button| button.key == "building-farm").count();
    assert_eq!(farm, 1, "tidak ada tombol yang hilang atau ganda");
}

/// Tanpa Universitas pemain tidak bisa keluar dari zaman 3, jadi tombolnya tidak boleh tersembunyi.
#[test]
fn ui_1_buildings_every_match_needs_are_on_the_first_page() {
    let mut world = start();
    for age in 1..=10 {
        world.set_age(0, age);
        let panel = world.panel(0, &workers(&world));
        let page = |id: &str| panel.buttons.iter().find(|b| b.key == format!("building-{id}")).map(|b| b.page);
        let needed = [("house", 1), ("farm", 1), ("lumber-camp", 1), ("mine", 1), ("market", 2), ("university", 3)];
        for (id, _) in needed.into_iter().filter(|(_, from)| *from <= age) {
            assert_eq!(page(id), Some(1), "{id} di zaman {age}");
        }
    }
}

#[test]
fn ui_1_buttons_carry_ready_made_commands() {
    let mut world = start();
    let town = world.building_ids(0, Some(BuildingKind::TownCenter))[0];
    let panel = world.panel(0, &[town]);
    let train = panel.buttons.iter().find(|button| button.key == "unit-worker").unwrap();
    assert_eq!((train.cost[0].id, train.cost[0].value, train.seconds), ("food", 52, 12));
    let command = Command::from_hex(train.command.as_ref().unwrap()).unwrap();
    world.queue(PlayerCommand { tick: 2, player: 0, seq: 0, command });
    world.step();
    let panel = world.panel(0, &[town]);
    assert_eq!(panel.selection.unwrap().queue[0].key, "unit-worker");
    assert_eq!(panel.resources[0].stock, 98);
    // Stok yang kurang mematikan tombol dan menyebut alasannya.
    let advance = panel.buttons.iter().find(|button| button.verb == "action-advance").unwrap();
    assert_eq!((advance.enabled, advance.reason), (false, Some("reason-cost")));
    assert!(Command::from_hex("zz").is_none() && Command::from_hex("0").is_none());
    let json = to_json(&world.panel(0, &[town])).unwrap();
    assert!(json.starts_with("{\"tick\":2,\"player\":0,\"resources\":[{\"id\":\"food\",\"stock\":98,"), "{json}");
    assert!(json.contains("\"winner\":null,\"ending\":null"));
}

#[test]
fn ui_3_smart_click_follows_what_is_under_the_pointer() {
    let mut world = start();
    let crew = workers(&world);
    let (x, y) = world.city_center(0).unwrap();
    let smart =
        |world: &World, units: &[EntityId], at, target| world.point(0, units, PointMode::Smart, 0, at, target, false);
    let nothing = None;
    assert_eq!(crew[0], EntityId(0), "nomor unit pertama juga nomor yang sah");
    assert!(matches!(smart(&world, &crew, (x + 9 * TILE, y), nothing), Some(Command::Move { attack: false, .. })));
    let (tx, ty) = (x / TILE, y / TILE);
    let farm = world.place_building(0, BuildingKind::Farm, tx - 5, ty - 1, true).unwrap();
    assert!(
        matches!(smart(&world, &crew, ((tx - 4) * TILE, ty * TILE), nothing), Some(Command::Work { building, .. }) if building == farm)
    );
    let soldier = world.spawn(6, 0, x, y + 3 * TILE).unwrap();
    assert_eq!(world.class_of(soldier), Some(UnitClass::Inf));
    assert!(
        matches!(smart(&world, &[soldier], ((tx - 4) * TILE, ty * TILE), Some(farm)), Some(Command::Move { .. })),
        "tentara tidak bertani"
    );
    let enemy = world.spawn(6, 1, x + 5 * TILE, y).unwrap();
    assert!(
        matches!(smart(&world, &[soldier], (x, y), Some(enemy)), Some(Command::Attack { target, .. }) if target == enemy)
    );
    // Bangunan yang dipilih memakai klik kanan sebagai titik kumpul.
    let town = world.building_ids(0, Some(BuildingKind::TownCenter))[0];
    assert!(matches!(smart(&world, &[town], (x, y), nothing), Some(Command::Rally { .. })));
    assert!(smart(&world, &[enemy], (x, y), nothing).is_none(), "unit lawan tidak bisa diperintah");
    let build =
        world.point(0, &crew, PointMode::Build, BuildingKind::House as u8, (3 * TILE + 5, 4 * TILE), nothing, true);
    assert_eq!(build, Some(Command::Build { units: crew, kind: BuildingKind::House, x: 3, y: 4, queued: true }));
}
