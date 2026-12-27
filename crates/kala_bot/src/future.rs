//! Zaman AI untuk bot (§6): pusat data, Energinya, dan program yang dinyalakan. Bot tidak mengenal nama
//! program, ia hanya membaca efek dan kemampuannya dari data.

use crate::Bot;
use kala_data::{BuildingKind, Command, Effect, ProgramDef, Resource, Skill, What};
use kala_sim::View;

/// Pekerja minimal sebelum bangunan digital didirikan. Harganya setara satu regu pasukan.
const HANDS: i32 = 46;
/// Pusat data sebanyak ini cukup untuk tiga program.
const CENTERS: usize = 4;
/// Pusat data baru didirikan kalau Energi yang ada cukup untuk semuanya selama sekian menit.
const FUEL_MINUTES: i32 = 6;

impl Bot {
    /// Bangunan digital berikutnya, dari yang paling berguna (`ZAI-1`).
    pub(crate) fn next_digital(&self, view: &View<'_>) -> Option<BuildingKind> {
        let rules = &view.data().ai;
        let me = view.me();
        let first = rules.centers.compute.first().map_or(u8::MAX, |(age, _)| *age);
        if me.age() < first || me.workers() < HANDS || self.threat.is_some() {
            return None;
        }
        let centers = self.count(BuildingKind::DataCenter);
        let slot = Resource::Energy as usize;
        let needed = rules.centers.energy * (centers as i32 + 1) * FUEL_MINUTES;
        let fuelled = me.stock()[slot] + me.income()[slot] * FUEL_MINUTES / 2 >= needed;
        // Sebelum program terbuka cukup satu, supaya Zaman AI tidak dimulai dari nol.
        let wanted = if me.age() < rules.age { 1 } else { CENTERS };
        let center = (centers < wanted && fuelled).then_some(BuildingKind::DataCenter);
        let factory = (me.age() >= rules.age && self.count(BuildingKind::RobotFactory) == 0)
            .then_some(BuildingKind::RobotFactory);
        center.into_iter().chain(factory).find(|kind| view.has_room_for(*kind) && self.is_open(view, *kind))
    }

    /// Menyalakan program yang paling berguna yang masih muat (`ZAI-2`).
    pub(crate) fn tune_programs(&self, view: &View<'_>) -> Option<Command> {
        let idle = view.programs().filter(|(_, def, on)| !on && view.may_run(def));
        let best = idle.map(|(index, def, _)| (self.worth(view, def), std::cmp::Reverse(index))).max()?;
        let (worth, std::cmp::Reverse(program)) = best;
        (worth > 0).then_some(Command::Program { program, on: true })
    }

    /// Seberapa berguna satu program sekarang.
    fn worth(&self, view: &View<'_>, def: &ProgramDef) -> i32 {
        let effects = def.effects.iter().map(|effect| match effect {
            Effect::Gather { percent, building: None, .. } => *percent * 4 * def.grows.max(1),
            Effect::Gather { percent, .. } => *percent * 2,
            Effect::Time { of: What::Research, percent } if self.has_studies(view) => -percent * 2,
            Effect::Time { of: What::Training | What::Buildings(_), percent } => -percent * def.grows.max(1),
            Effect::CyberResist { percent } => *percent / 2,
            _ => 0,
        });
        let swarms = self.survey.units.iter().filter(|unit| view.data().units[usize::from(unit.kind)].is_swarm());
        let skill = match def.skill {
            Some(Skill::Byproduct { percent, .. }) => percent * 3,
            Some(Skill::Library { percent }) if self.has_studies(view) => percent * 2,
            Some(Skill::Workshop { .. }) if self.has_studies(view) => 45,
            Some(Skill::Backup { .. }) if self.count(BuildingKind::DataCenter) >= 3 => 25,
            Some(Skill::Swarms { more }) if swarms.count() >= 6 => more * 10,
            // Pandangan jauh hanya sedikit membantu bot, yang sudah punya ingatannya sendiri.
            Some(Skill::Foresight { .. }) => 1,
            _ => 0,
        };
        effects.sum::<i32>() + skill
    }

    /// Masih ada riset yang bisa dikerjakan.
    fn has_studies(&self, view: &View<'_>) -> bool {
        view.research_left().is_some() || !view.researchable(BuildingKind::University).is_empty()
    }
}
