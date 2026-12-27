//! Pemain uji. Yang native memakai [`Link`] langsung, dan yang Wasm menjalankan `web/scripts/net.mjs`.

use crate::{BUILD, Dice, Failure, Ledger, Plan};
use kala_bot::{Bot, Table};
use kala_data::{Deed, GameData, MatchSetup, Record};
use kala_net::{Chair, Event, Link};
use std::io::{BufRead, BufReader, ErrorKind};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tungstenite::{Error, Message, WebSocket};

/// Sama dengan di `web/src/online.ts`.
const SILENCE: Duration = Duration::from_secs(8);
const HASH_EVERY: u32 = 100;
/// Halamannya dimuat ulang kira-kira tiap sekian detik.
const RELOAD: (u64, u64) = (150, 600);

#[derive(Debug, Default)]
pub struct Tally {
    pub cuts: AtomicU32,
    pub reloads: AtomicU32,
    pub copies: AtomicU32,
    pub stand_ins: AtomicU32,
}

#[derive(Debug)]
pub struct Task {
    pub name: String,
    pub token: String,
    pub seed: u64,
    pub plan: Arc<Plan>,
    pub ledger: Arc<Ledger>,
    pub tally: Arc<Tally>,
}

pub enum Handle {
    Native { stop: Arc<AtomicBool>, thread: JoinHandle<Option<Record>> },
    Wasm { stop: Arc<AtomicBool>, child: Child, reader: JoinHandle<()> },
}

impl Handle {
    /// Menghentikan pemain ini. Yang native memberikan rekamannya.
    pub fn finish(self) -> Option<Record> {
        match self {
            Self::Native { stop, thread } => {
                stop.store(true, Relaxed);
                thread.join().ok().flatten()
            }
            Self::Wasm { stop, mut child, reader } => {
                stop.store(true, Relaxed);
                drop(child.stdin.take());
                let _ = child.wait();
                let _ = reader.join();
                None
            }
        }
    }
}

/// Satu halaman yang terbuka: sambungan, giliran, dan mejanya.
struct Page {
    link: Link,
    socket: Option<WebSocket<TcpStream>>,
    heard: Instant,
    retry: Instant,
    seat: Option<(u8, MatchSetup, Vec<String>)>,
    table: Option<Table>,
    pilot: Option<Bot>,
}

pub fn native(task: Task, server: SocketAddr, data: &GameData) -> Result<Handle, Failure> {
    let stop = Arc::new(AtomicBool::new(false));
    let (stopped, data) = (Arc::clone(&stop), data.clone());
    let token = u128::from_str_radix(&task.token, 16)?;
    let thread = std::thread::spawn(move || {
        let fresh = || Page {
            link: Link::new(BUILD, token),
            socket: None,
            heard: Instant::now(),
            retry: Instant::now(),
            seat: None,
            table: None,
            pilot: None,
        };
        let (mut page, start, mut dice) = (fresh(), Instant::now(), Dice(task.seed));
        let mut lifetime = move || Duration::from_secs(dice.roll(RELOAD.0, RELOAD.1));
        let mut reload = Instant::now() + lifetime() / task.plan.speed;
        while !stopped.load(Relaxed) {
            if Instant::now() > reload {
                task.tally.reloads.fetch_add(1, Relaxed);
                page = fresh();
                reload = Instant::now() + lifetime() / task.plan.speed;
            }
            page.turn(&task, server, &data, (start.elapsed() * task.plan.speed).as_millis() as u64);
        }
        let away = |record: &Record| record.acts.iter().filter(|act| act.deed == Deed::Away).count();
        let (player, _, names) = page.seat?;
        let record = page.table?.record(names, player)?;
        task.tally.stand_ins.fetch_max(away(&record) as u32, Relaxed);
        Some(record)
    });
    Ok(Handle::Native { stop, thread })
}

