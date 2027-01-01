//! Lajur kapal yang berbeda menurut bangsa: boleh diseret lewat daratan sempit (`Portage`), atau tertutup
//! rantai lawannya (`RiverChain`). Laga tanpa kedua aturan itu tidak menghitung apa pun di sini.

use crate::World;
use crate::units::{NO_GOAL, Task};
use kala_data::{RuleId, Travel};

impl World {
    /// Pemain yang bangsanya memakai aturan ini, satu bit masing-masing.
    fn followers(&self, rule: RuleId) -> u8 {
        (0..self.player_count()).filter(|player| self.follows(*player, rule)).fold(0, |all, player| all | 1 << player)
    }

    /// Tiap detik: lajur kapal tiap pemain, menurut bangsanya, rantai yang terpasang, dan perjanjiannya.
    pub(crate) fn chart_waters(&mut self) {
        let haulers = self.followers(RuleId::Portage);
        if haulers == 0 && self.followers(RuleId::RiverChain) == 0 && !self.map.has_detours() {
            return;
        }
        if haulers != 0 {
            self.map.mark_hauls(&self.tables.data.rules.special.hauls);
        }
        let chains = self.chained_cells();
        let standing = chains.iter().fold(0, |all, (_, owners)| all | owners);
        let moved = self.map.set_chains(chains);
        let players = 0..self.player_count();
        let demands: Vec<(bool, u8)> = players
            .clone()
            .map(|player| {
                let closing = players.clone().filter(|lord| standing >> lord & 1 == 1 && self.is_foe(player, *lord));
                (haulers >> player & 1 == 1, closing.fold(0, |all, lord| all | 1 << lord))
            })
            .collect();
        let renewed = self.map.set_ways(&demands);
        if renewed {
            self.flow.truncate(Travel::ALL.len());
            Self::add_flows(&self.map, &mut self.flow);
        }
        self.map.refresh_regions();
        for row in 0..self.units.len() {
            if self.units.is_out(row) && self.travel_of(row).is_water() {
                // Kapal yang petaknya baru saja tertutup menyingkir.
                self.step_aside(row);
                if moved || renewed {
                    self.heave_to(row);
                }
            }
        }
    }

    /// Kapal ini sedang diseret di darat.
    pub(crate) fn is_ashore(&self, row: usize) -> bool {
        let here = self.map.cell_at(self.units.x[row], self.units.y[row]);
        here.is_some_and(|cell| self.map.is_hauled(cell)) && self.travel_of(row).is_water()
    }

    /// Kapal yang tujuannya tidak lagi terjangkau berhenti, dan kapal dagang mencari rute lain.
    fn heave_to(&mut self, row: usize) {
        let (goal, lane) = (self.units.goal[row], self.map.lane(self.way_of(row)));
        if goal == NO_GOAL || lane.region(goal) == self.region_of(row) {
            return;
        }
        if self.units.task[row] == Task::Trade {
            self.units.idle(row);
            if self.seek_route(row) {
                return;
            }
        }
        self.next_step(row);
    }
}
