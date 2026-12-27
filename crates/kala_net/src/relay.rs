//! Laga yang sedang berjalan, dilihat dari server.
//!
//! Server memegang jam: tiap 100 milidetik ia mengirim satu giliran berisi perintah yang baru datang. Pemain
//! menjalankannya 2–6 tick kemudian, jadi giliran berikutnya selalu sudah ada di tangan (`NET-1`). Server
//! tidak menjalankan simulasi dan tidak membaca isi perintah (`NET-2`).

use crate::limit::{Bucket, Lag};
use crate::{
    COPY_PART, Cue, Cues, Down, HASH_EVERY, MAX_COPY, MAX_ORDER, MAX_ORDERS, PROTOCOL, Refusal, Rules, Signal, Status,
    TICK, Up,
};
use kala_data::MatchSetup;
use std::collections::BTreeMap;
use std::mem;

const PING_EVERY: u64 = 2000;
const DELAY_EVERY: u64 = 1000;
/// Server yang tersendat lebih lama dari ini tidak mengejar ketinggalannya.
const STALL: u64 = 1000;
/// Kabar antarpemain: sekian sekaligus, lalu sekian tiap sekian milidetik (`UI-8`).
const SIGNALS: (u32, u64) = (4, 8000);
/// Menyambung ulang, dengan takaran yang sama. Tiap kali, seluruh catatan laga bisa ikut terkirim.
const HELLOS: (u32, u64) = (8, 20_000);
/// Salinan yang terus datang pun dihentikan setelah sekian kali batas waktu satu potongnya.
const COPY_LIMIT: u64 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Tidak tersambung.
    Off,
    /// Menunggu salinan keadaan dari `giver`.
    Copying {
        giver: u8,
        since: u64,
        heard: u64,
        parts: u16,
        bytes: usize,
    },
    /// Sudah dikirimi giliran, dan sedang menyiapkan keadaannya.
    Loading,
    On,
}

#[derive(Debug, Clone)]
struct Seat {
    /// Kursi orang, bukan bot.
    person: bool,
    place: Place,
    /// Sudah menyusul yang lain.
    settled: bool,
    /// Tertinggal terlalu jauh, jadi yang lain menunggu.
    slow: bool,
    /// Keadaannya berbeda dan sedang disamakan (`NET-4`).
    split: bool,
    /// Kotanya dijaga bot.
    away: bool,
    /// Kotanya sudah jatuh.
    out: bool,
    over: bool,
    /// Tick terakhir yang sudah dijalankannya, dan tick saat keadaannya dimuat.
    acked: u32,
    since: u32,
    /// Hash yang harus dilaporkannya setelah memuat salinan.
    expect: Option<(u32, u64)>,
    /// Pemberi salinan yang sudah dicoba sejak keadaannya terakhir terbukti benar, satu bit tiap kursi.
    tried: u8,
    /// Lamanya ditunggu kali ini, dan sepanjang laga.
    waited: u64,
    spent: u64,
    splits: u8,
    pauses: u8,
    heard: u64,
    lag: Lag,
    orders: Bucket,
    signals: Bucket,
    hellos: Bucket,
    order_bytes: usize,
    told: Option<Status>,
}

impl Seat {
    fn new(rules: &Rules, person: bool, now: u64) -> Self {
        Self {
            person,
            place: Place::Off,
            settled: false,
            slow: false,
            split: false,
            away: false,
            out: false,
            over: false,
            acked: 0,
            since: 0,
            expect: None,
            tried: 0,
            waited: 0,
            spent: 0,
            splits: 0,
            pauses: rules.pauses,
            heard: now,
            lag: Lag::default(),
            orders: Bucket::new(rules.orders_per_second, 1000, now),
            signals: Bucket::new(SIGNALS.0, SIGNALS.1, now),
            hellos: Bucket::new(HELLOS.0, HELLOS.1, now),
            order_bytes: 0,
            told: None,
        }
    }

    /// Jam laga berhenti karena pemain ini. Yang sudah melihat akhirnya boleh menutup halamannya.
    const fn blocks(&self) -> bool {
        self.person && !self.away && !self.out && !self.over && (!self.settled || self.slow)
    }

