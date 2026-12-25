//! Memasang alat sesuai versi terkunci di Lampiran C.

use crate::shell::{self, NATIVE_WASM_OPT, Result, root};

const BINDGEN: &str = "0.2.131";

/// Paket resmi `wasm-bindgen` dan SHA-256-nya, supaya unduhan yang berubah langsung ketahuan.
const BINDGEN_PACKAGES: [(&str, &str, &str, &str); 4] = [
    ("macos", "aarch64", "aarch64-apple-darwin", "b3aa94863df5fda275ba85dd57b3efbe594adf3112d2c21b869d6621da964c0a"),
    ("macos", "x86_64", "x86_64-apple-darwin", "562673e35c0bb5932bcf1ee24596156ad6a4e061f6e8661aea9ad93751626dcf"),
    (
        "linux",
        "x86_64",
        "x86_64-unknown-linux-musl",
        "98086fb6ceb07d67906c476c7d1ea86fa1a0c6b8ccf5d1023acdaf7088fec862",
    ),
    (
        "linux",
        "aarch64",
        "aarch64-unknown-linux-musl",
        "7fee020e871fe4dc66dbda572e7a12f3d7d8178e026f7f287802d0c44daf5b42",
    ),
];

/// Rilis native binaryen 134. Tag resminya memang berakhiran `.a`.
const BINARYEN: &str = "version_134.a";
const BINARYEN_PACKAGES: [(&str, &str, &str, &str); 2] = [
    (
        "macos",
        "aarch64",
        "binaryen-version_134.a-arm64-macos",
        "59b85a599916ea2956cf2cd83d7daf26911b3aa695c2102bb1daf39b818d732c",
    ),
    (
        "macos",
        "x86_64",
        "binaryen-version_134.a-x86_64-macos",
        "d79456af91d338282f04bce729445c84da569442b91fb1f0eab2c94175ed99ac",
    ),
];

pub fn run() -> Result {
    println!("Memasang alat:");
    shell::together(vec![
        ("Rust dan target Wasm", Box::new(rust)),
        ("wasm-bindgen", Box::new(bindgen)),
        ("wasm-opt", Box::new(wasm_opt)),
        ("paket npm", Box::new(npm)),
    ])
}

/// `rust-toolchain.toml` sudah membuat rustup memasang versi yang benar. Di sini cukup dicek.
fn rust() -> Result<String> {
    let version = shell::capture(shell::program("rustc").arg("--version"))?;
    let targets = shell::capture(shell::program("rustup").args(["target", "list", "--installed"]))?;
    if !targets.contains(crate::wasm::TARGET) {
        shell::capture(shell::program("rustup").args(["target", "add", crate::wasm::TARGET]))?;
    }
    Ok(version)
}

fn bindgen() -> Result<String> {
    let binary = root().join(".tools/wasm-bindgen");
    let version = || shell::capture(shell::program(&binary.to_string_lossy()).arg("--version"));
    if version().is_ok_and(|text| text.contains(BINDGEN)) {
        return version();
    }
    let host = (std::env::consts::OS, std::env::consts::ARCH);
    let Some((_, _, triple, digest)) = BINDGEN_PACKAGES.iter().find(|package| (package.0, package.1) == host) else {
        let package = format!("wasm-bindgen-cli@{BINDGEN}");
        shell::capture(shell::cargo().args(["install", "--locked", "--root", ".tools/cargo", &package]))?;
        std::fs::copy(root().join(".tools/cargo/bin/wasm-bindgen"), &binary)?;
        return version();
    };
    let folder = format!("wasm-bindgen-{BINDGEN}-{triple}");
    let url = format!("https://github.com/wasm-bindgen/wasm-bindgen/releases/download/{BINDGEN}/{folder}.tar.gz");
    unpack(&url, digest, ".tools", &[&format!("{folder}/wasm-bindgen")])?;
    version()
}

/// Versi native `wasm-opt`. Hasilnya sama dengan versi npm, tetapi sekitar tiga kali lebih cepat.
/// Di mesin lain versi npm yang dipakai, karena paket Linux-nya lebih dari 100 MB.
fn wasm_opt() -> Result<String> {
    let host = (std::env::consts::OS, std::env::consts::ARCH);
    let Some((_, _, name, digest)) = BINARYEN_PACKAGES.iter().find(|package| (package.0, package.1) == host) else {
        return Ok("memakai versi npm".into());
    };
    let version = || shell::capture(shell::program(&root().join(NATIVE_WASM_OPT).to_string_lossy()).arg("--version"));
    if !version().is_ok_and(|text| text.contains(BINARYEN)) {
        let url = format!("https://github.com/WebAssembly/binaryen/releases/download/{BINARYEN}/{name}.tar.gz");
        let files = ["bin/wasm-opt", "lib/libbinaryen.dylib"].map(|file| format!("binaryen-{BINARYEN}/{file}"));
        unpack(&url, digest, ".tools/binaryen", &[&files[0], &files[1]])?;
    }
    version()
}

/// Mengunduh arsip, mencocokkan SHA-256-nya, lalu mengambil hanya berkas yang disebut.
fn unpack(url: &str, digest: &str, into: &str, files: &[&str]) -> Result {
    let folder = root().join(into);
    std::fs::create_dir_all(&folder)?;
    let archive = folder.join("unduhan.tar.gz");
    shell::capture(shell::program("curl").args(["-fsSL", "-o"]).arg(&archive).arg(url))?;
    let sum = shell::capture(shell::program("shasum").args(["-a", "256"]).arg(&archive))?;
    let result = if sum.starts_with(digest) {
        let mut tar = shell::program("tar");
        tar.arg("-xzf").arg(&archive).arg("-C").arg(&folder).arg("--strip-components=1").args(files);
        shell::capture(&mut tar).map(|_| ())
    } else {
        Err(format!("SHA-256 {url} tidak cocok: {sum}").into())
    };
    std::fs::remove_file(&archive)?;
    result
}

fn npm() -> Result<String> {
    let info = shell::capture(shell::program("node").args(["-p", "process.version + ' ' + process.arch"]))?;
    shell::capture(shell::program("npm").args(["ci", "--no-audit", "--no-fund"]).current_dir(root().join("web")))?;
    // Node versi Intel tetap jalan di Mac ARM, tetapi lewat Rosetta dan jauh lebih lambat.
    let native = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let warning =
        if info.contains(native) { "" } else { "  PERINGATAN: bukan versi asli mesin ini, jadi lebih lambat" };
    Ok(format!("Node {}{warning}", info.trim()))
}
