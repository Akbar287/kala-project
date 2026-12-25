//! Tipe data yang dipakai bersama oleh simulasi, renderer, dan alat pengembang.
//!
//! Crate ini tidak mengenal simulasi maupun tampilan. Karena itu bentuk `Command` dan `Snapshot`
//! tinggal di sini: keduanya satu-satunya bahasa antara worker dan main thread.

mod command;
mod data;
mod messages;
mod replay;
mod snapshot;

pub use command::{Command, EntityId, PlayerCommand};
pub use data::{DataError, GameData, UnitClass, UnitStats};
pub use messages::{FromWorker, ReplayResult, ToWorker};
pub use replay::{Checkpoint, Replay, Scenario};
pub use snapshot::{Snapshot, SnapshotError, SnapshotHeader, SnapshotWriter};

#[cfg(feature = "tooling")]
pub use messages::typescript;

/// Satu petak dalam satuan posisi simulasi (`TEK-1`).
pub const TILE: i32 = 1024;
/// Jumlah tick simulasi per detik (`KEP-4`).
pub const TICKS_PER_SECOND: u32 = 10;
