//! Peta: medan, deposit, dan petak yang ditempati bangunan.

use crate::Pcg32;
use crate::flow::{STRAIGHT, Scan};
use crate::hash::Hasher;
use crate::lane::{Detour, Lane, NO_REGION, Way};
use kala_data::{Deposit, GameData, HaulRules, Terrain, Travel};
use serde::{Deserialize, Serialize};

/// Tanpa bangunan.
pub(crate) const NO_BUILDING: u32 = u32::MAX;
/// Biaya satu langkah kapal yang diseret. Lebih murah dari lambatnya yang sebenarnya, karena pencari jalur
/// hanya mengenal langkah yang biayanya di bawah 32.
const HAUL: u8 = 22;

/// Peta persegi. Setiap petak punya medan, dan mungkin deposit atau bangunan.
///
/// Tanpa menyebut lajur, `Map` dibaca sebagai lajur darat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Map {
    /// Satu per cara gerak, lalu satu per isi `detours`.
    lanes: Vec<Lane>,
    detours: Vec<Detour>,
    /// Nomor lajur kapal kecil dan kapal besar tiap pemain. Kosong kalau semua memakai lajur dasar.
    ways: Vec<[u8; 2]>,
    /// Daratan sempit tempat kapal boleh diseret (`Portage`). Kosong kalau tidak ada yang memakainya.
    haul: Vec<bool>,
    /// Petak air yang dirantai dan pemilik rantainya, terurut menurut petak (`RiverChain`).
    chains: Vec<(u32, u8)>,
    terrain: Vec<Terrain>,
    deposit: Vec<Option<Deposit>>,
    amount: Vec<u16>,
    /// ID bangunan yang berdiri di petak ini, termasuk lahan yang bisa dilewati.
    building: Vec<u32>,
    solid: Vec<bool>,
    /// Jembatan yang sudah jadi: darat lewat di atasnya, kapal tetap lewat di bawahnya.
    bridge: Vec<bool>,
    /// Jalan tiap pemain, satu bit masing-masing (`AutoRoads`).
    road: Vec<u8>,
    /// Biaya satu langkah lurus di atas jalan.
    road_slowness: u8,
    /// Daerah kapal yang airnya asin, dan luas laut dalam yang membuatnya begitu.
    salt: Vec<bool>,
    sea_cells: u32,
    terrain_slowness: [[u8; Terrain::ALL.len()]; Travel::ALL.len()],
    deposit_blocks: [bool; Deposit::ALL.len()],
    /// Medan lajur ini berubah sejak daerahnya terakhir dinomori.
    stale: Vec<bool>,
}

impl std::ops::Deref for Map {
    type Target = Lane;

    fn deref(&self) -> &Lane {
        self.lane(Travel::Land)
    }
}

impl Map {
    /// Padang rumput tanpa rintangan, tanpa pengaruh medan.
    #[must_use]
    pub fn open(size: u16) -> Self {
        let cells = usize::from(size) * usize::from(size);
        let plain = [STRAIGHT as u8; Terrain::ALL.len()];
        Self {
            lanes: [STRAIGHT as u8, 0, 0, STRAIGHT as u8].map(|slowness| Lane::new(size, slowness)).into(),
            detours: Vec::new(),
            ways: Vec::new(),
            haul: Vec::new(),
            chains: Vec::new(),
            terrain: vec![Terrain::Grass; cells],
            deposit: vec![None; cells],
            amount: vec![0; cells],
            building: vec![NO_BUILDING; cells],
            solid: vec![false; cells],
            bridge: vec![false; cells],
            road: vec![0; cells],
            road_slowness: STRAIGHT as u8,
            salt: Vec::new(),
            sea_cells: u32::MAX,
            terrain_slowness: [plain, [0; Terrain::ALL.len()], [0; Terrain::ALL.len()], plain],
            deposit_blocks: [false; Deposit::ALL.len()],
            stale: vec![true; Travel::ALL.len()],
        }
    }

    /// Padang rumput yang mengikuti data medan dan deposit.
    #[must_use]
    pub fn grassland(data: &GameData, size: u16) -> Self {
        let mut map = Self::open(size);
        map.apply_terrain_rules(data);
        map
    }

