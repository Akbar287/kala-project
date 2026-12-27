//! Titik masuk Wasm di Web Worker (`KEP-6`): simulasi dan bot, dibungkus untuk JavaScript.
#![cfg(target_arch = "wasm32")]

mod online;
mod replay;

use js_sys::Uint8Array;
use kala_bot::{Bot, Playback, Table};
use kala_data::{
    Code, Command, Deed, EntityId, GameData, Lineup, MatchSetup, PointMode, Replay, Scenario, fingerprint, to_json,
};
use kala_sim::{World, run_replay_resumed};
use wasm_bindgen::prelude::*;

/// Pemain di laga yang dimainkan sendirian.
const SOLO: u8 = 0;
/// Panel dihitung ulang tiap sekian tick, cukup untuk mata manusia.
const PANEL_EVERY: u32 = 2;

#[wasm_bindgen]
pub struct Sim {
    table: Table,
    /// Pemain di perangkat ini.
    me: u8,
    selected: Vec<EntityId>,
    snapshot: Vec<u8>,
    panel: String,
    panel_is_new: bool,
    /// Kerumunan dan pertempuran uji ditampilkan tanpa kabut.
    viewer: Option<u8>,
    /// Sidik data permainan, untuk simpanan (`TEK-17`).
    content: u64,
    /// Data dan pengaturan laga bersama. Kosong untuk laga sendirian.
    shared: Option<(GameData, MatchSetup)>,
    /// Nama para pemain laga bersama, untuk rekamannya.
    names: Vec<String>,
    /// Rekaman yang sedang ditonton (`TEK-18`).
    playback: Option<Playback>,
    /// Tick yang terakhir digambar, dan apakah ada yang terlewat sebelumnya.
    drawn: u32,
    skipped: bool,
    /// Gambar ini tidak menyambung yang sebelumnya: melompat di rekaman, atau dari kursi lain.
    jumped: bool,
    /// Perintah yang menunggu dikirim ke server.
    orders: Vec<Command>,
    /// Bot yang memainkan kursi ini lewat jaringan, untuk pengujian (`UJI-9`).
    pilot: Option<Bot>,
}

#[wasm_bindgen]
impl Sim {
    /// Pertandingan lawan bot. `ages` berisi zaman awal dan akhir, `watch` membuat bot juga memainkan
    /// pihak pemain ini.
    #[wasm_bindgen]
    #[expect(clippy::too_many_arguments, reason = "isi pesan mulai dari TypeScript, satu per satu")]
    pub fn start_match(
        data: &[u8],
        packs: Vec<Uint8Array>,
        seed: u32,
        size: u8,
        kind: u8,
        players: u8,
        levels: Vec<String>,
        ages: &[u8],
        nations: Vec<String>,
        crisis: bool,
        watch: bool,
    ) -> Result<Sim, JsError> {
        let content = fingerprint(data);
        let data = open(data, &packs)?;
        // Kode yang tidak dikenal menjadi bangsa umum, bukan kesalahan.
        let nations: Vec<Code> = nations.iter().map(|code| Code::new(code).unwrap_or_default()).collect();
        let ages = [ages.first().copied().unwrap_or(1), ages.get(1).copied().unwrap_or(GameData::AGES)];
        let watched = levels.first().cloned().unwrap_or_default();
        let levels = std::iter::once(if watch { watched } else { String::new() }).chain(levels.into_iter().skip(1));
        let setup = MatchSetup {
            seed: seed.into(),
            size,
            kind,
            players,
            ages,
            nations: Lineup::new(&nations),
            crisis,
            teams: Scenario::FREE,
            levels: levels.take(players.into()).collect(),
            stand_in: String::new(),
        };
        Ok(Self::wrap(Table::start(&data, setup), SOLO, Some(SOLO), content))
    }

    /// Pelajaran bernomor ini (§8.2). Lawannya hanya isi yang ditempatkan, tanpa bot.
    pub fn start_lesson(data: &[u8], index: u8) -> Result<Sim, JsError> {
        let content = fingerprint(data);
        let world = World::new(&GameData::decode(data)?, &Scenario::Lesson { index });
        Ok(Self::wrap(Table::of(world, Vec::new()), SOLO, Some(SOLO), content))
    }

    /// Melanjutkan simpanan (`TEK-17`). Kalau ditolak, isi kesalahannya kunci teks untuk pemain.
    pub fn resume(build: &str, data: &[u8], packs: Vec<Uint8Array>, file: &[u8]) -> Result<Sim, JsError> {
        let content = fingerprint(data);
        let build = u64::from_str_radix(build, 16)?;
        let table = Table::read(&open(data, &packs)?, content, build, file);
        let table = table.map_err(|error| JsError::new(error.key()))?;
        Ok(Self::wrap(table, SOLO, Some(SOLO), content))
    }

    /// `build` adalah sidik versi permainan ini.
    pub fn save(&self, build: &str) -> Result<Vec<u8>, JsError> {
        Ok(self.table.write(self.content, u64::from_str_radix(build, 16)?, self.me))
    }

