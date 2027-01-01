//! Titik masuk Wasm di main thread: kamera, pilihan, dan renderer.
#![cfg(target_arch = "wasm32")]

use js_sys::Uint8Array;
use kala_data::{
    ArtPack, Code, GameData, Lineup, NationCard, NationDef, Record, TILE, fingerprint, read_save, to_json,
};
use kala_render::{Aim, Camera, Frame, Ghost, Gpu, Ground, Guide, Looks, Marker, Scene};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

/// GPU yang siap dipasang ke `Client`.
#[wasm_bindgen]
pub struct GpuHandle(Gpu);

/// Menyiapkan GPU untuk kanvas ini. Terpisah dari `Client`, jadi permainan tetap jalan selama GPU
/// dibuat ulang (`TEK-16`).
#[wasm_bindgen]
pub async fn create_gpu(canvas: HtmlCanvasElement, force_gl: bool) -> Result<GpuHandle, JsError> {
    Ok(GpuHandle(Gpu::new(canvas, force_gl).await?))
}

/// Paket seni inti, dibaca sekali dan dipakai semua pertandingan.
#[wasm_bindgen]
pub struct Art(ArtPack);

#[wasm_bindgen]
impl Art {
    #[wasm_bindgen(constructor)]
    pub fn new(bytes: &[u8]) -> Result<Art, JsError> {
        Ok(Self(ArtPack::decode(bytes)?))
    }

    /// Paket baru untuk satu laga: isi paket ini ditambah paket kit dan bangsa yang ikut (`TEK-19`).
    pub fn joined(&self, packs: Vec<Uint8Array>) -> Result<Art, JsError> {
        let mut whole = self.0.clone();
        for pack in packs {
            whole.join(ArtPack::decode(&pack.to_vec())?);
        }
        Ok(Self(whole))
    }

    /// Lembar ikon RGBA. Bagian berwarna pemain sudah diwarnai untuk `player`.
    pub fn icons(&self, player: u8) -> Vec<u8> {
        let look = &self.0.players[usize::from(player) % self.0.players.len()];
        let tint = [16, 8, 0].map(|shift| (look.colour >> shift) & 0xff);
        let mut pixels = self.0.icons.pixels.clone();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            if pixel[3] == 255 {
                for (value, tint) in pixel.iter_mut().zip(tint) {
                    *value = (u32::from(*value) * tint / 255) as u8;
                }
            }
            pixel[3] = if pixel[3] == 0 { 0 } else { 255 };
        }
        pixels
    }

    pub fn icon_names(&self) -> Vec<String> {
        self.0.icon_names.clone()
    }

    /// Lebar, tinggi, dan sisi satu ikon dalam piksel.
    pub fn icon_sizes(&self) -> Vec<u32> {
        let icons = &self.0.icons;
        vec![icons.width() as u32, icons.height() as u32, icons.cell.into()]
    }

    /// Zaman pertama tiap gaya bangunan (`ZMN-3`).
    pub fn building_styles(&self) -> Vec<u8> {
        self.0.styles.clone()
    }

    /// Zaman pertama tiap gaya satu kit budaya, atau kosong kalau kitnya tidak dimuat (`BGS-17`).
    pub fn kit_styles(&self, kit: &str) -> Vec<u8> {
        self.0.kits.iter().find(|known| known.id == kit).map_or(Vec::new(), |kit| kit.styles.clone())
    }

    /// Warna tiap pemain, lalu pola panjinya.
    pub fn players(&self) -> Vec<u32> {
        self.0.players.iter().flat_map(|look| [look.colour, look.pattern.into()]).collect()
    }
}

#[wasm_bindgen]
pub struct Client {
    camera: Camera,
    scene: Scene,
    ground: Ground,
    frame: Frame,
    player: u8,
    gpu: Option<Gpu>,
    canvas_size: (u32, u32),
    marker: Option<([f32; 2], bool, f64)>,
    last_frame: f64,
}

