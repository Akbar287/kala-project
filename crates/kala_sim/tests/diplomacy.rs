#![allow(clippy::unwrap_used)]
//! Perjanjian dan upeti (`EKO-13`).

mod common;

use common::Game;
use kala_data::{Command, EntityId, Pact, Resource, TILE};
use kala_sim::{Ending, Event};

const CLUBMAN: u8 = 4;

fn aged(age: u8) -> Game {
    let mut game = Game::rich();
    (0..3).for_each(|player| game.world.set_age(player, age));
    game
}

fn agree(game: &mut Game, a: u8, b: u8, pact: Pact) {
    game.order(a, Command::Pact { with: b, pact });
    game.order(b, Command::Pact { with: a, pact });
}

fn hp(game: &Game, id: EntityId) -> i32 {
    game.world.hit_points(id).unwrap_or(0)
}

#[test]
fn eko_13_a_treaty_needs_both_sides() {
    let mut game = aged(3);
    assert_eq!(game.world.pact(0, 1), Pact::War);
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    assert!(game.world.events().contains(&Event::Offered { by: 0, to: 1, pact: Pact::Peace }));
    game.run(5);
    assert_eq!(game.world.pact(0, 1), Pact::War, "tawaran saja belum berlaku");
    // Menjawab dengan yang lebih longgar dari tawarannya juga sah, tetapi tidak dengan yang lebih erat.
    game.order(1, Command::Pact { with: 0, pact: Pact::Trade });
    assert_eq!(game.world.pact(0, 1), Pact::War);
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    assert_eq!((game.world.pact(0, 1), game.world.pact(1, 0)), (Pact::Peace, Pact::Peace));
    assert_eq!(game.world.pact(0, 2), Pact::War, "pemain lain tidak ikut");
}

#[test]
fn eko_13_treaties_open_in_ages_3_and_6() {
    let mut game = aged(2);
    agree(&mut game, 0, 1, Pact::Peace);
    assert_eq!(game.world.pact(0, 1), Pact::War);
    game.world.set_age(0, 3);
    agree(&mut game, 0, 1, Pact::Peace);
    assert_eq!(game.world.pact(0, 1), Pact::War, "kedua pihak harus siap");
    game.world.set_age(1, 5);
    agree(&mut game, 0, 1, Pact::Trade);
    agree(&mut game, 0, 1, Pact::Alliance);
    assert_eq!(game.world.pact(0, 1), Pact::Trade);
    (0..2).for_each(|player| game.world.set_age(player, 6));
    agree(&mut game, 0, 1, Pact::Alliance);
    assert_eq!(game.world.pact(0, 1), Pact::Alliance);
}

#[test]
fn eko_13_offers_expire_and_can_be_declined() {
    let mut game = aged(3);
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    game.run(61);
    game.order(1, Command::Pact { with: 0, pact: Pact::Peace });
    assert_eq!(game.world.pact(0, 1), Pact::War, "tawaran lama sudah kedaluwarsa");
    // Menginginkan hubungan yang sekarang berarti menolak.
    game.order(0, Command::Pact { with: 1, pact: Pact::War });
    assert!(game.world.events().contains(&Event::Declined { by: 0, to: 1 }));
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    assert_eq!(game.world.pact(0, 1), Pact::War);
}

#[test]
fn eko_13_peace_stops_the_fighting() {
    let mut game = aged(3);
    let (ours, theirs) = (game.unit(CLUBMAN, 0, 45, 45), game.unit(CLUBMAN, 1, 47, 45));
    game.run(3);
    assert!(hp(&game, theirs) < 110, "sebelum damai mereka berkelahi");
    agree(&mut game, 0, 1, Pact::Peace);
    let before = (hp(&game, ours), hp(&game, theirs));
    game.order(0, Command::Attack { units: vec![ours], target: theirs, queued: false });
    game.run(10);
    assert_eq!((hp(&game, ours), hp(&game, theirs)), before, "perintah menyerang pun diabaikan");
    // Kota dan atrisi juga tidak melukai tamu yang damai.
    let guest = game.unit(CLUBMAN, 0, 74, 68);
    game.run(20);
    assert_eq!(hp(&game, guest), 110);
}

