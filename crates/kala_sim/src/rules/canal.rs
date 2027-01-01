//! `Canal`: petak tanah digali satu demi satu sampai dua perairan tersambung. Kanalnya tetap berdiri sebagai
//! bangunan: kalau hancur, tanahnya kembali. Kapal dagang asing yang lewat membayar tol (`SeaToll`).

use crate::World;
use kala_data::{BuildingKind, EntityId, RuleId, Terrain};

impl World {
    /// Salah satu sisi petak ini cocok, atau ditempati bangunan sejenis yang belum selesai.
    pub(crate) fn touches(&self, (x, y): (i32, i32), kind: BuildingKind, suits: impl Fn(u32) -> bool) -> bool {
        let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter_map(|(dx, dy)| self.map.cell(x + dx, y + dy));
        sides.into_iter().any(|cell| {
            let other = self.map.building_at(cell).and_then(|id| self.buildings.row(EntityId(id)));
            suits(cell) || other.is_some_and(|row| self.buildings.kind[row] == kind)
        })
    }

    fn is_canal(&self, row: usize) -> bool {
        self.def_of(row).rule == Some(RuleId::Canal)
    }

    /// Kanal yang selesai digali terisi air. Pasukan darat tetap menyeberang di atasnya.
    pub(crate) fn flood_canal(&mut self, row: usize) {
        let cells: Vec<u32> = self.buildings.footprint(row).filter_map(|(x, y)| self.map.cell(x, y)).collect();
        let Some(first) = cells.first().filter(|_| self.is_canal(row)) else { return };
        self.buildings.content[row] = self.map.terrain_at(*first) as u8;
        cells.iter().for_each(|cell| self.map.set_bridge(*cell, true));
        self.reshape(&cells, self.tables.data.rules.special.canals.terrain);
    }

    /// Kanal yang hancur tertimbun lagi.
    pub(crate) fn refill_canal(&mut self, row: usize) {
        let before = Terrain::ALL.get(usize::from(self.buildings.content[row])).copied();
        if let Some(land) = before.filter(|_| self.buildings.done[row] && self.is_canal(row)) {
            let cells: Vec<u32> = self.buildings.footprint(row).filter_map(|(x, y)| self.map.cell(x, y)).collect();
            self.reshape(&cells, land);
        }
    }

    /// Pemilik kanal yang cukup dekat dengan titik ini untuk memungut tol.
    fn lock_keeper(&self, (x, y): (i32, i32)) -> Option<u8> {
        let here = self.map.cell_xy(self.map.cell_at(x, y)?);
        let near = self.map.disc(here, self.tables.data.rules.special.canals.tiles);
        let mut sites =
            near.filter_map(|cell| self.map.building_at(cell).and_then(|id| self.buildings.row(EntityId(id))));
        let lock = sites.find(|site| self.is_canal(*site) && self.buildings.done[*site])?;
        Some(self.buildings.owner[lock])
    }

    /// Kapal dagang di rute ini membayar pemilik kanal yang dilewatinya.
    pub(crate) fn pass_canal(&mut self, row: usize, hub: usize, fair: usize) {
        if let Some(lord) = self.lock_keeper((self.units.x[row], self.units.y[row])) {
            self.pay_toll(row, lord, hub, fair);
        }
    }
}