#[wasm_bindgen]
impl Client {
    #[wasm_bindgen(constructor)]
    #[expect(clippy::too_many_arguments, reason = "isi pesan peta dari worker, satu per satu")]
    pub fn new(
        data: &[u8],
        packs: Vec<Uint8Array>,
        nations: Vec<String>,
        art: &Art,
        size: u16,
        terrain: &[u8],
        deposits: &[u8],
        player: u8,
    ) -> Result<Client, JsError> {
        let mut data = GameData::decode(data)?;
        packs.iter().try_for_each(|pack| data.enlist(&pack.to_vec()))?;
        // Nomor unit di snapshot mengikuti susunan yang sama seperti di simulasi (`TEK-19`).
        let nations: Vec<Code> = nations.iter().map(|code| Code::new(code).unwrap_or_default()).collect();
        let lineup = Lineup::new(&nations);
        let looks = Looks::new(&data.joined(&lineup), &art.0, &lineup).ok_or(JsError::new("paket seni tidak cocok"))?;
        let ground = Ground::new(&looks, size, terrain, deposits);
        Ok(Self {
            camera: Camera::new(size),
            scene: Scene::new(looks),
            ground,
            frame: Frame::default(),
            player,
            gpu: None,
            canvas_size: (1, 1),
            marker: None,
            last_frame: 0.0,
        })
    }

    /// Melihat dari kursi pemain lain, saat menonton ulang (`TEK-18`).
    pub fn watch_as(&mut self, player: u8) {
        self.player = player;
    }

    pub fn attach(&mut self, gpu: GpuHandle, art: &Art) {
        let mut gpu = gpu.0;
        gpu.load(&art.0, &self.ground);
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
        Ok(self.scene.receive(snapshot, now, &mut self.ground)?)
    }

    /// Ada tick yang tidak digambar, jadi medan dan sumber daya di peta disamakan. `jumped` kalau gambar
    /// berikutnya dari tempat lain di rekaman, atau dari kursi lain (`TEK-18`).
    pub fn restore(&mut self, terrain: &[u8], deposits: &[u8], jumped: bool) {
        self.ground.restore(terrain, deposits);
        if jumped {
            self.scene.forget(&mut self.ground);
        }
    }

    pub fn draw(&mut self, now: f64) {
        let elapsed = ((now - self.last_frame) / 1000.0).clamp(0.0, 0.25) as f32;
        self.last_frame = now;
        self.scene.build(now, elapsed, &self.camera, &mut self.ground, &mut self.frame);
        let marker = self.marker.map(|(at, attack, since)| Marker { at, attack, age: ((now - since) / 1000.0) as f32 });
        if let Some(gpu) = self.gpu.as_mut().filter(|gpu| !gpu.is_lost()) {
            // Waktu berputar tiap seribu detik supaya riak air tetap halus dalam angka 32-bit.
            let seconds = (now / 1000.0 % 1000.0) as f32;
            gpu.draw(&self.camera, marker, seconds, &self.ground, &self.frame);
        }
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.camera.pan(dx, dy);
    }

    pub fn zoom(&mut self, factor: f32, x: f32, y: f32) {
        self.camera.zoom(factor, x, y);
    }

    /// Menaruh satu titik peta di tengah layar, dalam petak.
    pub fn look_at(&mut self, x: f32, y: f32) {
        self.camera.look_at(x, y);
    }

    /// Titik peta di bawah satu posisi layar, dalam satuan simulasi. Kosong kalau di luar peta.
    pub fn ground(&self, x: f32, y: f32) -> Option<Vec<i32>> {
        let at = self.camera.ground_at(x, y)?;
        let limit = f32::from(self.ground.size());
        at.iter()
            .all(|value| (0.0..limit).contains(value))
            .then(|| at.map(|value| (value * TILE as f32) as i32).to_vec())
    }

    /// Entitas di bawah satu posisi layar, atau 0.
    pub fn pick(&self, x: f32, y: f32) -> Option<u32> {
        self.scene.pick(&self.camera, x, y)
    }

