//! Pembuat peta (`PETA-1` sampai `PETA-4`). Semua bilangan bulat, jadi seed yang sama selalu
//! menghasilkan peta yang sama.
//!
//! Peta dibuat simetris putar: satu bagian diacak, lalu disalin untuk pemain lain. Karena itu tidak
//! ada titik awal yang lebih untung.

use crate::{Map, Pcg32};
use kala_data::{
    BuildingKind, Cluster, Deposit, GameData, MapKind, MapSize, Neutral, Relief, Terrain, Travel, sort_by_key,
};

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
    pub sites: Vec<Site>,
}

/// Satu bangunan pihak netral: kota (`EKO-12`), barang langka (`EKO-11`), reruntuhan (`EKO-15`), atau
/// kubu tentara bayaran (`EKO-21`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Site {
    pub kind: BuildingKind,
    pub corner: (i32, i32),
    pub content: u8,
}

/// Bangunan di sekitar Balai Kota netral, relatif terhadap sudutnya.
const SUBURBS: [(BuildingKind, (i32, i32)); 3] =
    [(BuildingKind::Market, (5, 0)), (BuildingKind::House, (5, 4)), (BuildingKind::House, (-3, 1))];
/// Tepi kosong di sekeliling tempat netral, jadi tidak pernah menutup jalan.
const MARGIN: i32 = 1;
/// Dermaga kota netral dicari sampai sejauh ini.
const HARBOUR_REACH: i32 = 9;
const SITE_TRIES: u32 = 400;
/// Radius pulau kota netral, dan jaraknya dari Balai Kota pemain.
const ISLET: i32 = 7;
const ISLET_AWAY: i32 = 38;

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
        let builder = Builder::new(data, kind, size, players, &mut rng);
        builder.build(attempt + 1 == ATTEMPTS, &mut rng)
    });
    attempts.expect("peta tanpa danau selalu terhubung")
}

struct Builder<'a> {
    data: &'a GameData,
    kind: &'a MapKind,
    size: &'a MapSize,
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
    /// Tengah pulau kota netral di Kepulauan, satu untuk tiap kelompok putaran.
    islets: Vec<(i32, i32)>,
}

impl<'a> Builder<'a> {
    fn new(data: &'a GameData, kind: &'a MapKind, size: &'a MapSize, players: usize, rng: &mut Pcg32) -> Self {
        let side = i32::from(size.size);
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
        let mut map = Map::grassland(data, size.size);
        if kind.ground != Terrain::Grass {
            (0..map.cells() as u32).for_each(|cell| map.set_terrain(cell, kind.ground));
        }
        Self { data, kind, size, map, side, turns, corners, players, town, facing, islets: Vec::new() }
    }

    fn build(mut self, dry: bool, rng: &mut Pcg32) -> Option<Layout> {
        self.shape_land(rng);
        if self.kind.is_overseas() {
            self.raise_islets(rng);
        }
        self.settle_homes(rng);
        self.place_clusters(&self.kind.clusters, rng);
        for neutral in &self.kind.neutral {
            if !(dry && matches!(neutral, Neutral::Ground { terrain: Terrain::Shallow | Terrain::Deep, .. })) {
                self.scatter(neutral, rng);
            }
        }
        // Isi tambahan ditaruh paling akhir, jadi letak yang lain sama dengan peta untuk sedikit pemain.
        if let Some(crowd) = self.kind.crowd.as_ref().filter(|crowd| self.players >= crowd.players.into()) {
            self.place_clusters(&crowd.clusters, rng);
            crowd.neutral.iter().for_each(|neutral| self.scatter(neutral, rng));
        }
        if self.kind.banks {
            self.wet_banks();
        }
        let connected = self.is_playable()?;
        // Pemain pertama tidak selalu mulai di sudut yang sama.
        let shift = rng.below(self.corners.len() as u32) as usize;
        let sites = if connected { self.place_sites(rng) } else { Vec::new() };
        self.corners.rotate_left(shift);
        self.corners.truncate(self.players);
        connected.then_some(Layout { map: self.map, starts: self.corners, sites })
    }

