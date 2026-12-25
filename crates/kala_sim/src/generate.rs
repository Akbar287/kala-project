//! Pembuat peta (`PETA-1` sampai `PETA-4`). Semua bilangan bulat, jadi seed yang sama selalu
//! menghasilkan peta yang sama.
//!
//! Peta dibuat simetris putar: satu bagian diacak, lalu disalin untuk pemain lain. Karena itu tidak
//! ada titik awal yang lebih untung.

use crate::{Map, Pcg32};
use kala_data::{BuildingKind, Deposit, GameData, MapKind, Neutral, Relief, Terrain, Travel};

/// Delapan arah mata angin, per seribu. Empat yang pertama saling berputar 90 derajat, begitu juga
/// empat yang terakhir.
const DIRECTIONS: [(i32, i32); 8] =
    [(707, 707), (-707, 707), (-707, -707), (707, -707), (1000, 0), (0, 1000), (-1000, 0), (0, -1000)];

/// Seperempat putaran dalam langkah 22,5 derajat, per seribu.
const QUARTER: [(i32, i32); 4] = [(1000, 0), (924, 383), (707, 707), (383, 924)];
/// Sungai tidak lebih dekat dari ini ke Balai Kota.
const DRY_RADIUS: i32 = 15;
/// Kelokan sungai berganti arah tiap sekian petak.
const BEND_STEP: i32 = 14;
/// Luas daratan paling kecil di sekitar titik awal.
const HOME_AREA: u32 = 900;
/// Laut dalam ada paling jauh sejauh ini dari tiap kota di Kepulauan.
const OCEAN_RADIUS: i32 = 20;

/// Radius `PETA-4`. Deposit netral berada di luarnya.
const FAIR_RADIUS: i32 = 25;
/// Jarak lahan tepi sungai dari air (§4.4).
const BANK: i32 = 3;
const ATTEMPTS: u32 = 30;

pub(crate) const fn direction(index: usize) -> (i32, i32) {
    DIRECTIONS[index % DIRECTIONS.len()]
}

