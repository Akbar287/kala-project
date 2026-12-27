//! Satu meja laga: dunianya, semua bot, dan catatan perintah orang.
//!
//! Laga sendirian, laga bersama, dan tontonan ulang memakai meja yang sama, jadi jalannya selalu sama
//! (`TEK-18`). Meja tidak mengenal browser maupun jaringan.

use crate::Bot;
use kala_data::{Act, Deed, GameData, MatchSetup, PlayerCommand, Record, SaveError, SaveInfo, read_save, write_save};
use kala_sim::World;

#[derive(Debug, Clone)]
pub struct Table {
    pub world: World,
    pub bots: Vec<(u8, Bot)>,
    /// Kursi orang yang sedang dijaga bot pengganti (`NET-5`).
    away: Vec<u8>,
    /// Nomor perintah orang yang berikutnya.
    next_seq: u32,
    /// Kosong untuk pelajaran dan adegan uji, yang tidak direkam.
    setup: Option<MatchSetup>,
    acts: Vec<Act>,
}

impl Table {
    /// Laga baru. Semua perangkat yang memulai dari `setup` yang sama mendapat meja yang sama.
    #[must_use]
    pub fn start(data: &GameData, setup: MatchSetup) -> Self {
        let mut table = Self::of(World::new(data, &setup.scenario(data)), Vec::new());
        let seats = (0..table.world.player_count()).filter(|seat| !setup.level(*seat).is_empty());
        table.bots = seats.map(|seat| (seat, Bot::new(data.bot(setup.level(seat)), setup.seed, seat))).collect();
        table.setup = Some(setup);
        table
    }

    /// Meja tanpa rekaman, untuk pelajaran dan adegan uji.
    #[must_use]
    pub const fn of(world: World, bots: Vec<(u8, Bot)>) -> Self {
        Self { world, bots, away: Vec::new(), next_seq: 0, setup: None, acts: Vec::new() }
    }

    /// Perbuatan orang di kursi ini, berlaku di tick berikutnya. Yang tidak masuk akal diabaikan dengan
    /// cara yang sama di semua perangkat (`TEK-5`).
    pub fn give(&mut self, player: u8, deed: Deed) {
        if player >= self.world.player_count() || self.has_own_bot(player) {
            return;
        }
        let tick = self.world.tick() + 1;
        match &deed {
            Deed::Order(command) => {
                let command = command.clone();
                self.world.queue(PlayerCommand { tick, player, seq: self.next_seq, command });
                self.next_seq = self.next_seq.wrapping_add(1);
            }
            Deed::Away if !self.is_away(player) => self.seat_stand_in(player),
            Deed::Back if self.is_away(player) => {
                self.away.retain(|seat| *seat != player);
                self.bots.retain(|(seat, _)| *seat != player);
            }
            Deed::Away | Deed::Back => return,
        }
        if self.setup.is_some() {
            self.acts.push(Act { tick, player, deed });
        }
    }

    fn seat_stand_in(&mut self, player: u8) {
        let (level, seed) = self.setup.as_ref().map_or(("", 0), |setup| (setup.stand_in.as_str(), setup.seed));
        let bot = Bot::new(self.world.data().bot(level), seed, player);
        self.away.push(player);
        self.bots.push((player, bot));
    }

    /// Memajukan laga satu tick.
    pub fn step(&mut self) {
        for (player, bot) in &mut self.bots {
            if let Some(command) = bot.act(&self.world.view(*player)) {
                self.world.queue(command);
            }
        }
        self.world.step();
    }

    /// Kursi orang ini sedang dijaga bot.
    #[must_use]
    pub fn is_away(&self, player: u8) -> bool {
        self.away.contains(&player)
    }

    /// Kursi ini memang milik bot sejak awal.
    #[must_use]
    pub fn has_own_bot(&self, player: u8) -> bool {
        !self.is_away(player) && self.bots.iter().any(|(seat, _)| *seat == player)
    }

    /// Tingkat bot tiap kursi, kosong untuk yang dimainkan orang (§9).
    #[must_use]
    pub fn levels(&self) -> Vec<String> {
        let own = |player: &u8| self.bots.iter().find(|(seat, _)| seat == player && !self.is_away(*seat));
        (0..self.world.player_count()).map(|seat| own(&seat).map_or("", |(_, bot)| bot.level()).to_owned()).collect()
    }

