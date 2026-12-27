use super::{DataError, Resource, Travel, in_range};
use serde::{Deserialize, Serialize};

/// Medan §4.4. Urutannya menjadi nomor petak di pesan peta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    Grass,
    Riverbank,
    Forest,
    Swamp,
    Desert,
    Snow,
    Oasis,
    Mountain,
    Shallow,
    Deep,
}

impl Terrain {
    pub const ALL: [Self; 10] = [
        Self::Grass,
        Self::Riverbank,
        Self::Forest,
        Self::Swamp,
        Self::Desert,
        Self::Snow,
        Self::Oasis,
        Self::Mountain,
        Self::Shallow,
        Self::Deep,
    ];
}

/// Pengaruh medan dalam persen. Nol berarti tidak bisa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainDef {
    pub kind: Terrain,
    /// Kecepatan unit darat, kapal kecil, dan kapal besar.
    pub speed: i32,
    #[serde(default)]
    pub boat: i32,
    #[serde(default)]
    pub ship: i32,
    pub farm: i32,
    pub ranch: i32,
    pub plantation: i32,
    /// HP yang hilang per detik di luar wilayah sendiri tanpa suplai, per sepuluh ribu.
    #[serde(default)]
    pub attrition: i32,
    /// Bangunan selain ladang boleh berdiri di sini.
    pub buildable: bool,
}

impl TerrainDef {
    #[must_use]
    pub const fn speed_for(&self, travel: Travel) -> i32 {
        match travel {
            Travel::Land => self.speed,
            Travel::Boat => self.boat,
            Travel::Ship => self.ship,
            Travel::Air => 100,
        }
    }
}

/// Deposit yang bisa habis (`EKO-6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deposit {
    Game,
    Forest,
    Metal,
    Gold,
    /// Sumber Energi sejak zaman 7.
    Oil,
    /// Ditangkap kapal nelayan.
    Fish,
}

impl Deposit {
    pub const ALL: [Self; 6] = [Self::Game, Self::Forest, Self::Metal, Self::Gold, Self::Oil, Self::Fish];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepositDef {
    pub kind: Deposit,
    pub resource: Resource,
    /// Isi satu petak.
    pub amount: i32,
    /// Batuan menghalangi jalan sampai habis ditambang.
    pub blocks: bool,
    /// Bertambah satu tiap sekian detik selama belum habis. 0 berarti tidak pulih.
    #[serde(default)]
    pub regrow_seconds: i32,
}

/// Ukuran peta `PETA-1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSize {
    pub id: String,
    pub size: u16,
    pub players: u8,
    /// Kota netral (`EKO-12`), barang langka (`EKO-11`), reruntuhan (`EKO-15`), dan kubu tentara bayaran
    /// (`EKO-21`) di seluruh peta. Dibulatkan supaya sama untuk semua pemain (`PETA-4`).
    pub towns: u8,
    pub goods: u8,
    pub ruins: u8,
    pub camps: u8,
    /// Kejayaan yang dibutuhkan untuk menang (`PETA-7`).
    pub glory: i32,
}

impl MapSize {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        in_range(&self.id, "size", self.size.into(), 64, 256)?;
        in_range(&self.id, "glory", self.glory, 1, 1_000)?;
        for (field, count) in
            [("towns", self.towns), ("goods", self.goods), ("ruins", self.ruins), ("camps", self.camps)]
        {
            in_range(&self.id, field, count.into(), 0, 60)?;
        }
        in_range(&self.id, "players", self.players.into(), 2, 8)
    }
}

/// Gugusan deposit di dekat titik awal. Sama persis untuk setiap pemain (`PETA-4`).
///
/// Letaknya relatif terhadap arah ke tengah peta: `ahead` maju, `right` ke kanan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cluster {
    pub deposit: Deposit,
    pub ahead: i32,
    pub right: i32,
    pub cells: u16,
}

/// Bentang alam atau deposit netral yang disebar di luar daerah awal pemain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Neutral {
    /// Jumlah gugusan per 10.000 petak, dengan rentang jumlah petak tiap gugusan.
    Ground {
        terrain: Terrain,
        per_10k: i32,
        cells: (u16, u16),
        /// Medan di tengah gugusan dan bagiannya dalam persen, misalnya kolam di tengah oasis.
        #[serde(default)]
        core: Option<(Terrain, i32)>,
    },
    Deposit {
        deposit: Deposit,
        per_10k: i32,
        cells: (u16, u16),
        /// Hanya di medan ini, misalnya bijih di pegunungan. Biasanya di medan dasar.
        #[serde(default)]
        on: Option<Terrain>,
    },
}

