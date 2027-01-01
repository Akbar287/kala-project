//! Bentuk resep di `assets/art/`.

use crate::ArtError;
use kala_data::PlayerLook;
use serde::Deserialize;

pub type Vec3 = [f32; 3];

/// Bentuk dasar. Semuanya bersisi rata, jadi gayanya selalu low-poly (`SENI-1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Form {
    Box,
    /// Tabung, atau kerucut kalau `taper` 0.
    Round,
    /// Atap pelana dengan bubungan searah z. `taper` memendekkan bubungannya.
    Roof,
    /// Atap pelana dengan bubungan melengkung, kedua ujungnya naik. `taper` memendekkan tepi bawahnya.
    Saddle,
    Ball,
}

/// Bentuk pengganti atap pelana di resep dasar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
pub enum Crown {
    #[default]
    Gable,
    Flat,
    Saddle,
    /// Limasan bersusun sekian tingkat.
    Tiers(u8),
    /// Tenda bundar. Dinding di bawahnya ikut menjadi bundar.
    Ger,
}

const fn one() -> f32 {
    1.0
}

const fn six() -> u8 {
    6
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub form: Form,
    /// Tengah sisi bawah, dalam petak. Sumbu y ke atas, muka ke arah z positif, kanan ke x negatif.
    pub at: Vec3,
    pub size: Vec3,
    /// Putaran x, y, z dalam derajat, berporos di tengah bentuk.
    #[serde(default)]
    pub turn: Vec3,
    /// Ukuran sisi atas dibagi sisi bawah.
    #[serde(default = "one")]
    pub taper: f32,
    #[serde(default = "six")]
    pub sides: u8,
    /// Nama warna di `palette.ron`, atau `team` dan `team-dark`, atau `mark` untuk panji.
    pub paint: String,
    #[serde(default)]
    pub bone: String,
    /// Hilang di tingkat detail kedua.
    #[serde(default)]
    pub fine: bool,
    /// Ditambah kembarannya di sisi seberang, dengan tulang `.R` dan `.L` yang ditukar.
    #[serde(default)]
    pub mirror: bool,
    /// Diulang sekian kali dengan geseran ini.
    #[serde(default)]
    pub repeat: Option<(u8, Vec3)>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bone {
    pub id: String,
    #[serde(default)]
    pub parent: String,
    /// Letak sendinya saat rangka berdiri tegak.
    pub at: Vec3,
}

/// Gerak satu tulang. Waktunya 0 sampai 1 sepanjang klip.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub bone: String,
    /// Putaran dalam derajat.
    #[serde(default)]
    pub turn: Vec<(f32, Vec3)>,
    /// Geseran dalam petak.
    #[serde(default)]
    pub shift: Vec<(f32, Vec3)>,
    /// Putaran tetap di sumbu x selama satu klip, dalam derajat. Untuk roda.
    #[serde(default)]
    pub spin: f32,
    /// Putaran tetap di sumbu x, y, z selama satu klip, dalam derajat. Untuk baling-baling.
    #[serde(default)]
    pub whirl: Vec3,
    /// Memakai gerak tulang lain di klip ini, digeser sekian bagian klip.
    #[serde(default)]
    pub like: Option<(String, f32)>,
    /// Bagian ini tidak tampak selama klip ini, misalnya buih kapal yang diam.
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipRecipe {
    pub seconds: f32,
    #[serde(default)]
    pub once: bool,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    pub id: String,
    /// Jarak satu siklus langkah saat berjalan dan berlari, dalam petak.
    #[serde(default)]
    pub stride: [f32; 2],
    /// Tinggi terbang dan jari-jari putaran saat menunggu, dalam petak.
    #[serde(default)]
    pub flight: [f32; 2],
    /// Rangka yang disalin, dengan beberapa sendi dipindah.
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub moved: Vec<(String, Vec3)>,
    #[serde(default)]
    pub bones: Vec<Bone>,
    /// Pose yang dipakai semua klip untuk tulang yang tidak disebut klip itu.
    #[serde(default)]
    pub rest: Vec<(String, Vec3)>,
    /// Urutannya mengikuti `Clip` di `kala_data`.
    #[serde(default)]
    pub clips: Vec<ClipRecipe>,
    /// Tulang rangka salinan yang tidak ikut bergerak saat diam, berjalan, dan berlari. Untuk tangan
    /// yang memegang senapan.
    #[serde(default)]
    pub still: Vec<String>,
    /// Klip rangka salinan yang diganti, menurut nomornya.
    #[serde(default)]
    pub swap: Vec<(usize, ClipRecipe)>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub shapes: Vec<Shape>,
}

/// Model unit: rangka dan bagian-bagiannya. Awalan nama bagian adalah lapisannya (`SENI-4`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitRecipe {
    /// Sama dengan `id` di `assets/data/units.ron`.
    pub id: String,
    pub rig: String,
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StillRecipe {
    pub id: String,
    pub shapes: Vec<Shape>,
    /// Nomor gaya resep ini di `styles.ron`, untuk bangunan yang baru terbuka belakangan.
    #[serde(default)]
    pub style: usize,
    /// Bentuk sendiri untuk gaya tertentu. Gaya lain diturunkan dari yang terdekat sebelumnya.
    #[serde(default)]
    pub later: Vec<(usize, Vec<Shape>)>,
    /// Rupanya sama di semua zaman, misalnya reruntuhan.
    #[serde(default)]
    pub timeless: bool,
}

/// Satu gaya bangunan (`ZMN-3`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    /// Zaman pertama yang memakainya.
    pub age: u8,
    /// Warna lama dan penggantinya.
    #[serde(default)]
    pub paints: Vec<(String, String)>,
    /// Bahan atap yang bentuknya ikut berubah.
    #[serde(default)]
    pub roofs: Vec<String>,
    /// Tinggi atap dibanding resepnya.
    #[serde(default = "one")]
    pub pitch: f32,
    #[serde(default)]
    pub crown: Crown,
    /// Atap untuk bangunan besar, kalau berbeda.
    #[serde(default)]
    pub hall: Option<Crown>,
    /// Warna kain tenda bundar, kalau berbeda dari atap lain.
    #[serde(default)]
    pub tent: String,
    /// Tinggi tiang rumah panggung, dalam petak.
    #[serde(default)]
    pub stilts: f32,
    /// Hiasan di puncak setiap atap, diukur dari puncaknya.
    #[serde(default)]
    pub finials: Vec<Shape>,
    /// Bahan dinding yang diberi jendela.
    #[serde(default)]
    pub walls: Vec<String>,
    #[serde(default)]
    pub window: String,
    #[serde(default = "one")]
    pub spacing: f32,
    /// Jendela menerus mengelilingi dinding.
    #[serde(default)]
    pub band: bool,
    /// Benda di atas atap terbesar. Letak x dan z dalam bagian setengah atap.
    #[serde(default)]
    pub extras: Vec<Shape>,
}