    /// Hanya laga yang sedang dimainkan orang dan belum selesai yang pantas disimpan. Pelajaran tidak, supaya
    /// tidak menimpa simpanan otomatis dari pertandingan yang ditinggalkan.
    pub fn is_worth_saving(&self) -> bool {
        self.shared.is_none()
            && self.playback.is_none()
            && self.viewer.is_some()
            && !self.is_over()
            && !self.table.world.is_lesson()
            && !self.table.has_own_bot(self.me)
    }

    pub fn is_lesson(&self) -> bool {
        self.table.world.is_lesson()
    }

    pub fn tick(&self) -> u32 {
        self.table.world.tick()
    }

    #[wasm_bindgen]
    pub fn crowd(data: &[u8], seed: u32, map_size: u16, units: u32) -> Result<Sim, JsError> {
        let scenario = Scenario::Crowd { seed: seed.into(), map_size, units };
        Ok(Self::scene(World::new(&GameData::decode(data)?, &scenario)))
    }

    #[wasm_bindgen]
    pub fn battle(
        data: &[u8],
        seed: u32,
        map_size: u16,
        units: u32,
        players: u8,
        combined: bool,
    ) -> Result<Sim, JsError> {
        let seed = seed.into();
        let scenario = if combined {
            Scenario::Combined { seed, map_size, units, players }
        } else {
            Scenario::Battle { seed, map_size, units, players }
        };
        Ok(Self::scene(World::new(&GameData::decode(data)?, &scenario)))
    }

    /// Adegan uji tanpa kabut dan tanpa bot.
    fn scene(world: World) -> Self {
        Self::wrap(Table::of(world, Vec::new()), SOLO, None, 0)
    }

    fn wrap(table: Table, me: u8, viewer: Option<u8>, content: u64) -> Self {
        let table_tick = table.world.tick();
        let mut sim = Self {
            table,
            me,
            selected: Vec::new(),
            snapshot: Vec::new(),
            panel: String::new(),
            panel_is_new: false,
            viewer,
            content,
            shared: None,
            names: Vec::new(),
            playback: None,
            drawn: table_tick,
            skipped: false,
            jumped: false,
            orders: Vec::new(),
            pilot: None,
        };
        sim.table.world.write_full_snapshot(sim.viewer, &mut sim.snapshot);
        sim.refresh_panel();
        sim
    }

    fn give(&mut self, command: Command) {
        if self.playback.is_some() {
            // Yang ditonton tidak bisa diubah.
        } else if self.shared.is_some() {
            // Berlaku setelah server memasukkannya ke giliran (`NET-2`).
            self.orders.push(command);
        } else {
            self.table.give(self.me, Deed::Order(command));
        }
    }

    fn refresh_panel(&mut self) {
        // Yang sudah gugur atau hancur tidak lagi terpilih.
        self.selected.retain(|id| self.table.world.hit_points(*id).is_some());
        let panel = to_json(&self.table.world.panel(self.me, &self.selected)).unwrap_or_default();
        self.panel_is_new |= panel != self.panel;
        self.panel = panel;
    }

    pub fn step(&mut self) {
        self.table.step();
        self.refresh();
    }

    /// Menyiapkan gambar dan panel dari keadaan sekarang.
    pub fn refresh(&mut self) {
        let tick = self.table.world.tick();
        self.skipped = self.jumped || !(self.drawn..=self.drawn + 1).contains(&tick);
        self.drawn = tick;
        if self.skipped {
            self.table.world.write_full_snapshot(self.viewer, &mut self.snapshot);
        } else {
            self.table.world.write_snapshot(self.viewer, &mut self.snapshot);
        }
        if self.playback.is_some() || self.table.world.tick().is_multiple_of(PANEL_EVERY) {
            self.refresh_panel();
        }
    }

    pub fn select(&mut self, ids: &[u32]) {
        self.selected = ids.iter().map(|id| EntityId(*id)).collect();
        self.refresh_panel();
    }

    /// Klik di peta untuk yang sedang dipilih. `mode` mengikuti urutan [`PointMode`]. Hasilnya salah
    /// kalau klik itu tidak menjadi perintah, misalnya terjun di tempat yang tidak terlihat.
    pub fn point(&mut self, mode: u8, kind: u8, x: i32, y: i32, target: Option<u32>, queued: bool) -> bool {
        let Some(mode) = PointMode::ALL.get(usize::from(mode)) else { return false };
        let target = target.map(EntityId);
        let command = self.table.world.point(self.me, &self.selected, *mode, kind, (x, y), target, queued);
        let known = command.is_some();
        if let Some(command) = command {
            self.give(command);
        }
        known
    }

    /// Tombol panel. Teks yang rusak diabaikan.
    pub fn press(&mut self, command: &str) {
        if let Some(command) = Command::from_hex(command) {
            self.give(command);
        }
    }

    pub fn resign(&mut self) {
        self.give(Command::Resign);
    }

