//! Tipe data yang dipakai bersama oleh simulasi, renderer, dan alat pengembang.
//!
//! Crate ini tidak mengenal simulasi maupun tampilan. Karena itu bentuk `Command` dan `Snapshot`
//! tinggal di sini: keduanya satu-satunya bahasa antara worker dan main thread.

mod art;
mod command;
mod data;
mod json;
mod library;
mod messages;
mod record;
mod replay;
mod save;
mod snapshot;
mod sorting;

pub use art::{
    ArtPack, BONES, CLIP_FPS, ClipRows, Image, KitArt, MeshArt, ModelArt, POSE_TEXELS, POSITION_RANGE, PlayerLook,
    SHEET_COLOURS, SPRITE_CENTER, SPRITE_POSES, SPRITE_SPAN, SPRITE_TURNS, SPRITES_PER_ROW, Skeleton, VERTEX_BYTES,
    building_model, styled_model,
};
pub use command::{Command, EntityId, Focus, Formation, Pact, PlayerCommand, Policy, Stance};
pub use data::{
    Ability, AgeDef, AiRules, Airdrop, AttritionRules, AutonomyDef, Beside, Boon, BotLevel, BotSkill, BuildingAttack,
    BuildingDef, BuildingKind, Category, CenterRules, CityBoost, CityPlan, Cluster, Code, Cost, Cover, Crowd,
    DataError, Deposit, DepositDef, Edge, Effect, FieldBoost, Find, Flood, FocusRules, GameData, Goal, GoodDef, Goods,
    HaulRules, Heal, Healing, HeirloomDef, HeirloomKind, HeroDef, HeroRules, HireRules, Hold, Incident, Item, Kin,
    KitDef, Knack, LakeRules, LandUse, LandmarkDef, LandmarkRules, LateStart, LessonDef, LessonStep, Level, Lineup,
    MAX_POWERS, MAX_PROGRAMS, MapKind, MapSize, MarketRules, Matrix, Menu, MilitiaRules, Missile, Multipliers,
    NationCard, NationDef, NativeBuilding, NativeRules, NativeUnit, Neutral, Order, Origin, PactRules, PolicyRules,
    ProgramDef, Prop, REFERENCE_YEAR, RailRules, Region, Relief, Resource, Role, RoleDef, Route, RuleId, Rules, SEATS,
    Satellite, ScoreRules, Skill, Sort, Source, SpecialRules, Spring, Stat, Status, Style, SwarmRules, TechDef,
    Terrain, TerrainDef, Thing, TownRules, TradeRules, Travel, TrustRules, Tune, UnitClass, UnitDef, UnitStats, What,
    When, Who,
};
pub use json::{JsonError, to_json};
pub use library::{LibraryItem, NationPage};
pub use messages::{
    Alert, Amount, Button, Console, Countdown, Forecast, FromWorker, Group, LessonPanel, Note, OnlineEvent,
    OnlineState, Panel, PlayerLine, PointMode, QueueItem, ReplayResult, ResourceLine, SaveTo, Selection, Setup,
    SiteRefusal, ToWorker,
};
pub use record::{Act, Deed, MatchSetup, Record, RecordInfo};
pub use replay::{Checkpoint, Replay, Scenario};
pub use save::{RECORD_VERSION, SAVE_VERSION, SaveError, SaveInfo, fingerprint, read_save, write_save};
pub use snapshot::{
    BuildingView, Clip, FOG_LEVEL, FOG_ROAD, MarkView, NEUTRAL, NOBODY, ROGUE, Snapshot, SnapshotError, SnapshotHeader,
    SnapshotWriter, UnitView, building_state, event, mark, unit_state,
};
pub use sorting::{sort_by, sort_by_key};

#[cfg(feature = "tooling")]
pub use data::Sources;
#[cfg(feature = "tooling")]
pub use messages::typescript;

/// Satu petak dalam satuan posisi simulasi (`TEK-1`).
pub const TILE: i32 = 1024;
/// Jumlah tick simulasi per detik (`KEP-4`).
pub const TICKS_PER_SECOND: u32 = 10;
