#![allow(clippy::unwrap_used)]
//! Laga bersama lewat jaringan palsu: jeda, putus, komputer lambat, dan keadaan yang berbeda (§12.7).

use kala_data::{Command, Deed, EntityId, Lineup, MatchSetup, SEATS};
use kala_net::{
    Board, Down, Event, HASH_EVERY, Link, MAX_ORDER, PROTOCOL, Refusal, Relay, Rules, Signal, Standing, Up,
};
use std::collections::VecDeque;

const BUILD: u64 = 7;
const STEP: u64 = 10;
const SECOND: u64 = 1000;

fn rules() -> Rules {
    ron::from_str(include_str!("../../../assets/data/online.ron")).unwrap()
}

/// Permainan mainan: keadaannya adalah ringkasan semua yang pernah terjadi.
#[derive(Debug, Clone, Default)]
struct Toy {
    ticks: u32,
    state: u64,
    seen: Vec<(u32, u8, Deed)>,
    /// Di tick ini perangkatnya salah hitung. Nol berarti saat memuat salinan.
    glitch: Option<u32>,
    over_at: Option<u32>,
    out_at: Option<u32>,
    padding: usize,
    /// Salinan yang diberikannya keliru, tetapi hash-nya ia laporkan seolah-olah benar.
    lies: bool,
}

const fn mix(state: u64, value: u64) -> u64 {
    (state ^ value).wrapping_mul(0x0100_0000_01b3).rotate_left(23)
}

impl Board for Toy {
    fn restart(&mut self) {
        (self.ticks, self.state) = (0, 0);
        self.seen.clear();
    }

    fn restore(&mut self, copy: &[u8]) -> bool {
        self.ticks = u32::from_le_bytes(copy[..4].try_into().unwrap());
        self.state = u64::from_le_bytes(copy[4..12].try_into().unwrap());
        if self.glitch.take_if(|tick| *tick == 0).is_some() {
            self.state ^= 1;
        }
        true
    }

    fn give(&mut self, player: u8, deed: Deed) {
        let content = deed.encode().into_iter().fold(player.into(), |state, byte| mix(state, byte.into()));
        self.state = mix(self.state, content);
        self.seen.push((self.ticks + 1, player, deed));
    }

    fn step(&mut self) {
        self.ticks += 1;
        self.state = mix(self.state, self.ticks.into());
        if self.glitch.take_if(|tick| *tick == self.ticks).is_some() {
            self.state ^= 1;
        }
    }

    fn hash(&self) -> u64 {
        self.state
    }

    fn copy(&self) -> Vec<u8> {
        let mut copy = [self.ticks.to_le_bytes().as_slice(), &self.state.to_le_bytes()].concat();
        copy[4] ^= u8::from(self.lies);
        copy.resize(12 + self.padding, 0);
        copy
    }

    fn standing(&self) -> Standing {
        let passed = |at: Option<u32>| at.is_some_and(|tick| self.ticks >= tick);
        match (passed(self.over_at), passed(self.out_at)) {
            (true, _) => Standing::Over,
            (_, true) => Standing::Out,
            _ => Standing::Playing,
        }
    }
}

/// Satu arah sambungan. Seperti TCP, urutannya tetap walau jedanya berubah-ubah. Angka keduanya lebar pita dalam
/// byte tiap milidetik. Nol berarti tidak dibatasi.
#[derive(Default)]
struct Wire(VecDeque<(u64, Vec<u8>)>, u64);

impl Wire {
    fn put(&mut self, at: u64, bytes: Vec<u8>) {
        let at = self.0.back().map_or(at, |(last, _)| at.max(*last));
        let at = at + (bytes.len() as u64).checked_div(self.1).unwrap_or(0);
        self.0.push_back((at, bytes));
    }

    fn take(&mut self, now: u64) -> Option<Vec<u8>> {
        self.0.pop_front_if(|(at, _)| *at <= now).map(|(_, bytes)| bytes)
    }
}

struct Peer {
    link: Link,
    board: Toy,
    up: Wire,
    down: Wire,
    connected: bool,
    /// Jeda satu arah: paling pendek dan paling panjang.
    lag: (u64, u64),
    /// Komputer ini butuh sekian milidetik untuk satu tick.
    effort: u64,
    free_at: u64,
    events: Vec<Event>,
    /// Berhenti memberi salinan setelah sekian potong.
    gives: u16,
    /// Milidetik tanpa giliran selagi laganya berjalan.
    starved: u64,
    ran_at: u64,
}

struct Rig {
    relay: Relay,
    peers: Vec<Peer>,
    now: u64,
    dice: u64,
}

fn setup(players: u8) -> MatchSetup {
    MatchSetup {
        seed: 1,
        size: 0,
        kind: 0,
        players,
        ages: [1, 10],
        nations: Lineup::GENERIC,
        crisis: true,
        teams: [0; SEATS],
        levels: vec![String::new(); players.into()],
        stand_in: "normal".into(),
    }
}

impl Rig {
    fn new(players: u8, lag: (u64, u64)) -> Self {
        Self::with(setup(players), 0, lag)
    }

    fn with(setup: MatchSetup, host: u8, lag: (u64, u64)) -> Self {
        let players = setup.players;
        let peer = |seat: u8| Peer {
            link: Link::new(BUILD, seat.into()),
            board: Toy::default(),
            up: Wire::default(),
            down: Wire::default(),
            connected: false,
            lag,
            effort: 1,
            free_at: 0,
            events: Vec::new(),
            gives: u16::MAX,
            starved: 0,
            ran_at: 0,
        };
        let relay = Relay::new(rules(), BUILD, setup, vec!["Sari".into(); players.into()], host, 0);
        let mut rig = Self { relay, peers: (0..players).map(peer).collect(), now: 0, dice: 99 };
        (0..usize::from(players)).for_each(|seat| rig.connect(seat));
        rig
    }

    fn roll(&mut self, (least, most): (u64, u64)) -> u64 {
        self.dice = mix(self.dice, 0x9e37_79b9_7f4a_7c15);
        least + (self.dice >> 20) % (most - least + 1)
    }

