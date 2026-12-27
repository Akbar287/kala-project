//! `cargo xtask net`: laga delapan orang lewat jaringan yang sengaja buruk (`UJI-9`).

use crate::shell::{self, Result, root};
use crate::{assets, wasm};

/// Versi singkat untuk tiap push: jamnya dipercepat supaya selesai dalam satu sampai dua menit.
const SHORT: [&str; 4] = ["--minutes", "6", "--speed", "5"];

/// Opsi diteruskan ke penguji: `--minutes`, `--speed`, `--seed`, `--native`, `--wasm`.
pub fn run(options: &[&str]) -> Result {
    assets::write_generated_binaries()?;
    let mut build = shell::cargo();
    build.args(["build", "--quiet", "--release", "--package", "kala_server", "--example", "storm"]);
    // Pemain Wasm dan native dikompilasi bersamaan, karena folder target-nya berbeda.
    let (module, native) = std::thread::scope(|scope| {
        let module = scope.spawn(wasm::build_worker_for_node);
        let native = shell::run(&mut build);
        (module.join().expect("pekerjaan tidak boleh panic"), native)
    });
    native?;
    let mut storm = shell::program(&root().join("target/release/examples/storm").to_string_lossy());
    storm.arg("--script").arg(root().join("web/scripts/net.mjs")).arg("--module").arg(module?);
    storm.args(["--core", "web/src/generated/pkg/core.bin", "--nations", "web/src/generated/pkg/nations"]);
    // Yang ditulis lebih dulu yang dipakai, jadi pilihan pengguna mendahului bawaannya.
    println!("Laga bersama lewat jaringan buruk (UJI-9):");
    shell::run(storm.args(options).args(SHORT))
}
