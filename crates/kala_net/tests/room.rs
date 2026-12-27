//! Ruang tunggu (§8.2): kursi, tim, bot, dan laga yang dimulai dari sana.
#![cfg(feature = "tooling")]
#![allow(clippy::unwrap_used)]

use kala_data::{Code, GameData};
use kala_net::{Ask, Catalog, Down, PROTOCOL, Problem, RANDOM, Refusal, Room, RoomView, Token, Up};

const BUILD: u64 = 3;
const ANA: Token = 11;
const BIMA: Token = 12;
const CICI: Token = 13;

fn room() -> Room {
    let rules = ron::from_str(include_str!("../../../assets/data/online.ron")).unwrap();
    Room::new("KODE".into(), BUILD, rules, Catalog::of(&GameData::shipped()), 0)
}

fn full(names: &[(Token, &str)]) -> Room {
    let mut room = room();
    for (token, name) in names {
        room.join(*token, name, RANDOM, 0).unwrap();
    }
    room
}

fn view(room: &mut Room, token: Token) -> RoomView {
    room.rejoin(token, 1);
    room.take_views().into_iter().find(|(to, _)| *to == token).unwrap().1
}

fn ready(room: &mut Room, token: Token) {
    room.ask(token, Ask::Ready { ready: true }, 0, 1);
}

#[test]
fn m6_everyone_sees_the_room_but_not_each_others_keys() {
    let mut room = full(&[(ANA, "Ana"), (BIMA, "kontol")]);
    let views = room.take_views();
    assert_eq!(views.iter().map(|(token, _)| *token).collect::<Vec<_>>(), [ANA, BIMA]);
    let (_, bima) = &views[1];
    assert_eq!((bima.seat, bima.host, bima.token.as_str()), (1, 0, "0000000000000000000000000000000c"));
    assert_eq!([&bima.seats[0].name, &bima.seats[1].name], ["Ana", ""], "nama yang ditolak menjadi nama umum");
    assert!(!format!("{:?}", bima.seats).contains("0000b"), "kunci orang lain tidak ikut terkirim");
    assert!(room.take_views().is_empty(), "hanya dikirim kalau berubah");
}

#[test]
fn m6_the_host_sets_up_the_match_and_others_only_themselves() {
    let mut room = full(&[(ANA, "Ana"), (BIMA, "Bima")]);
    room.ask(BIMA, Ask::Map { size: 2, kind: 1 }, 0, 1);
    room.ask(BIMA, Ask::AddBot { level: "hard".into() }, 0, 1);
    room.ask(BIMA, Ask::Remove { seat: 0 }, 0, 1);
    room.ask(BIMA, Ask::Nation { seat: 0, nation: "IDN".into() }, 0, 1);
    let before = view(&mut room, ANA);
    assert_eq!((before.seats.len(), before.size, before.kind), (2, 0, 0));
    assert_eq!(before.seats[0].nation, RANDOM);

    room.ask(BIMA, Ask::Nation { seat: 1, nation: "MNG".into() }, 0, 1);
    room.ask(BIMA, Ask::Team { seat: 1, team: 2 }, 0, 1);
    room.ask(BIMA, Ask::Team { seat: 1, team: 9 }, 0, 1);
    room.ask(ANA, Ask::AddBot { level: "hard".into() }, 0, 1);
    room.ask(ANA, Ask::AddBot { level: "ngawur".into() }, 0, 1);
    room.ask(ANA, Ask::Level { seat: 2, level: "easy".into() }, 0, 1);
    room.ask(ANA, Ask::Level { seat: 1, level: "easy".into() }, 0, 1);
    room.ask(ANA, Ask::Team { seat: 2, team: 1 }, 0, 1);
    room.ask(ANA, Ask::Ages { from: 3, to: 5 }, 0, 1);
    room.ask(ANA, Ask::Ages { from: 6, to: 5 }, 0, 1);
    room.ask(ANA, Ask::Map { size: 0, kind: 1 }, 0, 1);
    room.ask(ANA, Ask::Map { size: 9, kind: 200 }, 0, 1);
    let after = view(&mut room, BIMA);
    assert_eq!((after.ages, after.kind), ([3, 5], 1));
    assert_eq!(after.size, 1, "petanya membesar supaya cukup untuk tiga pemain");
    let seats =
        after.seats.iter().map(|seat| (seat.level.as_str(), seat.nation.as_str(), seat.team)).collect::<Vec<_>>();
    assert_eq!(seats, [("", RANDOM, 0), ("", "MNG", 2), ("easy", RANDOM, 1)]);

    room.ask(ANA, Ask::Remove { seat: 1 }, 0, 1);
    assert_eq!((room.take_expelled(), room.seat_of(BIMA)), (vec![BIMA], None));
}