    fn footing(&self, kind: BuildingKind) -> i32 {
        self.data.building(kind).map_or(1, |def| i32::from(def.size))
    }

    /// Kotak ini, beserta tepinya, bisa dibangun dan dicapai pemain dengan berjalan kaki. Di Kepulauan
    /// cukup daratan mana pun.
    fn is_open_ground(&self, corner: (i32, i32), size: i32, home: u16) -> bool {
        let lane = self.map.lane(Travel::Land);
        crate::buildings::footprint((corner.0 - MARGIN, corner.1 - MARGIN), (size + 2 * MARGIN) as u8).all(|(x, y)| {
            self.map.cell(x, y).is_some_and(|cell| {
                let buildable = self.data.terrain(self.map.terrain_at(cell)).is_some_and(|terrain| terrain.buildable);
                let linked = self.kind.is_overseas() || lane.region(cell) == home;
                buildable && linked && self.map.is_free(cell) && self.map.deposit_at(cell).is_none()
            })
        })
    }

    /// Tempat netral, disalin untuk semua putaran supaya jaraknya sama bagi pemain satu kelompok
    /// (`PETA-4`). Yang tidak menemukan tempat dilewati.
    fn place_sites(&mut self, rng: &mut Pcg32) -> Vec<Site> {
        self.map.refresh_regions();
        let home = self
            .beside(self.corners[0])
            .map_or(crate::lane::NO_REGION, |cell| self.map.lane(Travel::Land).region(cell));
        // Barang langka dibagikan seperti kartu, jadi satu peta memuat jenis sebanyak mungkin.
        let mut goods: Vec<u8> = (0..self.data.goods.len() as u8).collect();
        for index in (1..goods.len()).rev() {
            goods.swap(index, rng.below(index as u32 + 1) as usize);
        }
        let mut goods = goods.into_iter().cycle();
        let mut finds = (0..self.data.rules.ruins.len() as u8).cycle();
        let mut sites: Vec<Site> = Vec::new();
        // Jenis, jumlah, jarak terdekat dari Balai Kota pemain, dan jarak dari tempat netral lain.
        let plan = [
            (BuildingKind::TownCenter, self.size.towns, 34, 22),
            (BuildingKind::Camp, self.size.camps, 26, 14),
            (BuildingKind::RareGood, self.size.goods, 17, 7),
            (BuildingKind::Ruins, self.size.ruins, 16, 7),
        ];
        for (kind, count, away, gap) in plan {
            for _ in 0..usize::from(count) / self.turns.len() {
                let content = |sites: &mut Vec<Site>, corner: (i32, i32), size: i32, turn: usize, content: u8, what| {
                    let corner = rotate(corner, turn, self.side, size);
                    sites.push(Site { kind: what, corner, content });
                };
                let size = self.footing(kind);
                let Some(corner) = self.find_site(kind, (away, gap), home, &sites, rng) else { continue };
                // Hadiah reruntuhan sama untuk semua putaran, barang langka berbeda-beda.
                let find = if kind == BuildingKind::Ruins { finds.next() } else { None };
                let suburbs = if kind == BuildingKind::TownCenter { self.suburbs(corner, home) } else { Vec::new() };
                for turn in self.turns {
                    let good = if kind == BuildingKind::RareGood { self.next_good(&mut goods, corner) } else { None };
                    content(&mut sites, corner, size, *turn, find.or(good).unwrap_or(0), kind);
                    for (what, corner) in &suburbs {
                        content(&mut sites, *corner, self.footing(*what), *turn, 0, *what);
                    }
                }
            }
        }
        sites
    }

    fn is_coastal(&self, (x, y): (i32, i32)) -> bool {
        let water = |cell| matches!(self.map.terrain_at(cell), Terrain::Shallow | Terrain::Deep);
        self.map.disc((x + 1, y + 1), 6).any(water)
    }

