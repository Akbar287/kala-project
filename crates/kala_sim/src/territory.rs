//! Wilayah kota (`EKO-16`, `EKO-17`). Peta ini diturunkan dari kota dan zaman pemiliknya, jadi tidak
//! ikut di-hash, dan hanya dihitung ulang saat salah satunya berubah.

use crate::avoid::length;
use crate::tables::times;
use crate::world::World;
use kala_data::{BuildingKind, Effect, TILE, Travel, sort_by_key};
use serde::{Deserialize, Serialize};

/// Petak yang tidak dikuasai kota mana pun.
const NO_CITY: u16 = u16::MAX;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Territory {
    /// Baris Balai Kota pemilik tiap petak. Kosong sebelum ada kota.
    cities: Vec<u16>,
    /// Petak yang bisa dipijak di wilayah tiap kota, menurut baris Balai Kotanya, dan di seluruh peta.
    ground: Vec<u32>,
    all: u32,
}

/// Keunggulan suplai satu pemain.
#[derive(Clone, Copy)]
struct Supplies {
    /// Tambahan radius.
    percent: i32,
    /// Detik tambahan sebelum atrisi mulai.
    grace: i32,
    everywhere: bool,
}

impl World {
    /// Menghitung ulang semua batas. Petak menjadi milik kota yang pengaruhnya paling besar di sana,
    /// yaitu sisa radiusnya setelah dikurangi jarak. Seri dimenangkan kota yang lebih tua.
    pub(crate) fn redraw_borders(&mut self) {
        let size = i32::from(self.map.size());
        let mut cells = std::mem::take(&mut self.territory.cities);
        cells.clear();
        cells.resize(self.map.cells(), NO_CITY);
        let mut best = vec![0; self.map.cells()];
        let towns = self.buildings.rows().filter(|row| self.is_city(*row));
        let mut towns: Vec<usize> = towns.collect();
        sort_by_key(&mut towns, |row| (self.buildings.founded[*row], *row));
        for city in towns {
            let Ok(number) = u16::try_from(city) else { continue };
            let shape = self.buildings.shape_of(city);
            let reach = self.city_radius(city) * TILE;
            let range = |center: i32| ((center - reach) / TILE).max(0)..((center + reach) / TILE + 1).min(size);
            for y in range(shape.y) {
                for x in range(shape.x) {
                    let away = (x * TILE + TILE / 2 - shape.x, y * TILE + TILE / 2 - shape.y);
                    // Ditambah satu, jadi petak tepat di batas masih dimiliki.
                    let influence = reach - length(away.0, away.1) + 1;
                    let cell = (y * size + x) as usize;
                    if influence > best[cell] {
                        (best[cell], cells[cell]) = (influence, number);
                    }
                }
            }
        }
        let mut ground = std::mem::take(&mut self.territory.ground);
        ground.clear();
        ground.resize(self.buildings.len(), 0);
        self.territory.all = 0;
        for (_, city) in cells.iter().enumerate().filter(|(cell, _)| self.map.is_ground(*cell as u32)) {
            self.territory.all += 1;
            if let Some(count) = ground.get_mut(usize::from(*city)) {
                *count += 1;
            }
        }
        (self.territory.cities, self.territory.ground) = (cells, ground);
    }

    /// Petak yang bisa dipijak di wilayah pemain ini, dan di seluruh peta (`PETA-6`).
    pub(crate) fn land_of(&self, player: u8) -> (u64, u64) {
        let own = self.cities(player).filter_map(|city| self.territory.ground.get(city));
        (own.map(|count| u64::from(*count)).sum(), self.territory.all.into())
    }

    /// Kota yang sudah berdiri. Kota yang jatuh tetap berwilayah sampai direbut.
    pub(crate) fn is_city(&self, row: usize) -> bool {
        self.buildings.kind[row] == BuildingKind::TownCenter && self.buildings.done[row]
    }

    /// Radius wilayah satu kota dalam petak: bertambah tiap zaman dan oleh bangunan budaya di dekatnya.
    pub(crate) fn city_radius(&self, city: usize) -> i32 {
        let rules = &self.tables.data.rules;
        let owner = self.buildings.owner[city];
        if owner == self.neutral() {
            return rules.towns.radius;
        }
        let age = i32::from(self.players[usize::from(owner)].age);
        let halls =
            self.buildings.rows().filter(|row| self.buildings.owner[*row] == owner && self.buildings.done[*row]);
        // Landmark yang direbut tidak memperluas wilayah siapa pun (`EKO-20`).
        let halls = halls.filter(|row| !self.is_lasting(*row) || self.is_awake(*row));
        let wider = halls
            .map(|row| (self.def_of(row).territory, row))
            .filter(|(extra, row)| *extra > 0 && self.nearest_city(owner, *row) == Some(city))
            .map(|(extra, _)| extra);
        let radius = rules.territory_radius + rules.territory_per_age * (age - 1) + wider.max().unwrap_or(0);
        let percent = self.player_total(owner, |effect| match effect {
            Effect::Border { percent, .. } => *percent,
            _ => 0,
        });
        let flat = self.player_total(owner, |effect| match effect {
            Effect::Border { flat, .. } => *flat,
            _ => 0,
        });
        times(radius, 100 + percent) + flat
    }