impl Style {
    /// Gaya kit di atas gaya umum zaman yang sama (`BGS-17`). Yang tidak disebut kit mengikuti gaya umum.
    pub fn over(&self, general: &Self) -> Self {
        let both = |own: &[String], other: &[String]| own.iter().chain(other).cloned().collect();
        let own_walls = !self.walls.is_empty();
        Self {
            age: self.age,
            paints: self.paints.iter().chain(&general.paints).cloned().collect(),
            roofs: both(&self.roofs, &general.roofs),
            pitch: self.pitch,
            crown: self.crown,
            hall: self.hall,
            tent: self.tent.clone(),
            stilts: self.stilts,
            finials: self.finials.clone(),
            walls: if own_walls { self.walls.clone() } else { general.walls.clone() },
            window: if own_walls { self.window.clone() } else { general.window.clone() },
            spacing: if own_walls { self.spacing } else { general.spacing },
            band: if own_walls { self.band } else { general.band },
            extras: self.extras.clone(),
        }
    }

    pub fn roofed(&self, paint: &str) -> bool {
        self.roofs.iter().any(|known| known == paint)
    }
}

/// Satu kit budaya (`BGS-17`), di `assets/art/kits/`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitRecipe {
    /// Urut zaman. Zaman sebelum yang pertama memakai bangunan umum.
    pub styles: Vec<Style>,
    /// Bangunan dengan bentuk sendiri. `style` dan `later` menunjuk gaya kit ini.
    #[serde(default)]
    pub buildings: Vec<StillRecipe>,
    /// Hiasan di sekitar panji (`BGS-16`), diukur dari tengah panji dengan lebar panji sebagai satuan.
    #[serde(default)]
    pub banner: Vec<Shape>,
    /// Bagian badan yang dipakai beberapa bangsa di kit ini.
    #[serde(default)]
    pub parts: Vec<Part>,
}

