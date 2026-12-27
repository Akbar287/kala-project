//! Siber (`ZAI-2`, `ZAI-4`): serangan yang melumpuhkan unit otonom dan bangunan berjaringan, dan
//! pertahanannya.

use crate::avoid::length;
use crate::fog::VISIBLE;
use crate::tables::times;
use crate::units::NONE;
use crate::world::{Event, World};
use kala_data::{Effect, ProgramDef, Skill, TICKS_PER_SECOND, TILE};

/// Serangan siber yang siap dipakai: jarak, lamanya, dan jedanya dalam detik.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Blow {
    pub tiles: i32,
    pub seconds: i32,
    pub wait: i32,
}

impl World {
    /// Unit ini lumpuh karena serangan siber.
    pub(crate) fn is_stunned(&self, row: usize) -> bool {
        self.units.stunned[row] > self.tick
    }

    /// Unit yang bisa dilumpuhkan dari jauh.
    fn is_wired(&self, row: usize) -> bool {
        self.tables.kinds[usize::from(self.units.kind[row])].robot
    }

    // Pertahanan.

    /// Seberapa banyak lama lumpuh dipendekkan, persen (`ZAI-2`). Bangunan sejenis tidak bertumpuk.
    pub(crate) fn cyber_resist(&self, player: u8) -> i32 {
        let resist = |effect: &Effect| if let Effect::CyberResist { percent } = effect { *percent } else { 0 };
        let shelter = self.tables.data.buildings.iter().map(|def| {
            let guards = def.traits.iter().map(|boon| resist(&boon.effect)).sum::<i32>();
            let stands = guards > 0
                && self.buildings.rows().any(|site| {
                    self.buildings.owner[site] == player
                        && self.buildings.kind[site] == def.kind
                        && self.buildings.done[site]
                        && self.buildings.hp[site] > 0
                        && !self.is_halted(site)
                });
            if stands { guards } else { 0 }
        });
        let shelter: i32 = shelter.sum();
        (self.player_total(player, resist) + shelter).clamp(0, self.tables.data.ai.cyber.resist_max)
    }

    /// Pemain ini diserang secara siber. Hasilnya persen lama lumpuh yang tersisa, atau `None` kalau
    /// serangannya ditangkal seluruhnya.
    pub(crate) fn breach(&mut self, by: u8, victim: u8, at: (i32, i32)) -> Option<i32> {
        let ward =
            self.skills(victim).find_map(|skill| if let Skill::Ward { every } = skill { Some(every) } else { None });
        if let Some(every) = ward.filter(|_| self.players[usize::from(victim)].future.ward_at <= self.tick) {
            self.players[usize::from(victim)].future.ward_at = self.tick + every.cast_unsigned() * TICKS_PER_SECOND;
            self.events.push(Event::Warded { player: victim, by, at });
            return None;
        }
        Some(100 - self.cyber_resist(victim))
    }

    // Serangan.

    /// Serangan siber milik satu program, dengan penguatan dari otonomi pemiliknya (`ZAI-5`).
    pub(crate) fn blow_of(&self, player: u8, program: &ProgramDef) -> Option<Blow> {
        let Some(Skill::Strike { tiles, seconds, wait }) = program.skill else { return None };
        Some(Blow { tiles, seconds: times(seconds, 100 + self.autonomy(player).boost), wait })
    }

    /// Serangan siber dari program yang sedang menyala.
    pub(crate) fn blow(&self, player: u8) -> Option<Blow> {
        let state = &self.players[usize::from(player)];
        let mut running = self.tables.programs(state.nation).filter(|(index, _)| state.future.runs(*index));
        running.find_map(|(_, program)| self.blow_of(player, program))
    }

    /// Detik sampai serangan berikutnya.
    pub(crate) fn strike_wait(&self, player: u8) -> i32 {
        let ready = self.players[usize::from(player)].future.strike_at;
        ready.saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND).cast_signed()
    }

    /// Unit otonom lawan di sekitar titik ini.
    fn wired_around(&self, player: u8, (x, y): (i32, i32), tiles: i32) -> impl Iterator<Item = usize> + '_ {
        self.units.rows_out().filter(move |row| {
            self.is_foe(player, self.units.owner[*row])
                && self.units.hp[*row] > 0
                && self.is_wired(*row)
                && length(self.units.x[*row] - x, self.units.y[*row] - y) <= tiles * TILE
        })
    }

    /// Titik ini boleh diserang: sedang terlihat, dan ada unit otonom lawan yang terlihat di dekatnya. Klik
    /// yang meleset tidak menghabiskan serangannya.
    pub(crate) fn may_strike(&self, player: u8, at: (i32, i32)) -> Option<Blow> {
        let blow = self.blow(player).filter(|_| self.strike_wait(player) == 0)?;
        let cell = self.map.cell_at(at.0, at.1)?;
        let open = self.fog.level(player, cell) >= VISIBLE;
        (open && self.wired_around(player, at, blow.tiles).any(|row| self.sees_unit(player, row))).then_some(blow)
    }

    pub(crate) fn order_strike(&mut self, player: u8, at: (i32, i32)) {
        let Some(blow) = self.may_strike(player, at) else { return };
        let ticks = |seconds: i32| seconds.cast_unsigned() * TICKS_PER_SECOND;
        self.players[usize::from(player)].future.strike_at = self.tick + ticks(blow.wait);
        self.events.push(Event::Struck { by: player, at, tiles: blow.tiles });
        let hit: Vec<usize> = self.wired_around(player, at, blow.tiles).collect();
        // Setiap pihak bertahan sendiri-sendiri.
        for victim in 0..self.players.len() as u8 {
            let own: Vec<usize> = hit.iter().copied().filter(|row| self.units.owner[*row] == victim).collect();
            if own.is_empty() {
                continue;
            }
            let Some(left) = self.breach(player, victim, at) else { continue };
            let until = self.tick + ticks(blow.seconds) * left.cast_unsigned() / 100;
            for row in &own {
                self.units.stunned[*row] = self.units.stunned[*row].max(until);
                self.units.target[*row] = NONE;
            }
            self.events.push(Event::Stunned { player: victim, by: player, count: own.len() as i32, at });
        }
    }
}
