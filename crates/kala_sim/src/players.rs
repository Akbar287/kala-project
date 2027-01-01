//! Keadaan tiap pemain.

use crate::ai::Future;
use crate::hash::Hasher;
use crate::heroes::Fallen;
use crate::rules::Special;
use crate::tables::{Fighter, POWERS, Perks, Tables};
use kala_data::{Cost, Policy, Resource, UnitClass};
use serde::{Deserialize, Serialize};

/// Stok disimpan dalam 1/60.000 satuan, supaya hasil per detik selalu bilangan bulat.
pub(crate) const STOCK_UNIT: i64 = 60_000;
/// Harga pasar awal, dalam seperseratus persen (`EKO-9`).
pub(crate) const BASE_PRICE: i32 = 10_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    /// Tempat bangsanya di data laga, atau `None` untuk bangsa umum.
    pub(crate) nation: Option<u8>,
    pub(crate) stock: [i64; Resource::COUNT],
    /// Pemasukan per menit sebelum dan sesudah batas niaga, untuk ditampilkan.
    pub(crate) raw_income: [i32; Resource::COUNT],
    pub(crate) income: [i32; Resource::COUNT],
    pub(crate) age: u8,
    /// Tick naik zaman yang terakhir, atau 0 kalau belum pernah (`ZMN-3`).
    pub(crate) aged: u32,
    /// Riset yang dimiliki, satu bit per nomor riset.
    pub(crate) techs: u32,
    /// Barang langka yang sedang dikumpulkan, satu bit per jenis (`EKO-11`).
    pub(crate) goods: u16,
    /// Zaman lini unit yang dilatih tiap kelas, atau 0 kalau kelasnya belum terbuka (`ZMN-2`).
    pub(crate) lines: [u8; UnitClass::COUNT],
    pub(crate) prices: [i32; Resource::COUNT],
    pub(crate) defeated: bool,
    /// Kebijakan nasional, dan tick saat boleh diganti lagi (`EKO-8`).
    pub(crate) policy: Option<Policy>,
    pub(crate) policy_until: u32,
    /// Tick kehilangan kota yang terakhir, atau 0.
    pub(crate) bereft: u32,
    /// Jenis bangunan yang pernah dipesan, dan yang dihancurkan lawan dan belum diganti, satu bit per
    /// jenis.
    pub(crate) built: u64,
    pub(crate) razed: u64,
    /// Seluruh peta terlihat sampai tick ini.
    pub(crate) glimpse: u32,
    /// Faktor tiap kekuatan bangsanya sekarang, dan apakah landmark-nya berdiri. Dihitung tiap detik.
    pub(crate) gains: [u8; POWERS],
    pub(crate) landmark: bool,
    /// Kelompok hutan utuh di wilayahnya, dan tambahan pengaruh dari diplomatnya, persen.
    pub(crate) groves: u8,
    pub(crate) sway_up: i16,
    /// Riset lebih cepat berkat cendekianya, persen.
    pub(crate) lore: i16,
    /// Tokoh yang menunggu kembali.
    pub(crate) fallen: Vec<Fallen>,
    /// Komputasi dan program (§6).
    pub(crate) future: Future,
    /// Aturan khusus bangsanya (§7.7).
    pub(crate) special: Special,
    /// Tambahan pemasukan dalam persen, untuk bot Sangat Sulit (§9).
    pub(crate) extra: u8,
    // Diturunkan dari keadaan lain, jadi tidak ikut di-hash.
    pub(crate) fighters: Vec<Fighter>,
    pub(crate) workers: i32,
    pub(crate) population: i32,
    pub(crate) population_cap: i32,
}

impl Player {
    pub(crate) fn new(tables: &Tables, nation: Option<u8>) -> Self {
        Self {
            nation,
            stock: [0; Resource::COUNT],
            raw_income: [0; Resource::COUNT],
            income: [0; Resource::COUNT],
            age: 1,
            aged: 0,
            techs: 0,
            goods: 0,
            lines: [0; UnitClass::COUNT],
            prices: [BASE_PRICE; Resource::COUNT],
            defeated: false,
            policy: None,
            policy_until: 0,
            bereft: 0,
            built: 0,
            razed: 0,
            glimpse: 0,
            gains: [0; POWERS],
            landmark: false,
            groves: 0,
            sway_up: 0,
            lore: 0,
            fallen: Vec::new(),
            future: Future::default(),
            special: Special::default(),
            extra: 0,
            fighters: tables.fighters(Perks::default()),
            workers: 0,
            population: 0,
            population_cap: 0,
        }
    }

