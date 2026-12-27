//! Siapa yang boleh masuk: asal halamannya dan banyaknya sambungan dari satu alamat (`TEK-21`).

use axum::http::HeaderMap;
use kala_net::Bucket;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};

/// Satu rumah atau sekolah sering berbagi satu alamat, jadi batasnya longgar.
const LINES_EACH: u32 = 64;
const LINES: u32 = 4000;
/// Ruang yang dibuat dari satu alamat dan masih ada.
const ROOMS_EACH: u32 = 16;
/// Membuat atau memasuki ruang, tiap menit dari satu alamat.
const ENTRIES: u32 = 40;
/// Catatan alamat yang sudah tidak tersambung dibersihkan setelah sebanyak ini.
const REMEMBERED: usize = 10_000;

/// Alamat pemain. Server hanya bisa dicapai lewat proxy, jadi alamat aslinya ada di kepala permintaan. Yang
/// memalsukannya hanya lolos dari batas per alamat, bukan dari batas seluruh server.
pub fn address(headers: &HeaderMap, peer: IpAddr) -> IpAddr {
    let read = |name: &str| headers.get(name)?.to_str().ok()?.split(',').next()?.trim().parse().ok();
    match read("cf-connecting-ip").or_else(|| read("x-forwarded-for")).unwrap_or(peer).to_canonical() {
        // Satu pelanggan IPv6 memegang seluruh /64.
        IpAddr::V6(long) => Ipv6Addr::from_bits(long.to_bits() & !u128::from(u64::MAX)).into(),
        short => short,
    }
}

/// Halaman dari situs lain tidak boleh memakai server ini atas nama pengunjungnya.
pub fn is_same_site(headers: &HeaderMap) -> bool {
    let read = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let Some(origin) = read("origin") else {
        // Bukan browser, jadi tidak ada pengunjung yang bisa ditipu.
        return true;
    };
    let page = origin.split_once("://").map_or("", |(_, host)| host);
    let name = |host: &str| host.trim_end_matches(":443").trim_end_matches(":80").to_ascii_lowercase();
    ["host", "x-forwarded-host"].iter().filter_map(|header| read(header)).any(|host| name(host) == name(page))
}

#[derive(Debug)]
struct Guest {
    lines: u32,
    rooms: u32,
    entries: Bucket,
}

/// Sambungan yang sedang terbuka, per alamat.
#[derive(Debug, Default)]
pub struct Gate {
    guests: HashMap<IpAddr, Guest>,
    pub lines: u32,
}

impl Gate {
    pub fn open(&mut self, address: IpAddr, now: u64) -> bool {
        if self.guests.len() > REMEMBERED {
            self.guests.retain(|_, guest| guest.lines + guest.rooms > 0);
        }
        let fresh = || Guest { lines: 0, rooms: 0, entries: Bucket::new(ENTRIES, 60_000, now) };
        let guest = self.guests.entry(address).or_insert_with(fresh);
        if self.lines >= LINES || guest.lines >= LINES_EACH {
            return false;
        }
        guest.lines += 1;
        self.lines += 1;
        true
    }

    pub fn may_enter(&mut self, address: IpAddr, now: u64) -> bool {
        self.guests.get_mut(&address).is_some_and(|guest| guest.entries.take(now))
    }

    /// Dihitung sampai ruangnya dihapus, juga kalau pembuatnya sudah pergi.
    pub fn open_room(&mut self, address: IpAddr) -> bool {
        let guest = self.guests.get_mut(&address).filter(|guest| guest.rooms < ROOMS_EACH);
        guest.map(|guest| guest.rooms += 1).is_some()
    }

    pub fn close_room(&mut self, address: IpAddr) {
        if let Some(guest) = self.guests.get_mut(&address) {
            guest.rooms = guest.rooms.saturating_sub(1);
        }
    }

    pub fn close(&mut self, address: IpAddr) {
        if let Some(guest) = self.guests.get_mut(&address) {
            guest.lines = guest.lines.saturating_sub(1);
            self.lines = self.lines.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs.iter().map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap())).collect::<HeaderMap>()
    }

    #[test]
    fn tek_21_other_sites_are_refused() {
        let same = |origin: &str, host: &str| is_same_site(&headers(&[("origin", origin), ("host", host)]));
        assert!(same("https://main.contoh", "main.contoh") && same("https://MAIN.contoh", "main.contoh:443"));
        assert!(same("http://localhost:5173", "localhost:5173"));
        assert!(!same("https://jahat.contoh", "main.contoh") && !same("null", "main.contoh"));
        assert!(!same("https://main.contoh.jahat", "main.contoh") && !same("http://localhost:1", "localhost:5173"));
        assert!(is_same_site(&headers(&[("host", "main.contoh")])));
    }

    #[test]
    fn tek_21_one_address_cannot_take_every_line() {
        let [a, b]: [IpAddr; 2] = ["10.0.0.1", "10.0.0.2"].map(|text| text.parse().unwrap());
        let mut gate = Gate::default();
        assert_eq!((0..100).filter(|_| gate.open(a, 0)).count(), 64);
        assert!(gate.open(b, 0));
        gate.close(a);
        assert!(gate.open(a, 0) && !gate.open(a, 0));
        assert_eq!((0..100).filter(|_| gate.may_enter(a, 0)).count(), 40);
        assert!(gate.may_enter(b, 0) && gate.may_enter(a, 60_000));
    }

    #[test]
    fn tek_21_rooms_are_counted_even_without_a_connection() {
        let [a, b]: [IpAddr; 2] = ["10.0.0.1", "10.0.0.2"].map(|text| text.parse().unwrap());
        let mut gate = Gate::default();
        assert!(gate.open(a, 0) && gate.open(b, 0));
        assert_eq!((0..100).filter(|_| gate.open_room(a)).count(), 16);
        gate.close(a);
        for number in 0..=REMEMBERED as u32 + 1 {
            let guest = IpAddr::from((0x0b00_0000 + number).to_be_bytes());
            assert!(gate.open(guest, 0));
            gate.close(guest);
        }
        assert!(gate.open(a, 0) && !gate.open_room(a), "ruangnya masih ada walau pembuatnya pergi");
        gate.close_room(a);
        assert!(gate.open_room(a) && gate.open_room(b));
    }

    #[test]
    fn tek_21_the_address_comes_from_the_proxy() {
        let peer = "172.18.0.2".parse().unwrap();
        let from = |pairs: &[(&'static str, &str)]| address(&headers(pairs), peer).to_string();
        assert_eq!(from(&[("x-forwarded-for", "1.2.3.4, 10.0.0.1")]), "1.2.3.4");
        assert_eq!(from(&[("cf-connecting-ip", "5.6.7.8"), ("x-forwarded-for", "1.2.3.4")]), "5.6.7.8");
        assert_eq!(from(&[("x-forwarded-for", "bukan alamat")]), "172.18.0.2");
        // Satu pelanggan IPv6 memegang seluruh /64, jadi alamat di dalamnya dihitung satu.
        assert_eq!(from(&[("cf-connecting-ip", "2001:db8:1:2:aaaa:bbbb:cccc:dddd")]), "2001:db8:1:2::");
        assert_eq!(from(&[("x-forwarded-for", "::ffff:1.2.3.4")]), "1.2.3.4");
    }
}
