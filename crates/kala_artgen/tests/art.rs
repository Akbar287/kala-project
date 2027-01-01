//! Aturan seni yang bisa diperiksa mesin.

use kala_artgen::{ArtError, KitRecipe, NationRecipe, Rig, load, load_kit, load_nation};
use kala_data::{
    ArtPack, BONES, BuildingKind, Clip, GameData, NationDef, POSE_TEXELS, VERTEX_BYTES, building_model, styled_model,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, LazyLock};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"))
}

fn data() -> GameData {
    GameData::shipped()
}

fn read(file: &str) -> Result<String, ArtError> {
    Ok(std::fs::read_to_string(root().join("art").join(file)).unwrap_or_else(|_| panic!("resep {file} ada")))
}

fn pack() -> ArtPack {
    load(read).expect("resep terbaca").build(&data()).expect("resep sah")
}

fn kit_of(nation: &NationDef) -> KitRecipe {
    let file = format!("kits/{}.ron", nation.kit);
    load_kit(&file, &read(&file).expect("ada")).expect("resep kit terbaca")
}

fn recipe_of(nation: &NationDef) -> NationRecipe {
    let file = format!("nations/{}.ron", nation.code);
    load_nation(&file, &read(&file).expect("ada")).expect("resep bangsa terbaca")
}

/// Satu bangsa, paket kitnya, dan paketnya sendiri.
type Culture = (NationDef, Arc<ArtPack>, ArtPack);

/// Semua bangsa yang sudah punya data. Dibuat sekali untuk semua test, satu thread per kit.
fn cultures() -> &'static [Culture] {
    static MADE: LazyLock<Vec<Culture>> = LazyLock::new(|| {
        let recipes = load(read).expect("resep terbaca");
        let mut kits: BTreeMap<String, Vec<NationDef>> = BTreeMap::new();
        data().nations.into_iter().for_each(|nation| kits.entry(nation.kit.clone()).or_default().push(nation));
        let dress = |(name, nations): (String, Vec<NationDef>)| -> Vec<Culture> {
            let kit = kit_of(&nations[0]);
            let pack = Arc::new(recipes.build_kit(&name, &kit).unwrap_or_else(|error| panic!("{error}")));
            let own = nations.into_iter().map(|nation| {
                let made = recipes.build_nation(&nation, &kit, &recipe_of(&nation));
                (nation, Arc::clone(&pack), made.unwrap_or_else(|error| panic!("{error}")))
            });
            own.collect()
        };
        std::thread::scope(|scope| {
            let running: Vec<_> = kits.into_iter().map(|kit| scope.spawn(|| dress(kit))).collect();
            running.into_iter().flat_map(|made| made.join().expect("paketnya sah")).collect()
        })
    });
    &MADE
}

/// Unit tanpa warna pemain tidak bisa dibedakan kawan dan lawannya.
#[test]
fn seni_2_units_without_player_colour_are_rejected() {
    let faded = |file: &str| {
        let text = std::fs::read_to_string(root().join("art").join(file)).expect("resep ada");
        let parts = file == "parts.ron" || file == "units.ron";
        Ok::<_, ArtError>(if parts { text.replace("\"team\"", "\"wood\"") } else { text })
    };
    let error = load(faded).expect("resep terbaca").build(&data()).expect_err("harus ditolak");
    assert!(error.to_string().contains("berwarna pemain"), "{error}");
}

#[test]
fn seni_2_seni_8_every_recipe_is_within_its_limits() {
    let found = load(read).expect("resep terbaca").problems(&data());
    let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
    assert!(lines.is_empty(), "{}", lines.join("\n"));
}

#[test]
fn seni_3_same_recipes_give_same_bytes() {
    let first = pack().encode();
    assert_eq!(first, pack().encode());
}

/// Paket yang dipadatkan harus kembali sama persis.
#[test]
fn seni_9_packed_art_opens_unchanged() {
    let made = pack();
    let bytes = made.encode();
    assert!(ArtPack::decode(&bytes).expect("terbaca") == made, "isi paket berubah");
    assert!(ArtPack::decode(&bytes[..bytes.len() / 2]).is_err());
}

#[test]
fn seni_4_seni_7_every_rig_has_24_bones_and_eight_clips() {
    let pack = pack();
    let rows = pack.poses.len() / (POSE_TEXELS * 4);
    assert_eq!(BONES, 24);
    for rig in &pack.skeletons {
        assert_eq!(rig.clips.len(), Clip::COUNT);
        assert!(rig.clips.iter().all(|clip| clip.frames > 0 && usize::from(clip.first + clip.frames) <= rows));
    }
}

