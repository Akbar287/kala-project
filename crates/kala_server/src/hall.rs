//! Semua ruang yang sedang ada, dan sambungan ke tiap orang di dalamnya.

use crate::gate::{self, Gate};
use axum::extract::ws::Message;
use axum::http::HeaderMap;
use kala_net::{Ask, Catalog, Down, Refusal, Room, Rules, Tell, Token, Up};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Sender;

/// Pesan yang boleh mengantre untuk satu orang. Yang lebih lambat dari ini diputus, lalu menyambung ulang.
pub const QUEUE: usize = 1024;
const MOST_ROOMS: usize = 500;
/// Ruang diperiksa sesering ini. Lima kali tiap tick, supaya giliran tidak terlambat terasa.
const HEARTBEAT: Duration = Duration::from_millis(20);
/// Huruf dan angka yang tidak mudah tertukar saat dibaca atau diketik.
const LETTERS: &[u8; 31] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const CODE: usize = 10;

/// Sambungan ke satu orang. Nomornya membedakan sambungan lama dan penggantinya.
#[derive(Debug)]
struct Line {
    id: u64,
    out: Sender<Message>,
}

#[derive(Debug)]
struct Den {
    room: Room,
    lobby: HashMap<Token, Line>,
    seated: HashMap<Token, Line>,
    /// Sedang dihapus, jadi tidak boleh dimasuki lagi.
    closed: bool,
}

type Shared = Arc<Mutex<Den>>;

/// Orang yang sedang di dalam satu ruang, lewat sambungan lobi atau sambungan laga.
#[derive(Debug)]
pub struct Entered {
    den: Shared,
    token: Token,
    line: u64,
}

/// Sambungan yang dihitung selama masih terbuka.
#[derive(Debug)]
pub struct Pass {
    hall: Arc<Hall>,
    pub address: IpAddr,
}

impl Pass {
    pub fn may_enter(&self, hall: &Hall) -> bool {
        lock(&hall.gate).may_enter(self.address, hall.now())
    }
}

impl Drop for Pass {
    fn drop(&mut self) {
        lock(&self.hall.gate).close(self.address);
    }
}

#[derive(Debug)]
pub struct Hall {
    rules: Rules,
    catalog: Catalog,
    started: Instant,
    /// Jamnya sekian kali lebih cepat, untuk pengujian.
    speed: u32,
    next_line: AtomicU64,
    gate: Mutex<Gate>,
    dens: Mutex<HashMap<String, Shared>>,
    /// Ruang pemegang tiap kunci.
    keys: Mutex<HashMap<Token, Shared>>,
}

/// Satu ruang yang panic tidak boleh ikut menjatuhkan ruang lain.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn text(tell: &Tell) -> Message {
    Message::text(serde_json::to_string(tell).expect("pesan lobi selalu bisa menjadi JSON"))
}

/// Tanpa sumber acak dari sistem, kunci kursi bisa ditebak. Lebih baik berhenti.
fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("sistem harus menyediakan bilangan acak");
    bytes
}

fn room_code() -> String {
    // Sisa pembagian dari 128 bit hampir rata untuk 31 huruf.
    let mut value = u128::from_le_bytes(random());
    let mut letter = || {
        let at = (value % LETTERS.len() as u128) as usize;
        value /= LETTERS.len() as u128;
        char::from(LETTERS[at])
    };
    (0..CODE).map(|_| letter()).collect()
}

impl Hall {
    #[must_use]
    pub fn new(rules: Rules, catalog: Catalog, speed: u32) -> Self {
        Self {
            rules,
            catalog,
            started: Instant::now(),
            speed: speed.max(1),
            next_line: AtomicU64::new(0),
            gate: Mutex::default(),
            dens: Mutex::default(),
            keys: Mutex::default(),
        }
    }

    /// Milidetik sejak server menyala.
    #[must_use]
    pub fn now(&self) -> u64 {
        (self.started.elapsed() * self.speed).as_millis() as u64
    }

