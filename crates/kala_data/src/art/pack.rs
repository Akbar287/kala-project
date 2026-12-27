//! Bentuk paket seni di berkas. Isinya sama persis dengan `ArtPack`, hanya ditulis lebih rapat:
//! gambar memakai palet, titik model ditulis sebagai selisih, lalu semuanya lewat `squeeze`.

use super::{ArtPack, Image, KitArt, MeshArt, ModelArt, POSE_TEXELS, PlayerLook, SPRITE_POSES, SPRITE_TURNS, Skeleton};
use super::{VERTEX_BYTES, squeeze::squeeze, squeeze::unsqueeze};
use crate::DataError;
use serde::{Deserialize, Serialize};

/// Warna terbanyak yang boleh dipakai satu kelompok gambar. Nomor 0 selalu kosong.
pub const SHEET_COLOURS: usize = 255;
const POSE_WIDTH: usize = POSE_TEXELS * 4;

#[derive(Serialize, Deserialize)]
struct Packed {
    skeletons: Vec<Skeleton>,
    poses: Vec<u8>,
    models: Vec<PackedModel>,
    faces: FaceStreams,
    sprites: PackedImage,
    icons: PackedImage,
    icon_names: Vec<String>,
    players: Vec<PlayerLook>,
    neutral: PlayerLook,
    rogue: PlayerLook,
    styles: Vec<u8>,
    kits: Vec<KitArt>,
}

#[derive(Serialize, Deserialize)]
struct PackedModel {
    id: String,
    skeleton: Option<u8>,
    height: u16,
    radius: u16,
    faces: [u16; 2],
    sprite: Option<u16>,
    span: u16,
    flags: Vec<[i16; 4]>,
}

/// Bidang semua model berurutan. Tiap sifat di larik sendiri supaya nilai yang mirip berdekatan.
#[derive(Default, Serialize, Deserialize)]
struct FaceStreams {
    corners: Vec<u8>,
    bones: Vec<u8>,
    normals: Vec<u8>,
    cells: Vec<u8>,
    paints: Vec<u8>,
    palette: Vec<[u8; 4]>,
    /// Selisih letak tiap sudut dari sudut sebelumnya.
    places: Vec<i16>,
}

#[derive(Serialize, Deserialize)]
struct PackedImage {
    cell: u16,
    columns: u16,
    rows: u16,
    /// Petak per palet.
    group: u16,
    palettes: Vec<Vec<[u8; 4]>>,
    pixels: Vec<u8>,
}

impl ArtPack {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut faces = FaceStreams::default();
        let models = self.models.iter().map(|model| PackedModel {
            id: model.id.clone(),
            skeleton: model.skeleton,
            height: model.height,
            radius: model.radius,
            faces: model.meshes.each_ref().map(|mesh| faces.push(mesh)),
            sprite: model.sprite,
            span: model.span,
            flags: model.flags.clone(),
        });
        let packed = Packed {
            skeletons: self.skeletons.clone(),
            poses: pack_poses(&self.poses),
            models: models.collect(),
            sprites: PackedImage::new(&self.sprites, SPRITE_TURNS * SPRITE_POSES),
            icons: PackedImage::new(&self.icons, 1),
            faces,
            icon_names: self.icon_names.clone(),
            players: self.players.clone(),
            neutral: self.neutral.clone(),
            rogue: self.rogue.clone(),
            styles: self.styles.clone(),
            kits: self.kits.clone(),
        };
        squeeze(&postcard::to_stdvec(&packed).expect("menulis ke Vec tidak bisa gagal"))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        let packed: Packed = postcard::from_bytes(&unsqueeze(bytes)?).map_err(DataError::Binary)?;
        let mut faces = packed.faces.reader();
        let models = packed.models.into_iter().map(|model| {
            let [near, far] = model.faces;
            Some(ModelArt {
                id: model.id,
                skeleton: model.skeleton,
                height: model.height,
                radius: model.radius,
                meshes: [faces.mesh(near)?, faces.mesh(far)?],
                sprite: model.sprite,
                span: model.span,
                flags: model.flags,
            })
        });
        Ok(Self {
            skeletons: packed.skeletons,
            poses: unpack_poses(&packed.poses),
            models: models.collect::<Option<_>>().ok_or(DataError::Packed)?,
            sprites: packed.sprites.open().ok_or(DataError::Packed)?,
            icons: packed.icons.open().ok_or(DataError::Packed)?,
            icon_names: packed.icon_names,
            players: packed.players,
            neutral: packed.neutral,
            rogue: packed.rogue,
            styles: packed.styles,
            kits: packed.kits,
        })
    }
}

/// Tiap angka pose ditulis sebagai selisih dari baris sebelumnya, urut per kolom. Tulang yang diam
/// menjadi deretan nol.
fn pack_poses(poses: &[u16]) -> Vec<u8> {
    let rows = poses.len() / POSE_WIDTH;
    let mut out = Vec::with_capacity(poses.len() * 2);
    for shift in [8, 0] {
        for column in 0..POSE_WIDTH {
            let mut last = 0_u16;
            for row in 0..rows {
                let value = poses[row * POSE_WIDTH + column];
                out.push((value.wrapping_sub(last) >> shift) as u8);
                last = value;
            }
        }
    }
    out
}

