//! Pembuat peta (`PETA-1` sampai `PETA-4`). Semua bilangan bulat, jadi seed yang sama selalu
//! menghasilkan peta yang sama.
//!
//! Peta dibuat simetris putar: satu bagian diacak, lalu disalin untuk pemain lain. Karena itu tidak
//! ada titik awal yang lebih untung.

use crate::{Map, Pcg32};
use kala_data::{BuildingKind, Deposit, GameData, MapKind, Neutral, Terrain};

/// Delapan arah mata angin, per seribu. Empat yang pertama saling berputar 90 derajat, begitu juga
/// empat yang terakhir.
const DIRECTIONS: [(i32, i32); 8] =
    [(707, 707), (-707, 707), (-707, -707), (707, -707), (1000, 0), (0, 1000), (-1000, 0), (0, -1000)];

/// Radius `PETA-4`. Deposit netral berada di luarnya.
const FAIR_RADIUS: i32 = 25;
/// Jarak lahan tepi sungai dari air (§4.4).
const BANK: i32 = 3;
const ATTEMPTS: u32 = 30;

pub(crate) const fn direction(index: usize) -> (i32, i32) {
    DIRECTIONS[index % DIRECTIONS.len()]
}

/// Peta jadi dan petak sudut Balai Kota tiap pemain.
#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub map: Map,
    pub starts: Vec<(i32, i32)>,
}

/// Putaran 90 derajat sebanyak `turns` untuk kotak bersisi `size` di peta bersisi `side`.
const fn rotate((x, y): (i32, i32), turns: usize, side: i32, size: i32) -> (i32, i32) {
    let far = side - size;
    match turns % 4 {
        0 => (x, y),
        1 => (far - y, x),
        2 => (far - x, far - y),
        _ => (y, far - x),
    }
}

pub(crate) fn generate(data: &GameData, seed: u64, size: usize, kind: usize, players: u8) -> Layout {
    let size = &data.map_sizes[size.min(data.map_sizes.len() - 1)];
    let kind = &data.map_kinds[kind.min(data.map_kinds.len() - 1)];
    let players = usize::from(players.clamp(2, size.players.max(2)));
    let mut rng = Pcg32::new(seed, 2);
    // Percobaan terakhir tanpa danau, jadi semua titik awal pasti terhubung.
    let attempts = (0..ATTEMPTS).find_map(|attempt| {
        let builder = Builder::new(data, kind, size.size, players, &mut rng);
        builder.build(attempt + 1 == ATTEMPTS, &mut rng)
    });
    attempts.expect("peta tanpa danau selalu terhubung")
}

struct Builder<'a> {
    data: &'a GameData,
    kind: &'a MapKind,
    map: Map,
    side: i32,
    /// Putaran yang membentuk satu kelompok pemain.
    turns: &'static [usize],
    /// Titik awal semua tempat, termasuk yang tidak dipakai pemain.
    corners: Vec<(i32, i32)>,
    players: usize,
    town: i32,
}

impl<'a> Builder<'a> {
    fn new(data: &'a GameData, kind: &'a MapKind, size: u16, players: usize, rng: &mut Pcg32) -> Self {
        let side = i32::from(size);
        let town = data.building(BuildingKind::TownCenter).map_or(4, |def| i32::from(def.size));
        let turns: &[usize] = if players == 2 { &[0, 2] } else { &[0, 1, 2, 3] };
        let bases: Vec<usize> = match players {
            2 => vec![rng.below(8) as usize],
            3 | 4 => vec![rng.below(2) as usize * 4],
            _ => vec![0, 4],
        };
        let reach = side / 2 * kind.start_distance / 1000;
        let corner = |base: usize| {
            let (dx, dy) = direction(base);
            let at = |way: i32| (side - town) / 2 + way * reach / 1000;
            (at(dx), at(dy))
        };
        let corners =
            bases.iter().flat_map(|base| turns.iter().map(|turn| rotate(corner(*base), *turn, side, town))).collect();
        Self { data, kind, map: Map::grassland(data, size), side, turns, corners, players, town }
    }

    fn build(mut self, dry: bool, rng: &mut Pcg32) -> Option<Layout> {
        self.place_clusters(rng);
        for neutral in &self.kind.neutral {
            if !(dry && matches!(neutral, Neutral::Ground { terrain: Terrain::Shallow | Terrain::Deep, .. })) {
                self.scatter(neutral, rng);
            }
        }
        self.wet_banks();
        let start = self.beside(self.corners[0])?;
        self.map.close_pockets(start);
        let connected =
            self.corners.iter().all(|corner| self.beside(*corner).is_some_and(|cell| self.map.is_free(cell)));
        // Pemain pertama tidak selalu mulai di sudut yang sama.
        let shift = rng.below(self.corners.len() as u32) as usize;
        self.corners.rotate_left(shift);
        self.corners.truncate(self.players);
        connected.then_some(Layout { map: self.map, starts: self.corners })
    }

    /// Petak di bawah Balai Kota, tempat pekerja pertama berdiri.
    fn beside(&self, (x, y): (i32, i32)) -> Option<u32> {
        self.map.cell(x + self.town / 2, y + self.town)
    }

    /// Jarak kuadrat ke Balai Kota terdekat.
    fn town_distance(&self, (x, y): (i32, i32)) -> i32 {
        let half = self.town / 2;
        let gaps = self.corners.iter().map(|corner| (corner.0 + half - x).pow(2) + (corner.1 + half - y).pow(2));
        gaps.min().unwrap_or(i32::MAX)
    }

    fn is_plain(&self, (x, y): (i32, i32)) -> bool {
        self.map
            .cell(x, y)
            .is_some_and(|cell| self.map.terrain_at(cell) == Terrain::Grass && self.map.deposit_at(cell).is_none())
    }

