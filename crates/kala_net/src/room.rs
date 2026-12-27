//! Satu ruang: orang-orangnya, pilihan laganya, dan laga yang sedang berjalan.

use crate::lobby::{Ask, Problem, RANDOM, RoomView, SeatView};
use crate::{Refusal, Relay, Rules, Token, clean_name};
use kala_data::{Code, GameData, Lineup, MatchSetup, SEATS};
use std::mem;

/// Yang boleh dipilih di lobi, dibaca dari data permainan yang sama dengan milik pemain.
#[derive(Debug, Clone)]
pub struct Catalog {
    nations: Vec<Code>,
    /// Pemain terbanyak di tiap ukuran peta.
    sizes: Vec<u8>,
    kinds: u8,
    levels: Vec<String>,
}

impl Catalog {
    #[must_use]
    pub fn of(data: &GameData) -> Self {
        Self {
            nations: data.roster.iter().map(|card| card.code).collect(),
            sizes: data.map_sizes.iter().map(|size| size.players).collect(),
            kinds: data.map_kinds.len() as u8,
            levels: data.bots.iter().filter(|level| !level.hidden).map(|level| level.id.clone()).collect(),
        }
    }

    fn most(&self) -> usize {
        self.sizes.iter().copied().max().map_or(SEATS, usize::from).min(SEATS)
    }

    /// Pilihan bangsa yang dikenal. Selain itu diundi.
    fn pick(&self, wanted: &str) -> Pick {
        match Code::new(wanted) {
            Some(code) if code.is_generic() || self.nations.contains(&code) => Pick::Nation(code),
            _ => Pick::Random,
        }
    }

    fn level(&self, wanted: &str) -> Option<String> {
        self.levels.iter().find(|level| *level == wanted).cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    Random,
    Nation(Code),
}

#[derive(Debug, Clone)]
enum Who {
    Person {
        token: Token,
        name: String,
        ready: bool,
        /// Halamannya tertutup sejak saat ini.
        gone: Option<u64>,
    },
    Bot {
        level: String,
    },
}

#[derive(Debug, Clone)]
struct Sitter {
    who: Who,
    nation: Pick,
    team: u8,
}

impl Sitter {
    const fn token(&self) -> Option<Token> {
        if let Who::Person { token, .. } = self.who { Some(token) } else { None }
    }

    const fn is_online(&self) -> bool {
        matches!(self.who, Who::Person { gone: None, .. })
    }
}

#[derive(Debug, Clone)]
pub struct Room {
    code: String,
    build: u64,
    rules: Rules,
    catalog: Catalog,
    /// Selama laga berjalan, nomor kursi sama dengan nomor pemain.
    seats: Vec<Sitter>,
    host: Token,
    size: u8,
    kind: u8,
    ages: [u8; 2],
    crisis: bool,
    round: u32,
    /// Laga yang sedang berjalan.
    pub relay: Option<Relay>,
    changed: bool,
    expelled: Vec<Token>,
    /// Tidak ada yang tersambung sejak saat ini.
    empty_since: Option<u64>,
    now: u64,
}

impl Room {
    #[must_use]
    pub fn new(code: String, build: u64, rules: Rules, catalog: Catalog, now: u64) -> Self {
        Self {
            code,
            build,
            rules,
            catalog,
            seats: Vec::new(),
            host: 0,
            size: 0,
            kind: 0,
            ages: [1, GameData::AGES],
            crisis: true,
            round: 0,
            relay: None,
            changed: false,
            expelled: Vec::new(),
            empty_since: Some(now),
            now,
        }
    }

    #[must_use]
    pub const fn build(&self) -> u64 {
        self.build
    }

    #[must_use]
    pub fn token_at(&self, seat: u8) -> Option<Token> {
        self.seats.get(usize::from(seat)).and_then(Sitter::token)
    }

    /// Kursi pemegang kunci ini.
    #[must_use]
    pub fn seat_of(&self, token: Token) -> Option<u8> {
        self.seats.iter().position(|sitter| sitter.token() == Some(token)).map(|seat| seat as u8)
    }

