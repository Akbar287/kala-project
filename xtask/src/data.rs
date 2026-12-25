//! `cargo xtask data`: isi permainan di `assets/data/`, teksnya di `assets/i18n/`, dan ikonnya.

use crate::assets;
use crate::shell::{self, Result};
use kala_data::{GameData, Resource};
use std::collections::BTreeMap;

const LANGUAGES: [&str; 2] = ["id", "en"];

pub fn run() -> Result {
    println!("{}", check()?);
    Ok(())
}

/// Memeriksa semuanya dan menghitung isinya. Kesalahan ditampilkan sekaligus, bukan satu per satu.
pub fn check() -> Result<String> {
    let data = assets::game_data()?;
    let icons = assets::art_pack()?.icon_names;
    let mut missing = Vec::new();
    for language in LANGUAGES {
        let file = format!("assets/i18n/{language}/names.ftl");
        let text = shell::read(&file)?;
        missing.extend(untold(&data, &names(&text)).into_iter().map(|problem| format!("{file}: {problem}")));
    }
    let wanted = keys(&data).into_iter().map(|(key, _)| key).filter(|key| !icons.contains(key));
    missing
        .extend(wanted.filter(|key| key != Resource::Energy.id()).map(|key| format!("assets/art: {key} tanpa ikon")));
    if !missing.is_empty() {
        return Err(missing.join("\n").into());
    }
    let count = |prefix: &str| keys(&data).iter().filter(|(key, _)| key.starts_with(prefix)).count();
    Ok(format!(
        "{} zaman, {} unit, {} bangunan, {} riset",
        count("age-"),
        count("unit-"),
        count("building-"),
        count("tech-")
    ))
}

/// Semua yang bisa dilihat pemain di versi ini, dan apakah perlu penjelasan.
fn keys(data: &GameData) -> Vec<(String, bool)> {
    let goods = Resource::ALL.into_iter().map(|good| (good.id().to_owned(), false));
    let ages = data.ages.iter().take(data.max_age.into()).map(|age| (format!("age-{}", age.id), false));
    let units = data.units.iter().filter(|unit| unit.offered).map(|unit| (format!("unit-{}", unit.id), true));
    let buildings = data.buildings.iter().map(|def| (format!("building-{}", def.kind.id()), true));
    let techs = data.techs.iter().filter(|tech| tech.offered).map(|tech| (format!("tech-{}", tech.id), true));
    goods.chain(ages).chain(units).chain(buildings).chain(techs).collect()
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
fn untold(data: &GameData, names: &BTreeMap<&str, bool>) -> Vec<String> {
    let keys = keys(data);
    let mut problems = Vec::new();
    for (key, explained) in &keys {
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
        assert_eq!(untold(&data, &names(&text)), Vec::<String>::new());
        let renamed = text.replace("unit-archer =", "unit-bowman =");
        assert_eq!(untold(&data, &names(&renamed)), ["unit-archer belum punya nama", "unit-bowman tidak ada di data"]);
        let bare = text.lines().filter(|line| !line.contains("Zaman") && !line.trim().starts_with(".about"));
        let bare = bare.collect::<Vec<_>>().join("\n");
        let problems = untold(&data, &names(&bare));
        assert!(problems.contains(&"age-bronze belum punya nama".to_owned()));
        assert!(problems.contains(&"unit-archer belum punya penjelasan".to_owned()));
    }
}
