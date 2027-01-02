#![allow(clippy::unwrap_used)]
//! Bangsa: format §13.1, kosakata §13.3, dan pemeriksanya.

use kala_data::{
    BuildingKind, Code, Effect, GameData, HeirloomKind, Kin, Level, Lineup, NationDef, Role, RuleId, Sources, Style,
    UnitClass, When,
};

use std::collections::BTreeMap;

const SPECIFICATION: &str = include_str!("../../../specification.md");

/// Baris tabel Lampiran B yang diawali kode bangsa dan punya sekian kolom.
fn rows(columns: usize) -> Vec<Vec<&'static str>> {
    let appendix = SPECIFICATION.split("\n## Lampiran B.").nth(1).unwrap().split("\n## Lampiran C.").next().unwrap();
    let cells = |line: &'static str| line.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>();
    let is_code =
        |row: &Vec<&str>| row.len() == columns && row[0].len() == 3 && row[0].bytes().all(|c| c.is_ascii_uppercase());
    appendix.lines().filter(|line| line.starts_with('|')).map(cells).filter(is_code).collect()
}

/// Isi dasar semua bangsa, B.1 sampai B.23.
fn roster() -> Vec<Vec<&'static str>> {
    rows(7)
}

/// Isi tambahan bangsa tingkat menengah, B.24.
fn middles() -> Vec<Vec<&'static str>> {
    rows(6)
}

/// Nama item di teks Indonesia, tanpa penjelasannya.
fn names() -> BTreeMap<String, String> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n/id/nations");
    let files = std::fs::read_dir(folder).unwrap().map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap());
    let lines = |text: String| {
        let named = text.lines().filter(|line| !line.starts_with([' ', '#'])).filter_map(|line| line.split_once(" = "));
        named.map(|(id, name)| (id.to_owned(), name.to_owned())).collect::<Vec<_>>()
    };
    files.flat_map(lines).collect()
}

/// Folder bangsa: yang sudah jadi, lalu yang masih draf. Draf sudah punya angka, tetapi belum diteliti dan
/// belum digambar.
const FOLDERS: [&str; 2] = ["nations", "drafts"];

/// Kode dan isi semua berkas bangsa di satu folder.
fn texts(folder: &str) -> Vec<(String, String)> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data").join(folder);
    let Ok(files) = std::fs::read_dir(folder) else { return Vec::new() };
    let paths = files.map(|file| file.unwrap().path());
    let mut texts: Vec<(String, String)> = paths
        .map(|path| (path.file_stem().unwrap().to_string_lossy().into(), std::fs::read_to_string(&path).unwrap()))
        .collect();
    texts.sort();
    texts
}

fn everyone() -> Vec<NationDef> {
    let texts = FOLDERS.iter().flat_map(|folder| texts(folder));
    texts.map(|(code, text)| ron::from_str(&text).unwrap_or_else(|error| panic!("{code}: {error}"))).collect()
}

/// `Nama (NAV 4–5)` menjadi `NAV` dan zamannya. Huruf di depan angka boleh menempel, misalnya `(K4)`.
fn note(cell: &str) -> (&str, Vec<u8>) {
    let inside = cell.rsplit_once('(').unwrap().1.trim_end_matches(')');
    let at = inside.find(|letter: char| letter.is_ascii_digit()).unwrap_or(inside.len());
    let ages = inside[at..].split('–').filter(|age| !age.is_empty()).map(|age| age.parse().unwrap()).collect();
    (inside[..at].trim(), ages)
}

