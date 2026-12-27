//! Otonomi, kepercayaan publik, dan Insiden (`ZAI-5` sampai `ZAI-7`).

use crate::avoid::length;
use crate::players::Player;
use crate::units::{NONE, Task};
use crate::world::{Event, World};
use kala_data::{AutonomyDef, BuildingKind, Effect, Formation, GameData, Incident, TICKS_PER_SECOND, TILE, UnitClass};

/// Kepercayaan dihitung per detik dalam seperenam puluh poin.
pub(crate) const TRUST_UNIT: i32 = 60;
pub(crate) const FULL_TRUST: i32 = 100 * TRUST_UNIT;
/// Unit yang menjaga diri mundur di bawah sekian persen HP.
const WEAK: i32 = 35;
/// Yang sedekat ini dengan rumah tidak perlu mundur lagi, petak.
const HAVEN: i32 = 8;
/// Meriam lawan sejauh ini membuat barisan menyebar, petak.
const SPLASH_SIGHT: i32 = 14;

impl World {
    /// Tingkat otonomi pemain ini sekarang.
    pub(crate) fn autonomy(&self, player: u8) -> &AutonomyDef {
        let levels = &self.tables.data.ai.autonomy;
        let level = usize::from(self.players[usize::from(player)].future.autonomy);
        &levels[level.min(levels.len() - 1)]
    }

    pub(crate) fn order_autonomy(&mut self, player: u8, level: u8) {
        let known = usize::from(level) < self.tables.data.ai.autonomy.len();
        let state = &self.players[usize::from(player)].future;
        if !known || !self.has_ai(player) || state.autonomy == level || state.autonomy_until > self.tick {
            return;
        }
        let wait = self.tables.data.ai.autonomy_seconds.cast_unsigned() * TICKS_PER_SECOND;
        let until = self.tick + wait;
        let state = &mut self.players[usize::from(player)].future;
        (state.autonomy, state.autonomy_until) = (level, until);
        self.refresh_fighters(usize::from(player));
    }

    /// Kepercayaan pemain ini, dibulatkan, atau `None` sebelum zamannya.
    #[must_use]
    pub fn trust(&self, player: u8) -> Option<i32> {
        let state = &self.players[usize::from(player)].future;
        state.open.then_some((state.trust + TRUST_UNIT / 2) / TRUST_UNIT)
    }

    /// Perubahan kepercayaan per menit sekarang.
    pub(crate) fn trust_rate(&self, player: u8) -> i32 {
        let own = self.player_total(player, |effect| match effect {
            Effect::Trust { per_minute, .. } => *per_minute,
            _ => 0,
        });
        let (_, institutes) = self.institutes(player, self.players[usize::from(player)].future.compute);
        let drain = self.project_of(player).map_or(0, |_| self.tables.data.ai.project.drain);
        self.autonomy(player).trust + own + institutes - drain
    }

    /// Kepercayaan bergerak, dan yang terlalu rendah memicu satu Insiden. Sekali per detik.
    pub(crate) fn run_trust(&mut self, player: u8) {
        if !self.has_ai(player) {
            return;
        }
        let rules = self.tables.data.ai.trust;
        if !self.players[usize::from(player)].future.open {
            let more = self.player_total(player, |effect| match effect {
                Effect::Trust { once, .. } => *once,
                _ => 0,
            });
            let state = &mut self.players[usize::from(player)].future;
            (state.open, state.trust) = (true, ((rules.start + more) * TRUST_UNIT).clamp(0, FULL_TRUST));
            return;
        }
        let rate = self.trust_rate(player);
        let state = &mut self.players[usize::from(player)].future;
        state.trust = (state.trust + rate).clamp(0, FULL_TRUST);
        if state.trust <= rules.incident_at * TRUST_UNIT {
            self.suffer_incident(player);
        }
    }

    /// Tambahan sekali dari riset yang baru selesai, misalnya Audit AI.
    pub(crate) fn win_trust(&mut self, player: u8, tech: u8) {
        let effects = &self.tables.data.techs[usize::from(tech)].effects;
        let more = effects.iter().map(|effect| if let Effect::Trust { once, .. } = effect { *once } else { 0 });
        let more = more.sum::<i32>() * TRUST_UNIT;
        let state = &mut self.players[usize::from(player)].future;
        if state.open {
            state.trust = (state.trust + more).clamp(0, FULL_TRUST);
        }
    }

