//! Pesan antara main thread dan worker. Bentuk TypeScript-nya dibuat dari sini lewat `ts-rs`.
//!
//! Isi biner (perintah, snapshot, peta) dikirim sebagai `ArrayBuffer` yang dipindahkan. Di sisi
//! Rust tipenya hanya penanda, karena pembungkusnya selalu dibuat di TypeScript.

#[cfg(feature = "tooling")]
use ts_rs::TS;

/// Penanda untuk `ArrayBuffer` JavaScript.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "tooling", derive(TS), ts(type = "ArrayBuffer"))]
pub struct Buffer;

/// Pesan dari main thread ke worker.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
pub enum ToWorker {
    Start {
        data: Buffer,
        seed: u32,
        map_size: u16,
        units: u32,
    },
    Command {
        bytes: Buffer,
    },
    /// Mengembalikan buffer snapshot yang sudah dibaca supaya bisa dipakai lagi.
    Recycle {
        buffer: Buffer,
    },
    /// Menjalankan replay emas di browser ini. Hanya dipakai mode ukur.
    VerifyReplays {
        data: Buffer,
        replays: Vec<Buffer>,
    },
}

/// Pesan dari worker ke main thread.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
pub enum FromWorker {
    Map { size: u16, blocked: Buffer },
    Snapshot { buffer: Buffer, tick_ms: f64 },
    Replays { results: Vec<ReplayResult> },
    Failed { message: String },
}

/// Hasil satu replay emas.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct ReplayResult {
    pub name: String,
    pub matches: bool,
    pub final_hash: String,
}

/// Isi file TypeScript yang memuat semua pesan.
#[cfg(feature = "tooling")]
#[must_use]
pub fn typescript() -> String {
    let cfg = ts_rs::Config::new();
    let mut out =
        String::from("// Dibuat otomatis dari crates/kala_data/src/messages.rs oleh `cargo xtask`. Jangan diubah.\n");
    for decl in [Buffer::decl(&cfg), ReplayResult::decl(&cfg), ToWorker::decl(&cfg), FromWorker::decl(&cfg)] {
        out.push_str("\nexport ");
        out.push_str(&decl);
        out.push('\n');
    }
    out
}