    fn connect(&mut self, seat: usize) {
        // Sambungan baru tidak mewarisi pesan sambungan lama.
        self.cut(seat);
        self.peers[seat].connected = true;
        self.peers[seat].link.open();
    }

    /// Kabelnya dicabut: pesan di jalan hilang, dan server baru tahu lewat `lose`.
    fn cut(&mut self, seat: usize) {
        self.peers[seat].connected = false;
        self.peers[seat].up.0.clear();
        self.peers[seat].down.0.clear();
        self.relay.lose(seat as u8, self.now);
    }

    fn run(&mut self, time: u64) {
        let end = self.now + time;
        while self.now < end {
            self.now += STEP;
            self.step();
        }
    }

    fn step(&mut self) {
        let now = self.now;
        for seat in 0..self.peers.len() {
            while let Some(bytes) = self.peers[seat].up.take(now) {
                match Up::decode(&bytes).unwrap() {
                    Up::Hello { protocol, build, have, .. } => {
                        self.relay.hello(seat as u8, protocol, build, have, now).unwrap();
                    }
                    message => self.relay.hear(seat as u8, message, now),
                }
            }
        }
        self.relay.poll(now);
        for (seat, message) in self.relay.take_outbox() {
            let at = now + self.roll(self.peers[usize::from(seat)].lag);
            if self.peers[usize::from(seat)].connected {
                self.peers[usize::from(seat)].down.put(at, message.encode());
            }
        }
        for seat in self.relay.take_dropped() {
            self.peers[usize::from(seat)].connected = false;
        }
        for seat in 0..self.peers.len() {
            let lag = self.peers[seat].lag;
            let at = now + self.roll(lag);
            let peer = &mut self.peers[seat];
            while let Some(bytes) = peer.down.take(now) {
                peer.events.extend(peer.link.receive(&bytes));
            }
            assert!(!peer.link.is_broken(), "pemain {seat} menerima pesan yang tidak nyambung");
            while peer.free_at <= now && peer.link.advance(now, &mut peer.board) {
                peer.free_at = peer.free_at.max(now - STEP) + peer.effort;
                peer.starved += (now - peer.ran_at).saturating_sub(150);
                peer.ran_at = now;
            }
            if peer.connected {
                while let Some(bytes) = peer.link.outgoing(peer.up.0.len() > 4) {
                    let silent = matches!(Up::decode(&bytes), Some(Up::Copy { part, .. }) if part >= peer.gives);
                    if !silent {
                        peer.up.put(at, bytes);
                    }
                }
            }
        }
    }

    fn order(&mut self, seat: usize, x: i32) {
        self.peers[seat].link.order(&Command::Rally { building: EntityId(1), x, y: 0 });
    }

    fn status(&self, seat: usize) -> &kala_net::Status {
        self.peers[seat].link.status()
    }

    /// Halamannya ditutup lalu dibuka lagi: keadaannya hilang.
    fn reload(&mut self, seat: usize) {
        self.cut(seat);
        self.peers[seat].link = Link::new(BUILD, seat as u128);
        self.peers[seat].board = Toy { padding: self.peers[seat].board.padding, ..Toy::default() };
        self.connect(seat);
    }

    /// Tick tempat keadaan pemain ini ketahuan berbeda.
    fn wrong_at(&self, seat: usize) -> Vec<u32> {
        let wrong = |event: &Event| if let Event::Split { tick, wrong: true } = event { Some(*tick) } else { None };
        self.peers[seat].events.iter().filter_map(wrong).collect()
    }

    /// Semua pemain memegang keadaan yang sama, sampai tick yang sama.
    fn assert_same(&mut self) {
        self.peers[0].link.send(&Up::Pause);
        self.run(3 * SECOND);
        let states = self.peers.iter().map(|peer| (peer.board.ticks, peer.board.state)).collect::<Vec<_>>();
        assert!(states.iter().all(|state| *state == states[0]), "{states:?}");
        assert_eq!(states[0].0, self.relay.tick());
        self.peers[0].link.send(&Up::Resume);
        self.run(SECOND);
    }

    fn splits(&self, seat: usize) -> Vec<bool> {
        let split = |event: &Event| if let Event::Split { wrong, .. } = event { Some(*wrong) } else { None };
        self.peers[seat].events.iter().filter_map(split).collect()
    }
}

/// Tick saat perintah dengan `x` ini berlaku di satu pemain.
fn when(peer: &Peer, wanted: i32) -> Option<u32> {
    peer.board.seen.iter().find_map(|(tick, _, deed)| match deed {
        Deed::Order(Command::Rally { x, .. }) if *x == wanted => Some(*tick),
        _ => None,
    })
}

#[test]
fn net_1_orders_land_two_to_six_ticks_ahead() {
    for (lag, expected) in [((5, 15), 2..=2), ((60, 90), 2..=4), ((200, 350), 4..=6), ((600, 900), 6..=6)] {
        let mut rig = Rig::new(3, (5, 15));
        rig.peers[2].lag = lag;
        rig.run(30 * SECOND);
        let delay = rig.status(0).delay;
        assert!(expected.contains(&delay), "jeda {lag:?} menjadi {delay} tick");
        // Semua orang menunggu selama yang sama, jadi yang paling lambat tidak dirugikan.
        assert!((0..3).all(|seat| rig.status(seat).delay == delay));
        let given = rig.peers[0].board.ticks;
        rig.order(0, 5);
        rig.run(4 * SECOND);
        let landed = rig.peers.iter().map(|peer| when(peer, 5).unwrap()).collect::<Vec<_>>();
        assert!(landed.iter().all(|tick| *tick == landed[0]), "{landed:?}");
        let ahead = landed[0] - given;
        assert!((2..=u32::from(delay) + 2).contains(&ahead), "berlaku {ahead} tick kemudian, jedanya {delay}");
    }
}