    /// Memakai data medan dan deposit untuk petak yang diubah sesudah ini.
    pub(crate) fn apply_terrain_rules(&mut self, data: &GameData) {
        for terrain in &data.terrain {
            for travel in Travel::ALL {
                let speed = terrain.speed_for(travel);
                let slowness = if speed == 0 { 0 } else { (STRAIGHT as i32 * 100 + speed / 2) / speed };
                self.terrain_slowness[travel as usize][terrain.kind as usize] = slowness as u8;
            }
        }
        // Jalan dihitung lebih pendek sebanding dengan kecepatannya, supaya pencari jalur memilihnya.
        self.road_slowness = (STRAIGHT as i32 * 100 / (100 + data.rules.roads.speed_percent)) as u8;
        self.sea_cells = data.rules.lakes.sea_cells.cast_unsigned();
        for deposit in &data.deposits {
            self.deposit_blocks[deposit.kind as usize] = deposit.blocks;
        }
    }

    /// Menyebar gugusan rintangan untuk lapangan ukur. Bagian tengah dibiarkan kosong untuk tempat
    /// unit muncul, dan kantong yang terkurung ditutup.
    #[must_use]
    pub fn scattered(size: u16, rng: &mut Pcg32) -> Self {
        let mut map = Self::open(size);
        let side = i32::from(size);
        let clear = side / 9;
        for _ in 0..(side * side / 260) {
            let x = rng.below(u32::from(size)).cast_signed();
            let y = rng.below(u32::from(size)).cast_signed();
            let radius = 1 + rng.below(3).cast_signed();
            for cy in (y - radius).max(0)..=(y + radius).min(side - 1) {
                for cx in (x - radius).max(0)..=(x + radius).min(side - 1) {
                    let (dx, dy) = (cx - side / 2, cy - side / 2);
                    let outside_clearing = dx * dx + dy * dy > clear * clear;
                    let inside_blob = (cx - x).pow(2) + (cy - y).pow(2) <= radius * radius;
                    if outside_clearing && inside_blob && rng.below(8) != 0 {
                        map.block(cx as u16, cy as u16);
                    }
                }
            }
        }
        map.close_pockets(map.center_cell());
        map
    }

    /// Menutup semua petak yang tidak terhubung dengan `from`.
    pub(crate) fn close_pockets(&mut self, from: u32) {
        let mut reachable = vec![false; self.cells()];
        Scan::default().run(self, from, |cell| {
            reachable[cell as usize] = true;
            true
        });
        for (cell, reachable) in reachable.into_iter().enumerate() {
            if !reachable && self.is_free(cell as u32) {
                self.solid[cell] = true;
                self.settle(cell as u32);
            }
        }
    }

    #[must_use]
    pub fn terrain(&self) -> &[Terrain] {
        &self.terrain
    }

    #[must_use]
    pub fn terrain_at(&self, cell: u32) -> Terrain {
        self.terrain[cell as usize]
    }

    #[must_use]
    pub fn deposit_at(&self, cell: u32) -> Option<(Deposit, u16)> {
        self.deposit[cell as usize].map(|deposit| (deposit, self.amount[cell as usize]))
    }

    pub(crate) fn building_at(&self, cell: u32) -> Option<u32> {
        let id = self.building[cell as usize];
        (id != NO_BUILDING).then_some(id)
    }

    /// Rintangan tetap, dipakai lapangan ukur dan test.
    pub fn block(&mut self, x: u16, y: u16) {
        let cell = u32::from(y) * u32::from(self.size()) + u32::from(x);
        self.solid[cell as usize] = true;
        self.settle(cell);
    }

    pub fn set_terrain(&mut self, cell: u32, terrain: Terrain) {
        self.terrain[cell as usize] = terrain;
        self.settle(cell);
    }

    pub fn set_deposit(&mut self, cell: u32, deposit: Option<Deposit>, amount: u16) {
        self.deposit[cell as usize] = deposit;
        self.amount[cell as usize] = amount;
        self.settle(cell);
    }

    pub(crate) fn set_amount(&mut self, cell: u32, amount: u16) {
        self.amount[cell as usize] = amount;
    }

    pub(crate) fn set_building(&mut self, cell: u32, id: u32, solid: bool) {
        self.building[cell as usize] = id;
        self.solid[cell as usize] = solid;
        self.settle(cell);
    }

    /// Jembatan yang selesai membuka jalan darat di atas air.
    pub(crate) fn set_bridge(&mut self, cell: u32, standing: bool) {
        self.bridge[cell as usize] = standing;
        self.settle(cell);
    }

    /// Membangun jalan pemain ini. Petaknya harus bisa dilewati.
    pub(crate) fn set_road(&mut self, cell: u32, player: u8) {
        self.road[cell as usize] |= 1 << player;
        self.settle(cell);
    }

    /// Pemain yang punya jalan di petak ini, satu bit masing-masing.
    pub(crate) fn road_at(&self, cell: u32) -> u8 {
        self.road[cell as usize]
    }

