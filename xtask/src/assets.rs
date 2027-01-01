//! Mengemas data RON menjadi biner. Runtime tidak pernah membaca RON (§13).

use crate::shell::{self, Result, root};
use kala_data::{ArtPack, GameData, Image, NationDef, Replay, Sources, fingerprint};

const GENERATED: &str = "web/src/generated";
const MESSAGES: &str = "web/src/generated/messages.ts";
const LOBBY: &str = "web/src/generated/lobby.ts";

pub fn game_data() -> Result<GameData> {
    let sources = Sources::read(|file| shell::read(&format!("assets/data/{file}")))?;
    let sources = sources.with_folder(&root().join("assets/data/nations"))?;
    sources.build().map_err(|error| format!("assets/data/{error}").into())
}

/// Data permainan ditambah bangsa yang masih draf: angkanya sudah ada, tetapi belum diteliti dan belum
/// digambar. Hanya untuk mengukur keseimbangan (`UJI-8`). Yang menunggu aturan khususnya dilewati.
pub fn draft_data() -> Result<GameData> {
    let sources = Sources::read(|file| shell::read(&format!("assets/data/{file}")))?;
    let mut sources = sources.with_folder(&root().join("assets/data/nations"))?;
    for file in std::fs::read_dir(root().join("assets/data/drafts")).into_iter().flatten() {
        let path = file?.path();
        let code = path.file_stem().unwrap_or_default().to_string_lossy();
        let text = std::fs::read_to_string(&path)?;
        let nation: NationDef = ron::from_str(&text).map_err(|error| format!("drafts/{code}.ron: {error}"))?;
        let waits = |boon: &kala_data::Boon| matches!(boon.effect, kala_data::Effect::Rule(rule) if !rule.is_ready());
        if !nation.bonuses.iter().any(waits) {
            sources = sources.with_nation(&code, text);
        }
    }
    sources.build().map_err(|error| format!("assets/data/{error}").into())
}

pub fn recipes() -> Result<kala_artgen::Recipes> {
    kala_artgen::load(|file| shell::read(&format!("assets/art/{file}")))
}

pub fn art_pack() -> Result<ArtPack> {
    Ok(recipes()?.build(&game_data()?)?)
}

fn kit_recipe(kit: &str) -> Result<kala_artgen::KitRecipe> {
    let file = format!("kits/{kit}.ron");
    Ok(kala_artgen::load_kit(&file, &shell::read(&format!("assets/art/{file}"))?)?)
}

fn nation_recipe(nation: &NationDef) -> Result<kala_artgen::NationRecipe> {
    let file = format!("nations/{}.ron", nation.code);
    Ok(kala_artgen::load_nation(&file, &shell::read(&format!("assets/art/{file}"))?)?)
}

/// Kit yang dipakai bangsa yang datanya sudah ada.
fn kits_of(data: &GameData) -> Vec<&str> {
    let mut kits: Vec<&str> = data.nations.iter().map(|nation| nation.kit.as_str()).collect();
    kits.sort_unstable();
    kits.dedup();
    kits
}

/// Paket seni semua kit dan bangsa, dengan namanya.
fn culture_packs() -> Result<Vec<(String, ArtPack)>> {
    let (data, recipes) = (game_data()?, recipes()?);
    let mut packs = Vec::new();
    for kit in kits_of(&data) {
        packs.push((kit.to_owned(), recipes.build_kit(kit, &kit_recipe(kit)?)?));
    }
    for nation in &data.nations {
        let made = recipes.build_nation(nation, &kit_recipe(&nation.kit)?, &nation_recipe(nation)?)?;
        packs.push((nation.code.to_string(), made));
    }
    Ok(packs)
}

/// Gambar pratinjau satu kit atau satu bangsa, lalu ukuran paketnya.
pub fn preview_culture(name: &str) -> Result {
    let (data, recipes) = (game_data()?, recipes()?);
    let colour = recipes.players.first().map_or(0x00ff_ffff, |look| look.colour);
    let save = |name: &str, image: &Image| -> Result {
        shell::write(&format!("target/art/{name}.png"), &kala_artgen::preview(image, colour))
    };
    let pack = if let Some(nation) = data.nations.iter().find(|nation| nation.code.as_str() == name) {
        let (kit, own) = (kit_recipe(&nation.kit)?, nation_recipe(nation)?);
        save(&format!("nation-{name}"), &recipes.nation_gallery(nation, &kit, &own, 240)?)?;
        for (unit, film) in recipes.nation_films(nation, &kit, &own)? {
            save(&format!("film-{unit}"), &film)?;
        }
        recipes.build_nation(nation, &kit, &own)?
    } else {
        let kit = kit_recipe(name)?;
        save(&format!("kit-{name}"), &recipes.kit_gallery(name, &kit, 170)?)?;
        recipes.build_kit(name, &kit)?
    };
    let most = pack.models.iter().map(|model| model.meshes[0].indices.len() / 3).max().unwrap_or(0);
    println!("{name}: {} model, terberat {most} segitiga, {} KB", pack.models.len(), pack.encode().len() / 1000);
    Ok(())
}

