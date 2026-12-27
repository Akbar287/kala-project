//! Laga bersama (§12.7) dari sisi worker. Halaman membuka WebSocket dan mengantar byte-nya; semua
//! keputusannya ada di [`Link`].

use crate::Sim;
use kala_bot::{Bot, Table};
use kala_data::{MatchSetup, OnlineEvent, OnlineState, RecordInfo, to_json};
use kala_net::{Chair, Event, Link, Signal, Status, Token, Up};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Online {
    link: Link,
    /// Kursi, pengaturan laga, dan nama para pemain, begitu server memberitahunya.
    invited: Option<(u8, MatchSetup, Vec<String>)>,
    told: Option<Status>,
}

#[wasm_bindgen]
impl Online {
    /// `build` adalah sidik versi permainan, dan `token` kunci kursi pemain ini. Keduanya heksadesimal.
    #[wasm_bindgen(constructor)]
    pub fn new(build: &str, token: &str) -> Result<Online, JsError> {
        let link = Link::new(u64::from_str_radix(build, 16)?, Token::from_str_radix(token, 16)?);
        Ok(Self { link, invited: None, told: None })
    }

    /// Sambungan baru terbuka, untuk pertama kali atau setelah putus.
    pub fn opened(&mut self) {
        self.link.open();
        self.told = None;
    }

    /// Satu pesan dari server. Hasilnya JSON [`OnlineEvent`] kalau ada yang perlu dilihat pemain.
    pub fn receive(&mut self, bytes: &[u8]) -> Option<String> {
        let event = match self.link.receive(bytes)? {
            Event::Status => return None,
            Event::Welcome { player, setup, names } => {
                // Setelah menyambung ulang, laganya masih yang tadi.
                let again = self.invited.replace((player, setup, names)).is_some();
                let info = self.info().filter(|_| !again)?;
                OnlineEvent::Welcome { info }
            }
            Event::Split { tick, wrong } => OnlineEvent::Split { tick, wrong },
            Event::Signal { from, team, signal: Signal { at, say } } => OnlineEvent::Signal { from, team, at, say },
            Event::Refused(refusal) => OnlineEvent::Gone { why: refusal.key().into() },
        };
        to_json(&event).ok()
    }

    fn info(&self) -> Option<RecordInfo> {
        self.invited.as_ref().map(|(player, setup, names)| setup.info(names, *player, 0))
    }

    /// Pesan berikutnya untuk dikirim. `crowded` kalau antrean browser belum habis.
    pub fn outgoing(&mut self, crowded: bool) -> Option<Vec<u8>> {
        self.link.outgoing(crowded)
    }

    /// Sambungannya harus dibuka ulang.
    pub fn is_broken(&self) -> bool {
        self.link.is_broken()
    }

    /// Keadaannya sudah siap dan giliran mengalir.
    pub fn is_ready(&self) -> bool {
        self.link.is_ready()
    }

    /// Milidetik sampai giliran berikutnya.
    pub fn wait(&self, now: f64) -> f64 {
        self.link.wait(now as u64) as f64
    }

    /// Giliran yang sudah datang tetapi belum dijalankan.
    pub fn behind(&self) -> u32 {
        self.link.behind()
    }

    /// JSON [`OnlineState`] kalau berubah sejak terakhir diambil.
    pub fn take_state(&mut self) -> Option<String> {
        let status = self.link.status();
        if self.told.as_ref() == Some(status) {
            return None;
        }
        self.told = Some(status.clone());
        let Status { waiting, skips, slow, paused, mending, away, pauses, delay } = status.clone();
        let waiting = waiting.into_iter().map(|(player, seconds)| [player.into(), seconds]).collect();
        to_json(&OnlineState { waiting, skips, slow, paused, mending, away, pauses, delay }).ok()
    }

    pub fn pause(&mut self, paused: bool) {
        self.link.send(if paused { &Up::Pause } else { &Up::Resume });
    }

    pub fn skip(&mut self) {
        self.link.send(&Up::Skip);
    }

    pub fn leave(&mut self) {
        self.link.send(&Up::Leave);
    }

    /// Ping atau pesan siap pakai (`UI-8`). `at` kosong kalau tidak menunjuk tempat.
    pub fn signal(&mut self, team: bool, at: &[i32], say: u8) {
        self.link.send(&Up::Signal { team, signal: Signal { at: at.try_into().ok(), say } });
    }
}

#[wasm_bindgen]
impl Sim {
    /// Menyiapkan meja untuk laga bersama, setelah paket bangsanya dimuat.
    pub fn join(online: &Online, data: &[u8], packs: Vec<js_sys::Uint8Array>) -> Result<Sim, JsError> {
        let Some((player, setup, names)) = &online.invited else { return Err(JsError::new("belum diterima di laga")) };
        let data = crate::open(data, &packs)?;
        let table = Table::start(&data, setup.clone());
        let mut sim = Self::wrap(table, *player, Some(*player), 0);
        sim.shared = Some((data, setup.clone()));
        sim.names.clone_from(names);
        Ok(sim)
    }

    /// Menjalankan paling banyak satu giliran. Benar kalau keadaannya berubah. Gambarnya diperbarui dengan
    /// [`Sim::refresh`], karena pemain yang sedang menyusul tidak perlu menggambar setiap tick.
    pub fn follow(&mut self, online: &mut Online, now: f64) -> bool {
        let Some((data, setup)) = &self.shared else { return false };
        let ran = online.link.advance(now as u64, &mut Chair { table: &mut self.table, data, setup, me: self.me });
        if let Some(pilot) = self.pilot.as_mut().filter(|_| ran && online.link.behind() < 20) {
            self.orders.extend(pilot.act(&self.table.world.view(self.me)).map(|order| order.command));
        }
        ran
    }

    /// Kursi ini dimainkan bot lewat jaringan, seolah-olah orang yang mengeklik (`UJI-9`).
    pub fn autopilot(&mut self, level: &str, seed: u32) {
        self.pilot = Some(Bot::new(self.table.world.data().bot(level), seed.into(), self.me));
    }

    /// Mengantrekan perintah yang baru diberikan pemain ini.
    pub fn forward(&mut self, online: &mut Online) {
        self.orders.drain(..).for_each(|command| online.link.order(&command));
    }
}
