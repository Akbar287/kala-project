//! `AutoRoads`: beberapa saat setelah kota berdiri, dua jalan utamanya terbentang ke empat penjuru dan ia
//! tersambung ke kota terdekat. Hanya pemiliknya dan sekutunya yang berjalan lebih cepat di atasnya.

use crate::World;
use crate::avoid::length;
use crate::flow::Scan;
use crate::fog::VISIBLE;
use kala_data::{Pact, RuleId, TICKS_PER_SECOND, Travel};

impl World {
    /// Bangunan yang sudah cukup lama berdiri mendapat jalannya.
    pub(crate) fn lay_roads(&mut self) {
        if !self.is_national() {
            return;
        }
        let delay = self.tables.data.rules.roads.delay_seconds.cast_unsigned() * TICKS_PER_SECOND;
        for row in 0..self.buildings.len() {
            let ready = self.buildings.alive[row] && self.buildings.done[row] && !self.buildings.paved[row];
            if !ready || self.tick < self.buildings.founded[row] + delay || !self.is_joined_by_road(row) {
                continue;
            }
            self.buildings.paved[row] = true;
            if self.is_city(row) {
                self.lay_streets(row);
            }
            self.join_city(row);
        }
    }

    fn is_joined_by_road(&self, row: usize) -> bool {
        let owner = self.buildings.owner[row];
        self.tables.data.rules.roads.joins.contains(&self.buildings.kind[row])
            && owner < self.neutral()
            && self.follows(owner, RuleId::AutoRoads)
    }

    /// Dua jalan yang bersilangan di kota, sampai rintangan pertama.
    fn lay_streets(&mut self, row: usize) {
        let (owner, size) = (self.buildings.owner[row], i32::from(self.buildings.size[row]));
        let (x, y) = (self.buildings.x[row], self.buildings.y[row]);
        let middle = size / 2;
        let ways =
            [((size, middle), (1, 0)), ((-1, middle), (-1, 0)), ((middle, size), (0, 1)), ((middle, -1), (0, -1))];
        for ((sx, sy), (dx, dy)) in ways {
            for step in 0..self.tables.data.rules.roads.street_tiles {
                let cell = self.map.cell(x + sx + dx * step, y + sy + dy * step);
                let Some(cell) = cell.filter(|cell| self.map.is_free(*cell)) else { break };
                self.map.set_road(cell, owner);
            }
        }
    }

    /// Jalan termurah ke kota terdekat milik pemain yang sama. Jalan yang sudah ada dipakai lagi.
    fn join_city(&mut self, row: usize) {
        let owner = self.buildings.owner[row];
        let here = self.buildings.shape_of(row);
        let gap = |city: &usize| {
            let there = self.buildings.shape_of(*city);
            (length(there.x - here.x, there.y - here.y), *city)
        };
        let door = |from: &crate::combat::Shape, to: (i32, i32), region: u16| {
            let cell = self.map.cell_at(from.x, from.y)?;
            self.open_cell_near(Travel::Land, region, cell, to)
        };
        let Some(city) = self.cities(owner).filter(|city| *city != row).min_by_key(gap) else { return };
        let there = self.buildings.shape_of(city);
        let Some(start) = door(&here, (there.x, there.y), crate::lane::NO_REGION) else { return };
        let region = self.map.region(start);
        let Some(end) = door(&there, (here.x, here.y), region).filter(|end| self.map.region(*end) == region) else {
            return;
        };
        let size = i32::from(self.buildings.size[city]) + 2;
        let (ex, ey) = self.map.cell_xy(end);
        let beside = (ex - self.buildings.x[city]).abs().max((ey - self.buildings.y[city]).abs()) <= size;
        if beside {
            for cell in Scan::default().path(&self.map, start, end) {
                self.map.set_road(cell, owner);
            }
        }
    }

    /// Jalan ini terasa bagi pemain ini: miliknya atau milik sekutunya.
    pub(crate) fn is_friendly_road(&self, player: u8, cell: u32) -> bool {
        let roads = self.map.road_at(cell);
        roads != 0
            && (0..self.player_count())
                .filter(|owner| roads >> owner & 1 == 1)
                .any(|owner| owner == player || self.pact(owner, player) == Pact::Alliance)
    }

    /// Pemain ini tahu ada jalan di petak ini sekarang.
    pub(crate) fn shows_road(&self, player: u8, cell: u32, level: u8) -> bool {
        self.map.road_at(cell) != 0 && (level >= VISIBLE || self.is_friendly_road(player, cell))
    }

    /// Pemain ini punya jalan di petak ini.
    #[must_use]
    pub fn has_road(&self, player: u8, x: i32, y: i32) -> bool {
        self.map.cell(x, y).is_some_and(|cell| self.map.road_at(cell) >> player & 1 == 1)
    }

    /// Kecepatan unit ini di petaknya, menurut medan dan jalan.
    pub(crate) fn pace(&self, row: usize, travel: Travel) -> i32 {
        let full = self.speed_of(row);
        let here = (self.units.x[row], self.units.y[row]);
        let straight = crate::flow::STRAIGHT;
        let Some(cell) = self.map.cell_at(here.0, here.1) else { return full };
        if travel == Travel::Land && self.is_friendly_road(self.units.owner[row], cell) {
            return full * (100 + self.tables.data.rules.roads.speed_percent) / 100;
        }
        if travel == Travel::Boat && self.map.is_hauled(cell) {
            return full * self.tables.data.rules.special.hauls.percent / 100;
        }
        // Tidak melambat di medan yang dikuasainya.
        let steady = self.units.sure[row] >> self.map.terrain_at(cell) as u16 & 1 == 1;
        let slowness = if steady { straight } else { self.map.footing(travel, cell) };
        full * straight as i32 / slowness.max(straight) as i32
    }
}
