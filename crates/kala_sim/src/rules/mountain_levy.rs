//! `MountainLevy`: pekerja di pegunungan wilayah sendiri bertempur dengan angka infanteri zamannya. Mereka
//! melawan penyerang tanpa disuruh, lalu kembali bekerja.

use crate::World;
use crate::units::{NO_GOAL, NONE, Step, Task};
use kala_data::{EntityId, RuleId, TILE, UnitClass};

/// Pekerja sejauh ini dari tempat kerjanya berjalan kembali.
const ASTRAY: i32 = 2 * TILE;

impl World {
    /// Jenis unit yang angkanya dipakai unit ini saat bertempur.
    pub(crate) fn form_of(&self, row: usize) -> usize {
        match self.units.levied[row] {
            0 => self.units.kind[row].into(),
            form => usize::from(form) - 1,
        }
    }

    /// Memanggil atau memulangkan satu pekerja menurut tempatnya sekarang.
    pub(crate) fn levy(&mut self, row: usize) {
        let owner = self.units.owner[row];
        if !self.is_worker(row) || !self.follows(owner, RuleId::MountainLevy) {
            return;
        }
        let age = self.players[usize::from(owner)].age;
        let soldier = self.tables.data.unit_in_line(UnitClass::Inf, age).filter(|_| self.is_in_highlands(row));
        let form = soldier.map_or(0, |kind| kind + 1);
        if form != self.units.levied[row] {
            let before = i64::from(self.unit_max_hp(row));
            self.units.levied[row] = form;
            let after = i64::from(self.unit_max_hp(row));
            self.units.hp[row] = (i64::from(self.units.hp[row]) * after / before.max(1)).max(1) as i32;
            if form == 0 {
                self.lower_weapon(row);
            }
        }
        self.return_to_work(row);
    }

    /// Unit ini berada di pegunungan wilayahnya sendiri, atau tepat di kakinya.
    fn is_in_highlands(&self, row: usize) -> bool {
        let here = (self.units.x[row], self.units.y[row]);
        let rules = &self.tables.data.rules.special.levy;
        self.in_territory(self.units.owner[row], here)
            && self.map.cell_at(here.0, here.1).is_some_and(|cell| {
                let near = self.map.disc(self.map.cell_xy(cell), rules.tiles);
                near.into_iter().any(|cell| rules.terrain.contains(&self.map.terrain_at(cell)))
            })
    }

    /// Pekerja yang baru selesai mengejar lawan berjalan lagi ke tempat kerjanya.
    fn return_to_work(&mut self, row: usize) {
        let resting = self.units.task[row] == Task::Work
            && self.units.goal[row] == NO_GOAL
            && self.units.target[row] == NONE
            && self.units.is_out(row);
        let Some(site) = self.buildings.row(EntityId(self.units.site[row])).filter(|_| resting) else { return };
        let here = (self.units.x[row], self.units.y[row]);
        if self.is_over_water(site) || self.buildings.shape_of(site).distance(here) <= ASTRAY {
            return;
        }
        let spots = self.work_spots(site);
        if let Some(cell) = self.nearest_spot(row, &spots).map(|index| spots[index]) {
            let (slot, site) = (self.map.cell_center(cell), self.units.site[row]);
            self.units.begin(row, Step { task: Task::Work, site, goal: cell, slot, near: 3 * TILE });
        }
    }
}
