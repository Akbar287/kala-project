//! Server sungguhan di port lokal, dimasuki lewat WebSocket seperti dari browser (`NET-2`, `NET-6`).
#![allow(clippy::unwrap_used)]

use kala_data::{Command, Deed, EntityId, GameData};
use kala_net::{Ask, Board, Down, Event, Link, Problem, Refusal, RoomView, Standing, Tell, Up};
use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Error, Message, WebSocket};

const BUILD: u64 = 0xabc;

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn server() -> SocketAddr {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            sender.send(listener.local_addr().unwrap()).unwrap();
            kala_server::serve(listener, kala_server::hall(&GameData::shipped(), 1)).await.unwrap();
        });
    });
    receiver.recv().unwrap()
}

fn connect(at: SocketAddr, path: &str) -> Socket {
    let (socket, _) = tungstenite::connect(format!("ws://{at}{path}")).unwrap();
    let MaybeTlsStream::Plain(stream) = socket.get_ref() else { panic!() };
    stream.set_read_timeout(Some(Duration::from_millis(5))).unwrap();
    socket
}

/// Pesan berikutnya, atau tidak ada kalau belum datang. Yang ditutup menjadi `Err`.
fn poll(socket: &mut Socket) -> Result<Option<Message>, ()> {
    match socket.read() {
        Ok(Message::Close(_)) => Err(()),
        Ok(message) => Ok(Some(message)),
        Err(Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None),
        Err(_) => Err(()),
    }
}

fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = ready() {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "terlalu lama menunggu {what}");
    }
}

struct Page {
    socket: Socket,
    room: Option<RoomView>,
}

impl Page {
    fn open(at: SocketAddr, first: &Ask) -> Self {
        let mut page = Self { socket: connect(at, "/ws/lobby"), room: None };
        page.ask(first);
        page
    }

    fn create(at: SocketAddr) -> Self {
        Self::open(at, &Ask::Create { build: format!("{BUILD:x}"), name: "Ana".into(), nation: "IDN".into() })
    }

    fn join(at: SocketAddr, room: &str, build: u64, token: Option<String>) -> Self {
        let (room, build) = (room.to_owned(), format!("{build:x}"));
        Self::open(at, &Ask::Join { build, room, name: "Bima".into(), nation: "?".into(), token })
    }

    fn ask(&mut self, ask: &Ask) {
        self.socket.send(Message::text(serde_json::to_string(ask).unwrap())).unwrap();
    }

    fn tell(&mut self) -> Tell {
        wait("kabar lobi", || match poll(&mut self.socket).unwrap()? {
            Message::Text(text) => Some(serde_json::from_str(&text).unwrap()),
            other => panic!("{other:?}"),
        })
    }

    /// Menunggu sampai isi ruangnya seperti ini.
    fn until(&mut self, what: &str, right: impl Fn(&RoomView) -> bool) -> RoomView {
        loop {
            if let Some(room) = self.room.take_if(|room| right(room)) {
                self.room = Some(room.clone());
                return room;
            }
            match self.tell() {
                Tell::Room { room } => self.room = Some(room),
                other => panic!("menunggu {what}, menerima {other:?}"),
            }
        }
    }

    fn refusal(&mut self) -> Refusal {
        loop {
            if let Tell::Refused { why } = self.tell() {
                return why;
            }
        }
    }
}

#[derive(Default)]
struct Toy(u64, u32, Vec<u8>);

impl Board for Toy {
    fn restart(&mut self) {
        *self = Self::default();
    }
    fn restore(&mut self, copy: &[u8]) -> bool {
        self.0 = u64::from_le_bytes(copy[..8].try_into().unwrap());
        true
    }
    fn give(&mut self, player: u8, deed: Deed) {
        self.0 = deed
            .encode()
            .iter()
            .fold(self.0 ^ u64::from(player), |state, byte| state.rotate_left(7) ^ u64::from(*byte));
        self.2.push(player);
    }
    fn step(&mut self) {
        self.0 = self.0.wrapping_mul(31).wrapping_add(7);
        self.1 += 1;
    }
    fn hash(&self) -> u64 {
        self.0
    }
    fn copy(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn standing(&self) -> Standing {
        if self.1 >= 60 { Standing::Over } else { Standing::Playing }
    }
}

struct Player {
    socket: Socket,
    link: Link,
    board: Toy,
    events: Vec<Event>,
    closed: bool,
}

impl Player {
    fn sit(at: SocketAddr, token: &str) -> Self {
        let mut link = Link::new(BUILD, u128::from_str_radix(token, 16).unwrap());
        link.open();
        Self { socket: connect(at, "/ws/match"), link, board: Toy::default(), events: Vec::new(), closed: false }
    }

