//! Jaringan yang buruk untuk satu pemain: jeda tinggi, tersendat, dan sesekali putus.

use crate::player::Tally;
use crate::{Dice, Failure, Plan};
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Jeda satu arah, milidetik. Bolak-baliknya 200 sampai 500.
const DELAY: (u64, u64) = (100, 250);
/// Satu dari sekian paket hilang dan dikirim ulang, jadi terlambat sebanyak ini.
const LOSS: (u64, (u64, u64)) = (150, (300, 1200));
/// Satu dari sekian pemain memakai sambungan sesempit ini, dalam byte tiap milidetik (1 Mbit per detik).
const NARROW: (u64, u64) = (3, 125);
/// Umur satu sambungan, detik.
const LIFE: (u64, u64) = (60, 600);

#[derive(Debug)]
pub struct Proxy {
    pub address: SocketAddr,
    healed: Arc<AtomicBool>,
    offline_until: Arc<Mutex<Instant>>,
}

struct Weather {
    dice: Mutex<Dice>,
    speed: u32,
    narrow: bool,
    /// Sambungan ini sudah diputus, atau tidak lagi mengantar apa pun walau masih terbuka.
    cut: AtomicBool,
    mute: AtomicBool,
    moved: AtomicU64,
}

impl Proxy {
    pub fn open(server: SocketAddr, seed: u64, plan: &Plan, tally: &Arc<Tally>) -> Result<Self, Failure> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let healed = Arc::new(AtomicBool::new(false));
        let offline_until = Arc::new(Mutex::new(Instant::now()));
        let (speed, tally) = (plan.speed, Arc::clone(tally));
        let (calm, offline) = (Arc::clone(&healed), Arc::clone(&offline_until));
        std::thread::spawn(move || {
            let mut dice = Dice(seed);
            let narrow = dice.roll(1, NARROW.0) == 1;
            for page in listener.incoming().flatten() {
                if Instant::now() < *offline.lock().unwrap_or_else(PoisonError::into_inner) {
                    continue;
                }
                let Ok(origin) = TcpStream::connect(server) else { continue };
                let weather = Arc::new(Weather {
                    dice: Mutex::new(dice.clone()),
                    speed,
                    narrow,
                    cut: AtomicBool::new(false),
                    mute: AtomicBool::new(false),
                    moved: AtomicU64::new(0),
                });
                let life = Duration::from_secs(dice.roll(LIFE.0, LIFE.1)) / speed;
                carry(&page, &origin, &weather);
                carry(&origin, &page, &weather);
                let (ends, fate) = (Instant::now() + life, dice.roll(0, 99));
                // Kebanyakan sambungan pulih dalam hitungan detik. Yang lain lebih lama dari batas menunggu.
                let away = if fate < 80 { dice.roll(0, 12) } else { dice.roll(65, 100) };
                let (calm, offline, tally) = (Arc::clone(&calm), Arc::clone(&offline), Arc::clone(&tally));
                std::thread::spawn(move || {
                    while Instant::now() < ends && !weather.cut.load(Relaxed) {
                        std::thread::sleep(Duration::from_millis(20));
                        if calm.load(Relaxed) {
                            return;
                        }
                    }
                    if weather.cut.load(Relaxed) {
                        return;
                    }
                    tally.cuts.fetch_add(1, Relaxed);
                    let until = Instant::now() + Duration::from_secs(away) / speed;
                    *offline.lock().unwrap_or_else(PoisonError::into_inner) = until;
                    // Sepertiganya putus tanpa pamit, seperti ponsel yang kehilangan sinyal.
                    if fate % 3 == 0 {
                        weather.mute.store(true, Relaxed);
                    } else {
                        weather.cut.store(true, Relaxed);
                        let _ = page.shutdown(Shutdown::Both);
                        let _ = origin.shutdown(Shutdown::Both);
                    }
                });
            }
        });
        Ok(Self { address, healed, offline_until })
    }

    /// Mulai sekarang jaringannya tidak putus lagi.
    pub fn heal(&self) {
        self.healed.store(true, Relaxed);
        *self.offline_until.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
    }
}

/// Mengantar satu arah. Urutannya tetap, seperti TCP.
fn carry(from: &TcpStream, to: &TcpStream, weather: &Arc<Weather>) {
    let (sender, receiver) = channel::<(Instant, Vec<u8>)>();
    let Ok(mut from) = from.try_clone() else { return };
    let Ok(to) = to.try_clone() else { return };
    let _ = to.set_nodelay(true);
    let reading = Arc::clone(weather);
    std::thread::spawn(move || {
        let mut buffer = vec![0; 64 * 1024];
        while let Ok(length) = from.read(&mut buffer) {
            if length == 0 || reading.mute.load(Relaxed) {
                break;
            }
            let mut dice = reading.dice.lock().unwrap_or_else(PoisonError::into_inner);
            let lost = dice.roll(1, LOSS.0) == 1;
            let late = dice.roll(DELAY.0, DELAY.1) + if lost { dice.roll(LOSS.1.0, LOSS.1.1) } else { 0 };
            drop(dice);
            let at = Instant::now() + Duration::from_millis(late) / reading.speed;
            if sender.send((at, buffer[..length].to_vec())).is_err() {
                break;
            }
        }
    });
    let writing = Arc::clone(weather);
    std::thread::spawn(move || deliver(&receiver, to, &writing));
}

fn deliver(receiver: &Receiver<(Instant, Vec<u8>)>, mut to: TcpStream, weather: &Weather) {
    for (at, bytes) in receiver {
        std::thread::sleep(at.saturating_duration_since(Instant::now()));
        if weather.mute.load(Relaxed) {
            // Dibiarkan terbuka: penerimanya harus menyadari sendiri bahwa tidak ada kabar.
            return;
        }
        if to.write_all(&bytes).is_err() {
            break;
        }
        weather.moved.fetch_add(bytes.len() as u64, Relaxed);
        if weather.narrow {
            std::thread::sleep(Duration::from_micros(1000 * bytes.len() as u64 / NARROW.1) / weather.speed);
        }
    }
    weather.cut.store(true, Relaxed);
    let _ = to.shutdown(Shutdown::Both);
}
