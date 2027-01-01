//! Menghubungkan nomor di snapshot dengan model di paket seni.

use kala_data::{
    ArtPack, BuildingKind, ClipRows, GameData, Lineup, MeshArt, Missile, NEUTRAL, PlayerLook, ROGUE, SPRITE_POSES,
    SPRITE_TURNS, SPRITES_PER_ROW, Skeleton, UnitClass, VERTEX_BYTES, building_model, styled_model,
};

/// Rupa satu jenis unit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UnitLook {
    pub model: usize,
    pub skeleton: usize,
    /// Kolom pertama dan baris di lembar gambar datar, lalu sisinya dalam petak.
    pub sprite: [f32; 3],
    /// Setengah lebar badan dan tinggi, dalam petak.
    pub radius: f32,
    pub height: f32,
    /// Tinggi terbang dan jari-jari putaran saat menunggu, dalam petak. Nol untuk yang menapak.
    pub altitude: f32,
    pub orbit: f32,
    /// Bukan pekerja.
    pub soldier: bool,
    /// Tentara yang tugasnya bertempur, bukan pengintai atau tabib.
    pub fighter: bool,
}

/// Nomor jaringan rel. Stasiun ikut di dalamnya.
pub(crate) const TRACKS: u8 = u8::MAX;

/// Model satu bangunan dan tingginya dalam petak.
pub(crate) type Dress = (usize, f32);

#[derive(Debug, Clone)]
pub(crate) struct BuildingLook {
    /// Rupa umumnya untuk tiap gaya. Gaya sebelum bangunannya terbuka memakai yang pertama.
    pub styles: Vec<Dress>,
    pub size: f32,
    /// Rel dan parit: resepnya membujur ke sumbu z dan diputar mengikuti tetangganya.
    pub joined: bool,
    /// Rel menyambung ke bangunan ini.
    pub track: bool,
    /// Tempat kerja pekerja.
    pub workplace: bool,
    /// Rupanya dipilih oleh jenis barang langkanya, bukan zaman pemiliknya (`EKO-11`).
    pub by_good: bool,
}

/// Rupa milik bangsa satu pemain (`BGS-16`, `BGS-17`).
#[derive(Debug, Clone, Default)]
struct Culture {
    /// Bangunan yang tidak memakai rupa umum: jenis dan zaman, lalu modelnya. Terurut.
    buildings: Vec<((u8, u8), Dress)>,
    /// Rupa kedua dan seterusnya, untuk bentuk khas yang hanya milik yang pertama didirikan.
    plain: Vec<((u8, u8), Option<Dress>)>,
    flag: Option<usize>,
    /// Objek khas, menurut urutannya di data.
    heirlooms: Vec<usize>,
}

/// Warna satu pemain dalam ruang linear, dan pola panjinya.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Team {
    pub colour: [f32; 3],
    pub pattern: f32,
    pub hex: u32,
}

/// Model benda selain unit dan bangunan.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Props {
    pub trees: [usize; 3],
    pub palm: usize,
    /// Pohon bersalju dan tebing di tengah pegunungan.
    pub snowy: usize,
    pub crag: usize,
    pub metal: usize,
    pub gold: usize,
    pub oil: usize,
    pub fish: usize,
    pub game: usize,
    pub rock: usize,
    pub missiles: [usize; Missile::ALL.len()],
    pub parachute: usize,
    pub blast: usize,
    pub rubble: usize,
    pub road: usize,
    pub chain: usize,
}

/// Semua yang perlu diketahui tampilan tentang isi permainan.
#[derive(Debug, Clone)]
pub struct Looks {
    pub(crate) units: Vec<Option<UnitLook>>,
    pub(crate) buildings: Vec<BuildingLook>,
    /// Satu per kursi.
    cultures: Vec<Culture>,
    /// Zaman mulai bendera negara (`BGS-16`).
    pub(crate) flag_age: u8,
    /// Tengah dan lebar tiap panji sebuah model, dalam petak.
    banners: Vec<Vec<[f32; 4]>>,
    pub(crate) skeletons: Vec<Skeleton>,
    teams: Vec<Team>,
    /// Rupa pihak netral (`EKO-12`).
    neutral: Team,
    rogue: Team,
    pub(crate) props: Props,
    pub(crate) models: usize,
    /// Zaman pertama tiap gaya bangunan (`ZMN-3`).
    pub(crate) styles: Vec<u8>,
}

