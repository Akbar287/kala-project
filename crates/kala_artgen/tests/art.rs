//! Aturan seni yang bisa diperiksa mesin.

use kala_artgen::{ArtError, load};
use kala_data::{ArtPack, BONES, BuildingKind, Clip, GameData, POSE_TEXELS, VERTEX_BYTES, building_model};
use std::path::Path;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"))
}

fn data() -> GameData {
    GameData::shipped()
}

fn pack() -> ArtPack {
    let read =
        |file: &str| Ok::<_, ArtError>(std::fs::read_to_string(root().join("art").join(file)).expect("resep ada"));
    load(read).expect("resep terbaca").build(&data()).expect("resep sah")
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
    let read =
        |file: &str| Ok::<_, ArtError>(std::fs::read_to_string(root().join("art").join(file)).expect("resep ada"));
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

#[test]
fn seni_8_models_stay_within_triangle_limits() {
    for model in pack().models {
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
        // Reruntuhan, kubu, alas barang langka, dan landmark tidak ikut berganti zaman.
        let last = if kind.is_wild() || kind == BuildingKind::Landmark { first + 1 } else { pack.styles.len() };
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