    /// Menerima giliran begitu dikirim.
    const fn is_fed(&self) -> bool {
        matches!(self.place, Place::Loading | Place::On)
    }

    /// Suaranya untuk tidak menunggu lebih lama ikut dihitung. Yang ditunggu tidak ikut memutuskan.
    const fn has_say(&self) -> bool {
        self.settled && !self.slow
    }

    /// Ikut menentukan hash yang benar di tick ini.
    const fn votes_at(&self, tick: u32) -> bool {
        self.settled && self.since < tick
    }
}

#[derive(Debug, Clone)]
pub struct Relay {
    rules: Rules,
    build: u64,
    setup: MatchSetup,
    names: Vec<String>,
    /// Kursi pembuat ruang.
    host: u8,
    seats: Vec<Seat>,
    /// Giliran terakhir yang sudah dikirim.
    tick: u32,
    /// Isi giliran berikutnya, dan semua isi giliran sejak awal.
    queue: Cues,
    log: Vec<(u32, u8, Cue)>,
    /// Hash yang sudah disepakati, dan laporan yang belum lengkap.
    truth: BTreeMap<u32, u64>,
    ballots: BTreeMap<u32, Vec<(u8, u64)>>,
    paused: Option<u8>,
    skips: Vec<u8>,
    delay: u8,
    now: u64,
    polled: u64,
    next_turn: u64,
    next_ping: u64,
    next_delay: u64,
    empty_since: Option<u64>,
    finished: bool,
    outbox: Vec<(u8, Down)>,
    dropped: Vec<u8>,
}

impl Relay {
    #[must_use]
    pub fn new(rules: Rules, build: u64, setup: MatchSetup, names: Vec<String>, host: u8, now: u64) -> Self {
        let seats = (0..setup.players).map(|seat| Seat::new(&rules, setup.level(seat).is_empty(), now)).collect();
        Self {
            build,
            setup,
            names,
            host,
            seats,
            tick: 0,
            queue: Vec::new(),
            log: Vec::new(),
            truth: BTreeMap::new(),
            ballots: BTreeMap::new(),
            paused: None,
            skips: Vec::new(),
            delay: rules.delay.0,
            now,
            polled: now,
            next_turn: now,
            next_ping: now + PING_EVERY,
            next_delay: now + DELAY_EVERY,
            empty_since: Some(now),
            finished: false,
            outbox: Vec::new(),
            dropped: Vec::new(),
            rules,
        }
    }

    #[must_use]
    pub const fn tick(&self) -> u32 {
        self.tick
    }

    /// Semua pemain yang tersambung sudah melihat layar akhir.
    #[must_use]
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Sudah lama tidak ada siapa pun di sini.
    #[must_use]
    pub fn is_abandoned(&self) -> bool {
        let limit = u64::from(self.rules.empty_minutes) * 60_000;
        self.empty_since.is_some_and(|since| self.now.saturating_sub(since) >= limit)
    }

    /// Pesan yang harus dikirim, menurut urutannya.
    pub fn take_outbox(&mut self) -> Vec<(u8, Down)> {
        mem::take(&mut self.outbox)
    }

    /// Kursi yang sambungannya harus ditutup.
    pub fn take_dropped(&mut self) -> Vec<u8> {
        mem::take(&mut self.dropped)
    }

    /// Pemain datang, untuk pertama kali atau setelah putus. `have` adalah tick terakhir yang sudah
    /// dijalankannya, kalau halamannya masih terbuka.
    pub fn hello(&mut self, seat: u8, protocol: u16, build: u64, have: Option<u32>, now: u64) -> Result<(), Refusal> {
        if protocol != PROTOCOL || build != self.build {
            return Err(Refusal::OtherVersion);
        }
        if !self.seats.get(usize::from(seat)).is_some_and(|seat| seat.person) {
            return Err(Refusal::Strange);
        }
        self.set_now(now);
        if !self.seat(seat).hellos.take(now) {
            return Err(Refusal::Busy);
        }
        self.lose(seat, now);
        self.empty_since = None;
        let state = self.seat(seat);
        (state.heard, state.told, state.over) = (now, None, false);
        let welcome = Down::Welcome { player: seat, setup: self.setup.clone(), names: self.names.clone() };
        self.outbox.push((seat, welcome));
        match have.filter(|have| *have <= self.tick) {
            Some(have) => {
                let expect = self.truth.get(&have).map(|hash| (have, *hash));
                self.feed(seat, have + 1, expect);
            }
            None => self.supply(seat),
        }
        Ok(())
    }

