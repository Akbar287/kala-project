//! Mengemas data RON menjadi biner. Runtime tidak pernah membaca RON (§13).

use crate::shell::{self, Result, root};
use kala_data::{GameData, Replay, Sources};

const GENERATED: &str = "web/src/generated";
const MESSAGES: &str = "web/src/generated/messages.ts";

pub fn game_data() -> Result<GameData> {
    let sources = Sources::read(|file| shell::read(&format!("assets/data/{file}")))?;
    sources.build().map_err(|error| format!("assets/data/{error}").into())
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
    shell::write(MESSAGES, kala_data::typescript().as_bytes())?;
    write_generated_binaries()
}

/// Hanya data biner, yang tidak disimpan di Git.
pub fn write_generated_binaries() -> Result {
    shell::write(&format!("{GENERATED}/pkg/core.bin"), &game_data()?.encode())?;
    for replay in golden_replays()? {
        shell::write(&format!("{GENERATED}/pkg/replays/{}.bin", replay.name), &replay.encode())?;
    }
    Ok(())
}

/// Tipe pesan disimpan di Git, jadi perubahan di Rust harus ikut terbawa.
pub fn check_generated() -> Result {
    if shell::read(MESSAGES)? == kala_data::typescript() {
        Ok(())
    } else {
        Err(format!("{MESSAGES} tertinggal dari Rust. Jalankan `cargo xtask dev` atau `cargo xtask build`.").into())
    }
}