#[test]
fn net_1_a_steady_delay_hides_an_unsteady_network() {
    let mut rig = Rig::new(4, (80, 240));
    rig.run(10 * SECOND);
    rig.peers.iter_mut().for_each(|peer| peer.starved = 0);
    rig.run(60 * SECOND);
    for peer in &rig.peers {
        assert!(peer.starved < 600, "tersendat {} milidetik dalam semenit", peer.starved);
    }
    assert!(rig.relay.tick() > 650, "jam laga berjalan 10 tick per detik");
    rig.assert_same();
}

#[test]
fn net_2_the_server_stamps_orders_and_sorts_turns() {
    let mut rig = Rig::new(3, (20, 80));
    rig.run(3 * SECOND);
    for round in 0..40 {
        for seat in [2, 0, 1] {
            rig.order(seat, round * 10 + seat as i32);
            rig.order(seat, 1000 + round * 10 + seat as i32);
        }
        rig.run(150);
    }
    rig.run(2 * SECOND);
    let seen = rig.peers[0].board.seen.clone();
    assert_eq!(seen.len(), 240, "tidak ada yang hilang atau berganda");
    assert!(rig.peers.iter().all(|peer| peer.board.seen == seen));
    assert!(seen.is_sorted_by_key(|(tick, player, _)| (*tick, *player)));
    // Capnya dari server, dan urutan perintah satu pemain tidak berubah.
    for seat in 0..3_u8 {
        let mine = seen.iter().filter(|(_, player, _)| *player == seat);
        let order = mine.map(|(.., deed)| match deed {
            Deed::Order(Command::Rally { x, .. }) => *x,
            other => panic!("{other:?}"),
        });
        let expected = (0..40).flat_map(|round| [round * 10 + i32::from(seat), 1000 + round * 10 + i32::from(seat)]);
        assert!(order.eq(expected));
    }
}

#[test]
fn net_2_thirty_orders_per_second_at_most() {
    let mut rig = Rig::new(2, (5, 10));
    rig.run(3 * SECOND);
    for _ in 0..100 {
        (0..10).for_each(|x| rig.order(1, x));
        rig.run(100);
    }
    rig.order(0, 77);
    rig.run(2 * SECOND);
    let from = |player: u8| rig.peers[0].board.seen.iter().filter(|(_, other, _)| *other == player).count();
    assert!((300..=335).contains(&from(1)), "{} perintah dalam sepuluh detik", from(1));
    assert_eq!(from(0), 1, "pemain lain tidak ikut dibatasi");

    rig.relay.hear(0, Up::Order(vec![0; MAX_ORDER + 1]), rig.now);
    rig.relay.hear(0, Up::Order(vec![255; 40]), rig.now);
    rig.run(2 * SECOND);
    assert_eq!(rig.peers[1].board.seen.iter().filter(|(_, player, _)| *player == 0).count(), 1, "yang rusak diabaikan");
    rig.assert_same();
}

/// Catatan laga ada di memori server, jadi perintah sebesar mungkin tidak boleh menumpuk tanpa batas.
#[test]
fn tek_21_orders_have_a_budget_that_grows_with_the_match() {
    let mut rig = Rig::new(2, (5, 15));
    rig.run(5 * SECOND);
    let mut stuff = |minutes: u32| {
        let mut bytes = 0;
        for _ in 0..minutes * 600 {
            rig.relay.hear(0, Up::Order(vec![255; MAX_ORDER]), rig.now);
            let tick = rig.relay.tick();
            (0..2).for_each(|seat| rig.relay.hear(seat, Up::Progress { tick, hash: None }, rig.now));
            rig.now += 100;
            rig.relay.poll(rig.now);
            let turns = rig.relay.take_outbox().into_iter().filter(|(seat, _)| *seat == 1);
            let size = |message: Down| if let Down::Turn { .. } = message { message.encode().len() } else { 0 };
            bytes += turns.map(|(_, message)| size(message)).sum::<usize>();
        }
        bytes
    };
    let (first, later) = (stuff(1), stuff(10));
    assert!((500_000..600_000).contains(&first), "{first} byte di menit pertama");
    assert!((350_000..450_000).contains(&later), "{later} byte di sepuluh menit berikutnya");
}

#[test]
fn net_3_only_the_same_build_plays_together() {
    let mut relay = Relay::new(rules(), BUILD, setup(2), Vec::new(), 0, 0);
    assert_eq!(relay.hello(0, PROTOCOL, BUILD + 1, None, 5), Err(Refusal::OtherVersion));
    assert_eq!(relay.hello(0, PROTOCOL + 1, BUILD, None, 5), Err(Refusal::OtherVersion));
    assert_eq!(relay.hello(2, PROTOCOL, BUILD, None, 5), Err(Refusal::Strange), "kursinya tidak ada");
    assert_eq!(relay.hello(0, PROTOCOL, BUILD, None, 5), Ok(()));
}

#[test]
fn net_4_a_different_state_is_found_and_mended() {
    for (glitching, at) in [(2, 903), (0, 1207)] {
        let mut rig = Rig::new(3, (20, 60));
        rig.run(5 * SECOND);
        rig.peers[glitching].board.glitch = Some(at);
        rig.peers[1].board.padding = 200_000;
        rig.run(150 * SECOND);
        for seat in 0..3 {
            assert_eq!(rig.splits(seat), [seat == glitching], "pemain {seat} dikabari sekali");
        }
        let Event::Split { tick, .. } =
            rig.peers[1].events.iter().find(|event| matches!(event, Event::Split { .. })).unwrap()
        else {
            panic!()
        };
        assert_eq!(*tick, at.next_multiple_of(HASH_EVERY), "ketahuan di laporan pertama sesudahnya");
        assert!(rig.relay.tick() > 1400, "laganya berlanjut");
        assert!(!rig.status(1).is_stopped());
        rig.assert_same();
    }
}

/// Dua pemain sama kuat suaranya, jadi keadaan pembuat ruang yang dipakai.
#[test]
fn net_4_a_tie_follows_the_host() {
    for host in [0, 1] {
        let mut rig = Rig::with(setup(2), host, (20, 60));
        rig.run(5 * SECOND);
        rig.peers[0].board.glitch = Some(700);
        rig.run(80 * SECOND);
        assert_eq!((rig.splits(0), rig.splits(1)), (vec![host != 0], vec![host != 1]));
        rig.assert_same();
    }
}

