//! Rupa tiap kit budaya (`BGS-17`) dan tiap bangsa (`SENI-5`, `SENI-6`). Paketnya terpisah dari paket inti
//! dan hanya dimuat kalau ikut bermain (`TEK-19`).

use crate::recipe::{Form, KitRecipe, NationRecipe, Part, Recipes, Shape, StillRecipe, Style, Vec3};
use crate::style::{plain, restyle};
use crate::{ArtError, Bench, Shot, draw, glazed, sheet};
use kala_data::{ArtPack, BuildingKind, Clip, Image, KitArt, NationDef, building_model, styled_model};

/// Bingkai bendera, dibanding lebar panji yang ditutupinya.
const FLAG_FRAME: Vec3 = [1.1, 0.8, 0.1];

/// Satu bangunan dalam satu gaya kit.
type Styled = (usize, Vec<Shape>);

impl KitRecipe {
    /// Hiasan kit di sekitar setiap panji.
    fn decorated(&self, mut shapes: Vec<Shape>) -> Vec<Shape> {
        let marks: Vec<Shape> = shapes.iter().filter(|shape| shape.paint == "mark").cloned().collect();
        for mark in &marks {
            let (scale, middle) = (mark.size[0], mark.at[1] + mark.size[1] / 2.0);
            let origin = [mark.at[0], middle, mark.at[2]];
            shapes.extend(self.banner.iter().map(|shape| Shape {
                at: std::array::from_fn(|axis| origin[axis] + shape.at[axis] * scale),
                size: shape.size.map(|value| value * scale),
                repeat: shape.repeat.map(|(count, step)| (count, step.map(|value| value * scale))),
                ..shape.clone()
            }));
        }
        shapes
    }
}

impl Recipes {
    /// Gaya umum yang berlaku saat gaya kit ini mulai.
    fn general_style(&self, kit: &Style) -> usize {
        self.styles.iter().rposition(|style| style.age <= kit.age).unwrap_or(0)
    }

    /// Bentuk satu bangunan dalam semua gaya kit. `own` dipakai lebih dulu, lalu resep umumnya.
    fn dressed(&self, kit: &KitRecipe, own: Option<&StillRecipe>, general: Option<&StillRecipe>) -> Vec<Styled> {
        let mut out = Vec::new();
        for (index, style) in kit.styles.iter().enumerate() {
            let wide = self.general_style(style);
            let merged = style.over(&self.styles[wide]);
            let shapes = match own.filter(|own| own.style <= index) {
                Some(own) => {
                    let last = own.later.iter().filter(|(from, _)| *from <= index).max_by_key(|(from, _)| *from);
                    let (from, shapes) = last.map_or((own.style, &own.shapes), |(from, shapes)| (*from, shapes));
                    if from == index {
                        glazed(shapes, &merged)
                    } else if own.timeless {
                        continue;
                    } else {
                        restyle(shapes, &merged)
                    }
                }
                None => {
                    let Some(recipe) = general.filter(|recipe| recipe.style <= wide && !recipe.timeless) else {
                        continue;
                    };
                    let last = recipe.later.iter().filter(|(from, _)| *from <= wide).max_by_key(|(from, _)| *from);
                    let (from, base) = last.map_or((recipe.style, &recipe.shapes), |(from, shapes)| (*from, shapes));
                    if from == wide {
                        // Bentuk yang memang dibuat untuk gaya umum ini: hanya bahannya yang diganti.
                        restyle(&glazed(base, &self.styles[wide]), &Style { window: String::new(), ..style.clone() })
                    } else {
                        restyle(base, &merged)
                    }
                }
            };
            let shapes = kit.decorated(shapes);
            // Rupa yang sama persis dengan bangunan umumnya tidak perlu ditulis dua kali.
            let plain = general.and_then(|recipe| self.styled(recipe).ok()).unwrap_or_default();
            if plain.iter().all(|(known, plain)| *known != wide || *plain != shapes) {
                out.push((index, shapes));
            }
        }
        out
    }

    /// Bangunan umum yang rupanya berbeda di kit ini, dengan nama modelnya.
    fn kit_buildings(&self, id: &str, kit: &KitRecipe) -> Vec<(String, Vec<Shape>)> {
        let mut out = Vec::new();
        for kind in BuildingKind::ALL {
            let find = |list: &[StillRecipe]| list.iter().position(|recipe| recipe.id == kind.id());
            let own = find(&kit.buildings).map(|at| &kit.buildings[at]);
            let general = find(&self.buildings).map(|at| &self.buildings[at]);
            for (index, shapes) in self.dressed(kit, own, general) {
                out.push((format!("{id}/{}", building_model(kind, index)), shapes));
            }
        }
        out
    }

    pub fn build_kit(&self, id: &str, kit: &KitRecipe) -> Result<ArtPack, ArtError> {
        let mut bench = Bench::new(self);
        for (id, shapes) in self.kit_buildings(id, kit) {
            bench.building(id, &shapes)?;
        }
        let styles = kit.styles.iter().map(|style| style.age).collect();
        Ok(ArtPack { kits: vec![KitArt { id: id.into(), styles }], ..bench.pack() })
    }

    /// Landmark dan bangunan pengganti satu bangsa, dengan nama modelnya.
    fn nation_buildings(
        &self,
        nation: &NationDef,
        kit: &KitRecipe,
        recipe: &NationRecipe,
    ) -> Result<Vec<(String, Vec<Shape>)>, ArtError> {
        let landmark = (&nation.landmark.id, &nation.landmark.recipe);
        let others = nation.buildings.iter().map(|it| (&it.id, &it.recipe));
        let mut out = Vec::new();
        for (id, wanted) in [landmark].into_iter().chain(others) {
            let own = recipe.buildings.iter().find(|recipe| recipe.id == *wanted);
            let own = own.ok_or_else(|| ArtError::new(id, format!("resep {wanted} belum ada")))?;
            for (index, shapes) in self.dressed(kit, Some(own), None) {
                out.push((styled_model(id, index), shapes));
            }
        }
        Ok(out)
    }

