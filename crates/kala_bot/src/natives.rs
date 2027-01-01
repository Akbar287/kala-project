//! Unit khas yang bekerja (`BGS-6`): pekerja di dalam pabrik, mata-mata, kamp, dan pembantu yang mencari
//! kerja sendiri. Bot tidak mengenal bangsanya, ia hanya membaca kemampuan unit dari data (`BOT-4`).

use crate::{Bot, gap, within};
use kala_data::{BuildingKind, Command, EntityId, TILE, UnitClass, UnitDef, When, sort_by_key};
use kala_sim::{Duty, OwnUnit, View};

/// Pasukan minimal sebelum bot memikirkan unit khas pendukung, dalam populasi.
const ESCORT: i32 = 8;
/// Mata-mata dan pengintai bersenjata terbanyak.
const AGENTS: usize = 2;
/// Pembantu yang bekerja sendiri terbanyak.
const HELPERS: usize = 4;
/// Mata-mata hanya dikirim ke bangunan sejauh ini dari tempatnya, petak.
const ERRAND: i32 = 90;
/// Jarak kamp baru dari kamp dan kota yang sudah ada, petak.
const CAMP_GAP: i32 = 16;
/// Kamp terbanyak sekaligus.
const CAMPS: usize = 3;
/// Tempat kamp dicari sejauh ini dari pasukan, petak.
const CAMP_REACH: i32 = 6;
/// Yang ikut mendirikan kamp.
const CAMP_CREW: usize = 6;

/// Bangunan yang di dalamnya unit ini berguna.
fn posts(def: &UnitDef) -> impl Iterator<Item = &BuildingKind> {
    let parts = def.traits.iter().flat_map(|boon| boon.when.parts());
    parts.filter_map(|part| if let When::Inside(kinds) = part { Some(kinds) } else { None }).flatten()
}

impl Bot {
    /// Unit khas ini bekerja atau menyusup, jadi bukan pengintai.
    pub(crate) fn has_errand(view: &View<'_>, unit: &OwnUnit) -> bool {
        let def = &view.data().units[usize::from(unit.kind)];
        def.knack.eager || def.knack.intrusion().is_some() || !def.is_hero() && posts(def).next().is_some()
    }

    /// Melatih unit khas pendukung sesuai gunanya.
    pub(crate) fn train_native(&self, view: &View<'_>) -> Option<Command> {
        let (population, room) = view.me().population();
        let army: i32 = self.soldiers().map(|unit| unit.population).sum();
        if self.threat.is_some() || population >= room || army < ESCORT {
            return None;
        }
        // Balai Kota hampir selalu punya pekerja di antreannya, jadi satu pesanan lagi boleh menyusul.
        self.survey.buildings.iter().filter(|site| site.works() && site.queue < 3).find_map(|school| {
            let wanted = |unit: &u8| {
                let def = &view.data().units[usize::from(*unit)];
                // Tim Siber milik semua bangsa.
                let special = def.nation.is_some() || def.knack.intrusion().is_some();
                if !special || def.class != UnitClass::Sup || def.is_hero() {
                    return false;
                }
                // Yang sudah di dalam bangunan tidak ikut terhitung.
                let outside = self.survey.units.iter().filter(|own| own.kind == *unit).count()
                    // Pusat Siber hanya melatih satu jenis, jadi antreannya sudah pasti jenis ini.
                    + if def.knack.remote > 0 { school.queue } else { 0 };
                let places: Vec<BuildingKind> = posts(def).copied().collect();
                let limit = if places.is_empty() {
                    if def.knack.eager { HELPERS } else { AGENTS }
                } else {
                    // Satu untuk tiap tempat yang masih kosong.
                    let sites = self.survey.buildings.iter().filter(|site| places.contains(&site.kind) && site.works());
                    sites.filter(|site| !view.is_staffed(site.id)).count()
                };
                outside < limit
            };
            let unit = view.trainable(school.kind).into_iter().find(wanted)?;
            self.can_spend(view, &view.unit_cost(unit)).then_some(Command::Train { building: school.id, unit })
        })
    }