/// Yang baru kembali tidak pernah melaporkan tick sebelum ia datang. Perbandingannya tidak boleh menunggunya.
#[test]
fn net_4_checks_go_on_after_someone_returns() {
    let mut rig = Rig::new(3, (5, 15));
    rig.peers[1].lag = (850, 900);
    rig.run(90 * SECOND);
    rig.peers[2].link.send(&Up::Leave);
    rig.run(5 * SECOND);
    for _ in 0..4 {
        rig.reload(2);
        rig.run(3 * SECOND);
    }
    rig.run(20 * SECOND);
    let at = rig.peers[0].board.ticks + 23;
    rig.peers[0].board.glitch = Some(at);
    rig.run(20 * SECOND);
    assert_eq!(rig.wrong_at(0), [at.next_multiple_of(HASH_EVERY)]);
    rig.assert_same();
}

/// Yang mengejar dari awal laga tetap diperiksa di sepanjang jalan.
#[test]
fn net_4_catching_up_is_checked_too() {
    let mut rig = Rig::new(3, (5, 15));
    rig.run(50 * SECOND);
    rig.reload(1);
    rig.peers[1].board.glitch = Some(204);
    rig.run(20 * SECOND);
    assert_eq!(rig.wrong_at(1), [210]);
    rig.assert_same();
}

/// Yang keadaannya berbeda lalu putus sebelum diperbaiki menerima keadaan baru, bukan melanjutkan yang keliru.
#[test]
fn net_4_a_broken_state_is_not_kept() {
    let mut rig = Rig::new(3, (100, 150));
    rig.peers.iter_mut().for_each(|peer| peer.board.padding = 2_000_000);
    rig.run(70 * SECOND);
    rig.peers[1].board.glitch = Some(750);
    while rig.wrong_at(1).is_empty() {
        rig.run(50);
    }
    rig.cut(1);
    rig.run(2 * SECOND);
    assert_eq!(rig.status(0).waiting.first().map(|(player, _)| *player), Some(1));
    rig.connect(1);
    rig.run(30 * SECOND);
    assert_eq!(rig.wrong_at(1), [750], "tidak ketahuan berbeda untuk kedua kali");
    rig.assert_same();
}

/// Yang sudah putus tidak ikut dibandingkan, walau laporannya sempat sampai.
#[test]
fn net_4_the_departed_have_no_vote() {
    let mut rig = Rig::new(3, (5, 15));
    (rig.peers[0].lag, rig.peers[1].lag) = ((700, 720), (700, 720));
    rig.run(20 * SECOND);
    let at = rig.peers[2].board.ticks.next_multiple_of(HASH_EVERY) + HASH_EVERY;
    rig.peers[2].board.glitch = Some(at);
    while rig.peers[2].board.ticks < at {
        rig.run(STEP);
    }
    rig.run(50);
    rig.cut(2);
    rig.run(5 * SECOND);
    assert_eq!(rig.status(0).waiting.first().map(|(player, _)| *player), Some(2), "{:?}", rig.status(0));
    assert!(!rig.status(0).mending);
    assert!([0, 1].iter().all(|seat| rig.splits(*seat).is_empty()));
}

#[test]
fn net_4_a_faulty_computer_is_replaced() {
    let mut rig = Rig::new(3, (20, 60));
    for minute in 1..=6 {
        rig.peers[1].board.glitch = Some(rig.peers[1].board.ticks + 55);
        rig.run(20 * SECOND);
        if minute > 3 {
            assert_eq!(rig.status(0).away, [1], "bot menjaga kotanya");
        }
    }
    assert!(rig.peers[1].events.contains(&Event::Refused(Refusal::Unstable)));
    assert!(!rig.status(0).is_stopped());
}

#[test]
fn net_5_an_open_page_only_needs_the_missed_turns() {
    let mut rig = Rig::new(3, (30, 90));
    rig.run(100 * SECOND);
    rig.cut(1);
    rig.run(12 * SECOND);
    let stopped = rig.relay.tick();
    let [(player, left)] = rig.status(0).waiting[..] else { panic!("{:?}", rig.status(0)) };
    assert_eq!((player, rig.status(0).skips), (1, [0, 2]));
    assert!((46..=49).contains(&left), "sisa {left} detik");
    rig.run(10 * SECOND);
    assert_eq!(rig.relay.tick(), stopped, "jamnya berhenti");
    rig.connect(1);
    rig.run(3 * SECOND);
    assert!(rig.relay.tick() > stopped && rig.status(0).away.is_empty());
    assert!(!rig.peers[0].board.seen.iter().any(|(.., deed)| *deed == Deed::Away), "botnya tidak sempat masuk");
    rig.assert_same();
}

#[test]
fn net_5_a_closed_page_receives_a_copy() {
    let mut rig = Rig::new(3, (30, 90));
    rig.peers.iter_mut().for_each(|peer| peer.board.padding = 300_000);
    rig.run(100 * SECOND);
    rig.order(0, 1);
    rig.run(SECOND);
    rig.cut(2);
    rig.run(70 * SECOND);
    assert_eq!(rig.status(0).away, [2], "setelah semenit bot menjaga kotanya");
    assert!(!rig.status(0).is_stopped());
    let resumed = rig.relay.tick();
    rig.peers[2].link = Link::new(BUILD, 2);
    rig.peers[2].board = Toy::default();
    rig.connect(2);
    rig.order(2, 9);
    rig.run(8 * SECOND);
    assert!(rig.relay.tick() > resumed + 70, "yang lain tidak ikut menunggu salinannya");
    assert!(rig.status(0).away.is_empty(), "ia bermain sendiri lagi");
    assert!(rig.peers[2].board.seen.iter().all(|(tick, ..)| *tick > resumed), "bukan mengulang dari awal");
    let deeds = rig.peers[0].board.seen.iter().filter(|(_, player, _)| *player == 2).map(|(.., deed)| deed);
    assert_eq!(deeds.collect::<Vec<_>>(), [&Deed::Away, &Deed::Back], "perintahnya baru dihitung setelah kembali");
    rig.order(2, 11);
    rig.run(2 * SECOND);
    assert!(when(&rig.peers[0], 11).is_some());
    rig.assert_same();
}

