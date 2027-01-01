//! `LakeFarm`: ladang di perairan dangkal air tawar. Lumpurnya ditimbun menjadi petak yang bisa dipijak,
//! dan airnya kembali kalau ladangnya hilang.

use crate::World;
use kala_data::{BuildingKind, LakeRules, LandUse, RuleId, Source};

impl World {
    /// Aturan ladang di air, kalau bangsa pemain ini memakainya untuk lahan seperti ini. Tambak di atol
    /// (`AtollCity`) mengikuti aturan yang sama, tetapi boleh juga di air asin.
    pub(crate) fn farms_lakes(&self, player: u8, land: LandUse) -> Option<&LakeRules> {
        let farms = || self.follows(player, RuleId::LakeFarm) || self.follows(player, RuleId::AtollCity);
        (land == LandUse::Farm && farms()).then_some(&self.tables.data.rules.lakes)
    }

    /// Petak air tempat pemain ini boleh mendirikan bangunan ini.
    pub(crate) fn is_lake(&self, player: u8, kind: BuildingKind, cell: u32) -> bool {
        let Source::Land(_, land) = self.tables.building(kind).source else { return false };
        let suits = |lake: &LakeRules| lake.terrain.contains(&self.map.terrain_at(cell));
        self.farms_lakes(player, land).is_some_and(suits)
            && (self.map.is_fresh(cell) || self.follows(player, RuleId::AtollCity))
    }
}
