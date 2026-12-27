//! Tiga cara menang yang bisa dilihat mendekat oleh semua pemain (§8.3): Wilayah (`PETA-6`), Kejayaan
//! (`PETA-7`), dan Superinteligensi Selaras (`PETA-8`, `ZAI-8`).

use crate::hash::Hasher;
use crate::heroes::Zone;
use crate::trust::{FULL_TRUST, TRUST_UNIT};
use crate::world::{Ending, Event, World};
use kala_data::{BuildingKind, EntityId, Forecast, TICKS_PER_SECOND};
use serde::{Deserialize, Serialize};

/// Tempat proyek terlihat oleh semua pemain selama sekian detik setelah diumumkan, sejauh sekian petak.
const REVEAL_SECONDS: u32 = 15;
const REVEAL_TILES: i32 = 5;

/// Proyek Superinteligensi Selaras yang sedang berjalan (`ZAI-8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub by: u8,
    pub site: EntityId,
    /// Detik yang sudah dikerjakan.
    pub work: i32,
    /// Komputasinya kurang, jadi hitungannya berhenti.
    pub paused: bool,
}

/// Perlombaan menuju kemenangan satu laga.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Races {
    /// Tick saat tiap pemain mulai memenuhi syarat Wilayah dan Kejayaan tanpa terputus, atau 0.
    pub since: Vec<[u32; 2]>,
    pub projects: Vec<Project>,
}

impl Races {
    /// Laga yang belum pernah mendekati kemenangan ini tidak mengubah hash.
    pub fn hash_into(&self, hasher: &mut Hasher) {
        for (player, since) in self.since.iter().enumerate().filter(|(_, since)| **since != [0, 0]) {
            hasher.word(player as u32 + 1);
            since.iter().for_each(|tick| hasher.word(*tick));
        }
        for project in &self.projects {
            hasher.word(u32::from(project.by) | u32::from(project.paused) << 8);
            hasher.word(project.site.0);
            hasher.word(project.work.cast_unsigned());
        }
    }
}

impl World {
    /// Wilayah pemain ini, dalam persen daratan yang bisa dipijak (`PETA-6`).
    #[must_use]
    pub fn land_share(&self, player: u8) -> i32 {
        let (own, all) = self.land_of(player);
        (own * 100).checked_div(all).unwrap_or(0) as i32
    }

    /// Kejayaan yang dibutuhkan di peta seukuran ini (`PETA-7`).
    #[must_use]
    pub fn glory_goal(&self) -> i32 {
        let sizes = &self.tables.data.map_sizes;
        let fits = sizes.iter().filter(|size| size.size >= self.map.size()).min_by_key(|size| size.size);
        fits.or(sizes.last()).map_or(i32::MAX, |size| size.glory)
    }

    /// Poin Kejayaan pemain ini sekarang (`PETA-7`).
    #[must_use]
    pub fn glory(&self, player: u8) -> i32 {
        let rules = &self.tables.data.rules.glory;
        let landmarks = self.buildings.rows().filter(|row| self.buildings.kind[*row] == BuildingKind::Landmark);
        let landmarks = landmarks.map(|row| {
            let founder = self.buildings.founder[row];
            if founder == player && self.is_awake(row) {
                rules.landmark
            } else if founder != player && self.buildings.done[row] && self.landmark_holder(row) == Some(player) {
                rules.seized
            } else {
                0
            }
        });
        let towns = self.cities(player).filter(|row| self.buildings.joined[*row] == player);
        let goods = self.players[usize::from(player)].goods.count_ones();
        landmarks.sum::<i32>() + towns.count() as i32 * rules.joined + goods.cast_signed() * rules.good
    }

    /// Semua yang menuju kemenangan, sekali per detik.
    pub(crate) fn run_races(&mut self) {
        if !self.contest || self.is_over() || self.is_doomed() {
            return;
        }
        if self.lesson.is_some() {
            return self.run_projects();
        }
        self.races.since.resize(self.player_count().into(), [0; 2]);
        let rules = &self.tables.data.rules;
        let (land, land_minutes, glory_minutes) = (rules.land.percent, rules.land.minutes, rules.glory.minutes);
        let goal = self.glory_goal();
        for player in 0..self.player_count() {
            let standing = !self.players[usize::from(player)].defeated;
            let (own, all) = self.land_of(player);
            let meets = [own * 100 >= all * u64::from(land.unsigned_abs()) && all > 0, self.glory(player) >= goal];
            for (way, (meets, minutes)) in meets.into_iter().zip([land_minutes, glory_minutes]).enumerate() {
                let ending = [Ending::Land, Ending::Glory][way];
                let since = &mut self.races.since[usize::from(player)][way];
                let running = *since > 0;
                if (meets && standing) != running {
                    *since = if running { 0 } else { self.tick };
                    self.events.push(Event::Race { player, way: ending, on: !running });
                } else if running && self.tick >= *since + Self::race_ticks(minutes) {
                    self.finish(Some(player), ending);
                    return;
                }
            }
        }
        self.run_projects();
    }

    const fn race_ticks(minutes: i32) -> u32 {
        minutes.cast_unsigned() * 60 * TICKS_PER_SECOND
    }

