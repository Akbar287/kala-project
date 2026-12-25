//! Titik masuk Wasm di Web Worker (`KEP-6`): membungkus simulasi untuk JavaScript.
#![cfg(target_arch = "wasm32")]

use js_sys::Uint8Array;
use kala_data::{Command, GameData, PlayerCommand, Replay, Scenario};
use kala_sim::{World, run_replay};
use wasm_bindgen::prelude::*;

/// Pemain di perangkat ini. Pemain lain baru ada bersama bot di M1.
const LOCAL_PLAYER: u8 = 0;

#[wasm_bindgen]
pub struct Sim {
    world: World,
    next_seq: u32,
    snapshot: Vec<u8>,
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new(data: &[u8], seed: u32, map_size: u16, units: u32) -> Result<Sim, JsError> {
        let data = GameData::decode(data)?;
        let world = World::new(&data, &Scenario { seed: seed.into(), map_size, units });
        let mut snapshot = Vec::new();
        world.write_snapshot(&mut snapshot);
        Ok(Self { world, next_seq: 0, snapshot })
    }

    /// Menjadwalkan perintah untuk tick berikutnya. Byte yang rusak diabaikan.
    pub fn command(&mut self, bytes: &[u8]) {
        if let Ok(command) = Command::decode(bytes) {
            let tick = self.world.tick() + 1;
            self.world.queue(PlayerCommand { tick, player: LOCAL_PLAYER, seq: self.next_seq, command });
            self.next_seq = self.next_seq.wrapping_add(1);
        }
    }

    pub fn step(&mut self) {
        self.world.step();
        self.world.write_snapshot(&mut self.snapshot);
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

    /// Satu byte per petak: 0 bebas, 1 terhalang.
    pub fn map_blocked(&self) -> Vec<u8> {
        self.world.map().blocked().to_vec()
    }
}

/// Hasil menjalankan satu replay emas di mesin Wasm ini (`UJI-2`).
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
    let result = run_replay(&GameData::decode(data)?, &replay);
    Ok(GoldenRun {
        first_difference: replay.first_difference(&result),
        final_hash: result.last().map_or(0, |point| point.hash),
        name: replay.name,
    })
}
