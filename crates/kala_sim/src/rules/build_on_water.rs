//! `BuildOnWater`: rumah dan dermaga bertiang di air dangkal dekat daratan. Pekerjanya membangun dari pantai.

use crate::World;
use kala_data::{BuildingKind, RuleId, SiteRefusal, Travel};

impl World {
    /// Medan petak ini dilayari, bukan dipijak. Jembatan di atasnya tidak dihitung.
    pub(crate) fn is_water(&self, cell: u32) -> bool {
        self.tables.data.terrain(self.map.terrain_at(cell)).is_some_and(|terrain| terrain.speed_for(Travel::Boat) > 0)
    }

    /// Bangsa pemain ini boleh mendirikan bangunan padat jenis ini di atas air di petak ini.
    pub(crate) fn may_wade(&self, player: u8, kind: BuildingKind, cell: u32) -> bool {
        let stilts = &self.tables.data.rules.special.stilts;
        stilts.kinds.contains(&kind)
            && stilts.terrain.contains(&self.map.terrain_at(cell))
            && self.follows(player, RuleId::BuildOnWater)
            || self.is_reef(player, kind, cell)
    }

    /// Mengapa bangunan di atas air ini terlalu jauh untuk pekerjanya. Kosong juga kalau tapaknya kering.
    pub(crate) fn wade_refusal(
        &self,
        player: u8,
        kind: BuildingKind,
        corner: (i32, i32),
        size: u8,
    ) -> Option<SiteRefusal> {
        let cells = crate::buildings::footprint(corner, size).filter_map(|(x, y)| self.map.cell(x, y));
        let wet: Vec<u32> = cells.filter(|cell| self.may_wade(player, kind, *cell)).collect();
        let reach = self.tables.data.rules.special.stilts.tiles;
        let near = |cell: &u32| self.map.disc(self.map.cell_xy(*cell), reach).any(|other| !self.is_water(other));
        // Kota di atas karang hanya perlu terjangkau dari pantai.
        let close = kind == BuildingKind::TownCenter || wet.iter().all(near);
        (!wet.is_empty() && !(close && !self.shore_spots(corner, size).is_empty())).then_some(SiteRefusal::Remote)
    }
}
