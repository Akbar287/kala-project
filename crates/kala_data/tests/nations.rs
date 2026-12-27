#![allow(clippy::unwrap_used)]
//! Bangsa: format §13.1, kosakata §13.3, dan pemeriksanya.

use kala_data::{
    Boon, BuildingKind, Code, Effect, GameData, HeirloomKind, Kin, Level, Lineup, NationDef, Role, RuleId, Sources,
    Style, UnitClass, When,
};
use serde::Deserialize;

const SPECIFICATION: &str = include_str!("../../../specification.md");

/// Baris tabel Lampiran B: kode dan semua kolomnya.
fn roster() -> Vec<Vec<&'static str>> {
    let appendix = SPECIFICATION.split("\n## Lampiran B.").nth(1).unwrap().split("\n## Lampiran C.").next().unwrap();
    let cells = |line: &'static str| line.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>();
    let is_code =
        |row: &Vec<&str>| row.len() == 7 && row[0].len() == 3 && row[0].bytes().all(|c| c.is_ascii_uppercase());
    appendix.lines().filter(|line| line.starts_with('|')).map(cells).filter(is_code).collect()
}

#[derive(Deserialize)]
struct Power(String, Vec<Boon>, String);

fn powers() -> Vec<Power> {
    ron::from_str(&include_str!("powers.ron").replace("waits: ", "")).unwrap()
}

#[test]
fn bgs_1_the_roster_has_195_nations_and_each_power_fits_the_vocabulary() {
    let (roster, powers) = (roster(), powers());
    assert_eq!(roster.len(), 195);
    let codes = |list: &mut dyn Iterator<Item = String>| {
        let mut codes: Vec<String> = list.collect();
        codes.sort();
        codes
    };
    assert_eq!(
        codes(&mut roster.iter().map(|row| row[0].to_owned())),
        codes(&mut powers.iter().map(|power| power.0.clone()))
    );
    // Hanya yang memang menunggu milestone lain yang belum lengkap (§13.3).
    let waiting: Vec<&str> = powers.iter().filter(|power| !power.2.is_empty()).map(|power| power.0.as_str()).collect();
    assert_eq!(waiting, ["QAT"]);
    // Semua bangsa di tabel §7.7 memakai aturannya, dan tidak ada bangsa lain.
    let table = SPECIFICATION.split("| RuleId | Bangsa | Detail |").nth(1).unwrap().split("\n\n").next().unwrap();
    let mut expected: Vec<(String, String)> = Vec::new();
    for line in table.lines().filter(|line| line.starts_with("| `")) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        expected.extend(cells[2].split(", ").map(|code| (code.to_owned(), cells[1].trim_matches('`').to_owned())));
    }
    let mut used: Vec<(String, String)> = Vec::new();
    for Power(code, boons, _) in &powers {
        for boon in boons {
            if let Effect::Rule(rule) = &boon.effect {
                used.push((code.clone(), format!("{rule:?}")));
            }
        }
    }
    expected.sort();
    used.sort();
    assert_eq!(used, expected);
}

#[test]
fn bgs_1_every_power_passes_the_validator_once_its_rule_exists() {
    let data = GameData::shipped();
    for Power(code, boons, _) in powers() {
        let text = nation("ZZZ").replace("bonuses: []", &format!("bonuses: {}", ron::to_string(&boons).unwrap()));
        let built = Sources::shipped().with_nation("ZZZ", text).build();
        let ready = boons.iter().all(|boon| !matches!(boon.effect, Effect::Rule(rule) if !rule.is_ready()));
        match built {
            Ok(built) => assert!(ready && built.nations.len() == data.nations.len() + 1, "{code}"),
            Err(error) => assert!(!ready && error.to_string().contains("belum dibuat"), "{code}: {error}"),
        }
    }
    assert!([RuleId::MovableCity, RuleId::AutoRoads, RuleId::LakeFarm].iter().all(|rule| rule.is_ready()));
}

/// Bangsa tingkat C yang lengkap tetapi tanpa kekuatan, untuk diisi test.
fn nation(code: &str) -> String {
    let id = code.to_ascii_lowercase();
    format!(
        r#"(
    code: "{code}", kit: "oceania", level: C, styles: [Maritime],
    bonuses: [],
    units: [(id: "{id}_guard", class: Inf, ages: (4, 5), rig: "human", parts: [], status: Draft, sources: [])],
    heroes: [(id: "{id}_leader", role: Commander, age: 4, died: Some(1364), status: Draft, sources: [])],
    landmark: (id: "{id}_hall", age: 4, recipe: "hall", status: Draft, sources: []),
    goods: [(id: "{id}_shell", category: Economy, age: 2, status: Draft, sources: [])],
    shared_heritage: None,
)"#
    )
}

