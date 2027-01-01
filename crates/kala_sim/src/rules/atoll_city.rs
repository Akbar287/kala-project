//! `AtollCity`: Balai Kota di atas karang. Pulaunya ditimbun begitu kotanya selesai, dan ladang di air
//! dangkal menjadi tambak.

use crate::World;
use crate::buildings::footprint;
use kala_data::{BuildingKind, EntityId, LandUse, RuleId, Source};

impl World {
    /// Karang tempat pemain ini boleh mendirikan kota.
    pub(crate) fn is_reef(&self, player: u8, kind: BuildingKind, cell: u32) -> bool {
        kind == BuildingKind::TownCenter
            && self.tables.data.rules.special.atolls.terrain.contains(&self.map.terrain_at(cell))
            && self.follows(player, RuleId::AtollCity)
    }

    /// Menimbun pulau di bawah dan di sekeliling kota yang baru selesai di atas karang.
    pub(crate) fn raise_atoll(&mut self, row: usize) {
        let (kind, owner) = (self.buildings.kind[row], self.buildings.owner[row]);
        let reef = |(x, y)| self.map.cell(x, y).filter(|cell| self.is_reef(owner, kind, *cell));
        if self.buildings.footprint(row).filter_map(reef).next().is_none() {
            return;
        }
        let atolls = &self.tables.data.rules.special.atolls;
        let (land, rim, id) = (atolls.land, i32::from(atolls.rim), self.buildings.id(row).0);
        let corner = (self.buildings.x[row] - rim, self.buildings.y[row] - rim);
        // Tempat ikan dan bangunan orang lain dibiarkan.
        let bare = |cell: &u32| {
            self.map.deposit_at(*cell).is_none() && self.map.building_at(*cell).is_none_or(|other| other == id)
        };
        let island = footprint(corner, self.buildings.size[row] + 2 * atolls.rim).filter_map(reef).filter(bare);
        let island: Vec<u32> = island.collect();
        self.reshape(&island, land);
    }

    /// Ladang ini tambak: didirikan di air dangkal oleh bangsa yang tinggal di atol.
    pub(crate) fn is_pond(&self, row: usize) -> bool {
        let farm = matches!(self.def_of(row).source, Source::Land(_, LandUse::Farm));
        let middle = self.buildings.shape(EntityId(self.buildings.id(row).0)).map(|shape| (shape.x, shape.y));
        let wet = middle.and_then(|(x, y)| self.map.cell_at(x, y)).is_some_and(|cell| self.is_water(cell));
        farm && wet && self.follows(self.buildings.founder[row], RuleId::AtollCity)
    }
}
