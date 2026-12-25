//! Unit di dalam bangunan atau kendaraan. Satu mekanisme untuk garnisun (`TMP-7`) dan semua angkutan.
//!
//! Unit yang berada di dalam tetap memakai tempat populasi, tetapi tidak ada di peta: tidak terlihat,
//! tidak bisa diserang, dan tidak bisa diperintah sampai diturunkan.

use crate::avoid::length;
use crate::lane::NO_REGION;
use crate::units::{NONE, Step, Task};
use crate::world::World;
use kala_data::{EntityId, Hold, TILE, Travel};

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
        let walks = self.travel_of(row) == Travel::Land;
        walks && self.units.id(row) != into && self.hold_of(into).is_some_and(|hold| hold.classes.contains(&class))
    }

    pub(crate) fn order_board(&mut self, player: u8, rows: &[usize], into: EntityId, queued: bool) {
        if self.owner_of(into.0) != Some(player) {
            return;
        }
        let Some(shape) = self.shape(into.0) else { return };
        let mut meeting = None;
        for &row in rows {
            if !self.fits(row, into) {
                continue;
            }
            let here = (self.units.x[row], self.units.y[row]);
            let door = shape.nearest_point(here);
            let goal = self.map.cell_at(door.0, door.1);
            let goal = goal.and_then(|cell| self.open_cell_near(Travel::Land, self.region_of(row), cell, here));
            let Some(goal) = goal else { continue };
            let slot = self.map.cell_center(goal);
            self.give(row, Step { task: Task::Board, site: into.0, goal, slot, near: 3 * TILE }, queued);
            meeting = meeting.or(Some(slot));
        }
        // Kapal yang menganggur datang menjemput kalau pantainya terlalu jauh.
        let ship = self.units.row(into).filter(|ship| self.units.task[*ship] == Task::Idle && !queued);
        if let Some((ship, meeting)) = ship.zip(meeting)
            && self.travel_of(ship).is_water()
            && shape.distance(meeting) > self.doorway(into)
        {
            self.order_move(&[ship], meeting, Task::Move, false);
        }
    }

    /// Jarak dari tepi yang cukup untuk naik. Ke kapal lebih jauh, karena harus lewat air dangkal.
    fn doorway(&self, into: EntityId) -> i32 {
        let ship = self.units.row(into).is_some_and(|row| self.travel_of(row).is_water());
        if ship { self.tables.data.rules.naval.landing_reach * TILE } else { DOOR }
    }

    /// Mendekat ke satu tempat di daratan, lalu menurunkan muatan di sana. `berths` berisi tempat merapat
    /// kapal lain dalam rombongan yang sama. `false` kalau unit ini bukan pengangkut atau tujuannya air.
    pub(crate) fn order_landing(&mut self, row: usize, at: (i32, i32), queued: bool, berths: &mut Vec<u32>) -> bool {
        let (travel, region) = (self.travel_of(row), self.region_of(row));
        let lane = self.map.lane(travel);
        let Some(to) = lane.cell_at(at.0, at.1) else { return false };
        if self.hold_of(self.units.id(row)).is_none()
            || (travel.is_water() && (self.map.region(to) == NO_REGION || lane.region(to) != NO_REGION))
        {
            return false;
        }
        let Some(nearest) = lane.nearest_in(region, to) else { return false };
        let apart = |a: u32, b: u32| {
            let ((ax, ay), (bx, by)) = (lane.cell_xy(a), lane.cell_xy(b));
            (ax - bx).pow(2) + (ay - by).pow(2)
        };
        let beach = |cell: &u32| self.map.disc(lane.cell_xy(*cell), 2).any(|cell| self.map.is_free(cell));
        let berth = lane
            .disc(lane.cell_xy(nearest), 12)
            .filter(|cell| lane.is_free(*cell) && lane.region(*cell) == region && beach(cell))
            .filter(|cell| berths.iter().all(|other| apart(*cell, *other) >= 4))
            .min_by_key(|cell| (apart(*cell, nearest), *cell));
        let goal = berth.unwrap_or(nearest);
        berths.push(goal);
        let slot = lane.cell_center(goal);
        self.give(row, Step { task: Task::Land, site: to, goal, slot, near: 2 * TILE }, queued);
        true
    }

    /// Kapal sampai di pantai: muatannya turun, lalu berjalan ke tempat yang ditunjuk.
    pub(crate) fn come_ashore(&mut self, row: usize) {
        let (id, to) = (self.units.id(row), self.map.cell_center(self.units.site[row]));
        let rows: Vec<usize> = self.guest_rows(id).collect();
        self.unload(id);
        let ashore: Vec<usize> = rows.into_iter().filter(|row| self.units.is_out(*row)).collect();
        self.order_move(&ashore, to, Task::Move, false);
        self.next_step(row);
    }

    /// Kendaraan hancur: muatan kendaraan darat turun, muatan kapal ikut tenggelam.
    pub(crate) fn lose_cargo(&mut self, id: EntityId) {
        let Some(row) = self.units.row(id).filter(|_| self.hold_of(id).is_some()) else { return };
        if !self.travel_of(row).is_water() {
            self.unload(id);
        }
        for guest in self.guest_rows(id).collect::<Vec<_>>() {
            self.remove_unit(guest, false);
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
            if shape.distance(here) > self.doorway(into) + shape.radius {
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

    /// Menurunkan semua muatan di sekitar tempatnya sekarang. Kapal harus dekat dengan daratan.
    pub(crate) fn unload(&mut self, id: EntityId) {
        let Some(row) = self.units.row(id) else { return self.vacate(id) };
        let here = (self.units.x[row], self.units.y[row]);
        let rows: Vec<usize> = self.guest_rows(id).collect();
        let far = |cell: u32| {
            let (x, y) = self.map.cell_center(cell);
            length(x - here.0, y - here.1) > self.doorway(id) + TILE / 2
        };
        let shore = self.map.cell_at(here.0, here.1).and_then(|cell| self.map.nearest_free(cell));
        if !self.travel_of(row).is_water() || shore.is_some_and(|cell| !far(cell)) {
            self.set_down(&rows, here);
        }
    }

    /// Mengosongkan satu bangunan.
    fn vacate(&mut self, id: EntityId) {
        let Some(shape) = self.shape(id.0) else { return };
        let (x, y) = (shape.x, shape.y + shape.half + TILE);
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
        self.flow[Travel::Land as usize].nearest_cells(&self.map, start, rows.len(), &mut cells);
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