    fn run(&mut self, start: Instant) {
        match poll(&mut self.socket) {
            Ok(Some(Message::Binary(bytes))) => self.events.extend(self.link.receive(&bytes)),
            Ok(_) => {}
            Err(()) => self.closed = true,
        }
        assert!(!self.link.is_broken());
        while self.link.advance(start.elapsed().as_millis() as u64, &mut self.board) {}
        while let Some(bytes) = self.link.outgoing(false).filter(|_| !self.closed) {
            self.closed |= self.socket.send(Message::binary(bytes)).is_err();
        }
    }
}

#[test]
fn net_6_two_people_meet_play_and_meet_again() {
    let at = server();
    let mut ana = Page::create(at);
    let code = ana.until("ruang", |_| true).code;
    assert!(code.len() == 10 && code.chars().all(|letter| letter.is_ascii_alphanumeric()));
    let mut bima = Page::join(at, &code.to_lowercase(), BUILD, None);
    assert_eq!(ana.until("tamu", |room| room.seats.len() == 2).problem, Some(Problem::NotReady));
    bima.ask(&Ask::Ready { ready: true });
    ana.until("siap", |room| room.problem.is_none());
    ana.ask(&Ask::Start);
    let tokens = [&mut ana, &mut bima].map(|page| page.until("laga", |room| room.playing).token);
    assert_ne!(tokens[0], tokens[1]);

    let start = Instant::now();
    let mut players = tokens.each_ref().map(|token| Player::sit(at, token));
    wait("giliran", || {
        players.iter_mut().for_each(|player| player.run(start));
        players.iter().all(|player| player.board.1 > 10).then_some(())
    });
    players[1].link.order(&Command::Rally { building: EntityId(3), x: 5, y: 5 });
    // Laganya dibuka di tab lain: tab lama diberi tahu, dan yang baru melanjutkan.
    let mut moved = Player::sit(at, &tokens[0]);
    wait("pindah tab", || {
        players.iter_mut().for_each(|player| player.run(start));
        moved.run(start);
        players[0].events.contains(&Event::Refused(Refusal::Elsewhere)).then_some(())
    });
    std::mem::swap(&mut players[0], &mut moved);
    wait("akhir laga", || {
        players.iter_mut().for_each(|player| player.run(start));
        players.iter().all(|player| player.closed && player.link.behind() == 0).then_some(())
    });
    assert_eq!(players[0].board.0, players[1].board.0);
    assert_eq!((&players[0].board.2, players[0].board.1), (&vec![1], players[1].board.1));
    assert!((60..70).contains(&players[0].board.1), "berhenti setelah semua melihat akhirnya");

    let after = bima.until("ruang tunggu", |room| !room.playing);
    assert_eq!((after.round, after.seats[1].ready, after.seats.len()), (1, false, 2));
    let mut late = Player::sit(at, &tokens[0]);
    wait("penolakan", || {
        late.run(start);
        late.events.contains(&Event::Refused(Refusal::NoRoom)).then_some(())
    });
}

#[test]
fn net_6_a_reloaded_page_keeps_its_seat() {
    let at = server();
    let mut ana = Page::create(at);
    let room = ana.until("ruang", |_| true);
    let mut bima = Page::join(at, &room.code, BUILD, None);
    let token = bima.until("ruang", |_| true).token;
    drop(bima);
    ana.until("tamu pergi", |room| room.seats.len() == 2 && !room.seats[1].online);
    let mut bima = Page::join(at, &room.code, BUILD, Some(token.clone()));
    assert_eq!(bima.until("ruang", |_| true).seat, 1);
    ana.until("tamu kembali", |room| room.seats.len() == 2 && room.seats[1].online);

    let mut copy = Page::join(at, &room.code, BUILD, Some(token));
    assert_eq!(bima.refusal(), Refusal::Elsewhere);
    copy.until("ruang", |room| room.seats.len() == 2);
    ana.ask(&Ask::Remove { seat: 1 });
    assert_eq!(copy.refusal(), Refusal::Kicked);
    ana.ask(&Ask::Leave);
    wait("ruang dihapus", || health(at).contains("\"rooms\":0").then_some(()));
    assert_eq!(Page::join(at, &room.code, BUILD, None).refusal(), Refusal::NoRoom);
}

#[test]
fn tek_21_strangers_are_turned_away() {
    let at = server();
    let code = Page::create(at).until("ruang", |_| true).code;
    assert_eq!(Page::join(at, &code, BUILD + 1, None).refusal(), Refusal::OtherVersion);
    assert_eq!(Page::join(at, "TIDAKADA22", BUILD, None).refusal(), Refusal::NoRoom);
    assert_eq!(Page::open(at, &Ask::Start).refusal(), Refusal::Strange);
    let mut rude = connect(at, "/ws/lobby");
    rude.send(Message::text("{\"type\":\"apa saja\"}")).unwrap();
    assert!(matches!(poll_text(&mut rude), Some(text) if text.contains("strange")));

    // Pesan yang kelewat besar menutup sambungannya.
    let mut big = connect(at, "/ws/lobby");
    let _ = big.send(Message::text("x".repeat(100_000)));
    wait("ditutup", || poll(&mut big).is_err().then_some(()));

    // Halaman dari situs lain tidak boleh menyambung.
    let mut foreign = format!("ws://{at}/ws/lobby").into_client_request().unwrap();
    foreign.headers_mut().insert("origin", "https://jahat.contoh".parse().unwrap());
    let Err(Error::Http(response)) = tungstenite::connect(foreign) else { panic!("situs lain diterima") };
    assert_eq!(response.status(), 503);

    // Kunci yang asal tidak membuka kursi siapa pun.
    let mut thief = connect(at, "/ws/match");
    let hello = Up::Hello { protocol: kala_net::PROTOCOL, build: BUILD, token: 1, have: None };
    thief.send(Message::binary(hello.encode())).unwrap();
    let answer = wait("penolakan", || poll(&mut thief).unwrap());
    assert_eq!(Down::decode(&answer.into_data()), Some(Down::Refused(Refusal::NoRoom)));
}

/// Satu orang tidak bisa menghabiskan ruang untuk semua orang.
#[test]
fn tek_21_one_address_opens_sixteen_rooms_at_most() {
    let at = server();
    let mut pages = (0..16).map(|_| Page::create(at)).collect::<Vec<_>>();
    pages.iter_mut().for_each(|page| drop(page.until("ruang", |_| true)));
    assert_eq!(Page::create(at).refusal(), Refusal::Busy);
    pages[0].ask(&Ask::Leave);
    wait("ruang dihapus", || health(at).contains("\"rooms\":15").then_some(()));
    Page::create(at).until("ruang", |_| true);
}

/// Pesan laga yang membanjir memutus pengirimnya saja, dan menyambung berulang-ulang ditutup tanpa jawaban
/// supaya halaman yang jujur mencoba lagi.
#[test]
fn tek_21_a_flood_only_ends_its_own_connection() {
    let at = server();
    let mut ana = Page::create(at);
    let code = ana.until("ruang", |_| true).code;
    let mut bima = Page::join(at, &code, BUILD, None);
    bima.ask(&Ask::Ready { ready: true });
    ana.until("siap", |room| room.seats.len() == 2 && room.problem.is_none());
    ana.ask(&Ask::Start);
    let [token, other] = [&mut ana, &mut bima].map(|page| page.until("laga", |room| room.playing).token);
    let (start, mut calm) = (Instant::now(), Player::sit(at, &other));
    let hello = Up::Hello { protocol: kala_net::PROTOCOL, build: BUILD, token: 0, have: None };
    let Up::Hello { protocol, build, have, .. } = hello else { unreachable!() };
    let hello = Up::Hello { protocol, build, token: u128::from_str_radix(&token, 16).unwrap(), have }.encode();

    let mut noisy = connect(at, "/ws/match");
    noisy.send(Message::binary(hello.clone())).unwrap();
    let pong = Up::Pong { stamp: 0 }.encode();
    let sent = (0..30_000).take_while(|_| noisy.send(Message::binary(pong.clone())).is_ok()).count();
    wait("diputus", || {
        calm.run(start);
        poll(&mut noisy).is_err().then_some(())
    });
    assert!(sent > 5000, "{sent}");

    let answers = (0..20).map(|_| {
        let mut again = connect(at, "/ws/match");
        again.send(Message::binary(hello.clone())).unwrap();
        wait("jawaban", || match poll(&mut again) {
            Ok(None) => None,
            Ok(Some(message)) => Some(Down::decode(&message.into_data())),
            Err(()) => Some(None),
        })
    });
    let answers = answers.collect::<Vec<_>>();
    assert!(matches!(answers[0], Some(Down::Welcome { .. })) && answers[19].is_none(), "{answers:?}");
    calm.run(start);
    assert!(!calm.closed);
}

#[test]
fn tek_21_refusals_have_one_name_everywhere() {
    use Refusal::{Busy, Elsewhere, Full, Kicked, NoRoom, OtherVersion, Playing, Strange, Unstable};
    for refusal in [NoRoom, Full, Playing, OtherVersion, Busy, Elsewhere, Kicked, Unstable, Strange] {
        assert_eq!(serde_json::to_value(refusal).unwrap(), refusal.key());
    }
}

fn poll_text(socket: &mut Socket) -> Option<String> {
    let message = wait("jawaban", || poll(socket).unwrap());
    message.into_text().ok().map(|text| text.to_string())
}

fn health(at: SocketAddr) -> String {
    let mut stream = TcpStream::connect(at).unwrap();
    stream.write_all(b"GET /health HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn tek_20_health_counts_matches() {
    let at = server();
    let mut ana = Page::create(at);
    ana.until("ruang", |_| true);
    ana.ask(&Ask::AddBot { level: "easy".into() });
    ana.ask(&Ask::Start);
    ana.until("laga", |room| room.playing);
    let answer = health(at);
    assert!(answer.ends_with("{\"rooms\":1,\"matches\":1,\"connections\":1}\n"), "{answer}");
}
