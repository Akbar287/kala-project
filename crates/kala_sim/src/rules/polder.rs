//! `Polder`: air dangkal yang menempel daratan dikeringkan satu petak demi satu petak. Begitu selesai,
//! bangunannya hilang dan petaknya menjadi tanah biasa.

use crate::World;
use kala_data::{BuildingKind, Terrain};

impl World {
    /// Petak jenis ini yang sudah menjadi daratan, jadi tidak lagi terlihat sebagai bangunan.
    pub(crate) fn drained(&self, player: u8, kind: BuildingKind) -> usize {
        let gone = self.tables.building(kind).becomes.is_some();
        if gone { self.players[usize::from(player)].special.drained.into() } else { 0 }
    }

    /// Bangunan yang selesai ini berubah menjadi medan.
    pub(crate) fn drain(&mut self, row: usize, land: Terrain) {
        let owner = usize::from(self.buildings.owner[row]);
        let cells: Vec<u32> = self.buildings.footprint(row).filter_map(|(x, y)| self.map.cell(x, y)).collect();
        self.players[owner].special.drained += cells.len() as u16;
        // Medannya diubah dulu, supaya pekerjanya langsung melihat daratan yang baru.
        self.reshape(&cells, land);
        self.take_down(row);
    }
}
