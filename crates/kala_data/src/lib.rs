//! Tipe data yang dipakai bersama oleh simulasi, renderer, dan alat pengembang.
//!
//! Crate ini tidak mengenal simulasi maupun tampilan. Karena itu bentuk `Command` dan `Snapshot`
//! tinggal di sini: keduanya satu-satunya bahasa antara worker dan main thread.

mod command;
mod data;
mod json;
mod messages;
mod replay;
mod snapshot;

pub use command::{Command, EntityId, Formation, PlayerCommand, Stance};
pub use data::{
    AgeDef, BotLevel, BuildingAttack, BuildingDef, BuildingKind, Category, Cluster, Cost, DataError, Deposit,
    DepositDef, Effect, FieldBoost, GameData, Heal, LandUse, MapKind, MapSize, MarketRules, Matrix, Neutral, Resource,
    Rules, Source, Stat, TechDef, Terrain, TerrainDef, TimeOf, UnitClass, UnitDef, UnitStats,
};
pub use json::{JsonError, to_json};
pub use messages::{
    Alert, Amount, Button, FromWorker, Group, Panel, PlayerLine, PointMode, QueueItem, ReplayResult, ResourceLine,
    Selection, Setup, ToWorker,
};
pub use replay::{Checkpoint, Replay, Scenario};
pub use snapshot::{BuildingView, Clip, Snapshot, SnapshotError, SnapshotHeader, SnapshotWriter, UnitView, event};

#[cfg(feature = "tooling")]
pub use data::Sources;
#[cfg(feature = "tooling")]
pub use messages::typescript;

/// Satu petak dalam satuan posisi simulasi (`TEK-1`).
pub const TILE: i32 = 1024;
/// Jumlah tick simulasi per detik (`KEP-4`).
pub const TICKS_PER_SECOND: u32 = 10;
