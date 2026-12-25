use crate::World;
use kala_data::{Checkpoint, GameData, Replay};

/// Jarak antarcatatan hash di replay emas, dalam tick.
pub const CHECKPOINT_EVERY: u32 = 100;

/// Menjalankan replay dari awal dan mengembalikan hash di setiap titik periksa (`TEK-18`).
#[must_use]
pub fn run_replay(data: &GameData, replay: &Replay) -> Vec<Checkpoint> {
    let mut world = World::new(data, &replay.scenario);
    for command in &replay.commands {
        world.queue(command.clone());
    }
    let mut checkpoints = Vec::new();
    for tick in 1..=replay.ticks {
        world.step();
        if tick % CHECKPOINT_EVERY == 0 || tick == replay.ticks {
            checkpoints.push(Checkpoint { tick, hash: world.state_hash() });
        }
    }
    checkpoints
}
