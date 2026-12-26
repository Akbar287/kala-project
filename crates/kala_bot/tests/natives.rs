#![allow(clippy::unwrap_used)]
//! Bot memakai unit khas yang bekerja dan aturan bangsanya (`BOT-4`), dibaca dari datanya saja.

use kala_bot::Bot;
use kala_data::{BuildingKind, Code, Cost, EntityId, GameData, Lineup, Scenario, Sources, TILE, Terrain};
use kala_sim::{Event, Survey, World};

const NATION: &str = r#"(
    code: "ZZZ", kit: "oceania", level: C, styles: [Industry],
    bonuses: [(effect: Gather(resource: Wealth, building: Some(RareGood), percent: 1))],
    units: [(id: "zzz_guard", class: CLASS, ages: AGES, rig: "human", parts: [], status: Draft, sources: [], FIELDS)],
    heroes: [
        (id: "zzz_leader", role: Commander, age: 10, died: Some(1364), status: Draft, sources: []),
        (id: "zzz_scholar", role: Scholar, age: 5, died: Some(1364), status: Draft, sources: []),
    ],
    landmark: (id: "zzz_hall", age: 10, recipe: "hall", status: Draft, sources: []),
    goods: [(id: "zzz_shell", category: Military, age: 10, status: Draft, sources: [])],
    shared_heritage: None,
)"#;

struct Table {
    world: World,
    bot: Bot,
}

/// Bot yang bangsanya punya satu unit khas ini, melawan pemain yang diam.
fn table(age: u8, class: &str, fields: &str, bonuses: &str) -> Table {
    let ages = format!("({age}, {age})");
    let text = NATION.replace("CLASS", class).replace("AGES", &ages).replace("FIELDS", fields);
    let text = text.replace("bonuses: [", &format!("bonuses: [{bonuses}"));
    let data = Sources::shipped().with_nation("ZZZ", &text).build().unwrap();
    let data = GameData { max_age: GameData::AGES, ..data };
    let nations = Lineup::new(&[Code::new("ZZZ").unwrap()]);
    let mut world =
        World::new(&data, &Scenario::Match { seed: 5, size: 0, kind: 0, players: 2, ages: [age, age], nations });
    let food = if bonuses.is_empty() { 5000 } else { 0 };
    let gift = Cost { food, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 1000, energy: 1000 };
    world.grant(0, &gift);
    Table { world, bot: Bot::new(&data.bots, 0, 5, 0) }
}

impl Table {
    /// Berjalan sampai syaratnya terpenuhi, paling lama sekian detik.
    fn until(&mut self, seconds: u32, mut met: impl FnMut(&World) -> bool) -> bool {
        (0..seconds * 10).any(|_| {
            if let Some(order) = self.bot.act(&self.world.view(0)) {
                self.world.queue(order);
            }
            self.world.step();
            met(&self.world)
        })
    }

    /// Meletakkan bangunan di tempat kosong yang paling dekat dari titik ini.
    fn place(&mut self, player: u8, kind: BuildingKind, near: (i32, i32)) -> EntityId {
        let size = i32::from(self.world.map().size());
        let free = |x: i32, y: i32| {
            let cells = (0..25).map(|index| (x - 1 + index % 5, y - 1 + index / 5));
            cells.into_iter().all(|(x, y)| self.world.map().is_free_at(x * TILE, y * TILE))
        };
        let spots = (1..size * size).map(|cell| (cell % size, cell / size)).filter(|(x, y)| free(*x, *y));
        let (x, y) = spots.min_by_key(|(x, y)| (x - near.0).pow(2) + (y - near.1).pow(2)).unwrap();
        self.world.place_building(player, kind, x, y, true).unwrap()
    }

    fn city(&self, player: u8) -> (i32, i32) {
        let (x, y) = self.world.city_center(player).unwrap();
        (x / TILE, y / TILE)
    }

    fn guards(&self) -> usize {
        let kind = self.world.data().unit_index("zzz_guard").unwrap();
        self.world.ids().into_iter().filter(|id| self.world.kind_of(*id) == Some(kind)).count()
    }
}