    /// Rekaman sampai tick ini, dilihat dari kursi `player`. Tidak ada untuk pelajaran.
    #[must_use]
    pub fn record(&self, names: Vec<String>, player: u8) -> Option<Record> {
        let (ticks, hash) = (self.world.tick(), self.world.state_hash());
        // Perintah yang masih menunggu belum mengubah apa pun.
        let acts = self.acts.iter().take_while(|act| act.tick <= ticks).cloned().collect();
        self.setup.clone().map(|setup| Record { setup, names, player, ticks, hash, acts })
    }

    /// Seluruh meja dalam satu file (`TEK-17`), termasuk ingatan bot dan rekamannya. `content` adalah
    /// sidik data permainan, `build` sidik versi permainannya, dan `player` pemilik simpanannya.
    #[must_use]
    pub fn write(&self, content: u64, build: u64, player: u8) -> Vec<u8> {
        let Self { world, bots, away, next_seq, setup, acts } = self;
        let state = postcard::to_stdvec(&(build, world.save(), bots, away, next_seq, setup, acts));
        let info = SaveInfo { levels: self.levels(), ..world.save_info(player) };
        write_save(content, info, &state.expect("menulis ke Vec tidak bisa gagal"))
    }

    /// Laga dari versi permainan lain tetap bisa dilanjutkan, tetapi tidak direkam lagi: perintah lamanya bisa
    /// berakhir berbeda di versi ini (`TEK-18`).
    pub fn read(data: &GameData, content: u64, build: u64, file: &[u8]) -> Result<Self, SaveError> {
        let (_, state) = read_save(content, file)?;
        let state = postcard::from_bytes::<(u64, Vec<u8>, _, _, _, _, _)>(state).map_err(|_| SaveError::Damaged)?;
        let (maker, world, bots, away, next_seq, setup, acts) = state;
        let setup = if maker == build { setup } else { None };
        Ok(Self { world: World::load(data, &world)?, bots, away, next_seq, setup, acts })
    }
}

/// Menonton ulang satu rekaman (`TEK-18`). Mejanya dipegang pemanggil, sama seperti di laga biasa.
#[derive(Debug, Clone)]
pub struct Playback {
    data: GameData,
    record: Record,
    /// Perbuatan berikutnya di rekaman.
    next: usize,
    /// Meja yang disimpan di jalan, supaya melompat tidak mengulang dari awal.
    marks: Vec<(u32, Vec<u8>)>,
}

impl Playback {
    /// Jarak antarpenanda, dalam tick. Lima menit menahan memori di laga panjang dengan delapan pemain.
    const MARK_EVERY: u32 = 3000;

    #[must_use]
    pub fn open(data: &GameData, record: Record) -> (Self, Table) {
        let table = Table::start(data, record.setup.clone());
        (Self { data: data.clone(), record, next: 0, marks: Vec::new() }, table)
    }

    #[must_use]
    pub const fn record(&self) -> &Record {
        &self.record
    }

    /// Maju satu tick. Salah kalau rekamannya sudah habis.
    pub fn step(&mut self, table: &mut Table) -> bool {
        let tick = table.world.tick() + 1;
        if tick > self.record.ticks {
            return false;
        }
        while let Some(act) = self.record.acts.get(self.next).filter(|act| act.tick <= tick) {
            table.give(act.player, act.deed.clone());
            self.next += 1;
        }
        table.step();
        if tick.is_multiple_of(Self::MARK_EVERY) && self.marks.last().is_none_or(|(last, _)| *last < tick) {
            self.marks.push((tick, table.write(0, 0, 0)));
        }
        true
    }

    /// Pindah ke tempat terdekat sebelum tick ini yang bisa dimuat seketika. Sisanya dijalankan pemanggil
    /// dengan [`Playback::step`], sedikit demi sedikit kalau perlu.
    pub fn approach(&mut self, table: &mut Table, tick: u32) {
        let now = table.world.tick();
        let mark = self.marks.iter().rev().find(|(at, _)| *at <= tick);
        if tick >= now && mark.is_none_or(|(at, _)| *at <= now) {
            return;
        }
        let saved = mark.and_then(|(_, file)| Table::read(&self.data, 0, 0, file).ok());
        *table = saved.unwrap_or_else(|| Table::start(&self.data, self.record.setup.clone()));
        let now = table.world.tick();
        self.next = self.record.acts.partition_point(|act| act.tick <= now);
    }

    /// Lompat ke tick ini, maju atau mundur.
    pub fn seek(&mut self, table: &mut Table, tick: u32) {
        self.approach(table, tick);
        while table.world.tick() < tick && self.step(table) {}
    }
}