/// Salinan yang keliru ketahuan sebelum pemainnya bermain lagi, lalu diganti.
#[test]
fn net_5_a_copy_is_checked_before_playing_on() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(90 * SECOND);
    while rig.relay.tick() % HASH_EVERY != 4 {
        rig.run(STEP);
    }
    rig.reload(2);
    rig.peers[2].board.glitch = Some(0);
    let stopped = rig.relay.tick();
    rig.run(5 * SECOND);
    let [found] = rig.wrong_at(2)[..] else { panic!("{:?}", rig.wrong_at(2)) };
    assert!(
        (stopped - 3..=stopped).contains(&found),
        "ketahuan di {found}, sebelum jamnya berjalan lagi dari {stopped}"
    );
    rig.assert_same();
}

/// Pemberi salinan yang macet di tengah jalan diganti pemain lain.
#[test]
fn net_5_another_player_takes_over_a_stuck_copy() {
    let mut rig = Rig::new(3, (60, 90));
    // Yang paling cepat diminta lebih dulu.
    (rig.peers[0].lag, rig.peers[0].gives) = ((5, 10), 2);
    rig.peers.iter_mut().for_each(|peer| peer.board.padding = 200_000);
    rig.run(90 * SECOND);
    rig.reload(2);
    let stopped = rig.relay.tick();
    rig.run(15 * SECOND);
    assert_eq!(rig.relay.tick(), stopped);
    rig.run(15 * SECOND);
    assert!(rig.relay.tick() > stopped && rig.status(0).away.is_empty());
    assert!(rig.peers[2].board.seen.is_empty() && rig.wrong_at(2).is_empty());
    rig.assert_same();
}

/// Kalau tidak ada yang bisa menyalin, laganya diputar ulang dari awal.
#[test]
fn net_5_everyone_may_leave_and_return() {
    let mut rig = Rig::new(2, (10, 40));
    rig.run(90 * SECOND);
    rig.order(1, 3);
    rig.run(2 * SECOND);
    rig.cut(0);
    rig.cut(1);
    let stopped = rig.relay.tick();
    rig.run(5 * 60 * SECOND);
    assert!(rig.relay.tick() == stopped && !rig.relay.is_abandoned());
    for seat in 0..2 {
        rig.peers[seat].link = Link::new(BUILD, 0);
        rig.peers[seat].board = Toy::default();
        rig.connect(seat);
    }
    rig.run(10 * SECOND);
    assert!(rig.relay.tick() > stopped + 50);
    assert!(rig.peers.iter().all(|peer| when(peer, 3).is_some()), "perintah lama ikut diputar ulang");
    rig.assert_same();
    rig.cut(0);
    rig.cut(1);
    rig.run(10 * 60 * SECOND);
    assert!(rig.relay.is_abandoned());
}

#[test]
fn net_5_waiting_has_a_budget_and_can_be_skipped() {
    let mut rig = Rig::new(4, (10, 20));
    rig.run(90 * SECOND);
    // Dua dari tiga yang tersisa cukup untuk lanjut.
    rig.cut(3);
    rig.run(5 * SECOND);
    rig.peers[0].link.send(&Up::Skip);
    rig.run(SECOND);
    assert_eq!((rig.status(1).skips, rig.status(1).is_stopped()), ([1, 2], true));
    rig.peers[0].link.send(&Up::Skip);
    rig.run(SECOND);
    assert!(rig.status(1).is_stopped(), "satu orang hanya satu suara");
    rig.peers[1].link.send(&Up::Skip);
    rig.run(SECOND);
    assert_eq!((&rig.status(1).away, rig.status(1).is_stopped()), (&vec![3], false));

    // Yang terus-menerus putus akhirnya tidak ditunggu lagi.
    let mut waited = Vec::new();
    for _ in 0..6 {
        rig.connect(2);
        rig.run(5 * SECOND);
        let before = rig.relay.tick();
        rig.cut(2);
        rig.run(50 * SECOND);
        waited.push(50 - (rig.relay.tick() - before) / 10);
    }
    assert!(waited[..3].iter().all(|seconds| *seconds >= 48), "{waited:?}");
    assert!((25..=32).contains(&waited[3]) && waited[4..].iter().all(|seconds| *seconds <= 1), "{waited:?}");
}

#[test]
fn net_5_leaving_on_purpose_lets_the_bot_in_at_once() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(20 * SECOND);
    rig.peers[1].link.send(&Up::Leave);
    let before = rig.relay.tick();
    rig.run(5 * SECOND);
    assert!(rig.relay.tick() > before + 45 && rig.status(0).away == [1]);
    rig.connect(1);
    rig.run(3 * SECOND);
    assert!(rig.status(0).away.is_empty(), "ia masih boleh kembali");
    rig.assert_same();
}

#[test]
fn net_5_a_silent_connection_counts_as_lost() {
    let mut rig = Rig::new(2, (10, 20));
    rig.run(20 * SECOND);
    // Kabelnya lepas tanpa pamit: tidak ada yang memanggil `lose`.
    rig.peers[1].lag = (3_600_000, 3_600_000);
    rig.run(15 * SECOND);
    assert_eq!(rig.status(0).waiting.first().map(|(player, _)| *player), Some(1));
    assert!(!rig.peers[1].connected);
}

#[test]
fn net_1_the_others_wait_for_a_slow_computer() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(10 * SECOND);
    rig.peers[1].effort = 250;
    let mut waited = false;
    for _ in 0..200 {
        rig.run(200);
        waited |= rig.status(0).slow == Some(1);
        let behind = rig.relay.tick() - rig.peers[1].board.ticks;
        assert!(behind <= 45, "tertinggal {behind} tick");
    }
    assert!(waited, "yang lain melihat siapa yang ditunggu");
    assert!(rig.status(0).away.is_empty());
    rig.peers[1].effort = 1;
    rig.run(10 * SECOND);
    assert_eq!(rig.status(0).slow, None);
    rig.assert_same();
}