#[test]
fn bot_4_puts_a_helper_inside_the_factory() {
    let fields =
        "like: \"scout\", traits: [(effect: Time(of: Units((kin: [Vehicle])), percent: -10), when: Inside([Factory]))]";
    let mut table = table(8, "Sup", fields, "");
    let (x, y) = table.city(0);
    let factory = table.place(0, BuildingKind::Factory, (x + 8, y));
    assert!(table.until(240, |world| !world.guests_of(factory).is_empty()), "tidak ada yang masuk ke pabrik");
    // Ia bekerja di dalam, bukan berlindung. Bot yang mengusirnya menghabiskan gilirannya untuk itu.
    assert!(!table.until(120, |world| world.guests_of(factory).is_empty()), "diusir lagi dari pabrik");
}

#[test]
fn bot_4_leaves_the_scholar_at_the_university() {
    let mut table = table(5, "Inf", "", "");
    let (x, y) = table.city(0);
    let school = table.place(0, BuildingKind::University, (x + 8, y));
    let scholar = table.world.data().unit_index("zzz_scholar").unwrap();
    table.world.spawn(scholar, 0, (x + 6) * TILE, (y + 6) * TILE).unwrap();
    assert!(table.until(120, |world| !world.guests_of(school).is_empty()), "Cendekia tidak masuk ke Universitas");
    assert!(!table.until(120, |world| world.guests_of(school).is_empty()), "Cendekia diusir lagi");
}

#[test]
fn bot_4_sends_saboteurs_against_known_workplaces() {
    let mut table = table(5, "Sup", "like: \"scout\", knack: (sabotage: Some((20, 60)))", "");
    let (x, y) = table.city(0);
    table.place(0, BuildingKind::Barracks, (x + 7, y));
    table.place(0, BuildingKind::ArcheryRange, (x - 9, y));
    // Barak lawan yang terlihat dari kota sendiri.
    let target = table.place(1, BuildingKind::Barracks, (x, y + 11));
    let halted = |world: &World| world.events().iter().any(|event| matches!(event, Event::Halted { by: 0, .. }));
    assert!(table.until(420, halted), "{target:?} tidak pernah dihentikan, {} mata-mata", table.guards());
}

#[test]
fn bot_4_raises_a_camp_near_the_front() {
    let mut table = table(3, "Inf", "knack: (raises: Some(Encampment))", "");
    let (x, y) = table.city(0);
    table.place(0, BuildingKind::Barracks, (x + 7, y));
    table.place(0, BuildingKind::Barracks, (x - 9, y));
    let camp = |world: &World| !world.building_ids(0, Some(BuildingKind::Encampment)).is_empty();
    assert!(table.until(1500, camp), "tidak ada kamp, {} legiun", table.guards());
}

#[test]
fn bot_4_prefers_the_better_ground_for_farms() {
    let lake = "(effect: Rule(LakeFarm)), (effect: Gather(resource: Food, building: Some(Farm), percent: 25), when: Terrain([Shallow])), ";
    // Sama-sama tanpa persediaan Pangan, supaya botnya segera berladang.
    let wet = |bonuses: &str| {
        let mut table = table(2, "Inf", "", bonuses);
        let (x, y) = table.city(0);
        for cell in (0..70).map(|index| (x + 7 + index % 10, y - 3 + index / 10)) {
            let cell = table.world.map().cell(cell.0, cell.1).unwrap();
            table.world.set_deposit(cell, None, 0);
            table.world.set_terrain(cell, Terrain::Shallow);
        }
        table.until(150, |_| false);
        let mut survey = Survey::default();
        table.world.view(0).survey(&mut survey);
        let map = table.world.map();
        let farms: Vec<bool> = survey
            .buildings
            .iter()
            .filter(|site| site.kind == BuildingKind::Farm)
            .map(|site| map.terrain_at(map.cell_at(site.center.0, site.center.1).unwrap()) == Terrain::Shallow)
            .collect();
        (farms.iter().filter(|wet| **wet).count(), farms.len())
    };
    assert_eq!(wet("(effect: Time(of: Research, percent: -1)), ").0, 0);
    let (lakes, all) = wet(lake);
    assert!(lakes > 0, "{lakes} dari {all} ladang di danau");
}
