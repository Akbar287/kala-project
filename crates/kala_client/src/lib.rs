//! Titik masuk Wasm di main thread: kamera, perintah, dan renderer.
#![cfg(target_arch = "wasm32")]

use kala_data::{Command, EntityId, TILE};
use kala_render::{Camera, Frame, Gpu, Instances, Marker, Model, Scene};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// Pemain di perangkat ini, sama dengan di worker.
const LOCAL_PLAYER: u8 = 0;

/// GPU yang siap dipasang ke `Client`.
#[wasm_bindgen]
pub struct GpuHandle(Gpu);

/// Menyiapkan GPU untuk kanvas ini. Terpisah dari `Client`, jadi permainan tetap jalan selama GPU
/// dibuat ulang (`TEK-16`).
#[wasm_bindgen]
pub async fn create_gpu(canvas: HtmlCanvasElement, force_gl: bool) -> Result<GpuHandle, JsError> {
    Ok(GpuHandle(Gpu::new(canvas, force_gl).await?))
}

#[wasm_bindgen]
pub struct Client {
    camera: Camera,
    scene: Scene,
    frame: Frame,
    map_size: u16,
    obstacles: Vec<(Model, Instances)>,
    gpu: Option<Gpu>,
    canvas_size: (u32, u32),
    marker: Option<([f32; 2], f64)>,
    last_frame: f64,
}

#[wasm_bindgen]
impl Client {
    #[wasm_bindgen(constructor)]
    pub fn new(map_size: u16, blocked: &[u8]) -> Self {
        Self {
            camera: Camera::new(map_size),
            scene: Scene::default(),
            frame: Frame::default(),
            map_size,
            obstacles: Scene::obstacles(map_size, blocked).into(),
            gpu: None,
            canvas_size: (1, 1),
            marker: None,
            last_frame: 0.0,
        }
    }

    pub fn attach(&mut self, gpu: GpuHandle) {
        let mut gpu = gpu.0;
        gpu.set_obstacles(&self.obstacles);
        gpu.resize(self.canvas_size.0, self.canvas_size.1);
        self.gpu = Some(gpu);
    }

    /// Belum ada GPU, atau GPU-nya hilang.
    pub fn needs_gpu(&self) -> bool {
        self.gpu.as_ref().is_none_or(Gpu::is_lost)
    }

    /// Melepas GPU dengan sengaja, untuk menguji pemulihannya.
    pub fn lose_gpu(&self) {
        if let Some(gpu) = &self.gpu {
            gpu.destroy();
        }
    }

    pub fn backend(&self) -> String {
        self.gpu.as_ref().map_or("", Gpu::backend).to_owned()
    }

    pub fn draw_calls(&self) -> u32 {
        self.gpu.as_ref().map_or(0, Gpu::draw_calls)
    }

    /// Ukuran kanvas dalam piksel CSS dan jumlah piksel layar per piksel CSS.
    pub fn resize(&mut self, width: f32, height: f32, pixel_ratio: f32) {
        self.camera.resize(width, height);
        self.canvas_size = ((width * pixel_ratio) as u32, (height * pixel_ratio) as u32);
        if let Some(gpu) = &mut self.gpu {
            gpu.resize(self.canvas_size.0, self.canvas_size.1);
        }
    }

    pub fn receive(&mut self, snapshot: &[u8], now: f64) -> Result<(), JsError> {
        Ok(self.scene.receive(snapshot, now)?)
    }

    pub fn draw(&mut self, now: f64) {
        let elapsed = ((now - self.last_frame) / 1000.0).clamp(0.0, 0.25) as f32;
        self.last_frame = now;
        self.scene.build(now, elapsed, &self.camera.visible(), &mut self.frame);
        let marker = self.marker.map(|(at, since)| Marker { at, age: ((now - since) / 1000.0) as f32 });
        if let Some(gpu) = self.gpu.as_mut().filter(|gpu| !gpu.is_lost()) {
            gpu.draw(&self.camera, self.map_size, marker, &self.frame);
        }
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.camera.pan(dx, dy);
    }

    pub fn zoom(&mut self, factor: f32, x: f32, y: f32) {
        self.camera.zoom(factor, x, y);
    }

    /// Perintah berjalan untuk semua unit sendiri ke titik layar ini. Kosong kalau di luar peta.
    pub fn move_order(&mut self, x: f32, y: f32, now: f64) -> Option<Vec<u8>> {
        let at = self.camera.ground_at(x, y)?;
        let limit = f32::from(self.map_size);
        if !at.iter().all(|value| (0.0..limit).contains(value)) {
            return None;
        }
        let snapshot = self.scene.snapshot();
        let mine = snapshot.ids.iter().zip(&snapshot.looks).filter(|(_, look)| look[1] == LOCAL_PLAYER);
        let units = mine.map(|(id, _)| EntityId(*id)).collect();
        let [x, y] = at.map(|value| (value * TILE as f32) as i32);
        self.marker = Some((at, now));
        Some(Command::Move { units, x, y }.encode())
    }

    pub fn tick(&self) -> u32 {
        self.scene.snapshot().header.tick
    }

    pub fn unit_count(&self) -> u32 {
        self.scene.snapshot().header.count
    }

    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.scene.snapshot().header.hash)
    }
}