    /// Insiden berikutnya untuk pemain ini. Urutannya tetap, jadi bisa diperkirakan (`ZAI-7`).
    pub(crate) fn next_incident(&self, player: u8) -> Incident {
        let list = &self.tables.data.ai.incidents;
        list[usize::from(self.players[usize::from(player)].future.incidents) % list.len()]
    }

    pub(crate) fn suffer_incident(&mut self, player: u8) {
        let what = self.next_incident(player);
        let after = self.tables.data.ai.trust.after * TRUST_UNIT;
        let tick = self.tick;
        let state = &mut self.players[usize::from(player)].future;
        (state.trust, state.calm) = (after, tick);
        state.incidents = state.incidents.wrapping_add(1);
        self.events.push(Event::Incident { player, what });
        self.raise_clock(self.tables.data.ai.crisis.incident);
        let until = |seconds: i32| tick + seconds.cast_unsigned() * TICKS_PER_SECOND;
        match what {
            Incident::Blackout { seconds } => {
                for row in 0..self.buildings.len() {
                    let own = self.buildings.alive[row] && self.buildings.owner[row] == player;
                    if own && self.buildings.kind[row] == BuildingKind::DataCenter {
                        self.buildings.halted[row] = self.buildings.halted[row].max(until(seconds));
                    }
                }
            }
            Incident::Astray { percent, seconds } => {
                // Yang sedang di dalam kapal atau pangkalan tidak ikut lepas.
                let mut flocks = self.flocks(player, false);
                flocks.retain(|row| self.units.is_out(*row));
                let lost = (flocks.len() * percent.unsigned_abs() as usize).div_ceil(100);
                for row in flocks.into_iter().rev().take(lost) {
                    self.lose_control(row, until(seconds));
                }
            }
            Incident::Exposed { seconds } => {
                for other in (0..self.player_count()).filter(|other| *other != player) {
                    let glimpse = &mut self.players[usize::from(other)].glimpse;
                    *glimpse = (*glimpse).max(until(seconds));
                }
            }
        }
    }

    // Pihak liar: drone yang lepas kendali dan AI Liar. Baru ada setelah dibutuhkan.

    /// Nomor pihak liar.
    pub(crate) const fn rogue(&self) -> u8 {
        self.neutral() + 1
    }

    /// Memunculkan pihak liar kalau belum ada. Ia memusuhi semua pemain, dan unitnya zaman terakhir.
    pub(crate) fn summon_rogue(&mut self) -> u8 {
        let rogue = self.rogue();
        if usize::from(rogue) >= self.players.len() {
            let mut state = Player::new(&self.tables, None);
            state.age = GameData::AGES;
            state.lines = [GameData::AGES; UnitClass::COUNT];
            self.players.push(state);
            self.refresh_fighters(rogue.into());
            self.refresh_foes();
        }
        rogue
    }

    /// Unit ini berbalik memusuhi semua orang sampai tick itu.
    fn lose_control(&mut self, row: usize, until: u32) {
        let lord = self.units.owner[row];
        let rogue = self.summon_rogue();
        self.hand_unit(row, rogue);
        (self.units.lord[row], self.units.astray[row]) = (lord, until);
    }

    /// Unit ini berganti pemilik tanpa membawa perintah lamanya.
    fn hand_unit(&mut self, row: usize, owner: u8) {
        let share = i64::from(self.units.hp[row]) * 1000 / i64::from(self.unit_max_hp(row).max(1));
        self.unit_queues[row].clear();
        self.units.idle(row);
        self.units.owner[row] = owner;
        (self.units.grounded[row], self.units.fits[row], self.units.stunned[row]) = (false, 0, 0);
        if self.is_national() {
            self.refresh_unit(row);
        }
        self.units.hp[row] = ((i64::from(self.unit_max_hp(row)) * share / 1000) as i32).max(1);
        // Yang sedang mengejarnya memilih sasaran lagi, kecuali yang diperintah dan masih memusuhinya.
        let id = self.units.id(row).0;
        for other in 0..self.units.len() {
            if self.units.target[other] != id {
                continue;
            }
            if self.units.task[other] != Task::Attack {
                self.units.target[other] = NONE;
            } else if !self.may_attack(self.units.owner[other], owner) {
                self.next_step(other);
            }
        }
    }

