//! Tabel bangunan dan penempatannya (§4.5, `EKO-16`).

use crate::boons::Moment;
use crate::combat::Shape;
use crate::hash::{Hasher, Word};
use crate::lane::NO_REGION;
use crate::map::NO_BUILDING;
use crate::tables::times;
use crate::units::{NONE, Task, columns};
use crate::world::{Event, World};
use kala_data::{
    BuildingDef, BuildingKind, Cost, Deposit, Effect, EntityId, Focus, RuleId, SiteRefusal, Source, Stat, TILE,
    Terrain, Travel, UnitClass,
};
use serde::{Deserialize, Serialize};

impl Word for BuildingKind {
    fn word(self) -> u32 {
        self as u32
    }
}

impl Word for Cost {
    fn word(self) -> u32 {
        self.amounts().iter().fold(0, |word: u32, amount| word.wrapping_mul(0x0100_0193) ^ amount.cast_unsigned())
    }
}

impl Word for Option<Focus> {
    fn word(self) -> u32 {
        self.map_or(0, |focus| focus as u32 + 1)
    }
}

impl Word for Option<Deposit> {
    fn word(self) -> u32 {
        self.map_or(0, |deposit| deposit as u32 + 1)
    }
}

columns! {
    /// Tabel bangunan. Slotnya mulai dari `EntityId::FIRST_BUILDING`.
    Buildings {
        kind: BuildingKind = BuildingKind::House,
        owner: u8 = 0,
        /// Petak sudut kiri atas dan panjang sisinya.
        x: i32 = 0,
        y: i32 = 0,
        size: u8 = 1,
        hp: i32 = 1,
        /// Kemajuan pembangunan, dalam persen-tick pekerja.
        work: i32 = 0,
        done: bool = false,
        cooldown: u16 = 0,
        /// Titik kumpul dalam satuan posisi, atau -1.
        rally_x: i32 = -1,
        rally_y: i32 = -1,
        /// Deposit yang ditambang bangunan ini.
        deposit: Option<Deposit> = None,
        /// Bagian satuan sumber daya yang belum dikurangkan dari deposit.
        carry: i32 = 0,
        /// Tick pengerjaan antrean terdepan.
        progress: u32 = 0,
        /// Perebutan kota: siapa dan sudah berapa tick (`EKO-19`).
        captor: u8 = u8::MAX,
        capture: u16 = 0,
        /// Bergejolak sampai tick ini.
        unrest: u32 = 0,
        /// Tick saat selesai dibangun. Menentukan kota mana yang lebih tua (`EKO-17`).
        founded: u32 = 0,
        /// Spesialisasi kota dan tick mulai berlakunya (`EKO-7`).
        focus: Option<Focus> = None,
        focus_from: u32 = 0,
        /// Pemain yang pernah melihatnya, satu bit per pemain.
        seen: u16 = 0,
        /// Nomor barang langka atau isi reruntuhan (`EKO-11`, `EKO-15`).
        content: u8 = 0,
        /// Pedagang yang memegang barang langka ini, atau `NONE`.
        holder: u32 = NONE,
        /// Tentara bayaran yang bisa disewa (`EKO-21`).
        store: u8 = 0,
    }
    nation {
        /// Pemain yang mendirikannya. Bangsanya menentukan bentuk dan fungsinya (`EKO-20`).
        founder: u8 = u8::MAX,
        /// Kekuatan bangsa dan sifat bangunan yang syaratnya sedang terpenuhi, satu bit masing-masing.
        fits: u32 = 0,
        /// Harga yang dibayar, supaya tapak yang dibatalkan kembali tepat sebanyak itu.
        paid: Cost = Cost::default(),
        /// Tambahan HP, persen.
        sturdy: i16 = 0,
        /// Tick terakhir diserang, dan tick sampai kota ini boleh memanggil bantuan lagi.
        struck: u32 = 0,
        alarm: u32 = 0,
        /// Tambahan dagang kota ini dari diplomat di dekatnya, persen.
        guild: i16 = 0,
        /// Pembangunan lebih cepat berkat tokoh di dekatnya, persen.
        aid: i16 = 0,
        /// Tick selesainya bongkar atau pasang (`MovableCity`), atau 0.
        shift: u32 = 0,
        /// Memakai bentuk umum, karena bentuk khasnya hanya untuk yang pertama didirikan.
        plain: bool = false,
        /// Produksi lebih cepat berkat pekerja di dalamnya, persen.
        hustle: i16 = 0,
        /// Lumpuh sampai tick ini.
        halted: u32 = 0,
        /// Jalannya sudah dibangun (`AutoRoads`).
        paved: bool = false,
    }
    rare {
        /// Unit yang terakhir diselesaikan, hanya dicatat kalau bangunannya mempercepat pesanan yang sama.
        latest: u8 = u8::MAX,
        /// Isinya terbaca pemain ini sampai tick ini.
        reader: u8 = u8::MAX,
        read_until: u32 = 0,
        /// Pusat data yang mati karena Energinya kurang (`ZAI-1`).
        dark: bool = false,
        /// Pemain yang membuat kota netral ini bergabung (`PETA-7`).
        joined: u8 = u8::MAX,
        /// Spesialisasi kedua dan tick mulai berlakunya (`DualSpecialization`).
        twin: Option<Focus> = None,
        twin_from: u32 = 0,
        /// Nomor bonus lokal yang dipilih, ditambah satu (`LocalBonus`).
        local: u8 = 0,
        /// Sudah pernah memberi hasil setelah jatuh (`DigitalNation`).
        echoed: bool = false,
    }
}