    /// Tidak ada lagi yang akan kembali ke sini. Ruang yang baru dibuat diberi waktu untuk diisi, dan ruang yang
    /// semua halamannya tertutup ditunggu lama: ponsel memutusnya begitu orang membuka aplikasi lain.
    #[must_use]
    pub fn is_dead(&self, now: u64) -> bool {
        let has_people = self.seats.iter().any(|sitter| sitter.token().is_some());
        let patience = if has_people { u64::from(self.rules.empty_minutes) * 60_000 } else { 1000 };
        match &self.relay {
            Some(relay) => relay.is_abandoned(),
            None => self.empty_since.is_some_and(|since| since + patience <= now),
        }
    }

    /// Mencatat sejak kapan tidak ada yang tersambung. Yang baru datang ke ruang kosong memulai lagi waktu tunggu
    /// kursi yang lain, supaya pembuat ruangnya tidak langsung kehilangan tempat.
    fn note_presence(&mut self) {
        if !self.seats.iter().any(Sitter::is_online) {
            self.empty_since = self.empty_since.or(Some(self.now));
        } else if self.empty_since.take().is_some() {
            self.restart_grace();
        }
    }

    fn restart_grace(&mut self) {
        for sitter in &mut self.seats {
            if let Who::Person { gone: Some(since), .. } = &mut sitter.who {
                *since = self.now;
            }
        }
    }

    /// Orang baru masuk. Yang pertama menjadi pembuat ruang.
    pub fn join(&mut self, token: Token, name: &str, nation: &str, now: u64) -> Result<(), Refusal> {
        self.now = now;
        if self.relay.is_some() {
            return Err(Refusal::Playing);
        }
        if self.seats.len() >= self.catalog.most() {
            return Err(Refusal::Full);
        }
        if self.seats.is_empty() {
            self.host = token;
        }
        let name = clean_name(&self.rules, name).unwrap_or_default();
        let who = Who::Person { token, name, ready: false, gone: None };
        self.seats.push(Sitter { who, nation: self.catalog.pick(nation), team: 0 });
        self.note_presence();
        self.fit_map();
        self.changed = true;
        Ok(())
    }

    /// Kembali ke kursi yang sama setelah halamannya dimuat ulang.
    pub fn rejoin(&mut self, token: Token, now: u64) -> bool {
        self.now = now;
        let Some(seat) = self.seat_of(token) else { return false };
        if let Who::Person { gone, .. } = &mut self.seats[usize::from(seat)].who {
            *gone = None;
        }
        self.note_presence();
        self.changed = true;
        true
    }

    /// Halamannya tertutup. Kursinya disimpan sebentar.
    pub fn part(&mut self, token: Token, at: u64) {
        self.now = at;
        let Some(seat) = self.seat_of(token) else { return };
        if let Who::Person { gone, ready, .. } = &mut self.seats[usize::from(seat)].who {
            (*gone, *ready) = (Some(at), false);
        }
        self.note_presence();
        self.changed = true;
    }

    /// `seed` acak dari server, dipakai kalau laganya dimulai.
    pub fn ask(&mut self, from: Token, ask: Ask, seed: u64, now: u64) {
        self.now = now;
        let Some(own) = self.seat_of(from) else { return };
        // Selama laga berjalan, kursinya tidak boleh bergeser.
        if self.relay.is_some() && !matches!(ask, Ask::Leave) {
            return;
        }
        let leads = from == self.host;
        // Bot diatur pembuat ruang, orang mengatur dirinya sendiri.
        let rules_over = |room: &Self, seat: u8| {
            let sitter = room.seats.get(usize::from(seat));
            seat == own || (leads && sitter.is_some_and(|sitter| sitter.token().is_none()))
        };
        self.changed = true;
        match ask {
            Ask::Create { .. } | Ask::Join { .. } | Ask::Pulse => self.changed = false,
            Ask::Name { name: wanted } => {
                let wanted = clean_name(&self.rules, &wanted).unwrap_or_default();
                if let Who::Person { name, .. } = &mut self.seats[usize::from(own)].who {
                    *name = wanted;
                }
            }
            Ask::Nation { seat, nation } if rules_over(self, seat) => {
                self.seats[usize::from(seat)].nation = self.catalog.pick(&nation);
            }
            Ask::Team { seat, team } if rules_over(self, seat) && team <= self.rules.teams => {
                self.seats[usize::from(seat)].team = team;
            }
            Ask::Ready { ready: wanted } => {
                if let Who::Person { ready, .. } = &mut self.seats[usize::from(own)].who {
                    *ready = wanted;
                }
            }
            Ask::AddBot { level } if leads && self.seats.len() < self.catalog.most() => {
                if let Some(level) = self.catalog.level(&level) {
                    self.seats.push(Sitter { who: Who::Bot { level }, nation: Pick::Random, team: 0 });
                    self.fit_map();
                }
            }
            Ask::Level { seat, level: wanted } if leads => {
                let bot = self.seats.get_mut(usize::from(seat)).map(|sitter| &mut sitter.who);
                if let (Some(Who::Bot { level }), Some(wanted)) = (bot, self.catalog.level(&wanted)) {
                    *level = wanted;
                }
            }
            Ask::Remove { seat } if leads && seat != own && usize::from(seat) < self.seats.len() => {
                self.expelled.extend(self.seats.remove(usize::from(seat)).token());
            }
            Ask::Map { size, kind }
                if leads && usize::from(size) < self.catalog.sizes.len() && kind < self.catalog.kinds =>
            {
                (self.size, self.kind) = (size, kind);
                self.fit_map();
            }
            Ask::Ages { from, to } if leads && 1 <= from && from <= to && to <= GameData::AGES => {
                self.ages = [from, to]
            }
            Ask::Crisis { on } if leads => self.crisis = on,
            Ask::Start if leads && self.problem().is_none() => self.start(seed),
            Ask::Leave => self.leave(own),
            _ => {}
        }
    }

