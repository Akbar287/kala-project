//! Gaya main bot dari data bangsa (`BOT-4`): satu rencana per [`Style`] di `styles.ron`.

use super::{BotLevel, BuildingKind, Cost, DataError, Style, UnitClass, in_range, invalid};
use crate::{Focus, Policy};
use serde::{Deserialize, Serialize};

const fn whole() -> i32 {
    100
}

/// Yang diubah satu gaya main dari satu tingkat bot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotStyle {
    pub style: Style,
    /// Persen terhadap bagian kelas ini di [`BotLevel::army`].
    #[serde(default)]
    pub army: Vec<(UnitClass, i32)>,
    /// Tambahan bagian pekerja tiap sumber daya, dalam persen.
    #[serde(default)]
    pub gather: Cost,
    /// Didahulukan dari [`BotLevel::buildings`], sejauh jadwal tingkatnya mengizinkan.
    #[serde(default)]
    pub buildings: Vec<(BuildingKind, i32, u8)>,
    /// Spesialisasi yang didahulukan.
    #[serde(default)]
    pub focus: Vec<Focus>,
    /// Pengganti kebijakan tingkatnya, kalau diisi.
    #[serde(default)]
    pub policies: Vec<(u8, Policy)>,
    /// Persen terhadap armada perang tingkatnya.
    #[serde(default = "whole")]
    pub fleet: i32,
    #[serde(default)]
    pub fishers: i32,
    /// Tambahan karavan dan kapal dagang.
    #[serde(default)]
    pub carriers: i32,
}

impl BotStyle {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = format!("styles.ron {:?}", self.style);
        if let Some((class, _)) = self.army.iter().find(|(class, _)| !class.has_line()) {
            return invalid(item, format!("army berisi {class:?}, yang bukan kelas tempur"));
        }
        self.army.iter().try_for_each(|(_, percent)| in_range(&item, "army", *percent, 10, 1000))?;
        self.gather.amounts().into_iter().try_for_each(|percent| in_range(&item, "gather", percent, 0, 200))?;
        in_range(&item, "fleet", self.fleet, 0, 400)?;
        in_range(&item, "fishers", self.fishers, 0, 10)?;
        in_range(&item, "carriers", self.carriers, 0, 10)
    }
}

impl BotLevel {
    /// Tingkat ini dengan gaya main satu bangsa. Tanpa gaya hasilnya tingkat itu sendiri.
    #[must_use]
    pub fn styled(&self, plans: &[BotStyle], styles: &[Style]) -> Self {
        let mut level = self.clone();
        // Yang disebut lebih dulu di data bangsa didahulukan, jadi ia diterapkan terakhir.
        for plan in styles.iter().rev().filter_map(|style| plans.iter().find(|plan| plan.style == *style)) {
            for (class, share) in &mut level.army {
                let percent = plan.army.iter().find(|(own, _)| own == class).map_or(100, |(_, percent)| *percent);
                *share = (*share * percent / 100).max(1);
            }
            if plan.gather != Cost::default() {
                let more = plan.gather.amounts();
                for shares in &mut level.gather {
                    let old = shares.amounts();
                    // Hanya perbandingannya yang dipakai, jadi semuanya dikali seratus.
                    *shares = Cost::from_amounts(std::array::from_fn(|slot| old[slot] * (100 + more[slot])));
                }
            }
            // Hanya bangunan yang memang dipakai tingkat ini, dan paling cepat tiga perempat dari jadwalnya.
            // Tingkat yang menunda militernya demi ekonomi tidak dibuat gegabah oleh gayanya.
            let ahead = plan.buildings.iter().filter_map(|(kind, hands, count)| {
                let own = self.buildings.iter().find(|(own, ..)| own == kind)?.1;
                Some((*kind, (*hands).max(own * 3 / 4), *count))
            });
            level.buildings = ahead.chain(level.buildings.iter().copied()).collect();
            let rest = level.focus.iter().filter(|focus| !plan.focus.contains(focus));
            level.focus = plan.focus.iter().chain(rest).copied().collect();
            if !plan.policies.is_empty() {
                level.policies.clone_from(&plan.policies);
            }
            level.sea.fleet.iter_mut().for_each(|fleet| *fleet = *fleet * plan.fleet / 100);
            let grow = |numbers: &mut Vec<i32>, more: i32| {
                numbers.iter_mut().filter(|count| **count > 0).for_each(|count| *count += more);
            };
            grow(&mut level.sea.fishers, plan.fishers);
            grow(&mut level.trade.carriers, plan.carriers);
        }
        level
    }
}
