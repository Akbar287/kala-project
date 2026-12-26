//! Generator seni Kala (`SENI-3`): membaca resep di `assets/art/` dan menghasilkan model, animasi,
//! gambar datar, dan ikon. Tidak ada model buatan tangan dan tidak ada aset dari luar.

mod math;
mod mesh;
mod png;
mod raster;
mod recipe;
mod rig;
mod style;

use kala_data::{
    ArtPack, BuildingKind, Clip, GameData, Image, ModelArt, POSE_TEXELS, PlayerLook, SHEET_COLOURS, SPRITE_CENTER,
    SPRITE_POSES, SPRITE_SPAN, SPRITE_TURNS, SPRITES_PER_ROW, UnitClass,
};
use math::{Mat, half};
use mesh::{Faces, MARK, PLAIN, Paint, TEAM};
use raster::{Shot, draw};
pub use recipe::Recipes;
use recipe::{Rig, Shape, StillRecipe, Vec3};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;

/// Berkas resep yang dibaca dari `assets/art/`.
pub const FILES: [&str; 10] = [
    "palette.ron",
    "players.ron",
    "rigs.ron",
    "parts.ron",
    "units.ron",
    "buildings.ron",
    "props.ron",
    "icons.ron",
    "styles.ron",
    "goods.ron",
];

/// Batas segitiga per tingkat detail (`SENI-8`).
const TRIANGLES: [usize; 2] = [900, 300];
/// Bagian permukaan unit yang wajib memakai warna pemain, dalam persen (`SENI-2`).
const TEAM_SHARE: f32 = 15.0;
/// Tinggi alas barang langka, dalam petak.
const GOOD_BASE: f32 = 0.13;
const SPRITE_SIZE: u16 = 40;
const ICON_SIZE: u16 = 96;
const ICON_COLUMNS: u16 = 16;
/// Kemiringan kamera permainan, dalam derajat. Sama dengan `PITCH` di renderer.
const GAME_PITCH: f32 = 54.4;

#[derive(Debug, Clone, thiserror::Error)]
#[error("assets/art/ {item}: {problem}")]
pub struct ArtError {
    item: String,
    problem: String,
}

impl ArtError {
    fn new(item: &str, problem: impl Into<String>) -> Self {
        Self { item: item.into(), problem: problem.into() }
    }
}

/// Membaca semua resep. `read` mengembalikan isi satu berkas.
pub fn load<E: From<ArtError>>(mut read: impl FnMut(&str) -> Result<String, E>) -> Result<Recipes, E> {
    let mut texts = Vec::new();
    for file in FILES {
        texts.push(read(file)?);
    }
    let mut players: Vec<PlayerLook> = parse(FILES[1], &texts[1])?;
    let neutral = players.pop().filter(|look| look.id == "neutral");
    Ok(Recipes {
        palette: parse(FILES[0], &texts[0])?,
        neutral: neutral.ok_or_else(|| ArtError::new(FILES[1], "pihak netral harus ditulis terakhir"))?,
        players,
        rigs: recipe::derive(parse(FILES[2], &texts[2])?)?,
        parts: parse(FILES[3], &texts[3])?,
        units: parse(FILES[4], &texts[4])?,
        buildings: parse(FILES[5], &texts[5])?,
        props: parse(FILES[6], &texts[6])?,
        icons: parse(FILES[7], &texts[7])?,
        styles: parse(FILES[8], &texts[8])?,
        goods: parse(FILES[9], &texts[9])?,
    })
}

fn parse<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, ArtError> {
    let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    options.from_str(text).map_err(|error| ArtError::new(file, error.to_string()))
}

