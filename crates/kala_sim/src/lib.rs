//! Simulasi deterministik Kala.
//!
//! Dua perangkat dengan seed dan perintah yang sama harus sampai pada keadaan yang sama persis.
//! Karena itu crate ini hanya memakai bilangan bulat dan urutan iterasi yang tetap (§12.3).

mod avoid;
mod flow;
mod map;
mod replay;
mod rng;
mod units;
mod world;

pub use flow::FlowCache;
pub use map::Map;
pub use replay::{CHECKPOINT_EVERY, run_replay};
pub use rng::Pcg32;
pub use world::World;