    /// Sambungannya putus.
    pub fn lose(&mut self, seat: u8, now: u64) {
        self.set_now(now);
        let state = self.seat(seat);
        if state.place == Place::Off {
            return;
        }
        if let Place::Copying { giver, .. } = state.place {
            // Pemberinya tidak salah apa-apa.
            state.tried &= !(1 << giver);
        }
        (state.place, state.settled, state.slow, state.split) = (Place::Off, false, false, false);
        self.skips.retain(|voter| *voter != seat);
        for votes in self.ballots.values_mut() {
            votes.retain(|(voter, _)| *voter != seat);
        }
        if self.seats.iter().all(|seat| seat.place == Place::Off) {
            self.empty_since = Some(self.now);
        }
        for other in 0..self.setup.players {
            if matches!(self.seat(other).place, Place::Copying { giver, .. } if giver == seat) {
                self.supply(other);
            }
        }
        self.count();
    }

    pub fn hear(&mut self, seat: u8, message: Up, now: u64) {
        self.set_now(now);
        if usize::from(seat) >= self.seats.len() {
            return;
        }
        // Yang keluar lewat ruang tunggu mungkin sudah tidak tersambung ke laganya.
        if self.seat(seat).place == Place::Off && message != Up::Leave {
            return;
        }
        self.seat(seat).heard = now;
        match message {
            // Sapaan sudah diurus sebelum sampai ke sini.
            Up::Hello { .. } => {}
            Up::Order(bytes) => self.order(seat, bytes),
            Up::Loaded { tick, hash } => self.loaded(seat, tick, hash),
            Up::Progress { tick, hash } => self.progress(seat, tick, hash),
            Up::Copy { to, part, last, tick, hash, bytes } => self.pass_copy(seat, to, part, last, (tick, hash), bytes),
            Up::Pause => {
                let state = self.seat(seat);
                if state.settled && state.pauses > 0 && self.paused.is_none() {
                    self.seat(seat).pauses -= 1;
                    self.paused = Some(seat);
                }
            }
            Up::Resume => self.paused = None,
            Up::Skip => {
                if self.seat(seat).has_say() && !self.skips.contains(&seat) && self.seats.iter().any(Seat::blocks) {
                    self.skips.push(seat);
                }
            }
            Up::Signal { team, signal } => self.signal(seat, team, signal),
            Up::Out => self.seat(seat).out = true,
            Up::Over => self.seat(seat).over = true,
            Up::Leave => {
                self.lose(seat, now);
                self.guard(seat);
                self.dropped.push(seat);
            }
            Up::Pong { stamp } => {
                if let Some(time) = now.checked_sub(stamp) {
                    self.seat(seat).lag.note(time);
                }
            }
        }
    }