    pub fn poll(&mut self, now: u64) {
        self.now = now;
        if let Some(relay) = &mut self.relay {
            relay.poll(now);
            if relay.is_finished() || (relay.is_abandoned() && self.seats.iter().any(Sitter::is_online)) {
                self.end();
            }
            return;
        }
        if self.empty_since.is_some() {
            // Tidak ada yang dirugikan kursi kosong.
            return;
        }
        let grace = u64::from(self.rules.lobby_grace_seconds) * 1000;
        let expired =
            |sitter: &Sitter| matches!(sitter.who, Who::Person { gone: Some(since), .. } if since + grace <= now);
        while let Some(seat) = self.seats.iter().position(expired) {
            self.leave(seat as u8);
        }
    }

    /// Isi ruang untuk tiap orang yang tersambung, kalau ada yang berubah.
    pub fn take_views(&mut self) -> Vec<(Token, RoomView)> {
        if !mem::take(&mut self.changed) {
            return Vec::new();
        }
        let views = (0..).zip(&self.seats).filter(|(_, sitter)| sitter.is_online());
        views.filter_map(|(seat, sitter)| sitter.token().map(|token| (token, self.view(seat, token)))).collect()
    }

    /// Yang baru dikeluarkan pembuat ruang.
    pub fn take_expelled(&mut self) -> Vec<Token> {
        mem::take(&mut self.expelled)
    }

    fn view(&self, seat: u8, token: Token) -> RoomView {
        let seats = self.seats.iter().map(|sitter| {
            let (name, level, ready) = match &sitter.who {
                Who::Person { name, ready, .. } => (name.clone(), String::new(), *ready),
                Who::Bot { level } => (String::new(), level.clone(), true),
            };
            let nation = match sitter.nation {
                Pick::Random => RANDOM.into(),
                Pick::Nation(code) => code.as_str().into(),
            };
            SeatView { name, level, nation, team: sitter.team, ready, online: sitter.is_online() }
        });
        RoomView {
            code: self.code.clone(),
            token: format!("{token:032x}"),
            seat,
            host: self.seat_of(self.host).unwrap_or(0),
            seats: seats.collect(),
            most: self.catalog.most() as u8,
            teams: self.rules.teams,
            size: self.size,
            kind: self.kind,
            ages: self.ages,
            crisis: self.crisis,
            problem: self.problem(),
            playing: self.relay.is_some(),
            round: self.round,
        }
    }

    /// Peta harus cukup untuk semua pemain.
    fn fit_map(&mut self) {
        let needed = self.seats.len();
        let fits = |players: &u8| usize::from(*players) >= needed;
        if !self.catalog.sizes.get(usize::from(self.size)).is_some_and(fits) {
            self.size = self.catalog.sizes.iter().position(fits).unwrap_or(self.catalog.sizes.len() - 1) as u8;
        }
    }