    /// Air di petak ini tawar: danau atau sungai, bukan laut.
    #[must_use]
    pub fn is_fresh(&self, cell: u32) -> bool {
        let region = self.lane(Travel::Boat).region(cell);
        region != NO_REGION && !self.salt.get(usize::from(region)).copied().unwrap_or(false)
    }

    /// Lajur dasar satu cara gerak, atau lajur yang dipakai satu unit.
    #[must_use]
    pub fn lane(&self, way: impl Into<Way>) -> &Lane {
        &self.lanes[usize::from(way.into().lane)]
    }

    /// Jalan yang dipakai unit pemain ini.
    pub(crate) fn way(&self, player: u8, travel: Travel) -> Way {
        let own = self.ways.get(usize::from(player)).filter(|_| travel.is_water());
        own.map_or(travel.into(), |[boat, ship]| Way {
            travel,
            lane: if travel == Travel::Boat { *boat } else { *ship },
        })
    }

    /// Semua lajur, termasuk yang dibuat untuk aturan khusus bangsa.
    pub(crate) fn lanes(&self) -> &[Lane] {
        &self.lanes
    }

    /// Ada pemain yang kapalnya tidak memakai lajur dasar.
    pub(crate) fn has_detours(&self) -> bool {
        !self.detours.is_empty()
    }

    /// Menentukan lajur kapal tiap pemain: boleh diseret lewat darat, dan pemilik rantai yang menutupnya.
    /// `true` kalau lajurnya dibuat ulang, jadi peta jalannya juga harus baru.
    pub(crate) fn set_ways(&mut self, demands: &[(bool, u8)]) -> bool {
        let base = Travel::ALL.len();
        let mut detours = Vec::new();
        let mut lane_for = |travel: Travel, hauls: bool, chains: u8| {
            let detour = Detour { base: travel, hauls, chains };
            if !hauls && chains == 0 {
                return travel as u8;
            }
            let known = detours.iter().position(|other| *other == detour);
            (base
                + known.unwrap_or_else(|| {
                    detours.push(detour);
                    detours.len() - 1
                })) as u8
        };
        // Hanya kapal kecil yang cukup ringan untuk diseret.
        let demands = demands.iter();
        let ways = demands
            .map(|(hauls, chains)| [lane_for(Travel::Boat, *hauls, *chains), lane_for(Travel::Ship, false, *chains)])
            .collect();
        self.ways = if detours.is_empty() { Vec::new() } else { ways };
        if detours == self.detours {
            return false;
        }
        self.detours = detours;
        self.lanes.truncate(base);
        for lane in base..base + self.detours.len() {
            let open = |cell: u32| if self.solid[cell as usize] { 0 } else { self.ground(lane, cell) };
            let slowness = (0..self.cells() as u32).map(open).collect();
            self.lanes.push(Lane::of(self.size(), slowness));
        }
        self.stale.truncate(base);
        self.stale.resize(self.lanes.len(), true);
        true
    }

    /// Menandai daratan yang cukup sempit untuk menyeret kapal: paling banyak sekian petak lurus di antara
    /// dua perairan, dan semuanya medan yang cocok.
    pub(crate) fn mark_hauls(&mut self, rules: &HaulRules) {
        let side = i32::from(self.size());
        let mut narrow = vec![false; self.cells()];
        for line in 0..side {
            for across in [false, true] {
                let at = |step: i32| if across { step * side + line } else { line * side + step }.cast_unsigned();
                // Petak air terakhir, selama semua petak sesudahnya bisa dipijak.
                let mut shore = None;
                for step in 0..side {
                    if self.natural(Travel::Boat, at(step)) != 0 {
                        if let Some(from) = shore.filter(|from| step - from <= rules.tiles + 1) {
                            (from + 1..step).for_each(|between| narrow[at(between) as usize] = true);
                        }
                        shore = Some(step);
                    } else if !self.is_ground(at(step)) || !rules.terrain.contains(&self.terrain_at(at(step))) {
                        shore = None;
                    }
                }
            }
        }
        self.haul.resize(self.cells(), false);
        let changed: Vec<u32> =
            (0..self.cells() as u32).filter(|cell| narrow[*cell as usize] != self.haul[*cell as usize]).collect();
        self.haul = narrow;
        changed.into_iter().for_each(|cell| self.settle(cell));
    }

    /// Kapal di petak ini sedang diseret di darat.
    pub(crate) fn is_hauled(&self, cell: u32) -> bool {
        self.haul.get(cell as usize).is_some_and(|narrow| *narrow) && self.natural(Travel::Boat, cell) == 0
    }

