//! Laga yang sama, dilihat dari satu pemain.
//!
//! `Link` menyimpan giliran yang sudah datang, menentukan kapan masing-masing dijalankan, dan melaporkan
//! hasilnya. Worker dan pemain uji memakai kode yang sama.

use crate::{COPY_PART, Cue, Cues, Down, HASH_EVERY, PROTOCOL, Refusal, Signal, Status, TICK, Token, Up};
use kala_data::{Command, Deed, MatchSetup};
use std::collections::VecDeque;
use std::mem;

/// Lebih dari ini berarti sedang menyusul: giliran dijalankan secepat mungkin.
const FAR_BEHIND: usize = 20;
/// Kemajuan dilaporkan tiap sekian tick.
const REPORT_EVERY: u32 = 5;

/// Permainan yang dijalankan [`Link`].
pub trait Board {
    /// Memulai laga dari awal.
    fn restart(&mut self);
    /// Memuat salinan keadaan. Salah kalau salinannya rusak.
    fn restore(&mut self, copy: &[u8]) -> bool;
    fn give(&mut self, player: u8, deed: Deed);
    fn step(&mut self);
    fn hash(&self) -> u64;
    fn copy(&self) -> Vec<u8>;
    fn standing(&self) -> Standing;
}

/// Nasib pemain di perangkat ini.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Standing {
    Playing,
    /// Kotanya sudah jatuh, tetapi laganya masih berjalan.
    Out,
    Over,
}

/// Kabar untuk layar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Welcome {
        player: u8,
        setup: MatchSetup,
        names: Vec<String>,
    },
    Status,
    /// Keadaan perangkat ini berbeda dari yang lain, atau sebaliknya (`NET-4`).
    Split {
        tick: u32,
        wrong: bool,
    },
    Signal {
        from: u8,
        team: bool,
        signal: Signal,
    },
    Refused(Refusal),
}

/// Keadaan awal yang menunggu dimuat ke [`Board`].
#[derive(Debug, Clone)]
enum Origin {
    Start,
    Copy {
        tick: u32,
        bytes: Vec<u8>,
    },
    /// Keadaan yang sudah ada sebelum sambungannya putus.
    Kept,
}

#[derive(Debug, Clone)]
struct Outgoing {
    to: u8,
    tick: u32,
    hash: u64,
    bytes: Vec<u8>,
    part: u16,
}

#[derive(Debug, Clone)]
pub struct Link {
    build: u64,
    token: Token,
    /// Tick terakhir yang sudah dijalankan. Kosong kalau keadaannya belum ada.
    done: Option<u32>,
    turns: VecDeque<Cues>,
    /// Giliran sedang mengalir, dan keadaannya cocok dengannya.
    flowing: bool,
    origin: Option<Origin>,
    copied: Vec<u8>,
    copied_parts: u16,
    copied_at: Option<u32>,
    wanted: Vec<u8>,
    giving: VecDeque<Outgoing>,
    out: VecDeque<Vec<u8>>,
    status: Status,
    /// Waktu giliran berikutnya.
    next: u64,
    standing: Standing,
    broken: bool,
}

impl Link {
    #[must_use]
    pub fn new(build: u64, token: Token) -> Self {
        Self {
            build,
            token,
            done: None,
            turns: VecDeque::new(),
            flowing: false,
            origin: None,
            copied: Vec::new(),
            copied_parts: 0,
            copied_at: None,
            wanted: Vec::new(),
            giving: VecDeque::new(),
            out: VecDeque::new(),
            status: Status::default(),
            next: 0,
            standing: Standing::Playing,
            broken: false,
        }
    }

    /// Sambungan baru terbuka, untuk pertama kali atau setelah putus.
    pub fn open(&mut self) {
        self.reset();
        self.out.clear();
        self.giving.clear();
        self.wanted.clear();
        (self.standing, self.broken) = (Standing::Playing, false);
        self.send(&Up::Hello { protocol: PROTOCOL, build: self.build, token: self.token, have: self.done });
    }