    pub fn pick_box(&self, from_x: f32, from_y: f32, to_x: f32, to_y: f32) -> Vec<u32> {
        self.scene.pick_box(&self.camera, self.player, [from_x, from_y], [to_x, to_y])
    }

    pub fn pick_same(&self, id: u32) -> Vec<u32> {
        self.scene.pick_same(&self.camera, id)
    }

    pub fn army(&self) -> Vec<u32> {
        self.scene.army(self.player)
    }

    pub fn is_own(&self, id: u32) -> bool {
        self.scene.owner_of(id) == Some(self.player)
    }

    /// Bangunan ini tempat kerja, rusak, atau belum jadi.
    pub fn takes_workers(&self, id: u32) -> bool {
        self.scene.takes_workers(id)
    }

    /// Letak satu entitas dalam petak.
    pub fn position_of(&self, id: u32) -> Option<Vec<f32>> {
        self.scene.position_of(id).map(|at| at.to_vec())
    }

    pub fn select(&mut self, ids: &[u32]) {
        self.scene.select(ids);
    }

    /// Petak sudut kiri atas bangunan yang berpusat di satu posisi layar.
    pub fn footprint(&self, kind: u8, x: f32, y: f32) -> Option<Vec<i32>> {
        self.scene.footprint(kind, self.camera.ground_at(x, y)?).map(|at| at.to_vec())
    }

    pub fn show_ghost(&mut self, kind: u8, x: i32, y: i32, allowed: bool) {
        self.scene.set_ghost(Some(Ghost { kind, owner: self.player, x, y, allowed }));
    }

    /// Lingkaran sasaran di sekitar satu titik, dalam satuan simulasi, dengan jari-jari dalam petak.
    pub fn show_aim(&mut self, x: i32, y: i32, radius: f32) {
        self.scene.set_aim(Some(Aim { at: [x, y].map(|value| value as f32 / TILE as f32), radius }));
    }

    /// Lingkaran penunjuk pelajaran (§8.2), dalam satuan simulasi.
    pub fn show_guide(&mut self, x: i32, y: i32, radius: i32, still: bool) {
        let tiles = |value: i32| value as f32 / TILE as f32;
        self.scene.set_guide(Some(Guide { at: [tiles(x), tiles(y)], radius: tiles(radius), still }));
    }

    pub fn hide_guide(&mut self) {
        self.scene.set_guide(None);
    }

    /// Menghilangkan bayangan bangunan dan lingkaran sasaran.
    pub fn hide_ghost(&mut self) {
        self.scene.set_ghost(None);
        self.scene.set_aim(None);
    }

    /// Menandai titik perintah di tanah, dalam satuan simulasi.
    pub fn mark(&mut self, x: i32, y: i32, attack: bool, now: f64) {
        self.marker = Some(([x, y].map(|value| value as f32 / TILE as f32), attack, now));
    }

    /// Peta mini RGBA, satu piksel per petak.
    pub fn minimap(&self) -> Vec<u8> {
        self.ground.minimap(&self.scene.tints(), self.scene.dots(self.ground.size()))
    }

    /// Empat sudut layar di peta, dalam petak: x dan y bergantian.
    pub fn corners(&self) -> Vec<f32> {
        self.camera.corners().concat()
    }

    pub fn tick(&self) -> u32 {
        self.scene.snapshot().header.tick
    }

    pub fn unit_count(&self) -> u32 {
        self.scene.snapshot().header.units
    }

    pub fn state_hash(&self) -> String {
        format!("{:016x}", self.scene.snapshot().header.hash)
    }
}

/// Tanpa ini, kesalahan di Rust hanya terlihat sebagai "unreachable".
#[wasm_bindgen(start)]
fn explain_panics() {
    std::panic::set_hook(Box::new(|info| wasm_bindgen::throw_str(&info.to_string())));
}

