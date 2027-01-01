//! Keadaan aturan khusus tiap pemain (§7.7). Yang tidak pernah memakainya tidak mengubah hash.

use crate::hash::Hasher;
use serde::{Deserialize, Serialize};

/// Hasil kota yang jatuh dan masih mengalir (`DigitalNation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Echo {
    pub until: u32,
    /// Pengetahuan per detik, dalam satuan stok.
    pub knowledge: i64,
    pub compute: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Special {
    /// Zaman yang riset gratisnya sudah dipakai (`FreeFirstTech`).
    pub gift: u8,
    /// Bangsa sekutu yang objek khasnya ikut terasa, nomornya ditambah satu (`SharedGoods`).
    pub friends: [u8; 2],
    /// Isi dana abadi, dalam satuan stok (`SovereignFund`).
    pub fund: i64,
    pub echoes: Vec<Echo>,
}

impl Special {
    pub fn hash_into(&self, hasher: &mut Hasher) {
        if *self == Self::default() {
            return;
        }
        let [first, second] = self.friends.map(u32::from);
        hasher.word(1 << 31 | second << 16 | first << 8 | u32::from(self.gift));
        hasher.wide(self.fund.cast_unsigned());
        for echo in &self.echoes {
            hasher.word(echo.until);
            hasher.wide(echo.knowledge.cast_unsigned());
            hasher.word(echo.compute.cast_unsigned());
        }
    }
}
