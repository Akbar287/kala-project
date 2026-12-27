//! Membangun crate Wasm sampai siap dimuat browser.

use crate::shell::{self, Result, root};
use std::path::{Path, PathBuf};

pub const TARGET: &str = "wasm32-unknown-unknown";
/// Terpisah dari `target/`, jadi build native dan Wasm bisa berjalan bersamaan.
pub const TARGET_DIR: &str = "target/wasm";

/// Jangan memakai `--all-features`: hasilnya ditolak browser (Lampiran C).
const WASM_OPT: [&str; 7] = [
    "-O3",
    "--enable-bulk-memory",
    "--enable-nontrapping-float-to-int",
    "--enable-sign-ext",
    "--enable-mutable-globals",
    "--enable-multivalue",
    "--enable-reference-types",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Dev,
    Release,
}

/// Membangun klien dan worker ke `web/src/generated/pkg/`.
pub fn build(profile: Profile) -> Result {
    compile(profile, &["kala_client", "kala_worker"])?;
    let job = |name: &'static str| {
        let out = root().join("web/src/generated/pkg").join(name);
        move || bind(profile, name, "web", &out).map(|()| String::new())
    };
    shell::together(vec![
        ("kala_client.wasm", Box::new(job("kala_client"))),
        ("kala_worker.wasm", Box::new(job("kala_worker"))),
    ])?;
    crate::assets::write_build_id()
}

/// Membangun worker rilis untuk dijalankan Node. Kodenya sama dengan yang dimuat browser.
pub fn build_worker_for_node() -> Result<PathBuf> {
    let out = root().join("target/wasm-node");
    compile(Profile::Release, &["kala_worker"])?;
    bind(Profile::Release, "kala_worker", "nodejs", &out)?;
    Ok(out.join("kala_worker.js"))
}

fn compile(profile: Profile, packages: &[&str]) -> Result {
    let mut cargo = shell::cargo();
    cargo.args(["build", "--quiet", "--target", TARGET, "--target-dir", TARGET_DIR]);
    if profile == Profile::Release {
        cargo.arg("--release");
    }
    for package in packages {
        cargo.args(["--package", package]);
    }
    shell::run(&mut cargo)
}

fn bind(profile: Profile, name: &str, target: &str, out: &Path) -> Result {
    let folder = if profile == Profile::Release { "release" } else { "debug" };
    let input = root().join(TARGET_DIR).join(TARGET).join(folder).join(format!("{name}.wasm"));
    let mut bindgen = shell::program(&root().join(".tools/wasm-bindgen").to_string_lossy());
    bindgen.args(["--target", target, "--out-dir"]).arg(out).arg(input);
    shell::capture(&mut bindgen)
        .map_err(|error| format!("{error}\nKalau wasm-bindgen belum ada, jalankan `cargo xtask setup`."))?;
    if profile == Profile::Release {
        optimise(name, target, &out.join(format!("{name}_bg.wasm")))?;
    }
    Ok(())
}

/// Menjalankan `wasm-opt`, atau memakai hasil terakhirnya kalau masukan dan opsinya persis sama.
/// Untuk klien langkah ini paling lama di seluruh build.
fn optimise(name: &str, target: &str, wasm: &Path) -> Result {
    let folder = root().join("target/wasm-opt");
    let [input, output] = ["in", "out"].map(|part| folder.join(format!("{name}-{target}.{part}.wasm")));
    let options = folder.join(format!("{name}-{target}.txt"));
    let wanted = WASM_OPT.join(" ");
    let same = std::fs::read_to_string(&options).is_ok_and(|used| used == wanted)
        && std::fs::read(&input).is_ok_and(|old| std::fs::read(wasm).is_ok_and(|new| old == new));
    if !same {
        std::fs::create_dir_all(&folder)?;
        // Catatan opsi ditulis paling akhir, jadi hasil yang terputus di tengah tidak pernah dipakai.
        let _ = std::fs::remove_file(&options);
        std::fs::copy(wasm, &input)?;
        shell::capture(shell::wasm_opt().args(WASM_OPT).arg(wasm).arg("-o").arg(&output))?;
        std::fs::write(&options, wanted)?;
    }
    std::fs::copy(&output, wasm)?;
    Ok(())
}