/// Komputer yang sedikit terlalu lambat memperlambat laga, tetapi pemiliknya tidak pernah diganti bot.
#[test]
fn net_1_a_slightly_slow_computer_keeps_its_seat() {
    let mut rig = Rig::new(2, (10, 20));
    rig.peers[1].effort = 140;
    rig.run(20 * 60 * SECOND);
    assert!(!rig.peers[0].board.seen.iter().any(|(.., deed)| *deed == Deed::Away));
    let speed = f64::from(rig.relay.tick()) / 1200.0;
    assert!((6.5..7.5).contains(&speed), "{speed} tick per detik");
}

/// Persediaan giliran benar-benar sebanyak jeda dari server.
#[test]
fn net_1_the_stock_follows_the_delay() {
    let mut rig = Rig::new(3, (10, 20));
    rig.peers[2].lag = (300, 400);
    rig.run(40 * SECOND);
    let delay = u32::from(rig.status(0).delay);
    assert!(delay >= 4);
    let stock = [0, 1].map(|seat| rig.peers[seat].link.behind());
    assert!(stock.iter().all(|stock| (delay - 1..=delay + 2).contains(stock)), "{stock:?} dari {delay}");
}

#[test]
fn net_5_nobody_waits_for_the_defeated() {
    let mut rig = Rig::new(3, (10, 20));
    rig.peers[1].board.out_at = Some(80);
    rig.run(20 * SECOND);
    rig.cut(1);
    let before = rig.relay.tick();
    rig.run(5 * SECOND);
    assert!(rig.relay.tick() >= before + 48, "laganya tidak berhenti");
}

/// Klik pemberi salinan mendahului sisa salinannya.
#[test]
fn net_5_orders_overtake_a_copy() {
    let mut rig = Rig::new(2, (10, 20));
    rig.peers[0].board.padding = 500_000;
    rig.run(90 * SECOND);
    rig.reload(1);
    let copying = |link: &mut Link, crowded| match link.outgoing(crowded).map(|bytes| Up::decode(&bytes).unwrap()) {
        Some(Up::Copy { part, .. }) => Some(part),
        None => None,
        other => panic!("{other:?}"),
    };
    let mut link = rig.peers[0].link.clone();
    link.receive(&Down::WantCopy { to: 1 }.encode());
    link.advance(rig.now, &mut rig.peers[0].board.clone());
    while !matches!(link.outgoing(false).map(|bytes| Up::decode(&bytes).unwrap()), Some(Up::Copy { .. })) {}
    assert_eq!(copying(&mut link, false), Some(1));
    link.order(&Command::Rally { building: EntityId(1), x: 0, y: 0 });
    assert!(matches!(Up::decode(&link.outgoing(true).unwrap()), Some(Up::Order(_))));
    assert_eq!(copying(&mut link, true), None, "menunggu sampai antreannya longgar");
    assert_eq!(copying(&mut link, false), Some(2));
}

#[test]
fn net_4_each_player_may_pause_three_times() {
    let mut rig = Rig::new(2, (10, 20));
    rig.run(10 * SECOND);
    for used in 1..=3 {
        rig.peers[0].link.send(&Up::Pause);
        rig.run(SECOND);
        let before = rig.relay.tick();
        rig.run(100 * SECOND);
        assert_eq!((rig.relay.tick(), rig.status(1).paused), (before, Some(0)));
        assert_eq!((rig.status(0).pauses, rig.status(1).pauses), (3 - used, 3));
        rig.peers[1].link.send(&Up::Resume);
        rig.run(SECOND);
        assert!(rig.relay.tick() > before, "siapa pun boleh melanjutkan");
    }
    rig.peers[0].link.send(&Up::Pause);
    rig.run(SECOND);
    assert_eq!(rig.status(1).paused, None);
}

#[test]
fn ui_8_signals_reach_the_right_people() {
    let teams = [1, 2, 1, 0, 0, 0, 0, 0];
    let mut rig = Rig::with(MatchSetup { teams, ..setup(5) }, 0, (10, 20));
    rig.run(5 * SECOND);
    let (ping, say) = (Signal { at: Some([4, 5]), say: 0 }, Signal { at: None, say: 2 });
    rig.peers[0].link.send(&Up::Signal { team: true, signal: ping });
    rig.peers[3].link.send(&Up::Signal { team: true, signal: say });
    rig.peers[1].link.send(&Up::Signal { team: false, signal: say });
    (0..20).for_each(|_| rig.peers[2].link.send(&Up::Signal { team: false, signal: ping }));
    rig.run(SECOND);
    let heard = |seat: usize, from: u8| {
        let signals = rig.peers[seat].events.iter();
        signals.filter(|event| matches!(event, Event::Signal { from: by, .. } if *by == from)).count()
    };
    assert_eq!((heard(2, 0), heard(1, 0), heard(3, 0)), (1, 0, 0), "ping tim hanya untuk tim");
    assert_eq!([0, 1, 2, 4].map(|seat| heard(seat, 3)), [0; 4], "pemain tanpa tim tidak punya rekan");
    assert_eq!([0, 2, 3].map(|seat| heard(seat, 1)), [1; 3]);
    assert_eq!(heard(0, 2), 4, "yang membanjiri dibatasi");
    assert!(rig.peers.iter().all(|peer| peer.board.seen.is_empty()), "tidak pernah masuk ke simulasi");
}

/// Waktu menunggu dihitung dari jam, bukan dari jarak antarpesan.
#[test]
fn net_5_chatter_does_not_stop_the_waiting() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(20 * SECOND);
    rig.cut(1);
    for _ in 0..7000 {
        rig.relay.hear(0, Up::Pong { stamp: rig.now }, rig.now + STEP);
        rig.run(STEP);
    }
    assert_eq!(rig.status(0).away, [1], "setelah semenit bot menjaga kotanya");
}