    /// Dipanggil beberapa kali tiap tick.
    pub fn poll(&mut self, now: u64) {
        // Bukan dari `self.now`: jam itu juga maju tiap kali ada pesan.
        let passed = now.saturating_sub(self.polled).min(STALL);
        self.polled = self.polled.max(now);
        self.set_now(now);
        self.drop_silent();
        self.retry_copies();
        if now >= self.next_ping {
            self.next_ping = now + PING_EVERY;
            let connected = (0..).zip(&self.seats).filter(|(_, seat)| seat.place != Place::Off);
            self.outbox.extend(connected.map(|(seat, _)| (seat, Down::Ping { stamp: now })));
        }
        self.wait(passed);
        self.adjust_delay();
        // Semua orangnya sudah kalah dan pergi, jadi tinggal bot yang berperang.
        let is_gone = |seat: &Seat| !seat.person || (seat.place == Place::Off && (seat.out || seat.over));
        self.finished |= self.seats.iter().all(is_gone);
        // Yang masih ditunggu atau sedang menyusul berhak melihat akhirnya juga.
        let is_done = |seat: &Seat| !seat.person || seat.over || (seat.place == Place::Off && !seat.blocks());
        self.finished |= self.has_ended() && self.seats.iter().all(is_done);
        loop {
            self.mark_slow();
            if self.is_stopped() {
                self.next_turn = self.next_turn.max(now);
                break;
            }
            if self.next_turn + STALL < now {
                self.next_turn = now;
            }
            if now < self.next_turn {
                break;
            }
            self.next_turn += TICK;
            self.send_turn();
        }
        self.tell();
    }

    const fn set_now(&mut self, now: u64) {
        if now > self.now {
            self.now = now;
        }
    }

    fn seat(&mut self, seat: u8) -> &mut Seat {
        &mut self.seats[usize::from(seat)]
    }

    fn is_stopped(&self) -> bool {
        self.finished
            || self.paused.is_some()
            || self.seats.iter().any(Seat::blocks)
            || !self.seats.iter().any(|seat| seat.settled)
    }

    /// Laganya sudah selesai bagi seseorang.
    fn has_ended(&self) -> bool {
        self.seats.iter().any(|seat| seat.over)
    }

    fn send_turn(&mut self) {
        self.tick += 1;
        let mut cues = mem::take(&mut self.queue);
        // Urutan datangnya tetap untuk tiap pemain (`TEK-4`).
        cues.sort_by_key(|(player, _)| *player);
        self.log.extend(cues.iter().map(|(player, cue)| (self.tick, *player, cue.clone())));
        for (seat, _) in (0..).zip(&self.seats).filter(|(_, seat)| seat.is_fed()) {
            self.outbox.push((seat, Down::Turn { tick: self.tick, cues: cues.clone() }));
        }
    }

    fn order(&mut self, seat: u8, bytes: Vec<u8>) {
        let now = self.now;
        let most = MAX_ORDERS.0 + MAX_ORDERS.1 * self.tick as usize;
        let state = self.seat(seat);
        let total = state.order_bytes + bytes.len();
        if !state.settled || state.away || bytes.len() > MAX_ORDER || total > most || !state.orders.take(now) {
            return;
        }
        state.order_bytes = total;
        self.queue.push((seat, Cue::Order(bytes)));
    }

    fn signal(&mut self, seat: u8, team: bool, signal: Signal) {
        let now = self.now;
        if !self.seat(seat).signals.take(now) {
            return;
        }
        let mine = self.setup.teams[usize::from(seat)];
        for (to, state) in (0..).zip(&self.seats) {
            let hears = !team || (mine != 0 && self.setup.teams[usize::from(to)] == mine);
            if to != seat && hears && state.place != Place::Off {
                self.outbox.push((to, Down::Signal { from: seat, team, signal }));
            }
        }
    }

    // --- Memberi keadaan dan giliran (`NET-5`) ---

    /// Mengirim giliran sejak `from`, lalu yang berikutnya begitu ada.
    fn feed(&mut self, seat: u8, from: u32, expect: Option<(u32, u64)>) {
        let start = self.log.partition_point(|(tick, ..)| *tick < from);
        let turns = Down::Turns { from, upto: self.tick, cues: self.log[start..].to_vec() };
        self.outbox.push((seat, turns));
        let state = self.seat(seat);
        (state.place, state.expect) = (Place::Loading, expect);
    }