/// `cargo xtask art`: membuat ulang paket seni, lalu gambar pratinjaunya di `target/art/`.
pub fn art() -> Result {
    let (recipes, pack) = (recipes()?, art_pack()?);
    let bytes = pack.encode();
    shell::write(&format!("{GENERATED}/pkg/art.bin"), &bytes)?;
    let blue = pack.players.first().map_or(0x00ff_ffff, |look| look.colour);
    preview_common()?;
    shell::write("target/art/sprites.png", &kala_artgen::preview(&pack.sprites, blue))?;
    for model in pack.models.iter().filter_map(|model| model.id.strip_prefix("unit-")) {
        let film = kala_artgen::film(&recipes, model, 8)?;
        shell::write(&format!("target/art/film-{model}.png"), &kala_artgen::preview(&film, blue))?;
    }
    println!("{:<28} {:>7} {:>7}  segitiga", "model", "dekat", "jauh");
    for model in &pack.models {
        let [near, far] = model.meshes.each_ref().map(|mesh| mesh.indices.len() / 3);
        println!("{:<28} {near:>7} {far:>7}", model.id);
    }
    for (name, _) in culture_packs()? {
        preview_culture(&name)?;
    }
    println!("Paket seni {} KB. Gambar pratinjau ada di target/art/.", bytes.len() / 1000);
    Ok(())
}

/// Gambar pratinjau yang dipakai semua bangsa: ikon, unit, bangunan, dan barang langka.
pub fn preview_common() -> Result {
    let (recipes, pack) = (recipes()?, art_pack()?);
    let blue = pack.players.first().map_or(0x00ff_ffff, |look| look.colour);
    shell::write("target/art/icons.png", &kala_artgen::preview(&pack.icons, blue))?;
    shell::write("target/art/units.png", &kala_artgen::preview(&kala_artgen::unit_gallery(&recipes, 150)?, blue))?;
    shell::write("target/art/goods.png", &kala_artgen::preview(&kala_artgen::good_gallery(&recipes, 200)?, blue))?;
    let buildings = kala_artgen::building_gallery(&recipes, 170)?;
    shell::write("target/art/buildings.png", &kala_artgen::preview(&buildings, blue))
}

/// Semua replay emas, terurut menurut nama file.
pub fn golden_replays() -> Result<Vec<Replay>> {
    let mut files: Vec<_> = std::fs::read_dir(root().join("tests/replays"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()?;
    files.retain(|path| path.extension().is_some_and(|extension| extension == "ron"));
    files.sort();
    let read = |path: &std::path::PathBuf| -> Result<Replay> {
        let text = std::fs::read_to_string(path)?;
        ron::from_str(&text).map_err(|error| format!("{}: {error}", path.display()).into())
    };
    files.iter().map(read).collect()
}

/// Tipe pesan TypeScript dan data biner yang dibaca `web/`.
pub fn write_generated() -> Result {
    for (file, content) in generated_types() {
        shell::write(file, content.as_bytes())?;
    }
    write_generated_binaries()
}

/// Hanya data biner, yang tidak disimpan di Git.
pub fn write_generated_binaries() -> Result {
    let data = game_data()?;
    shell::write(&format!("{GENERATED}/pkg/core.bin"), &data.core().encode())?;
    for nation in &data.nations {
        shell::write(&format!("{GENERATED}/pkg/nations/{}.bin", nation.code), &nation.encode())?;
    }
    // Hanya untuk memutar replay emas. Tidak ikut ke rilis.
    shell::write(&format!("{GENERATED}/pkg/whole.bin"), &data.encode())?;
    shell::write(&format!("{GENERATED}/pkg/art.bin"), &art_pack()?.encode())?;
    for (name, pack) in culture_packs()? {
        shell::write(&format!("{GENERATED}/pkg/art/{name}.bin"), &pack.encode())?;
    }
    for replay in golden_replays()? {
        shell::write(&format!("{GENERATED}/pkg/replays/{}.bin", replay.name), &replay.encode())?;
    }
    Ok(())
}

fn generated_types() -> [(&'static str, String); 2] {
    [(MESSAGES, kala_data::typescript()), (LOBBY, kala_net::typescript())]
}

/// Sidik versi permainan (`NET-3`): simulasi yang dimuat browser dan semua datanya. Rekaman juga
/// memakainya (`TEK-18`). Dipanggil setelah Wasm dibangun.
pub fn write_build_id() -> Result {
    let folder = root().join(GENERATED).join("pkg");
    let mut nations: Vec<_> = std::fs::read_dir(folder.join("nations"))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()?;
    nations.sort();
    let files = [folder.join("kala_worker/kala_worker_bg.wasm"), folder.join("core.bin")];
    let prints = files.iter().chain(&nations).map(|path| std::fs::read(path).map(|bytes| fingerprint(&bytes)));
    let prints: Vec<u8> =
        prints.collect::<std::io::Result<Vec<_>>>()?.iter().flat_map(|print| print.to_le_bytes()).collect();
    let content = format!(
        "// Dibuat otomatis oleh `cargo xtask`. Pemain hanya bisa bermain bersama kalau isinya sama (`NET-3`).\nexport const BUILD = '{:016x}';\n",
        fingerprint(&prints)
    );
    shell::write(&format!("{GENERATED}/pkg/build.ts"), content.as_bytes())
}

/// Tipe pesan disimpan di Git, jadi perubahan di Rust harus ikut terbawa.
pub fn check_generated() -> Result {
    for (file, content) in generated_types() {
        if shell::read(file)? != content {
            return Err(format!("{file} tertinggal dari Rust. Jalankan `cargo xtask types`.").into());
        }
    }
    Ok(())
}

/// Aturan laga bersama (§12.7). Dibaca server, bukan simulasi.
pub fn online_rules(data: &GameData) -> Result<kala_net::Rules> {
    let file = "assets/data/online.ron";
    let rules: kala_net::Rules = ron::from_str(&shell::read(file)?).map_err(|error| format!("{file}: {error}"))?;
    if data.bots.iter().any(|level| level.id == rules.stand_in) {
        Ok(rules)
    } else {
        Err(format!("{file}: tingkat bot {} tidak ada di bots.ron", rules.stand_in).into())
    }
}
