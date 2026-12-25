//! Paket seni yang dibuat `kala_artgen` dan dibaca renderer (`SENI-3`). Semua sudah siap kirim ke GPU.

use crate::{Clip, DataError};
use serde::{Deserialize, Serialize};

/// Tulang per rangka (`SENI-4`).
pub const BONES: usize = 24;
/// Tiap tulang adalah matriks 3×4, disimpan sebagai tiga titik tekstur berisi empat angka setengah
/// presisi.
pub const POSE_TEXELS: usize = BONES * 3;
/// Klip dipanggang pada laju ini (`SENI-7`).
pub const CLIP_FPS: u32 = 12;
/// Byte per titik model: posisi 3×i16 dan tulang, normal 3×i8 dan petak panji, warna dan tandanya.
pub const VERTEX_BYTES: usize = 16;
/// Posisi disimpan sebagai pecahan dari jarak ini, dalam petak.
pub const POSITION_RANGE: f32 = 8.0;
/// Bagian dunia yang masuk satu gambar datar, dalam petak. Tengahnya setinggi `SPRITE_CENTER`.
pub const SPRITE_SPAN: f32 = 3.1;
pub const SPRITE_CENTER: f32 = 0.62;
/// Arah pandang di gambar datar unit.
pub const SPRITE_TURNS: usize = 8;
/// Pose per arah di gambar datar: diam dan melangkah.
pub const SPRITE_POSES: usize = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtPack {
    pub skeletons: Vec<Skeleton>,
    /// Baris pose, masing-masing `POSE_TEXELS × 4` angka setengah presisi. Baris 0 tidak mengubah
    /// apa pun, dipakai model tanpa rangka.
    pub poses: Vec<u16>,
    pub models: Vec<ModelArt>,
    /// Gambar datar unit untuk zoom terjauh (`SENI-8`).
    pub sprites: Image,
    pub icons: Image,
    /// Nama tiap ikon, urut dari kiri atas.
    pub icon_names: Vec<String>,
    pub players: Vec<PlayerLook>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skeleton {
    pub id: String,
    /// Jarak satu siklus langkah saat berjalan dan berlari, dalam petak.
    pub stride: [f32; 2],
    pub clips: [ClipRows; Clip::COUNT],
}

/// Letak satu klip di tekstur pose.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ClipRows {
    pub first: u16,
    pub frames: u16,
    pub loops: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelArt {
    /// `unit-…`, `building-…`, atau `prop-…`.
    pub id: String,
    pub skeleton: Option<u8>,
    /// Seperseribu petak.
    pub height: u16,
    pub radius: u16,
    /// Maksimal 900 dan 300 segitiga (`SENI-8`).
    pub meshes: [MeshArt; 2],
    /// Baris di `ArtPack::sprites`.
    pub sprite: Option<u16>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MeshArt {
    pub vertices: Vec<u8>,
    pub indices: Vec<u16>,
}

/// Kisi gambar persegi. Kanal alfa: 0 kosong, sekitar 160 warna biasa, 255 warna pemain.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Image {
    pub cell: u16,
    pub columns: u16,
    pub rows: u16,
    pub pixels: Vec<u8>,
}

/// Warna pemain dan pola panjinya (`UI-4`): sembilan petak, satu bit per petak.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerLook {
    pub id: String,
    pub colour: u32,
    pub pattern: u16,
}

impl ArtPack {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        postcard::from_bytes(bytes).map_err(DataError::Binary)
    }

    #[must_use]
    pub fn model(&self, id: &str) -> Option<usize> {
        self.models.iter().position(|model| model.id == id)
    }
}

impl Image {
    #[must_use]
    pub const fn width(&self) -> usize {
        self.cell as usize * self.columns as usize
    }

    #[must_use]
    pub const fn height(&self) -> usize {
        self.cell as usize * self.rows as usize
    }

    /// Menempelkan gambar satu petak.
    pub fn put(&mut self, index: usize, cell: &[u8]) {
        let (size, width) = (usize::from(self.cell), self.width());
        let (column, row) = (index % usize::from(self.columns), index / usize::from(self.columns));
        for y in 0..size {
            let from = ((row * size + y) * width + column * size) * 4;
            self.pixels[from..from + size * 4].copy_from_slice(&cell[y * size * 4..][..size * 4]);
        }
    }

    #[must_use]
    pub fn blank(cell: u16, columns: u16, rows: u16) -> Self {
        let pixels = vec![0; usize::from(cell) * usize::from(columns) * usize::from(cell) * usize::from(rows) * 4];
        Self { cell, columns, rows, pixels }
    }
}