    /// Memberi keadaan ke pemain yang belum memegangnya: salinan dari pemain lain, atau seluruh laga dari awal
    /// kalau masih muda atau tidak ada yang bisa menyalin.
    fn supply(&mut self, seat: u8) {
        let tried = self.seat(seat).tried;
        let able = |(other, state): &(u8, &Seat)| state.settled && *other != seat && tried & (1 << *other) == 0;
        let giver = (0..).zip(&self.seats).filter(able).min_by_key(|(_, state)| state.lag.one_way());
        let Some((giver, _)) = giver.filter(|_| self.tick > self.rules.fresh_ticks) else {
            self.feed(seat, 0, None);
            return;
        };
        let heard = self.now;
        let state = self.seat(seat);
        state.tried |= 1 << giver;
        state.place = Place::Copying { giver, since: heard, heard, parts: 0, bytes: 0 };
        self.outbox.push((giver, Down::WantCopy { to: seat }));
    }

    fn pass_copy(&mut self, from: u8, to: u8, part: u16, last: bool, (tick, hash): (u32, u64), content: Vec<u8>) {
        if usize::from(to) >= self.seats.len() || content.is_empty() || content.len() > COPY_PART || tick > self.tick {
            return;
        }
        let now = self.now;
        let known = self.truth.get(&tick).copied();
        let state = self.seat(to);
        let Place::Copying { giver, since, parts, bytes, .. } = state.place else { return };
        let total = bytes + content.len();
        if giver != from || parts != part || total > MAX_COPY {
            return;
        }
        if known.is_some_and(|right| right != hash) {
            // Keadaan pemberinya sendiri sudah berbeda.
            self.supply(to);
            return;
        }
        state.place = Place::Copying { giver, since, heard: now, parts: parts + 1, bytes: total };
        self.outbox.push((to, Down::Copy { part, last, tick, bytes: content }));
        if last {
            self.feed(to, tick + 1, Some((tick, hash)));
        }
    }

    fn retry_copies(&mut self) {
        let patience = u64::from(self.rules.copy_seconds) * 1000;
        let now = self.now;
        for seat in 0..self.setup.players {
            let Place::Copying { since, heard, .. } = self.seat(seat).place else { continue };
            if heard + patience <= now || since + COPY_LIMIT * patience <= now {
                self.supply(seat);
            }
        }
    }

    fn loaded(&mut self, seat: u8, tick: u32, hash: u64) {
        let latest = self.tick;
        let state = self.seat(seat);
        if state.place != Place::Loading || tick > latest {
            return;
        }
        (state.place, state.acked, state.since) = (Place::On, tick, tick);
        if state.expect.take().is_some_and(|(at, right)| at == tick && right != hash) {
            // Salinannya cacat, atau perangkat ini salah memuatnya. Pemberi lain dicoba dulu.
            self.tell_split(&[seat], tick);
            self.supply(seat);
        } else {
            self.settle(seat);
        }
    }

    fn progress(&mut self, seat: u8, tick: u32, hash: Option<u64>) {
        let latest = self.tick;
        let state = self.seat(seat);
        if state.place != Place::On || tick < state.acked || tick > latest {
            return;
        }
        state.acked = tick;
        self.settle(seat);
        if let Some(hash) = hash.filter(|_| tick.is_multiple_of(HASH_EVERY)) {
            self.compare(seat, tick, hash);
        }
    }

    /// Yang sudah menyusul bermain lagi, dan botnya pergi.
    fn settle(&mut self, seat: u8) {
        let (latest, near) = (self.tick, self.rules.lag_ticks / 2);
        let state = self.seat(seat);
        if state.settled || state.acked + near < latest {
            return;
        }
        (state.settled, state.split, state.waited) = (true, false, 0);
        if mem::take(&mut state.away) {
            self.queue.push((seat, Cue::Back));
        }
    }

    // --- Membandingkan keadaan (`NET-4`) ---

    fn compare(&mut self, seat: u8, tick: u32, hash: u64) {
        if let Some(right) = self.truth.get(&tick) {
            if *right == hash {
                self.seat(seat).tried = 0;
            } else {
                self.mend(&[seat], tick);
            }
            return;
        }
        let votes = self.ballots.entry(tick).or_default();
        if votes.iter().all(|(voter, _)| *voter != seat) {
            votes.push((seat, hash));
        }
        self.count();
    }

