//! Paket seni yang dibuat `kala_artgen` dan dibaca renderer (`SENI-3`). Semua sudah siap kirim ke GPU.

mod pack;
mod squeeze;

use crate::Clip;
pub use pack::SHEET_COLOURS;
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
/// Bagian dunia yang masuk satu gambar datar, dalam petak. Tengahnya setinggi `SPRITE_CENTER`. Unit
/// besar memakai `ModelArt::span`, dan tingginya ikut membesar.
pub const SPRITE_SPAN: f32 = 3.1;
pub const SPRITE_CENTER: f32 = 0.62;
/// Arah pandang di gambar datar unit.
pub const SPRITE_TURNS: usize = 8;
/// Pose per arah di gambar datar: diam dan melangkah.
pub const SPRITE_POSES: usize = 2;
/// Unit per baris di lembar gambar datar. Dengan ini lembarnya muat di batas 2.048 piksel WebGL2.
pub const SPRITES_PER_ROW: usize = 3;

#[derive(Debug, Clone, PartialEq)]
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
    /// Rupa kota netral dan tempat di alam bebas (`EKO-12`).
    pub neutral: PlayerLook,
    /// Rupa drone yang lepas kendali dan AI Liar (`ZAI-7`, `ZAI-9`).
    pub rogue: PlayerLook,
    /// Zaman pertama tiap gaya bangunan (`ZMN-3`).
    pub styles: Vec<u8>,
    /// Kit budaya di dalam paket ini (`BGS-17`).
    pub kits: Vec<KitArt>,
}

/// Gaya bangunan satu kit budaya. Modelnya bernama `<kit>/building-…`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitArt {
    pub id: String,
    /// Zaman pertama tiap gayanya.
    pub styles: Vec<u8>,
}

/// Nama model dan ikon satu bangunan dalam satu gaya, mulai dari 0.
#[must_use]
pub fn building_model(kind: crate::BuildingKind, style: usize) -> String {
    styled_model(&format!("building-{}", kind.id()), style)
}

/// Nama model bangunan khas dalam satu gaya kitnya.
#[must_use]
pub fn styled_model(id: &str, style: usize) -> String {
    if style == 0 { id.into() } else { format!("{id}-{}", style + 1) }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Skeleton {
    pub id: String,
    /// Jarak satu siklus langkah saat berjalan dan berlari, dalam petak.
    pub stride: [f32; 2],
    /// Tinggi terbang dan jari-jari putaran saat menunggu, dalam petak. Nol untuk yang menapak.
    pub flight: [f32; 2],
    pub clips: [ClipRows; Clip::COUNT],
}

/// Letak satu klip di tekstur pose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipRows {
    pub first: u16,
    pub frames: u16,
    pub loops: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelArt {
    /// `unit-…`, `building-…`, atau `prop-…`.
    pub id: String,
    pub skeleton: Option<u8>,
    /// Seperseribu petak.
    pub height: u16,
    pub radius: u16,
    /// Maksimal 900 dan 300 segitiga (`SENI-8`).
    pub meshes: [MeshArt; 2],
    /// Urutan unit di `ArtPack::sprites`.
    pub sprite: Option<u16>,
    /// Sisi gambar datarnya, dalam seperseribu petak.
    pub span: u16,
    /// Tengah dan lebar tiap panjinya, dalam seperseribu petak. Bendera digambar di sini (`BGS-16`).
    pub flags: Vec<[i16; 4]>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MeshArt {
    pub vertices: Vec<u8>,
    pub indices: Vec<u16>,
}

/// Kisi gambar persegi. Kanal alfa: 0 kosong, sekitar 160 warna biasa, 255 warna pemain.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Image {
    pub cell: u16,
    pub columns: u16,
    pub rows: u16,
    pub pixels: Vec<u8>,
}

/// Warna pemain dan pola panjinya (`UI-4`): sembilan petak, satu bit per petak.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerLook {
    pub id: String,
    pub colour: u32,
    pub pattern: u16,
}

impl ArtPack {
    #[must_use]
    pub fn model(&self, id: &str) -> Option<usize> {
        self.models.iter().position(|model| model.id == id)
    }

    /// Menambah isi paket kit atau bangsa. Rangka dan posenya memakai milik paket ini.
    pub fn join(&mut self, other: Self) {
        let before = self.sprites.rows as usize * SPRITES_PER_ROW;
        self.models.extend(
            other
                .models
                .into_iter()
                .map(|model| ModelArt { sprite: model.sprite.map(|index| index + before as u16), ..model }),
        );
        self.icon_names.resize(usize::from(self.icons.columns) * usize::from(self.icons.rows), String::new());
        self.icon_names.extend(other.icon_names);
        self.sprites.append(&other.sprites);
        self.icons.append(&other.icons);
        self.kits.extend(other.kits);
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

    /// Letak byte tiap baris piksel satu petak.
    fn cell_rows(&self, index: usize) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
        let (size, width) = (usize::from(self.cell), self.width());
        let (column, row) = (index % usize::from(self.columns), index / usize::from(self.columns));
        (0..size).map(move |y| {
            let from = ((row * size + y) * width + column * size) * 4;
            from..from + size * 4
        })
    }

    /// Menempelkan gambar satu petak.
    pub fn put(&mut self, index: usize, cell: &[u8]) {
        for (row, line) in self.cell_rows(index).zip(cell.chunks_exact(usize::from(self.cell) * 4)) {
            self.pixels[row].copy_from_slice(line);
        }
    }

    /// Menyambung gambar lain di bawahnya. Ukuran petak dan jumlah kolomnya harus sama.
    fn append(&mut self, other: &Self) {
        debug_assert_eq!((self.cell, self.columns), (other.cell, other.columns));
        self.rows += other.rows;
        self.pixels.extend_from_slice(&other.pixels);
    }

    #[must_use]
    pub fn blank(cell: u16, columns: u16, rows: u16) -> Self {
        let pixels = vec![0; usize::from(cell) * usize::from(columns) * usize::from(cell) * usize::from(rows) * 4];
        Self { cell, columns, rows, pixels }
    }
}
