//! Merebut kota dan menentukan pemenang (`EKO-19`, `PETA-5`).

use crate::avoid::length;
use crate::units::NONE;
use crate::world::{Event, World};
use kala_data::{Resource, TICKS_PER_SECOND, TILE, UnitClass};

const NOBODY: u8 = u8::MAX;

impl World {
    pub(crate) fn capture_cities(&mut self) {
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] || self.buildings.kind[row] != kala_data::BuildingKind::TownCenter {
                continue;
            }
            let captor = if self.buildings.hp[row] > 0 { None } else { self.captor_of(row) };
            let Some(captor) = captor else {
                (self.buildings.captor[row], self.buildings.capture[row]) = (NOBODY, 0);
                continue;
            };
            match captor {
                Hold::Contested => {}
                Hold::By(player) => {
                    if self.buildings.captor[row] != player {
                        (self.buildings.captor[row], self.buildings.capture[row]) = (player, 0);
                    }
                    self.buildings.capture[row] += 1;
                    let needed = self.tables.data.rules.capture_seconds * TICKS_PER_SECOND as i32;
                    if i32::from(self.buildings.capture[row]) >= needed {
                        self.capture(row, player);
                    }
                }
            }
        }
    }

    /// Siapa yang menguasai sekitar kota ini. Hanya infanteri yang bisa merebut, dan pemilik kota yang
    /// masih punya pasukan di sana menahannya.
    fn captor_of(&self, row: usize) -> Option<Hold> {
        let shape = self.buildings.shape_of(row);
        let owner = self.buildings.owner[row];
        let radius = shape.half + self.tables.data.rules.capture_radius * TILE;
        let (mut captor, mut contested) = (NOBODY, false);
        self.grid.around(
            (shape.x, shape.y),
            radius,
            |unit| {
                let away = (self.units.x[unit] - shape.x, self.units.y[unit] - shape.y);
                if self.units.hp[unit] <= 0 || length(away.0, away.1) > radius {
                    return;
                }
                let kind = usize::from(self.units.kind[unit]);
                let who = self.units.owner[unit];
                if who == owner {
                    contested |= self.players[usize::from(who)].fighters[kind].attack[0] > 0;
                } else if self.tables.kinds[kind].class == UnitClass::Inf {
                    contested |= captor != NOBODY && captor != who;
                    captor = captor.min(who);
                }
            },
            |_| false,
        );
        match (captor, contested) {
            (NOBODY, _) => None,
            (_, true) => Some(Hold::Contested),
            (player, false) => Some(Hold::By(player)),
        }
    }

    fn capture(&mut self, row: usize, captor: u8) {
        let rules = &self.tables.data.rules;
        let (unrest, percent) = (rules.unrest_seconds.cast_unsigned() * TICKS_PER_SECOND, rules.capture_hp_percent);
        let loser = self.buildings.owner[row];
        self.plunder(loser, captor, &Resource::ALL);
        self.building_queues[row].clear();
        self.buildings.owner[row] = captor;
        self.buildings.hp[row] = self.building_max_hp(row) * percent / 100;
        self.buildings.unrest[row] = self.tick + unrest;
        self.buildings.seen[row] |= 1 << captor;
        (self.buildings.rally_x[row], self.buildings.rally_y[row]) = (-1, -1);
        (self.buildings.captor[row], self.buildings.capture[row], self.buildings.progress[row]) = (NOBODY, 0, 0);
        let id = self.buildings.id(row).0;
        for unit in 0..self.units.len() {
            if self.units.alive[unit] && (self.units.target[unit] == id || self.units.site[unit] == id) {
                self.units.target[unit] = NONE;
                self.next_step(unit);
            }
        }
        self.events.push(Event::Captured { by: captor, from: loser });
        if self.cities(loser).next().is_none() {
            self.defeat(loser);
        }
    }

    /// Pemain kalah: semua miliknya hilang dari peta.
    pub(crate) fn defeat(&mut self, player: u8) {
        if !self.contest || self.players[usize::from(player)].defeated {
            return;
        }
        self.players[usize::from(player)].defeated = true;
        for row in 0..self.units.len() {
            if self.units.alive[row] && self.units.owner[row] == player {
                self.remove_unit(row, false);
            }
        }
        for row in 0..self.buildings.len() {
            if self.buildings.alive[row] && self.buildings.owner[row] == player {
                self.remove_building(row);
            }
        }
        self.events.push(Event::Defeated { player });
    }

    /// Langkah 10 §12.4: yang terakhir bertahan menang (`PETA-5`).
    pub(crate) fn check_victory(&mut self) {
        if !self.contest || self.winner.is_some() {
            return;
        }
        let mut standing = (0..self.players.len()).filter(|player| !self.players[*player].defeated);
        if let (Some(last), None) = (standing.next(), standing.next()) {
            self.winner = Some(last as u8);
            self.events.push(Event::Won { player: last as u8 });
        }
    }
}

enum Hold {
    By(u8),
    /// Pemiliknya atau penyerang lain masih melawan. Hitungannya berhenti, tidak mengulang.
    Contested,
}
