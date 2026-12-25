use crate::World;
use kala_data::{Checkpoint, GameData, Replay};

/// Jarak antarcatatan hash di replay emas, dalam tick.
pub const CHECKPOINT_EVERY: u32 = 100;

/// Menjalankan replay dari awal dan mengembalikan hash di setiap titik periksa (`TEK-18`).
#[must_use]
pub fn run_replay(data: &GameData, replay: &Replay) -> Vec<Checkpoint> {
    run(data, replay, None)
}

/// Sama, tetapi keadaannya disimpan dan dimuat lagi di tengah jalan. Hash-nya tidak boleh berubah
/// (`TEK-17`).
#[must_use]
pub fn run_replay_resumed(data: &GameData, replay: &Replay) -> Vec<Checkpoint> {
    run(data, replay, Some(replay.ticks / 2))
}

fn run(data: &GameData, replay: &Replay, pause: Option<u32>) -> Vec<Checkpoint> {
    let mut world = World::new(data, &replay.scenario);
    for command in &replay.commands {
        world.queue(command.clone());
    }
    let mut checkpoints = Vec::new();
    for tick in 1..=replay.ticks {
        world.step();
        if pause == Some(tick) {
            world = World::load(data, &world.save()).expect("simpanan yang baru ditulis selalu terbaca");
        }
        if tick % CHECKPOINT_EVERY == 0 || tick == replay.ticks {
            checkpoints.push(Checkpoint { tick, hash: world.state_hash() });
        }
    }
    checkpoints
}