    /// Memutuskan hash tiap tick yang laporannya sudah lengkap.
    fn count(&mut self) {
        while let Some((&tick, votes)) = self.ballots.first_key_value() {
            let vote = |seat: u8| votes.iter().find(|(voter, _)| *voter == seat).map(|(_, hash)| *hash);
            let mut cast = Vec::new();
            for (seat, state) in (0..).zip(&self.seats).filter(|(_, seat)| seat.votes_at(tick)) {
                match vote(seat) {
                    Some(hash) => cast.push((seat, hash)),
                    None if state.acked < tick => return,
                    // Sudah lewat tanpa melapor, jadi tidak ikut memilih.
                    None => {}
                }
            }
            if cast.is_empty() {
                // Para pelapornya sudah pergi. Tick ini tidak akan pernah bisa diputuskan.
                self.ballots.remove(&tick);
                continue;
            }
            // Kelompok terbesar benar. Kalau seri, yang memuat pembuat ruang, lalu yang memuat kursi terdepan.
            let weight = |&(seat, hash): &(u8, u64)| {
                let same = cast.iter().filter(|(_, other)| *other == hash).count();
                let with_host = cast.contains(&(self.host, hash));
                (same, with_host, std::cmp::Reverse(seat))
            };
            let right = cast.iter().max_by_key(|vote| weight(vote)).map_or(0, |(_, hash)| *hash);
            let (same, wrong): (Vec<_>, Vec<_>) = votes.iter().partition(|(_, hash)| *hash == right);
            let wrong = wrong.into_iter().map(|(seat, _)| seat).collect::<Vec<_>>();
            self.ballots.remove(&tick);
            self.truth.insert(tick, right);
            for (seat, _) in same {
                self.seat(seat).tried = 0;
            }
            if !wrong.is_empty() {
                self.mend(&wrong, tick);
            }
        }
    }

    /// Semua pihak menyimpan laporan.
    fn tell_split(&mut self, wrong: &[u8], tick: u32) {
        for (seat, state) in (0..).zip(&self.seats) {
            if state.place == Place::On {
                self.outbox.push((seat, Down::Split { tick, wrong: wrong.contains(&seat) }));
            }
        }
    }

    /// Menyamakan lagi keadaan pemain yang berbeda.
    fn mend(&mut self, wrong: &[u8], tick: u32) {
        for seat in wrong {
            let state = self.seat(*seat);
            state.splits += 1;
            (state.settled, state.slow, state.split) = (false, false, true);
            for votes in self.ballots.values_mut() {
                votes.retain(|(voter, _)| voter != seat);
            }
        }
        self.tell_split(wrong, tick);
        for seat in wrong {
            if self.seat(*seat).splits > self.rules.resyncs {
                self.outbox.push((*seat, Down::Refused(Refusal::Unstable)));
                self.dropped.push(*seat);
                self.lose(*seat, self.now);
                self.guard(*seat);
            } else {
                self.supply(*seat);
            }
        }
    }

    // --- Menunggu ---

    fn drop_silent(&mut self) {
        // Jawaban yang sedang mengunduh atau memuat keadaan tertahan di belakang unduhannya.
        let [usual, busy] =
            [self.rules.silent_seconds, self.rules.wait_seconds].map(|seconds| u64::from(seconds) * 1000);
        for seat in 0..self.setup.players {
            let state = self.seat(seat);
            let patience = if matches!(state.place, Place::Copying { .. } | Place::Loading) { busy } else { usual };
            if state.place != Place::Off && state.heard + patience <= self.now {
                self.lose(seat, self.now);
                self.dropped.push(seat);
            }
        }
    }

    /// Menjalankan waktu tunggu, lalu memasukkan bot untuk yang terlalu lama atau yang ditinggal.
    fn wait(&mut self, passed: u64) {
        let has_company = self.has_ended() || self.seats.iter().any(|seat| seat.settled);
        if !has_company || self.paused.is_some() {
            return;
        }
        if !self.seats.iter().any(Seat::blocks) {
            self.skips.clear();
            return;
        }
        let [votes, needed] = self.skip_votes();
        let enough = votes >= needed;
        let limits = [self.rules.wait_seconds, self.rules.wait_budget_seconds].map(|seconds| u64::from(seconds) * 1000);
        for seat in 0..self.setup.players {
            let started = self.tick > 0;
            let state = self.seat(seat);
            if !state.blocks() {
                continue;
            }
            state.waited += passed;
            // Memuat laga di awal dan komputer yang lambat tidak mengurangi jatahnya.
            if started && !state.slow {
                state.spent += passed;
            }
            if enough || state.waited >= limits[0] || state.spent >= limits[1] {
                self.guard(seat);
            }
        }
    }