/// Yang tertinggal bukan yang memutuskan apakah ia ditunggu.
#[test]
fn net_5_a_slow_computer_can_be_skipped() {
    let mut rig = Rig::new(2, (10, 20));
    rig.run(20 * SECOND);
    rig.peers[1].effort = 3000;
    rig.run(20 * SECOND);
    assert_eq!((rig.status(0).slow, rig.status(0).skips), (Some(1), [0, 1]));
    rig.peers[1].link.send(&Up::Skip);
    rig.run(SECOND);
    assert!(rig.status(0).away.is_empty());
    rig.peers[0].link.send(&Up::Skip);
    rig.run(SECOND);
    assert_eq!(rig.status(0).away, [1]);
}

/// Unduhan 1 Mbit per detik cukup untuk kembali ke laga delapan orang, walau salinannya hampir 2 MB.
#[test]
fn net_5_a_narrow_connection_still_gets_its_copy() {
    let mut rig = Rig::new(3, (30, 60));
    rig.peers.iter_mut().for_each(|peer| peer.board.padding = 1_900_000);
    rig.run(90 * SECOND);
    rig.reload(2);
    rig.peers[2].down.1 = 125;
    rig.run(40 * SECOND);
    assert!(rig.peers[2].connected && rig.status(0).away.is_empty(), "{:?}", rig.status(0));
    assert!(rig.relay.tick() > 850 + 150);
    rig.assert_same();
}

/// Pemberi salinan yang curang atau rusak diganti, dan kesalahannya bukan tanggungan penerimanya.
#[test]
fn net_5_a_lying_giver_is_not_asked_again() {
    let mut rig = Rig::new(3, (60, 90));
    // Yang paling cepat diminta lebih dulu.
    rig.peers[0].lag = (5, 10);
    rig.peers[0].board.lies = true;
    rig.run(90 * SECOND);
    rig.reload(2);
    rig.run(30 * SECOND);
    assert!(rig.peers[2].connected && rig.status(1).away.is_empty() && !rig.status(1).is_stopped());
    assert!(!rig.peers[2].events.contains(&Event::Refused(Refusal::Unstable)));
    rig.assert_same();
}

/// Potongan kosong bukan kemajuan, dan salinan yang tidak kunjung selesai diminta ke pemain lain.
#[test]
fn net_5_an_endless_copy_is_given_up() {
    let mut rig = Rig::new(3, (60, 90));
    (rig.peers[0].lag, rig.peers[0].gives) = ((5, 10), 0);
    rig.run(90 * SECOND);
    rig.reload(2);
    rig.run(SECOND);
    for part in 0..600 {
        let empty = Up::Copy { to: 2, part, last: false, tick: 1, hash: 1, bytes: Vec::new() };
        rig.relay.hear(0, empty, rig.now);
        rig.run(50);
    }
    assert!(rig.status(1).away.is_empty() && !rig.status(1).is_stopped(), "{:?}", rig.status(1));
    rig.assert_same();
}

/// Laporan yang tertinggal saat semuanya putus tidak boleh menghentikan pemeriksaan berikutnya.
#[test]
fn net_4_checks_go_on_after_everyone_dropped() {
    let mut rig = Rig::new(2, (5, 15));
    rig.peers[1].lag = (400, 420);
    rig.run(90 * SECOND);
    while !rig.peers[1].board.ticks.is_multiple_of(HASH_EVERY) {
        rig.run(STEP);
    }
    (0..2).for_each(|seat| rig.cut(seat));
    rig.run(2 * SECOND);
    (0..2).for_each(|seat| rig.connect(seat));
    rig.run(20 * SECOND);
    rig.peers[1].board.glitch = Some(rig.peers[1].board.ticks + 23);
    rig.run(20 * SECOND);
    assert_eq!(rig.wrong_at(1).len(), 1);
    rig.assert_same();
}

/// Yang tidak pernah melapor kehilangan suaranya, bukan mematikan pemeriksaan untuk semua orang.
#[test]
fn net_4_a_missing_report_counts_as_abstaining() {
    let mut rig = Rig::new(3, (5, 15));
    rig.run(20 * SECOND);
    let at = (rig.relay.tick() + 30).next_multiple_of(HASH_EVERY);
    while rig.relay.tick() < at + 5 {
        rig.run(STEP);
        // Pesan ini mendahului laporan aslinya, jadi laporan aslinya menjadi laporan lama.
        rig.relay.hear(2, Up::Progress { tick: rig.relay.tick(), hash: None }, rig.now);
    }
    rig.peers[1].board.glitch = Some(at + 12);
    rig.run(20 * SECOND);
    assert_eq!(rig.wrong_at(1), [at + 20]);
}

/// Yang sedang ditunggu masih boleh kembali, jadi laganya belum boleh diakhiri tanpa dia.
#[test]
fn net_2_nobody_ends_the_match_for_the_absent() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(20 * SECOND);
    rig.cut(1);
    rig.run(SECOND);
    [0, 2].iter().for_each(|seat| rig.relay.hear(*seat, Up::Over, rig.now));
    rig.run(SECOND);
    assert!(!rig.relay.is_finished());
    rig.connect(1);
    rig.run(SECOND);
    assert!(!rig.relay.is_finished(), "yang kembali belum melihat akhirnya");
    rig.relay.hear(1, Up::Over, rig.now);
    rig.run(SECOND);
    assert!(rig.relay.is_finished());
}