/// Kunci teks semua zaman, urut dari zaman 1 (`ZMN-5`).
#[wasm_bindgen]
pub fn age_choices(data: &[u8]) -> Result<Vec<String>, JsError> {
    let data = GameData::decode(data)?;
    Ok(data.ages.iter().take(data.max_age.into()).map(|age| format!("age-{}", age.id)).collect())
}

/// Ringkasan simpanan (`TEK-17`) sebagai JSON. Kalau ditolak, isi kesalahannya kunci teks untuk pemain.
#[wasm_bindgen]
pub fn save_info(data: &[u8], file: &[u8]) -> Result<String, JsError> {
    let (info, _) = read_save(fingerprint(data), file).map_err(|error| JsError::new(error.key()))?;
    Ok(to_json(&info)?)
}

/// Ringkasan rekaman (`TEK-18`) sebagai JSON. `build` adalah sidik versi permainan. Kalau ditolak, isi
/// kesalahannya kunci teks untuk pemain.
#[wasm_bindgen]
pub fn record_info(build: &str, file: &[u8]) -> Result<String, JsError> {
    let record = Record::read(u64::from_str_radix(build, 16)?, file).map_err(|error| JsError::new(error.key()))?;
    Ok(to_json(&record.info())?)
}

/// Jenis peta (`PETA-2`), urut seperti di data: namanya, lalu 1 kalau lawannya di seberang laut.
#[wasm_bindgen]
pub fn kind_choices(data: &[u8]) -> Result<Vec<String>, JsError> {
    let data = GameData::decode(data)?;
    Ok(data.map_kinds.iter().map(|kind| format!("{}:{}", kind.id, u8::from(kind.is_overseas()))).collect())
}

/// Tingkat bot yang ditawarkan (§9), dari yang paling mudah: namanya, lalu tambahan pemasukannya dalam persen.
#[wasm_bindgen]
pub fn level_choices(data: &[u8]) -> Result<Vec<String>, JsError> {
    let data = GameData::decode(data)?;
    let offered = data.bots.iter().filter(|level| !level.hidden);
    Ok(offered.map(|level| format!("{}:{}", level.id, level.income)).collect())
}

/// Nama semua pelajaran (§8.2), urut seperti di data.
#[wasm_bindgen]
pub fn lesson_choices(data: &[u8]) -> Result<Vec<String>, JsError> {
    let data = GameData::decode(data)?;
    Ok(data.lessons.iter().map(|lesson| lesson.id.clone()).collect())
}

/// Bangsa yang bisa dipilih (`BGS-2`): kode, kit, wilayah, tingkat, lalu gaya mainnya, dipisah titik dua.
#[wasm_bindgen]
pub fn nation_choices(data: &[u8]) -> Result<Vec<String>, JsError> {
    let data = GameData::decode(data)?;
    let line = |card: &NationCard| {
        let region = data.kits.iter().find(|kit| kit.id == card.kit).map_or("", |kit| kit.region.id());
        let styles: Vec<&str> = card.styles.iter().map(|style| style.id()).collect();
        format!("{}:{}:{region}:{:?}:{}", card.code, card.kit, card.level, styles.join(","))
    };
    Ok(data.roster.iter().map(line).collect())
}

/// Isi satu bangsa untuk Pustaka (`UI-7`), sebagai JSON `NationPage`.
#[wasm_bindgen]
pub fn nation_page(data: &[u8], pack: &[u8]) -> Result<String, JsError> {
    Ok(to_json(&NationDef::decode(pack)?.page(&GameData::decode(data)?))?)
}

/// Pilihan ukuran peta (`PETA-1`): nama, sisi, dan jumlah pemain, dipisah titik dua.
#[wasm_bindgen]
pub fn map_choices(data: &[u8]) -> Result<Vec<String>, JsError> {
    let data = GameData::decode(data)?;
    Ok(data.map_sizes.iter().map(|map| format!("{}:{}:{}", map.id, map.size, map.players)).collect())
}
