//! `SafeReturn`: regu yang bertempur di luar wilayahnya lalu pulang tanpa korban membawa satu prajurit baru.

use crate::World;
use crate::avoid::length;
use crate::world::Event;
use kala_data::{RuleId, TICKS_PER_SECOND, TILE, Travel, UnitClass};

impl World {
    /// Sekali per detik untuk semua yang memakai aturan ini.
    pub(crate) fn run_squads(&mut self) {
        for player in 0..self.player_count() {
            if self.follows(player, RuleId::SafeReturn) {
                self.follow_squad(player);
            }
        }
    }

    fn follow_squad(&mut self, player: u8) {
        let soldiers = self.units.rows().filter(|row| self.units.owner[*row] == player && self.is_soldier(*row));
        let soldiers: Vec<usize> = soldiers.collect();
        let engaged: Vec<usize> =
            soldiers.iter().copied().filter(|row| !self.is_calm(self.units.fought[*row])).collect();
        let size = self.tables.data.rules.special.squads.size.cast_unsigned() as usize;
        let special = &self.players[usize::from(player)].special;
        if special.sortie {
            // Yang menyusul ke pertempurannya ikut dihitung.
            engaged.iter().for_each(|row| self.units.sortie[*row] = true);
            let squad: Vec<usize> = soldiers.into_iter().filter(|row| self.units.sortie[*row]).collect();
            if engaged.is_empty() && squad.iter().all(|row| self.is_home(*row)) {
                self.disband(player);
                if squad.len() >= size {
                    self.welcome_recruit(player);
                }
            }
        } else if !self.is_calm(special.fallen) {
            // Pertempuran yang sudah memakan korban tidak dihitung lagi sampai selesai.
            if !engaged.is_empty() {
                self.players[usize::from(player)].special.fallen = self.tick;
            }
        } else {
            let squad = engaged.into_iter().filter(|row| !self.is_home(*row)).find_map(|row| {
                let squad = self.squad_around(row, &soldiers);
                (squad.len() >= size).then_some(squad)
            });
            if let Some(squad) = squad {
                squad.into_iter().for_each(|row| self.units.sortie[row] = true);
                self.players[usize::from(player)].special.sortie = true;
            }
        }
    }

    fn disband(&mut self, player: u8) {
        self.players[usize::from(player)].special.sortie = false;
        for row in 0..self.units.len() {
            self.units.sortie[row] &= self.units.owner[row] != player;
        }
    }

    /// Prajurit di sekitar yang sedang bertempur ini, termasuk dirinya.
    fn squad_around(&self, row: usize, soldiers: &[usize]) -> Vec<usize> {
        let reach = self.tables.data.rules.special.squads.tiles * TILE;
        let (x, y) = (self.units.x[row], self.units.y[row]);
        let near = |other: &usize| length(self.units.x[*other] - x, self.units.y[*other] - y) <= reach;
        soldiers.iter().copied().filter(near).collect()
    }

    /// Unit ini, atau yang mengangkutnya, sudah di wilayah sendiri.
    fn is_home(&self, row: usize) -> bool {
        let host = self.shape(self.units.inside[row]).map(|host| (host.x, host.y));
        self.in_territory(self.units.owner[row], host.unwrap_or((self.units.x[row], self.units.y[row])))
    }

    fn welcome_recruit(&mut self, player: u8) {
        let state = &self.players[usize::from(player)];
        let (ready, age) = (state.special.welcome <= self.tick, state.age);
        let kind = self.tables.data.unit_in_line(UnitClass::Inf, age).filter(|_| ready);
        let Some((kind, home)) = kind.zip(self.capital(player)) else { return };
        let wait = self.tables.data.rules.special.squads.wait.cast_unsigned() * TICKS_PER_SECOND;
        self.players[usize::from(player)].special.welcome = self.tick + wait;
        let shape = self.buildings.shape_of(home);
        self.bestow(player, Some(home), kind);
        self.events.push(Event::Recruited { player, at: (shape.x, shape.y) });
    }

    /// Prajurit darat bersenjata, bukan milisi yang akan bubar sendiri.
    fn is_soldier(&self, row: usize) -> bool {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[usize::from(self.units.kind[row])];
        fighter.attack[0] > 0 && self.travel_of(row) == Travel::Land && !self.is_worker(row) && !self.units.militia[row]
    }

    /// Unit ini gugur. Kalau ia bagian regunya, regu itu tidak lagi utuh.
    pub(crate) fn break_squad(&mut self, row: usize) {
        let player = self.units.owner[row];
        if !self.follows(player, RuleId::SafeReturn) || !self.is_soldier(row) {
            return;
        }
        // Korban di detik pertama jatuh sebelum regunya sempat ditandai.
        let out = self.players[usize::from(player)].special.sortie;
        if self.units.sortie[row] || (!out && !self.is_home(row)) {
            self.players[usize::from(player)].special.fallen = self.tick;
            self.disband(player);
        }
    }
}
