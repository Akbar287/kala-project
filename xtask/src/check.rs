//! Pemeriksaan wajib sebelum commit.

use crate::shell::{self, Result};
use crate::{assets, data, wasm};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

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
    // Clippy dan test native berbagi satu folder target, jadi kompilasinya berurutan. Jalur Wasm punya
    // folder sendiri dan berjalan bersamaan. TypeScript menunggu tipe hasil wasm-bindgen.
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

/// Kompilasi test lebih dulu, lalu semua program test berjalan bersamaan sementara Clippy memakai folder
/// targetnya. `cargo test` sendiri menjalankannya satu per satu.
fn native() -> Result<String> {
    let build = ["test", "--no-run", "--message-format=json"];
    let programs = test_programs(&shell::capture(shell::cargo().args(build).args(NATIVE).args(FEATURES))?);
    std::thread::scope(|scope| {
        let strict = scope.spawn(|| {
            let clippy = ["clippy", "--quiet", "--all-targets"];
            shell::capture(shell::cargo().args(clippy).args(NATIVE).args(FEATURES).args(STRICT))?;
            shell::capture(shell::cargo().args(["test", "--doc"]).args(NATIVE).args(FEATURES))
        });
        let passed = run_tests(&programs);
        strict.join().expect("Clippy tidak boleh panic")?;
        // Nol test berarti penyaringnya keliru, bukan berarti semuanya baik.
        match passed? {
            0 => Err("tidak ada test yang berjalan".into()),
            passed => Ok(format!("{passed} test di {} program", programs.len())),
        }
    })
}

/// Program test hasil `cargo test --no-run`, dan folder crate-nya.
fn test_programs(messages: &str) -> Vec<(PathBuf, PathBuf)> {
    let text = |line: &str, key: &str| {
        let value = line.split_once(&format!("\"{key}\":\""))?.1;
        Some(PathBuf::from(value.split_once('"')?.0))
    };
    // `target` juga punya kolom `test`, yang bernilai benar untuk program biasa.
    let profile = |line: &str| Some(line.split_once("\"profile\":{")?.1.split_once('}')?.0.contains("\"test\":true"));
    let tests = messages.lines().filter(|line| profile(line) == Some(true));
    tests.filter_map(|line| Some((text(line, "executable")?, text(line, "manifest_path")?.parent()?.into()))).collect()
}

/// Menjalankan semua program test bersamaan di separuh inti, dan menghitung test yang lolos.
fn run_tests(programs: &[(PathBuf, PathBuf)]) -> Result<u32> {
    let next = AtomicUsize::new(0);
    let run = |(program, folder): &(PathBuf, PathBuf)| {
        let mut command = shell::program(&program.to_string_lossy());
        shell::capture(command.current_dir(folder).env("CARGO_MANIFEST_DIR", folder))
    };
    let worker = || {
        let mut outputs = Vec::new();
        while let Some(program) = programs.get(next.fetch_add(1, Ordering::Relaxed)) {
            outputs.push(run(program));
        }
        outputs
    };
    let threads = std::thread::available_parallelism().map_or(2, usize::from).div_ceil(2);
    let outputs: Vec<Result<String>> = std::thread::scope(|scope| {
        let running: Vec<_> = (0..threads).map(|_| scope.spawn(worker)).collect();
        running.into_iter().flat_map(|run| run.join().expect("penjalan test tidak boleh panic")).collect()
    });
    let failures: Vec<String> =
        outputs.iter().filter_map(|output| output.as_ref().err().map(ToString::to_string)).collect();
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    let passed = |output: &String| -> u32 {
        let results = output.lines().filter_map(|line| line.strip_prefix("test result: ok. "));
        results.filter_map(|line| line.split(' ').next()?.parse::<u32>().ok()).sum()
    };
    Ok(outputs.iter().flatten().map(passed).sum())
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
