//! `TerraceFarm`: ladang di lereng pegunungan, dengan hasil yang sama seperti di padang rumput.

use crate::World;
use kala_data::{LandUse, RuleId, Terrain};

impl World {
    /// Medan tambahan yang bisa diladangi bangsa pemain ini, dan hasilnya dalam persen.
    pub(crate) fn own_soil(&self, player: u8, land: LandUse) -> Option<(&[Terrain], i32)> {
        if let Some(lake) = self.farms_lakes(player, land) {
            return Some((&lake.terrain, lake.percent));
        }
        let terraces = &self.tables.data.rules.special.terraces;
        (land == LandUse::Farm && self.follows(player, RuleId::TerraceFarm))
            .then_some((&terraces.terrain[..], terraces.percent))
    }

    /// Lereng tempat pemain ini boleh membuka lahan seperti ini.
    pub(crate) fn is_terrace(&self, player: u8, land: LandUse, terrain: Terrain) -> bool {
        land == LandUse::Farm
            && self.tables.data.rules.special.terraces.terrain.contains(&terrain)
            && self.follows(player, RuleId::TerraceFarm)
    }
}
