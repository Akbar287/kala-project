//! Simulasi deterministik Kala.
//!
//! Dua perangkat dengan seed dan perintah yang sama harus sampai pada keadaan yang sama persis.
//! Karena itu crate ini hanya memakai bilangan bulat dan urutan iterasi yang tetap (§12.3).

mod ai;
mod air;
mod avoid;
mod boons;
mod buildings;
mod cargo;
mod civics;
mod combat;
mod crisis;
mod cyber;
mod diplomacy;
mod economy;
mod flow;
mod fog;
mod generate;
mod hash;
mod heroes;
mod lane;
mod lesson;
mod map;
mod movement;
mod natives;
mod neutral;
mod orders;
mod panel;
mod players;
mod production;
mod race;
mod rail;
mod replay;
mod rng;
mod rules;
mod save;
mod snapshot;
mod start;
mod tables;
mod territory;
mod trade;
mod trial;
mod trust;
mod units;
mod victory;
mod view;
mod world;

pub use crisis::Warhead;
pub use flow::FlowCache;
pub use lane::Lane;
pub use map::Map;
pub use players::Player;
pub use race::Project;
pub use replay::{CHECKPOINT_EVERY, run_replay, run_replay_resumed};
pub use rng::Pcg32;
pub use trial::{AIR_DUELS, DUEL_AGE, DUEL_BUDGET, DUELS, SHORE_DUELS, air_duel, duel, shore_duel};
pub use view::{Duty, EnemyBuilding, EnemyUnit, OwnBuilding, OwnUnit, Racer, Survey, View};
pub use world::{Ending, Event, World};
