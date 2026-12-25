//! Rel dan stasiun (§4.5): pindah cepat antarstasiun, dan tambang yang tersambung menghasilkan lebih.

use crate::World;
use crate::avoid::length;
use crate::buildings::footprint;
use kala_data::{EntityId, TICKS_PER_SECOND, TILE, Travel};

impl World {
    /// Menomori kelompok rel dan stasiun yang saling bersentuhan. Hasilnya di `rails`, per bangunan:
    /// 0 berarti tidak tersambung ke stasiun mana pun.
    pub(crate) fn connect_rails(&mut self) {
        let mut rails = std::mem::take(&mut self.rails);
        rails.clear();
        rails.resize(self.buildings.len(), 0);
        let is_track = |world: &Self, row: usize| {
            world.buildings.done[row] && world.tables.building(world.buildings.kind[row]).track
        };
        let (mut group, mut open, mut members) = (0_u16, Vec::new(), Vec::new());
        for first in self.buildings.rows() {
            if rails[first] != 0 || !is_track(self, first) {
                continue;
            }
            group += 1;
            rails[first] = group;
            open.push(first);
            members.clear();
            while let Some(row) = open.pop() {
                members.push(row);
                for next in self.touching(row) {
                    if rails[next] == 0 && is_track(self, next) {
                        rails[next] = group;
                        open.push(next);
                    }
                }
            }
            let station = members.iter().any(|row| self.tables.building(self.buildings.kind[*row]).hold.is_some());
            for row in &members {
                if !station {
                    rails[*row] = 0;
                    continue;
                }
                for next in self.touching(*row) {
                    if !is_track(self, next) {
                        rails[next] = group;
                    }
                }
            }
            if !station {
                // Rel tanpa stasiun tidak diperiksa lagi lewat anggotanya yang lain.
                members.iter().for_each(|row| rails[*row] = u16::MAX);
            }
        }
        rails.iter_mut().filter(|group| **group == u16::MAX).for_each(|group| *group = 0);
        self.rails = rails;
    }

    /// Bangunan sepemilik yang bersentuhan, termasuk di sudut.
    fn touching(&self, row: usize) -> impl Iterator<Item = usize> + '_ {
        let ring = footprint((self.buildings.x[row] - 1, self.buildings.y[row] - 1), self.buildings.size[row] + 2);
        let ids = ring.filter_map(|(x, y)| self.map.cell(x, y)).filter_map(|cell| self.map.building_at(cell));
        let rows = ids.filter_map(|id| self.buildings.row(EntityId(id)));
        rows.filter(move |other| *other != row && self.buildings.owner[*other] == self.buildings.owner[row])
    }

    /// Persen tambahan untuk tambang yang tersambung rel ke stasiun.
    pub(crate) fn rail_boost(&self, row: usize) -> i32 {
        let linked = self.rails.get(row).is_some_and(|group| *group != 0);
        if linked { self.tables.building(self.buildings.kind[row]).rail_boost } else { 0 }
    }

    /// Stasiun sendiri di titik ini yang terjangkau rel dari `from`.
    pub(crate) fn station_at(&mut self, from: EntityId, (x, y): (i32, i32)) -> Option<usize> {
        self.connect_rails();
        let start = self.buildings.row(from)?;
        let target = self.map.cell_at(x, y).and_then(|cell| self.map.building_at(cell)).map(EntityId)?;
        let end = self.buildings.row(target).filter(|end| *end != start)?;
        let is_station = |row: usize| {
            let def = self.tables.building(self.buildings.kind[row]);
            def.track && def.hold.is_some()
        };
        let same = self.rails[start] != 0 && self.rails[start] == self.rails[end];
        (same && is_station(start) && is_station(end)).then_some(end)
    }

    /// Penumpang satu stasiun berangkat ke stasiun lain, sebanyak tempat yang tersisa di sana.
    pub(crate) fn depart(&mut self, from: EntityId, at: (i32, i32)) {
        let Some(end) = self.station_at(from, at) else { return };
        let to = self.buildings.id(end);
        let (Some(a), Some(b)) = (self.shape(from.0), self.shape(to.0)) else { return };
        let rules = &self.tables.data.rules.rail;
        let seconds = rules.board_seconds + length(b.x - a.x, b.y - a.y) / TILE / rules.speed;
        let arrival = self.tick + (seconds + 1).cast_unsigned() * TICKS_PER_SECOND;
        let mut room = self.hold_of(to).map_or(0, |hold| i32::from(hold.capacity)) - self.load_of(to);
        for row in self.units.rows().filter(|row| self.units.inside[*row] == from.0).collect::<Vec<_>>() {
            let needed = self.room_for(row);
            if self.units.ride[row] == 0 && needed <= room {
                room -= needed;
                (self.units.inside[row], self.units.ride[row]) = (to.0, arrival);
                (self.units.x[row], self.units.y[row]) = (b.x, b.y);
            }
        }
    }

    /// Kereta yang sudah sampai menurunkan penumpangnya.
    pub(crate) fn finish_rides(&mut self) {
        let due = |world: &Self, row: &usize| world.units.ride[*row] != 0 && world.units.ride[*row] <= world.tick;
        loop {
            let Some(first) = self.units.rows().find(|row| due(self, row)) else { break };
            let (host, to) = (self.units.inside[first], (self.units.x[first], self.units.y[first]));
            let same = |row: &usize| self.units.inside[*row] == host && (self.units.x[*row], self.units.y[*row]) == to;
            let rows: Vec<usize> = self.units.rows().filter(|row| same(row) && due(self, row)).collect();
            rows.iter().for_each(|row| self.units.ride[*row] = 0);
            let Some(shape) = self.shape(host) else { continue };
            if (shape.x, shape.y) == to {
                self.set_down(Travel::Land, &rows, (shape.x, shape.y + shape.half + TILE));
            } else {
                self.touch_down(&rows, to);
            }
        }
    }
}