    /// Suara untuk tidak menunggu lagi, dan berapa yang dibutuhkan: lebih dari separuh.
    fn skip_votes(&self) -> [u8; 2] {
        let mut count = [0, 0];
        for (number, _) in (0..).zip(&self.seats).filter(|(_, seat)| seat.has_say()) {
            count[0] += u8::from(self.skips.contains(&number));
            count[1] += 1;
        }
        [count[0], count[1] / 2 + 1]
    }

    /// Bot menjaga kota pemain ini sampai ia kembali dan menyusul.
    fn guard(&mut self, seat: u8) {
        let state = self.seat(seat);
        (state.settled, state.slow) = (false, false);
        if !mem::replace(&mut state.away, true) {
            self.queue.push((seat, Cue::Away));
        }
    }

    fn mark_slow(&mut self) {
        let (latest, limit) = (self.tick, self.rules.lag_ticks);
        for seat in self.seats.iter_mut().filter(|seat| seat.settled) {
            let behind = latest.saturating_sub(seat.acked);
            let was = seat.slow;
            seat.slow = behind > if was { limit / 3 } else { limit };
            if was && !seat.slow {
                seat.waited = 0;
            }
        }
    }

    /// Jeda perintah mengikuti pemain yang paling lambat (`NET-1`): naik seketika, turun pelan-pelan.
    fn adjust_delay(&mut self) {
        if self.now < self.next_delay {
            return;
        }
        self.next_delay = self.now + DELAY_EVERY;
        let worst = self.seats.iter().filter(|seat| seat.settled).map(|seat| seat.lag.one_way()).max().unwrap_or(0);
        let (least, most) = self.rules.delay;
        let wanted = u8::try_from(1 + worst.div_ceil(TICK)).unwrap_or(most).clamp(least, most);
        if wanted < self.delay {
            self.delay -= 1;
            self.next_delay = self.now + 10 * DELAY_EVERY;
        } else {
            self.delay = wanted;
        }
    }

    /// Mengabari tiap pemain kalau ada yang berubah.
    fn tell(&mut self) {
        let numbered = || (0..).zip(&self.seats);
        let left = |seat: &Seat| {
            let turn = (u64::from(self.rules.wait_seconds) * 1000).saturating_sub(seat.waited);
            let total = (u64::from(self.rules.wait_budget_seconds) * 1000).saturating_sub(seat.spent);
            u16::try_from(turn.min(total).div_ceil(1000)).unwrap_or(u16::MAX)
        };
        let waiting = numbered().filter(|(_, seat)| seat.blocks() && !seat.slow && !seat.split);
        let blocked = self.seats.iter().any(Seat::blocks);
        let status = Status {
            waiting: waiting.map(|(number, seat)| (number, left(seat))).collect(),
            skips: if blocked { self.skip_votes() } else { [0; 2] },
            slow: numbered().find(|(_, seat)| seat.blocks() && seat.slow).map(|(number, _)| number),
            paused: self.paused,
            mending: self.seats.iter().any(|seat| seat.blocks() && seat.split),
            away: numbered().filter(|(_, seat)| seat.away).map(|(number, _)| number).collect(),
            pauses: 0,
            delay: self.delay,
        };
        for (number, seat) in (0..).zip(&mut self.seats) {
            let status = Status { pauses: seat.pauses, ..status.clone() };
            if seat.place != Place::Off && seat.told.as_ref() != Some(&status) {
                seat.told = Some(status.clone());
                self.outbox.push((number, Down::Status(status)));
            }
        }
    }
}