/// Lampiran B dan berkas datanya menyebut hal yang sama, jadi perbaikan di satu tempat tidak tertinggal di
/// tempat lain.
#[test]
fn bgs_1_all_195_rows_of_the_appendix_match_their_data() {
    let (roster, nations) = (roster(), everyone());
    assert_eq!((roster.len(), nations.len()), (195, 195));
    let classes = ["Inf", "Acv", "Rng", "Cav", "Sge", "Nav", "Sup"];
    let roles = [("K", "Commander"), ("J", "Explorer"), ("C", "Scholar"), ("P", "Builder"), ("D", "Diplomat")];
    let goods = ["Economy", "P Food", "Military", "I Science", "B Culture", "Technology"];
    let mut problems = Vec::new();
    for row in &roster {
        let Some(nation) = nations.iter().find(|nation| nation.code.as_str() == row[0]) else {
            problems.push(format!("{} tidak punya berkas", row[0]));
            continue;
        };
        let (class, ages) = note(row[3]);
        let class = classes.iter().find(|name| name.to_uppercase() == class).unwrap();
        let ages = (ages[0], *ages.last().unwrap());
        let unit = nation.units.iter().any(|unit| format!("{:?}", unit.class) == *class && unit.ages == ages);
        let (role, age) = note(row[4]);
        let role = roles.iter().find(|(letter, _)| *letter == role).unwrap().1;
        let hero = nation.heroes.iter().any(|hero| format!("{:?}", hero.role) == role && hero.age == age[0]);
        let landmark = nation.landmark.age == note(row[5]).1[0];
        let (kind, age) = note(row[6]);
        let kind = goods.iter().find(|name| name.starts_with(kind)).unwrap().rsplit(' ').next().unwrap();
        let age = age.first().copied().unwrap_or(2);
        let good = nation.goods.iter().any(|good| format!("{:?}", good.category) == kind && good.age == age);
        let found = [("unit", unit), ("tokoh", hero), ("landmark", landmark), ("objek", good)];
        problems.extend(found.iter().filter(|(_, fits)| !fits).map(|(what, _)| format!("{} {what}", row[0])));
    }
    assert!(problems.is_empty(), "berbeda dari Lampiran B: {problems:?}");
}

