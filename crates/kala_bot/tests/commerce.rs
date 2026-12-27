#![allow(clippy::unwrap_used)]
//! Bot yang berdagang, menyewa tentara, dan berunding (`EKO-10` sampai `EKO-13`, `EKO-21`).

use kala_bot::Bot;
use kala_data::{BuildingKind, Command, Cost, GameData, Lineup, Pact, PlayerCommand, Scenario};
use kala_sim::World;

struct Match {
    world: World,
    bots: Vec<(u8, Bot)>,
    log: Vec<PlayerCommand>,
}

/// Laga dengan bot di kursi yang disebut. Kursi lain diam.
fn start(seed: u64, players: u8, age: u8, seats: &[u8]) -> Match {
    let data = GameData::shipped();
    let world = World::new(
        &data,
        &Scenario::Match {
            seed,
            size: u8::from(players > 2),
            kind: 0,
            players,
            ages: [age, 10],
            nations: Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    let bots = seats.iter().map(|seat| (*seat, Bot::new(data.bot("easy"), seed, *seat))).collect();
    Match { world, bots, log: Vec::new() }
}

impl Match {
    fn run(&mut self, seconds: u32) {
        for _ in 0..seconds * 10 {
            for (seat, bot) in &mut self.bots {
                if let Some(command) = bot.act(&self.world.view(*seat)) {
                    self.log.push(command.clone());
                    self.world.queue(command);
                }
            }
            self.world.step();
        }
    }

    fn order(&mut self, player: u8, command: Command) {
        self.world.queue(PlayerCommand { tick: self.world.tick() + 1, player, seq: 1_000_000, command });
    }

    /// Kirimi semua pemain bahan yang cukup.
    fn enrich(&mut self, player: u8) {
        self.world.grant(player, &Cost { food: 4000, wood: 4000, mineral: 4000, wealth: 4000, ..Cost::default() });
    }

    /// Meletakkan sesuatu yang langsung dikenal pemain di dekat kotanya.
    fn put(&mut self, player: u8, place: impl Fn(&mut World, i32, i32) -> Option<kala_data::EntityId>, far: i32) {
        let (x, y) = self.world.city_center(player).unwrap();
        let (x, y) = (x / kala_data::TILE, y / kala_data::TILE);
        let spots = [(far, 0), (-far, 0), (0, far), (0, -far), (far, far), (-far, far), (far, -far), (-far, -far)];
        let made = spots.into_iter().find_map(|(dx, dy)| place(&mut self.world, x + dx, y + dy));
        let (x, y) = self.world.center_of(made.expect("ada tempat kosong")).unwrap();
        let scout = self.world.data().units.iter().position(|unit| unit.id == "scout").unwrap() as u8;
        let near = 3 * kala_data::TILE;
        let sides = [(0, near), (0, -near), (near, 0), (-near, 0)];
        let eye = sides.into_iter().find_map(|(dx, dy)| self.world.spawn(scout, player, x + dx, y + dy)).unwrap();
        self.world.step();
        self.world.step();
        self.world.despawn(eye);
    }

    fn trained(&self, id: &str) -> usize {
        let kind = self.world.data().units.iter().position(|unit| unit.id == id).unwrap() as u8;
        self.log.iter().filter(|order| matches!(order.command, Command::Train { unit, .. } if unit == kind)).count()
    }
}

#[test]
fn eko_10_bot_sends_caravans_to_a_known_town() {
    let mut game = start(8, 2, 3, &[0]);
    game.put(0, |world, x, y| world.place_neutral(BuildingKind::TownCenter, x, y), 24);
    game.enrich(0);
    game.run(6 * 60);
    assert!(game.trained("caravan") >= 1, "tidak pernah melatih karavan");
    let routes: i32 = game.world.ids().iter().filter_map(|unit| game.world.route_income(*unit)).sum();
    assert!(routes > 0, "karavannya tidak menghasilkan apa pun");
}

#[test]
fn eko_11_bot_collects_a_rare_good_it_knows() {
    let mut game = start(8, 2, 3, &[0]);
    game.put(0, |world, x, y| world.place_site(BuildingKind::RareGood, x, y, 0), 14);
    game.enrich(0);
    game.run(6 * 60);
    assert!(game.trained("merchant") >= 1, "tidak pernah melatih pedagang");
    assert!(game.world.player(0).has_good(0), "garamnya tidak dipegang");
}

/// Isi reruntuhan jatuh ke yang pertama datang, jadi pengintai ke sana dulu.
#[test]
fn eko_15_bot_sends_its_scout_to_known_ruins() {
    let found = (1..=4).filter(|seed| {
        let mut game = start(*seed, 2, 1, &[0]);
        game.put(0, |world, x, y| world.place_site(BuildingKind::Ruins, x, y, 0), 20);
        let home = game.world.city_center(0).unwrap();
        let known = game.world.view(0).ruins(home);
        assert!(!known.is_empty(), "reruntuhannya dikenal dan terjangkau");
        game.run(75);
        let left = game.world.view(0).ruins(home);
        known.iter().all(|site| !left.contains(site))
    });
    assert_eq!(found.count(), 4, "reruntuhan yang dikenal digali dalam 75 detik");
}

#[test]
fn eko_21_bot_hires_when_it_is_rich() {
    let mut game = start(8, 2, 3, &[0]);
    game.put(0, |world, x, y| world.place_site(BuildingKind::Camp, x, y, 0), 16);
    game.enrich(0);
    game.run(4 * 60);
    assert!(game.log.iter().any(|order| matches!(order.command, Command::Hire { .. })), "tidak pernah menyewa");
}

#[test]
fn eko_13_bot_makes_peace_only_while_another_rival_stands() {
    let mut game = start(4, 3, 3, &[1]);
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    game.run(20);
    assert_eq!(game.world.pact(0, 1), Pact::Peace, "masih ada pemain 3, jadi damai diterima");
    game.order(2, Command::Resign);
    game.run(60);
    assert_eq!(game.world.pact(0, 1), Pact::War, "tinggal berdua, jadi perjanjiannya diakhiri");
}

/// Damai dengan bot ada masa berlakunya. Tanpa ini, laga empat pemain sering berhenti berperang dan
/// diputus skor.
#[test]
fn eko_13_truce_with_a_bot_runs_out() {
    let mut game = start(4, 3, 3, &[1]);
    let minutes = GameData::shipped().bot("easy").trade.truce_minutes.cast_unsigned();
    assert!(minutes > 0);
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    game.run(20);
    assert_eq!(game.world.pact(0, 1), Pact::Peace);
    game.run((minutes - 1) * 60);
    assert_eq!(game.world.pact(0, 1), Pact::Peace, "masih berlaku");
    game.run(90);
    assert_eq!(game.world.pact(0, 1), Pact::War, "sudah habis masa berlakunya");
    game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
    game.run(20);
    assert_eq!(game.world.pact(0, 1), Pact::Peace, "boleh ditawari lagi");
}

/// Di zaman akhir bot tidak lagi menawarkan damai, tetapi masih menerimanya dari pemain.
#[test]
fn eko_13_bots_stop_offering_peace_in_late_ages() {
    let last = GameData::shipped().bot("easy").trade.parley_age;
    for (age, offers) in [(last, true), (last + 1, false)] {
        let mut game = start(6, 4, age, &[1, 2, 3]);
        game.run(5 * 60);
        let offered = game.log.iter().any(|order| matches!(order.command, Command::Pact { pact: Pact::Trade, .. }));
        assert_eq!(offered, offers, "zaman {age}");
        game.order(0, Command::Pact { with: 1, pact: Pact::Peace });
        game.run(20);
        assert!(offers || game.world.pact(0, 1) == Pact::Peace, "tawaran pemain diterima di zaman {age}");
    }
}

#[test]
fn eko_13_bot_refuses_peace_in_a_duel() {
    let mut game = start(4, 2, 3, &[1]);
    game.order(0, Command::Pact { with: 1, pact: Pact::Trade });
    game.run(20);
    assert_eq!(game.world.pact(0, 1), Pact::War);
    assert!(game.world.view(0).offer_to(1).is_none(), "tawarannya dijawab, bukan dibiarkan");
}

#[test]
fn eko_13_bots_never_leave_themselves_without_an_enemy() {
    let mut game = start(6, 4, 3, &[0, 1, 2, 3]);
    let mut friendly = false;
    for _ in 0..15 {
        game.run(60);
        for me in 0..4 {
            let others = (0..4).filter(|other| *other != me && !game.world.player(*other).is_defeated());
            let pacts: Vec<Pact> = others.map(|other| game.world.pact(me, other)).collect();
            friendly |= pacts.iter().any(|pact| *pact > Pact::War);
            assert!(pacts.is_empty() || pacts.contains(&Pact::War), "pemain {me} berdamai dengan semuanya");
        }
    }
    assert!(friendly, "tidak ada bot yang pernah berdamai");
}

/// Barang langka di pulau lain bukan tujuan. Bot yang terus menyuruh pedagangnya ke sana kehabisan jatah
/// perintah dan berhenti berperang.
#[test]
fn eko_11_unreachable_goods_do_not_eat_the_command_allowance() {
    let data = GameData::shipped();
    let kind = data.map_kinds.iter().position(|kind| kind.id == "islands").unwrap() as u8;
    for seed in [5, 121] {
        let world = World::new(
            &data,
            &Scenario::Match {
                seed,
                size: 0,
                kind,
                players: 2,
                ages: [1, 10],
                nations: Lineup::GENERIC,
                crisis: false,
                income: Scenario::EVEN,
                teams: Scenario::FREE,
            },
        );
        let bots = (0..2).map(|seat| (seat, Bot::new(data.bot("easy"), seed, seat))).collect();
        let mut game = Match { world, bots, log: Vec::new() };
        game.run(45 * 60);
        let routes = game.log.iter().filter(|order| matches!(order.command, Command::Route { .. })).count();
        assert!(routes < 60, "seed {seed}: {routes} perintah dagang dari {}", game.log.len());
    }
}

/// Bot satu tim tidak saling menyerang dan tidak membuang jatah perintahnya untuk berunding (§8.2).
#[test]
fn eko_13_bots_of_one_team_fight_only_the_other_team() {
    let data = GameData::shipped();
    let teams = [1, 1, 2, 2, 0, 0, 0, 0];
    let (nations, income) = (Lineup::GENERIC, Scenario::EVEN);
    let scenario = Scenario::Match {
        seed: 11,
        size: 1,
        kind: 0,
        players: 4,
        ages: [6, 10],
        nations,
        crisis: false,
        income,
        teams,
    };
    let world = World::new(&data, &scenario);
    let bots = (0..4).map(|seat| (seat, Bot::new(data.bot("normal"), 11, seat))).collect();
    let mut game = Match { world, bots, log: Vec::new() };
    let mut fights = 0;
    for _ in 0..40 * 60 {
        game.run(1);
        for order in game.log.drain(..) {
            assert!(!matches!(order.command, Command::Pact { .. }), "berunding di laga tim: {order:?}");
            if let Command::Attack { target, .. } = order.command
                && let Some(owner) = game.world.owner(target).filter(|owner| *owner < 4)
            {
                assert_ne!(teams[usize::from(owner)], teams[usize::from(order.player)], "{order:?}");
                fights += 1;
            }
        }
        if game.world.is_over() {
            break;
        }
    }
    assert!(fights > 0, "tidak ada yang berperang");
    if let Some(winner) = game.world.winner() {
        let won: Vec<bool> = (0..4).map(|seat| game.world.is_victor(seat)).collect();
        assert_eq!(won, teams[..4].iter().map(|team| *team == teams[usize::from(winner)]).collect::<Vec<_>>());
    }
}
