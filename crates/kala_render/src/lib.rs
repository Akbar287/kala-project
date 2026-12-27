//! Renderer Kala. Hanya mengenal `Snapshot`, data tampilan, dan paket seni, tidak mengenal simulasi.

mod camera;
#[cfg(target_arch = "wasm32")]
mod gpu;
mod ground;
mod look;
mod pick;
mod scene;

pub use camera::{Bounds, Camera};
#[cfg(target_arch = "wasm32")]
pub use gpu::{Gpu, GpuError, Marker};
pub use ground::Ground;
pub use look::Looks;
pub use scene::{Aim, Frame, Ghost, Guide, INSTANCE_FLOATS, SHAPE_FLOATS, SPRITE_FLOATS, Scene};