    /// Banyaknya ruang, laga yang sedang berjalan, dan sambungan.
    #[must_use]
    pub fn count(&self) -> [usize; 3] {
        let dens = lock(&self.dens).values().cloned().collect::<Vec<_>>();
        let playing = dens.iter().filter(|den| lock(den).room.relay.is_some()).count();
        [dens.len(), playing, lock(&self.gate).lines as usize]
    }

    /// Menghitung sambungan baru, atau menolaknya.
    pub fn admit(self: &Arc<Self>, address: IpAddr, headers: &HeaderMap) -> Option<Pass> {
        let welcome = gate::is_same_site(headers) && lock(&self.gate).open(address, self.now());
        welcome.then(|| Pass { hall: Arc::clone(self), address })
    }

    fn line(&self, out: Sender<Message>) -> Line {
        Line { id: self.next_line.fetch_add(1, Ordering::Relaxed), out }
    }

    /// Membuat ruang, memasukinya, atau kembali ke kursi lama.
    pub fn enter(self: &Arc<Self>, ask: Ask, out: Sender<Message>, address: IpAddr) -> Result<Entered, Refusal> {
        let line = self.line(out);
        let read = |build: &str| u64::from_str_radix(build, 16).map_err(|_| Refusal::Strange);
        let (den, build, name, nation, known) = match ask {
            Ask::Create { build, name, nation } => {
                let build = read(&build)?;
                (self.open_den(build, address)?, build, name, nation, None)
            }
            Ask::Join { build, room, name, nation, token } => {
                let den = lock(&self.dens).get(&room.trim().to_uppercase()).cloned().ok_or(Refusal::NoRoom)?;
                (den, read(&build)?, name, nation, token.and_then(|token| u128::from_str_radix(&token, 16).ok()))
            }
            _ => return Err(Refusal::Strange),
        };
        let mut state = lock(&den);
        if state.closed {
            return Err(Refusal::NoRoom);
        }
        if state.room.build() != build {
            return Err(Refusal::OtherVersion);
        }
        let token = match known.filter(|token| state.room.rejoin(*token, self.now())) {
            Some(token) => token,
            None => {
                let token = u128::from_le_bytes(random());
                state.room.join(token, &name, &nation, self.now())?;
                token
            }
        };
        // Selagi ruangnya masih dipegang, supaya kuncinya ikut terhapus bersama ruangnya.
        lock(&self.keys).insert(token, Arc::clone(&den));
        let id = line.id;
        if let Some(old) = state.lobby.insert(token, line) {
            let _ = old.out.try_send(text(&Tell::Refused { why: Refusal::Elsewhere }));
        }
        state.flush(self.now());
        drop(state);
        Ok(Entered { den, token, line: id })
    }

    fn open_den(self: &Arc<Self>, build: u64, owner: IpAddr) -> Result<Shared, Refusal> {
        let mut dens = lock(&self.dens);
        if dens.len() >= MOST_ROOMS || !lock(&self.gate).open_room(owner) {
            return Err(Refusal::Busy);
        }
        let mut code = room_code();
        while dens.contains_key(&code) {
            code = room_code();
        }
        let room = Room::new(code.clone(), build, self.rules.clone(), self.catalog.clone(), self.now());
        let den = Arc::new(Mutex::new(Den { room, lobby: HashMap::new(), seated: HashMap::new(), closed: false }));
        dens.insert(code.clone(), Arc::clone(&den));
        drop(dens);
        tokio::spawn(Arc::clone(self).tend(code, Arc::clone(&den), owner));
        Ok(den)
    }