impl Recipes {
    fn paint(&self, name: &str) -> Result<Paint, ArtError> {
        // Warna pemain dikalikan di shader, jadi di sini hanya terang gelapnya.
        let mark = match name {
            "team" => return Ok(Paint { rgb: [255; 3], mark: TEAM }),
            "team-dark" => return Ok(Paint { rgb: [176; 3], mark: TEAM }),
            "mark" => MARK,
            _ => PLAIN,
        };
        if mark == MARK {
            return Ok(Paint { rgb: [120; 3], mark });
        }
        let found = self.palette.iter().find(|(known, _)| known == name);
        let (_, hex) = found.ok_or_else(|| ArtError::new("palette.ron", format!("warna {name} tidak ada")))?;
        Ok(Paint { rgb: [(hex >> 16) as u8, (hex >> 8) as u8, *hex as u8], mark })
    }

    fn faces<'a>(
        &self,
        id: &str,
        shapes: impl Iterator<Item = &'a Shape>,
        rig: Option<&Rig>,
        coarse: bool,
    ) -> Result<Faces, ArtError> {
        let bone = |name: &str| match rig {
            Some(rig) => {
                let found = rig.bone(if name.is_empty() { "root" } else { name });
                found.map(|bone| bone as u8).ok_or_else(|| ArtError::new(id, format!("tulang {name} tidak ada")))
            }
            None => Ok(0),
        };
        let mut faces = Faces::default();
        for shape in shapes {
            faces.add(shape, coarse, &bone, &|name| self.paint(name))?;
        }
        Ok(faces)
    }

    fn model<'a>(
        &self,
        id: String,
        shapes: impl Iterator<Item = &'a Shape> + Clone,
        rig: Option<(u8, &Rig)>,
    ) -> Result<(ModelArt, Faces), ArtError> {
        let mut meshes = Vec::new();
        for (level, limit) in TRIANGLES.into_iter().enumerate() {
            let rig = rig.map(|(_, rig)| rig);
            let mut faces = self.faces(&id, shapes.clone(), rig, level == 1)?;
            if level == 1 && faces.triangles() > limit {
                // Dari jauh, bentuk terkecil yang pertama hilang dari pandangan.
                let mut kept: Vec<&Shape> = shapes.clone().filter(|shape| !shape.fine).collect();
                let area = |[x, y, z]: Vec3| x * y + y * z + z * x;
                while faces.triangles() > limit && kept.len() > 1 {
                    let least = (0..kept.len()).min_by(|a, b| area(kept[*a].size).total_cmp(&area(kept[*b].size)));
                    kept.remove(least.expect("daftar berisi"));
                    faces = self.faces(&id, kept.iter().copied(), rig, true)?;
                }
            }
            let count = faces.triangles();
            if count == 0 || count > limit {
                return Err(ArtError::new(&id, format!("tingkat {level} punya {count} segitiga, batasnya {limit}")));
            }
            meshes.push(faces);
        }
        let (height, radius) = meshes[0].extent();
        let art = ModelArt {
            id,
            skeleton: rig.map(|(index, _)| index),
            height: (height * 1000.0) as u16,
            radius: (radius * 1000.0) as u16,
            meshes: [meshes[0].pack(), meshes[1].pack()],
            sprite: None,
            span: 0,
        };
        Ok((art, meshes.swap_remove(0)))
    }

    /// Semua resep yang melewati batas, sekaligus. `build` berhenti di masalah pertama.
    pub fn problems(&self, data: &GameData) -> Vec<ArtError> {
        let mut found = Vec::new();
        for unit in data.units.iter().filter(|unit| data.appears(unit)) {
            let Some(recipe) = self.units.iter().find(|recipe| recipe.id == unit.id) else {
                found.push(ArtError::new(&unit.id, "unit ini belum punya resep"));
                continue;
            };
            let rig = self.rigs.iter().find(|rig| rig.id == recipe.rig);
            let made = self
                .layers(&recipe.id, &recipe.parts)
                .and_then(|shapes| self.model(unit.id.clone(), shapes.iter().copied(), rig.map(|rig| (0, rig))));
            match made {
                Ok((_, faces)) if faces.team_share() < TEAM_SHARE => {
                    let share = faces.team_share();
                    found.push(ArtError::new(&unit.id, format!("hanya {share:.0}% berwarna pemain")));
                }
                Ok(_) => {}
                Err(error) => found.push(error),
            }
        }
        for recipe in &self.buildings {
            for (style, shapes) in self.styled(recipe).into_iter().flatten() {
                found.extend(self.model(format!("{} gaya {style}", recipe.id), shapes.iter(), None).err());
            }
        }
        for recipe in self.props.iter().chain(&self.icons) {
            found.extend(self.model(recipe.id.clone(), recipe.shapes.iter(), None).err());
        }
        for recipe in &self.goods {
            found.extend(self.model(recipe.id.clone(), self.on_base(recipe).iter(), None).err());
        }
        found
    }

    /// Membuat paket seni lengkap untuk semua yang bisa muncul di permainan.
    pub fn build(&self, data: &GameData) -> Result<ArtPack, ArtError> {
        // Baris pertama tidak mengubah apa pun.
        let still: Vec<u16> = Mat::ONE.0.iter().flatten().map(|value| half(*value)).collect();
        let mut poses: Vec<u16> = still.iter().copied().cycle().take(POSE_TEXELS * 4).collect();
        let mut skeletons = Vec::new();
        for rig in &self.rigs {
            skeletons.push(rig.bake(&mut poses)?);
        }
        let mut models = Vec::new();
        let mut icons: Vec<(String, Vec<u8>)> = Vec::new();
        let mut sprites = Vec::new();
        for unit in data.units.iter().filter(|unit| data.appears(unit)) {
            let recipe = self.units.iter().find(|recipe| recipe.id == unit.id);
            let recipe = recipe.ok_or_else(|| ArtError::new(&unit.id, "unit ini belum punya resep"))?;
            let index = self.rigs.iter().position(|rig| rig.id == recipe.rig);
            let index = index.ok_or_else(|| ArtError::new(&unit.id, format!("rangka {} tidak ada", recipe.rig)))?;
            let rig = &self.rigs[index];
            let shapes = self.layers(&recipe.id, &recipe.parts)?;
            let id = format!("unit-{}", unit.id);
            let (mut art, faces) = self.model(id.clone(), shapes.iter().copied(), Some((index as u8, rig)))?;
            if faces.team_share() < TEAM_SHARE {
                let share = faces.team_share();
                return Err(ArtError::new(&id, format!("hanya {share:.0}% berwarna pemain, minimal {TEAM_SHARE:.0}%")));
            }
            art.sprite = Some((sprites.len() / (SPRITE_TURNS * SPRITE_POSES)) as u16);
            // Kapal dan pesawat jauh lebih besar daripada prajurit.
            let span = SPRITE_SPAN.max(faces.extent().1 * 2.2);
            art.span = (span * 1000.0) as u16;
            let center = [0.0, SPRITE_CENTER * span / SPRITE_SPAN, 0.0];
            for (clip, time) in [(0, 0.0), (1, 0.0)] {
                let pose = rig.pose(&rig.clips[clip], time);
                for turn in 0..SPRITE_TURNS {
                    let yaw = 360.0 * turn as f32 / SPRITE_TURNS as f32;
                    let shot = Shot { yaw, pitch: GAME_PITCH, center, span };
                    sprites.push(draw(&faces, &pose, &shot, SPRITE_SIZE.into()));
                }
            }
            // Potret memakai pose siaga dari samping depan.
            let pose = rig.pose(&rig.clips[0], 0.0);
            let pitch = if unit.class == UnitClass::Sge { 26.0 } else { 14.0 };
            let shot = Shot::framed(&faces, &pose, 32.0, pitch, 1.06);
            icons.push((id, draw(&faces, &pose, &shot, ICON_SIZE.into())));
            models.push(art);
        }
        for kind in BuildingKind::ALL {
            let recipe = self.buildings.iter().find(|recipe| recipe.id == kind.id());
            let recipe = recipe.ok_or_else(|| ArtError::new(kind.id(), "bangunan ini belum punya resep"))?;
            for (style, shapes) in self.styled(recipe)? {
                let id = kala_data::building_model(kind, style);
                let (art, faces) = self.model(id.clone(), shapes.iter(), None)?;
                let shot = Shot::framed(&faces, &[], 38.0, 30.0, 1.06);
                icons.push((id, draw(&faces, &[], &shot, ICON_SIZE.into())));
                models.push(art);
            }
        }
        // Barang langka berdiri di atas alas yang sama. Ikonnya tanpa alas (`EKO-11`).
        for good in &data.goods {
            let recipe = self.goods.iter().find(|recipe| recipe.id == good.id);
            let recipe = recipe.ok_or_else(|| ArtError::new(&good.id, "barang langka ini belum punya resep"))?;
            let id = format!("good-{}", good.id);
            models.push(self.model(id.clone(), self.on_base(recipe).iter(), None)?.0);
            let faces = self.faces(&id, recipe.shapes.iter(), None, false)?;
            icons.push((id, draw(&faces, &[], &Shot::framed(&faces, &[], 30.0, 24.0, 1.08), ICON_SIZE.into())));
        }
        for recipe in &self.props {
            models.push(self.model(format!("prop-{}", recipe.id), recipe.shapes.iter(), None)?.0);
        }
        for recipe in &self.icons {
            let faces = self.faces(&recipe.id, recipe.shapes.iter(), None, false)?;
            let shot = Shot::framed(&faces, &[], 30.0, 24.0, 1.08);
            icons.push((recipe.id.clone(), draw(&faces, &[], &shot, ICON_SIZE.into())));
        }
        let needed = data.techs.iter().filter(|tech| tech.offered).map(|tech| format!("tech-{}", tech.id));
        let ages = data.ages.iter().take(data.max_age.into()).map(|age| format!("age-{}", age.id));
        let goods = kala_data::Resource::ALL.map(|good| good.id().to_owned());
        if let Some(missing) =
            needed.chain(ages).chain(goods).find(|wanted| !icons.iter().any(|(name, _)| name == wanted))
        {
            return Err(ArtError::new("icons.ron", format!("ikon {missing} belum ada")));
        }
        sprites.chunks_mut(SPRITE_TURNS * SPRITE_POSES).for_each(limit_colours);
        icons.iter_mut().for_each(|(_, cell)| limit_colours(std::slice::from_mut(cell)));
        Ok(ArtPack {
            skeletons,
            poses,
            models,
            sprites: sheet(SPRITE_SIZE, (SPRITE_TURNS * SPRITE_POSES * SPRITES_PER_ROW) as u16, &sprites),
            icons: sheet(ICON_SIZE, ICON_COLUMNS, &icons.iter().map(|(_, cell)| cell.clone()).collect::<Vec<_>>()),
            icon_names: icons.into_iter().map(|(name, _)| name).collect(),
            players: self.players.clone(),
            neutral: self.neutral.clone(),
            styles: self.styles.iter().map(|style| style.age).collect(),
        })
    }

    /// Barang langka di atas alasnya di peta.
    fn on_base(&self, good: &StillRecipe) -> Vec<Shape> {
        let base = self.buildings.iter().find(|recipe| recipe.id == BuildingKind::RareGood.id());
        let mut shapes = base.map(|recipe| recipe.shapes.clone()).unwrap_or_default();
        shapes.extend(good.shapes.iter().cloned().map(|mut shape| {
            shape.at[1] += GOOD_BASE;
            shape
        }));
        shapes
    }

    /// Semua gaya satu bangunan, mulai dari gaya resepnya (`ZMN-3`).
    fn styled(&self, recipe: &StillRecipe) -> Result<Vec<(usize, Vec<Shape>)>, ArtError> {
        if recipe.style >= self.styles.len() {
            return Err(ArtError::new(&recipe.id, format!("gaya {} tidak ada", recipe.style)));
        }
        // Bentuk yang ditulis sendiri untuk satu gaya tetap mendapat jendela gaya itu.
        let glazed = |shapes: &[Shape], index: usize| {
            let mut shapes = shapes.to_vec();
            shapes.extend(style::windows(&shapes, &self.styles[index]));
            shapes
        };
        let mut out = vec![(recipe.style, glazed(&recipe.shapes, recipe.style))];
        if recipe.timeless {
            return Ok(out);
        }
        let mut base = &recipe.shapes;
        for (index, style) in self.styles.iter().enumerate().skip(recipe.style + 1) {
            let own = recipe.later.iter().find(|(wanted, _)| *wanted == index);
            if let Some((_, shapes)) = own {
                base = shapes;
                out.push((index, glazed(shapes, index)));
            } else {
                out.push((index, style::restyle(base, style)));
            }
        }
        Ok(out)
    }

    /// Bentuk semua bagian unit. Satu lapisan hanya boleh diisi satu bagian (`SENI-4`).
    fn layers(&self, unit: &str, parts: &[String]) -> Result<Vec<&Shape>, ArtError> {
        let mut shapes = Vec::new();
        let mut used: Vec<&str> = Vec::new();
        for name in parts {
            let layer = name.split('-').next().unwrap_or(name);
            if used.contains(&layer) {
                return Err(ArtError::new(unit, format!("lapisan {layer} diisi dua kali")));
            }
            used.push(layer);
            let part = self.parts.iter().find(|part| part.id == *name);
            shapes.extend(&part.ok_or_else(|| ArtError::new(unit, format!("bagian {name} tidak ada")))?.shapes);
        }
        Ok(shapes)
    }
}

