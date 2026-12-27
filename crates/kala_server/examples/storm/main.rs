//! `UJI-9`: laga delapan orang lewat jaringan yang sengaja buruk, tanpa beda hash.
//!
//! Servernya sungguhan. Tiap pemain punya perantara sendiri yang menahan, menyendat, dan memutus
//! sambungannya. Pemain native dan pemain Wasm di Node dimainkan bot, tetapi perintahnya lewat jaringan
//! seperti klik orang. Dijalankan lewat `cargo xtask net`.

mod lobby;
mod player;
mod proxy;

use kala_bot::Playback;
use kala_data::{GameData, Record};
use player::{Tally, Task};
use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

pub type Failure = Box<dyn std::error::Error + Send + Sync>;

/// Sidik versi. Semua pemain di sini memakai kode yang sama.
pub const BUILD: u64 = 0x5707;

#[derive(Debug, Clone)]
pub struct Plan {
    /// Lamanya menurut jam permainan, dalam tick.
    ticks: u32,
    speed: u32,
    seed: u64,
    native: usize,
    wasm: usize,
    /// Berkas untuk pemain Wasm: skrip, modul, data umum, dan folder paket bangsa.
    node: Vec<PathBuf>,
    reports: PathBuf,
}

/// Bilangan acak kecil yang bisa diulang dari seed yang sama (SplitMix64).
#[derive(Debug, Clone)]
pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, least: u64, most: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        least + (mixed ^ (mixed >> 31)) % (most - least + 1)
    }
}

/// Hash tiap tick dari semua pemain. Perbandingannya terpisah dari milik server.
#[derive(Debug, Default)]
pub struct Ledger {
    seen: Mutex<BTreeMap<u32, (u64, BTreeSet<String>)>>,
    faults: Mutex<Vec<String>>,
}

impl Ledger {
    pub fn note(&self, who: &str, tick: u32, hash: u64) {
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let (first, voters) = seen.entry(tick).or_insert_with(|| (hash, BTreeSet::new()));
        voters.insert(who.to_owned());
        if *first != hash {
            self.fault(format!("{who}: hash di tick {tick} {hash:016x}, pemain lain {first:016x}"));
        }
    }

    pub fn fault(&self, text: String) {
        self.faults.lock().unwrap_or_else(PoisonError::into_inner).push(text);
    }

    fn latest(&self) -> u32 {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner).keys().next_back().copied().unwrap_or(0)
    }
}

fn plan() -> Result<Plan, Failure> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let value = |name: &str| args.iter().position(|arg| arg == name).and_then(|at| args.get(at + 1));
    let number = |name: &str, usual: u64| value(name).map_or(Ok(usual), |text| text.parse::<u64>());
    let node = ["--script", "--module", "--core", "--nations"].iter().filter_map(|name| value(name).map(PathBuf::from));
    let node = node.collect::<Vec<_>>();
    Ok(Plan {
        ticks: number("--minutes", 6)? as u32 * 600,
        speed: number("--speed", 1)? as u32,
        seed: number("--seed", 1)?,
        native: number("--native", 4)? as usize,
        wasm: if node.len() == 4 { number("--wasm", 4)? as usize } else { 0 },
        node,
        reports: value("--reports").map_or_else(|| "target/net".into(), PathBuf::from),
    })
}