#[test]
fn m6_a_match_starts_only_when_everyone_is_ready() {
    let mut room = full(&[(ANA, "Ana")]);
    assert_eq!(view(&mut room, ANA).problem, Some(Problem::Alone));
    room.join(BIMA, "Bima", "JPN", 1).unwrap();
    room.join(CICI, "Cici", RANDOM, 1).unwrap();
    assert_eq!(view(&mut room, ANA).problem, Some(Problem::NotReady));
    room.ask(ANA, Ask::Start, 5, 1);
    assert!(room.relay.is_none());
    ready(&mut room, BIMA);
    ready(&mut room, CICI);
    for (token, seat) in [(ANA, 0), (BIMA, 1), (CICI, 2)] {
        room.ask(token, Ask::Team { seat, team: 1 }, 0, 1);
    }
    assert_eq!(view(&mut room, ANA).problem, Some(Problem::OneSide));
    room.ask(ANA, Ask::Team { seat: 0, team: 2 }, 0, 1);
    room.ask(BIMA, Ask::Start, 5, 1);
    assert!(room.relay.is_none(), "hanya pembuat ruang yang memulai");
    room.ask(ANA, Ask::Start, 5, 1);
    let started = view(&mut room, ANA);
    assert!(started.playing && started.round == 1);
    // Rekan satu tim duduk bersebelahan, dan nomor kursinya menjadi nomor pemain.
    assert_eq!([BIMA, CICI, ANA].map(|token| room.seat_of(token)), [Some(0), Some(1), Some(2)]);
    assert_eq!((started.seat, started.host), (2, 2));

    let relay = room.relay.as_mut().unwrap();
    relay.hello(1, PROTOCOL, BUILD, None, 2).unwrap();
    let outbox = relay.take_outbox();
    let (1, Down::Welcome { player: 1, setup, names }) = &outbox[0] else { panic!("{outbox:?}") };
    assert_eq!(
        (setup.seed, setup.teams, names.as_slice()),
        (5, [1, 1, 2, 0, 0, 0, 0, 0], ["Bima", "Cici", "Ana"].map(String::from).as_slice())
    );
    let nations = &setup.nations.0[..3];
    assert_eq!(nations[0], Code::new("JPN").unwrap());
    assert!(
        nations.iter().all(|code| !code.is_generic() && nations.iter().filter(|other| *other == code).count() == 1)
    );

    assert_eq!(room.join(99, "Dodi", RANDOM, 3), Err(Refusal::Playing));
    room.ask(ANA, Ask::Remove { seat: 0 }, 0, 3);
    assert_eq!(room.seat_of(BIMA), Some(0), "kursi tidak bergeser selama laga");
}

#[test]
fn m6_seats_survive_a_reload_and_the_host_is_replaced() {
    let mut room = full(&[(ANA, "Ana"), (BIMA, "Bima"), (CICI, "Cici")]);
    room.part(ANA, 1000);
    room.poll(15_000);
    assert_eq!(room.seat_of(ANA), Some(0));
    assert!(room.rejoin(ANA, 16_000));
    room.poll(60_000);
    assert_eq!((room.seat_of(ANA), view(&mut room, ANA).host), (Some(0), 0));

    room.part(ANA, 61_000);
    room.poll(125_000);
    let view = view(&mut room, CICI);
    assert_eq!((room.seat_of(ANA), view.host, view.seats[0].name.as_str()), (None, 0, "Bima"));
    assert!(!room.rejoin(ANA, 126_000));
    room.ask(BIMA, Ask::Leave, 0, 127_000);
    assert!(!room.is_dead(130_000));
    room.ask(CICI, Ask::AddBot { level: "easy".into() }, 0, 127_000);
    room.ask(CICI, Ask::Leave, 0, 128_000);
    assert!(room.is_dead(130_000), "bot saja tidak menahan ruangnya");
}

