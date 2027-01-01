//! `DualSpecialization`: ibu kota boleh punya dua spesialisasi, dan keduanya bernilai penuh (`EKO-7`).

use crate::World;
use kala_data::{Focus, RuleId};

impl World {
    /// Kota ini boleh punya dua spesialisasi.
    pub(crate) fn has_two_trades(&self, city: usize) -> bool {
        let owner = self.buildings.owner[city];
        self.follows(owner, RuleId::DualSpecialization) && self.capital(owner) == Some(city)
    }

    /// Spesialisasi kota ini dan tick mulai berlakunya.
    pub(crate) fn focuses(&self, city: usize) -> [Option<(Focus, u32)>; 2] {
        let first = self.buildings.focus[city].map(|focus| (focus, self.buildings.focus_from[city]));
        // Kota yang direbut kehilangan yang kedua.
        let second = self.buildings.twin[city].filter(|_| self.has_two_trades(city));
        [first, second.map(|focus| (focus, self.buildings.twin_from[city]))]
    }

    /// Pilihan baru untuk kota seperti ini: mengisi tempat yang kosong, lalu menggantikan yang paling lama.
    /// Jawabannya `true` kalau tempat kedua yang dipakai.
    pub(crate) fn takes_second(&self, city: usize) -> bool {
        match self.focuses(city) {
            [Some(_), None] => self.has_two_trades(city),
            [Some((_, first)), Some((_, second))] => second < first,
            _ => false,
        }
    }
}