    /// Keadaan di perangkat ini tidak bisa dipakai lagi. Berlaku saat sambungan berikutnya dibuka.
    pub const fn forget(&mut self) {
        self.done = None;
    }

    fn reset(&mut self) {
        self.turns.clear();
        self.copied.clear();
        (self.flowing, self.origin, self.copied_at, self.copied_parts) = (false, None, None, 0);
    }

    /// Pesannya tidak nyambung lagi. Sambungannya harus dibuka ulang.
    #[must_use]
    pub const fn is_broken(&self) -> bool {
        self.broken
    }

    /// Keadaannya sudah siap dan giliran mengalir.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.flowing
    }

    fn give_up(&mut self) -> Option<Event> {
        self.broken = true;
        None
    }

    #[must_use]
    pub const fn status(&self) -> &Status {
        &self.status
    }

    /// Giliran yang sudah datang tetapi belum dijalankan.
    #[must_use]
    pub fn behind(&self) -> u32 {
        self.turns.len() as u32
    }

    #[must_use]
    pub const fn done(&self) -> Option<u32> {
        self.done
    }

    pub fn order(&mut self, command: &Command) {
        self.send(&Up::Order(command.encode()));
    }

    pub fn send(&mut self, message: &Up) {
        self.out.push_back(message.encode());
    }

    /// Pesan berikutnya untuk dikirim. Selama antrean browser masih `crowded`, salinan keadaan menunggu supaya
    /// klik pemain ini tidak tertahan di belakangnya.
    pub fn outgoing(&mut self, crowded: bool) -> Option<Vec<u8>> {
        if let Some(message) = self.out.pop_front() {
            return Some(message);
        }
        let copy = self.giving.front_mut().filter(|_| !crowded)?;
        let start = usize::from(copy.part) * COPY_PART;
        let end = (start + COPY_PART).min(copy.bytes.len());
        let last = end == copy.bytes.len();
        let Outgoing { to, tick, hash, part, .. } = *copy;
        let message = Up::Copy { to, part, last, tick, hash, bytes: copy.bytes[start..end].to_vec() };
        copy.part += 1;
        if last {
            self.giving.pop_front();
        }
        Some(message.encode())
    }

    /// Menerima satu pesan dari server.
    pub fn receive(&mut self, bytes: &[u8]) -> Option<Event> {
        match Down::decode(bytes) {
            None => self.give_up(),
            Some(Down::Welcome { player, setup, names }) => Some(Event::Welcome { player, setup, names }),
            Some(Down::Turns { from, upto, cues }) => self.begin(from, upto, cues),
            Some(Down::Turn { tick, cues }) => {
                let expected = self.start_tick().map(|start| start + self.turns.len() as u32 + 1);
                if expected != Some(tick) {
                    return self.give_up();
                }
                self.turns.push_back(cues);
                None
            }
            Some(Down::WantCopy { to }) => {
                self.wanted.push(to);
                None
            }
            Some(Down::Copy { part, last, tick, bytes }) => {
                if part == 0 {
                    self.reset();
                }
                if part != self.copied_parts {
                    return self.give_up();
                }
                self.copied_parts += 1;
                self.copied.extend(bytes);
                self.copied_at = last.then_some(tick);
                None
            }
            Some(Down::Status(status)) => {
                self.status = status;
                Some(Event::Status)
            }
            Some(Down::Split { tick, wrong }) => {
                if wrong {
                    // Keadaannya tidak boleh dipakai lagi, juga kalau sambungannya putus sebelum diperbaiki.
                    self.reset();
                    self.forget();
                }
                Some(Event::Split { tick, wrong })
            }
            Some(Down::Signal { from, team, signal }) => Some(Event::Signal { from, team, signal }),
            Some(Down::Refused(refusal)) => Some(Event::Refused(refusal)),
            Some(Down::Ping { stamp }) => {
                self.send(&Up::Pong { stamp });
                None
            }
        }
    }

    /// Tick tepat sebelum giliran pertama di persediaan.
    fn start_tick(&self) -> Option<u32> {
        match &self.origin {
            Some(Origin::Start) => Some(0),
            Some(Origin::Copy { tick, .. }) => Some(*tick),
            Some(Origin::Kept) => self.done,
            None => self.done.filter(|_| self.flowing),
        }
    }

    fn begin(&mut self, from: u32, upto: u32, cues: Vec<(u32, u8, Cue)>) -> Option<Event> {
        let origin = match (from, self.copied_at) {
            (0, _) => Origin::Start,
            (_, Some(tick)) if tick + 1 == from => Origin::Copy { tick, bytes: mem::take(&mut self.copied) },
            _ if self.done.is_some_and(|done| done + 1 == from) => Origin::Kept,
            _ => return self.give_up(),
        };
        let first = from.max(1);
        let mut turns = VecDeque::new();
        turns.resize_with((upto + 1).saturating_sub(first) as usize, Cues::new);
        for (tick, player, cue) in cues {
            let Some(turn) = tick.checked_sub(first).and_then(|at| turns.get_mut(at as usize)) else {
                return self.give_up();
            };
            turn.push((player, cue));
        }
        self.reset();
        (self.turns, self.origin) = (turns, Some(origin));
        None
    }

    /// Milidetik sampai giliran berikutnya perlu dijalankan.
    #[must_use]
    pub fn wait(&self, now: u64) -> u64 {
        if self.origin.is_some() || self.turns.len() > FAR_BEHIND { 0 } else { self.next.saturating_sub(now) }
    }

    /// Menjalankan paling banyak satu giliran. Benar kalau keadaannya berubah.
    pub fn advance(&mut self, now: u64, board: &mut impl Board) -> bool {
        if let Some(origin) = self.origin.take() {
            let tick = match origin {
                Origin::Start => {
                    board.restart();
                    0
                }
                Origin::Copy { tick, bytes } => {
                    if !board.restore(&bytes) {
                        // Sambungan berikutnya meminta keadaan dari awal lagi.
                        (self.done, self.broken) = (None, true);
                        return false;
                    }
                    tick
                }
                Origin::Kept => self.done.unwrap_or(0),
            };
            (self.done, self.flowing, self.next) = (Some(tick), true, now);
            self.send(&Up::Loaded { tick, hash: board.hash() });
            return true;
        }
        let Some(done) = self.done.filter(|_| self.flowing) else { return false };
        for to in mem::take(&mut self.wanted) {
            self.giving.push_back(Outgoing { to, tick: done, hash: board.hash(), bytes: board.copy(), part: 0 });
        }
        if !self.is_due(now) {
            return false;
        }
        let Some(cues) = self.turns.pop_front() else { return false };
        for (player, cue) in cues {
            if let Some(deed) = cue.deed() {
                board.give(player, deed);
            }
        }
        board.step();
        self.done = Some(done + 1);
        self.report(done + 1, board);
        true
    }

    /// Menjaga persediaan sebanyak jeda dari server (`NET-1`), supaya jaringan yang tersendat tidak terlihat.
    fn is_due(&mut self, now: u64) -> bool {
        let (stock, wanted) = (self.turns.len(), usize::from(self.status.delay.max(1)));
        if stock > FAR_BEHIND {
            self.next = now;
            return true;
        }
        if now < self.next {
            return false;
        }
        let pace = match stock.cmp(&wanted) {
            // Persediaannya diisi dengan sedikit melambat, dan dikurangi dengan sedikit mempercepat.
            std::cmp::Ordering::Less => TICK + TICK / 5,
            _ if stock <= wanted + 1 => TICK,
            _ => TICK * wanted as u64 / stock as u64,
        };
        self.next = if self.next + 5 * TICK < now { now + pace } else { self.next + pace };
        true
    }

    fn report(&mut self, tick: u32, board: &impl Board) {
        if tick.is_multiple_of(REPORT_EVERY) || self.turns.is_empty() {
            let hash = tick.is_multiple_of(HASH_EVERY).then(|| board.hash());
            self.send(&Up::Progress { tick, hash });
        }
        let standing = board.standing();
        if standing > self.standing {
            self.standing = standing;
            self.send(if standing == Standing::Over { &Up::Over } else { &Up::Out });
        }
    }
}
