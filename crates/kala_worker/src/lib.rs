//! Titik masuk Wasm di Web Worker (`KEP-6`): simulasi dan bot, dibungkus untuk JavaScript.
#![cfg(target_arch = "wasm32")]

use js_sys::Uint8Array;
use kala_bot::{Bot, Saved, write as write_saved};
use kala_data::{
    Code, Command, EntityId, GameData, Lineup, PlayerCommand, PointMode, Replay, Scenario, fingerprint, to_json,
};
use kala_sim::{World, run_replay_resumed};
use wasm_bindgen::prelude::*;

/// Pemain di perangkat ini. Multiplayer (M6) akan mengaturnya dari lobi.
const LOCAL_PLAYER: u8 = 0;
/// Panel dihitung ulang tiap sekian tick, cukup untuk mata manusia.
const PANEL_EVERY: u32 = 2;

#[wasm_bindgen]
pub struct Sim {
    world: World,
    bots: Vec<(u8, Bot)>,
    selected: Vec<EntityId>,
    next_seq: u32,
    snapshot: Vec<u8>,
    panel: String,
    panel_is_new: bool,
    /// Kerumunan dan pertempuran uji ditampilkan tanpa kabut.
    viewer: Option<u8>,
    /// Sidik data permainan, untuk simpanan (`TEK-17`).
    content: u64,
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
        let nations = Lineup::new(&nations);
        let level = |player: u8| levels.get(usize::from(player)).map_or("", String::as_str);
        let first = if watch { 0 } else { LOCAL_PLAYER + 1 };
        let seats = (0..players).map(|player| if player < first { "" } else { level(player) });
        let income = data.extra_income(seats);
        let scenario = Scenario::Match {
            seed: seed.into(),
            size,
            kind,
            players,
            ages,
            nations,
            crisis,
            income,
            teams: Scenario::FREE,
        };
        let world = World::new(&data, &scenario);
        let bots = (first..world.player_count())
            .map(|player| (player, Bot::new(data.bot(level(player)), seed.into(), player)))
            .collect();
        Ok(Self::wrap(world, bots, Some(LOCAL_PLAYER), content))
    }

    /// Pelajaran bernomor ini (§8.2). Lawannya hanya isi yang ditempatkan, tanpa bot.
    pub fn start_lesson(data: &[u8], index: u8) -> Result<Sim, JsError> {
        let content = fingerprint(data);
        let world = World::new(&GameData::decode(data)?, &Scenario::Lesson { index });
        Ok(Self::wrap(world, Vec::new(), Some(LOCAL_PLAYER), content))
    }

    /// Melanjutkan simpanan (`TEK-17`). Kalau ditolak, isi kesalahannya kunci teks untuk pemain.
    pub fn resume(data: &[u8], packs: Vec<Uint8Array>, file: &[u8]) -> Result<Sim, JsError> {
        let content = fingerprint(data);
        let saved = Saved::read(&open(data, &packs)?, content, file).map_err(|error| JsError::new(error.key()))?;
        let mut sim = Self::wrap(saved.world, saved.bots, Some(LOCAL_PLAYER), content);
        sim.next_seq = saved.next_seq;
        Ok(sim)
    }

    pub fn save(&self) -> Vec<u8> {
        write_saved(self.content, &self.world, &self.bots, self.next_seq)
    }

    /// Hanya laga yang sedang dimainkan orang dan belum selesai yang pantas disimpan. Pelajaran tidak, supaya
    /// tidak menimpa simpanan otomatis dari pertandingan yang ditinggalkan.
    pub fn is_worth_saving(&self) -> bool {
        self.viewer.is_some()
            && !self.is_over()
            && !self.world.is_lesson()
            && self.bots.iter().all(|(player, _)| *player != LOCAL_PLAYER)
    }

    pub fn is_lesson(&self) -> bool {
        self.world.is_lesson()
    }

    pub fn tick(&self) -> u32 {
        self.world.tick()
    }

    #[wasm_bindgen]
    pub fn crowd(data: &[u8], seed: u32, map_size: u16, units: u32) -> Result<Sim, JsError> {
        let scenario = Scenario::Crowd { seed: seed.into(), map_size, units };
        Ok(Self::wrap(World::new(&GameData::decode(data)?, &scenario), Vec::new(), None, 0))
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
        Ok(Self::wrap(World::new(&GameData::decode(data)?, &scenario), Vec::new(), None, 0))
    }

    fn wrap(world: World, bots: Vec<(u8, Bot)>, viewer: Option<u8>, content: u64) -> Self {
        let mut sim = Self {
            world,
            bots,
            selected: Vec::new(),
            next_seq: 0,
            snapshot: Vec::new(),
            panel: String::new(),
            panel_is_new: false,
            viewer,
            content,
        };
        sim.world.write_snapshot(sim.viewer, &mut sim.snapshot);
        sim.refresh_panel();
        sim
    }

    fn give(&mut self, command: Command) {
        let tick = self.world.tick() + 1;
        self.world.queue(PlayerCommand { tick, player: LOCAL_PLAYER, seq: self.next_seq, command });
        self.next_seq = self.next_seq.wrapping_add(1);
    }

    fn refresh_panel(&mut self) {
        // Yang sudah gugur atau hancur tidak lagi terpilih.
        self.selected.retain(|id| self.world.hit_points(*id).is_some());
        let panel = to_json(&self.world.panel(LOCAL_PLAYER, &self.selected)).unwrap_or_default();
        self.panel_is_new |= panel != self.panel;
        self.panel = panel;
    }

    pub fn step(&mut self) {
        for (player, bot) in &mut self.bots {
            if let Some(command) = bot.act(&self.world.view(*player)) {
                self.world.queue(command);
            }
        }
        self.world.step();
        self.world.write_snapshot(self.viewer, &mut self.snapshot);
        if self.world.tick().is_multiple_of(PANEL_EVERY) {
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
        let command = self.world.point(LOCAL_PLAYER, &self.selected, *mode, kind, (x, y), target, queued);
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
            Some(kind) => self.world.ghost_refusal(LOCAL_PLAYER, &self.selected, kind, x, y),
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
        let alerts = self.world.alerts(LOCAL_PLAYER);
        if alerts.is_empty() { None } else { to_json(&alerts).ok() }
    }

    pub fn is_over(&self) -> bool {
        self.world.is_over()
    }

    pub fn snapshot_len(&self) -> u32 {
        self.snapshot.len() as u32
    }

    /// Menyalin snapshot terakhir ke buffer yang panjangnya tepat `snapshot_len`.
    pub fn copy_snapshot(&self, target: &Uint8Array) {
        target.copy_from(&self.snapshot);
    }

    pub fn map_size(&self) -> u16 {
        self.world.map().size()
    }

    pub fn terrain(&self) -> Vec<u8> {
        self.world.map().terrain().iter().map(|terrain| *terrain as u8).collect()
    }

    /// Satu byte per petak: 0 kosong, selain itu nomor deposit ditambah satu.
    pub fn deposits(&self) -> Vec<u8> {
        let map = self.world.map();
        (0..map.cells() as u32).map(|cell| map.deposit_at(cell).map_or(0, |(deposit, _)| deposit as u8 + 1)).collect()
    }

    /// Kode bangsa tiap pemain.
    pub fn nations(&self) -> Vec<String> {
        self.world.nations().iter().map(Code::to_string).collect()
    }

    /// Tingkat bot tiap pemain, kosong untuk yang dimainkan orang (§9).
    pub fn levels(&self) -> Vec<String> {
        let level = |player: u8| self.bots.iter().find(|(seat, _)| *seat == player).map(|(_, bot)| bot.level().into());
        (0..self.world.player_count()).map(|player| level(player).unwrap_or_default()).collect()
    }

    pub fn player(&self) -> u8 {
        LOCAL_PLAYER
    }

    /// Tempat kamera mulai: kota sendiri, atau tengah peta.
    pub fn focus(&self) -> Vec<i32> {
        let middle = i32::from(self.world.map().size()) * kala_data::TILE / 2;
        let (x, y) = self.world.city_center(LOCAL_PLAYER).unwrap_or((middle, middle));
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