/// Rupa khas satu bangsa, di `assets/art/nations/`. Rangka dan susunan unitnya ada di data bangsanya.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NationRecipe {
    pub parts: Vec<Part>,
    /// Landmark dan bangunan pengganti. `style` dan `later` menunjuk gaya kitnya.
    pub buildings: Vec<StillRecipe>,
    pub goods: Vec<StillRecipe>,
    /// Bendera resmi di bidang selebar 1 petak, tengahnya di titik nol.
    pub flag: Vec<Shape>,
}

/// Semua resep seni.
#[derive(Debug, Clone)]
pub struct Recipes {
    pub palette: Vec<(String, u32)>,
    pub players: Vec<PlayerLook>,
    pub neutral: PlayerLook,
    pub rogue: PlayerLook,
    pub rigs: Vec<Rig>,
    pub parts: Vec<Part>,
    pub units: Vec<UnitRecipe>,
    pub buildings: Vec<StillRecipe>,
    pub props: Vec<StillRecipe>,
    pub styles: Vec<Style>,
    /// Benda kecil yang hanya tampil sebagai ikon.
    pub icons: Vec<StillRecipe>,
    /// Barang langka, dipakai untuk model di peta dan ikonnya (`EKO-11`).
    pub goods: Vec<StillRecipe>,
}

impl Rig {
    pub fn bone(&self, id: &str) -> Option<usize> {
        self.bones.iter().position(|bone| bone.id == id)
    }
}

/// Mengisi rangka yang disalin dari rangka lain.
pub fn derive(rigs: Vec<Rig>) -> Result<Vec<Rig>, ArtError> {
    let mut done: Vec<Rig> = Vec::with_capacity(rigs.len());
    for mut rig in rigs {
        if !rig.base.is_empty() {
            let base = done.iter().find(|known| known.id == rig.base);
            let base = base.ok_or_else(|| ArtError::new(&rig.id, format!("rangka {} belum ada", rig.base)))?;
            let own = std::mem::take(&mut rig.rest);
            (rig.bones, rig.rest, rig.clips) = (base.bones.clone(), base.rest.clone(), base.clips.clone());
            rig.rest.retain(|(bone, _)| own.iter().all(|(other, _)| other != bone));
            rig.rest.extend(own);
            rig.stride = base.stride;
            for clip in rig.clips.iter_mut().take(3) {
                clip.tracks.retain(|track| !rig.still.contains(&track.bone));
            }
            for (index, clip) in &rig.swap {
                let slot = rig.clips.get_mut(*index);
                *slot.ok_or_else(|| ArtError::new(&rig.id, format!("klip {index} tidak ada")))? = clip.clone();
            }
        }
        for (id, at) in &rig.moved {
            let bone = rig.bones.iter_mut().find(|bone| bone.id == *id);
            bone.ok_or_else(|| ArtError::new(&rig.id, format!("tulang {id} tidak ada")))?.at = *at;
        }
        done.push(rig);
    }
    Ok(done)
}
