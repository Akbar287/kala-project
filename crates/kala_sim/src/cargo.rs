//! Unit di dalam bangunan atau kendaraan. Satu mekanisme untuk garnisun (`TMP-7`) dan semua angkutan.
//!
//! Unit yang berada di dalam tetap memakai tempat populasi, tetapi tidak ada di peta: tidak terlihat,
//! tidak bisa diserang, dan tidak bisa diperintah sampai diturunkan.

use crate::units::{NONE, Step, Task};
use crate::world::World;
use kala_data::{EntityId, Hold, TILE};

/// Jarak dari tepi yang cukup untuk masuk.
const DOOR: i32 = 2 * TILE;

impl World {
    /// Daya muat satu bangunan yang sudah jadi atau satu kendaraan.
    pub(crate) fn hold_of(&self, id: EntityId) -> Option<&Hold> {
        if id.is_building() {
            let row = self.buildings.row(id).filter(|row| self.buildings.done[*row] && self.buildings.hp[*row] > 0)?;
            self.tables.building(self.buildings.kind[row]).hold.as_ref()
        } else {
            let row = self.units.row(id)?;
            self.tables.data.units[usize::from(self.units.kind[row])].hold.as_ref()
        }
    }

    fn guest_rows(&self, id: EntityId) -> impl Iterator<Item = usize> + '_ {
        self.units.rows().filter(move |row| self.units.inside[*row] == id.0)
    }

    /// Unit yang sedang berada di dalam.
    #[must_use]
    pub fn guests_of(&self, id: EntityId) -> Vec<EntityId> {
        self.guest_rows(id).map(|row| self.units.id(row)).collect()
    }

    /// Tempat yang sudah terpakai. Unit besar memakai tempat sebanyak populasinya.
    pub(crate) fn load_of(&self, id: EntityId) -> i32 {
        self.guest_rows(id).map(|row| self.room_for(row)).sum()
    }

    pub(crate) fn room_for(&self, row: usize) -> i32 {
        self.tables.kinds[usize::from(self.units.kind[row])].population.max(1)
    }

    /// Unit ini boleh masuk, kalau masih ada tempat.
    pub(crate) fn fits(&self, row: usize, into: EntityId) -> bool {
        let class = self.tables.kinds[usize::from(self.units.kind[row])].class;
        self.units.id(row) != into && self.hold_of(into).is_some_and(|hold| hold.classes.contains(&class))
    }

    pub(crate) fn order_board(&mut self, player: u8, rows: &[usize], into: EntityId, queued: bool) {
        if self.owner_of(into.0) != Some(player) {
            return;
        }
        let Some(shape) = self.shape(into.0) else { return };
        for &row in rows {
            if !self.fits(row, into) {
                continue;
            }
            let here = (self.units.x[row], self.units.y[row]);
            let door = shape.nearest_point(here);
            let Some(goal) = self.map.cell_at(door.0, door.1).and_then(|cell| self.open_cell_near(cell, here)) else {
                continue;
            };
            let slot = self.map.cell_center(goal);
            self.give(row, Step { task: Task::Board, site: into.0, goal, slot, near: 3 * TILE }, queued);
        }
    }

    /// Unit yang sudah sampai di pintu masuk, selama masih ada tempat.
    pub(crate) fn board_units(&mut self) {
        for row in 0..self.units.len() {
            if !self.units.alive[row] || self.units.task[row] != Task::Board {
                continue;
            }
            let into = EntityId(self.units.site[row]);
            let own = self.owner_of(into.0) == Some(self.units.owner[row]);
            let Some(shape) = self.shape(into.0).filter(|_| own && self.fits(row, into)) else {
                self.next_step(row);
                continue;
            };
            let here = (self.units.x[row], self.units.y[row]);
            if shape.distance(here) > DOOR + shape.radius {
                continue;
            }
            let room = self.hold_of(into).map_or(0, |hold| i32::from(hold.capacity)) - self.load_of(into);
            if room >= self.room_for(row) {
                self.unit_queues[row].clear();
                self.units.idle(row);
                self.units.inside[row] = into.0;
            } else {
                self.next_step(row);
            }
        }
    }

    /// Menurunkan semua muatan ke petak bebas terdekat dari `at`, atau di sekitar tempatnya sekarang.
    pub(crate) fn unload(&mut self, id: EntityId, at: Option<(i32, i32)>) {
        let Some(shape) = self.shape(id.0) else { return };
        let (x, y) = at.unwrap_or((shape.x, shape.y + shape.half + TILE));
        // Penumpang kereta yang belum sampai hanya ikut turun kalau stasiunnya hancur.
        let ruined = self.buildings.row(id).is_some_and(|row| self.buildings.hp[row] <= 0);
        let rows: Vec<usize> = self.guest_rows(id).filter(|row| ruined || self.units.ride[*row] == 0).collect();
        self.set_down(&rows, (x, y));
    }

    /// Menaruh unit di petak bebas sekitar satu titik. Yang tidak kebagian tempat tetap di dalam.
    pub(crate) fn set_down(&mut self, rows: &[usize], (x, y): (i32, i32)) {
        let start = self.map.cell_at(x, y).and_then(|cell| self.map.nearest_free(cell));
        let Some(start) = start.filter(|_| !rows.is_empty()) else { return };
        let mut cells = std::mem::take(&mut self.cells);
        self.flow.nearest_cells(&self.map, start, rows.len(), &mut cells);
        for (&row, &cell) in rows.iter().zip(&cells) {
            (self.units.x[row], self.units.y[row]) = self.map.cell_center(cell);
            (self.units.inside[row], self.units.ride[row]) = (NONE, 0);
            self.units.idle(row);
        }
        self.cells = cells;
    }

    /// Tambahan serangan bangunan dari garnisunnya, dalam persen.
    pub(crate) fn garrison_bonus(&self, building: usize) -> i32 {
        i32::from(self.guests.get(building).copied().unwrap_or(0)) * self.tables.data.rules.garrison_percent
    }
}
