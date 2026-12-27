//! Program server. Pengaturannya lewat lingkungan:
//!
//! - `KALA_LISTEN`: alamat dan port, bawaannya `0.0.0.0:8080`
//! - `KALA_CORE`: berkas `core.bin` dari `cargo xtask build`

// Dengan `panic = "abort"`, satu ruang yang bermasalah mengakhiri laga semua orang.
#[cfg(panic = "abort")]
compile_error!("server dibangun dengan `--profile server`, seperti di `cargo xtask build --server`");

use kala_data::GameData;
use std::process::ExitCode;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

#[tokio::main]
async fn main() -> ExitCode {
    let run = async {
        tokio::select! {
            result = run() => result,
            () = stopped() => Ok(()),
        }
    };
    match run.await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("kala_server: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let setting = |name: &str, usual: &str| std::env::var(name).unwrap_or_else(|_| usual.to_owned());
    let core = setting("KALA_CORE", "core.bin");
    let bytes = std::fs::read(&core).map_err(|error| format!("{core}: {error}"))?;
    let hall = kala_server::hall(&GameData::decode(&bytes)?, 1);
    let listener = TcpListener::bind(setting("KALA_LISTEN", "0.0.0.0:8080")).await?;
    println!("kala_server mendengarkan di {}", listener.local_addr()?);
    kala_server::serve(listener, hall).await?;
    Ok(())
}

/// `docker stop` dan Ctrl+C menghentikan server seketika. Laga yang sedang berjalan ikut berakhir.
async fn stopped() {
    let mut terminate = signal(SignalKind::terminate()).expect("sinyal selalu bisa didengarkan");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
