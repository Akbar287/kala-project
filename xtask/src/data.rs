//! `cargo xtask data`: isi permainan di `assets/data/`, teksnya di `assets/i18n/`, dan ikonnya.

use crate::assets;
use crate::shell::{self, Result};
use kala_data::{
    BuildingDef, GameData, HeirloomKind, Level, NationDef, Region, Resource, Role, Style, UnitClass, building_model,
};
use kala_sim::Ending;
use std::collections::BTreeMap;

const LANGUAGES: [&str; 2] = ["id", "en"];

pub fn run() -> Result {
    println!("{}", check()?);
    Ok(())
}

/// Memeriksa semuanya dan menghitung isinya. Kesalahan ditampilkan sekaligus, bukan satu per satu.
pub fn check() -> Result<String> {
    let data = assets::game_data()?;
    assets::online_rules(&data)?;
    let art = assets::art_pack()?;
    // Bangunan punya satu ikon per gaya, dan nama barunya memakai ikon yang sama (`ZMN-3`).
    let drawn = |key: &str| {
        let kind = data.buildings.iter().find(|def| (1..=data.max_age).any(|age| key == building_key(def, age)));
        let styles = |kind| (0..art.styles.len()).any(|style| art.icon_names.contains(&building_model(kind, style)));
        kind.map_or_else(|| art.icon_names.iter().any(|name| name == key), |def| styles(def.kind))
    };
    let mut missing = Vec::new();
    for language in LANGUAGES {
        let file = format!("assets/i18n/{language}/names.ftl");
        let text = shell::read(&file)?;
        missing.extend(untold(&keys(&data), &names(&text)).into_iter().map(|problem| format!("{file}: {problem}")));
        // Petunjuk tambahan berbeda untuk mouse dan layar sentuh (`UI-3`).
        for step in lesson_steps(&data) {
            let written = details(&text, &step);
            let lacking = [".hint", ".touch"].into_iter().filter(|name| !written.contains(name));
            missing.extend(lacking.map(|name| format!("{file}: {step} belum punya {name}")));
        }
        missing.extend(nation_texts(&data, language)?);
    }
    // Kit, wilayah, gaya main, peran, cara berakhir, tingkat bot, dan pelajaran hanya berupa kata.
    let shown = |key: &String| {
        let words = ["kit-", "region-", "style-", "role-", "heirloom-", "class-", "ending-", "level-", "lesson-"];
        !words.iter().any(|word| key.starts_with(word))
    };
    let wanted = keys(&data).into_iter().map(|(key, _)| key).filter(|key| shown(key) && !drawn(key));
    missing.extend(wanted.map(|key| format!("assets/art: {key} tanpa ikon")));
    if !missing.is_empty() {
        return Err(missing.join("\n").into());
    }
    let count = |prefix: &str| keys(&data).iter().filter(|(key, _)| key.starts_with(prefix)).count();
    Ok(format!(
        "{} zaman, {} unit, {} bangunan, {} riset, {} bangsa",
        count("age-"),
        count("unit-"),
        data.buildings.len(),
        count("tech-"),
        data.nations.len()
    ))
}

fn building_key(def: &BuildingDef, age: u8) -> String {
    format!("building-{}", def.name_at(age))
}

/// Teks semua bangsa dalam satu bahasa: nama dan ringkasannya di `nations.ftl`, isinya di
/// `nations/<KODE>.ftl` (`DATA-3`).
fn nation_texts(data: &GameData, language: &str) -> Result<Vec<String>> {
    let folder = format!("assets/i18n/{language}");
    let menu = shell::read(&format!("{folder}/nations.ftl"))?;
    let listed: Vec<_> = data.nations.iter().map(|nation| (format!("nation-{}", nation.code), true)).collect();
    let mut problems: Vec<String> =
        untold(&listed, &names(&menu)).into_iter().map(|problem| format!("{folder}/nations.ftl: {problem}")).collect();
    let mut texts = Vec::new();
    for nation in &data.nations {
        let file = format!("{folder}/nations/{}.ftl", nation.code);
        let Ok(text) = shell::read(&file) else {
            problems.push(format!("{file} belum ada"));
            continue;
        };
        let wanted = nation_keys(nation);
        problems.extend(untold(&wanted, &names(&text)).into_iter().map(|problem| format!("{file}: {problem}")));
        for item in nation.items() {
            let told = details(&text, item.id);
            // Nama orang tidak selalu punya arti yang diketahui.
            let person = nation.heroes.iter().any(|hero| hero.id == item.id);
            let lacking = [".native", ".meaning", ".say", ".story"].into_iter();
            let lacking = lacking.filter(|part| !told.contains(part) && !(person && *part == ".meaning"));
            problems.extend(lacking.map(|part| format!("{file}: {} belum punya {part} (UI-7)", item.id)));
            if item.sources.len() < 2 {
                problems.push(format!("{}: {} belum punya dua sumber", nation.code, item.id));
            }
        }
        texts.push(text);
    }
    problems
        .extend(doubled(&texts).into_iter().map(|name| format!("{folder}: nama {name:?} dipakai dua item (BGS-4)")));
    Ok(problems)
}

