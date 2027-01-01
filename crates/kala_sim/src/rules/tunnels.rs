//! `Tunnels`: pasukan jalan kaki di dalam Barak, Benteng, atau Bunker berpindah ke bangunan lain yang
//! tersambung terowongan, beberapa orang sekali jalan.

use crate::World;
use crate::avoid::length;
use kala_data::{EntityId, RuleId, TICKS_PER_SECOND, TILE};

impl World {
    /// Bangunan ini punya mulut terowongan.
    pub(crate) fn has_tunnel(&self, row: usize) -> bool {
        self.tables.data.rules.special.tunnels.joins.contains(&self.buildings.kind[row])
            && self.follows(self.buildings.owner[row], RuleId::Tunnels)
    }

    /// Bangunan di titik ini yang bisa dicapai lewat terowongan dari `from`.
    pub(crate) fn tunnel_end(&self, from: EntityId, (x, y): (i32, i32)) -> Option<usize> {
        let ready = |row: &usize| self.buildings.done[*row] && self.buildings.hp[*row] > 0 && self.has_tunnel(*row);
        let start = self.buildings.row(from).filter(ready)?;
        let under = self.map.cell_at(x, y).and_then(|cell| self.map.building_at(cell)).map(EntityId)?;
        let end = self.buildings.row(under).filter(ready).filter(|end| *end != start)?;
        let (a, b) = (self.buildings.shape_of(start), self.buildings.shape_of(end));
        let near = length(b.x - a.x, b.y - a.y) <= self.tables.data.rules.special.tunnels.tiles * TILE;
        (near && self.buildings.owner[start] == self.buildings.owner[end]).then_some(end)
    }

    /// Semua yang ada di dalam berangkat ke ujung lain, sebanyak tempat yang tersisa di sana.
    pub(crate) fn crawl(&mut self, from: EntityId, end: usize) {
        let to = self.buildings.id(end);
        let shape = self.buildings.shape_of(end);
        let rules = &self.tables.data.rules.special.tunnels;
        let (batch, pause) = (usize::from(rules.batch), rules.seconds.cast_unsigned() * TICKS_PER_SECOND);
        let classes = &rules.hold.classes;
        let class = |row: usize| self.tables.kinds[usize::from(self.units.kind[row])].class;
        let mut room = self.capacity_of(to).unwrap_or(0) - self.load_of(to);
        let waiting = self.units.rows().filter(|row| self.units.inside[*row] == from.0 && self.units.ride[*row] == 0);
        let mut ready: Vec<usize> = waiting.filter(|row| classes.contains(&class(*row))).collect();
        ready.retain(|row| {
            room -= self.room_for(*row);
            room >= 0
        });
        // Yang berangkat belakangan menunggu rombongan sebelumnya keluar.
        let ahead = self.units.rows().filter(|row| self.units.inside[*row] == to.0).map(|row| self.units.ride[row]);
        let mut arrival = ahead.max().unwrap_or(0).max(self.tick);
        for group in ready.chunks(batch) {
            arrival += pause;
            for &row in group {
                (self.units.inside[row], self.units.ride[row]) = (to.0, arrival);
                (self.units.x[row], self.units.y[row]) = (shape.x, shape.y);
            }
        }
    }
}