    /// Kartu barang langka berikutnya. Barang pantai dilewati di tempat yang jauh dari air.
    fn next_good(&self, goods: &mut impl Iterator<Item = u8>, corner: (i32, i32)) -> Option<u8> {
        let coastal = self.is_coastal(corner);
        let fits = |good: &u8| coastal || !self.data.goods[usize::from(*good)].coastal;
        goods.take(self.data.goods.len()).find(fits)
    }

    fn find_site(
        &self,
        kind: BuildingKind,
        (away, gap): (i32, i32),
        home: u16,
        sites: &[Site],
        rng: &mut Pcg32,
    ) -> Option<(i32, i32)> {
        let size = self.footing(kind);
        let half = size / 2;
        if kind == BuildingKind::TownCenter && self.kind.is_overseas() {
            // Kota netral berdiri di pulaunya sendiri.
            let used = |islet: &(i32, i32)| {
                sites
                    .iter()
                    .any(|site| (site.corner.0 - islet.0).abs() <= ISLET && (site.corner.1 - islet.1).abs() <= ISLET)
            };
            let islet = self.islets.iter().find(|islet| !used(islet))?;
            return Some((islet.0 - half, islet.1 - half));
        }
        for _ in 0..SITE_TRIES {
            let side = (self.side - size).cast_unsigned();
            let corner = (rng.below(side).cast_signed(), rng.below(side).cast_signed());
            let center = (corner.0 + half, corner.1 + half);
            let near = |site: &Site| {
                let half = self.footing(site.kind) / 2;
                (site.corner.0 + half - center.0).pow(2) + (site.corner.1 + half - center.1).pow(2)
            };
            // Salinannya sendiri juga tidak boleh terlalu dekat, misalnya di sekitar tengah peta.
            let copies = self.turns.iter().filter(|turn| **turn > 0).map(|turn| {
                let (x, y) = rotate(corner, *turn, self.side, size);
                (x + half - center.0).pow(2) + (y + half - center.1).pow(2)
            });
            let crowded = sites.iter().map(near).chain(copies).any(|distance| distance < gap * gap);
            if self.town_distance(center) >= away * away && !crowded && self.is_open_ground(corner, size, home) {
                return Some(corner);
            }
        }
        None
    }

    /// Pasar dan rumah kota netral yang muat, dan di Kepulauan juga dermaganya.
    fn suburbs(&self, town: (i32, i32), home: u16) -> Vec<(BuildingKind, (i32, i32))> {
        let mut out: Vec<(BuildingKind, (i32, i32))> = Vec::new();
        for (kind, offset) in SUBURBS {
            let corner = (town.0 + offset.0, town.1 + offset.1);
            if self.is_open_ground(corner, self.footing(kind), home) {
                out.push((kind, corner));
            }
        }
        if self.kind.is_overseas()
            && let Some(dock) = self.harbour(town, &out)
        {
            out.push((BuildingKind::Dock, dock));
        }
        out
    }

