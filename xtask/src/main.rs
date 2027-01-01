//! Perintah pengembang Kala. Daftarnya ada di `AGENTS.md`.

mod assets;
mod balance;
mod bench;
mod check;
mod data;
mod det;
mod duel;
mod ladder;
mod matches;
mod net;
mod setup;
mod shell;
mod tempo;
mod wasm;

use shell::{Result, root};
use std::process::ExitCode;

const HELP: &str = "\
Pakai: cargo xtask <perintah>

  setup             memasang alat sesuai versi terkunci
  dev               build debug dan server lokal di http://localhost:5173
    --release       memakai Wasm rilis, untuk mengukur laju gambar
    --lan           bisa dibuka dari ponsel di Wi-Fi yang sama, lewat HTTPS
  check             format, Clippy, test, data, dan TypeScript
  data              memeriksa isi permainan, nama dalam dua bahasa, dan ikonnya
  det               replay emas di native dan Wasm, hash harus sama
    --record        mencatat ulang replay emas (hanya kalau perubahan memang disengaja)
  bench             waktu tick dan ukuran file terhadap anggaran §14.1
  duel              hasil duel unit dibandingkan §5.3 (UJI-3)
    --search N      mencari ukuran badan yang paling cocok selama N detik
    --tune A-B      mencari pengganda matriks untuk unit zaman A sampai B
  match             laga bot tanpa layar
    --games N       jumlah laga (20), --players N (2), --size 0..2, --seed N, --ages 1-10, --verbose
  ladder            persen menang tiap tingkat bot melawan tingkat di bawahnya (§16)
  balance           persen menang tiap bangsa melawan lawan acak di tiga jenis peta (UJI-8)
    --games N       laga tiap bangsa (100), --seed N, --level hard, --nations JPN,EGY hanya
                    mereka yang diukur, --among IDN,MNG,JPN hanya mereka yang bermain
    --part 3/20     satu bagian saja ke berkas --out, lalu disatukan dengan --read
  tempo             menit masuk tiap zaman oleh bot ekonomi dibanding §3.1 (UJI-4)
    --games N       jumlah seed (20), atau --verbose untuk satu laga per menit
  net               laga delapan orang lewat jaringan yang sengaja buruk, tanpa beda hash (UJI-9)
    --minutes N     menit permainan (6), --speed N percepatan jam (5), --seed N,
                    --native N dan --wasm N jumlah pemain di tiap mesin (4 dan 4)
  art               membuat ulang model, animasi, dan ikon, dengan gambar pratinjau di target/art/
  art IDN           hanya pratinjau satu bangsa atau satu kit budaya
  types             menulis ulang tipe pesan, data, dan paket seni untuk web/
  build             build rilis ke dist/
  build --server    server untuk image di deploy/, ke target/image/";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["setup"] => setup::run(),
        ["dev", ref flags @ ..] => dev(flags),
        ["check"] => check::run(),
        ["det"] => det::run(),
        ["det", "--record", ref names @ ..] => det::record(names),
        ["det", "--native"] => det::run_native(),
        ["duel"] => duel::run(),
        ["duel", "--search", seconds] => duel::search(seconds),
        ["duel", "--tune", age] => duel::tune(age),
        ["match", ref options @ ..] => matches::run(options),
        ["match-run", ref options @ ..] => matches::play_all(options),
        ["ladder", ref options @ ..] => ladder::run(options),
        ["ladder-run", ref options @ ..] => ladder::measure(options),
        ["balance", ref options @ ..] => balance::run(options),
        ["balance-run", ref options @ ..] => balance::measure(options),
        ["tempo", ref options @ ..] => tempo::run(options),
        ["tempo-run", ref options @ ..] => tempo::measure(options),
        ["net", ref options @ ..] => net::run(options),
        ["art"] => assets::art(),
        ["art", "umum"] => assets::preview_common(),
        ["art", name] => assets::preview_culture(name),
        ["types"] => assets::write_generated(),
        ["data"] => data::run(),
        ["bench"] => bench::run(),
        // Dipanggil oleh `bench` dari build rilis, bukan oleh orang.
        ["bench-tick"] => bench::native_tick(),
        ["build"] => build(),
        ["build", "--server"] => build_server(),
        _ => Err(HELP.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn dev(flags: &[&str]) -> Result {
    if let Some(unknown) = flags.iter().find(|flag| !["--release", "--lan"].contains(flag)) {
        return Err(format!("opsi tidak dikenal: {unknown}\n\n{HELP}").into());
    }
    assets::write_generated()?;
    wasm::build(if flags.contains(&"--release") { wasm::Profile::Release } else { wasm::Profile::Dev })?;
    let mut vite = shell::npx("vite");
    if flags.contains(&"--lan") {
        vite.env("KALA_LAN", "1");
    }
    // Laga bersama butuh servernya. Vite meneruskan `/ws` ke sana.
    shell::run(shell::cargo().args(["build", "--quiet", "--package", "kala_server"]))?;
    let mut server = shell::program(&root().join("target/debug/kala_server").to_string_lossy())
        .env("KALA_LISTEN", "127.0.0.1:5174")
        .env("KALA_CORE", "web/src/generated/pkg/core.bin")
        .spawn()?;
    let result = shell::run(&mut vite);
    server.kill()?;
    server.wait()?;
    result
}

fn build() -> Result {
    assets::write_generated()?;
    wasm::build(wasm::Profile::Release)?;
    shell::run(shell::npx("vite").arg("build"))
}

/// Server untuk image di `deploy/`, satu berkas tanpa pustaka luar untuk tiap jenis mesin (`TEK-21`).
fn build_server() -> Result {
    const MACHINES: [(&str, &str); 2] =
        [("amd64", "x86_64-unknown-linux-musl"), ("arm64", "aarch64-unknown-linux-musl")];
    let targets = MACHINES.map(|(_, target)| target);
    shell::capture(shell::program("rustup").args(["target", "add"]).args(targets))?;
    let mut cargo = shell::cargo();
    cargo.args([
        "build",
        "--quiet",
        "--profile",
        "server",
        "--package",
        "kala_server",
        "--target-dir",
        "target/server",
    ]);
    shell::run(cargo.args(targets.map(|target| format!("--target={target}"))))?;
    for (machine, target) in MACHINES {
        let folder = root().join("target/image").join(machine);
        std::fs::create_dir_all(&folder)?;
        let made = root().join("target/server").join(target).join("server/kala_server");
        std::fs::copy(made, folder.join("kala_server"))?;
    }
    std::fs::copy(root().join("web/src/generated/pkg/core.bin"), root().join("target/image/core.bin"))
        .map_err(|error| format!("core.bin: {error}. Jalankan `cargo xtask build` dulu"))?;
    Ok(())
}
