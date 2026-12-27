//! Pembatas laju dan pengukur jeda satu sambungan.

/// Ember yang terisi terus: boleh `size` sekaligus, lalu `size` tiap `per` milidetik.
#[derive(Debug, Clone)]
pub struct Bucket {
    size: u64,
    per: u64,
    /// Isi ember dikali `per`, supaya tidak ada pecahan.
    level: u64,
    at: u64,
}

impl Bucket {
    #[must_use]
    pub const fn new(size: u32, per: u64, now: u64) -> Self {
        let size = size as u64;
        Self { size, per, level: size * per, at: now }
    }

    /// Mengambil satu. Salah kalau embernya kosong.
    pub fn take(&mut self, now: u64) -> bool {
        let passed = now.saturating_sub(self.at).min(self.per);
        self.at = self.at.max(now);
        self.level = (self.level + passed * self.size).min(self.size * self.per);
        let enough = self.level >= self.per;
        if enough {
            self.level -= self.per;
        }
        enough
    }
}

/// Jeda bolak-balik satu pemain, dihaluskan seperti di TCP.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lag {
    /// Rata-rata dan simpangannya, dalam milidetik.
    mean: u64,
    spread: u64,
}

impl Lag {
    /// Yang lebih lama dari ini bukan lagi soal jeda.
    const LONGEST: u64 = 5000;

    pub fn note(&mut self, round_trip: u64) {
        let time = round_trip.min(Self::LONGEST);
        if self.mean == 0 {
            (self.mean, self.spread) = (time.max(1), time / 4);
            return;
        }
        self.spread = (3 * self.spread + self.mean.abs_diff(time)) / 4;
        self.mean = ((7 * self.mean + time) / 8).max(1);
    }

    /// Paling lama satu pesan sampai ke pemain ini, kira-kira.
    #[must_use]
    pub const fn one_way(self) -> u64 {
        self.mean / 2 + 2 * self.spread
    }
}