    /// Menjalankan jam satu ruang sampai ditinggalkan.
    async fn tend(self: Arc<Self>, code: String, den: Shared, owner: IpAddr) {
        let _keeper = Keeper { hall: Arc::clone(&self), code, den: Arc::clone(&den), owner };
        let mut beat = tokio::time::interval(HEARTBEAT / self.speed);
        beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            beat.tick().await;
            let now = self.now();
            let mut state = lock(&den);
            state.room.poll(now);
            state.flush(now);
            // Ruang yang baru dibuat belum berisi siapa pun, jadi ditunggu sebentar.
            if state.room.is_dead(now) {
                state.closed = true;
                break;
            }
        }
    }

    /// Permintaan dari lobi. Salah kalau sambungannya harus ditutup.
    pub fn ask(&self, who: &Entered, ask: Ask) -> bool {
        let mut den = lock(&who.den);
        if ask == Ask::Pulse {
            return den.lobby.get(&who.token).is_some_and(|line| line.out.try_send(text(&Tell::Pulse)).is_ok());
        }
        let leaves = ask == Ask::Leave;
        den.room.ask(who.token, ask, u64::from_le_bytes(random()), self.now());
        den.flush(self.now());
        !leaves
    }

    /// Halaman lobinya tertutup.
    pub fn part(&self, who: &Entered) {
        let mut den = lock(&who.den);
        if den.lobby.get(&who.token).is_some_and(|line| line.id == who.line) {
            den.lobby.remove(&who.token);
            den.room.part(who.token, self.now());
            den.flush(self.now());
        }
    }

    /// Duduk di laga, untuk pertama kali atau setelah putus (`NET-5`).
    pub fn sit(&self, hello: &Up, out: Sender<Message>) -> Result<Entered, Refusal> {
        let Up::Hello { protocol, build, token, have } = *hello else { return Err(Refusal::Strange) };
        let den = lock(&self.keys).get(&token).cloned().ok_or(Refusal::NoRoom)?;
        let mut state = lock(&den);
        if state.closed {
            return Err(Refusal::NoRoom);
        }
        let seat = state.room.seat_of(token).ok_or(Refusal::NoRoom)?;
        let relay = state.room.relay.as_mut().ok_or(Refusal::NoRoom)?;
        relay.hello(seat, protocol, build, have, self.now())?;
        let line = self.line(out);
        let id = line.id;
        if let Some(old) = state.seated.insert(token, line) {
            let _ = old.out.try_send(Message::Binary(Down::Refused(Refusal::Elsewhere).encode().into()));
        }
        state.flush(self.now());
        drop(state);
        Ok(Entered { den, token, line: id })
    }

    /// Pesan selama laga. Salah kalau sambungan ini sudah diganti atau laganya selesai.
    pub fn hear(&self, who: &Entered, message: Up) -> bool {
        let mut den = lock(&who.den);
        let Some(seat) = den.seat(who) else { return false };
        let Some(relay) = &mut den.room.relay else { return false };
        relay.hear(seat, message, self.now());
        den.flush(self.now());
        true
    }

    /// Sambungan laganya putus.
    pub fn rise(&self, who: &Entered) {
        let mut den = lock(&who.den);
        let Some(seat) = den.seat(who) else { return };
        den.seated.remove(&who.token);
        if let Some(relay) = &mut den.room.relay {
            relay.lose(seat, self.now());
        }
        den.flush(self.now());
    }
}

/// Penjaga satu ruang. Begitu ia berhenti, karena ruangnya kosong atau karena panic, ruangnya dihapus dan
/// semua sambungannya ditutup.
struct Keeper {
    hall: Arc<Hall>,
    code: String,
    den: Shared,
    owner: IpAddr,
}

impl Drop for Keeper {
    fn drop(&mut self) {
        let mut den = lock(&self.den);
        den.closed = true;
        den.lobby.clear();
        den.seated.clear();
        drop(den);
        lock(&self.hall.dens).remove(&self.code);
        lock(&self.hall.keys).retain(|_, other| !Arc::ptr_eq(other, &self.den));
        lock(&self.hall.gate).close_room(self.owner);
    }
}

impl Den {
    /// Kursi pemegang sambungan ini, kalau belum diganti sambungan yang lebih baru.
    fn seat(&self, who: &Entered) -> Option<u8> {
        let current = self.seated.get(&who.token).is_some_and(|line| line.id == who.line);
        self.room.seat_of(who.token).filter(|_| current)
    }

