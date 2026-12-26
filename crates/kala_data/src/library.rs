//! Isi satu bangsa untuk Pustaka (`UI-7`): apa saja item khasnya, kapan dipakai, dan sumber sejarahnya.
//! Ceritanya ada di berkas teks.

use crate::{GameData, NationDef, Status};
use serde::Serialize;
#[cfg(feature = "tooling")]
use ts_rs::TS;

/// Satu item khas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct LibraryItem {
    /// Kunci teks, sekaligus nama gambarnya.
    pub id: String,
    /// Kunci teks kelompoknya.
    pub group: &'static str,
    /// Kunci teks jenisnya: kelas unit, peran tokoh, atau bangunan yang digantikan.
    pub kind: String,
    /// Menggantikan bangunan umum di `kind`.
    pub replaces: bool,
    /// Zaman pertama dan terakhir pemakainya.
    pub ages: (u8, u8),
    /// Rekaan untuk zaman 10.
    pub fiction: bool,
    /// Isinya belum disetujui (`BGS-3`).
    pub draft: bool,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct NationPage {
    pub code: String,
    /// Kunci teks wilayah dan gaya mainnya.
    pub region: &'static str,
    pub styles: Vec<&'static str>,
    pub items: Vec<LibraryItem>,
}

impl NationDef {
    #[must_use]
    pub fn page(&self, data: &GameData) -> NationPage {
        let item = |id: &str, group, kind: String, ages, status, sources: &[String]| LibraryItem {
            id: id.into(),
            group,
            kind,
            replaces: false,
            ages,
            fiction: false,
            draft: status != Status::Final,
            sources: sources.to_vec(),
        };
        let last = GameData::AGES;
        let units = self.units.iter().map(|unit| LibraryItem {
            fiction: unit.fiction,
            ..item(&unit.id, "library-units", unit.class.id().into(), unit.ages, unit.status, &unit.sources)
        });
        let heroes = self.heroes.iter().map(|hero| {
            item(&hero.id, "library-heroes", hero.role.id().into(), (hero.age, last), hero.status, &hero.sources)
        });
        let it = &self.landmark;
        let landmark =
            item(&it.id, "library-landmark", "building-landmark".into(), (it.age, last), it.status, &it.sources);
        let buildings = self.buildings.iter().map(|it| {
            let general = data.building(it.replaces);
            let opens = general.map_or(1, |def| def.age).max(it.ages.0);
            let name = general.map_or(it.replaces.id(), |def| def.name_at(opens));
            let ages = (opens, it.ages.1);
            let entry = item(&it.id, "library-buildings", format!("building-{name}"), ages, it.status, &it.sources);
            LibraryItem { replaces: true, ..entry }
        });
        let goods = self.goods.iter().map(|good| {
            item(&good.id, "library-goods", good.category.id().into(), (good.age, last), good.status, &good.sources)
        });
        let kit = data.kits.iter().find(|kit| kit.id == self.kit);
        NationPage {
            code: self.code.to_string(),
            region: kit.map_or("", |kit| kit.region.id()),
            styles: self.styles.iter().map(|style| style.id()).collect(),
            items: units.chain(heroes).chain([landmark]).chain(buildings).chain(goods).collect(),
        }
    }
}