    fn problem(&self) -> Option<Problem> {
        let first = self.seats.first()?.team;
        if self.seats.len() < 2 {
            Some(Problem::Alone)
        } else if first != 0 && self.seats.iter().all(|sitter| sitter.team == first) {
            Some(Problem::OneSide)
        } else {
            let waits = |sitter: &Sitter| match &sitter.who {
                Who::Person { token, ready, gone, .. } => gone.is_some() || !(*ready || *token == self.host),
                Who::Bot { .. } => false,
            };
            self.seats.iter().any(waits).then_some(Problem::NotReady)
        }
    }

    fn start(&mut self, seed: u64) {
        // Rekan satu tim duduk bersebelahan, supaya kotanya berdekatan (`PETA-5`). Yang sendirian di belakang.
        self.seats.sort_by_key(|sitter| if sitter.team == 0 { u8::MAX } else { sitter.team });
        let mut teams = [0; SEATS];
        for (team, sitter) in teams.iter_mut().zip(&self.seats) {
            *team = sitter.team;
        }
        let level = |sitter: &Sitter| if let Who::Bot { level } = &sitter.who { level.clone() } else { String::new() };
        let name =
            |sitter: &Sitter| if let Who::Person { name, .. } = &sitter.who { name.clone() } else { String::new() };
        let setup = MatchSetup {
            seed,
            size: self.size,
            kind: self.kind,
            players: self.seats.len() as u8,
            ages: self.ages,
            nations: Lineup::new(&self.draw_lots(seed)),
            crisis: self.crisis,
            teams,
            levels: self.seats.iter().map(level).collect(),
            stand_in: self.rules.stand_in.clone(),
        };
        let names = self.seats.iter().map(name).collect();
        let host = self.seat_of(self.host).unwrap_or(0);
        self.relay = Some(Relay::new(self.rules.clone(), self.build, setup, names, host, self.now));
        self.round += 1;
    }

    /// Bangsa tiap kursi. Yang diundi tidak kembar selama masih ada pilihan lain.
    fn draw_lots(&self, seed: u64) -> Vec<Code> {
        let chosen = |sitter: &Sitter| if let Pick::Nation(code) = sitter.nation { Some(code) } else { None };
        let mut taken = self.seats.iter().filter_map(chosen).collect::<Vec<_>>();
        let mut dice = seed;
        let mut draw = || {
            let mut free =
                self.catalog.nations.iter().filter(|code| !taken.contains(code)).copied().collect::<Vec<_>>();
            if free.is_empty() {
                free.clone_from(&self.catalog.nations);
            }
            // SplitMix64: cukup acak untuk undian, dan bisa diulang dari seed yang sama.
            dice = dice.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mixed = (dice ^ (dice >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let at = (mixed ^ (mixed >> 31)) % free.len().max(1) as u64;
            let code = free.get(at as usize).copied().unwrap_or(Code::GENERIC);
            taken.push(code);
            code
        };
        self.seats.iter().map(|sitter| chosen(sitter).unwrap_or_else(&mut draw)).collect()
    }

    /// Laganya selesai: semua kembali ke ruang tunggu dan bisa main lagi.
    fn end(&mut self) {
        self.relay = None;
        for sitter in &mut self.seats {
            if let Who::Person { ready, .. } = &mut sitter.who {
                *ready = false;
            }
        }
        // Yang sudah pergi diberi waktu lagi untuk kembali.
        self.restart_grace();
        self.empty_since = None;
        self.note_presence();
        self.changed = true;
    }

    fn leave(&mut self, seat: u8) {
        self.changed = true;
        let Some(token) = self.seats[usize::from(seat)].token() else { return };
        if let Some(relay) = &mut self.relay {
            // Kursinya tetap ada sampai laganya selesai, dijaga bot.
            relay.hear(seat, crate::Up::Leave, self.now);
            self.part(token, self.now);
        } else {
            self.seats.remove(usize::from(seat));
        }
        if token == self.host {
            let next = self
                .seats
                .iter()
                .find(|sitter| sitter.is_online())
                .or_else(|| self.seats.iter().find(|sitter| sitter.token().is_some()));
            self.host = next.and_then(Sitter::token).unwrap_or(self.host);
        }
        self.note_presence();
    }
}