fn main() -> Result<(), Failure> {
    let plan = Arc::new(plan()?);
    let data = GameData::shipped();
    let server = start_server(&data, plan.speed)?;
    let tally = Arc::new(Tally::default());
    let mut dice = Dice(plan.seed);
    let start = Instant::now();
    // Laga yang macet total dihentikan, supaya kegagalannya terlihat.
    let patience =
        Duration::from_millis(u64::from(plan.ticks) * 100 / u64::from(plan.speed)) * 3 + Duration::from_secs(60);
    let mut lobby = lobby::Lobby::gather(server, plan.native + plan.wasm)?;
    let (mut ticks, mut rounds, mut faults) = (0, 0, Vec::new());
    while ticks < plan.ticks && faults.is_empty() {
        rounds += 1;
        let tokens = lobby.start(&mut dice)?;
        let ledger = Arc::new(Ledger::default());
        let task = |seat: usize, token: &String| Task {
            name: format!("pemain {seat} ({})", if seat < plan.native { "native" } else { "wasm" }),
            token: token.clone(),
            seed: plan.seed * 1000 + rounds * 100 + seat as u64,
            plan: Arc::clone(&plan),
            ledger: Arc::clone(&ledger),
            tally: Arc::clone(&tally),
        };
        let proxies = tokens.iter().map(|_| proxy::Proxy::open(server, dice.roll(1, u64::MAX - 1), &plan, &tally));
        let proxies = proxies.collect::<Result<Vec<_>, _>>()?;
        let tasks = tokens.iter().enumerate().map(|(seat, token)| task(seat, token));
        let players = tasks.zip(&proxies).enumerate().map(|(seat, (task, proxy))| {
            if seat < plan.native {
                player::native(task, proxy.address, &data)
            } else {
                player::wasm(task, proxy.address)
            }
        });
        let players = players.collect::<Result<Vec<_>, _>>()?;
        let goal = plan.ticks - ticks;
        while ledger.latest() < goal && lobby.is_playing()? && start.elapsed() < patience {
            std::thread::sleep(Duration::from_millis(50));
            if !ledger.faults.lock().unwrap_or_else(PoisonError::into_inner).is_empty() {
                break;
            }
        }
        if ledger.latest() < goal && lobby.is_playing()? {
            ledger.fault(format!("laga berhenti di tick {} dari {goal}", ledger.latest()));
        }
        // Semua sambungan dipulihkan, lalu semua pemain harus sampai di tick yang sama.
        proxies.iter().for_each(proxy::Proxy::heal);
        let everyone = plan.native + plan.wasm;
        // Yang sedang putus saat laganya selesai tidak sempat melihat akhirnya.
        let wanted = if lobby.is_playing()? { everyone } else { everyone / 2 };
        let meeting = meet(&ledger, wanted);
        let records = players.into_iter().filter_map(player::Handle::finish).collect::<Vec<_>>();
        ticks += ledger.latest();
        match meeting {
            Some(tick) => println!("  laga {rounds}: {wanted} pemain atau lebih sama di tick {tick}"),
            None => ledger.fault("tidak semua pemain sampai di tick yang sama".into()),
        }
        if let Err(problem) = replay(&data, records.last()) {
            ledger.fault(problem);
        }
        faults = std::mem::take(&mut *ledger.faults.lock().unwrap_or_else(PoisonError::into_inner));
    }
    println!("  {} menit permainan dalam {} detik, {rounds} laga", ticks / 600, start.elapsed().as_secs());
    println!(
        "  {} kali putus, {} halaman dimuat ulang, {} salinan keadaan, {} kali bot pengganti masuk",
        tally.cuts.load(Relaxed),
        tally.reloads.load(Relaxed),
        tally.copies.load(Relaxed),
        tally.stand_ins.load(Relaxed)
    );
    if faults.is_empty() { Ok(()) } else { Err(faults.join("\n").into()) }
}

/// Menunggu satu tick terbaru yang dilaporkan sebanyak ini pemain, setelah semua sambungan pulih.
fn meet(ledger: &Ledger, wanted: usize) -> Option<u32> {
    let (start, from) = (Instant::now(), ledger.latest());
    while start.elapsed() < Duration::from_secs(60) {
        let seen = ledger.seen.lock().unwrap_or_else(PoisonError::into_inner);
        let met = seen.range(from..).rev().find(|(_, (_, voters))| voters.len() >= wanted).map(|(tick, _)| *tick);
        drop(seen);
        if met.is_some() {
            return met;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// Rekaman satu pemain harus menghasilkan keadaan akhir yang sama tanpa jaringan (`TEK-18`).
fn replay(data: &GameData, record: Option<&Record>) -> Result<(), String> {
    let record = record.ok_or("tidak ada pemain native yang selesai")?;
    let (mut playback, mut table) = Playback::open(data, record.clone());
    playback.seek(&mut table, record.ticks);
    let hash = table.world.state_hash();
    println!(
        "  rekaman {} tick, {} perintah, {} KB",
        record.ticks,
        record.acts.len(),
        record.write(BUILD).len() / 1024
    );
    if hash == record.hash {
        Ok(())
    } else {
        Err(format!("rekaman berakhir di {hash:016x}, bukan {:016x}", record.hash))
    }
}

fn start_server(data: &GameData, speed: u32) -> Result<SocketAddr, Failure> {
    let hall = kala_server::hall(data, speed);
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("runtime server");
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("port lokal");
            sender.send(listener.local_addr().expect("alamat lokal")).expect("penguji menunggu");
            kala_server::serve(listener, hall).await.expect("server berjalan terus");
        });
    });
    Ok(receiver.recv()?)
}