const POWER: &str = "bonuses: [(effect: Gather(percent: 5))]";

fn built(code: &str, change: impl FnOnce(String) -> String) -> Result<GameData, String> {
    let text = change(nation(code).replace("bonuses: []", POWER));
    Sources::shipped().with_nation(code, text).build().map_err(|error| error.to_string())
}

#[track_caller]
fn rejected(from: &str, to: &str) -> String {
    built("ZZZ", |text| {
        assert!(text.contains(from), "contohnya tidak memuat {from:?}");
        text.replacen(from, to, 1)
    })
    .map(|_| ())
    .expect_err("seharusnya ditolak")
}

#[test]
fn data_3_validator_rejects_conditions_nothing_reads() {
    let with = |power: &str| rejected(POWER, &format!("bonuses: [{power}]"));
    for power in [
        "(effect: PopCap(flat: 5), when: Terrain([Desert]))",
        "(effect: Border(flat: 1), when: Near([Tower], 8))",
        "(effect: Gather(percent: 5), when: OnAgeUp(0))",
        "(effect: Gather(percent: 5), when: First)",
        "(effect: Gather(percent: 5), when: JustLanded(5))",
        "(effect: Stat(stat: Speed, percent: 5), when: AgainstBuildings)",
        "(effect: Heal(of: Buildings([]), per_10k: 5), when: CityTaken)",
    ] {
        assert!(with(power).contains("tidak dibaca"), "{power}: {}", with(power));
    }
    assert!(with("(effect: Gather(percent: 5), reach: 4)").contains("sekitarnya"));
    assert!(with("(effect: Gather(percent: 5), foes: true)").contains("lawan"));
}

/// Contoh di spesifikasi harus tetap bisa dibaca.
#[test]
fn data_1_the_example_in_section_13_1_is_read() {
    let example = SPECIFICATION.split("```ron\n").nth(1).unwrap().split("```").next().unwrap();
    let nation: NationDef = ron::from_str(example).unwrap();
    assert_eq!((nation.code.as_str(), nation.kit.as_str(), nation.level), ("IDN", "nusantara", Level::C));
    assert_eq!(nation.styles, [Style::Maritime, Style::Trade]);
    assert_eq!(nation.bonuses[1].when, When::PerIslandCity { max: 6 });
    assert_eq!((nation.units[0].class, nation.units[0].ages), (UnitClass::Nav, (4, 5)));
    assert_eq!((nation.heroes[0].role, nation.heroes[0].died), (Role::Commander, Some(1364)));
    assert_eq!((nation.landmark.age, nation.goods[0].category), (4, HeirloomKind::Economy));
}

#[test]
fn data_1_item_ids_start_with_the_nation_code() {
    assert!(built("ZZZ", |text| text).is_ok());
    assert!(rejected("zzz_guard", "guard").contains("DATA-1"));
    assert!(rejected("zzz_guard", "idn_guard").contains("DATA-1"));
    assert!(rejected("zzz_guard", "zzz_Guard").contains("DATA-1"));
    assert!(rejected("\"ZZZ\"", "\"ZZ\"").contains("kode bangsa"));
    assert!(rejected("\"ZZZ\"", "\"YYY\"").contains("YYY"));
}

#[test]
fn data_3_validator_rejects_bad_nations() {
    assert!(rejected("age: 4, died", "age: 11, died").contains("zaman"));
    assert!(rejected("ages: (4, 5)", "ages: (5, 4)").contains("zaman"));
    assert!(rejected("Some(1364)", "Some(1990)").contains("BGS-11"));
    assert!(built("ZZZ", |text| text.replace("Some(1364)", "None")).is_ok(), "tokoh legenda");
    assert!(rejected("oceania", "atlantis").contains("atlantis"));
    assert!(rejected("Gather(", "Fly(").contains("nations/ZZZ.ron"));
    assert!(rejected("Gather(percent: 5)", "Rule(SeaToll)").contains("SeaToll"));
    assert!(
        rejected("Gather(percent: 5)", "Stat(stat: Hp, who: (units: [\"wizard\"]), percent: 5)").contains("wizard")
    );
    assert!(rejected("zzz_leader", "zzz_guard").contains("lebih dari sekali"));
    assert!(rejected("class: Inf", "class: Sup").contains("like"));
    assert!(rejected("bonuses: [(effect: Gather(percent: 5))]", "bonuses: []").contains("kekuatan utama"));
}