fn size(thousandths: u16) -> f32 {
    f32::from(thousandths) / 1000.0
}

/// Gaya yang berlaku di zaman ini.
fn style_at(styles: &[u8], age: u8) -> Option<usize> {
    styles.iter().rposition(|first| *first <= age)
}

impl Culture {
    fn new(data: &GameData, art: &ArtPack, nation: u8) -> Option<Self> {
        let def = data.nations.get(usize::from(nation))?;
        let kit = art.kits.iter().find(|kit| kit.id == def.kit)?;
        let find = |id: String| art.model(&id).map(|model| (model, size(art.models[model].height)));
        let (mut buildings, mut plain) = (Vec::new(), Vec::new());
        for (kind, age) in BuildingKind::ALL.iter().flat_map(|kind| (1..=GameData::AGES).map(move |age| (*kind, age))) {
            let style = style_at(&kit.styles, age);
            let own = data.own_building(nation, kind, age).and_then(|id| {
                // Gaya terdekat yang ada, atau gaya pertamanya kalau zamannya belum sampai.
                let older = (0..=style.unwrap_or(0)).rev();
                older.chain(0..kit.styles.len()).find_map(|style| find(styled_model(id, style)))
            });
            // Yang tidak ada di kit berarti sama dengan rupa umumnya.
            let common = style.and_then(|style| find(format!("{}/{}", kit.id, building_model(kind, style))));
            if own.is_some() && data.may_be_plain(nation, kind, age) {
                plain.push(((kind as u8, age), common));
            }
            buildings.extend(own.or(common).map(|dress| ((kind as u8, age), dress)));
        }
        Some(Self {
            buildings,
            plain,
            flag: Some(art.model(&format!("flag-{}", def.code))?),
            heirlooms: def.goods.iter().map(|good| art.model(&good.id)).collect::<Option<_>>()?,
        })
    }
}

impl Looks {
    /// `data` sudah digabung dengan bangsa di `lineup`, dan `art` sudah berisi paket kit dan bangsanya.
    /// Kosong kalau paket seni tidak cocok dengan data permainan.
    #[must_use]
    pub fn new(data: &GameData, art: &ArtPack, lineup: &Lineup) -> Option<Self> {
        let units = data.units.iter().map(|unit| {
            let model = art.model(&unit.key())?;
            let shape = &art.models[model];
            let skeleton = usize::from(shape.skeleton?);
            let [altitude, orbit] = art.skeletons.get(skeleton)?.flight;
            Some(UnitLook {
                model,
                skeleton,
                altitude,
                orbit,
                sprite: sprite_place(shape.sprite?, shape.span),
                radius: data.unit_stats(unit)?.radius as f32 / 1000.0,
                height: size(shape.height).min(1.7),
                soldier: unit.class != UnitClass::Civ,
                fighter: !matches!(unit.class, UnitClass::Civ | UnitClass::Sup),
            })
        });
        let buildings = BuildingKind::ALL.iter().map(|kind| {
            let find = |style: usize| {
                let model = art.model(&building_model(*kind, style))?;
                Some((model, size(art.models[model].height)))
            };
            if *kind == BuildingKind::RareGood {
                let models = data.goods.iter().map(|good| art.model(&format!("good-{}", good.id)));
                let models = models.map(|model| model.map(|model| (model, size(art.models[model].height))));
                return Some(BuildingLook {
                    styles: models.collect::<Option<_>>()?,
                    size: f32::from(data.building(*kind)?.size),
                    joined: false,
                    track: false,
                    workplace: false,
                    by_good: true,
                });
            }
            let mut near = (0..art.styles.len()).find_map(find)?;
            let styles = (0..art.styles.len()).map(|style| {
                near = find(style).unwrap_or(near);
                near
            });
            let known = data.building(*kind)?;
            Some(BuildingLook {
                styles: styles.collect(),
                size: f32::from(known.size),
                joined: known.line && known.open,
                track: known.track,
                workplace: known.workers > 0
                    || known.hold.as_ref().is_some_and(|hold| hold.classes.contains(&UnitClass::Civ)),
                by_good: false,
            })
        });
        let cultures = lineup.0.iter().map(|code| match data.nation_index(*code) {
            Some(nation) => Culture::new(data, art, nation),
            None => Some(Culture::default()),
        });
        let banner = |[x, y, z, wide]: &[i16; 4]| [*x, *y, *z, *wide].map(|value| f32::from(value) / 1000.0);
        let team =
            |look: &PlayerLook| Team { colour: linear(look.colour), pattern: look.pattern.into(), hex: look.colour };
        let prop = |id: &str| art.model(&format!("prop-{id}"));
        let missiles = Missile::ALL.iter().map(|missile| prop(missile.id())).collect::<Option<Vec<_>>>()?;
        Some(Self {
            units: units.collect(),
            buildings: buildings.collect::<Option<_>>()?,
            cultures: cultures.collect::<Option<_>>()?,
            flag_age: data.rules.flag_age,
            banners: art.models.iter().map(|model| model.flags.iter().map(banner).collect()).collect(),
            skeletons: art.skeletons.clone(),
            teams: art.players.iter().map(team).collect(),
            neutral: team(&art.neutral),
            rogue: team(&art.rogue),
            props: Props {
                trees: [prop("tree-1")?, prop("tree-2")?, prop("tree-3")?],
                palm: prop("palm")?,
                snowy: prop("tree-snow")?,
                crag: prop("crag")?,
                metal: prop("metal")?,
                gold: prop("gold")?,
                game: prop("game")?,
                rock: prop("rock")?,
                missiles: missiles.try_into().ok()?,
                parachute: prop("parachute")?,
                blast: prop("blast")?,
                oil: prop("oil")?,
                fish: prop("fish")?,
                rubble: prop("rubble")?,
                road: prop("road")?,
                chain: prop("chain")?,
            },
            models: art.models.len(),
            styles: art.styles.clone(),
        })
    }