/// Semua item satu bangsa, ditambah garis sejarahnya untuk tingkat A dan B (`BGS-18`).
fn nation_keys(nation: &NationDef) -> Vec<(String, bool)> {
    let items = nation.items().map(|item| (item.id.to_owned(), true));
    let ages = if nation.level == Level::C { 0 } else { GameData::AGES };
    let extras = (nation.level != Level::C).then(|| (format!("extras-{}", nation.code), false));
    let shared = nation.shared_heritage.is_some().then(|| (format!("heritage-{}", nation.code), false));
    let program = nation.program.as_ref().map(|program| (program.id.clone(), true));
    items
        .chain(program)
        .chain(extras)
        .chain(shared)
        .chain((1..=ages).map(|age| (format!("history-{}-{age}", nation.code), false)))
        .collect()
}

/// Bagian yang tertulis di bawah satu kunci, misalnya `.say`.
fn details<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    let lines = text.lines().skip_while(|line| line.split_once(" =").is_none_or(|(name, _)| name != key)).skip(1);
    let parts = lines.take_while(|line| line.starts_with(' ')).filter_map(|line| line.trim().split_once(" ="));
    parts.map(|(part, _)| part).collect()
}

/// Nama item yang muncul lebih dari sekali, tanpa membedakan huruf besar.
fn doubled(texts: &[String]) -> Vec<String> {
    let mut seen = BTreeMap::<String, u32>::new();
    for line in texts.iter().flat_map(|text| text.lines()) {
        let named =
            line.split_once(" =").filter(|(key, _)| !key.starts_with([' ', '#']) && !key.starts_with("history-"));
        if let Some((_, name)) = named {
            *seen.entry(name.trim().to_lowercase()).or_default() += 1;
        }
    }
    seen.into_iter().filter(|(_, count)| *count > 1).map(|(name, _)| name).collect()
}

/// Semua yang bisa dilihat pemain di versi ini, dan apakah perlu penjelasan.
fn keys(data: &GameData) -> Vec<(String, bool)> {
    let goods = Resource::ALL.into_iter().map(|good| (good.id().to_owned(), false));
    let ages = data.ages.iter().take(data.max_age.into()).map(|age| (format!("age-{}", age.id), false));
    let units = data.units.iter().filter(|unit| data.appears(unit)).map(|unit| (format!("unit-{}", unit.id), true));
    let renamed = data.buildings.iter().filter(|def| def.renamed.is_some());
    let renamed = renamed.map(|def| (building_key(def, data.max_age), true));
    let buildings = data.buildings.iter().map(|def| (building_key(def, def.age), true)).chain(renamed);
    // Ladang di air dangkal punya nama sendiri (`AtollCity`).
    let buildings = buildings.chain([("building-pond".to_owned(), true)]);
    let techs = data.techs.iter().filter(|tech| tech.offered).map(|tech| (format!("tech-{}", tech.id), true));
    let rare = data.goods.iter().map(|good| (format!("good-{}", good.id), true));
    let kits = data.kits.iter().map(|kit| (format!("kit-{}", kit.id), false));
    let filters = Region::ALL.map(Region::id).into_iter().chain(Style::ALL.map(Style::id));
    let filters = filters.chain(UnitClass::ALL.map(UnitClass::id));
    let filters = filters.map(|key| (key.to_owned(), false));
    let abilities = data.rules.heroes.roles.iter().map(|role| role.ability.id()).chain([
        "ability-sabotage",
        "ability-spy",
        "ability-breach",
    ]);
    let powers = Role::ALL.map(Role::id).into_iter().chain(abilities).chain(HeirloomKind::ALL.map(HeirloomKind::id));
    let powers = powers.map(|key| (key.to_owned(), true));
    let programs = data.ai.programs.iter().map(|program| (format!("program-{}", program.id), true));
    let levels = data.ai.autonomy.iter().map(|level| (format!("autonomy-{}", level.id), true));
    // Tombol panel Zaman AI yang bukan nama barang.
    let orders = ["action-strike", "action-launch", "action-project"].map(|key| (key.to_owned(), true));
    let endings = Ending::ALL.map(|ending| (ending.id().to_owned(), false));
    let programs = programs
        .chain(orders)
        .chain(endings)
        .chain(levels)
        .chain(data.ai.incidents.iter().map(|it| (it.id().to_owned(), true)));
    let rivals = data.bots.iter().filter(|level| !level.hidden);
    let rivals = rivals.map(|level| (format!("level-{}", level.id), true));
    let lessons = data.lessons.iter().map(|lesson| format!("lesson-{}", lesson.id));
    let lessons = lessons.chain(lesson_steps(data)).map(|key| (key, true));
    let content = goods.chain(ages).chain(units).chain(buildings).chain(techs).chain(rare);
    content.chain(kits).chain(filters).chain(powers).chain(programs).chain(rivals).chain(lessons).collect()
}