    /// Mengantrekan semua pesan yang baru dibuat.
    fn flush(&mut self, now: u64) {
        for (token, room) in self.room.take_views() {
            if let Some(line) = self.lobby.get(&token) {
                let _ = line.out.try_send(text(&Tell::Room { room }));
            }
        }
        for token in self.room.take_expelled() {
            if let Some(line) = self.lobby.remove(&token) {
                let _ = line.out.try_send(text(&Tell::Refused { why: Refusal::Kicked }));
            }
        }
        let Some(relay) = &mut self.room.relay else {
            // Laganya selesai. Sambungannya ditutup setelah pesan terakhirnya terkirim.
            self.seated.clear();
            return;
        };
        let messages = relay.take_outbox();
        let mut dropped = relay.take_dropped();
        let mut lost = Vec::new();
        for (seat, message) in messages {
            let Some(token) = self.room.token_at(seat) else { continue };
            let Some(line) = self.seated.get(&token) else { continue };
            if line.out.try_send(Message::Binary(message.encode().into())).is_err() && !lost.contains(&seat) {
                lost.push(seat);
            }
        }
        for seat in &lost {
            if let Some(relay) = &mut self.room.relay {
                relay.lose(*seat, now);
            }
        }
        dropped.extend(lost);
        for seat in dropped {
            if let Some(token) = self.room.token_at(seat) {
                self.seated.remove(&token);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kala_data::GameData;
    use std::net::Ipv4Addr;

    const HOME: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

    fn hall() -> Arc<Hall> {
        let hall = crate::hall(&GameData::shipped(), 1);
        assert!(lock(&hall.gate).open(HOME, 0));
        hall
    }

    /// Tautannya bisa saja dibuka tepat saat ruangnya dihapus.
    #[tokio::test]
    async fn tek_21_nobody_enters_a_room_that_is_closing() {
        let hall = hall();
        let (line, _out) = tokio::sync::mpsc::channel(QUEUE);
        let ask = Ask::Create { build: "abc".into(), name: "Ana".into(), nation: String::new() };
        let ana = hall.enter(ask, line, HOME).expect("ruangnya masih kosong");
        let room = lock(&hall.dens).keys().next().cloned().expect("ruang Ana terdaftar");
        lock(&ana.den).closed = true;
        let (line, _out) = tokio::sync::mpsc::channel(QUEUE);
        let ask = Ask::Join { build: "abc".into(), room, name: "Bima".into(), nation: String::new(), token: None };
        assert_eq!(hall.enter(ask, line, HOME).map(|_| ()), Err(Refusal::NoRoom));
        assert_eq!(lock(&hall.keys).len(), 1);
    }

    #[tokio::test]
    async fn tek_21_a_broken_room_ends_alone() {
        let hall = hall();
        let meet = |name: &str| {
            let (line, out) = tokio::sync::mpsc::channel(QUEUE);
            let ask = Ask::Create { build: "abc".into(), name: name.into(), nation: String::new() };
            (hall.enter(ask, line, HOME).expect("ruangnya masih kosong"), out)
        };
        let ((ana, mut to_ana), (bima, mut to_bima)) = (meet("Ana"), meet("Bima"));
        assert_eq!(hall.count()[0], 2);
        let code = lock(&hall.dens).iter().find(|(_, den)| Arc::ptr_eq(den, &ana.den)).map(|(code, _)| code.clone());
        let keeper = Keeper {
            hall: Arc::clone(&hall),
            code: code.expect("ruang Ana terdaftar"),
            den: ana.den.clone(),
            owner: HOME,
        };
        let broken = tokio::spawn(async move {
            let _keeper = keeper;
            let _held = lock(&ana.den);
            panic!("kesalahan di ruang Ana");
        });
        assert!(broken.await.is_err());
        assert_eq!(hall.count()[0], 1);
        while to_ana.try_recv().is_ok() {}
        assert_eq!(to_ana.try_recv(), Err(tokio::sync::mpsc::error::TryRecvError::Disconnected));
        while to_bima.try_recv().is_ok() {}
        assert!(hall.ask(&bima, Ask::Pulse), "ruang Bima tetap berjalan");
        assert!(to_bima.try_recv().is_ok());
    }
}