/// Satu pekerjaan di antrean bangunan. Biayanya disimpan supaya bisa dikembalikan utuh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Job {
    pub what: JobKind,
    pub ticks: u32,
    pub paid: Cost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum JobKind {
    Train(u8),
    Research(u8),
    AdvanceAge,
    /// Kelas dan nomor unit barunya.
    Upgrade(UnitClass, u8),
}

impl JobKind {
    /// Riset, peningkatan lini, atau riset zaman.
    pub const fn is_research(self) -> bool {
        !matches!(self, Self::Train(_))
    }
}

impl Buildings {
    pub fn row(&self, id: EntityId) -> Option<usize> {
        let row = id.slot().checked_sub(EntityId::FIRST_BUILDING)? as usize;
        (row < self.len() && self.alive[row] && self.generation[row] == id.generation()).then_some(row)
    }

    pub fn id(&self, row: usize) -> EntityId {
        EntityId::new(EntityId::FIRST_BUILDING + row as u32, self.generation[row])
    }

    pub fn shape(&self, id: EntityId) -> Option<Shape> {
        self.row(id).map(|row| self.shape_of(row))
    }

    pub fn shape_of(&self, row: usize) -> Shape {
        let half = i32::from(self.size[row]) * TILE / 2;
        Shape { x: self.x[row] * TILE + half, y: self.y[row] * TILE + half, half, radius: 0 }
    }

    pub fn insert(&mut self, kind: BuildingKind, owner: u8, (x, y): (i32, i32), size: u8) -> Option<usize> {
        let row = self.take_row(EntityId::MAX_SLOTS - EntityId::FIRST_BUILDING - 1)?;
        (self.kind[row], self.owner[row], self.size[row]) = (kind, owner, size);
        (self.x[row], self.y[row]) = (x, y);
        Some(row)
    }

    pub fn remove(&mut self, row: usize) {
        self.release(row);
    }

    /// Petak yang ditempati.
    pub fn footprint(&self, row: usize) -> impl Iterator<Item = (i32, i32)> + use<> {
        footprint((self.x[row], self.y[row]), self.size[row])
    }