#[test]
fn data_4_final_items_need_two_sources() {
    assert!(rejected("died: Some(1364), status: Draft", "died: Some(1364), status: Final").contains("DATA-4"));
    let sourced = built("ZZZ", |text| {
        text.replace(
            "died: Some(1364), status: Draft, sources: []",
            "died: Some(1364), status: Final, sources: [\"a\", \"b\"]",
        )
    });
    assert!(sourced.is_ok());
}

#[test]
fn bgs_3_each_level_has_its_minimum_content() {
    assert!(rejected("level: C", "level: B").contains("tingkat B"));
    assert!(rejected("level: C", "level: A").contains("tingkat A"));
    assert!(rejected("units: [(", "extras: [(effect: Gather(percent: 5))], units: [(").contains("tingkat C"));
}

#[test]
fn bgs_4_an_item_belongs_to_exactly_one_nation() {
    let data = GameData::shipped();
    let mut owners = std::collections::BTreeMap::new();
    for nation in &data.nations {
        for item in nation.items() {
            assert_eq!(owners.insert(item.id, nation.code), None, "{} dimiliki dua bangsa", item.id);
        }
    }
    let mut twice = built("ZZZ", |text| text).unwrap();
    twice.nations.push(NationDef {
        code: Code::new("YYY").unwrap(),
        ..twice.nation(Code::new("ZZZ").unwrap()).unwrap().clone()
    });
    assert!(twice.validate().is_err());
}

#[test]
fn bgs_6_native_units_take_the_class_stats_of_their_age() {
    let data = built("ZZZ", |text| text).unwrap();
    let code = Code::new("ZZZ").unwrap();
    let joined = data.joined(&Lineup::new(&[Code::GENERIC, code]));
    let of = |id: &str| &joined.units[usize::from(joined.unit_index(id).unwrap())];
    let (first, second) = (of("zzz_guard"), of("zzz_guard@5"));
    assert_eq!((first.age, second.age, first.until), (4, 5, 5));
    assert_eq!((first.key(), second.key()), ("zzz_guard".into(), "zzz_guard".into()));
    // Granatir zaman 5 menembak dari jauh, prajurit zaman 4 tidak. Unit khasnya mengikuti keduanya.
    let range = |unit| joined.unit_stats(unit).unwrap().range;
    assert_eq!((range(first), range(second)), (500, 3000));
    assert_eq!((first.edge.hp, first.edge.attack, first.edge.cost), (12, 12, 10));
    assert_eq!(first.traits.len(), 1, "sifat bawaan INF");
    assert!(!first.fits_line(), "bukan tujuan peningkatan lini");
}

#[test]
fn tek_19_only_the_nations_in_play_are_loaded() {
    let data = built("ZZZ", |text| text).unwrap();
    let code = Code::new("ZZZ").unwrap();
    let plain = data.joined(&Lineup::GENERIC);
    assert!(plain.nations.is_empty());
    assert_eq!(plain.units, data.units);
    let twice = data.joined(&Lineup::new(&[code, code]));
    assert_eq!(twice.nations.len(), 1);
    assert_eq!(twice.units.len(), data.units.len() + 3, "dua zaman unit khas dan satu tokoh");
    assert_eq!(twice.nation_index(code), Some(0));
    assert_eq!(GameData::decode(&data.encode()).unwrap(), data);
    let packed = data.nation(code).unwrap().encode();
    let mut other = data.core();
    assert_eq!(other.roster.last().map(|card| card.code), Some(code), "menu tetap mengenalnya");
    other.enlist(&packed).unwrap();
    let mut alone = data.clone();
    alone.nations.retain(|nation| nation.code == code);
    assert_eq!(other, alone);
    // Paket dari versi lain tidak boleh tercampur.
    let mut changed = data.nation(code).unwrap().clone();
    changed.shared_heritage = Some("lain".into());
    assert!(data.core().enlist(&changed.encode()).is_err());
}

/// Semua unit Zaman 10 kecuali Infanteri Eksoskeleton, Operator Drone, dan pekerja. Robot khas bangsa ikut,
/// walaupun kelasnya infanteri.
#[test]
fn zai_4_native_robots_are_autonomous() {
    let data = GameData::shipped();
    for nation in &data.nations {
        let joined = data.joined(&Lineup::new(&[nation.code]));
        for unit in joined.units.iter().filter(|unit| unit.is_kin(Kin::Native)) {
            assert_eq!(unit.is_kin(Kin::Autonomous), unit.age == GameData::AGES, "{}", unit.key());
        }
        assert!(joined.units.iter().filter(|unit| unit.is_hero()).all(|unit| !unit.is_kin(Kin::Autonomous)));
    }
    let plain = |id: &str| data.units.iter().find(|unit| unit.id == id).unwrap().is_kin(Kin::Autonomous);
    assert!(!plain("exo-infantry") && !plain("drone-operator") && !plain("worker"));
    assert!(plain("autonomous-tank") && plain("drone-swarm"));
}