/// Mengurangi warna satu kelompok gambar sampai muat di satu palet (`SENI-9`).
fn limit_colours(cells: &mut [Vec<u8>]) {
    let mut step = 1;
    loop {
        let mut counts: BTreeMap<[u8; 4], usize> = BTreeMap::new();
        for pixel in cells.iter().flat_map(|cell| cell.as_chunks::<4>().0) {
            *counts.entry(*pixel).or_default() += 1;
        }
        counts.remove(&[0; 4]);
        if counts.len() <= SHEET_COLOURS {
            return;
        }
        // Sekali dibulatkan halus, lalu warna yang jarang ikut warna terdekat yang sering dipakai.
        let mut common: Vec<([u8; 4], usize)> = counts.into_iter().collect();
        common.sort_by_key(|(colour, count)| (std::cmp::Reverse(*count), *colour));
        common.truncate(SHEET_COLOURS);
        for pixel in cells.iter_mut().flat_map(|cell| cell.as_chunks_mut::<4>().0) {
            if pixel[3] == 0 {
                continue;
            }
            if step == 1 {
                (0..3).for_each(|channel| pixel[channel] = (pixel[channel] & !3) | 2);
                continue;
            }
            let distance = |colour: &[u8; 4]| {
                let part = |channel: usize| i32::from(colour[channel]) - i32::from(pixel[channel]);
                (0..3).map(|channel| part(channel) * part(channel)).sum::<i32>()
            };
            let same_kind = common.iter().filter(|(colour, _)| colour[3] == pixel[3]);
            if let Some((colour, _)) = same_kind.min_by_key(|(colour, _)| distance(colour)) {
                *pixel = *colour;
            }
        }
        step += 1;
    }
}

