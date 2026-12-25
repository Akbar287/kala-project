//! Yang diketahui satu pemain tentang pertandingan. Bot hanya menerima ini, jadi ia tidak bisa
//! mengintip apa yang belum terlihat (`BOT-1`).

use crate::generate::direction;
use crate::lane::NO_REGION;
use crate::units::Task;
use crate::world::World;
use kala_data::{BuildingKind, Cost, Deposit, EntityId, GameData, Policy, Resource, Source, TILE, Travel, UnitClass};

#[derive(Clone, Copy)]
pub struct View<'a> {
    world: &'a World,
    player: u8,
}

/// Kesibukan satu unit sendiri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Duty {
    Idle,
    Moving,
    Fighting,
    Working(EntityId),
}

#[derive(Debug, Clone, Copy)]
pub struct OwnUnit {
    pub id: EntityId,
    pub class: UnitClass,
    pub at: (i32, i32),
    pub population: i32,
    pub armed: bool,
    /// Sisa HP dalam persen.
    pub health: i32,
    /// Radius suplainya dalam petak, atau 0 (`EKO-18`).
    pub supply: i32,
    /// Radius ia memulihkan prajurit atau memperbaiki mesin, dalam petak, atau 0.
    pub heal: i32,
    pub travel: Travel,
    /// Kapal nelayan.
    pub fishes: bool,
    /// Muatannya sekarang dan daya muatnya, dalam tempat populasi. 0 berarti bukan pengangkut prajurit.
    pub load: i32,
    pub capacity: i32,
    pub duty: Duty,
}

impl OwnUnit {
    /// Menyertai pasukan, jadi bukan pengintai.
    #[must_use]
    pub const fn is_support(&self) -> bool {
        self.supply > 0 || self.heal > 0
    }

    #[must_use]
    pub const fn is_ship(&self) -> bool {
        self.travel.is_water()
    }

