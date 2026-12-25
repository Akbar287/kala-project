#![allow(clippy::unwrap_used)]
//! Kota, wilayah, dan akhir pertandingan (§4.3 dan §8.3).

mod common;

use common::Game;
use kala_data::{BuildingKind, GameData};
use kala_sim::Ending;

#[test]
fn peta_9_highest_score_wins_when_time_runs_out() {
    let mut data = GameData::shipped();
    data.rules.score.minutes = 1;
    let mut game = Game::with(&data);
    assert_eq!(game.world.score(0), game.world.score(1), "keadaan sama berarti skor sama");
    game.place(1, BuildingKind::Barracks, 66, 66);
    let before = game.world.score(2);
    game.world.set_age(2, 2);
    assert!(game.world.score(2) > before, "naik zaman menambah skor");
    game.world.set_age(1, 2);
    assert!(game.world.score(1) > game.world.score(2));
    game.run(59);
    assert_eq!(game.world.winner(), None);
    game.run(1);
    assert_eq!((game.world.winner(), game.world.ending()), (Some(1), Some(Ending::Score)));
}

#[test]
fn peta_9_equal_scores_go_to_the_first_player() {
    let mut data = GameData::shipped();
    data.rules.score.minutes = 1;
    let mut game = Game::with(&data);
    game.run(60);
    assert_eq!(game.world.winner(), Some(0));
}

#[test]
fn peta_5_conquest_still_ends_the_match_early() {
    let mut game = Game::new();
    game.order(1, kala_data::Command::Resign);
    game.order(2, kala_data::Command::Resign);
    assert_eq!((game.world.winner(), game.world.ending()), (Some(0), Some(Ending::Conquest)));
}