    /// Kunci teks alasannya kalau bangunan ini tidak boleh berdiri di sini.
    pub fn site_refusal(&self, kind: u8, x: i32, y: i32) -> Option<String> {
        let kind = kala_data::BuildingKind::ALL.get(usize::from(kind)).copied();
        let refusal = match kind {
            Some(kind) => self.table.world.ghost_refusal(self.me, &self.selected, kind, x, y),
            None => Some(kala_data::SiteRefusal::Unavailable),
        };
        refusal.map(|refusal| refusal.key().to_owned())
    }

    /// Panel sebagai JSON kalau berubah sejak terakhir diambil.
    pub fn take_panel(&mut self) -> Option<String> {
        std::mem::take(&mut self.panel_is_new).then(|| self.panel.clone())
    }

    /// Kabar dari tick terakhir sebagai JSON, kalau ada.
    pub fn alerts(&self) -> Option<String> {
        let alerts = self.table.world.alerts(self.me);
        if alerts.is_empty() { None } else { to_json(&alerts).ok() }
    }

    /// Hash keadaan, untuk pengujian.
    pub fn hash(&self) -> String {
        format!("{:016x}", self.table.world.state_hash())
    }

    pub fn is_over(&self) -> bool {
        self.table.world.is_over()
    }

    pub fn snapshot_len(&self) -> u32 {
        self.snapshot.len() as u32
    }

    /// Menyalin snapshot terakhir ke buffer yang panjangnya tepat `snapshot_len`.
    pub fn copy_snapshot(&self, target: &Uint8Array) {
        target.copy_from(&self.snapshot);
    }

    /// Ada tick yang tidak digambar, jadi kabar kecil di dalamnya tidak sampai ke tampilan.
    pub fn has_skipped(&self) -> bool {
        self.skipped
    }

    /// Benar sekali saja setelah melompat di rekaman atau berganti kursi.
    pub fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.jumped)
    }

    pub fn map_size(&self) -> u16 {
        self.table.world.map().size()
    }

    pub fn terrain(&self) -> Vec<u8> {
        self.table.world.map().terrain().iter().map(|terrain| *terrain as u8).collect()
    }

    /// Satu byte per petak: 0 kosong, selain itu nomor deposit ditambah satu.
    pub fn deposits(&self) -> Vec<u8> {
        let map = self.table.world.map();
        (0..map.cells() as u32).map(|cell| map.deposit_at(cell).map_or(0, |(deposit, _)| deposit as u8 + 1)).collect()
    }

    /// Kode bangsa tiap pemain.
    pub fn nations(&self) -> Vec<String> {
        self.table.world.nations().iter().map(Code::to_string).collect()
    }

    /// Tingkat bot tiap pemain, kosong untuk yang dimainkan orang (§9).
    pub fn levels(&self) -> Vec<String> {
        self.table.levels()
    }

    pub fn player(&self) -> u8 {
        self.me
    }

    /// Tempat kamera mulai: kota sendiri, atau tengah peta.
    pub fn focus(&self) -> Vec<i32> {
        let middle = i32::from(self.table.world.map().size()) * kala_data::TILE / 2;
        let (x, y) = self.table.world.city_center(self.me).unwrap_or((middle, middle));
        vec![x, y]
    }
}

/// Data umum ditambah paket bangsa yang ikut bermain (`TEK-19`).
fn open(data: &[u8], packs: &[Uint8Array]) -> Result<GameData, JsError> {
    let mut data = GameData::decode(data)?;
    packs.iter().try_for_each(|pack| data.enlist(&pack.to_vec()))?;
    Ok(data)
}

/// Tanpa ini, kesalahan di Rust hanya terlihat sebagai "unreachable".
#[wasm_bindgen(start)]
fn explain_panics() {
    std::panic::set_hook(Box::new(|info| wasm_bindgen::throw_str(&info.to_string())));
}

/// Hasil menjalankan satu replay emas di mesin Wasm ini (`UJI-2`), dengan simpan dan muat di tengahnya
/// (`TEK-17`).
#[wasm_bindgen]
pub struct GoldenRun {
    name: String,
    first_difference: Option<u32>,
    final_hash: u64,
}

#[wasm_bindgen]
impl GoldenRun {
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Tick pertama yang hash-nya berbeda dari replay emas, atau `undefined` kalau semuanya sama.
    #[wasm_bindgen(getter)]
    pub fn first_difference(&self) -> Option<u32> {
        self.first_difference
    }

    #[wasm_bindgen(getter)]
    pub fn final_hash(&self) -> String {
        format!("{:016x}", self.final_hash)
    }
}

#[wasm_bindgen]
pub fn run_golden(data: &[u8], replay: &[u8]) -> Result<GoldenRun, JsError> {
    let replay = Replay::decode(replay)?;
    let result = run_replay_resumed(&GameData::decode(data)?, &replay);
    Ok(GoldenRun {
        first_difference: replay.first_difference(&result),
        final_hash: result.last().map_or(0, |point| point.hash),
        name: replay.name,
    })
}