/// Buih hanya ada di belakang kapal yang berlayar, bukan yang diam atau sedang diseret di darat.
#[test]
fn seni_7_a_ship_at_rest_leaves_no_foam() {
    let rigs = load(read).expect("resep terbaca").rigs;
    let foam = |rig: &Rig| rig.bones.iter().position(|bone| bone.id == "wake");
    let ships: Vec<_> = rigs.iter().filter_map(|rig| Some((rig, foam(rig)?))).collect();
    assert!(!ships.is_empty());
    for (rig, foam) in ships {
        let size = |clip: Clip| rig.pose(&rig.clips[clip as usize], 0.5)[foam].0.as_flattened().iter().sum::<f32>();
        let all = [Clip::Idle, Clip::Melee, Clip::Shoot, Clip::Work, Clip::Hurt, Clip::Fall];
        assert!(all.iter().all(|clip| size(*clip) == 0.0), "{}", rig.id);
        assert!([Clip::Walk, Clip::Run].iter().all(|clip| size(*clip) > 0.0), "{}", rig.id);
    }
}

#[test]
fn seni_8_models_stay_within_triangle_limits() {
    let general = pack();
    let cultures = cultures().iter().flat_map(|(_, kit, own)| [kit.as_ref(), own]);
    for model in cultures.chain([&general]).flat_map(|pack| &pack.models) {
        for (mesh, limit) in model.meshes.iter().zip([900, 300]) {
            let triangles = mesh.indices.len() / 3;
            assert!((1..=limit).contains(&triangles), "{} punya {triangles} segitiga", model.id);
            let vertices = mesh.vertices.len() / VERTEX_BYTES;
            assert!(mesh.indices.iter().all(|index| usize::from(*index) < vertices));
        }
    }
}

/// Gambar datar harus muat di batas tekstur WebGL2, dan unit besar tidak terpotong.
#[test]
fn seni_8_flat_pictures_fit_webgl2() {
    let pack = pack();
    assert!(pack.sprites.width() <= 2048 && pack.sprites.height() <= 2048);
    for model in pack.models.iter().filter(|model| model.sprite.is_some()) {
        assert!(model.span >= model.radius * 2, "{} terpotong", model.id);
    }
}

#[test]
fn seni_9_everything_playable_has_a_model_and_an_icon() {
    let (data, pack) = (data(), pack());
    let units = data.units.iter().filter(|unit| unit.offered).map(|unit| format!("unit-{}", unit.id));
    // ZMN-3: tiap bangunan punya rupa untuk semua gaya sejak zaman ia terbuka.
    let buildings = BuildingKind::ALL.into_iter().flat_map(|kind| {
        let opened = data.building(kind).expect("ada di data").age;
        let first = pack.styles.iter().rposition(|age| *age <= opened).expect("gaya pertama mulai zaman 1");
        let last = if kind.is_timeless() { first + 1 } else { pack.styles.len() };
        (first..last).map(move |style| building_model(kind, style))
    });
    let goods = data.goods.iter().map(|good| format!("good-{}", good.id));
    for id in units.chain(buildings).chain(goods) {
        assert!(pack.model(&id).is_some(), "{id} tanpa model");
        assert!(pack.icon_names.contains(&id), "{id} tanpa ikon");
    }
}

#[test]
fn ui_4_twelve_players_differ_in_colour_and_pattern() {
    let players = pack().players;
    assert_eq!(players.len(), 12);
    let neutral = pack().neutral;
    assert!(players.iter().all(|look| look.colour != neutral.colour), "pihak netral bukan pemain");
    for (index, look) in players.iter().enumerate() {
        for other in &players[index + 1..] {
            assert_ne!(look.colour, other.colour);
            assert_ne!(look.pattern, other.pattern, "{} dan {}", look.id, other.id);
        }
    }
}

/// Tiap bangsa punya model untuk semua isinya, dan tiap bangunan kitnya berbeda dari yang umum (`BGS-17`).
#[test]
fn bgs_7_bgs_17_every_nation_has_its_own_look() {
    let general = pack();
    for (nation, kit, own) in cultures() {
        let code = nation.code;
        let styles = kit.kits.first().map_or(0, |kit| kit.styles.len());
        assert!((3..=4).contains(&styles), "{code}: kitnya punya {styles} gaya");
        let drawn = |id: &str| {
            assert!(own.icon_names.iter().any(|name| name == id), "{id} tanpa ikon");
            own.model(id).map(|model| &own.models[model])
        };
        for id in nation.units.iter().map(|unit| &unit.id).chain(nation.heroes.iter().map(|hero| &hero.id)) {
            let model = drawn(id).unwrap_or_else(|| panic!("{id} tanpa model"));
            assert!(model.skeleton.is_some() && model.sprite.is_some(), "{id} tanpa rangka atau gambar datar");
        }
        for id in nation.goods.iter().map(|good| &good.id) {
            assert!(drawn(id).is_some(), "{id} tanpa model");
        }
        for id in nation.buildings.iter().map(|it| &it.id).chain([&nation.landmark.id]) {
            let known = (0..styles).map(|style| styled_model(id, style)).filter(|id| own.model(id).is_some());
            assert!(known.count() > 0, "{id} tanpa model");
        }
        // BGS-16: bendera, dan panji di setiap kota supaya benderanya punya tempat.
        assert!(own.model(&format!("flag-{code}")).is_some(), "{code} tanpa bendera");
        for style in 0..styles {
            let city = format!("{}/{}", nation.kit, building_model(BuildingKind::TownCenter, style));
            let model = kit.model(&city).unwrap_or_else(|| panic!("{city} tidak ada"));
            assert!(!kit.models[model].flags.is_empty(), "{city} tanpa panji");
        }
        assert!(kit.models.iter().all(|model| general.model(&model.id).is_none()));
    }
}