fn sheet(cell: u16, columns: u16, cells: &[Vec<u8>]) -> Image {
    let mut image = Image::blank(cell, columns, (cells.len() as u16).div_ceil(columns));
    cells.iter().enumerate().for_each(|(index, cell)| image.put(index, cell));
    image
}

/// Gambar PNG untuk dilihat manusia, dengan warna pemain yang diberikan di atas latar polos.
#[must_use]
pub fn preview(image: &Image, team: u32) -> Vec<u8> {
    let tint = [(team >> 16) & 0xff, (team >> 8) & 0xff, team & 0xff];
    let pixels = image.pixels.as_chunks::<4>().0.iter().flat_map(|[r, g, b, alpha]| match alpha {
        0 => [74, 84, 58, 255],
        255 => {
            let part = |value: u8, tint: u32| (u32::from(value) * tint / 255) as u8;
            [part(*r, tint[0]), part(*g, tint[1]), part(*b, tint[2]), 255]
        }
        _ => [*r, *g, *b, 255],
    });
    png::encode(image.width(), image.height(), &pixels.collect::<Vec<u8>>())
}

/// Semua unit dalam pose diam dan menyerang, bersebelahan, untuk membandingkan siluetnya.
pub fn unit_gallery(recipes: &Recipes, cell: u16) -> Result<Image, ArtError> {
    let mut cells = Vec::new();
    for recipe in &recipes.units {
        let rig = recipes.rigs.iter().find(|rig| rig.id == recipe.rig);
        let rig = rig.ok_or_else(|| ArtError::new(&recipe.id, "rangkanya tidak ada"))?;
        let shapes = recipes.layers(&recipe.id, &recipe.parts)?;
        let faces = recipes.faces(&recipe.id, shapes.into_iter(), Some(rig), false)?;
        let clips = [rig.clips.first(), rig.clips.get(Clip::Shoot as usize)];
        cells.extend(clips.into_iter().flatten().map(|clip| {
            let shot = Shot { yaw: 48.0, pitch: 24.0, center: [0.0, 0.85, 0.0], span: 3.0 };
            draw(&faces, &rig.pose(clip, 0.0), &shot, cell.into())
        }));
    }
    Ok(sheet(cell, 12, &cells))
}