    pub fn hash_into(&self, hasher: &mut Hasher, national: bool) {
        self.hash_columns(hasher, national);
    }
}

pub(crate) fn footprint((x, y): (i32, i32), size: u8) -> impl Iterator<Item = (i32, i32)> + use<> {
    (y..y + i32::from(size)).flat_map(move |cy| (x..x + i32::from(size)).map(move |cx| (cx, cy)))
}

impl World {
    /// Bangunan musuh yang masih berdiri. Kota ber-HP 0 menunggu direbut, bukan diserang.
    pub(crate) fn is_target(&self, row: usize, owner: u8) -> bool {
        self.is_foe(owner, self.buildings.owner[row])
            && self.buildings.hp[row] > 0
            && !self.buildings.kind[row].is_wild()
            && !self.is_lasting(row)
    }

    /// Barang langka, reruntuhan, kubu, dan landmark tidak bisa diserang siapa pun.
    pub(crate) fn is_untouchable(&self, id: EntityId) -> bool {
        self.buildings.row(id).is_some_and(|row| self.buildings.kind[row].is_wild() || self.is_lasting(row))
    }

    pub(crate) fn building_armor(&self, id: u32) -> i32 {
        self.buildings.row(EntityId(id)).map_or(0, |row| {
            let base = self.def_of(row).armor;
            let armor = self.tables.powered(base, self.players[usize::from(self.buildings.owner[row])].age);
            times(armor, 100 + self.site_bonus(row, Stat::Armor).percent)
        })
    }

    pub(crate) fn building_max_hp(&self, row: usize) -> i32 {
        let base = self.def_of(row).hp;
        let full = self.tables.powered(base, self.players[usize::from(self.buildings.owner[row])].age);
        times(full, 100 + i32::from(self.buildings.sturdy[row]))
    }

    /// Data bangunan ini, dengan bentuk khas bangsa pendirinya. Bangunan yang direbut tetap berfungsi
    /// seperti semula (`EKO-20`).
    pub(crate) fn def_of(&self, row: usize) -> &BuildingDef {
        let age = self.players[usize::from(self.buildings.owner[row])].age;
        self.tables.native(self.origin_of(row), self.buildings.kind[row], age)
    }

    /// Bangsa yang menentukan bentuk bangunan ini, atau `None` untuk bentuk umum.
    pub(crate) fn origin_of(&self, row: usize) -> Option<u8> {
        let founder = self.players.get(usize::from(self.buildings.founder[row])).filter(|_| !self.buildings.plain[row]);
        founder.and_then(|founder| founder.nation)
    }

    /// Kunci teks bangunan jenis ini kalau pemain mendirikannya sekarang.
    pub(crate) fn site_key(&self, player: u8, kind: BuildingKind) -> String {
        let state = &self.players[usize::from(player)];
        let nation = state.nation.filter(|_| !self.is_taken(player, kind));
        self.tables.data.building_key(nation, kind, state.age)
    }

    /// Bentuk khasnya tidak tersedia: hanya untuk yang pertama dan sudah terpakai, atau tidak dipinjam.
    fn is_taken(&self, player: u8, kind: BuildingKind) -> bool {
        let state = &self.players[usize::from(player)];
        state.built & 1 << kind as u32 != 0 && self.tables.data.is_single(state.nation, kind, state.age)
            || state.nation.is_some() && self.craft_of(player, kind).is_none()
    }

    /// Bangunan jenis ini sudah sebanyak yang dibolehkan (`ZAI-1`, `ZAI-6`). Kota punya batasnya sendiri.
    pub(crate) fn has_enough(&self, owner: u8, kind: BuildingKind) -> bool {
        let limit = if kind == BuildingKind::DataCenter {
            self.cities(owner).count() as i32 + self.tables.data.ai.centers.beyond_cities
        } else {
            match self.tables.building(kind).most {
                0 => return false,
                most => most.into(),
            }
        };
        let own = self
            .buildings
            .rows()
            .filter(|row| self.buildings.owner[*row] == owner && self.buildings.kind[*row] == kind);
        // Yang sedang diangkut gerobak tetap dihitung (`MovableCity`).
        let carts = self.units.rows().filter(|row| self.units.owner[*row] == owner);
        let moving = carts.filter(|row| self.freight_of(*row) == Some(kind));
        (own.count() + moving.count() + self.drained(owner, kind)) as i32 >= limit
    }

