//! Pasukan payung (`TMP-10`): dilatih di Pangkalan Udara, menunggu di dalam, lalu terjun ke titik yang
//! terlihat. Selama terbang mereka memakai mekanisme yang sama dengan penumpang kereta.

use crate::World;
use crate::avoid::length;
use crate::world::Event;
use kala_data::{Airdrop, EntityId, TICKS_PER_SECOND, TILE, Travel, UnitClass};

/// Pasukan mendarat paling jauh sejauh ini dari titik yang ditunjuk, petak.
const DRIFT: i32 = 3;

impl World {
    fn airdrop_of(&self, base: EntityId) -> Option<(usize, &Airdrop)> {
        let row = self.buildings.row(base).filter(|row| self.buildings.done[*row] && self.buildings.hp[*row] > 0)?;
        Some((row, self.tables.building(self.buildings.kind[row]).airdrop.as_ref()?))
    }

    /// Bangunan ini menerjunkan pasukan.
    pub(crate) fn launches(&self, base: EntityId) -> bool {
        let row = self.buildings.row(base);
        row.is_some_and(|row| self.tables.building(self.buildings.kind[row]).airdrop.is_some())
    }

    /// Kelas ini diterjunkan dari bangunan ini.
    pub(crate) fn drops(&self, base: EntityId, class: UnitClass) -> bool {
        let row = self.buildings.row(base);
        row.is_some_and(|row| self.tables.building(self.buildings.kind[row]).drops(class).is_some())
    }

    /// Pasukan yang menunggu di pangkalan ini, tidak termasuk yang sedang terbang.
    fn waiting(&self, base: EntityId) -> Vec<usize> {
        self.units.rows().filter(|row| self.units.inside[*row] == base.0 && self.units.ride[*row] == 0).collect()
    }

    /// Ada pasukan yang siap terjun dari pangkalan ini.
    pub(crate) fn is_ready_to_drop(&self, base: EntityId) -> bool {
        self.airdrop_of(base).is_some() && !self.waiting(base).is_empty()
    }

    /// Titik ini dalam jangkauan, terlihat, dan ada daratan untuk mendarat.
    #[must_use]
    pub fn can_drop(&self, base: EntityId, at: (i32, i32)) -> bool {
        let Some((row, drop)) = self.airdrop_of(base) else { return false };
        let shape = self.buildings.shape_of(row);
        length(at.0 - shape.x, at.1 - shape.y) <= drop.radius * TILE
            && self.sees(self.buildings.owner[row], at.0, at.1)
            && self.dry_land(at).is_some()
    }

    fn dry_land(&self, (x, y): (i32, i32)) -> Option<u32> {
        let cell = self.map.cell_at(x, y)?;
        let near = self.map.disc(self.map.cell_xy(cell), DRIFT).filter(|cell| self.map.is_free(*cell));
        near.min_by_key(|cell| {
            let (at_x, at_y) = self.map.cell_center(*cell);
            (length(at_x - x, at_y - y), *cell)
        })
    }

    pub(crate) fn airdrop(&mut self, base: EntityId, at: (i32, i32)) {
        let Some((row, drop)) = self.airdrop_of(base) else { return };
        let Some(cell) = self.dry_land(at) else { return };
        let (shape, (x, y)) = (self.buildings.shape_of(row), self.map.cell_center(cell));
        let seconds = drop.board_seconds + length(x - shape.x, y - shape.y) / TILE / drop.speed;
        let arrival = self.tick + (seconds + 1).cast_unsigned() * TICKS_PER_SECOND;
        for unit in self.waiting(base) {
            self.units.ride[unit] = arrival;
            (self.units.x[unit], self.units.y[unit]) = (x, y);
        }
    }

    /// Penerjun sampai di tanah.
    pub(crate) fn touch_down(&mut self, rows: &[usize], at: (i32, i32)) {
        self.set_down(Travel::Land, rows, at);
        for row in rows.iter().copied().filter(|row| self.units.is_out(*row)) {
            self.events.push(Event::Dropped { unit: self.units.id(row) });
        }
    }

    /// Pasukan payung yang baru dilatih menunggu di dalam pangkalannya.
    pub(crate) fn enlist(&mut self, base: usize, kind: u8) {
        let owner = self.buildings.owner[base];
        let shape = self.buildings.shape_of(base);
        let hp = self.players[usize::from(owner)].fighters[usize::from(kind)].hp[0];
        let Some(id) = self.recruit(kind, owner, (shape.x, shape.y), hp) else { return };
        if let Some(row) = self.units.row(id) {
            self.units.inside[row] = self.buildings.id(base).0;
        }
    }
}