    #[must_use]
    pub const fn age(&self) -> u8 {
        self.age
    }

    /// Stok dalam satuan utuh.
    #[must_use]
    pub fn stock(&self) -> [i32; Resource::COUNT] {
        self.stock.map(|amount| (amount / STOCK_UNIT) as i32)
    }

    /// Pemasukan per menit setelah batas niaga.
    #[must_use]
    pub const fn income(&self) -> [i32; Resource::COUNT] {
        self.income
    }

    #[must_use]
    pub const fn raw_income(&self) -> [i32; Resource::COUNT] {
        self.raw_income
    }

    #[must_use]
    pub const fn population(&self) -> (i32, i32) {
        (self.population, self.population_cap)
    }

    #[must_use]
    pub const fn workers(&self) -> i32 {
        self.workers
    }

    #[must_use]
    pub const fn is_defeated(&self) -> bool {
        self.defeated
    }

    #[must_use]
    pub const fn policy(&self) -> Option<Policy> {
        self.policy
    }

    #[must_use]
    pub const fn knows(&self, tech: usize) -> bool {
        self.techs & (1 << tech) != 0
    }

    /// Memegang barang langka ini.
    #[must_use]
    pub const fn has_good(&self, good: usize) -> bool {
        self.goods & (1 << good) != 0
    }

    /// Semua yang memberi bonus.
    pub(crate) const fn perks(&self) -> Perks {
        Perks {
            techs: self.techs,
            goods: self.goods,
            nation: self.nation,
            age: self.age,
            gains: self.gains,
            landmark: self.landmark,
            programs: self.future.active,
            growth: self.future.growth,
            autonomy: self.future.autonomy,
            friends: self.special.friends,
        }
    }

    /// Komputasi yang terpakai dan yang tersedia (`ZAI-1`).
    #[must_use]
    pub const fn compute(&self) -> [i32; 2] {
        [self.future.used, self.future.compute]
    }

    #[must_use]
    pub const fn line(&self, class: UnitClass) -> u8 {
        self.lines[class as usize]
    }

    #[must_use]
    pub const fn prices(&self) -> [i32; Resource::COUNT] {
        self.prices
    }

    pub(crate) fn can_pay(&self, cost: &Cost) -> bool {
        self.stock.iter().zip(cost.amounts()).all(|(have, need)| *have >= i64::from(need) * STOCK_UNIT)
    }

    pub(crate) fn pay(&mut self, cost: &Cost) -> bool {
        let enough = self.can_pay(cost);
        if enough {
            for (have, need) in self.stock.iter_mut().zip(cost.amounts()) {
                *have -= i64::from(need) * STOCK_UNIT;
            }
        }
        enough
    }

    pub(crate) fn receive(&mut self, cost: &Cost) {
        for (have, extra) in self.stock.iter_mut().zip(cost.amounts()) {
            *have += i64::from(extra) * STOCK_UNIT;
        }
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        self.stock.iter().for_each(|value| hasher.wide(value.cast_unsigned()));
        self.prices.iter().for_each(|value| hasher.word(value.cast_unsigned()));
        self.lines.iter().for_each(|value| hasher.word(u32::from(*value)));
        hasher.word(u32::from(self.age) | (u32::from(self.defeated) << 8));
        hasher.word(self.aged);
        hasher.word(self.techs);
        hasher.word(self.goods.into());
        hasher.word(self.policy.map_or(0, |policy| policy as u32 + 1));
        hasher.word(self.policy_until);
        if self.nation.is_some() {
            [self.bereft, self.glimpse].into_iter().for_each(|word| hasher.word(word));
            [self.built, self.razed].into_iter().for_each(|word| hasher.wide(word));
            hasher.word(u32::from(self.landmark) | u32::from(self.groves) << 8);
            hasher.word(i32::from(self.sway_up).cast_unsigned());
            self.gains.iter().for_each(|gain| hasher.word((*gain).into()));
        }
        self.future.hash_into(hasher);
        self.special.hash_into(hasher);
        if self.extra > 0 {
            hasher.word(self.extra.into());
        }
    }
}
