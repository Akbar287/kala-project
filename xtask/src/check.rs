//! Pemeriksaan wajib sebelum commit.

use crate::shell::{self, Result};
use crate::{assets, data, wasm};

/// `xtask` ikut diuji, jadi aturan pemeriksanya juga terjaga.
const NATIVE: [&str; 16] = [
    "-p",
    "kala_data",
    "-p",
    "kala_sim",
    "-p",
    "kala_bot",
    "-p",
    "kala_net",
    "-p",
    "kala_server",
    "-p",
    "kala_render",
    "-p",
    "kala_artgen",
    "-p",
    "xtask",
];
const FEATURES: [&str; 2] = ["--features", "kala_data/tooling,kala_net/tooling"];
const STRICT: [&str; 3] = ["--", "-D", "warnings"];

pub fn run() -> Result {
    println!("Pemeriksaan:");
    // Clippy dan test native berbagi satu folder target, jadi berurutan. Jalur Wasm punya folder
    // sendiri dan berjalan bersamaan. TypeScript menunggu tipe hasil wasm-bindgen.
    shell::together(vec![
        ("format", Box::new(|| shell::capture(shell::cargo().args(["fmt", "--all", "--check"])))),
        ("data dan tipe pesan", Box::new(contents)),
        ("teks dan alat web", Box::new(web_tests)),
        ("Clippy dan test native", Box::new(native)),
        ("Clippy Wasm dan TypeScript", Box::new(browser)),
    ])?;
    println!("Semua pemeriksaan lolos.");
    Ok(())
}

fn contents() -> Result<String> {
    assets::golden_replays()?;
    assets::check_generated()?;
    data::check()
}

fn web_tests() -> Result<String> {
    let output = shell::capture(shell::program("node").args(["--test", "web/test/*.test.mjs"]))?;
    Ok(count(&output, "tests ").map_or(String::new(), |total| format!("{total} test")))
}

fn native() -> Result<String> {
    let clippy = ["clippy", "--quiet", "--all-targets"];
    shell::capture(shell::cargo().args(clippy).args(NATIVE).args(FEATURES).args(STRICT))?;
    let output = shell::capture(shell::cargo().arg("test").args(NATIVE).args(FEATURES))?;
    let passed: u32 = output
        .lines()
        .filter_map(|line| line.strip_prefix("test result: ok. ")?.split(' ').next()?.parse::<u32>().ok())
        .sum();
    // Nol test berarti penyaringnya keliru, bukan berarti semuanya baik.
    if passed == 0 { Err("tidak ada test yang berjalan".into()) } else { Ok(format!("{passed} test")) }
}

fn browser() -> Result<String> {
    let clippy = ["clippy", "--quiet", "--target", wasm::TARGET, "--target-dir", wasm::TARGET_DIR];
    let crates = ["-p", "kala_render", "-p", "kala_client", "-p", "kala_worker"];
    shell::capture(shell::cargo().args(clippy).args(crates).args(STRICT))?;
    assets::write_generated_binaries()?;
    wasm::build(wasm::Profile::Dev)?;
    shell::capture(shell::npx("tsc").arg("--noEmit"))
}

fn count<'a>(output: &'a str, label: &str) -> Option<&'a str> {
    output.lines().find_map(|line| line.split_once(label).map(|(_, total)| total.trim()))
}