fn unpack_poses(bytes: &[u8]) -> Vec<u16> {
    let (high, low) = bytes.split_at(bytes.len() / 2);
    let rows = high.len() / POSE_WIDTH;
    let mut poses = vec![0; rows * POSE_WIDTH];
    for column in 0..POSE_WIDTH {
        let mut last = 0_u16;
        for row in 0..rows {
            let at = column * rows + row;
            last = last.wrapping_add(u16::from_be_bytes([high[at], low[at]]));
            poses[row * POSE_WIDTH + column] = last;
        }
    }
    poses
}

impl FaceStreams {
    /// Menambah semua bidang satu model. Tiap bidang adalah kipas segitiga dengan titiknya sendiri.
    fn push(&mut self, mesh: &MeshArt) -> u16 {
        let vertices = mesh.vertices.as_chunks::<VERTEX_BYTES>().0;
        let starts = mesh.indices.as_chunks::<3>().0.iter().map(|corners| usize::from(corners[0]));
        let mut starts: Vec<usize> = starts.collect();
        starts.dedup();
        let ends = starts.iter().skip(1).copied().chain([vertices.len()]);
        for (start, end) in starts.iter().zip(ends) {
            let first = &vertices[*start];
            self.corners.push((end - start) as u8);
            self.bones.push(first[6]);
            self.normals.extend(&first[8..11]);
            self.cells.push(first[11]);
            let paint = [first[12], first[13], first[14], first[15]];
            let known = self.palette.iter().position(|known| *known == paint);
            self.paints.push(known.unwrap_or(self.palette.len()) as u8);
            if known.is_none() {
                self.palette.push(paint);
            }
            let mut last = [0_i16; 3];
            for vertex in &vertices[*start..end] {
                for (axis, last) in last.iter_mut().enumerate() {
                    let value = i16::from_le_bytes([vertex[axis * 2], vertex[axis * 2 + 1]]);
                    self.places.push(value.wrapping_sub(*last));
                    *last = value;
                }
            }
        }
        starts.len() as u16
    }

    fn reader(&self) -> FaceReader<'_> {
        FaceReader { streams: self, face: 0, place: 0 }
    }
}

struct FaceReader<'a> {
    streams: &'a FaceStreams,
    face: usize,
    place: usize,
}

impl FaceReader<'_> {
    fn mesh(&mut self, faces: u16) -> Option<MeshArt> {
        let mut mesh = MeshArt::default();
        let mut next = 0_u16;
        for _ in 0..faces {
            let streams = self.streams;
            let corners = u16::from(*streams.corners.get(self.face)?);
            let normal = streams.normals.get(self.face * 3..self.face * 3 + 3)?;
            let paint = streams.palette.get(usize::from(*streams.paints.get(self.face)?))?;
            let (bone, cell) = (*streams.bones.get(self.face)?, *streams.cells.get(self.face)?);
            let mut last = [0_i16; 3];
            for _ in 0..corners {
                for (axis, last) in last.iter_mut().enumerate() {
                    *last = last.wrapping_add(*streams.places.get(self.place + axis)?);
                    mesh.vertices.extend(last.to_le_bytes());
                }
                self.place += 3;
                mesh.vertices.extend([bone, 0]);
                mesh.vertices.extend(normal);
                mesh.vertices.push(cell);
                mesh.vertices.extend(paint);
            }
            for corner in 2..corners {
                mesh.indices.extend([next, next.checked_add(corner - 1)?, next.checked_add(corner)?]);
            }
            next = next.checked_add(corners)?;
            self.face += 1;
        }
        Some(mesh)
    }
}

impl PackedImage {
    fn new(image: &Image, group: usize) -> Self {
        let cells = usize::from(image.columns) * usize::from(image.rows);
        let (mut palettes, mut pixels) = (Vec::new(), Vec::with_capacity(image.pixels.len() / 4));
        for start in (0..cells).step_by(group) {
            let mut palette: Vec<[u8; 4]> = vec![[0; 4]];
            for index in start..(start + group).min(cells) {
                for pixel in image.cell_rows(index).flat_map(|row| image.pixels[row].as_chunks::<4>().0) {
                    let known = palette.iter().position(|known| known == pixel).unwrap_or_else(|| {
                        palette.push(*pixel);
                        palette.len() - 1
                    });
                    debug_assert!(known <= SHEET_COLOURS, "warna gambar belum dibatasi");
                    pixels.push(known as u8);
                }
            }
            palettes.push(palette);
        }
        let Image { cell, columns, rows, .. } = *image;
        Self { cell, columns, rows, group: group as u16, palettes, pixels }
    }

    fn open(self) -> Option<Image> {
        let area = usize::from(self.cell) * usize::from(self.cell);
        let cells = usize::from(self.columns) * usize::from(self.rows);
        if self.pixels.len() != area * cells || self.group == 0 {
            return None;
        }
        let mut image = Image::blank(self.cell, self.columns, self.rows);
        for index in 0..cells {
            let palette = self.palettes.get(index / usize::from(self.group))?;
            let mut from = self.pixels[index * area..][..area].iter();
            for row in image.cell_rows(index) {
                for (pixel, number) in image.pixels[row].as_chunks_mut::<4>().0.iter_mut().zip(&mut from) {
                    *pixel = *palette.get(usize::from(*number))?;
                }
            }
        }
        Some(image)
    }
}
