//! Renderer Kala. Hanya mengenal `Snapshot`, tidak mengenal simulasi.

mod camera;
#[cfg(target_arch = "wasm32")]
mod gpu;
mod mesh;
mod scene;

pub use camera::{Bounds, Camera};
#[cfg(target_arch = "wasm32")]
pub use gpu::{Gpu, GpuError, Marker};
pub use mesh::{Mesh, Model};
pub use scene::{Frame, Instances, Scene};
