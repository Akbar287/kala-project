//! Senjata strategis (`TMP-8`): bot menghindar dari lingkarannya, dan membalas kalau tingkatnya memang
//! membalas. Yang boleh menembak lebih dulu hanya tingkat dengan `Preempt`, dan sasarannya hanya lawan
//! yang sedang menghitung mundur menuju kemenangan.

use crate::{Bot, within};
use kala_data::{BotSkill, BuildingKind, Command, EntityId, Pact, TILE};
use kala_sim::{EnemyBuilding, View};
use serde::{Deserialize, Serialize};

/// Pasukan berhenti sejauh ini di luar lingkarannya, petak.
const CLEARANCE: i32 = 3;
/// Bangunan sendiri sejauh ini dari tepi lingkarannya dianggap ikut diserang.
const NEAR: i32 = 2;

/// Ingatan bot tentang senjata yang ditujukan kepadanya.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Feud {
    /// Pemain yang belum dibalas.
    debtor: Option<u8>,
    /// Senjata yang jatuh sampai tick ini sudah dihitung.
    counted: u32,
    /// Senjata yang sedang dihindari, dan sisi mana saja yang pasukannya sudah disuruh pergi.
    dodging: u32,
    fled: u8,
}

impl Bot {
    /// Mencatat siapa yang menembak ke arah bangunan sendiri.
    pub(crate) fn watch_warheads(&mut self, view: &View<'_>) {
        let reach = view.data().ai.weapon.tiles + NEAR;
        for warhead in view.warheads() {
            let hits = || self.survey.buildings.iter().any(|site| within(site.center, warhead.at, reach));
            if warhead.lands > self.feud.counted && warhead.by != view.player() && hits() {
                (self.feud.debtor, self.feud.counted) = (Some(warhead.by), warhead.lands);
            }
        }
        // Dendam dilupakan kalau lawannya sudah kalah, atau kalau balasannya akan mengakhiri laga.
        if self.feud.debtor.is_some_and(|debtor| view.is_beaten(debtor) || !view.dares_launch()) {
            self.feud.debtor = None;
        }
    }

    /// Yang pantas ditembak: penyerang yang belum dibalas, lalu lawan yang hampir menang.
    fn quarry(&self, view: &View<'_>) -> Option<u8> {
        let prey = self.prey.map(|prey| prey.player);
        let prey = prey.filter(|_| self.level.can(BotSkill::Preempt) && view.dares_launch());
        self.feud.debtor.filter(|_| self.level.retaliates).or(prey)
    }

    /// Bot sedang menabung untuk menembak. Hanya kalau ia bisa meluncurkan dan masih berperang, karena
    /// tabungan yang tidak terpakai melumpuhkan ekonominya sendiri.
    pub(crate) fn saves_for_weapon(&self, view: &View<'_>) -> bool {
        self.quarry(view).is_some_and(|quarry| view.pact_with(quarry) == Pact::War) && view.has_launcher()
    }

    /// Pasukan keluar dari lingkaran yang akan terkena, ke sisi yang paling dekat bagi masing-masing.
    pub(crate) fn dodge(&mut self, view: &View<'_>) -> Option<Command> {
        let radius = view.data().ai.weapon.tiles;
        let warhead = view.warheads().iter().filter(|it| it.lands > view.tick()).min_by_key(|it| it.lands)?;
        if self.feud.dodging != warhead.lands {
            (self.feud.dodging, self.feud.fled) = (warhead.lands, 0);
        }
        let mut sides: [Vec<EntityId>; 4] = Default::default();
        for unit in self.soldiers().filter(|unit| within(unit.at, warhead.at, radius + 1)) {
            let (dx, dy) = (unit.at.0 - warhead.at.0, unit.at.1 - warhead.at.1);
            let side = if dx.abs() >= dy.abs() { usize::from(dx < 0) } else { 2 + usize::from(dy < 0) };
            sides[side].push(unit.id);
        }
        let waiting = (0..sides.len()).filter(|side| self.feud.fled & (1 << side) == 0 && !sides[*side].is_empty());
        let side = waiting.max_by_key(|side| (sides[*side].len(), std::cmp::Reverse(*side)))?;
        self.feud.fled |= 1 << side;
        let away = (radius + CLEARANCE) * TILE;
        let (dx, dy) = [(away, 0), (-away, 0), (0, away), (0, -away)][side];
        let edge = view.map_size() * TILE - 1;
        let (x, y) = ((warhead.at.0 + dx).clamp(0, edge), (warhead.at.1 + dy).clamp(0, edge));
        Some(Command::Move { units: std::mem::take(&mut sides[side]), x, y, attack: false, queued: false })
    }

    /// Satu tembakan ke tempat lawan yang paling padat bangunannya, atau ke proyeknya yang hampir selesai.
    pub(crate) fn launch(&mut self, view: &View<'_>) -> Option<Command> {
        let quarry = self.quarry(view).filter(|_| view.may_launch())?;
        let rules = &view.data().ai.weapon;
        let stock = view.me().stock();
        if stock.into_iter().zip(rules.cost.amounts()).any(|(have, need)| have < need) {
            return None;
        }
        let worth = |site: &EnemyBuilding| match site.kind {
            // Tempat proyek yang harus dihentikan lebih berharga dari seluruh kotanya.
            _ if self.urgency(site) == 0 => 100,
            BuildingKind::TownCenter | BuildingKind::DataCenter => 3,
            BuildingKind::Wall => 0,
            _ => 1,
        };
        let sites = || self.survey.enemy_buildings.iter().filter(|site| site.owner == quarry && !site.fallen);
        let harm = |at| {
            let hit = sites().filter(|site| within(site.center, at, rules.tiles));
            hit.map(worth).sum::<i32>()
        };
        let best = sites().filter(|site| view.may_aim(site.center)).map(|site| (harm(site.center), site.center)).max();
        let (harm, (x, y)) = best?;
        if harm == 0 {
            return None;
        }
        self.feud.debtor = None;
        Some(Command::Launch { x, y })
    }
}
