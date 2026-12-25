use super::{DataError, Resource, in_range};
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
    /// Kecepatan unit darat.
    pub speed: i32,
    pub farm: i32,
    pub ranch: i32,
    pub plantation: i32,
    /// HP yang hilang per detik di luar wilayah sendiri tanpa suplai, per sepuluh ribu.
    #[serde(default)]
    pub attrition: i32,
    /// Bangunan selain ladang boleh berdiri di sini.
    pub buildable: bool,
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
}

impl Deposit {
    pub const ALL: [Self; 5] = [Self::Game, Self::Forest, Self::Metal, Self::Gold, Self::Oil];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepositDef {
    pub kind: Deposit,
    pub resource: Resource,
    /// Isi satu petak.
    pub amount: i32,
    /// Batuan menghalangi jalan sampai habis ditambang.
    pub blocks: bool,
}

/// Ukuran peta `PETA-1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSize {
    pub id: String,
    pub size: u16,
    pub players: u8,
}

impl MapSize {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        in_range(&self.id, "size", self.size.into(), 64, 256)?;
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
    },
    Deposit {
        deposit: Deposit,
        per_10k: i32,
        cells: (u16, u16),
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
    pub clusters: Vec<Cluster>,
    pub neutral: Vec<Neutral>,
}

impl MapKind {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        in_range(&self.id, "start_distance", self.start_distance, 300, 850)?;
        in_range(&self.id, "clear_radius", self.clear_radius, 10, 40)?;
        self.clusters.iter().try_for_each(|cluster| in_range(&self.id, "cells", cluster.cells.into(), 1, 200))
    }
}