/// Jenis peta `PETA-2`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapKind {
    pub id: String,
    /// Jarak titik awal dari tengah, per seribu setengah sisi peta.
    pub start_distance: i32,
    /// Radius di sekitar titik awal yang bebas dari bentang alam acak, petak.
    pub clear_radius: i32,
    #[serde(default)]
    pub relief: Relief,
    /// Medan dasar daratannya.
    #[serde(default = "MapKind::grass")]
    pub ground: Terrain,
    /// Medan yang lebih subur di sekeliling tiap Balai Kota, dan radiusnya dalam petak.
    #[serde(default)]
    pub home: Option<(Terrain, i32)>,
    /// Rumput di dekat air tawar menjadi tepi sungai yang subur (§4.4).
    #[serde(default)]
    pub banks: bool,
    pub clusters: Vec<Cluster>,
    pub neutral: Vec<Neutral>,
    /// Isi tambahan kalau pemainnya banyak.
    #[serde(default)]
    pub crowd: Option<Crowd>,
}

/// Deposit yang ditambahkan mulai sekian pemain, karena laganya lebih panjang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crowd {
    pub players: u8,
    #[serde(default)]
    pub clusters: Vec<Cluster>,
    #[serde(default)]
    pub neutral: Vec<Neutral>,
}

/// Bentuk dasar daratan dan perairan sebelum deposit dan bentang alam acak ditaruh.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Relief {
    /// Satu daratan.
    #[default]
    Land,
    /// Lautan dengan satu pulau untuk tiap pemain. Tengah pulaunya digeser `shift` petak ke kiri dari
    /// Balai Kota, jadi pantai kanannya dekat. `shelf` lebar perairan dangkal di sekeliling daratan.
    Islands { radius: i32, shift: i32, shelf: i32 },
    /// Sungai dari tengah peta ke tepinya, di antara para pemain.
    Rivers {
        /// Radius danau di tengah, per seribu setengah sisi peta.
        lagoon: i32,
        /// Jumlah sungai di antara dua pemain yang bertetangga.
        branches: i32,
        /// Setengah lebar sungai, dan bagian tengahnya yang dalam. Petak.
        half_width: i32,
        deep: i32,
        /// Sejauh ini sungai berkelok, petak.
        bend: i32,
        /// Penyeberangan alami berupa rawa: jarak awal dan akhirnya dari tengah, per seribu setengah sisi.
        fords: [(i32, i32); 2],
    },
    /// Punggung gunung dari tengah peta ke tepinya, di antara para pemain. Maknanya seperti sungai;
    /// `passes` celah tanpa gunung.
    Ridges { branches: i32, half_width: i32, bend: i32, passes: [(i32, i32); 2] },
}

impl MapKind {
    const fn grass() -> Terrain {
        Terrain::Grass
    }

    /// Para pemain dipisahkan laut, jadi lawan hanya bisa dicapai dengan kapal.
    #[must_use]
    pub const fn is_overseas(&self) -> bool {
        matches!(self.relief, Relief::Islands { .. })
    }

    pub(crate) fn validate(&self) -> Result<(), DataError> {
        match self.relief {
            Relief::Land => {}
            Relief::Islands { radius, shift, shelf } => {
                in_range(&self.id, "radius", radius, 12, 60)?;
                in_range(&self.id, "shift", shift, 0, 30)?;
                in_range(&self.id, "shelf", shelf, 1, 8)?;
            }
            Relief::Rivers { lagoon, branches, half_width, deep, bend, .. } => {
                in_range(&self.id, "lagoon", lagoon, 0, 500)?;
                in_range(&self.id, "branches", branches, 1, 3)?;
                in_range(&self.id, "half_width", half_width, 1, 12)?;
                in_range(&self.id, "deep", deep, 0, half_width)?;
                in_range(&self.id, "bend", bend, 0, 20)?;
            }
            Relief::Ridges { branches, half_width, bend, .. } => {
                in_range(&self.id, "branches", branches, 1, 3)?;
                in_range(&self.id, "half_width", half_width, 1, 12)?;
                in_range(&self.id, "bend", bend, 0, 20)?;
            }
        }
        if let Some((_, radius)) = self.home {
            in_range(&self.id, "home", radius, 1, self.clear_radius)?;
        }
        in_range(&self.id, "start_distance", self.start_distance, 300, 850)?;
        in_range(&self.id, "clear_radius", self.clear_radius, 10, 40)?;
        if let Some(crowd) = &self.crowd {
            in_range(&self.id, "crowd.players", crowd.players.into(), 3, crate::SEATS as i32)?;
        }
        let extra = self.crowd.iter().flat_map(|crowd| &crowd.clusters);
        let mut clusters = self.clusters.iter().chain(extra);
        clusters.try_for_each(|cluster| in_range(&self.id, "cells", cluster.cells.into(), 1, 200))
    }
}