#[test]
fn eko_13_ending_a_treaty_takes_20_seconds() {
    let mut game = aged(3);
    agree(&mut game, 0, 1, Pact::Peace);
    let (ours, theirs) = (game.unit(CLUBMAN, 0, 45, 45), game.unit(CLUBMAN, 1, 47, 45));
    game.order(0, Command::Pact { with: 1, pact: Pact::War });
    assert!(game.world.events().contains(&Event::Ending { by: 0, with: 1, pact: Pact::War }));
    game.run(18);
    assert_eq!((game.world.pact(0, 1), hp(&game, theirs)), (Pact::Peace, 110), "lawan sempat bersiap");
    game.run(6);
    assert_eq!(game.world.pact(1, 0), Pact::War);
    assert!(hp(&game, ours) < 110 || hp(&game, theirs) < 110);
}

#[test]
fn eko_13_tribute_loses_20_percent() {
    let mut game = aged(3);
    let before = [0, 1].map(|player| game.stock(player, Resource::Wood));
    game.order(0, Command::Tribute { to: 1, resource: Resource::Wood, amount: 500 });
    assert_eq!(before[0] - game.stock(0, Resource::Wood), 500);
    assert_eq!(game.stock(1, Resource::Wood) - before[1], 400);
    // Yang tidak punya cukup tidak bisa memberi.
    game.order(0, Command::Tribute { to: 1, resource: Resource::Wood, amount: 60_000 });
    game.order(0, Command::Tribute { to: 0, resource: Resource::Wood, amount: 100 });
    assert_eq!(before[0] - game.stock(0, Resource::Wood), 500);
}

#[test]
fn eko_13_allies_share_their_sight() {
    let mut game = aged(6);
    game.world.enable_fog();
    game.run(1);
    let town = (72 * TILE, 72 * TILE);
    assert!(!game.world.sees(0, town.0, town.1));
    agree(&mut game, 0, 1, Pact::Alliance);
    game.run(1);
    assert!(game.world.sees(0, town.0, town.1));
    assert!(!game.world.sees(2, town.0, town.1));
}

#[test]
fn eko_13_allies_win_together() {
    let mut game = aged(6);
    agree(&mut game, 0, 1, Pact::Alliance);
    game.run(1);
    assert_eq!(game.world.winner(), None);
    game.order(2, Command::Resign);
    assert_eq!(game.world.ending(), Some(Ending::Conquest));
    assert_eq!([0, 1, 2].map(|player| game.world.is_victor(player)), [true, true, false]);
}

#[test]
fn eko_13_an_alliance_needs_a_common_rival() {
    let mut game = aged(6);
    game.order(2, Command::Resign);
    agree(&mut game, 0, 1, Pact::Alliance);
    assert_eq!(
        (game.world.pact(0, 1), game.world.winner()),
        (Pact::War, None),
        "tidak bisa menang dengan bersekutu saja"
    );
    agree(&mut game, 0, 1, Pact::Peace);
    assert_eq!(game.world.pact(0, 1), Pact::Peace);
}

#[test]
fn ui_1_rival_lines_carry_their_deals() {
    let mut game = aged(3);
    let deals = |game: &Game, viewer: u8, other: usize| -> Vec<(String, &'static str, bool)> {
        let line = game.world.panel(viewer, &[]).players[other].clone();
        line.deals.into_iter().map(|button| (button.key, button.verb, button.enabled)).collect()
    };
    let panel = game.world.panel(0, &[]);
    assert_eq!(panel.players.len(), 3, "pihak netral tidak tampil sebagai pemain");
    assert!(panel.players[0].deals.is_empty() && panel.players[0].pact.is_none());
    assert_eq!(panel.players[1].pact, Some("pact-war"));
    let first = deals(&game, 0, 1);
    assert_eq!(first[0], ("pact-peace".into(), "action-offer", true));
    assert_eq!(first[2], ("pact-alliance".into(), "action-offer", false), "aliansi baru sejak zaman 6");
    assert!(first.iter().any(|(key, verb, _)| key == "food" && *verb == "action-tribute"));
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    assert_eq!(game.world.alerts(1)[0].key, "alert-offered");
    let answer = deals(&game, 1, 0);
    assert_eq!((answer[0].1, answer[1].1), ("action-accept", "action-decline"));
    let accept = game.world.panel(1, &[]).players[0].deals[0].command.clone().unwrap();
    game.order(1, Command::from_hex(&accept).unwrap());
    assert_eq!(game.world.panel(0, &[]).players[1].pact, Some("pact-peace"));
    assert!(deals(&game, 0, 1).contains(&("pact-war".into(), "action-break", true)));
}