    /// Kota sendiri yang paling dekat dengan bangunan ini.
    fn nearest_city(&self, owner: u8, building: usize) -> Option<usize> {
        let here = self.buildings.shape_of(building);
        self.cities(owner).min_by_key(|city| {
            let shape = self.buildings.shape_of(*city);
            (length(shape.x - here.x, shape.y - here.y), *city)
        })
    }

    /// Kota yang menguasai posisi ini.
    pub(crate) fn city_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        let cell = self.map.cell_at(x, y)?;
        self.territory.cities.get(cell as usize).filter(|city| **city != NO_CITY).map(|city| usize::from(*city))
    }

    /// Pemilik wilayah di posisi ini.
    pub(crate) fn land_owner(&self, at: (i32, i32)) -> Option<u8> {
        self.city_at(at).map(|city| self.buildings.owner[city])
    }

    /// Pemilik wilayah di petak ini.
    #[must_use]
    pub fn territory_at(&self, x: i32, y: i32) -> Option<u8> {
        self.land_owner((x * TILE + TILE / 2, y * TILE + TILE / 2))
    }

    /// Posisi ini ada di wilayah pemain.
    pub(crate) fn in_territory(&self, owner: u8, at: (i32, i32)) -> bool {
        self.land_owner(at) == Some(owner)
    }

    /// Kota yang menguasai tengah tapak ini. Tapak bersisi genap berpusat di antara empat petak, dan
    /// semuanya diperiksa supaya wilayah sama lebar ke segala arah.
    pub(crate) fn cities_under(&self, (x, y): (i32, i32), size: u8) -> impl Iterator<Item = usize> + '_ {
        let (first, last) = ((i32::from(size) - 1) / 2, i32::from(size) / 2);
        let cells = (first..=last).flat_map(move |dy| (first..=last).map(move |dx| (x + dx, y + dy)));
        cells.filter_map(|(x, y)| self.city_at((x * TILE + TILE / 2, y * TILE + TILE / 2)))
    }

    /// Tapak ini ada di wilayah pemain (`EKO-16`).
    pub(crate) fn is_home_ground(&self, owner: u8, corner: (i32, i32), size: u8) -> bool {
        self.cities_under(corner, size).any(|city| self.buildings.owner[city] == owner)
    }

    /// Tidak ada bagian tapak ini yang masuk wilayah orang lain.
    pub(crate) fn is_unclaimed(&self, owner: u8, corner: (i32, i32), size: u8) -> bool {
        self.cities_under(corner, size).all(|city| self.buildings.owner[city] == owner)
    }

    /// Kota tempat bangunan ini berada, kalau ada di wilayah pemiliknya sendiri.
    pub(crate) fn city_of(&self, row: usize) -> Option<usize> {
        let owner = self.buildings.owner[row];
        self.cities_under((self.buildings.x[row], self.buildings.y[row]), self.buildings.size[row])
            .find(|city| self.buildings.owner[*city] == owner)
    }

    /// Pemilik tiap petak ditambah satu, atau 0. Untuk tampilan.
    pub(crate) fn owners(&self) -> impl Iterator<Item = u8> + '_ {
        let owner = |city: &u16| self.buildings.owner.get(usize::from(*city)).map_or(0, |owner| self.shown(*owner) + 1);
        self.territory.cities.iter().map(owner)
    }

    /// Jumlah kota pemain ini, termasuk yang sedang dibangun.
    #[must_use]
    pub fn city_count(&self, owner: u8) -> i32 {
        let own = self
            .buildings
            .rows()
            .filter(|row| self.buildings.owner[*row] == owner && self.buildings.kind[*row] == BuildingKind::TownCenter);
        // Yang sedang dipasang lagi sudah terhitung sebagai bangunan.
        let town =
            |row: &usize| self.units.owner[*row] == owner && self.units.freight[*row] == BuildingKind::TownCenter as u8;
        let carts = if self.is_national() { self.units.rows().filter(town).count() } else { 0 };
        (own.count() + carts) as i32
    }

    /// Kota yang boleh dimiliki di zaman ini, tidak termasuk yang direbut (§3.4).
    #[must_use]
    pub fn city_limit(&self, player: u8) -> i32 {
        let state = &self.players[usize::from(player)];
        let limits = self.tables.effects(state.perks(), 0).filter_map(|(effect, _)| match effect {
            Effect::CityLimit { max } => Some(*max),
            _ => None,
        });
        limits.min().unwrap_or(i32::MAX).min(self.tables.data.age(state.age).city_limit)
    }

    /// Atrisi sekali per detik (`EKO-18`, §4.4): di wilayah musuh sejak zaman 3 pemiliknya, atau di gurun
    /// dan salju di luar wilayah sendiri. Suplai di dekatnya menghentikannya.
    pub(crate) fn wear_down(&mut self) {
        let supplies: Vec<_> = (0..self.players.len()).map(|player| self.supplies_of(player as u8)).collect();
        let mut supplied = std::mem::take(&mut self.supplied);
        supplied.clear();
        supplied.resize(self.map.cells(), 0);
        for row in self.units.rows_out() {
            let radius = self.tables.data.units[usize::from(self.units.kind[row])].supply;
            let radius = times(radius, 100 + supplies[usize::from(self.units.owner[row])].percent);
            let Some(cell) = self.map.cell_at(self.units.x[row], self.units.y[row]).filter(|_| radius > 0) else {
                continue;
            };
            let near: Vec<u32> = self.map.disc(self.map.cell_xy(cell), radius).collect();
            near.into_iter().for_each(|cell| supplied[cell as usize] |= 1_u16 << self.units.owner[row]);
        }
        if self.is_national() {
            for row in self.buildings.rows().filter(|row| self.buildings.done[*row] && self.def_of(*row).supply > 0) {
                let (shape, owner) = (self.buildings.shape_of(row), self.buildings.owner[row]);
                let radius = times(self.def_of(row).supply, 100 + supplies[usize::from(owner)].percent);
                let Some(cell) = self.map.cell_at(shape.x, shape.y) else { continue };
                let near = self.map.disc(self.map.cell_xy(cell), radius + shape.half / TILE);
                near.for_each(|cell| supplied[cell as usize] |= 1_u16 << owner);
            }
        }
        let rules = self.tables.data.rules.attrition.clone();
        for row in 0..self.units.len() {
            if !self.units.is_out(row) || self.units.hp[row] <= 0 || self.travel_of(row) != Travel::Land {
                continue;
            }
            let owner = self.units.owner[row];
            let here = (self.units.x[row], self.units.y[row]);
            let Some(cell) = self.map.cell_at(here.0, here.1) else { continue };
            let lord = self.land_owner(here);
            let hostile =
                lord.is_some_and(|lord| self.is_foe(owner, lord) && self.players[usize::from(lord)].age >= rules.age);
            let harsh = self.tables.data.terrain(self.map.terrain_at(cell)).map_or(0, |terrain| terrain.attrition);
            let harsh = if lord == Some(owner) { 0 } else { harsh };
            let angry = lord.filter(|_| hostile).map_or(0, |lord| self.harshness(row, lord));
            let loss = if hostile { times(rules.per_10k, (100 + angry).max(0)) } else { 0 }.max(harsh);
            let supply = supplies[usize::from(owner)];
            let safe = self.units.hardy[row] || supply.everywhere || owner == self.rogue();
            if loss == 0 || safe || supplied[cell as usize] & 1_u16 << owner != 0 {
                self.units.exposed[row] = 0;
                continue;
            }
            self.units.exposed[row] = self.units.exposed[row].saturating_add(1);
            let seconds = i64::from(self.units.exposed[row]) - i64::from(rules.grace_seconds + supply.grace);
            if seconds <= 0 {
                continue;
            }
            let full = i64::from(self.unit_max_hp(row)) * i64::from(loss);
            // Selisih dua pembagian, jadi jumlahnya tepat walaupun tiap detiknya tidak bulat.
            self.units.hp[row] -= (full * seconds / 10_000 - full * (seconds - 1) / 10_000) as i32;
            if self.units.hp[row] <= 0 {
                self.dying.push(row as u32);
            }
        }
        self.supplied = supplied;
    }

    fn supplies_of(&self, player: u8) -> Supplies {
        let read = |pick: fn(i32, i32, bool) -> i32| {
            self.player_total(player, |effect| match effect {
                Effect::Supply { percent, grace, everywhere } => pick(*percent, *grace, *everywhere),
                _ => 0,
            })
        };
        Supplies {
            percent: read(|percent, _, _| percent),
            grace: read(|_, grace, _| grace),
            everywhere: read(|_, _, everywhere| i32::from(everywhere)) > 0,
        }
    }

    /// Kota baru di sini tidak berimpitan dengan kota mana pun.
    /// Tidak ada kota sedekat `spacing` petak dari tapak ini.
    pub(crate) fn is_apart(&self, corner: (i32, i32), size: u8, spacing: i32) -> bool {
        let spacing = spacing * TILE;
        let half = i32::from(size) * TILE / 2;
        let (x, y) = (corner.0 * TILE + half, corner.1 * TILE + half);
        let clear = |row: usize| {
            let shape = self.buildings.shape_of(row);
            self.buildings.kind[row] != BuildingKind::TownCenter || length(shape.x - x, shape.y - y) >= spacing
        };
        self.buildings.rows().all(clear)
    }
}