/// Tiap bangunan dalam semua gayanya, satu baris empat gaya. Gaya yang belum ada dikosongkan.
pub fn building_gallery(recipes: &Recipes, cell: u16) -> Result<Image, ArtError> {
    let mut cells = Vec::new();
    for recipe in &recipes.buildings {
        let styled = recipes.styled(recipe)?;
        for style in 0..recipes.styles.len() {
            let Some((_, shapes)) = styled.iter().find(|(known, _)| *known == style) else {
                cells.push(vec![0; usize::from(cell) * usize::from(cell) * 4]);
                continue;
            };
            let faces = recipes.faces(&recipe.id, shapes.iter(), None, false)?;
            cells.push(draw(&faces, &[], &Shot::framed(&faces, &[], 38.0, 30.0, 1.06), cell.into()));
        }
    }
    Ok(sheet(cell, 12, &cells))
}

/// Semua barang langka di atas alasnya.
pub fn good_gallery(recipes: &Recipes, cell: u16) -> Result<Image, ArtError> {
    let draw_one = |recipe: &StillRecipe| {
        let shapes = recipes.on_base(recipe);
        let faces = recipes.faces(&recipe.id, shapes.iter(), None, false)?;
        Ok(draw(&faces, &[], &Shot::framed(&faces, &[], 38.0, 30.0, 1.06), cell.into()))
    };
    Ok(sheet(cell, 6, &recipes.goods.iter().map(draw_one).collect::<Result<Vec<_>, ArtError>>()?))
}

/// Beberapa pose tiap klip satu unit, untuk memeriksa animasi dengan mata.
pub fn film(recipes: &Recipes, unit: &str, columns: u16) -> Result<Image, ArtError> {
    let recipe = recipes.units.iter().find(|recipe| recipe.id == unit);
    let recipe = recipe.ok_or_else(|| ArtError::new(unit, "unit ini belum punya resep"))?;
    let rig = recipes.rigs.iter().find(|rig| rig.id == recipe.rig);
    let rig = rig.ok_or_else(|| ArtError::new(unit, "rangkanya tidak ada"))?;
    let shapes = recipes.layers(unit, &recipe.parts)?;
    let faces = recipes.faces(unit, shapes.into_iter(), Some(rig), false)?;
    let mut cells = Vec::new();
    for clip in &rig.clips {
        for step in 0..columns {
            let time = f32::from(step) / f32::from(if clip.once { columns - 1 } else { columns });
            let shot = Shot { yaw: 55.0, pitch: 22.0, center: [0.0, 0.8, 0.0], span: 3.0 };
            cells.push(draw(&faces, &rig.pose(clip, time), &shot, 110));
        }
    }
    Ok(sheet(110, columns, &cells))
}
