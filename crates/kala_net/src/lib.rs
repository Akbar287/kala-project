//! Bermain bersama (§12.7): pesan, ruang, dan giliran.
//!
//! Semuanya logika murni. Waktu datang sebagai argumen dan pesan sebagai byte, jadi putusnya jaringan bisa
//! diuji tanpa jaringan. `kala_server` dan worker hanya mengantarkan pesannya.

#[cfg(feature = "play")]
mod chair;
mod limit;
mod link;
mod lobby;
mod message;
mod name;
mod relay;
mod room;
mod rules;

#[cfg(feature = "play")]
pub use chair::Chair;
pub use limit::Bucket;
pub use link::{Board, Event, Link, Standing};
#[cfg(feature = "tooling")]
pub use lobby::typescript;
pub use lobby::{Ask, Problem, RANDOM, RoomView, SeatView, Tell};
pub use message::{
    COPY_PART, Cue, Cues, Down, MAX_COPY, MAX_ORDER, MAX_ORDERS, PROTOCOL, Refusal, Signal, Status, Token, Up,
};
pub use name::clean as clean_name;
pub use relay::Relay;
pub use room::{Catalog, Room};
pub use rules::Rules;

/// Panjang satu tick, dalam milidetik (`KEP-6`).
pub const TICK: u64 = 100;
/// Hash dibandingkan tiap sekian tick (`NET-4`).
pub const HASH_EVERY: u32 = 10;
