//! Delapan halaman lobi: membuat ruang, mengatur laga, dan main lagi setelah selesai (§8.2).

use crate::{BUILD, Dice, Failure};
use kala_net::{Ask, RoomView, Tell};
use std::io::ErrorKind;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Error, Message, WebSocket};

const PULSE: Duration = Duration::from_secs(20);

struct Page {
    socket: WebSocket<MaybeTlsStream<TcpStream>>,
    pulsed: Instant,
    room: Option<RoomView>,
}

impl Page {
    fn open(server: SocketAddr, first: &Ask) -> Result<Self, Failure> {
        let (socket, _) = tungstenite::connect(format!("ws://{server}/ws/lobby"))?;
        if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
            stream.set_read_timeout(Some(Duration::from_millis(1)))?;
        }
        let mut page = Self { socket, pulsed: Instant::now(), room: None };
        page.ask(first)?;
        Ok(page)
    }

    fn ask(&mut self, ask: &Ask) -> Result<(), Failure> {
        Ok(self.socket.send(Message::text(serde_json::to_string(ask)?))?)
    }

    fn read(&mut self) -> Result<(), Failure> {
        if self.pulsed.elapsed() > PULSE {
            self.pulsed = Instant::now();
            self.ask(&Ask::Pulse)?;
        }
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => match serde_json::from_str(&text)? {
                    Tell::Room { room } => self.room = Some(room),
                    Tell::Refused { why } => return Err(format!("lobi menolak: {why}").into()),
                    Tell::Pulse => {}
                },
                Ok(_) => {}
                Err(Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Ok(());
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
}

pub struct Lobby {
    pages: Vec<Page>,
}

impl Lobby {
    pub fn gather(server: SocketAddr, people: usize) -> Result<Self, Failure> {
        let build = format!("{BUILD:x}");
        let nation = "?".to_owned();
        let create = Ask::Create { build: build.clone(), name: "Pemain 1".into(), nation: nation.clone() };
        let mut lobby = Self { pages: vec![Page::open(server, &create)?] };
        let room = lobby.wait("ruang", |_| true)?.code;
        for number in 2..=people {
            let (build, room, nation) = (build.clone(), room.clone(), nation.clone());
            let join = Ask::Join { build, room, name: format!("Pemain {number}"), nation, token: None };
            lobby.pages.push(Page::open(server, &join)?);
        }
        lobby.wait("semua orang", |room| room.seats.len() == people)?;
        Ok(lobby)
    }

    fn wait(&mut self, what: &str, right: impl Fn(&RoomView) -> bool) -> Result<RoomView, Failure> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(20) {
            self.read()?;
            if self.pages.iter().all(|page| page.room.as_ref().is_some_and(&right)) {
                return Ok(self.pages[0].room.clone().ok_or("ruang kosong")?);
            }
        }
        Err(format!("lobi: terlalu lama menunggu {what}").into())
    }

    fn read(&mut self) -> Result<(), Failure> {
        self.pages.iter_mut().try_for_each(Page::read)
    }

    /// Memulai laga dengan peta dan tim acak. Hasilnya kunci tiap kursi.
    pub fn start(&mut self, dice: &mut Dice) -> Result<Vec<String>, Failure> {
        let teams = dice.roll(0, 2) as u8;
        let kind = dice.roll(0, 7) as u8;
        self.pages[0].ask(&Ask::Map { size: 2, kind })?;
        for page in &mut self.pages {
            let seat = page.room.as_ref().map_or(0, |room| room.seat);
            let team = if teams == 0 { 0 } else { seat % (teams + 1) + 1 };
            page.ask(&Ask::Team { seat, team })?;
            page.ask(&Ask::Ready { ready: true })?;
        }
        self.wait("semua siap", |room| room.problem.is_none())?;
        self.pages[0].ask(&Ask::Start)?;
        self.wait("laga", |room| room.playing)?;
        println!("  peta nomor {kind}, {}", if teams == 0 { "tanpa tim".into() } else { format!("{} tim", teams + 1) });
        let token = |page: &Page| page.room.as_ref().map(|room| room.token.clone());
        Ok(self.pages.iter().filter_map(token).collect())
    }

    pub fn is_playing(&mut self) -> Result<bool, Failure> {
        self.read()?;
        Ok(self.pages[0].room.as_ref().is_some_and(|room| room.playing))
    }
}
