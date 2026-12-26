//! Menjalankan program lain dan melaporkan kegagalannya dengan jelas.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Pekerjaan bernama yang boleh berjalan bersama pekerjaan lain.
pub type Job<'a> = (&'a str, Box<dyn FnOnce() -> Result<String> + Send + 'a>);

/// Akar repo. `KALA_ROOT` menunjuk salinan lain, supaya beberapa penulis konten bisa memeriksa `assets/`
/// masing-masing tanpa saling menunggu.
pub fn root() -> PathBuf {
    let here = || PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask ada di dalam repo").to_owned();
    std::env::var_os("KALA_ROOT").map_or_else(here, PathBuf::from)
}

pub fn read(path: &str) -> Result<String> {
    std::fs::read_to_string(root().join(path)).map_err(|error| format!("{path}: {error}").into())
}

/// Menulis file hanya kalau isinya berubah, supaya alat lain tidak ikut membangun ulang.
pub fn write(path: &str, content: &[u8]) -> Result {
    let full = root().join(path);
    if std::fs::read(&full).is_ok_and(|old| old == content) {
        return Ok(());
    }
    std::fs::create_dir_all(full.parent().expect("file selalu di dalam folder"))?;
    std::fs::write(full, content).map_err(|error| format!("{path}: {error}").into())
}

pub fn program(name: &str) -> Command {
    let mut command = Command::new(name);
    command.current_dir(root());
    command
}

pub fn cargo() -> Command {
    program(&std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

/// `wasm-opt` native yang dipasang `setup`, kalau tersedia untuk mesin ini.
pub const NATIVE_WASM_OPT: &str = ".tools/binaryen/bin/wasm-opt";

pub fn wasm_opt() -> Command {
    let native = root().join(NATIVE_WASM_OPT);
    if native.exists() { program(&native.to_string_lossy()) } else { npx("wasm-opt") }
}

/// Alat npm milik `web/`, dijalankan langsung oleh Node tanpa lewat npx.
pub fn npx(tool: &str) -> Command {
    let script = match tool {
        "vite" => "vite/bin/vite.js",
        "tsc" => "typescript/bin/tsc",
        "wasm-opt" => "binaryen/bin/wasm-opt",
        other => other,
    };
    let mut command = program("node");
    command.current_dir(root().join("web")).arg(root().join("web/node_modules").join(script));
    command
}

/// Menjalankan sampai selesai dengan keluaran langsung ke terminal.
pub fn run(command: &mut Command) -> Result {
    let status = command.status().map_err(|error| format!("{}: {error}", describe(command)))?;
    if status.success() { Ok(()) } else { Err(format!("gagal: {}", describe(command)).into()) }
}

/// Menjalankan sampai selesai dan mengembalikan keluarannya. Kalau gagal, keluarannya jadi pesan error.
pub fn capture(command: &mut Command) -> Result<String> {
    let output = command.stdin(Stdio::null()).output().map_err(|error| format!("{}: {error}", describe(command)))?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        return Ok(text);
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    Err(format!("gagal: {}\n{text}{errors}", describe(command)).into())
}

fn describe(command: &Command) -> String {
    let args = command.get_args().map(|arg| arg.to_string_lossy());
    std::iter::once(command.get_program().to_string_lossy()).chain(args).collect::<Vec<_>>().join(" ")
}

/// Menjalankan pekerjaan yang tidak saling bergantung secara bersamaan. Semua tetap dijalankan
/// sampai selesai walaupun ada yang gagal, jadi satu kali jalan memperlihatkan semua masalah.
pub fn together(jobs: Vec<Job>) -> Result {
    let failures: Vec<String> = std::thread::scope(|scope| {
        let running: Vec<_> = jobs
            .into_iter()
            .map(|(name, job)| {
                scope.spawn(move || {
                    let start = Instant::now();
                    let result = job();
                    let seconds = start.elapsed().as_secs_f32();
                    match result {
                        Ok(note) => {
                            println!("  lolos  {name} ({seconds:.1} dtk) {}", note.trim());
                            None
                        }
                        Err(error) => {
                            println!("  GAGAL  {name} ({seconds:.1} dtk)");
                            Some(format!("── {name}\n{error}"))
                        }
                    }
                })
            })
            .collect();
        running.into_iter().filter_map(|job| job.join().expect("pekerjaan tidak boleh panic")).collect()
    });
    if failures.is_empty() { Ok(()) } else { Err(failures.join("\n\n").into()) }
}
