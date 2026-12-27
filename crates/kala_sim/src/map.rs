//! Peta: medan, deposit, dan petak yang ditempati bangunan.

use crate::Pcg32;
use crate::flow::{STRAIGHT, Scan};
use crate::hash::Hasher;
use crate::lane::{Lane, NO_REGION};
use kala_data::{Deposit, GameData, Terrain, Travel};
use serde::{Deserialize, Serialize};

/// Tanpa bangunan.
pub(crate) const NO_BUILDING: u32 = u32::MAX;

/// Peta persegi. Setiap petak punya medan, dan mungkin deposit atau bangunan.
///
/// Tanpa menyebut lajur, `Map` dibaca sebagai lajur darat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Map {
    lanes: [Lane; Travel::ALL.len()],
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
    stale: [bool; Travel::ALL.len()],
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
            lanes: [STRAIGHT as u8, 0, 0, STRAIGHT as u8].map(|slowness| Lane::new(size, slowness)),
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
            stale: [true; Travel::ALL.len()],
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

    #[must_use]
    pub const fn lane(&self, travel: Travel) -> &Lane {
        &self.lanes[travel as usize]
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
    fn ground(&self, travel: Travel, cell: u32) -> u8 {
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
        for travel in Travel::ALL {
            let ground = self.ground(travel, cell);
            let lane = &mut self.lanes[travel as usize];
            lane.set_slowness(cell, if self.solid[cell as usize] && !travel.is_air() { 0 } else { ground });
            self.stale[travel as usize] |= (lane.region(cell) != NO_REGION) != (ground != 0);
        }
    }

    /// Menomori ulang daerah yang terhubung kalau medannya berubah. Hasilnya hanya bergantung pada isi
    /// peta, jadi tidak perlu ikut disimpan.
    pub(crate) fn refresh_regions(&mut self) {
        let tide = self.stale[Travel::Boat as usize] || self.stale[Travel::Ship as usize];
        for travel in Travel::ALL {
            if !std::mem::take(&mut self.stale[travel as usize]) {
                continue;
            }
            let mut lane = std::mem::replace(&mut self.lanes[travel as usize], Lane::new(0, 0));
            lane.number_regions(|cell| self.ground(travel, cell) != 0);
            self.lanes[travel as usize] = lane;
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