#[test]
fn bgs_17_there_are_23_kits_as_in_appendix_b() {
    let mut titles: Vec<&str> = SPECIFICATION
        .lines()
        .filter(|line| line.starts_with("### B."))
        .map(|line| line.rsplit("(`").next().unwrap().trim_end_matches("`)"))
        .collect();
    let data = GameData::shipped();
    let mut kits: Vec<&str> = data.kits.iter().map(|kit| kit.id.as_str()).collect();
    titles.sort_unstable();
    kits.sort_unstable();
    assert_eq!(titles, kits);
    assert_eq!(kits.len(), 23);
}

#[test]
fn bgs_7_landmark_costs_800_wealth() {
    let data = GameData::shipped();
    let landmark = data.building(BuildingKind::Landmark).unwrap();
    assert_eq!((landmark.cost.total(), landmark.cost.wealth, landmark.territory), (800, 800, 3));
    assert_eq!(data.rules.landmark.power_percent, 25);
}

#[test]
fn bot_4_styles_tilt_a_level_without_changing_its_strength() {
    let data = GameData::shipped();
    let easy = data.bot("easy");
    assert_eq!(&easy.styled(&data.styles, &[]), easy, "bangsa umum memakai tingkatnya apa adanya");
    let share = |level: &kala_data::BotLevel, class: UnitClass| {
        let total: i32 = level.army.iter().map(|(_, share)| share).sum();
        level.army.iter().find(|(own, _)| *own == class).unwrap().1 * 100 / total
    };
    let riders = easy.styled(&data.styles, &[Style::Cavalry]);
    assert!(share(&riders, UnitClass::Cav) >= 2 * share(easy, UnitClass::Cav));
    let sailors = easy.styled(&data.styles, &[Style::Maritime, Style::Trade]);
    assert!(sailors.sea.fleet.last() > easy.sea.fleet.last());
    assert!(sailors.focus.starts_with(&[kala_data::Focus::Farming, kala_data::Focus::Trade]));
    assert_eq!(sailors.focus.len(), easy.focus.len(), "spesialisasinya hanya berganti urutan");
    for style in Style::ALL {
        let level = easy.styled(&data.styles, &[style]);
        assert_ne!(&level, easy, "{style:?} tidak mengubah apa pun");
        // Kecepatan berpikir dan besar pasukan milik tingkatnya, bukan gayanya.
        let strength = |level: &kala_data::BotLevel| {
            (
                level.commands_per_minute,
                level.reaction_ticks,
                level.workers.clone(),
                level.army_to_attack.clone(),
                level.first_attack_minute,
            )
        };
        assert_eq!(strength(&level), strength(easy));
    }
}

#[test]
fn bot_4_styles_respect_the_building_plan_of_a_level() {
    let data = GameData::shipped();
    let first = |level: &str, style: Style, kind: BuildingKind| {
        let level = data.bot(level).styled(&data.styles, &[style]);
        level.buildings.iter().find(|(own, ..)| *own == kind).map(|(_, hands, _)| *hands)
    };
    // Tingkat yang membangun militernya lebih awal memakai rencana gayanya apa adanya.
    assert_eq!(first("easy", Style::Defensive, BuildingKind::Tower), Some(20));
    assert_eq!(first("easy", Style::Cavalry, BuildingKind::Stable), Some(14));
    // Sulit sengaja tidak mendirikan menara dan benteng, dan gaya tidak mengembalikannya.
    assert_eq!(first("hard", Style::Defensive, BuildingKind::Tower), None);
    assert_eq!(first("hard", Style::Defensive, BuildingKind::Fortress), None);
    // Kandangnya tetap lebih awal daripada bangsa lain, tetapi tidak mendahului ekonominya.
    assert_eq!(first("hard", Style::Cavalry, BuildingKind::Stable), Some(21));
    assert_eq!(first("hard", Style::Trade, BuildingKind::Stable), Some(28));
}

#[test]
fn data_3_every_style_needs_one_sound_plan() {
    let broken = |change: fn(&str) -> String| Sources::shipped().with("styles.ron", change).build().unwrap_err();
    let error = broken(|text| text.replace("style: Science", "style: Trade")).to_string();
    assert!(error.contains("gaya bot"), "{error}");
    let error = broken(|text| text.replace("(Cav, 400)", "(Civ, 400)")).to_string();
    assert!(error.contains("bukan kelas tempur"), "{error}");
}