    /// Tapak dermaga terdekat di pantai pulau kota netral.
    fn harbour(&self, town: (i32, i32), taken: &[(BuildingKind, (i32, i32))]) -> Option<(i32, i32)> {
        let size = self.footing(BuildingKind::Dock);
        let clear = |corner: (i32, i32)| {
            let town = [(BuildingKind::TownCenter, town)];
            town.iter().chain(taken).all(|(kind, other)| {
                let side = self.footing(*kind);
                corner.0 > other.0 + side
                    || other.0 > corner.0 + size
                    || corner.1 > other.1 + side
                    || other.1 > corner.1 + size
            })
        };
        let wet = |corner: (i32, i32)| {
            let ring = crate::buildings::footprint((corner.0 - 1, corner.1 - 1), size as u8 + 2);
            let mut cells = ring.filter_map(|(x, y)| self.map.cell(x, y));
            cells.any(|cell| matches!(self.map.terrain_at(cell), Terrain::Shallow | Terrain::Deep))
        };
        let dry = |corner: (i32, i32)| {
            crate::buildings::footprint(corner, size as u8).all(|(x, y)| {
                self.map.cell(x, y).is_some_and(|cell| {
                    let ground = self.data.terrain(self.map.terrain_at(cell));
                    ground.is_some_and(|ground| ground.buildable)
                        && self.map.is_free(cell)
                        && self.map.deposit_at(cell).is_none()
                })
            })
        };
        let square = (-HARBOUR_REACH..=HARBOUR_REACH)
            .flat_map(|dy| (-HARBOUR_REACH..=HARBOUR_REACH).map(move |dx| (town.0 + dx, town.1 + dy)));
        let open = square.filter(|corner| clear(*corner) && wet(*corner) && dry(*corner));
        open.min_by_key(|(x, y)| ((x - town.0).pow(2) + (y - town.1).pow(2), *y, *x))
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

    /// Pulau kecil untuk tiap kota netral, jauh dari semua pemain (`EKO-12`).
    fn raise_islets(&mut self, rng: &mut Pcg32) {
        for _ in 0..usize::from(self.size.towns) / self.turns.len() {
            let side = self.side.cast_unsigned();
            let open = |center: (i32, i32)| {
                let shore = ISLET + 3;
                let sea =
                    (-shore..=shore).step_by(3).flat_map(|dy| (-shore..=shore).step_by(3).map(move |dx| (dx, dy)));
                let mut sea = sea.map(|(dx, dy)| self.map.cell(center.0 + dx, center.1 + dy));
                let copies =
                    self.turns.iter().filter(|turn| **turn > 0).map(|turn| rotate(center, *turn, self.side, 1));
                let others = self
                    .islets
                    .iter()
                    .flat_map(|islet| self.turns.iter().map(|turn| rotate(*islet, *turn, self.side, 1)));
                let apart = |(x, y): (i32, i32)| (x - center.0).pow(2) + (y - center.1).pow(2) > 4 * shore * shore;
                self.town_distance(center) >= ISLET_AWAY * ISLET_AWAY
                    && copies.chain(others).all(apart)
                    && sea.all(|cell| cell.is_some_and(|cell| self.map.terrain_at(cell) == Terrain::Deep))
            };
            let draw = |rng: &mut Pcg32| (rng.below(side).cast_signed(), rng.below(side).cast_signed());
            let spot = (0..SITE_TRIES).map(|_| draw(rng)).find(|center| open(*center));
            let Some(center) = spot else { continue };
            let mut discs = vec![(center, ISLET)];
            for _ in 0..5 {
                let (dx, dy) = heading(rng.below(16) as usize);
                let bump = 2 + rng.below(3).cast_signed();
                discs.push(((center.0 + dx * ISLET / 1000, center.1 + dy * ISLET / 1000), bump));
            }
            self.flood(discs.into_iter(), Terrain::Grass, &[Terrain::Deep]);
            self.islets.push(center);
        }
        if let Relief::Islands { shelf, .. } = self.kind.relief {
            self.shelve(shelf);
        }
    }

    /// Petak ini di pulau kota netral, yang harus tetap lapang.
    fn is_reserved(&self, (x, y): (i32, i32)) -> bool {
        let copies =
            self.islets.iter().flat_map(|islet| self.turns.iter().map(|turn| rotate(*islet, *turn, self.side, 1)));
        let mut near = copies.map(|islet| (islet.0 - x).pow(2) + (islet.1 - y).pow(2));
        near.any(|distance| distance <= (ISLET + 4).pow(2))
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
    fn place_clusters(&mut self, clusters: &[Cluster], rng: &mut Pcg32) {
        let half = self.town / 2;
        let homes: Vec<(i32, i32)> = self.corners.clone();
        for group in homes.chunks(self.turns.len()) {
            let Some(home) = group.first() else { continue };
            let center = (home.0 + half, home.1 + half);
            let ahead = self.to_middle(center);
            for cluster in clusters {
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
            let far = |cell: (i32, i32)| {
                self.is_vacant(cell, &bed) && self.town_distance(cell) > clear * clear && !self.is_reserved(cell)
            };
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
                    sort_by_key(&mut cells, |(x, y)| ((x - center.0).pow(2) + (y - center.1).pow(2), *y, *x));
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