/// Nama yang dibaca pemain sama dengan nama di Lampiran B. Delapan bangsa acuan rinciannya di Lampiran A.
#[test]
fn bgs_1_the_appendix_names_items_as_the_game_does() {
    let (names, mut problems) = (names(), Vec::new());
    let called = |cell: &str| cell.rsplit_once(" (").unwrap().0.to_owned();
    for (_, text) in texts("nations") {
        let nation: NationDef = ron::from_str(&text).unwrap();
        if nation.level == Level::A {
            continue;
        }
        let code = nation.code.as_str();
        let units = nation.units.iter().map(|unit| &unit.id);
        let mut ids: Vec<&String> = units.chain(nation.heroes.iter().map(|hero| &hero.id)).collect();
        ids.extend(nation.buildings.iter().map(|building| &building.id));
        ids.extend(nation.goods.iter().map(|good| &good.id).chain([&nation.landmark.id]));
        let mut written: Vec<String> = Vec::new();
        for row in roster().iter().filter(|row| row[0] == code) {
            written.extend(row[3..].iter().map(|cell| called(cell)));
        }
        for row in middles().iter().filter(|row| row[0] == code) {
            written.extend(row[2].split("; ").chain([row[3], row[4]]).map(called));
        }
        let mut shown: Vec<String> = ids.iter().map(|id| names.get(*id).cloned().unwrap_or_default()).collect();
        written.sort();
        shown.sort();
        if written != shown {
            problems.push(format!("{code}: {written:?} di Lampiran B, {shown:?} di permainan"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Bagian B.24 memuat isi tambahan tiap bangsa tingkat menengah, dan datanya sama.
#[test]
fn bgs_3_the_middle_nations_match_their_table() {
    let (table, nations) = (middles(), everyone());
    let middle: Vec<&NationDef> = nations.iter().filter(|nation| nation.level == Level::B).collect();
    let mut codes: Vec<&str> = table.iter().map(|row| row[0]).collect();
    let mut expected: Vec<&str> = middle.iter().map(|nation| nation.code.as_str()).collect();
    codes.sort_unstable();
    expected.sort_unstable();
    assert_eq!(codes, expected);
    let (names, mut problems) = (names(), Vec::new());
    for nation in middle {
        let row = table.iter().find(|row| row[0] == nation.code.as_str()).unwrap();
        for cell in row[2].split("; ") {
            let (class, ages) = note(cell);
            let fits = |unit: &kala_data::NativeUnit| {
                format!("{:?}", unit.class).to_uppercase() == class && unit.ages == (ages[0], *ages.last().unwrap())
            };
            if !nation.units.iter().any(fits) {
                problems.push(format!("{} {cell}", row[0]));
            }
        }
        let (_, age) = note(row[3]);
        if !nation.heroes.iter().any(|hero| hero.age == age[0]) {
            problems.push(format!("{} {}", row[0], row[3]));
        }
        let history: Vec<&str> = row[5].split(" · ").collect();
        let shown: Vec<&str> = (1..=GameData::AGES)
            .map(|age| names.get(&format!("history-{}-{age}", row[0])).map_or("", String::as_str))
            .collect();
        if history != shown {
            problems.push(format!("{} garis sejarah", row[0]));
        }
    }
    assert!(problems.is_empty(), "berbeda dari B.24: {problems:?}");
}

#[test]
fn bgs_19_only_the_nations_in_the_table_use_a_special_rule() {
    let table = SPECIFICATION.split("| RuleId | Bangsa | Detail |").nth(1).unwrap().split("\n\n").next().unwrap();
    let mut expected: Vec<(String, String)> = Vec::new();
    for line in table.lines().filter(|line| line.starts_with("| `")) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        expected.extend(cells[2].split(", ").map(|code| (code.to_owned(), cells[1].trim_matches('`').to_owned())));
    }
    let mut used: Vec<(String, String)> = Vec::new();
    for nation in everyone() {
        used.extend(rules(&nation).map(|rule| (nation.code.to_string(), format!("{rule:?}"))));
    }
    expected.sort();
    used.sort();
    assert_eq!(used, expected);
}

fn rules(nation: &NationDef) -> impl Iterator<Item = RuleId> + '_ {
    nation.bonuses.iter().filter_map(|boon| if let Effect::Rule(rule) = boon.effect { Some(rule) } else { None })
}

/// Semua draf dimuat sekaligus bersama bangsa yang sudah jadi.
#[test]
fn bgs_1_every_draft_passes_the_validator() {
    let drafts = texts("drafts");
    let all = drafts.iter().fold(Sources::shipped(), |sources, (code, text)| sources.with_nation(code, text.as_str()));
    let data = all.build().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(data.nations.len(), 195);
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

/// Jangkauan unit ditulis dalam seperseribu petak dan jangkauan bangunan dalam petak. Salah satuan membuat kekuatannya
/// tidak terasa sama sekali, jadi ditolak.
#[test]
fn data_3_validator_rejects_a_range_in_the_wrong_unit() {
    let with = |power: &str| rejected(POWER, &format!("bonuses: [(effect: {power})]"));
    assert!(with("Stat(stat: Range, flat: 1)").contains("seperseribu petak"));
    assert!(with("Stat(stat: Speed, flat: 20)").contains("seperseribu petak"));
    assert!(with("BuildingStat(stat: Range, buildings: [Tower], flat: 2000)").contains("flat"));
    for power in ["Stat(stat: Range, flat: 1000)", "Stat(stat: Sight, flat: 1)", "BuildingStat(stat: Range, flat: 2)"] {
        let bonuses = format!("bonuses: [(effect: {power})]");
        assert!(built("ZZZ", |text| text.replace(POWER, &bonuses)).is_ok(), "{power}");
    }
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
    assert!(rejected("Gather(percent: 5)", "Rule(Teleport)").contains("nations/ZZZ.ron"), "daftarnya tertutup");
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
        .filter_map(|line| line.rsplit_once("(`"))
        .map(|(_, kit)| kit.trim_end_matches("`)"))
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