    /// Mengganti semua rantai di sungai. `true` kalau ada yang berubah.
    pub(crate) fn set_chains(&mut self, chains: Vec<(u32, u8)>) -> bool {
        if chains == self.chains {
            return false;
        }
        let before = std::mem::replace(&mut self.chains, chains);
        let changed: Vec<u32> = before.iter().chain(&self.chains).map(|(cell, _)| *cell).collect();
        changed.into_iter().for_each(|cell| self.settle(cell));
        true
    }

    /// Medan di petak ini bisa dipijak pasukan darat (`PETA-6`).
    pub(crate) fn is_ground(&self, cell: u32) -> bool {
        self.natural(Travel::Land, cell) != 0
    }

    /// Lambatnya medan di petak ini, tanpa pengaruh jalan.
    pub(crate) fn footing(&self, travel: Travel, cell: u32) -> u32 {
        if travel == Travel::Land && self.road[cell as usize] != 0 {
            self.natural(travel, cell).into()
        } else {
            self.lane(travel).slowness(cell)
        }
    }

    /// Biaya jalan di petak ini kalau tidak ada bangunan yang menghalangi.
    fn ground(&self, lane: usize, cell: u32) -> u8 {
        let Some(travel) = Travel::ALL.get(lane).copied() else {
            let Detour { base, hauls, chains } = self.detours[lane - Travel::ALL.len()];
            let chained = chains != 0
                && self
                    .chains
                    .binary_search_by_key(&cell, |(cell, _)| *cell)
                    .is_ok_and(|index| self.chains[index].1 & chains != 0);
            let hauled = hauls && self.is_hauled(cell);
            return if chained {
                0
            } else if hauled {
                HAUL
            } else {
                self.natural(base, cell)
            };
        };
        let natural = self.natural(travel, cell);
        let paved = travel == Travel::Land && self.road[cell as usize] != 0;
        if paved { natural.min(self.road_slowness) } else { natural }
    }

    fn natural(&self, travel: Travel, cell: u32) -> u8 {
        if travel.is_air() {
            return STRAIGHT as u8;
        }
        let index = cell as usize;
        let rock = self.deposit[index].is_some_and(|deposit| self.deposit_blocks[deposit as usize]);
        let closed = self.solid[index] && self.building[index] == NO_BUILDING;
        if rock || closed {
            0
        } else if self.bridge[index] && travel == Travel::Land {
            STRAIGHT as u8
        } else {
            self.terrain_slowness[travel as usize][self.terrain[index] as usize]
        }
    }

    /// Menghitung ulang apakah petak ini bisa dilewati.
    fn settle(&mut self, cell: u32) {
        for index in 0..self.lanes.len() {
            let ground = self.ground(index, cell);
            let closed = self.solid[cell as usize] && index != Travel::Air as usize;
            let lane = &mut self.lanes[index];
            lane.set_slowness(cell, if closed { 0 } else { ground });
            self.stale[index] |= (lane.region(cell) != NO_REGION) != (ground != 0);
        }
    }

    /// Menomori ulang daerah yang terhubung kalau medannya berubah. Hasilnya hanya bergantung pada isi
    /// peta, jadi tidak perlu ikut disimpan.
    pub(crate) fn refresh_regions(&mut self) {
        let tide = self.stale[Travel::Boat as usize] || self.stale[Travel::Ship as usize];
        for index in 0..self.lanes.len() {
            if !std::mem::take(&mut self.stale[index]) {
                continue;
            }
            let mut lane = std::mem::replace(&mut self.lanes[index], Lane::new(0, 0));
            lane.number_regions(|cell| self.ground(index, cell) != 0);
            self.lanes[index] = lane;
        }
        if tide {
            self.find_seas();
        }
    }

    /// Menandai perairan yang tersambung ke laut dalam yang luas.
    fn find_seas(&mut self) {
        let (boat, ship) = (self.lane(Travel::Boat), self.lane(Travel::Ship));
        let salty = |cell: &u32| ship.area(ship.region(*cell)) >= self.sea_cells;
        let mut salt = Vec::new();
        for cell in (0..self.cells() as u32).filter(salty) {
            let region = usize::from(boat.region(cell));
            if salt.len() <= region {
                salt.resize(region + 1, false);
            }
            salt[region] = region != usize::from(NO_REGION);
        }
        self.salt = salt;
    }

    pub(crate) fn hash_into(&self, hasher: &mut Hasher) {
        for cell in 0..self.cells() {
            let deposit = self.deposit[cell].map_or(0, |deposit| deposit as u32 + 1);
            hasher.word(
                u32::from(self.amount[cell])
                    | (deposit << 16)
                    | ((self.terrain[cell] as u32) << 20)
                    | (self.slowness(cell as u32) << 24),
            );
        }
        if self.road.iter().any(|players| *players != 0) {
            hasher.bytes(&self.road);
        }
    }
}