    pub(crate) fn unit(&self, kind: u8) -> Option<&UnitLook> {
        self.units.get(usize::from(kind))?.as_ref()
    }

    /// Rupa bangunan ini di zaman tertentu, menurut bangsa pemain yang mendirikannya (`BGS-17`). `plain`
    /// kalau bentuk khasnya sudah dipakai bangunan lain.
    pub(crate) fn building(&self, founder: u8, kind: u8, age: u8, plain: bool) -> Option<Dress> {
        let look = self.buildings.get(usize::from(kind))?;
        if look.by_good {
            return look.styles.get(usize::from(age)).copied();
        }
        let own = self.cultures.get(usize::from(founder)).and_then(|culture| {
            if let Some((_, common)) = culture.plain.iter().find(|(key, _)| plain && *key == (kind, age)) {
                return *common;
            }
            let at = culture.buildings.binary_search_by_key(&(kind, age), |(key, _)| *key).ok()?;
            Some(culture.buildings[at].1)
        });
        own.or_else(|| look.styles.get(style_at(&self.styles, age).unwrap_or(0)).copied())
    }

    /// Bendera negara pemain ini dan letaknya di satu bangunan. Bangsa umum tidak punya bendera.
    pub(crate) fn flags(&self, owner: u8, age: u8, building: usize) -> Option<(usize, &[[f32; 4]])> {
        let flag = self.cultures.get(usize::from(owner)).filter(|_| age >= self.flag_age)?.flag?;
        Some((flag, &self.banners[building]))
    }

    /// Model tiap objek khas pemain ini.
    pub(crate) fn heirlooms(&self, owner: u8) -> &[usize] {
        self.cultures.get(usize::from(owner)).map_or(&[], |culture| &culture.heirlooms)
    }

    /// Semua model yang daftarnya disusun ulang tiap frame: bangunan, bendera, dan objek khas.
    pub(crate) fn standing(&self) -> impl Iterator<Item = usize> {
        let general = self.buildings.iter().flat_map(|look| &look.styles).map(|(model, _)| *model);
        let own = self.cultures.iter().flat_map(|culture| {
            let buildings = culture.buildings.iter().map(|(_, (model, _))| *model);
            let plain = culture.plain.iter().filter_map(|(_, dress)| dress.map(|(model, _)| model));
            buildings.chain(plain).chain(culture.flag).chain(culture.heirlooms.iter().copied())
        });
        general.chain(own)
    }