    /// Hitung mundur Wilayah dan Kejayaan yang sedang berjalan: pemain, caranya, dan sisa detiknya.
    pub(crate) fn races(&self) -> impl Iterator<Item = (u8, Ending, i32)> + '_ {
        let rules = &self.tables.data.rules;
        let minutes = [rules.land.minutes, rules.glory.minutes];
        let running = self.races.since.iter().enumerate().flat_map(move |(player, since)| {
            let ways = since.iter().zip(minutes).zip([Ending::Land, Ending::Glory]);
            ways.map(move |((since, minutes), way)| (player as u8, way, *since, minutes))
        });
        running.filter(|(_, _, since, _)| *since > 0 && !self.is_over()).map(|(player, way, since, minutes)| {
            let left = (since + Self::race_ticks(minutes)).saturating_sub(self.tick);
            (player, way, left.div_ceil(TICKS_PER_SECOND).cast_signed())
        })
    }

    // Superinteligensi Selaras.

    /// Semua proyek yang sedang berjalan.
    #[must_use]
    pub fn projects(&self) -> &[Project] {
        &self.races.projects
    }

    pub(crate) fn project_of(&self, player: u8) -> Option<&Project> {
        self.races.projects.iter().find(|project| project.by == player)
    }

    /// Lama proyeknya, detik.
    pub(crate) const fn project_seconds(&self) -> i32 {
        self.tables.data.ai.project.minutes * 60
    }

    /// Komputasi yang disita proyek pemain ini.
    pub(crate) fn project_use(&self, player: u8) -> i32 {
        self.project_of(player).map_or(0, |_| self.tables.data.ai.project.compute)
    }

    /// Pusat data ini milik pemain itu dan bisa menjadi tempat proyek yang baru.
    pub(crate) fn hosts_project(&self, player: u8, row: usize) -> bool {
        self.has_ai(player)
            && self.project_of(player).is_none()
            && self.buildings.kind[row] == BuildingKind::DataCenter
            && self.buildings.owner[row] == player
            && self.buildings.done[row]
    }

    /// Komputasinya cukup untuk proyek. Yang dipakai program ikut dihitung, karena proyek menyitanya.
    pub(crate) fn has_project_compute(&self, player: u8) -> bool {
        let compute = self.players[usize::from(player)].future.compute;
        compute - self.institutes(player, compute).0 >= self.tables.data.ai.project.compute
    }

    /// Mengapa proyeknya belum bisa dimulai. Harganya tidak diperiksa.
    pub(crate) fn project_refusal(&self, player: u8) -> Option<&'static str> {
        let rules = &self.tables.data.ai.project;
        if self.players[usize::from(player)].future.trust < rules.trust * TRUST_UNIT {
            Some("reason-project-trust")
        } else if !self.has_project_compute(player) {
            Some("reason-project-compute")
        } else {
            None
        }
    }

    /// Hasil proyek kalau tidak ada yang berubah sampai selesai: kepercayaan akhirnya, atau kapan ia gagal.
    pub(crate) fn project_forecast(&self, player: u8) -> Forecast {
        let rules = &self.tables.data.ai.project;
        let project = self.project_of(player);
        // Yang belum dimulai belum mengurangi kepercayaan.
        let rate = self.trust_rate(player) - if project.is_some() { 0 } else { rules.drain };
        let left = self.project_seconds() - project.map_or(0, |project| project.work);
        let trust = self.players[usize::from(player)].future.trust;
        let spare = trust - rules.fails_below * TRUST_UNIT;
        let last = (trust + rate * left).clamp(0, FULL_TRUST);
        // Gagal di detik pertama saat kepercayaannya di bawah batas.
        let fails_after = (rate < 0).then(|| spare.max(0) / -rate + 1).filter(|seconds| *seconds <= left);
        Forecast { trust: (last + TRUST_UNIT / 2) / TRUST_UNIT, fails_after }
    }

    pub(crate) fn order_project(&mut self, player: u8, site: EntityId) {
        let ready = self.buildings.row(site).filter(|row| self.hosts_project(player, *row));
        let Some(row) = ready.filter(|_| self.project_refusal(player).is_none()) else { return };
        let price = self.tables.data.ai.project.cost;
        if !self.players[usize::from(player)].pay(&price) {
            return;
        }
        self.races.projects.push(Project { by: player, site, work: 0, paused: false });
        let shape = self.buildings.shape_of(row);
        let at = (shape.x, shape.y);
        // Lokasinya diumumkan: semua lawan sempat melihatnya.
        let until = self.tick + REVEAL_SECONDS * TICKS_PER_SECOND;
        for owner in (0..self.player_count()).filter(|other| *other != player) {
            self.glimpses.push(Zone { owner, at, radius: REVEAL_TILES, until });
        }
        self.events.push(Event::ProjectStarted { player, at });
    }

    fn run_projects(&mut self) {
        for player in 0..self.player_count() {
            let Some(mut project) = self.project_of(player).copied() else { continue };
            let rules = &self.tables.data.ai.project;
            let site = self.buildings.row(project.site);
            let home = site.filter(|row| self.buildings.owner[*row] == player && self.buildings.hp[*row] > 0);
            let future = &self.players[usize::from(player)].future;
            let betrayed = future.trust < rules.fails_below * TRUST_UNIT;
            if home.is_none() || betrayed || self.players[usize::from(player)].defeated {
                self.races.projects.retain(|other| other.by != player);
                self.events.push(Event::ProjectFailed { player });
                if betrayed && home.is_some() {
                    self.suffer_incident(player);
                }
                continue;
            }
            let (institutes, _) = self.institutes(player, future.compute);
            project.paused = future.compute - institutes < rules.compute;
            project.work += i32::from(!project.paused);
            if project.work >= self.project_seconds() && self.lesson.is_none() {
                self.finish(Some(player), Ending::Project);
                return;
            }
            if let Some(slot) = self.races.projects.iter_mut().find(|other| other.by == player) {
                *slot = project;
            }
        }
    }

    /// Menetapkan kepercayaan publik. Untuk test dan laga uji.
    pub fn set_trust(&mut self, player: u8, trust: i32) {
        let state = &mut self.players[usize::from(player)].future;
        (state.open, state.trust) = (true, (trust * TRUST_UNIT).clamp(0, FULL_TRUST));
    }
}
