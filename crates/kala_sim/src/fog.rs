//! Kabut perang (langkah 4 §12.4), dihitung bergilir per pemain.

use crate::World;
use crate::hash::Hasher;
use crate::tables::{Bonus, times};
use kala_data::{Pact, Stat, TICKS_PER_SECOND, TILE, Terrain};
use serde::{Deserialize, Serialize};

/// Belum pernah terlihat, pernah terlihat, terlihat sekarang, dan terlihat dari dekat.
pub(crate) const UNSEEN: u8 = 0;
pub(crate) const EXPLORED: u8 = 1;
pub(crate) const VISIBLE: u8 = 2;
/// Cukup dekat untuk melihat unit yang bersembunyi di hutan (§4.4).
pub(crate) const CLOSE: u8 = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Fog {
    size: i32,
    /// Satu lapisan per pemain. Kosong berarti pertandingan tanpa kabut.
    layers: Vec<Vec<u8>>,
    stamps: Vec<(u32, i32)>,
}

impl Fog {
    pub fn new(size: u16, players: usize) -> Self {
        let cells = usize::from(size) * usize::from(size);
        Self { size: size.into(), layers: vec![vec![UNSEEN; cells]; players], stamps: Vec::new() }
    }

    pub fn is_on(&self) -> bool {
        !self.layers.is_empty()
    }

    pub fn layer(&self, player: u8) -> &[u8] {
        self.layers.get(usize::from(player)).map_or(&[], Vec::as_slice)
    }

    pub fn level(&self, player: u8, cell: u32) -> u8 {
        self.layers.get(usize::from(player)).map_or(CLOSE, |layer| layer[cell as usize])
    }

    pub fn explored(&self, player: u8, cell: u32) -> bool {
        self.level(player, cell) >= EXPLORED
    }

    /// Menaikkan tingkat semua petak dalam lingkaran.
    pub fn stamp(&mut self, player: usize, cell: u32, radius: i32, level: u8) {
        let (x, y) = (cell.cast_signed() % self.size, cell.cast_signed() / self.size);
        let layer = &mut self.layers[player];
        for cy in (y - radius).max(0)..=(y + radius).min(self.size - 1) {
            let half = (radius * radius - (cy - y).pow(2) + radius).unsigned_abs().isqrt() as i32;
            let (from, to) = ((x - half).max(0), (x + half).min(self.size - 1));
            for value in &mut layer[(cy * self.size + from) as usize..=(cy * self.size + to) as usize] {
                *value = (*value).max(level);
            }
        }
    }

    pub fn hash_into(&self, hasher: &mut Hasher) {
        self.layers.iter().for_each(|layer| hasher.bytes(layer));
    }
}

impl World {
    /// Memperbarui kabut satu pemain. Semua pemain terbarui dalam `jumlah pemain` tick.
    pub(crate) fn update_fog(&mut self) {
        if self.fog.is_on() {
            self.reveal(self.tick as usize % usize::from(self.player_count()));
        }
    }

    pub(crate) fn reveal(&mut self, player: usize) {
        for value in &mut self.fog.layers[player] {
            *value = (*value).min(EXPLORED);
        }
        let owner = player as u8;
        let mut stamps = std::mem::take(&mut self.fog.stamps);
        // Sekutu berbagi pandangan (`EKO-13`).
        let shares = |other: u8| other == owner || self.pact(owner, other) == Pact::Alliance;
        let national = self.is_national();
        stamps.clear();
        for row in self.units.rows_out().filter(|row| shares(self.units.owner[*row])) {
            let sight = if national {
                self.sight_of(row)
            } else {
                self.players[player].fighters[usize::from(self.units.kind[row])].sight
            };
            stamps.extend(self.map.cell_at(self.units.x[row], self.units.y[row]).map(|cell| (cell, sight)));
        }
        let perks = self.players[player].perks();
        for row in self.buildings.rows().filter(|row| shares(self.buildings.owner[*row])) {
            let shape = self.buildings.shape_of(row);
            let kind = self.buildings.kind[row];
            let Bonus { flat, percent } = if national {
                self.site_bonus(row, Stat::Sight)
            } else {
                self.tables.building_bonus(kind, Stat::Sight, perks, 0)
            };
            let sight = times(self.def_of(row).sight + flat, 100 + percent);
            // Bangunan yang belum jadi hanya melihat sekelilingnya sendiri.
            let sight = if self.buildings.done[row] { sight } else { i32::from(self.buildings.size[row]) };
            stamps.extend(self.map.cell_at(shape.x, shape.y).map(|cell| (cell, sight)));
        }
        for zone in self.glimpses.iter().filter(|zone| shares(zone.owner) && zone.until > self.tick) {
            stamps.extend(self.map.cell_at(zone.at.0, zone.at.1).map(|cell| (cell, zone.radius)));
        }
        // Unit yang berkerumun di satu petak cukup dihitung sekali.
        stamps.sort_unstable();
        stamps.dedup();
        let close = self.tables.data.rules.forest_reveal;
        if self.satellite_over(owner) || self.tick < self.players[player].glimpse {
            self.fog.layers[player].fill(VISIBLE);
        }
        for (cell, sight) in &stamps {
            self.fog.stamp(player, *cell, *sight, VISIBLE);
            self.fog.stamp(player, *cell, close.min(*sight), CLOSE);
        }
        self.fog.stamps = stamps;
        for row in 0..self.buildings.len() {
            let bit = 1_u16 << owner;
            if self.buildings.alive[row] && self.buildings.seen[row] & bit == 0 {
                let shape = self.buildings.shape_of(row);
                if self.sees(owner, shape.x, shape.y) {
                    self.buildings.seen[row] |= bit;
                }
            }
        }
    }

    /// Satelit pemain ini sedang lewat (§4.5, Pusat Antariksa).
    #[must_use]
    pub fn satellite_over(&self, player: u8) -> bool {
        self.satellite_phase(player).is_some_and(|(second, length)| second < length)
    }

    /// Detik sejak satelit pemain ini terakhir lewat, dan lama satu lintasannya.
    pub(crate) fn satellite_phase(&self, player: u8) -> Option<(i32, i32)> {
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        let mut ready = own.filter(|row| self.buildings.done[*row] && self.buildings.hp[*row] > 0);
        let satellite = ready.find_map(|row| self.def_of(row).satellite)?;
        let second = (self.tick / TICKS_PER_SECOND).cast_signed() % satellite.every_seconds;
        Some((second, satellite.seconds))
    }

    /// Pemain melihat unit di posisi ini. Hutan menyembunyikan unit dari jarak jauh (§4.4).
    #[must_use]
    pub fn sees(&self, player: u8, x: i32, y: i32) -> bool {
        self.map.cell_at(x.min(i32::from(self.map.size()) * TILE - 1), y).is_some_and(|cell| {
            let needed = if self.map.terrain_at(cell) == Terrain::Forest { CLOSE } else { VISIBLE };
            self.fog.level(player, cell) >= needed
        })
    }

    /// Pemain melihat unit ini. Pesawat tidak bisa bersembunyi di hutan.
    pub(crate) fn sees_unit(&self, player: u8, row: usize) -> bool {
        if self.is_hidden_from(player, row) {
            return false;
        }
        let (x, y) = (self.units.x[row], self.units.y[row]);
        if self.travel_of(row).is_air() {
            self.map.cell_at(x, y).is_some_and(|cell| self.fog.level(player, cell) >= VISIBLE)
        } else {
            self.sees(player, x, y)
        }
    }
}