    /// Gumpalan `count` petak yang tumbuh acak dari `center` di petak yang diterima `fits`.
    fn blob(center: (i32, i32), count: usize, rng: &mut Pcg32, fits: impl Fn((i32, i32)) -> bool) -> Vec<(i32, i32)> {
        let mut cells = Vec::with_capacity(count);
        if fits(center) {
            cells.push(center);
        }
        let mut misses = 0;
        while !cells.is_empty() && cells.len() < count && misses < 4000 {
            let (x, y) = cells[rng.below(cells.len() as u32) as usize];
            let (dx, dy) = [(1, 0), (-1, 0), (0, 1), (0, -1)][rng.below(4) as usize];
            let next = (x + dx, y + dy);
            if fits(next) && !cells.contains(&next) {
                cells.push(next);
            } else {
                misses += 1;
            }
        }
        cells
    }

    fn put_deposit(&mut self, cell: (i32, i32), deposit: Deposit) {
        let Some(cell) = self.map.cell(cell.0, cell.1) else { return };
        let amount = self.data.deposit(deposit).map_or(0, |def| def.amount) as u16;
        if deposit == Deposit::Forest {
            self.map.set_terrain(cell, Terrain::Forest);
        }
        self.map.set_deposit(cell, Some(deposit), amount);
    }

    /// Deposit di dekat titik awal, sama untuk setiap pemain (`PETA-4`).
    fn place_clusters(&mut self, rng: &mut Pcg32) {
        let half = self.town / 2;
        let homes: Vec<(i32, i32)> = self.corners.clone();
        for group in homes.chunks(self.turns.len()) {
            let Some(home) = group.first() else { continue };
            let center = (home.0 + half, home.1 + half);
            let to_middle = (self.side / 2 - center.0, self.side / 2 - center.1);
            let length = crate::avoid::length(to_middle.0, to_middle.1).max(1);
            let ahead = (to_middle.0 * 1000 / length, to_middle.1 * 1000 / length);
            for cluster in &self.kind.clusters {
                let along = |ahead: i32, right: i32| (ahead * cluster.ahead + right * cluster.right) / 1000;
                let at = (center.0 + along(ahead.0, -ahead.1), center.1 + along(ahead.1, ahead.0));
                // Sisakan jalan dua petak di sekeliling Balai Kota.
                let clear = |cell: (i32, i32)| {
                    let near_town = (home.0 - 2..home.0 + self.town + 2).contains(&cell.0)
                        && (home.1 - 2..home.1 + self.town + 2).contains(&cell.1);
                    self.is_plain(cell) && !near_town
                };
                let center = Self::nearest_fit(at, &clear);
                let cells =
                    center.map(|center| Self::blob(center, cluster.cells.into(), rng, clear)).unwrap_or_default();
                for index in 0..group.len() {
                    for cell in &cells {
                        self.put_deposit(rotate(*cell, self.turns[index], self.side, 1), cluster.deposit);
                    }
                }
            }
        }
    }

    fn nearest_fit((x, y): (i32, i32), fits: &impl Fn((i32, i32)) -> bool) -> Option<(i32, i32)> {
        let square = (-6..=6).flat_map(|dy| (-6..=6).map(move |dx| (dx, dy)));
        let open = square.filter(|(dx, dy)| fits((x + dx, y + dy)));
        open.min_by_key(|(dx, dy)| (dx * dx + dy * dy, *dy, *dx)).map(|(dx, dy)| (x + dx, y + dy))
    }

    fn scatter(&mut self, neutral: &Neutral, rng: &mut Pcg32) {
        let (per_10k, (low, high), clear) = match neutral {
            Neutral::Ground { per_10k, cells, .. } => (*per_10k, *cells, self.kind.clear_radius),
            Neutral::Deposit { per_10k, cells, .. } => (*per_10k, *cells, self.kind.clear_radius.max(FAIR_RADIUS + 1)),
        };
        let copies = self.turns.len() as i32;
        for _ in 0..(per_10k * self.side * self.side / 10_000 / copies).max(1) {
            let side = self.side.cast_unsigned();
            let center = (rng.below(side).cast_signed(), rng.below(side).cast_signed());
            let count = low + rng.below(u32::from(high.max(low) - low) + 1) as u16;
            let far = |cell: (i32, i32)| self.is_plain(cell) && self.town_distance(cell) > clear * clear;
            let cells = Self::blob(center, count.into(), rng, far);
            for turn in self.turns {
                for cell in &cells {
                    let (x, y) = rotate(*cell, *turn, self.side, 1);
                    match neutral {
                        Neutral::Deposit { deposit, .. } => self.put_deposit((x, y), *deposit),
                        Neutral::Ground { terrain, .. } => {
                            if let Some(cell) = self.map.cell(x, y).filter(|cell| self.map.deposit_at(*cell).is_none())
                            {
                                self.map.set_terrain(cell, *terrain);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Padang rumput sampai tiga petak dari air menjadi tepi sungai.
    fn wet_banks(&mut self) {
        let water = |terrain: Terrain| matches!(terrain, Terrain::Shallow | Terrain::Deep);
        let cells = self.map.cells() as u32;
        let near_water: Vec<u32> = (0..cells)
            .filter(|cell| self.map.terrain_at(*cell) == Terrain::Grass)
            .filter(|cell| self.map.disc(self.map.cell_xy(*cell), BANK).any(|near| water(self.map.terrain_at(near))))
            .collect();
        near_water.into_iter().for_each(|cell| self.map.set_terrain(cell, Terrain::Riverbank));
    }
}