    /// Yang lepas kendali kembali setelah waktunya habis, dan yang masih liar menyerang bekas pemiliknya.
    pub(crate) fn run_rogues(&mut self) {
        let rogue = self.rogue();
        if usize::from(rogue) >= self.players.len() {
            return;
        }
        for row in 0..self.units.len() {
            if !self.units.is_out(row) || self.units.owner[row] != rogue {
                continue;
            }
            let lord = self.units.lord[row];
            let known = usize::from(lord) < usize::from(self.player_count());
            if known && self.units.astray[row] > 0 && self.units.astray[row] <= self.tick {
                (self.units.astray[row], self.units.lord[row]) = (0, u8::MAX);
                if self.players[usize::from(lord)].defeated {
                    self.remove_unit(row, false);
                } else {
                    self.hand_unit(row, lord);
                }
                continue;
            }
            if self.units.task[row] == Task::Idle
                && self.units.target[row] == NONE
                && let Some(city) = known.then(|| self.nearest_city_to(lord, row)).flatten()
            {
                let shape = self.buildings.shape_of(city);
                self.order_go(&[row], (shape.x, shape.y), Task::AttackMove, false);
            }
        }
        self.drive_wild_ai();
    }

    /// Kota pemain itu yang paling dekat dengan unit ini.
    pub(crate) fn nearest_city_to(&self, player: u8, row: usize) -> Option<usize> {
        let here = (self.units.x[row], self.units.y[row]);
        self.cities(player).min_by_key(|city| (self.buildings.shape_of(*city).distance(here), *city))
    }

    // Unit yang menjaga dirinya sendiri.

    /// Unit otonom mengatur barisan dan mundur sendiri: di tingkat otonomi tertinggi, atau karena memang
    /// begitu rancangannya (`ZAI-5`). Sekali per detik.
    pub(crate) fn run_selfguard(&mut self) {
        let free: Vec<bool> = (0..self.players.len() as u8)
            .map(|player| player < self.player_count() && self.has_ai(player) && self.autonomy(player).selfguard)
            .collect();
        for row in 0..self.units.len() {
            let kind = usize::from(self.units.kind[row]);
            let owner = self.units.owner[row];
            let alone = self.tables.kinds[kind].robot && free[usize::from(owner)]
                || self.tables.data.units[kind].knack.selfguard;
            if !alone || !self.units.is_out(row) || self.units.hp[row] <= 0 || self.is_down(row) {
                continue;
            }
            let here = (self.units.x[row], self.units.y[row]);
            let spread = self.is_shelled(owner, here);
            self.units.formation[row] = if spread { Formation::Spread } else { Formation::Line };
            // Perintah menyerang satu sasaran dan perintah berjalan dari pemain tidak dibantah.
            let freelance = matches!(self.units.task[row], Task::Idle | Task::AttackMove);
            let weak = i64::from(self.units.hp[row]) * 100 < i64::from(self.unit_max_hp(row)) * i64::from(WEAK);
            if !freelance || !weak || self.units.target[row] == NONE {
                continue;
            }
            let Some(home) = self.haven_of(row) else { continue };
            let shape = self.buildings.shape_of(home);
            if shape.distance(here) > HAVEN * TILE {
                self.order_go(&[row], (shape.x, shape.y), Task::Move, false);
            }
        }
    }

    /// Tempat mundur: pangkalan untuk pesawat, selain itu kota terdekat.
    fn haven_of(&self, row: usize) -> Option<usize> {
        let (owner, here) = (self.units.owner[row], (self.units.x[row], self.units.y[row]));
        let bases = self.buildings.rows().filter(|site| {
            self.buildings.owner[*site] == owner
                && self.buildings.done[*site]
                && self.buildings.kind[*site] == BuildingKind::AirBase
        });
        let bases = bases.filter(|_| self.travel_of(row).is_air());
        let base = bases.min_by_key(|site| (self.buildings.shape_of(*site).distance(here), *site));
        base.or_else(|| self.nearest_city_to(owner, row))
    }

    /// Ada senjata lawan yang ledakannya mengenai banyak unit di sekitar sini.
    fn is_shelled(&self, owner: u8, here: (i32, i32)) -> bool {
        let mut found = false;
        self.grid.around(
            here,
            SPLASH_SIGHT * TILE,
            |other| {
                let by = self.units.owner[other];
                if found || !self.is_foe(owner, by) {
                    return;
                }
                let splash = self.players[usize::from(by)].fighters[usize::from(self.units.kind[other])].splash;
                let away = (self.units.x[other] - here.0, self.units.y[other] - here.1);
                found = splash > 0 && length(away.0, away.1) <= SPLASH_SIGHT * TILE && self.sees_unit(owner, other);
            },
            |_| false,
        );
        found
    }
}