/// Kunci semua langkah pelajaran (§8.2).
fn lesson_steps(data: &GameData) -> Vec<String> {
    let lessons = data.lessons.iter();
    lessons.flat_map(|lesson| lesson.steps.iter().map(|step| format!("lesson-{}-{}", lesson.id, step.id))).collect()
}

/// Nama di berkas Fluent, dan apakah punya `.about`.
fn names(text: &str) -> BTreeMap<&str, bool> {
    let mut found = BTreeMap::new();
    let mut last = "";
    for line in text.lines() {
        if let Some(about) = line.trim_start().strip_prefix(".about =") {
            found.insert(last, !about.trim().is_empty());
        } else if let Some((key, value)) = line.split_once(" =").filter(|_| !line.starts_with(['#', ' '])) {
            last = key;
            if !value.trim().is_empty() {
                found.insert(key, false);
            }
        }
    }
    found
}

/// Yang belum punya nama atau penjelasan, dan nama untuk sesuatu yang tidak ada di data.
fn untold(keys: &[(String, bool)], names: &BTreeMap<&str, bool>) -> Vec<String> {
    let mut problems = Vec::new();
    for (key, explained) in keys {
        match names.get(key.as_str()) {
            None => problems.push(format!("{key} belum punya nama")),
            Some(false) if *explained => problems.push(format!("{key} belum punya penjelasan")),
            Some(_) => {}
        }
    }
    let known = |name: &str| keys.iter().any(|(key, _)| key == name);
    problems.extend(names.keys().filter(|name| !known(name)).map(|name| format!("{name} tidak ada di data")));
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_2_missing_names_and_explanations_are_reported() {
        let data = GameData::shipped();
        let text = shell::read("assets/i18n/id/names.ftl").unwrap();
        assert_eq!(untold(&keys(&data), &names(&text)), Vec::<String>::new());
        let renamed = text.replace("unit-archer =", "unit-bowman =");
        assert_eq!(
            untold(&keys(&data), &names(&renamed)),
            ["unit-archer belum punya nama", "unit-bowman tidak ada di data"]
        );
        let bare = text.lines().filter(|line| !line.contains("Zaman") && !line.trim().starts_with(".about"));
        let bare = bare.collect::<Vec<_>>().join("\n");
        let problems = untold(&keys(&data), &names(&bare));
        assert!(problems.contains(&"age-bronze belum punya nama".to_owned()));
        assert!(problems.contains(&"unit-archer belum punya penjelasan".to_owned()));
    }

    #[test]
    fn data_3_doubled_names_and_missing_details_are_found() {
        let first = "zzz_guard = Pengawal\n    .about = Isi.\n    .native = X\nhistory-ZZZ-1 = Awal\n".to_owned();
        let second = "yyy_guard = pengawal\nhistory-YYY-1 = Awal\n".to_owned();
        assert_eq!(details(&first, "zzz_guard"), [".about", ".native"]);
        assert_eq!(doubled(&[first, second]), ["pengawal"], "garis sejarah boleh sama");
    }
}