    pub fn build_nation(
        &self,
        nation: &NationDef,
        kit: &KitRecipe,
        recipe: &NationRecipe,
    ) -> Result<ArtPack, ArtError> {
        let parts: Vec<&Part> = recipe.parts.iter().chain(&kit.parts).collect();
        let mut bench = Bench::new(self);
        for (id, rig, own) in bodies(nation) {
            bench.unit(id.into(), rig, own, &parts, false)?;
        }
        for (id, shapes) in self.nation_buildings(nation, kit, recipe)? {
            bench.building(id, &shapes)?;
        }
        for good in &nation.goods {
            let own = recipe.goods.iter().find(|recipe| recipe.id == good.recipe);
            let own = own.ok_or_else(|| ArtError::new(&good.id, format!("resep {} belum ada", good.recipe)))?;
            bench.good(good.id.clone(), own)?;
        }
        bench.building(format!("flag-{}", nation.code), &framed(&recipe.flag))?;
        Ok(bench.pack())
    }

    /// Semua bangunan satu kit, satu baris per bangunan.
    pub fn kit_gallery(&self, id: &str, kit: &KitRecipe, cell: u16) -> Result<Image, ArtError> {
        let mut cells = Vec::new();
        for kind in BuildingKind::ALL {
            let find = |list: &[StillRecipe]| list.iter().position(|recipe| recipe.id == kind.id());
            let own = find(&kit.buildings).map(|at| &kit.buildings[at]);
            let styled = self.dressed(kit, own, find(&self.buildings).map(|at| &self.buildings[at]));
            if styled.is_empty() {
                continue;
            }
            for style in 0..kit.styles.len() {
                let found = styled.iter().find(|(known, _)| *known == style);
                cells.push(self.portrait(id, found.map(|(_, shapes)| shapes.as_slice()), cell)?);
            }
        }
        Ok(sheet(cell, (kit.styles.len() * 3) as u16, &cells))
    }

    /// Semua isi satu bangsa: unit dan tokoh dalam pose diam dan menyerang, lalu bangunan, benda, dan
    /// benderanya.
    pub fn nation_gallery(
        &self,
        nation: &NationDef,
        kit: &KitRecipe,
        recipe: &NationRecipe,
        cell: u16,
    ) -> Result<Image, ArtError> {
        let parts: Vec<&Part> = recipe.parts.iter().chain(&kit.parts).collect();
        let mut cells = Vec::new();
        for (id, rig, own) in bodies(nation) {
            let rig = self.rigs.iter().find(|known| known.id == rig);
            let rig = rig.ok_or_else(|| ArtError::new(id, "rangkanya tidak ada"))?;
            let faces = self.faces(id, self.layers(id, own, &parts)?.into_iter(), Some(rig), false)?;
            for clip in [rig.clips.first(), rig.clips.get(Clip::Shoot as usize)].into_iter().flatten() {
                let pose = rig.pose(clip, 0.0);
                cells.push(draw(&faces, &pose, &Shot::framed(&faces, &pose, 48.0, 24.0, 1.06), cell.into()));
            }
        }
        for (id, shapes) in self.nation_buildings(nation, kit, recipe)? {
            cells.push(self.portrait(&id, Some(&shapes), cell)?);
        }
        for good in &recipe.goods {
            cells.push(self.portrait(&good.id, Some(&self.on_base(good)), cell)?);
        }
        cells.push(self.portrait("bendera", Some(&framed(&recipe.flag)), cell)?);
        Ok(sheet(cell, 6, &cells))
    }

    fn portrait(&self, id: &str, shapes: Option<&[Shape]>, cell: u16) -> Result<Vec<u8>, ArtError> {
        let Some(shapes) = shapes else { return Ok(vec![0; usize::from(cell) * usize::from(cell) * 4]) };
        let faces = self.faces(id, shapes.iter(), None, false)?;
        Ok(draw(&faces, &[], &Shot::framed(&faces, &[], 38.0, 30.0, 1.06), cell.into()))
    }

    /// Animasi tiap unit dan tokoh satu bangsa.
    pub fn nation_films(
        &self,
        nation: &NationDef,
        kit: &KitRecipe,
        recipe: &NationRecipe,
    ) -> Result<Vec<(String, Image)>, ArtError> {
        let parts: Vec<&Part> = recipe.parts.iter().chain(&kit.parts).collect();
        bodies(nation)
            .map(|(id, rig, own)| Ok((id.into(), self.film_of(id, rig, self.layers(id, own, &parts)?, 8)?)))
            .collect()
    }
}

/// Unit dan tokoh satu bangsa: nama, rangka, lalu bagian badannya.
fn bodies(nation: &NationDef) -> impl Iterator<Item = (&str, &str, &[String])> {
    let units = nation.units.iter().map(|unit| (unit.id.as_str(), unit.rig.as_str(), unit.parts.as_slice()));
    units.chain(nation.heroes.iter().map(|hero| (hero.id.as_str(), hero.rig.as_str(), hero.parts.as_slice())))
}

/// Bendera di dalam bingkai sewarna pemain, supaya pemiliknya tetap terbaca (`BGS-16`, `UI-4`).
fn framed(flag: &[Shape]) -> Vec<Shape> {
    let [width, height, depth] = FLAG_FRAME;
    let frame = plain(Form::Box, [0.0, -height / 2.0, 0.0], [width, height, depth], "team");
    [frame].into_iter().chain(flag.iter().cloned()).collect()
}