    /// Kota milik pemain ini yang sudah berdiri.
    pub(crate) fn cities(&self, owner: u8) -> impl Iterator<Item = usize> + '_ {
        self.buildings.rows().filter(move |row| self.buildings.owner[*row] == owner && self.is_city(*row))
    }

    /// Deposit yang akan dikerjakan bangunan ini kalau berdiri di sana: yang paling dekat.
    pub(crate) fn deposit_for(&self, kind: BuildingKind, corner: (i32, i32)) -> Option<Deposit> {
        let def = self.tables.building(kind);
        let Source::Deposits(wanted) = &def.source else { return None };
        self.deposit_cells(corner, def.size)
            .filter_map(|(distance, cell)| {
                let (deposit, amount) = self.map.deposit_at(cell)?;
                (amount > 0 && wanted.contains(&deposit)).then_some((distance, cell, deposit))
            })
            .min_by_key(|(distance, cell, _)| (*distance, *cell))
            .map(|(_, _, deposit)| deposit)
    }

    /// Petak dalam jangkauan pengumpul, dengan jarak kuadratnya dari tengah bangunan.
    pub(crate) fn deposit_cells(&self, corner: (i32, i32), size: u8) -> impl Iterator<Item = (i32, u32)> + '_ {
        let half = i32::from(size) / 2;
        let center = (corner.0 + half, corner.1 + half);
        self.map.disc(center, self.tables.data.rules.gather_radius + half).map(move |cell| {
            let (x, y) = self.map.cell_xy(cell);
            ((x - center.0).pow(2) + (y - center.1).pow(2), cell)
        })
    }

    /// Apakah pemain boleh mendirikan bangunan ini di sini. Biaya tidak diperiksa.
    #[must_use]
    pub fn can_place(&self, owner: u8, kind: BuildingKind, x: i32, y: i32) -> bool {
        self.site_refusal(owner, kind, x, y).is_none()
    }

    /// Mengapa bangunan ini tidak boleh berdiri di sini, atau `None` kalau boleh.
    #[must_use]
    pub fn site_refusal(&self, owner: u8, kind: BuildingKind, x: i32, y: i32) -> Option<SiteRefusal> {
        self.site_problem(owner, kind, (x, y), None)
    }

    /// `moved` berisi jarak minimal ke kota lain untuk bangunan yang hanya berpindah tempat. Yang seperti
    /// itu sudah pernah berdiri, jadi zaman dan batas kota tidak diperiksa lagi.
    pub(crate) fn site_problem(
        &self,
        owner: u8,
        kind: BuildingKind,
        (x, y): (i32, i32),
        moved: Option<i32>,
    ) -> Option<SiteRefusal> {
        let def = self.tables.building(kind);
        let player = self.players.get(usize::from(owner));
        let offered = self.is_offered(owner, kind) || self.is_raised(owner, kind);
        let open = |age: u8| offered && self.opens_at(owner, kind) <= age;
        if !player.is_some_and(|player| (moved.is_some() || open(player.age)) && !player.defeated) {
            return Some(SiteRefusal::Unavailable);
        }
        if moved.is_none() && self.has_enough(owner, kind) {
            return Some(SiteRefusal::Limit);
        }
        let unseen = |(x, y)| self.map.cell(x, y).is_some_and(|cell| !self.fog.explored(owner, cell));
        if footprint((x, y), def.size).any(unseen) {
            return Some(SiteRefusal::Unexplored);
        }
        let wet = footprint((x, y), def.size)
            .any(|(x, y)| self.map.cell(x, y).is_some_and(|cell| self.is_lake(owner, kind, cell)));
        let rooted = if wet {
            footprint((x, y), def.size).any(|at| self.is_anchored(at))
        } else if def.bridge {
            self.is_anchored((x, y))
        } else {
            def.on.is_empty() || !self.shore_spots((x, y), def.size).is_empty()
        };
        self.obstacle(owner, kind, (x, y)).or_else(|| self.border_refusal(owner, kind, (x, y), moved)).or_else(|| {
            if let Some(refusal) = self.wade_refusal(owner, kind, (x, y), def.size) {
                return Some(refusal);
            }
            if def.becomes.is_some() && !self.touches((x, y), kind, |cell| !self.is_water(cell)) {
                return Some(SiteRefusal::Detached);
            }
            if def.rule == Some(RuleId::Canal) && !self.touches((x, y), kind, |cell| self.is_water(cell)) {
                return Some(SiteRefusal::Landlocked);
            }
            if def.rule.is_some_and(|rule| !self.suits_rule(owner, rule, (x, y), def.size)) {
                return Some(SiteRefusal::Shore);
            }
            if matches!(def.source, Source::Deposits(_)) && self.deposit_for(kind, (x, y)).is_none() {
                Some(SiteRefusal::Deposit)
            } else if !self.is_beside(kind, (x, y)) {
                let sea = def.beside.as_ref().is_some_and(|beside| beside.waters > 0);
                Some(if sea { SiteRefusal::Shore } else { SiteRefusal::Beside })
            } else {
                (!rooted).then_some(if wet {
                    SiteRefusal::Adrift
                } else if def.bridge {
                    SiteRefusal::Unanchored
                } else {
                    SiteRefusal::Shore
                })
            }
        })
    }

    fn border_refusal(
        &self,
        owner: u8,
        kind: BuildingKind,
        corner: (i32, i32),
        moved: Option<i32>,
    ) -> Option<SiteRefusal> {
        let def = self.tables.building(kind);
        let town = kind == BuildingKind::TownCenter;
        if !(town || def.outside) {
            let foreign = || !self.is_unclaimed(owner, corner, def.size);
            let home = self.is_home_ground(owner, corner, def.size);
            return (!home).then(|| if foreign() { SiteRefusal::Foreign } else { SiteRefusal::Outside });
        }
        if town && moved.is_none() && self.city_count(owner) >= self.city_limit(owner) {
            return Some(SiteRefusal::CityLimit);
        }
        if def.unclaimed && self.cities_under(corner, def.size).next().is_some() {
            return Some(SiteRefusal::Claimed);
        }
        if !self.is_unclaimed(owner, corner, def.size) {
            return Some(SiteRefusal::Foreign);
        }
        let spacing = moved.unwrap_or(self.tables.data.rules.city_spacing);
        (town && !self.is_apart(corner, def.size, spacing)).then_some(SiteRefusal::CityClose)
    }

    /// Jembatan bersambung ke daratan atau ke jembatan lain.
    fn is_anchored(&self, (x, y): (i32, i32)) -> bool {
        let sides = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter_map(|(dx, dy)| self.map.cell(x + dx, y + dy));
        sides.into_iter().any(|cell| {
            let span = self.map.building_at(cell).and_then(|id| self.buildings.row(EntityId(id)));
            self.map.region(cell) != NO_REGION || span.is_some_and(|row| self.def_of(row).bridge)
        })
    }

    /// Medan yang diminta bangunan ini ada di dekat tapaknya, misalnya sungai untuk pembangkit air.
    fn is_beside(&self, kind: BuildingKind, (x, y): (i32, i32)) -> bool {
        let def = self.tables.building(kind);
        let Some(beside) = &def.beside else { return true };
        let around = footprint((x - beside.radius, y - beside.radius), def.size + 2 * beside.radius as u8);
        let mut cells = around.filter_map(|(x, y)| self.map.cell(x, y));
        let waters = |cell| {
            let lane = self.map.lane(Travel::Boat);
            lane.area(lane.region(cell)).cast_signed()
        };
        cells.any(|cell| {
            beside.terrain.contains(&self.map.terrain_at(cell)) && (beside.waters == 0 || waters(cell) >= beside.waters)
        })
    }

    /// Medan, bangunan, deposit, atau pasukan yang menghalangi tapak ini.
    pub(crate) fn obstacle(&self, owner: u8, kind: BuildingKind, (x, y): (i32, i32)) -> Option<SiteRefusal> {
        let def = self.tables.building(kind);
        let lane = self.map.lane(if def.on.is_empty() { Travel::Land } else { Travel::Boat });
        let hurdle = |(x, y)| {
            let Some(cell) = self.map.cell(x, y) else { return Some(SiteRefusal::Ground) };
            let taken = self.map.building_at(cell).is_some() || !def.bridge && self.map.deposit_at(cell).is_some();
            let terrain = self.tables.data.terrain(self.map.terrain_at(cell));
            let afloat = self.is_lake(owner, kind, cell) || self.may_wade(owner, kind, cell);
            let lane = if afloat { self.map.lane(Travel::Boat) } else { lane };
            let suits = afloat
                || terrain.is_some_and(|terrain| match def.source {
                    Source::Land(_, land) => {
                        crate::economy::land_yield(terrain, land) > 0 || self.is_terrace(owner, land, terrain.kind)
                    }
                    _ if !def.on.is_empty() => def.on.contains(&terrain.kind),
                    _ => terrain.buildable,
                });
            if taken {
                Some(SiteRefusal::Occupied)
            } else {
                (!suits || !lane.is_free(cell)).then_some(SiteRefusal::Ground)
            }
        };
        let inside = |row: usize| {
            let (ux, uy) = (self.units.x[row] / TILE, self.units.y[row] / TILE);
            (x..x + i32::from(def.size)).contains(&ux) && (y..y + i32::from(def.size)).contains(&uy)
        };
        let guarded = || !def.is_open() && self.units.rows().any(|row| self.units.owner[row] != owner && inside(row));
        let hurdle = footprint((x, y), def.size).find_map(hurdle);
        hurdle.or_else(|| guarded().then_some(SiteRefusal::Occupied))
    }

    /// Meletakkan bangunan tanpa memeriksa aturan. `done` untuk bangunan awal pertandingan.
    pub fn place_building(&mut self, owner: u8, kind: BuildingKind, x: i32, y: i32, done: bool) -> Option<EntityId> {
        let (size, open, seconds) = {
            let def = self.tables.building(kind);
            (def.size, def.is_open(), def.build_seconds)
        };
        let cells: Vec<u32> = footprint((x, y), size).map(|(x, y)| self.map.cell(x, y)).collect::<Option<_>>()?;
        let deposit = self.deposit_for(kind, (x, y));
        let row = self.buildings.insert(kind, owner, (x, y), size)?;
        if self.building_queues.len() <= row {
            self.building_queues.resize(row + 1, Vec::new());
        }
        self.building_queues[row].clear();
        let id = self.buildings.id(row);
        self.buildings.deposit[row] = deposit;
        (self.buildings.founder[row], self.buildings.plain[row]) = (owner, self.is_taken(owner, kind));
        self.players[usize::from(owner)].built |= 1 << kind as u32;
        self.appraise(row);
        let full = self.building_max_hp(row);
        (self.buildings.hp[row], self.buildings.work[row]) = if done { (full, seconds * 1000) } else { (full / 10, 0) };
        self.buildings.seen[row] = 1 << owner;
        for cell in &cells {
            self.map.set_building(*cell, id.0, !open);
        }
        // Tanggulnya ditimbun dulu, jadi ladang danau bisa dipijak sejak mulai dibangun.
        for cell in cells {
            if self.is_lake(owner, kind, cell) {
                self.map.set_bridge(cell, true);
            }
        }
        if !open {
            self.clear_site(row);
        }
        if done {
            self.finish_building(row);
        }
        Some(id)
    }

    /// Unit yang tidak bisa lagi berdiri di tapak ini dipindahkan ke tepinya.
    fn clear_site(&mut self, building: usize) {
        let shape = self.buildings.shape_of(building);
        for row in 0..self.units.len() {
            let here = (self.units.x[row], self.units.y[row]);
            if self.units.is_out(row) && shape.nearest_point(here) == here {
                self.step_aside(row);
            }
        }
    }

    /// Unit yang tidak bisa berada di petaknya sendiri pindah ke petak terbuka terdekat.
    pub(crate) fn step_aside(&mut self, row: usize) {
        let here = (self.units.x[row], self.units.y[row]);
        let way = self.way_of(row);
        let stands = self.map.lane(way).is_free_at(here.0, here.1);
        let cell = self.map.cell_at(here.0, here.1).filter(|_| !stands);
        let cell = cell.and_then(|cell| self.open_cell_near(way, self.region_of(row), cell, here));
        if let Some(cell) = cell {
            (self.units.x[row], self.units.y[row]) = self.map.cell_center(cell);
        }
    }

    /// Mengubah medan di tengah laga, misalnya air yang ditimbun. Kapal di atasnya menyingkir.
    pub(crate) fn reshape(&mut self, cells: &[u32], terrain: Terrain) {
        for cell in cells {
            self.map.set_terrain(*cell, terrain);
            self.events.push(Event::Ground { cell: *cell });
        }
        for row in 0..self.units.len() {
            let cell = self.map.cell_at(self.units.x[row], self.units.y[row]);
            if self.units.is_out(row) && cell.is_some_and(|cell| cells.contains(&cell)) {
                self.step_aside(row);
            }
        }
    }

    /// Bangunan selesai. Kelas unit yang baru pertama kali bisa dilatih langsung memakai lini zaman ini.
    pub(crate) fn finish_building(&mut self, row: usize) {
        if let Some(land) = self.def_of(row).becomes {
            return self.drain(row, land);
        }
        self.buildings.done[row] = true;
        self.raise_atoll(row);
        self.flood_canal(row);
        // Kota yang dipasang lagi tetap kota yang lama.
        let moved = std::mem::take(&mut self.buildings.shift[row]) > 0;
        if !moved {
            self.buildings.founded[row] = self.tick;
        }
        self.refresh_gains(self.buildings.owner[row].into());
        if self.shapes_borders(row) {
            self.redraw_borders();
        }
        self.set_span(row, true);
        let owner = usize::from(self.buildings.owner[row]);
        let age = self.players[owner].age;
        let def = self.def_of(row);
        let dropped = def.airdrop.iter().flat_map(|drop| &drop.classes);
        for class in def.trains.iter().chain(dropped).copied().collect::<Vec<_>>() {
            let line = self.tables.data.unit_in_line(class, age);
            if let Some(kind) = line.filter(|_| class.has_line() && self.players[owner].lines[class as usize] == 0) {
                self.players[owner].lines[class as usize] = self.tables.kinds[usize::from(kind)].age;
            }
        }
        if !moved {
            self.happen(owner as u8, Moment::Built(self.buildings.kind[row]), Some(row));
        }
    }

    /// Jembatan yang jadi membuka jalan di atas air, dan yang hancur menutupnya lagi.
    fn set_span(&mut self, row: usize, standing: bool) {
        let def = self.def_of(row);
        if def.bridge || !standing && def.is_open() {
            for (x, y) in self.buildings.footprint(row) {
                if let Some(cell) = self.map.cell(x, y) {
                    self.map.set_bridge(cell, standing);
                }
            }
        }
    }

    /// Batas wilayah bergantung pada bangunan ini.
    fn shapes_borders(&self, row: usize) -> bool {
        self.is_city(row) || self.def_of(row).territory > 0
    }

    pub(crate) fn damage_building(&mut self, id: u32, hit: i32, attacker: u8, by: Option<usize>) {
        let Some(row) = self.buildings.row(EntityId(id)).filter(|row| self.buildings.hp[*row] > 0) else { return };
        if self.is_lasting(row) {
            return;
        }
        if self.buildings.owner[row] == self.neutral() {
            self.provoke(attacker);
        }
        let hit = if self.is_national() { self.braced(row, hit, by) } else { hit };
        self.buildings.struck[row] = self.tick;
        self.buildings.hp[row] = (self.buildings.hp[row] - hit).max(0);
        if self.buildings.hp[row] == 0 {
            self.unload(EntityId(id));
        }
        let owner = self.buildings.owner[row];
        if self.is_city(row) && self.is_foe(owner, attacker) {
            self.happen(owner, Moment::Raid, Some(row));
        }
        if self.buildings.hp[row] > 0 || self.is_city(row) {
            // Kota ber-HP 0 menunggu direbut (`EKO-19`).
            return;
        }
        let def = self.def_of(row);
        let value = def.cost.total();
        self.loot(row, attacker, by);
        self.scorch(row, attacker);
        self.players[usize::from(owner)].razed |= 1 << self.buildings.kind[row] as u32;
        if let Some(by) = by {
            self.reward(by, value);
        }
        self.remove_building(row);
    }

    /// Kerusakan yang benar-benar diterima bangunan ini.
    fn braced(&self, row: usize, hit: i32, by: Option<usize>) -> i32 {
        let kind = self.buildings.kind[row];
        let from = by.map(|by| self.tables.kinds[usize::from(self.units.kind[by])].class);
        let less = self.site_total(row, |effect| match effect {
            Effect::DamageTaken { buildings, from: classes, percent, .. }
                if buildings.contains(&kind)
                    && (classes.is_empty() || from.is_some_and(|from| classes.contains(&from))) =>
            {
                *percent
            }
            _ => 0,
        });
        times(hit, (100 + less).max(10)).max(1)
    }

    pub(crate) fn remove_building(&mut self, row: usize) {
        let shape = self.buildings.shape_of(row);
        if !self.buildings.kind[row].is_wild() {
            self.events.push(Event::Collapse {
                at: (shape.x, shape.y),
                kind: self.buildings.kind[row],
                owner: self.buildings.owner[row],
                founder: self.buildings.founder[row],
                plain: self.buildings.plain[row],
                age: self.players[usize::from(self.buildings.owner[row])].age,
            });
        }
        self.take_down(row);
    }

    /// Menghilangkan bangunan dari peta tanpa menganggapnya runtuh.
    pub(crate) fn take_down(&mut self, row: usize) {
        let id = self.buildings.id(row).0;
        for (x, y) in self.buildings.footprint(row) {
            if let Some(cell) = self.map.cell(x, y) {
                self.map.set_building(cell, NO_BUILDING, false);
            }
        }
        self.set_span(row, false);
        self.refill_canal(row);
        self.clear_site(row);
        self.unload(EntityId(id));
        // Biaya pekerjaan yang belum selesai tidak dikembalikan.
        self.building_queues[row].clear();
        let shaped = self.shapes_borders(row);
        self.buildings.remove(row);
        if shaped {
            self.redraw_borders();
        }
        for unit in 0..self.units.len() {
            // Rute dagang mencari tujuan lain sendiri (`EKO-10`).
            if self.units.alive[unit] && self.units.site[unit] == id && self.units.task[unit] != Task::Trade {
                self.next_step(unit);
            }
            if self.units.target[unit] == id {
                self.units.target[unit] = NONE;
            }
        }
    }
}