impl Page {
    fn turn(&mut self, task: &Task, server: SocketAddr, data: &GameData, now: u64) {
        if self.socket.is_none() && Instant::now() >= self.retry {
            self.retry = Instant::now() + Duration::from_millis(500) / task.plan.speed;
            self.socket = connect(server);
            if self.socket.is_some() {
                self.heard = Instant::now();
                self.link.open();
            }
        }
        if self.socket.is_none() {
            std::thread::sleep(Duration::from_millis(2));
        }
        if !self.read(task, data) || self.link.is_broken() || self.heard.elapsed() > SILENCE {
            self.socket = None;
        }
        if let (Some(table), Some((me, setup, _))) = (&mut self.table, &self.seat) {
            let until = Instant::now() + Duration::from_millis(40);
            while Instant::now() < until {
                let (before, was_over) = (table.world.tick(), table.world.is_over());
                if !self.link.advance(now, &mut Chair { table, data, setup, me: *me }) {
                    break;
                }
                let tick = table.world.tick();
                if tick > before + 1 {
                    task.tally.copies.fetch_add(1, Relaxed);
                }
                let ends = table.world.is_over() && !was_over && tick == before + 1;
                if ends || (tick.is_multiple_of(HASH_EVERY) && tick == before + 1 && !was_over) {
                    task.ledger.note(&task.name, tick, table.world.state_hash());
                }
                let pilot = self.pilot.as_mut().filter(|_| self.link.behind() < 20);
                if let Some(order) = pilot.and_then(|pilot| pilot.act(&table.world.view(*me))) {
                    self.link.order(&order.command);
                }
            }
        }
        while let Some(socket) = &mut self.socket {
            let Some(bytes) = self.link.outgoing(false) else { break };
            if socket.send(Message::binary(bytes)).is_err() {
                self.socket = None;
            }
        }
    }

    /// Membaca semua yang sudah datang. Salah kalau sambungannya putus.
    fn read(&mut self, task: &Task, data: &GameData) -> bool {
        while let Some(socket) = &mut self.socket {
            let bytes = match socket.read() {
                Ok(Message::Binary(bytes)) => bytes,
                Ok(Message::Close(_)) => return false,
                Ok(_) => continue,
                Err(Error::Io(error)) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return true;
                }
                Err(_) => return false,
            };
            self.heard = Instant::now();
            match self.link.receive(&bytes) {
                Some(Event::Welcome { player, setup, names }) if self.seat.is_none() => {
                    self.table = Some(Table::start(data, setup.clone()));
                    self.pilot = Some(Bot::new(data.bot("normal"), task.seed, player));
                    self.seat = Some((player, setup, names));
                }
                Some(Event::Split { tick, wrong }) => self.report(task, tick, wrong),
                _ => {}
            }
        }
        true
    }

    fn report(&self, task: &Task, tick: u32, wrong: bool) {
        task.ledger.fault(format!(
            "{}: keadaan berbeda di tick {tick}{}",
            task.name,
            if wrong { ", yang ini salah" } else { "" }
        ));
        let Some(table) = &self.table else { return };
        let file = task.plan.reports.join(format!("beda-{}-{tick}.kala", task.name.replace([' ', '(', ')'], "")));
        let _ = std::fs::create_dir_all(&task.plan.reports);
        let _ = std::fs::write(file, table.write(0, 0, 0));
    }
}

fn connect(server: SocketAddr) -> Option<WebSocket<TcpStream>> {
    let stream = TcpStream::connect(server).ok()?;
    stream.set_nodelay(true).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let (socket, _) = tungstenite::client(format!("ws://{server}/ws/match"), stream).ok()?;
    socket.get_ref().set_read_timeout(Some(Duration::from_millis(2))).ok()?;
    Some(socket)
}

pub fn wasm(task: Task, server: SocketAddr) -> Result<Handle, Failure> {
    let mut dice = Dice(task.seed);
    let mut command = Command::new("node");
    command.args(&task.plan.node).arg(format!("ws://{server}/ws/match")).arg(format!("{BUILD:x}")).arg(&task.token);
    let forget = dice.roll(RELOAD.0, RELOAD.1);
    command.args([task.seed, task.plan.speed.into(), forget].map(|number| number.to_string()));
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let output = child.stdout.take().ok_or("keluaran node tidak terbaca")?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) else {
                task.ledger.fault(format!("{}: {line}", task.name));
                continue;
            };
            let number = |name: &str| message[name].as_u64().unwrap_or(0) as u32;
            match message["type"].as_str() {
                Some("hash") => {
                    let hash = message["hash"].as_str().and_then(|hash| u64::from_str_radix(hash, 16).ok());
                    task.ledger.note(&task.name, number("tick"), hash.unwrap_or(0));
                }
                Some("reload") => {
                    task.tally.reloads.fetch_add(1, Relaxed);
                }
                Some("split") => {
                    let wrong = if message["wrong"] == true { ", yang ini salah" } else { "" };
                    task.ledger.fault(format!("{}: keadaan berbeda di tick {}{wrong}", task.name, number("tick")));
                }
                _ => {}
            }
        }
        if !stopped.load(Relaxed) {
            task.ledger.fault(format!("{} mati di tengah laga", task.name));
        }
    });
    Ok(Handle::Wasm { stop, child, reader })
}