/// Unit khas dan tokoh dikenali dari siluetnya: minimal satu bagian badan tidak dipakai unit lain.
#[test]
fn seni_5_every_native_unit_has_a_part_of_its_own() {
    let data = data();
    let bodies = |nation: &NationDef| {
        let units = nation.units.iter().map(|unit| (unit.id.clone(), unit.parts.clone()));
        units.chain(nation.heroes.iter().map(|hero| (hero.id.clone(), hero.parts.clone()))).collect::<Vec<_>>()
    };
    let all: Vec<(String, Vec<String>)> = data.nations.iter().flat_map(bodies).collect();
    let native = read_parts(&data);
    let mut wearers: BTreeMap<&str, usize> = BTreeMap::new();
    for part in all.iter().flat_map(|(_, parts)| parts) {
        *wearers.entry(part).or_default() += 1;
    }
    for (id, parts) in &all {
        let own = parts.iter().any(|part| wearers[part.as_str()] == 1 && native.contains(part));
        assert!(own, "{id} tidak punya bagian sendiri");
    }
}

/// Bagian badan yang ditulis di resep bangsa, bukan diambil dari unit umum.
fn read_parts(data: &GameData) -> BTreeSet<String> {
    data.nations.iter().flat_map(|nation| recipe_of(nation).parts).map(|part| part.id).collect()
}

/// Paket kit dan bangsa bisa disambung ke paket inti tanpa mengubah isinya, dan ukurannya sesuai anggaran.
/// Satu laga paling banyak memuat dua belas bangsa.
#[test]
fn tek_19_nation_art_joins_the_core_pack() {
    let core = pack();
    std::thread::scope(|scope| {
        for guests in cultures().chunks(12) {
            scope.spawn(|| joins(&core, guests));
        }
    });
}

fn joins(core: &ArtPack, guests: &[Culture]) {
    let mut whole = core.clone();
    for (nation, kit, own) in guests {
        let bytes = [kit.as_ref(), own].map(ArtPack::encode);
        let same = |bytes: &[u8], pack: &ArtPack| ArtPack::decode(bytes).expect("terbaca") == *pack;
        assert!(same(&bytes[0], kit) && same(&bytes[1], own), "{}", nation.code);
        let size = bytes.iter().map(Vec::len).sum::<usize>();
        assert!(size <= 1 << 20, "{} dan kitnya {size} byte", nation.code);
        whole.join(ArtPack::clone(kit));
        whole.join(own.clone());
        for made in &own.models {
            let joined = &whole.models[whole.model(&made.id).expect("ikut tersambung")];
            assert!(joined.meshes == made.meshes && joined.skeleton == made.skeleton);
            let Some((old, new)) = made.sprite.zip(joined.sprite) else { continue };
            assert!(picture(&own.sprites, old) == picture(&whole.sprites, new), "gambar {} tertukar", made.id);
        }
        for name in own.icon_names.iter().filter(|name| !name.is_empty()) {
            let at = |pack: &ArtPack| pack.icon_names.iter().position(|known| known == name).expect("ada");
            assert!(cell(&own.icons, at(own)) == cell(&whole.icons, at(&whole)), "ikon {name} tertukar");
        }
    }
    assert!(whole.models[..core.models.len()] == core.models[..]);
}

/// Semua arah dan pose satu unit di lembar gambar datar.
fn picture(sheet: &kala_data::Image, index: u16) -> Vec<Vec<u8>> {
    let wide = kala_data::SPRITE_TURNS * kala_data::SPRITE_POSES;
    (0..wide).map(|offset| cell(sheet, usize::from(index) * wide + offset)).collect()
}

fn cell(image: &kala_data::Image, index: usize) -> Vec<u8> {
    let (side, columns) = (usize::from(image.cell), usize::from(image.columns));
    let (column, row) = (index % columns, index / columns);
    let line = |y: usize| {
        let from = ((row * side + y) * image.width() + column * side) * 4;
        &image.pixels[from..from + side * 4]
    };
    (0..side).flat_map(|y| line(y).iter().copied()).collect()
}