/// Ponsel menidurkan halaman yang ditinggal, misalnya saat tautannya dikirim lewat aplikasi pesan.
#[test]
fn m6_the_room_waits_while_its_host_shares_the_link() {
    let minute = 60_000;
    let mut room = full(&[(ANA, "Ana")]);
    room.part(ANA, 1000);
    room.poll(5 * minute);
    assert!(!room.is_dead(5 * minute));
    room.join(BIMA, "Bima", RANDOM, 5 * minute).unwrap();
    room.poll(5 * minute + 30_000);
    assert_eq!(view(&mut room, BIMA).host, 0, "pembuat ruang masih sempat kembali");
    assert!(room.rejoin(ANA, 5 * minute + 40_000));
    [ANA, BIMA].iter().for_each(|token| room.part(*token, 6 * minute));
    room.poll(17 * minute);
    assert!(room.is_dead(17 * minute), "tetapi tidak selamanya");
}

#[test]
fn m6_eight_seats_at_most() {
    let mut room = full(&[(ANA, "Ana")]);
    (0..12).for_each(|_| room.ask(ANA, Ask::AddBot { level: "easy".into() }, 0, 1));
    let full = view(&mut room, ANA);
    assert_eq!((full.seats.len(), full.size, full.most), (8, 2, 8));
    assert_eq!(room.join(BIMA, "Bima", RANDOM, 1), Err(Refusal::Full));
}

#[test]
fn m6_the_same_people_can_play_again() {
    let mut room = full(&[(ANA, "Ana"), (BIMA, "Bima")]);
    ready(&mut room, BIMA);
    room.ask(ANA, Ask::Start, 5, 1);
    for (seat, now) in [(0, 10), (1, 20)] {
        let relay = room.relay.as_mut().unwrap();
        relay.hello(seat, PROTOCOL, BUILD, None, now).unwrap();
        relay.hear(seat, Up::Loaded { tick: 0, hash: 1 }, now);
        relay.hear(seat, Up::Over, now);
    }
    room.poll(30);
    assert!(room.relay.is_none());
    let after = view(&mut room, ANA);
    assert_eq!((after.playing, after.round, after.problem), (false, 1, Some(Problem::NotReady)));
    ready(&mut room, BIMA);
    room.ask(ANA, Ask::Start, 6, 40);
    assert_eq!(view(&mut room, BIMA).round, 2);

    // Yang keluar di tengah laga masih boleh kembali sampai laganya selesai.
    room.ask(BIMA, Ask::Leave, 0, 50);
    assert_eq!(room.seat_of(BIMA), Some(1));
    assert!(room.rejoin(BIMA, 60));
}

/// Dua bot yang masih berperang tidak menahan orang yang sudah kalah dan kembali ke ruang tunggu.
#[test]
fn m6_bots_do_not_hold_the_room() {
    let start = |outs: &[u8]| {
        let mut room = full(&[(ANA, "Ana"), (BIMA, "Bima")]);
        (0..2).for_each(|_| room.ask(ANA, Ask::AddBot { level: "easy".into() }, 0, 0));
        ready(&mut room, BIMA);
        room.ask(ANA, Ask::Start, 5, 1);
        for seat in 0..2 {
            let relay = room.relay.as_mut().unwrap();
            relay.hello(seat, PROTOCOL, BUILD, None, 10).unwrap();
            relay.hear(seat, Up::Loaded { tick: 0, hash: 1 }, 10);
            if outs.contains(&seat) {
                relay.hear(seat, Up::Out, 10);
            }
        }
        room.poll(20);
        assert!(room.relay.is_some());
        for seat in 0..2 {
            room.relay.as_mut().unwrap().hear(seat, Up::Leave, 30);
        }
        room.poll(40);
        room
    };
    let mut room = start(&[0, 1]);
    assert!(room.relay.is_none(), "semua orangnya sudah kalah dan pergi");
    ready(&mut room, BIMA);
    assert_eq!(view(&mut room, ANA).problem, None);

    // Yang belum kalah masih bisa kembali. Kalau tidak ada yang kembali, laganya berakhir dan ruangnya tetap ada.
    let mut room = start(&[0]);
    assert!(room.relay.is_some());
    room.poll(700_000);
    assert!(room.relay.is_none() && !room.is_dead(700_000));
    [ANA, BIMA].iter().for_each(|token| room.part(*token, 710_000));
    assert!(!room.is_dead(720_000) && room.is_dead(1_400_000));
}