    /// Kapal yang bisa membawa pasukan.
    #[must_use]
    pub const fn is_ferry(&self) -> bool {
        self.is_ship() && self.capacity > 0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OwnBuilding {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub center: (i32, i32),
    /// Petak sudut kiri atas tapaknya.
    pub corner: (i32, i32),
    pub done: bool,
    /// Sisa HP dalam persen.
    pub health: i32,
    pub queue: usize,
    /// Pekerja yang ditempatkan, termasuk yang masih di jalan, dan batasnya.
    pub staff: i32,
    pub places: i32,
    pub resource: Option<Resource>,
    /// Pasukan di dalamnya, dan tempat yang masih kosong (`TMP-7`).
    pub load: i32,
    pub room: i32,
}

impl OwnBuilding {
    /// Sudah jadi dan tidak lumpuh, jadi bisa melatih dan meneliti.
    #[must_use]
    pub const fn works(&self) -> bool {
        self.done && self.health > 0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EnemyUnit {
    pub class: UnitClass,
    pub travel: Travel,
    pub at: (i32, i32),
    pub population: i32,
    pub armed: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct EnemyBuilding {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub owner: u8,
    pub center: (i32, i32),
    /// Kota ber-HP 0 menunggu direbut.
    pub fallen: bool,
}

/// Catatan sekali pandang. Buffernya dipakai ulang.
#[derive(Debug, Clone, Default)]
pub struct Survey {
    pub units: Vec<OwnUnit>,
    pub buildings: Vec<OwnBuilding>,
    pub enemies: Vec<EnemyUnit>,
    pub enemy_buildings: Vec<EnemyBuilding>,
}

impl World {
    #[must_use]
    pub const fn view(&self, player: u8) -> View<'_> {
        View { world: self, player }
    }
}

impl View<'_> {
    #[must_use]
    pub const fn player(&self) -> u8 {
        self.player
    }

    #[must_use]
    pub const fn tick(&self) -> u32 {
        self.world.tick
    }

    #[must_use]
    pub const fn data(&self) -> &GameData {
        &self.world.tables.data
    }

    #[must_use]
    pub fn me(&self) -> &crate::Player {
        self.world.player(self.player)
    }

    #[must_use]
    pub const fn is_over(&self) -> bool {
        self.world.winner.is_some()
    }

    #[must_use]
    pub fn map_size(&self) -> i32 {
        self.world.map.size().into()
    }

    #[must_use]
    pub fn home(&self) -> Option<(i32, i32)> {
        self.world.city_center(self.player)
    }

    /// Pusat semua kota sendiri yang sudah berdiri, dari yang terlama, dan radius wilayahnya dalam petak.
    #[must_use]
    pub fn cities(&self) -> Vec<((i32, i32), i32)> {
        let mut own: Vec<usize> = self.world.cities(self.player).collect();
        own.sort_by_key(|row| (self.world.buildings.founded[*row], *row));
        let place = |row: usize| {
            let shape = self.world.buildings.shape_of(row);
            ((shape.x, shape.y), self.world.city_radius(row))
        };
        own.into_iter().map(place).collect()
    }

    /// Masih boleh mendirikan kota di zaman ini.
    #[must_use]
    pub fn has_room_for_city(&self) -> bool {
        self.world.city_count(self.player) < self.world.city_limit(self.player)
    }

    #[must_use]
    pub fn is_explored(&self, at: (i32, i32)) -> bool {
        self.world.map.cell_at(at.0, at.1).is_some_and(|cell| self.world.fog.explored(self.player, cell))
    }

    /// Tempat yang mungkin menjadi titik awal lawan. Bentuk peta ini diketahui semua pemain.
    pub fn start_guesses(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let side = self.map_size();
        let reach = side / 2 * self.data().map_kinds[self.world.map_kind].start_distance / 1000;
        (0..8).map(move |index| {
            let (dx, dy) = direction(index);
            let at = |way: i32| (side / 2 + way * reach / 1000) * TILE;
            (at(dx), at(dy))
        })
    }

    /// Lawan hanya bisa dicapai dengan kapal. Jenis peta diketahui semua pemain.
    #[must_use]
    pub fn is_overseas(&self) -> bool {
        self.data().map_kinds[self.world.map_kind].is_overseas()
    }

    /// Bisa ditempuh dengan berjalan kaki dari titik yang satu ke yang lain.
    #[must_use]
    pub fn is_linked(&self, a: (i32, i32), b: (i32, i32)) -> bool {
        let region = self.world.region_at(Travel::Land, a);
        region != NO_REGION && region == self.world.region_at(Travel::Land, b)
    }

    /// Pekerja dari `from` bisa sampai ke tepi tapak ini.
    #[must_use]
    pub fn can_walk_to(&self, from: (i32, i32), kind: BuildingKind, corner: (i32, i32)) -> bool {
        let size = i32::from(self.world.tables.building(kind).size);
        let center = |x: i32, y: i32| (x * TILE + TILE / 2, y * TILE + TILE / 2);
        let mut edge = (-1..=size).flat_map(|step| [(step, -1), (step, size), (-1, step), (size, step)]);
        edge.any(|(dx, dy)| self.is_linked(from, center(corner.0 + dx, corner.1 + dy)))
    }

    /// Petak ini perairan, dangkal atau dalam.
    #[must_use]
    pub fn is_water(&self, x: i32, y: i32) -> bool {
        self.world.map.cell(x, y).is_some_and(|cell| self.world.map.lane(Travel::Boat).region(cell) != NO_REGION)
    }

    #[must_use]
    pub fn can_place(&self, kind: BuildingKind, x: i32, y: i32) -> bool {
        self.world.can_place(self.player, kind, x, y)
    }

    /// Deposit yang akan dikerjakan bangunan ini di sini, dan jumlah yang sudah diketahui.
    #[must_use]
    pub fn deposit_value(&self, kind: BuildingKind, corner: (i32, i32)) -> Option<(Deposit, i32)> {
        let deposit = self.world.deposit_for(kind, corner)?;
        let size = self.world.tables.building(kind).size;
        let known =
            self.world.deposit_cells(corner, size).filter(|(_, cell)| self.world.fog.explored(self.player, *cell));
        let amounts = known.filter_map(|(_, cell)| self.world.map.deposit_at(cell));
        Some((deposit, amounts.filter(|(kind, _)| *kind == deposit).map(|(_, amount)| i32::from(amount)).sum()))
    }

    /// Kesuburan tapak ini untuk satu jenis lahan, dalam persen. 100 untuk bangunan lain (§4.4).
    #[must_use]
    pub fn fertility(&self, kind: BuildingKind, corner: (i32, i32)) -> i32 {
        let def = self.world.tables.building(kind);
        if let Source::Land(_, land) = def.source { self.world.yield_at(corner, def.size, land) } else { 100 }
    }

    /// Isi semua deposit yang sudah diketahui di sekitar satu petak.
    #[must_use]
    pub fn riches(&self, center: (i32, i32), radius: i32) -> i32 {
        let map = &self.world.map;
        let known = map.disc(center, radius).filter(|cell| self.world.fog.explored(self.player, *cell));
        known.filter_map(|cell| map.deposit_at(cell)).map(|(_, amount)| i32::from(amount)).sum()
    }

    /// Petak ini bebas dilalui dan tidak ditempati bangunan apa pun.
    #[must_use]
    pub fn is_clear(&self, x: i32, y: i32) -> bool {
        self.world
            .map
            .cell(x, y)
            .is_some_and(|cell| self.world.map.is_free(cell) && self.world.map.building_at(cell).is_none())
    }

    #[must_use]
    pub fn trainable(&self, building: BuildingKind) -> Vec<u8> {
        self.world.trainable(self.player, building)
    }

    /// Unit yang bisa dilatih di satu bangunan sendiri. Kapal besar butuh laut dalam di dekatnya.
    #[must_use]
    pub fn trainable_at(&self, building: EntityId) -> Vec<u8> {
        let row = self.world.buildings.row(building);
        row.map_or_else(Vec::new, |row| self.world.trainable_at(self.player, row))
    }

    #[must_use]
    pub fn researchable(&self, building: BuildingKind) -> Vec<u8> {
        self.world.researchable(self.player, building)
    }

    #[must_use]
    pub fn unit_cost(&self, kind: u8) -> Cost {
        self.world.unit_cost(self.player, kind)
    }

    #[must_use]
    pub fn building_cost(&self, kind: BuildingKind) -> Cost {
        self.world.building_cost(self.player, kind)
    }

    #[must_use]
    pub fn research_cost(&self, tech: u8) -> Cost {
        self.world.research_cost(self.player, tech)
    }

    /// Kota sendiri yang belum memilih spesialisasi, kalau zamannya sudah mengizinkan (`EKO-7`).
    #[must_use]
    pub fn unfocused_city(&self) -> Option<EntityId> {
        let open = self.me().age() >= self.data().rules.focus.age;
        let mut cities = self.world.cities(self.player).filter(|_| open);
        cities.find(|row| self.world.buildings.focus[*row].is_none()).map(|row| self.world.buildings.id(row))
    }

    /// Kebijakan ini bisa dipilih sekarang.
    #[must_use]
    pub fn may_choose(&self, policy: Policy) -> bool {
        let me = self.me();
        me.age >= self.world.policy_age(policy) && me.policy != Some(policy) && self.world.tick >= me.policy_until
    }

    #[must_use]
    pub fn upgrade_for(&self, class: UnitClass) -> Option<u8> {
        self.world.upgrade_for(self.player, class)
    }

    #[must_use]
    pub fn upgrade_cost(&self, kind: u8) -> Cost {
        self.world.upgrade_cost(kind)
    }

    #[must_use]
    pub fn advance_cost(&self) -> Option<Cost> {
        self.world.advance_cost(self.player)
    }

    #[must_use]
    pub fn quote(&self, sell: Resource, buy: Resource, amount: u16) -> i32 {
        self.world.quote(self.player, sell, buy, amount)
    }

    /// Pasar menerima barang ini di zaman sekarang (`EKO-9`).
    #[must_use]
    pub fn may_trade(&self, good: Resource) -> bool {
        good != Resource::Knowledge && World::is_open(good, self.me().age())
    }

    /// Mencatat semua milik sendiri dan semua lawan yang terlihat sekarang.
    pub fn survey(&self, out: &mut Survey) {
        let world = self.world;
        let (units, buildings) = (&world.units, &world.buildings);
        out.units.clear();
        out.buildings.clear();
        out.enemies.clear();
        out.enemy_buildings.clear();
        for row in buildings.rows() {
            let (owner, kind) = (buildings.owner[row], buildings.kind[row]);
            let shape = buildings.shape_of(row);
            let center = (shape.x, shape.y);
            if owner == self.player {
                let def = world.tables.building(kind);
                let resource = match &def.source {
                    Source::None => None,
                    Source::Land(resource, _) | Source::Indoor(resource) => Some(*resource),
                    Source::Deposits(_) => {
                        buildings.deposit[row].and_then(|kind| self.data().deposit(kind)).map(|def| def.resource)
                    }
                };
                let load = world.guests.get(row).copied().unwrap_or(0).into();
                // Pangkalan Udara hanya menampung pasukan payungnya sendiri.
                let open = buildings.done[row] && buildings.hp[row] > 0 && def.airdrop.is_none();
                let hold = def.hold.as_ref().filter(|_| open);
                out.buildings.push(OwnBuilding {
                    id: buildings.id(row),
                    kind,
                    center,
                    corner: ((shape.x - shape.half) / TILE, (shape.y - shape.half) / TILE),
                    done: buildings.done[row],
                    health: buildings.hp[row] * 100 / world.building_max_hp(row).max(1),
                    queue: world.building_queues[row].len(),
                    staff: 0,
                    places: def.workers.into(),
                    resource,
                    load,
                    room: hold.map_or(0, |hold| i32::from(hold.capacity) - load).max(0),
                });
            } else if buildings.seen[row] & (1 << self.player) != 0 {
                let fallen = buildings.hp[row] <= 0;
                out.enemy_buildings.push(EnemyBuilding { id: buildings.id(row), kind, owner, center, fallen });
            }
        }
        for row in units.rows_out() {
            let (owner, at) = (units.owner[row], (units.x[row], units.y[row]));
            let kind = usize::from(units.kind[row]);
            let (class, population) = (world.tables.kinds[kind].class, world.tables.kinds[kind].population);
            let armed = world.players[usize::from(owner)].fighters[kind].attack[0] > 0;
            if owner == self.player {
                let duty = match units.task[row] {
                    Task::Work => Duty::Working(EntityId(units.site[row])),
                    Task::Attack => Duty::Fighting,
                    _ if units.target[row] != crate::units::NONE => Duty::Fighting,
                    Task::Idle => Duty::Idle,
                    Task::Move | Task::AttackMove | Task::Board | Task::Fish | Task::Land => Duty::Moving,
                };
                if let Duty::Working(site) = duty
                    && let Ok(index) = out.buildings.binary_search_by_key(&site.slot(), |building| building.id.slot())
                {
                    out.buildings[index].staff += 1;
                }
                let def = &self.data().units[kind];
                let (supply, heal) = (def.supply, def.heal.as_ref().map_or(0, |heal| heal.radius));
                let hold = def.hold.as_ref().filter(|hold| hold.classes.contains(&UnitClass::Inf));
                let capacity = hold.map_or(0, |hold| i32::from(hold.capacity));
                let full = world.players[usize::from(owner)].fighters[kind].hp[usize::from(units.rank[row])];
                out.units.push(OwnUnit {
                    id: units.id(row),
                    class,
                    at,
                    population,
                    armed,
                    health: units.hp[row] * 100 / full.max(1),
                    supply,
                    heal,
                    travel: def.travel,
                    fishes: def.fishes > 0,
                    load: if capacity > 0 { world.load_of(units.id(row)) } else { 0 },
                    capacity,
                    duty,
                });
            } else if world.sees(self.player, at.0, at.1) {
                let travel = world.tables.kinds[kind].travel;
                out.enemies.push(EnemyUnit { class, travel, at, population, armed });
            }
        }
    }
}
