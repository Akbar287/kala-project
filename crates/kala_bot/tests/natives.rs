#![allow(clippy::unwrap_used)]
//! Bot memakai unit khas yang bekerja dan aturan bangsanya (`BOT-4`), dibaca dari datanya saja.

use kala_bot::Bot;
use kala_data::{
    BuildingKind, Code, Command, Cost, EntityId, Formation, GameData, Lineup, Pact, PlayerCommand, Scenario, Sources,
    Stance, TILE, Terrain, sort_by_key,
};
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
    start([age, age], &text.replace("bonuses: [", &format!("bonuses: [{bonuses}")), bonuses.is_empty())
}

/// `ages`: zaman awal dan akhir laganya.
fn start(ages: [u8; 2], text: &str, fed: bool) -> Table {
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
            ages,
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
    start([age, age], &text.replace("goods: [", &format!("buildings: [{building}], goods: [")), true)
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

impl Table {
    /// Semua perintah bot selama ini, sambil melawan pemain yang diam.
    fn orders(&mut self, seconds: u32) -> Vec<Command> {
        let mut orders = Vec::new();
        for _ in 0..seconds * 10 {
            if let Some(order) = self.bot.act(&self.world.view(0)) {
                orders.push(order.command.clone());
                self.world.queue(order);
            }
            self.world.step();
        }
        orders
    }

    /// Beberapa unit sejenis di petak bebas sekitar titik ini.
    fn troop(&mut self, kind: &str, player: u8, count: i32, (x, y): (i32, i32)) -> Vec<EntityId> {
        let kind = self.world.data().unit_index(kind).unwrap();
        let spots = (0..400).map(|index: i32| (x - 10 + index % 20, y - 10 + index / 20));
        let mut free: Vec<(i32, i32)> = spots.map(|(x, y)| (x * TILE + 512, y * TILE + 512)).collect();
        free.retain(|(x, y)| self.world.map().is_free_at(*x, *y));
        sort_by_key(&mut free, |spot| ((spot.0 / TILE - x).pow(2) + (spot.1 / TILE - y).pow(2), *spot));
        let spots = free.into_iter().take(count as usize);
        spots.collect::<Vec<_>>().into_iter().map(|(x, y)| self.world.spawn(kind, player, x, y).unwrap()).collect()
    }
}

#[test]
fn bot_4_saves_for_the_next_age_without_barracks() {
    // Semua pekerja sudah ada, jadi yang ditunggu hanya Barak, yang untuk bangsa ini masih terkunci.
    let age = |bonuses: &str| {
        let text = NATION.replace("CLASS", "Inf").replace("AGES", "(9, 9)").replace("FIELDS", "");
        let mut table = start([1, 2], &text.replace("bonuses: [", &format!("bonuses: [{bonuses}")), true);
        table.bot = Bot::new(GameData::shipped().bot("normal"), 5, 0);
        table.until(600, |world| world.player(0).age() > 1);
        (table.world.player(0).age(), table.world.tick() / 10)
    };
    let (free, locked) = (age("(effect: Time(of: Research, percent: -1)), "), age("(effect: Rule(NoStandingArmy)), "));
    assert_eq!((free.0, locked.0), (2, 2));
    assert!(locked.1 <= free.1 + 60, "{locked:?} lawan {free:?}");
}

#[test]
fn bot_4_digs_toward_its_attackers() {
    let orders = |bonuses: &str| {
        let mut table = table(3, "Inf", "", bonuses);
        let (x, y) = table.city(0);
        let far = if x > 48 { -1 } else { 1 };
        table.place(0, BuildingKind::Barracks, (x - far * 5, y));
        let away = table.place(0, BuildingKind::Barracks, (x + far * 24, y));
        let mut survey = Survey::default();
        table.world.view(0).survey(&mut survey);
        let center = survey.buildings.iter().find(|site| site.id == away).unwrap().center;
        table.troop("swordsman", 0, 8, (center.0 / TILE, center.1 / TILE + 4));
        table.troop("swordsman", 1, 3, (x - far * 9, y));
        (away, table.orders(40))
    };
    let (_, plain) = orders("(effect: Time(of: Research, percent: -1)), ");
    assert!(!plain.iter().any(|order| matches!(order, Command::Board { .. })), "tidak ada terowongan");
    let (away, dug) = orders("(effect: Rule(Tunnels)), ");
    let entered = dug.iter().position(|order| matches!(order, Command::Board { into, .. } if *into == away));
    let left =
        dug.iter().position(|order| matches!(order, Command::Unload { from, x, .. } if from[0] == away && *x > 0));
    assert!(entered.is_some() && entered < left, "{entered:?} {left:?}");
}

#[test]
fn bot_4_circles_its_wagons_when_outnumbered() {
    let fort = |bonuses: &str| {
        let mut table = table(4, "Inf", "", bonuses);
        let (x, y) = table.city(0);
        table.troop("trebuchet", 0, 6, (x + 5, y + 5));
        // Terlihat dari rumah di tepi kota, tetapi masih menunggu di luar.
        [-3, 0, 3].into_iter().for_each(|side| _ = table.place(0, BuildingKind::House, (x - 9, y + side)));
        let raiders = table.troop("trebuchet", 1, 20, (x - 14, y));
        let wait = Command::Stance { units: raiders.clone(), stance: Stance::HoldFire };
        table.world.queue(PlayerCommand { tick: 1, player: 1, seq: 0, command: wait });
        let under = table.orders(20);
        raiders.into_iter().for_each(|unit| _ = table.world.despawn(unit));
        let formed = |orders: &[Command], wanted: Formation| {
            orders.iter().any(|order| matches!(order, Command::Formation { formation, .. } if *formation == wanted))
        };
        (formed(&under, Formation::WagonFort), formed(&table.orders(20), Formation::Line))
    };
    assert_eq!(fort("(effect: Time(of: Research, percent: -1)), "), (false, false));
    assert_eq!(fort("(effect: Rule(WagonFort)), "), (true, true), "lalu bergerak lagi setelah aman");
}

#[test]
fn bot_4_ends_the_peace_a_neutral_nation_starts_with() {
    let mut table = table(3, "Inf", "", "(effect: Rule(WarNotice)), ");
    assert_eq!(table.world.pact(0, 1), Pact::Peace);
    assert!(table.until(120, |world| world.pact(0, 1) == Pact::War));
}

#[test]
fn bot_4_opens_trade_posts_outside_its_borders() {
    let posts = |bonuses: &str| {
        let mut table = table(3, "Inf", "", bonuses);
        table.until(300, |_| false);
        table.world.building_ids(0, Some(BuildingKind::TradePost)).len()
    };
    assert_eq!(posts("(effect: Time(of: Research, percent: -1)), "), 0);
    assert!(posts("(effect: Rule(TradePost)), ") >= 2);
}

#[test]
fn bot_4_borrows_one_building() {
    let lent = r#"buildings: [
        (id: "zzz_mill", replaces: Farm, recipe: "zzz_mill", status: Draft, sources: []),
        (id: "zzz_fair", replaces: Market, recipe: "zzz_fair", status: Draft, sources: []),
    ], goods: ["#;
    let text = NATION.replace("CLASS", "Inf").replace("AGES", "(4, 4)").replace("FIELDS", "");
    let text = text.replace("bonuses: [", "bonuses: [(effect: Rule(BorrowedBuilding)), ").replace("goods: [", lent);
    let orders = start([4, 4], &text, false).orders(30);
    assert_eq!(orders.iter().filter(|order| matches!(order, Command::Choose { .. })).count(), 1);
}

/// Pulau kecil di tengah air dangkal. Sisanya laut dangkal, tanpa sumber daya.
fn islet(age: u8, bonuses: &str, radius: i32) -> Table {
    let mut table = table(age, "Inf", "", bonuses);
    let ((x, y), size) = (table.city(0), i32::from(table.world.map().size()));
    for index in 0..size * size {
        let (cx, cy) = (index % size, index / size);
        if (cx - x).abs().max((cy - y).abs()) > radius {
            let cell = table.world.map().cell(cx, cy).unwrap();
            table.world.set_deposit(cell, None, 0);
            table.world.set_terrain(cell, Terrain::Shallow);
        }
    }
    table
}

/// Bangunan pemain 0 yang tapaknya menyentuh petak bermedan ini.
fn standing_on(table: &Table, kind: BuildingKind, terrain: Terrain) -> usize {
    let map = table.world.map();
    let mut survey = Survey::default();
    table.world.view(0).survey(&mut survey);
    let side = i32::from(table.world.data().building(kind).unwrap().size);
    let wet = |center: (i32, i32)| {
        let corner = (center.0 / TILE - side / 2, center.1 / TILE - side / 2);
        (0..side * side).any(|index| {
            map.cell(corner.0 + index % side, corner.1 + index / side)
                .is_some_and(|cell| map.terrain_at(cell) == terrain)
        })
    };
    survey.buildings.iter().filter(|site| site.kind == kind && wet(site.center)).count()
}

#[test]
fn bot_4_builds_over_the_water_when_its_island_is_full() {
    let homes = |bonuses: &str| {
        let mut table = islet(3, bonuses, 5);
        let home = table.city(0);
        // Hanya prajurit yang memakan populasi.
        table.troop("swordsman", 0, 12, home);
        table.until(120, |_| false);
        standing_on(&table, BuildingKind::House, Terrain::Shallow)
    };
    assert_eq!(homes("(effect: Time(of: Research, percent: -1)), "), 0);
    assert!(homes("(effect: Rule(BuildOnWater)), ") > 0);
}

#[test]
fn bot_4_drains_land_only_when_it_is_cramped() {
    let land = |radius: i32| {
        let mut table = islet(3, "(effect: Rule(Polder)), ", radius);
        let dry = |table: &Table| table.world.map().terrain().iter().filter(|kind| **kind != Terrain::Shallow).count();
        let before = dry(&table);
        table.until(300, |_| false);
        dry(&table) - before
    };
    assert!(land(5) >= 4, "pulau yang penuh diperluas");
    assert_eq!(land(30), 0, "selama masih ada tempat, Mineralnya disimpan");
}

#[test]
fn bot_4_settles_the_reef() {
    let cities = |bonuses: &str| {
        let mut table = islet(3, bonuses, 14);
        let home = table.city(0);
        table.troop("worker", 0, 20, home);
        table.until(300, |_| false);
        table.world.building_ids(0, Some(BuildingKind::TownCenter)).len()
    };
    assert_eq!(cities("(effect: Time(of: Research, percent: -1)), "), 1);
    assert_eq!(cities("(effect: Rule(AtollCity)), "), 2);
}

#[test]
fn bot_4_puts_its_fortress_where_it_closes_the_river() {
    let mut table = table(5, "Inf", "", "(effect: Rule(RiverChain)), ");
    let (home, size) = (table.city(0), i32::from(table.world.map().size()));
    // Sungai selebar lima petak di satu sisi kota.
    for (x, y) in (0..size).flat_map(|y| (home.0 + 11..home.0 + 16).map(move |x| (x, y))) {
        let cell = table.world.map().cell(x, y).unwrap();
        table.world.set_deposit(cell, None, 0);
        table.world.set_terrain(cell, Terrain::Shallow);
    }
    // Sungainya sudah dikenal. Bot tidak menebak air yang belum pernah dilihatnya.
    let boat = table.world.data().unit_index("scout-boat").unwrap();
    table.world.spawn(boat, 0, (home.0 + 13) * TILE, home.1 * TILE).unwrap();
    table.until(2, |_| false);
    table.troop("worker", 0, 45, home);
    table.until(300, |world| !world.building_ids(0, Some(BuildingKind::Fortress)).is_empty());
    let fort = table.world.building_ids(0, Some(BuildingKind::Fortress))[0];
    table.until(120, |world| world.panel(0, &[fort]).selection.is_some_and(|shown| shown.built >= 100));
    let notes = table.world.panel(0, &[fort]).selection.unwrap().notes;
    assert!(notes.iter().any(|note| note.key == "note-chain" && note.value == 5), "{notes:?}");
}