/// Arah mata angin ke-`step` dalam langkah 22,5 derajat.
fn heading(step: usize) -> (i32, i32) {
    let (x, y) = QUARTER[step % 4];
    match step / 4 % 4 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    }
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
    /// Arah titik awal pertama dalam langkah 22,5 derajat.
    facing: usize,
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
        let facing = if bases[0] < 4 { 2 + 4 * bases[0] } else { 4 * (bases[0] - 4) };
        let mut map = Map::grassland(data, size);
        if kind.ground != Terrain::Grass {
            (0..map.cells() as u32).for_each(|cell| map.set_terrain(cell, kind.ground));
        }
        Self { data, kind, map, side, turns, corners, players, town, facing }
    }

    fn build(mut self, dry: bool, rng: &mut Pcg32) -> Option<Layout> {
        self.shape_land(rng);
        self.settle_homes(rng);
        self.place_clusters(rng);
        for neutral in &self.kind.neutral {
            if !(dry && matches!(neutral, Neutral::Ground { terrain: Terrain::Shallow | Terrain::Deep, .. })) {
                self.scatter(neutral, rng);
            }
        }
        if self.kind.banks {
            self.wet_banks();
        }
        let connected = self.is_playable()?;
        // Pemain pertama tidak selalu mulai di sudut yang sama.
        let shift = rng.below(self.corners.len() as u32) as usize;
        self.corners.rotate_left(shift);
        self.corners.truncate(self.players);
        connected.then_some(Layout { map: self.map, starts: self.corners })
    }

    /// Semua titik awal bisa saling mencapai, atau di Kepulauan punya pulau yang cukup luas.
    fn is_playable(&mut self) -> Option<bool> {
        let start = self.beside(self.corners[0])?;
        if matches!(self.kind.relief, Relief::Land | Relief::Ridges { .. }) {
            self.map.close_pockets(start);
            return Some(
                self.corners.iter().all(|corner| self.beside(*corner).is_some_and(|cell| self.map.is_free(cell))),
            );
        }
        // Daratan yang terpisah tetap bisa dicapai kapal, jadi tidak ditutup.
        self.map.refresh_regions();
        if self.kind.is_overseas() && !self.join_seas() {
            return Some(false);
        }
        let lane = self.map.lane(Travel::Land);
        let homes = self.corners.iter().map(|corner| self.beside(*corner).map(|cell| lane.region(cell)));
        let homes: Vec<u16> = homes.collect::<Option<_>>()?;
        let roomy = homes.iter().all(|home| *home != crate::lane::NO_REGION && lane.area(*home) >= HOME_AREA);
        Some(roomy && (self.kind.is_overseas() || homes.iter().all(|home| *home == homes[0])))
    }

    /// Hanya laut terluas yang tetap dalam, supaya kapal besar tidak pernah terjebak di antara pulau.
    /// `false` kalau ada kota yang jauh dari laut itu.
    fn join_seas(&mut self) -> bool {
        let lane = self.map.lane(Travel::Ship);
        let deep = (0..self.map.cells() as u32).filter(|cell| self.map.terrain_at(*cell) == Terrain::Deep);
        let deep: Vec<u32> = deep.collect();
        let Some(ocean) = deep.iter().map(|cell| lane.region(*cell)).max_by_key(|region| lane.area(*region)) else {
            return false;
        };
        let (open, ponds): (Vec<u32>, Vec<u32>) = deep.into_iter().partition(|cell| lane.region(*cell) == ocean);
        ponds.into_iter().for_each(|cell| self.map.set_terrain(cell, Terrain::Shallow));
        self.map.refresh_regions();
        self.corners.iter().all(|(x, y)| {
            let near = |cell: &u32| {
                let (cx, cy) = self.map.cell_xy(*cell);
                (cx - x).pow(2) + (cy - y).pow(2) <= OCEAN_RADIUS * OCEAN_RADIUS
            };
            open.iter().any(near)
        })
    }

    /// Lahan subur di sekeliling tiap Balai Kota, bertepi tidak rata dan sama untuk satu kelompok pemain.
    fn settle_homes(&mut self, rng: &mut Pcg32) {
        let Some((terrain, radius)) = self.kind.home else { return };
        for group in self.corners.clone().chunks(self.turns.len()) {
            let Some(home) = group.first() else { continue };
            let town = (home.0 + self.town / 2, home.1 + self.town / 2);
            let mut discs = vec![(town, radius)];
            for step in 0..16 {
                let (dx, dy) = heading(step);
                let bump = rng.below(5).cast_signed();
                discs.push(((town.0 + dx * radius / 1000, town.1 + dy * radius / 1000), bump));
            }
            self.flood(discs.into_iter(), terrain, &[self.kind.ground]);
        }
    }

    /// Jumlah jalur air atau gunung di antara dua pemain bertetangga, dan arah masing-masing.
    fn divides(&self, branches: i32) -> impl Iterator<Item = (i32, i32)> + use<> {
        // Jarak antara dua titik awal bertetangga, dalam langkah 22,5 derajat.
        let sector = 16 / self.corners.len();
        let branches = (branches as usize).min(sector - 1);
        let facing = self.facing;
        (1..=branches).map(move |branch| heading(facing + sector * branch / (branches + 1)))
    }

    /// Bagian jalur di antara dua jarak dari tengah, per seribu setengah sisi peta.
    fn stretch(course: &[(i32, i32)], (from, to): (i32, i32), half: i32) -> &[(i32, i32)] {
        let at = |part: i32| ((part * half / 1000) as usize).min(course.len());
        course.get(at(from)..at(to)).unwrap_or_default()
    }

    fn shape_land(&mut self, rng: &mut Pcg32) {
        let ground = self.kind.ground;
        match self.kind.relief {
            Relief::Land => {}
            Relief::Islands { radius, shift, shelf } => {
                (0..self.map.cells() as u32).for_each(|cell| self.map.set_terrain(cell, Terrain::Deep));
                self.raise_islands(radius, shift, rng);
                self.shelve(shelf);
            }
            Relief::Rivers { lagoon, branches, half_width, deep, bend, fords } => {
                let half = self.side / 2;
                for way in self.divides(branches) {
                    let course = self.river_course(way, bend, rng);
                    let wide = |point: &(i32, i32)| (*point, half_width);
                    self.flood(course.iter().map(wide), Terrain::Shallow, &[ground]);
                    if deep > 0 {
                        self.flood(course.iter().map(|point| (*point, deep)), Terrain::Deep, &[Terrain::Shallow]);
                    }
                    for ford in fords {
                        let spots = Self::stretch(&course, ford, half).iter().map(|point| (*point, half_width + 1));
                        self.flood(spots, Terrain::Swamp, &[Terrain::Shallow, Terrain::Deep]);
                    }
                }
                let (middle, radius) = ((half, half), lagoon * half / 1000);
                if radius > 0 {
                    let water = [ground, Terrain::Shallow, Terrain::Swamp];
                    self.flood(std::iter::once((middle, radius)), Terrain::Shallow, &water);
                    self.flood(std::iter::once((middle, radius * 6 / 10)), Terrain::Deep, &[Terrain::Shallow]);
                }
            }
            Relief::Ridges { branches, half_width, bend, passes } => {
                for way in self.divides(branches) {
                    let course = self.river_course(way, bend, rng);
                    // Lebarnya berubah-ubah, supaya tidak terlihat seperti sungai kering.
                    let mut slopes = Vec::with_capacity(course.len());
                    for (step, point) in course.iter().enumerate() {
                        if step % 3 == 0 {
                            slopes.push((*point, half_width - 1 + rng.below(4).cast_signed()));
                        }
                    }
                    self.flood(slopes.into_iter(), Terrain::Mountain, &[ground]);
                    for pass in passes {
                        let gap = Self::stretch(&course, pass, self.side / 2).iter();
                        self.flood(gap.map(|point| (*point, half_width + 3)), ground, &[Terrain::Mountain]);
                    }
                }
            }
        }
    }

    /// Satu pulau per titik awal: satu lingkaran besar dengan tonjolan acak di sisi yang jauh dari
    /// pelabuhan, sama untuk semua pemain dalam satu kelompok.
    fn raise_islands(&mut self, radius: i32, shift: i32, rng: &mut Pcg32) {
        let homes = self.corners.clone();
        for group in homes.chunks(self.turns.len()) {
            let Some(home) = group.first() else { continue };
            let town = (home.0 + self.town / 2, home.1 + self.town / 2);
            let ahead = self.to_middle(town);
            let point = |forward: i32, right: i32| {
                let along = |ahead: i32, side: i32| (ahead * forward + side * right) / 1000;
                (town.0 + along(ahead.0, -ahead.1), town.1 + along(ahead.1, ahead.0))
            };
            let mut discs = vec![(point(0, -shift), radius)];
            for _ in 0..7 {
                let (forward, left) = heading(rng.below(9) as usize);
                let reach = radius - 2;
                let bump = 5 + rng.below(5).cast_signed();
                discs.push((point(forward * reach / 1000, -shift - left * reach / 1000), bump));
            }
            self.flood(discs.into_iter(), Terrain::Grass, &[Terrain::Deep]);
        }
    }

    /// Arah dari satu titik ke tengah peta, per seribu.
    fn to_middle(&self, (x, y): (i32, i32)) -> (i32, i32) {
        let way = (self.side / 2 - x, self.side / 2 - y);
        let length = crate::avoid::length(way.0, way.1).max(1);
        (way.0 * 1000 / length, way.1 * 1000 / length)
    }

    /// Titik-titik di sepanjang satu sungai, dari tengah peta sampai lewat tepinya.
    fn river_course(&self, way: (i32, i32), bend: i32, rng: &mut Pcg32) -> Vec<(i32, i32)> {
        let half = self.side / 2;
        let mut course = Vec::new();
        let (mut from, mut to) = (0, 0);
        for step in 0..half * 3 / 2 {
            if step % BEND_STEP == 0 {
                from = to;
                to = rng.below((2 * bend + 1).cast_unsigned()).cast_signed() - bend;
            }
            let aside = (from * (BEND_STEP - step % BEND_STEP) + to * (step % BEND_STEP)) / BEND_STEP;
            course.push((half + (way.0 * step - way.1 * aside) / 1000, half + (way.1 * step + way.0 * aside) / 1000));
        }
        course
    }

    /// Mengubah medan di dalam lingkaran-lingkaran ini, lalu menyalinnya untuk semua putaran. Hanya petak
    /// dengan medan di `over` yang berubah. Air dan gunung tidak pernah terlalu dekat dengan Balai Kota.
    fn flood(&mut self, discs: impl Iterator<Item = ((i32, i32), i32)>, terrain: Terrain, over: &[Terrain]) {
        let home = self.kind.home.is_some_and(|(home, _)| home == terrain);
        let dry = home || terrain == Terrain::Grass || terrain == self.kind.ground;
        for (center, radius) in discs {
            for dy in -radius..=radius {
                let half = (radius * radius - dy * dy).unsigned_abs().isqrt().cast_signed();
                for dx in -half..=half {
                    let at = (center.0 + dx, center.1 + dy);
                    if !dry && self.town_distance(at) <= DRY_RADIUS * DRY_RADIUS {
                        continue;
                    }
                    for turn in self.turns {
                        let (x, y) = rotate(at, *turn, self.side, 1);
                        let cell = self.map.cell(x, y).filter(|cell| over.contains(&self.map.terrain_at(*cell)));
                        if let Some(cell) = cell {
                            self.map.set_terrain(cell, terrain);
                        }
                    }
                }
            }
        }
    }

    /// Laut dalam di dekat daratan menjadi dangkal.
    fn shelve(&mut self, width: i32) {
        let water = |terrain: Terrain| matches!(terrain, Terrain::Shallow | Terrain::Deep);
        let coast: Vec<u32> = (0..self.map.cells() as u32)
            .filter(|cell| self.map.terrain_at(*cell) == Terrain::Deep)
            .filter(|cell| self.map.disc(self.map.cell_xy(*cell), width).any(|near| !water(self.map.terrain_at(near))))
            .collect();
        coast.into_iter().for_each(|cell| self.map.set_terrain(cell, Terrain::Shallow));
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

    /// Petak tanpa deposit dengan salah satu medan ini.
    fn is_vacant(&self, (x, y): (i32, i32), terrain: &[Terrain]) -> bool {
        self.map
            .cell(x, y)
            .is_some_and(|cell| terrain.contains(&self.map.terrain_at(cell)) && self.map.deposit_at(cell).is_none())
    }

    /// Medan tempat satu deposit bisa berada.
    fn bed_of(&self, deposit: Deposit) -> [Terrain; 2] {
        if deposit == Deposit::Fish {
            [Terrain::Shallow, Terrain::Deep]
        } else {
            [self.kind.ground, self.kind.home.map_or(self.kind.ground, |(terrain, _)| terrain)]
        }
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
            let ahead = self.to_middle(center);
            for cluster in &self.kind.clusters {
                let along = |ahead: i32, right: i32| (ahead * cluster.ahead + right * cluster.right) / 1000;
                let at = (center.0 + along(ahead.0, -ahead.1), center.1 + along(ahead.1, ahead.0));
                // Sisakan jalan dua petak di sekeliling Balai Kota.
                let clear = |cell: (i32, i32)| {
                    let near_town = (home.0 - 2..home.0 + self.town + 2).contains(&cell.0)
                        && (home.1 - 2..home.1 + self.town + 2).contains(&cell.1);
                    self.is_vacant(cell, &self.bed_of(cluster.deposit)) && !near_town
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
        // Daratan baru di laut menjadi pulau kecil. Letaknya harus di laut dalam, jadi tidak pernah
        // menyambung ke daratan lain.
        let bed = match neutral {
            Neutral::Deposit { on: Some(terrain), .. } => [*terrain; 2],
            Neutral::Deposit { deposit, .. } => self.bed_of(*deposit),
            Neutral::Ground { terrain: Terrain::Grass, .. } if self.kind.is_overseas() => [Terrain::Deep; 2],
            Neutral::Ground { .. } => [self.kind.ground; 2],
        };
        let copies = self.turns.len() as i32;
        for _ in 0..(per_10k * self.side * self.side / 10_000 / copies).max(1) {
            let side = self.side.cast_unsigned();
            let draw = |rng: &mut Pcg32| (rng.below(side).cast_signed(), rng.below(side).cast_signed());
            let mut center = draw(rng);
            let count = low + rng.below(u32::from(high.max(low) - low) + 1) as u16;
            let far = |cell: (i32, i32)| self.is_vacant(cell, &bed) && self.town_distance(cell) > clear * clear;
            // Perairan dan gunung bisa sempit, jadi titiknya dicari sampai kena.
            let narrow = matches!(
                neutral,
                Neutral::Deposit { deposit: Deposit::Fish, .. } | Neutral::Deposit { on: Some(_), .. }
            );
            let tries = if narrow { 60 } else { 0 };
            for _ in 0..tries {
                if far(center) {
                    break;
                }
                center = draw(rng);
            }
            let mut cells = Self::blob(center, count.into(), rng, far);
            // Yang paling dekat ke tengah gugusan dulu, untuk isi tengahnya.
            let inner = match neutral {
                Neutral::Ground { core: Some((terrain, percent)), .. } => {
                    cells.sort_by_key(|(x, y)| ((x - center.0).pow(2) + (y - center.1).pow(2), *y, *x));
                    Some((*terrain, cells.len() * *percent as usize / 100))
                }
                _ => None,
            };
            for turn in self.turns {
                for (index, cell) in cells.iter().enumerate() {
                    let (x, y) = rotate(*cell, *turn, self.side, 1);
                    match neutral {
                        Neutral::Deposit { deposit, .. } => self.put_deposit((x, y), *deposit),
                        Neutral::Ground { terrain, .. } => {
                            let terrain = inner.filter(|(_, count)| index < *count).map_or(*terrain, |(core, _)| core);
                            if let Some(cell) = self.map.cell(x, y).filter(|cell| self.map.deposit_at(*cell).is_none())
                            {
                                self.map.set_terrain(cell, terrain);
                            }
                        }
                    }
                }
            }
            if let (Neutral::Ground { terrain: Terrain::Grass, .. }, Relief::Islands { shelf, .. }) =
                (neutral, self.kind.relief)
            {
                self.shelve(shelf);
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