/// Halaman yang sudah menampilkan layar akhir menutup sambungannya. Yang tertinggal masih bisa menyusul, tetapi
/// ruangnya tidak tertahan selamanya.
#[test]
fn net_2_the_match_ends_even_after_the_winners_close_their_pages() {
    for returns in [false, true] {
        let mut rig = Rig::new(3, (10, 20));
        rig.peers.iter_mut().for_each(|peer| peer.board.over_at = Some(150));
        while rig.peers[0].board.ticks < 145 {
            rig.run(STEP);
        }
        rig.cut(1);
        // Laganya berhenti sebentar, lalu yang lain memilih lanjut tanpa dia.
        [0, 2].iter().for_each(|seat| rig.peers[*seat].link.send(&Up::Skip));
        rig.run(3 * SECOND);
        assert!(rig.relay.is_finished(), "yang sudah digantikan bot tidak ditunggu lagi");

        let mut rig = Rig::new(3, (10, 20));
        rig.peers.iter_mut().for_each(|peer| peer.board.over_at = Some(150));
        while rig.peers[0].board.ticks < 150 || rig.peers[2].board.ticks < 150 {
            if rig.relay.tick() == 151 && rig.peers[1].connected {
                rig.cut(1);
            }
            rig.run(STEP);
        }
        rig.run(SECOND);
        [0, 2].iter().for_each(|seat| rig.cut(*seat));
        rig.run(5 * SECOND);
        assert!(!rig.relay.is_finished());
        if returns {
            rig.connect(1);
            rig.run(5 * SECOND);
            assert_eq!(rig.peers[1].link.done(), Some(rig.relay.tick()));
        } else {
            rig.run(60 * SECOND);
        }
        assert!(rig.relay.is_finished(), "{returns}");
    }
}

/// Yang kotanya sedang dijaga bot dan baru kembali juga berhak melihat akhirnya.
#[test]
fn net_2_whoever_is_returning_still_sees_the_end() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(10 * SECOND);
    rig.cut(1);
    rig.relay.hear(1, Up::Leave, rig.now);
    rig.run(5 * SECOND);
    rig.connect(1);
    rig.run(30);
    [0, 2].iter().for_each(|seat| rig.relay.hear(*seat, Up::Over, rig.now));
    rig.relay.poll(rig.now);
    assert!(!rig.relay.is_finished());
    rig.run(3 * SECOND);
    assert!(rig.status(1).away.is_empty() && !rig.relay.is_finished());
    rig.relay.hear(1, Up::Over, rig.now);
    rig.run(SECOND);
    assert!(rig.relay.is_finished());
}

/// Yang keluar lewat ruang tunggu saat sambungan laganya putus juga langsung diganti bot.
#[test]
fn net_5_leaving_while_offline_lets_the_bot_in_too() {
    let mut rig = Rig::new(3, (10, 20));
    rig.run(20 * SECOND);
    rig.cut(1);
    rig.run(SECOND);
    rig.relay.hear(1, Up::Leave, rig.now);
    rig.run(SECOND);
    assert_eq!((rig.status(0).away.as_slice(), rig.status(0).is_stopped()), ([1].as_slice(), false));
    assert_eq!(rig.peers[0].board.seen.iter().filter(|(.., deed)| *deed == Deed::Away).count(), 1);
}

/// Menyambung berulang-ulang meminta seluruh catatan laga tiap kali, jadi dibatasi.
#[test]
fn tek_21_endless_reconnecting_is_refused() {
    let mut rig = Rig::new(2, (10, 20));
    rig.run(20 * SECOND);
    let now = rig.now;
    let mut knock = |at: u64| rig.relay.hello(1, PROTOCOL, BUILD, None, at);
    assert!((0..100).filter(|_| knock(now).is_ok()).count() < 10);
    assert_eq!(knock(now), Err(Refusal::Busy));
    assert_eq!(knock(now + 10 * SECOND), Ok(()));
}

#[test]
fn net_2_the_match_ends_when_everyone_has_seen_the_end() {
    let mut rig = Rig::new(3, (10, 90));
    rig.peers.iter_mut().for_each(|peer| peer.board.over_at = Some(150));
    rig.run(14 * SECOND);
    assert!(!rig.relay.is_finished());
    rig.run(4 * SECOND);
    assert!(rig.relay.is_finished());
    let last = rig.relay.tick();
    rig.run(5 * SECOND);
    assert_eq!(rig.relay.tick(), last);
}

/// Satu jam yang buruk: jeda tinggi, putus acak, halaman ditutup, dan komputer yang salah hitung.
#[test]
fn uji_9_an_unlucky_hour_ends_in_the_same_state() {
    let mut rig = Rig::new(8, (100, 250));
    rig.peers.iter_mut().for_each(|peer| peer.board.padding = 90_000);
    let mut lost = [0_u64; 8];
    for second in 0..3600_u64 {
        rig.run(SECOND);
        let seat = rig.roll((0, 7)) as usize;
        if rig.roll((0, 3)) == 0 {
            rig.order(seat, second as i32);
        }
        match rig.roll((0, 119)) {
            0 if rig.peers[seat].connected => {
                rig.cut(seat);
                lost[seat] = second + rig.roll((1, 90));
            }
            1 if second % 900 == 7 => rig.peers[seat].board.glitch = Some(rig.peers[seat].board.ticks + 30),
            _ => {}
        }
        for (seat, back) in lost.iter_mut().enumerate() {
            if !rig.peers[seat].connected && second >= *back {
                if second % 2 == 0 {
                    rig.peers[seat].link = Link::new(BUILD, 0);
                    rig.peers[seat].board = Toy { padding: 90_000, ..Toy::default() };
                }
                rig.connect(seat);
            }
        }
    }
    for seat in 0..8 {
        if !rig.peers[seat].connected {
            rig.connect(seat);
        }
    }
    rig.run(20 * SECOND);
    assert!(rig.relay.tick() > 20_000, "laganya maju {} tick", rig.relay.tick());
    rig.assert_same();
}

/// Pesan kacau dari luar tidak boleh membuat panic.
#[test]
fn tek_21_garbage_never_panics() {
    let mut rig = Rig::new(3, (5, 15));
    rig.run(3 * SECOND);
    let mut noise = 5;
    for round in 0..30_000_usize {
        noise = mix(noise, round as u64);
        let bytes = noise.to_le_bytes().repeat(3);
        let length = round % 24;
        let mut message = vec![(noise >> 50) as u8 % 14];
        message.extend(&bytes[..length]);
        if let Some(up) = Up::decode(&message) {
            rig.relay.hear((round % 9) as u8, up, rig.now);
        }
        let _ = Down::decode(&message);
        let mut link = rig.peers[0].link.clone();
        link.receive(&message);
        link.advance(rig.now, &mut Toy::default());
        rig.relay.poll(rig.now);
    }
}