    /// Memberi kerja pada unit khas yang menganggur.
    pub(crate) fn direct_natives(&self, view: &View<'_>) -> Option<Command> {
        let idle = self.survey.units.iter().filter(|unit| unit.duty == Duty::Idle && Self::has_errand(view, unit));
        idle.into_iter().find_map(|unit| {
            let def = &view.data().units[usize::from(unit.kind)];
            if def.knack.intrusion().is_some() {
                return self.infiltrate(view, unit);
            }
            let open = self.survey.buildings.iter().filter(|site| view.may_study(unit.id, site.id));
            let into = open.min_by_key(|site| (gap(site.center, unit.at), site.id))?.id;
            Some(Command::Board { units: vec![unit.id], into, queued: false })
        })
    }

    /// Menghentikan bangunan lawan yang paling dekat dan sudah dikenal: tempat latih dan pabrik, atau yang
    /// berjaringan bagi penyusup jarak jauh. Pusat data didahulukan karena programnya ikut mati.
    fn infiltrate(&self, view: &View<'_>, spy: &OwnUnit) -> Option<Command> {
        if !spy.ready {
            return None;
        }
        let remote = view.data().units[usize::from(spy.kind)].knack.remote > 0;
        let useful = |kind: BuildingKind| {
            let def = view.data().building(kind);
            def.is_some_and(|def| if remote { def.wired } else { !def.trains.is_empty() })
        };
        let targets = self.survey.enemy_buildings.iter().filter(|site| !site.fallen && useful(site.kind));
        let targets = targets
            .filter(|site| within(site.center, spy.at, ERRAND) && view.can_walk_to(spy.at, site.kind, site.corner));
        let target = targets
            .min_by_key(|site| {
                let minor = remote && site.kind != BuildingKind::DataCenter;
                (self.urgency(site), minor, gap(site.center, spy.at), site.id)
            })?
            .id;
        Some(Command::Sabotage { units: vec![spy.id], target, queued: false })
    }

    /// Kamp di belakang pasukan yang sedang menyerang, jauh dari kota dan kamp lain.
    pub(crate) fn pitch_camp(&self, view: &View<'_>) -> Option<Command> {
        let marching = self.soldiers().filter(|unit| self.war.marches(unit.id) && unit.duty != Duty::Fighting);
        let marching: Vec<&OwnUnit> = marching.collect();
        let builds = |unit: &OwnUnit| view.data().units[usize::from(unit.kind)].knack.raises;
        let (first, kind) = marching.iter().find_map(|unit| builds(unit).map(|kind| (**unit, kind)))?;
        let bases =
            self.survey.buildings.iter().filter(|site| site.kind == kind || site.kind == BuildingKind::TownCenter);
        let crowded = bases.clone().any(|site| within(site.center, first.at, CAMP_GAP));
        let unfinished = bases.clone().any(|site| site.kind == kind && !site.done);
        if crowded || unfinished || self.count(kind) >= CAMPS || !self.can_spend(view, &view.building_cost(kind)) {
            return None;
        }
        let half = i32::from(view.data().building(kind)?.size) / 2;
        let (cx, cy) = (first.at.0 / TILE - half, first.at.1 / TILE - half);
        let side = 2 * CAMP_REACH + 1;
        let spots = (0..side * side).map(|index| (index % side - CAMP_REACH, index / side - CAMP_REACH));
        let spots = spots.filter(|(dx, dy)| view.can_place(kind, cx + dx, cy + dy));
        let (dx, dy) = spots.min_by_key(|(dx, dy)| (dx * dx + dy * dy, *dy, *dx))?;
        let mut crew: Vec<&OwnUnit> = marching.into_iter().filter(|unit| builds(unit) == Some(kind)).collect();
        sort_by_key(&mut crew, |unit| (gap(unit.at, first.at), unit.id));
        let units: Vec<EntityId> = crew.into_iter().take(CAMP_CREW).map(|unit| unit.id).collect();
        Some(Command::Build { units, kind, x: (cx + dx) as u16, y: (cy + dy) as u16, queued: false })
    }
}
