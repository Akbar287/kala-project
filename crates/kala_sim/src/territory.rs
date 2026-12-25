//! Wilayah kota (`EKO-16`, `EKO-17`). Peta ini diturunkan dari kota dan zaman pemiliknya, jadi tidak
//! ikut di-hash, dan hanya dihitung ulang saat salah satunya berubah.

use crate::avoid::length;
use crate::world::World;
use kala_data::{BuildingKind, TILE};

/// Petak yang tidak dikuasai kota mana pun.
const NO_CITY: u16 = u16::MAX;

#[derive(Debug, Clone, Default)]
pub(crate) struct Territory {
    /// Baris Balai Kota pemilik tiap petak. Kosong sebelum ada kota.
    cities: Vec<u16>,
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
        towns.sort_by_key(|row| (self.buildings.founded[*row], *row));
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
        self.territory.cities = cells;
    }

    /// Kota yang sudah berdiri. Kota yang jatuh tetap berwilayah sampai direbut.
    pub(crate) fn is_city(&self, row: usize) -> bool {
        self.buildings.kind[row] == BuildingKind::TownCenter && self.buildings.done[row]
    }

    /// Radius wilayah satu kota dalam petak: bertambah tiap zaman dan oleh bangunan budaya di dekatnya.
    pub(crate) fn city_radius(&self, city: usize) -> i32 {
        let rules = &self.tables.data.rules;
        let owner = self.buildings.owner[city];
        let age = i32::from(self.players[usize::from(owner)].age);
        let halls =
            self.buildings.rows().filter(|row| self.buildings.owner[*row] == owner && self.buildings.done[*row]);
        let wider = halls
            .map(|row| (self.tables.building(self.buildings.kind[row]).territory, row))
            .filter(|(extra, row)| *extra > 0 && self.nearest_city(owner, *row) == Some(city))
            .map(|(extra, _)| extra);
        rules.territory_radius + rules.territory_per_age * (age - 1) + wider.max().unwrap_or(0)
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
    fn cities_under(&self, (x, y): (i32, i32), size: u8) -> impl Iterator<Item = usize> + '_ {
        let (first, last) = ((i32::from(size) - 1) / 2, i32::from(size) / 2);
        let cells = (first..=last).flat_map(move |dy| (first..=last).map(move |dx| (x + dx, y + dy)));
        cells.filter_map(|(x, y)| self.city_at((x * TILE + TILE / 2, y * TILE + TILE / 2)))
    }

    /// Tapak ini ada di wilayah pemain (`EKO-16`).
    pub(crate) fn is_home_ground(&self, owner: u8, corner: (i32, i32), size: u8) -> bool {
        self.cities_under(corner, size).any(|city| self.buildings.owner[city] == owner)
    }

    /// Kota tempat bangunan ini berada, kalau ada di wilayah pemiliknya sendiri.
    pub(crate) fn city_of(&self, row: usize) -> Option<usize> {
        let owner = self.buildings.owner[row];
        self.cities_under((self.buildings.x[row], self.buildings.y[row]), self.buildings.size[row])
            .find(|city| self.buildings.owner[*city] == owner)
    }

    /// Pemilik tiap petak ditambah satu, atau 0. Untuk tampilan.
    pub(crate) fn owners(&self) -> impl Iterator<Item = u8> + '_ {
        let owner = |city: &u16| self.buildings.owner.get(usize::from(*city)).map_or(0, |owner| owner + 1);
        self.territory.cities.iter().map(owner)
    }

    /// Jumlah kota pemain ini, termasuk yang sedang dibangun.
    #[must_use]
    pub fn city_count(&self, owner: u8) -> i32 {
        let own = self
            .buildings
            .rows()
            .filter(|row| self.buildings.owner[*row] == owner && self.buildings.kind[*row] == BuildingKind::TownCenter);
        own.count() as i32
    }

    /// Kota yang boleh dimiliki di zaman ini, tidak termasuk yang direbut (§3.4).
    #[must_use]
    pub fn city_limit(&self, player: u8) -> i32 {
        self.tables.data.age(self.players[usize::from(player)].age).city_limit
    }

    /// Kota baru: jumlahnya belum penuh, bukan di wilayah orang lain, dan tidak berimpitan dengan kota
    /// mana pun.
    pub(crate) fn may_settle(&self, owner: u8, corner: (i32, i32), size: u8) -> bool {
        let spacing = self.tables.data.rules.city_spacing * TILE;
        let half = i32::from(size) * TILE / 2;
        let (x, y) = (corner.0 * TILE + half, corner.1 * TILE + half);
        let clear = |row: usize| {
            let shape = self.buildings.shape_of(row);
            self.buildings.kind[row] != BuildingKind::TownCenter || length(shape.x - x, shape.y - y) >= spacing
        };
        self.city_count(owner) < self.city_limit(owner)
            && self.cities_under(corner, size).all(|city| self.buildings.owner[city] == owner)
            && self.buildings.rows().all(clear)
    }
}