    /// Jaringan yang diikuti ruas ini: semua yang dilalui kereta, atau jenisnya sendiri.
    pub(crate) fn network(&self, kind: u8) -> Option<u8> {
        let look = self.buildings.get(usize::from(kind)).filter(|look| look.joined)?;
        Some(if look.track { TRACKS } else { kind })
    }

    pub(crate) fn team(&self, owner: u8) -> Team {
        match owner {
            NEUTRAL => self.neutral,
            ROGUE => self.rogue,
            _ => self.teams[usize::from(owner) % self.teams.len()],
        }
    }
}

/// Dua baris pose yang dicampur, untuk waktu 0 sampai 1 di dalam klip.
pub(crate) fn pose(rows: ClipRows, time: f32) -> [f32; 3] {
    let count = f32::from(rows.frames.max(1));
    let (at, last) =
        if rows.loops { (time.fract() * count, count) } else { (time.min(1.0) * (count - 1.0), count - 1.0) };
    let first = at.floor().min(count - 1.0);
    let next = if rows.loops { (first + 1.0) % last } else { (first + 1.0).min(last) };
    let base = f32::from(rows.first);
    [base + first, base + next, at - first]
}

fn sprite_place(index: u16, span: u16) -> [f32; 3] {
    let (row, slot) = (usize::from(index) / SPRITES_PER_ROW, usize::from(index) % SPRITES_PER_ROW);
    [(slot * SPRITE_TURNS * SPRITE_POSES) as f32, row as f32, f32::from(span) / 1000.0]
}

/// Kolom gambar datar untuk arah hadap dan pose.
pub(crate) fn sprite_column(yaw: f32, stepping: bool) -> f32 {
    let turns = SPRITE_TURNS as f32;
    let turn = (yaw / std::f32::consts::TAU * turns).round().rem_euclid(turns);
    let pose = if stepping { SPRITE_POSES as f32 - 1.0 } else { 0.0 };
    turn + pose * turns
}

/// Warna sRGB menjadi linear.
pub(crate) fn linear(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| {
        let value = ((hex >> shift) & 0xff) as f32 / 255.0;
        if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    })
}

/// Menyatukan dua tingkat detail dalam satu pasang buffer. Nomor titiknya langsung dihitung dari awal
/// buffer, karena WebGL2 tidak mengenal `base_vertex`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[must_use]
pub(crate) fn join_levels(meshes: &[MeshArt; 2]) -> (Vec<u8>, Vec<u16>, [(u32, u32); 2]) {
    let mut levels = [(0, 0); 2];
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for (level, mesh) in levels.iter_mut().zip(meshes) {
        let base = u16::try_from(vertices.len() / VERTEX_BYTES).expect("satu model jauh di bawah 65.536 titik");
        *level = (indices.len() as u32, mesh.indices.len() as u32);
        vertices.extend(&mesh.vertices);
        indices.extend(mesh.indices.iter().map(|index| base + index));
    }
    (vertices, indices, levels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seni_7_looping_clip_closes_and_single_clip_stops() {
        let walk = ClipRows { first: 10, frames: 4, loops: true };
        assert_eq!(pose(walk, 0.0), [10.0, 11.0, 0.0]);
        assert_eq!(pose(walk, 0.875), [13.0, 10.0, 0.5]);
        let fall = ClipRows { first: 20, frames: 5, loops: false };
        assert_eq!(pose(fall, 1.0), [24.0, 24.0, 0.0]);
        assert_eq!(pose(fall, 7.0), [24.0, 24.0, 0.0]);
    }

    #[test]
    fn seni_8_flat_pictures_share_rows() {
        assert_eq!(sprite_place(0, 3100), [0.0, 0.0, 3.1]);
        assert_eq!(sprite_place(5, 6000), [32.0, 1.0, 6.0]);
    }

    #[test]
    fn seni_8_flat_picture_follows_the_facing() {
        assert_eq!(sprite_column(0.0, false), 0.0);
        assert_eq!(sprite_column(std::f32::consts::FRAC_PI_2, false), 2.0);
        assert_eq!(sprite_column(-std::f32::consts::FRAC_PI_2, true), 14.0);
    }
}
