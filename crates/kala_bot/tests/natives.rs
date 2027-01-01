#![allow(clippy::unwrap_used)]
//! Bot memakai unit khas yang bekerja dan aturan bangsanya (`BOT-4`), dibaca dari datanya saja.

use kala_bot::Bot;
use kala_data::{BuildingKind, Code, Command, Cost, EntityId, GameData, Lineup, Scenario, Sources, TILE, Terrain};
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
    start(age, &text.replace("bonuses: [", &format!("bonuses: [{bonuses}")), bonuses.is_empty())
}

fn start(age: u8, text: &str, fed: bool) -> Table {
    let data = Sources::shipped().with_nation("ZZZ", text).build().unwrap();
    let data = GameData { max_age: GameData::AGES, ..data };
    let nations = Lineup::new(&[Code::new("ZZZ").unwrap()]);
    let mut world = World::new(
        &data,
        &Scenario::Match {
            seed: 5,
            size: 0,
            kind: 0,
            players: 2,
            ages: [age, age],
            nations,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let food = if fed { 5000 } else { 0 };
    let gift = Cost { food, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 1000, energy: 1000 };
    world.grant(0, &gift);
    Table { world, bot: Bot::new(data.bot("easy"), 5, 0) }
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

/// Bangsa tanpa sifat apa pun, dengan bangunan ini sebagai bangunan khasnya.
fn with_building(age: u8, building: &str) -> Table {
    let text = NATION.replace("CLASS", "Inf").replace("AGES", "(10, 10)").replace("FIELDS", "");
    start(age, &text.replace("goods: [", &format!("buildings: [{building}], goods: [")), true)
}

#[test]
fn bot_4_waters_its_fields_with_the_native_reservoir() {
    let served = |building: &str| {
        let mut table = with_building(3, building);
        let (x, y) = table.city(0);
        for (dx, dy) in [(7, -4), (7, 0), (7, 4), (11, 0)] {
            table.place(0, BuildingKind::Farm, (x + dx, y + dy));
        }
        let known = |world: &World| {
            let mut survey = Survey::default();
            world.view(0).survey(&mut survey);
            survey.buildings
        };
        let done = |world: &World| known(world).iter().any(|site| site.kind == BuildingKind::Reservoir && site.done);
        table.until(300, done);
        let sites = known(&table.world);
        let dams: Vec<_> = sites.iter().filter(|site| site.kind == BuildingKind::Reservoir).collect();
        let near = |farm: &(i32, i32)| {
            dams.iter().any(|dam| (dam.center.0 - farm.0).pow(2) + (dam.center.1 - farm.1).pow(2) <= (10 * TILE).pow(2))
        };
        (dams.len(), sites.iter().filter(|site| site.kind == BuildingKind::Farm && near(&site.center)).count())
    };
    let subak = "(id: \"zzz_dam\", replaces: Reservoir, recipe: \"dam\", boost: Some((land: Farm, radius: 8, percent: 15)), status: Draft, sources: [])";
    let (dams, fields) = served(subak);
    assert_eq!(dams, 1, "satu waduk cukup untuk ladang yang berdekatan");
    assert!(fields >= 3, "hanya {fields} ladang terairi");
    let hall = "(id: \"zzz_dam\", replaces: Barracks, recipe: \"dam\", status: Draft, sources: [])";
    assert_eq!(served(hall).0, 0, "bangsa tanpa waduk khas tidak berubah");
}

#[test]
fn bot_4_sends_enough_builders_for_the_bonus() {
    // Rombongan tiga atau empat orang setelah pekerjanya cukup: tinggal menambah satu dua orang untuk
    // mendapat bonusnya. Yang berdua saja berarti hampir semua sedang sibuk.
    let short = |bonuses: &str| {
        let mut table = table(3, "Inf", "", bonuses);
        let mut short = 0;
        for _ in 0..6000 {
            if let Some(order) = table.bot.act(&table.world.view(0)) {
                let few = matches!(&order.command, Command::Build { units, .. } if (3..5).contains(&units.len()));
                short += usize::from(few && table.world.tick() > 1200);
                table.world.queue(order);
            }
            table.world.step();
        }
        short
    };
    let usual = short("(effect: Time(of: Research, percent: -1)), ");
    let united = short("(effect: Time(of: Buildings([]), percent: -15), when: Builders(5)), ");
    assert!(usual >= 3 && united == 0, "{usual} menjadi {united}");
}

#[test]
fn bot_4_makes_the_choices_of_its_nation() {
    // Semua perintah bot selama dua menit di Zaman Klasik.
    let orders = |bonuses: &str| {
        let mut table = table(3, "Inf", "", bonuses);
        let (x, y) = table.city(0);
        table.place(0, BuildingKind::University, (x + 8, y));
        let mut orders = Vec::new();
        for _ in 0..1200 {
            if let Some(order) = table.bot.act(&table.world.view(0)) {
                orders.push(order.command.clone());
                table.world.queue(order);
            }
            table.world.step();
        }
        orders
    };
    let plain = orders("(effect: Time(of: Research, percent: -1)), ");
    let count = |orders: &[Command], wanted: fn(&Command) -> bool| orders.iter().filter(|order| wanted(order)).count();
    let focus = |order: &Command| matches!(order, Command::Specialize { .. });
    let pick = |order: &Command| matches!(order, Command::Choose { .. });
    let study = |order: &Command| matches!(order, Command::Research { .. });
    assert_eq!((count(&plain, focus), count(&plain, pick)), (1, 0));
    assert_eq!(count(&orders("(effect: Rule(DualSpecialization)), "), focus), 2, "dua spesialisasi di ibu kota");
    assert_eq!(count(&orders("(effect: Rule(LocalBonus)), "), pick), 1, "satu pilihan per kota");

    let gifted = orders("(effect: Rule(FreeFirstTech)), ");
    let first = gifted.iter().position(study).unwrap();
    assert!(first < plain.iter().position(study).unwrap_or(usize::MAX), "jatahnya dipakai lebih cepat");
    let Command::Research { tech, .. } = gifted[first] else { unreachable!() };
    let data = GameData::shipped();
    let price = |tech: u8| data.techs[usize::from(tech)].cost.total();
    let rest = gifted[first + 1..].iter().filter_map(|order| match order {
        Command::Research { tech, .. } => Some(price(*tech)),
        _ => None,
    });
    assert!(rest.max().is_none_or(|next| next <= price(tech)), "yang paling mahal dulu");
}

#[test]
fn bot_4_farms_its_terraces() {
    // Kota dikelilingi pegunungan, dan lumbungnya kosong.
    let farms = |bonuses: &str| {
        let mut table = table(2, "Inf", "", bonuses);
        let (x, y) = table.city(0);
        let around = (0..1200).map(|index: i32| (index % 40 - 20, index / 40 - 15));
        for (dx, dy) in around.filter(|(dx, dy)| dx.abs().max(dy.abs()) > 5) {
            if let Some(cell) = table.world.map().cell(x + dx, y + dy) {
                table.world.set_deposit(cell, None, 0);
                table.world.set_terrain(cell, Terrain::Mountain);
            }
        }
        table.until(150, |_| false);
        let mut survey = Survey::default();
        table.world.view(0).survey(&mut survey);
        survey.buildings.iter().filter(|site| site.kind == BuildingKind::Farm).count()
    };
    assert_eq!(farms("(effect: Time(of: Research, percent: -1)), "), 0);
    assert!(farms("(effect: Rule(TerraceFarm)), ") > 0, "tanpa ladang terasering");
}
