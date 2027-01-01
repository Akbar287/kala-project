//! Yang diketahui satu pemain tentang pertandingan. Bot hanya menerima ini, jadi ia tidak bisa
//! mengintip apa yang belum terlihat (`BOT-1`).

use crate::avoid::length;
use crate::buildings::footprint;
use crate::crisis::Warhead;
use crate::generate::direction;
use crate::lane::NO_REGION;
use crate::units::Task;
use crate::world::World;
use kala_data::{
    BuildingKind, Cost, Deposit, EntityId, Focus, Forecast, GameData, Pact, Policy, ProgramDef, Resource, Role, Source,
    Style, TICKS_PER_SECOND, TILE, Travel, UnitClass, When, sort_by_key,
};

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
    /// Berdagang atau mengumpulkan barang langka.
    Trading,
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
    /// Pengangkut barang di rute dagang, dan pedagang barang langka.
    pub trades: bool,
    pub collects: bool,
    /// Muatannya sekarang dan daya muatnya, dalam tempat populasi. 0 berarti bukan pengangkut prajurit.
    pub load: i32,
    pub capacity: i32,
    pub duty: Duty,
    /// Nomor jenisnya di data.
    pub kind: u8,
    /// Peran tokoh ini, dan kemampuannya siap dipakai (`BGS-8`). Mata-mata juga punya jeda.
    pub role: Option<Role>,
    pub ready: bool,
    /// Bangunan yang diangkut gerobak ini (`MovableCity`).
    pub freight: Option<BuildingKind>,
    /// Dinding benteng gerobak, jadi tidak bisa bergerak (`WagonFort`).
    pub planted: bool,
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

    /// Kapal yang hanya melihat-lihat: tanpa senjata, jala, muatan, atau dagangan.
    #[must_use]
    pub const fn is_scout(&self) -> bool {
        self.is_ship() && !self.armed && !self.fishes && !self.trades && !self.is_ferry()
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
    /// Bisa dilumpuhkan serangan siber (`ZAI-4`).
    pub wired: bool,
    /// Nomor jenisnya di data.
    pub kind: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct EnemyBuilding {
    pub id: EntityId,
    pub kind: BuildingKind,
    pub owner: u8,
    pub center: (i32, i32),
    /// Petak sudut kiri atas tapaknya.
    pub corner: (i32, i32),
    /// Kota ber-HP 0 menunggu direbut.
    pub fallen: bool,
}

/// Pemain yang sedang menghitung mundur menuju kemenangan (§8.3).
#[derive(Debug, Clone, Copy)]
pub struct Racer {
    pub player: u8,
    pub seconds: i32,
    /// Tempat proyeknya, kalau itu sebuah proyek.
    pub site: Option<(i32, i32)>,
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

impl<'a> View<'a> {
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
        self.world.is_over()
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
        sort_by_key(&mut own, |row| (self.world.buildings.founded[*row], *row));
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

    /// Petak ini terlihat sekarang.
    #[must_use]
    pub fn is_visible(&self, at: (i32, i32)) -> bool {
        self.world.sees(self.player, at.0, at.1)
    }

    /// Gaya main bangsa pemain ini, atau kosong untuk bangsa umum (`BOT-4`).
    #[must_use]
    pub fn styles(&self) -> &[Style] {
        let nation = self.me().nation.and_then(|nation| self.data().nations.get(usize::from(nation)));
        nation.map_or(&[], |nation| &nation.styles)
    }

    /// Kota sendiri yang bisa dibongkar sekarang juga, dan pusatnya (`MovableCity`).
    #[must_use]
    pub fn movable_cities(&self) -> Vec<(EntityId, (i32, i32))> {
        let world = self.world;
        let free = |row: &usize| {
            world.is_movable(*row) && world.buildings.shift[*row] == 0 && world.pack_refusal(*row).is_none()
        };
        let place =
            |row: usize| (world.buildings.id(row), (world.buildings.shape_of(row).x, world.buildings.shape_of(row).y));
        world.cities(self.player).filter(free).map(place).collect()
    }

    /// Bangunan yang diangkut gerobak boleh dipasang di sini.
    #[must_use]
    pub fn can_pitch(&self, kind: BuildingKind, corner: (i32, i32)) -> bool {
        let apart = self.data().rules.nomads.apart;
        self.world.site_problem(self.player, kind, corner, Some(apart)).is_none()
    }

    /// Tempat yang mungkin menjadi titik awal lawan. Bentuk peta ini diketahui semua pemain.
    pub fn start_guesses(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        let side = self.map_size();
        let reach = side / 2 * self.data().map_kinds[usize::from(self.world.map_kind)].start_distance / 1000;
        (0..8).map(move |index| {
            let (dx, dy) = direction(index);
            let at = |way: i32| (side / 2 + way * reach / 1000) * TILE;
            (at(dx), at(dy))
        })
    }

    /// Lawan hanya bisa dicapai dengan kapal. Jenis peta diketahui semua pemain.
    #[must_use]
    pub fn is_overseas(&self) -> bool {
        self.data().map_kinds[usize::from(self.world.map_kind)].is_overseas()
    }

    /// Ujung terowongan yang paling dekat dengan titik ini, dari bangunan sendiri (`Tunnels`).
    #[must_use]
    pub fn tunnel_toward(&self, from: EntityId, at: (i32, i32)) -> Option<(i32, i32)> {
        let world = self.world;
        world.buildings.row(from).filter(|row| world.has_tunnel(*row))?;
        let own = world.buildings.rows().filter(|row| world.buildings.owner[*row] == self.player);
        let ends = own.filter(|row| world.has_tunnel(*row)).map(|row| world.buildings.shape_of(row));
        let ends = ends.map(|shape| (shape.x, shape.y)).filter(|end| world.tunnel_end(from, *end).is_some());
        ends.min_by_key(|(x, y)| (length(x - at.0, y - at.1), *x, *y))
    }

    /// Cukup gerobak di antara unit ini untuk membentuk benteng (`WagonFort`).
    #[must_use]
    pub fn may_circle(&self, units: &[EntityId]) -> bool {
        let rows: Vec<usize> = units.iter().filter_map(|id| self.world.units.row(*id)).collect();
        self.world.may_circle(self.player, &rows)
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
        let Source::Land(resource, land) = def.source else { return 100 };
        let bonus = self.world.ground_bonus(self.player, kind, corner, resource);
        self.world.yield_at(self.player, corner, def.size, land) * (100 + bonus) / 100
    }

    /// Bangunan khas bangsa ini yang menguatkan lahan di sekitarnya, misalnya Subak (`BGS-3`).
    pub fn native_boosters(&self) -> impl Iterator<Item = BuildingKind> + '_ {
        let (nation, age) = (self.me().nation, self.me().age);
        let own = self
            .world
            .tables
            .natives()
            .filter(move |(owner, ages, _)| Some(*owner) == nation && (ages.0..=ages.1).contains(&age));
        let own = own.filter(|(_, _, def)| def.boost.is_some()).map(|(_, _, def)| def.kind);
        own.filter(|kind| self.world.craft_of(self.player, *kind).is_some())
    }

    /// Lahan sendiri yang belum dikuatkan apa pun, dan akan dikuatkan bangunan khas ini kalau berdiri di
    /// sudut itu. Tanpa sudut, semua lahan yang belum dikuatkan dihitung.
    #[must_use]
    pub fn fields_helped(&self, kind: BuildingKind, corner: Option<(i32, i32)>) -> i32 {
        let world = self.world;
        let def = world.tables.native(world.craft_of(self.player, kind), kind, self.me().age);
        let Some(boost) = &def.boost else { return 0 };
        let half = i32::from(def.size) * TILE / 2;
        let center = corner.map(|(x, y)| (x * TILE + half, y * TILE + half));
        let fields = world.buildings.rows().filter(|row| {
            let field = matches!(world.def_of(*row).source, Source::Land(_, land) if land == boost.land);
            let near = center.is_none_or(|center| {
                let shape = world.buildings.shape_of(*row);
                let out = |gap: i32| (gap.abs() - half).max(0);
                let gap = length(out(shape.x - center.0), out(shape.y - center.1)) - shape.half;
                gap <= boost.radius * TILE
            });
            field && near && world.buildings.owner[*row] == self.player && world.field_boost(*row, boost.land) == 0
        });
        fields.count() as i32
    }

    /// Jumlah pembangun yang dituntut kekuatan bangsa ini, misalnya gotong royong.
    #[must_use]
    pub fn crew_wanted(&self) -> Option<u8> {
        let powers = self.world.tables.powers_of(self.me().nation).iter().filter(|power| power.age <= self.me().age);
        let crews = powers.flat_map(|power| power.boon.when.parts());
        crews.filter_map(|part| if let When::Builders(hands) = part { Some(*hands) } else { None }).max()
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
        let mut kinds = self.offered(building);
        kinds.retain(|kind| self.world.swarm_refusal(self.player, *kind).is_none());
        kinds
    }

    /// Semua program AI yang dikenal, dan apakah sedang menyala atau dinyalakan (`ZAI-2`). Kosong sebelum
    /// zamannya.
    pub fn programs(&self) -> impl Iterator<Item = (u8, &'a ProgramDef, bool)> + use<'a> {
        let (world, player) = (self.world, self.player);
        let state = world.player(player);
        let open = world.has_ai(player);
        world.tables.programs(state.nation).filter(move |_| open).map(|(index, def)| {
            let on = state.future.programs.iter().any(|running| usize::from(running.program) == index);
            (index as u8, def, on)
        })
    }

    /// Program ini bisa dinyalakan sekarang.
    #[must_use]
    pub fn may_run(&self, def: &ProgramDef) -> bool {
        self.world.program_refusal(self.player, def).is_none() && self.me().can_pay(&def.price)
    }

    /// Jangkauan serangan siber dalam petak, kalau programnya menyala dan serangannya siap (`ZAI-4`).
    #[must_use]
    pub fn strike_reach(&self) -> Option<i32> {
        self.world.blow(self.player).filter(|_| self.world.strike_wait(self.player) == 0).map(|blow| blow.tiles)
    }

    /// Kepercayaan publik, perubahannya per menit di luar otonomi, dan nomor tingkat otonomi sekarang
    /// (`ZAI-5`). `None` sebelum zamannya.
    #[must_use]
    pub fn trust(&self) -> Option<(i32, i32, u8)> {
        let trust = self.world.trust(self.player)?;
        let rate = self.world.trust_rate(self.player) - self.world.autonomy(self.player).trust;
        Some((trust, rate, self.me().future.autonomy))
    }

    /// Otonomi sudah boleh diganti lagi.
    #[must_use]
    pub fn may_change_autonomy(&self) -> bool {
        self.me().future.autonomy_until <= self.tick()
    }

    /// Senjata strategis yang sedang meluncur. Semua pemain mengetahuinya (`TMP-8`).
    #[must_use]
    pub fn warheads(&self) -> &[Warhead] {
        self.world.warheads()
    }

    /// Pemain ini mengenal senjata strategis dan punya pangkalan yang bisa meluncurkannya.
    #[must_use]
    pub fn has_launcher(&self) -> bool {
        self.world.knows_weapon(self.player) && self.world.has_launch_base(self.player)
    }

    /// Senjata strategis pemain ini sudah siap, kalau harganya terbayar.
    #[must_use]
    pub fn may_launch(&self) -> bool {
        self.has_launcher() && self.world.launch_wait(self.player) == 0
    }

    /// Senjata berikutnya tidak akan memenuhi Jam Krisis (`ZAI-9`).
    #[must_use]
    pub fn dares_launch(&self) -> bool {
        let rules = &self.data().ai.crisis;
        self.world.crisis_clock().is_some_and(|clock| clock + rules.weapon < rules.limit)
    }

    /// Tempat ini boleh dijadikan sasaran senjata strategis.
    #[must_use]
    pub fn may_aim(&self, at: (i32, i32)) -> bool {
        self.world.may_aim(self.player, at)
    }

    /// Pemain lain yang sedang menghitung mundur menuju kemenangan. Semua pemain mengetahuinya (§8.3).
    #[must_use]
    pub fn racers(&self) -> Vec<Racer> {
        let world = self.world;
        let projects = world.projects().iter().map(|project| Racer {
            player: project.by,
            seconds: world.project_seconds() - project.work,
            site: world.center_of(project.site),
        });
        let races = world.races().map(|(player, _, seconds)| Racer { player, seconds, site: None });
        projects.chain(races).filter(|racer| racer.player != self.player).collect()
    }

    /// Pusat data untuk proyek Superinteligensi Selaras, dan perkiraan hasilnya, kalau proyeknya bisa
    /// dimulai sekarang. Yang dipilih paling dekat dengan kota pertama. Harganya tidak diperiksa (`ZAI-8`).
    #[must_use]
    pub fn project_offer(&self) -> Option<(EntityId, Forecast)> {
        let world = self.world;
        let rows = world.buildings.rows().filter(|row| world.hosts_project(self.player, *row));
        let home = self.home().filter(|_| world.project_refusal(self.player).is_none())?;
        let far = |row: usize| {
            let shape = world.buildings.shape_of(row);
            let (dx, dy) = (i64::from(shape.x - home.0), i64::from(shape.y - home.1));
            dx * dx + dy * dy
        };
        let site = rows.min_by_key(|row| (far(*row), *row))?;
        Some((world.buildings.id(site), world.project_forecast(self.player)))
    }

    /// Kejayaan sendiri, dan yang dibutuhkan untuk menang (`PETA-7`).
    #[must_use]
    pub fn glory(&self) -> (i32, i32) {
        (self.world.glory(self.player), self.world.glory_goal())
    }

    #[must_use]
    pub fn pact_with(&self, other: u8) -> Pact {
        self.world.pact(self.player, other)
    }

    #[must_use]
    pub fn is_beaten(&self, player: u8) -> bool {
        self.world.player(player).is_defeated()
    }

    /// Bangunan jenis ini masih boleh ditambah (`ZAI-1`, `ZAI-6`).
    #[must_use]
    pub fn has_room_for(&self, kind: BuildingKind) -> bool {
        !self.world.has_enough(self.player, kind)
    }

    fn offered(&self, building: BuildingKind) -> Vec<u8> {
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

    /// Bangunan ini boleh didirikan pemain ini, kalau zamannya sudah sampai.
    #[must_use]
    pub fn is_offered(&self, kind: BuildingKind) -> bool {
        self.world.is_offered(self.player, kind)
    }

    /// Zaman bangunan ini terbuka untuk pemain ini.
    #[must_use]
    pub fn opens_at(&self, kind: BuildingKind) -> u8 {
        self.world.opens_at(self.player, kind)
    }

    #[must_use]
    pub fn building_cost(&self, kind: BuildingKind) -> Cost {
        self.world.building_cost(self.player, kind)
    }

    #[must_use]
    pub fn research_cost(&self, tech: u8) -> Cost {
        self.world.research_cost(self.player, tech)
    }

    /// Sisa riset sendiri yang paling lama, dalam detik.
    #[must_use]
    pub fn research_left(&self) -> Option<i32> {
        let site = self.world.longest_research(self.player)?;
        let left = self.world.building_queues[site][0].ticks - self.world.buildings.progress[site];
        Some((left / TICKS_PER_SECOND).cast_signed())
    }

    /// Cendekia ini boleh belajar di bangunan itu, dan belum ada tokoh lain di dalamnya.
    #[must_use]
    pub fn may_study(&self, unit: EntityId, building: EntityId) -> bool {
        let row = self.world.units.row(unit);
        let empty = !self.world.is_occupied(building) && self.world.hero_inside(building).is_none();
        empty && row.is_some_and(|row| self.world.studies_in(row, building))
    }

    /// Sudah ada yang bekerja di dalam bangunan ini.
    #[must_use]
    pub fn is_staffed(&self, building: EntityId) -> bool {
        self.world.is_occupied(building)
    }

    /// Kota sendiri yang masih punya tempat untuk spesialisasi, kalau zamannya sudah mengizinkan (`EKO-7`),
    /// dan spesialisasinya yang sudah ada.
    #[must_use]
    pub fn unfocused_city(&self) -> Option<(EntityId, Option<Focus>)> {
        let open = self.me().age() >= self.data().rules.focus.age;
        let mut cities = self.world.cities(self.player).filter(|_| open);
        cities.find_map(|row| {
            let [first, second] = self.world.focuses(row).map(|own| own.map(|(focus, _)| focus));
            let room = first.is_none() || second.is_none() && self.world.has_two_trades(row);
            room.then_some((self.world.buildings.id(row), first))
        })
    }

    /// Kota sendiri yang belum memilih bonus lokalnya (`LocalBonus`).
    #[must_use]
    pub fn undecided_city(&self) -> Option<EntityId> {
        let mut cities = self.world.cities(self.player);
        cities.find(|row| self.world.may_pick_local(*row)).map(|row| self.world.buildings.id(row))
    }

    /// Ibu kota yang masih bisa memilih bangunan pinjaman (`BorrowedBuilding`).
    #[must_use]
    pub fn undecided_loan(&self) -> Option<EntityId> {
        let capital = self.world.capital(self.player).filter(|_| !self.world.loans(self.player).is_empty());
        capital.map(|row| self.world.buildings.id(row))
    }

    /// Bangunan ini akan berdiri di atas air di sini, dan bangsanya boleh melakukannya (`BuildOnWater`,
    /// `AtollCity`).
    #[must_use]
    pub fn may_wade(&self, kind: BuildingKind, corner: (i32, i32)) -> bool {
        let size = self.world.tables.building(kind).size;
        let mut cells = footprint(corner, size).filter_map(|(x, y)| self.world.map.cell(x, y));
        cells.any(|cell| self.world.may_wade(self.player, kind, cell))
    }

    /// Daratan di sekeliling petak ini, untuk memilih air yang paling terkurung (`Polder`).
    #[must_use]
    pub fn land_around(&self, corner: (i32, i32)) -> i32 {
        let around = footprint((corner.0 - 1, corner.1 - 1), 3).filter_map(|(x, y)| self.world.map.cell(x, y));
        around.filter(|cell| !self.world.is_water(*cell)).count() as i32
    }

    /// Benteng di sini akan menutup air di sampingnya dengan rantai (`RiverChain`).
    #[must_use]
    pub fn chains_water(&self, kind: BuildingKind, corner: (i32, i32)) -> bool {
        self.world.would_chain(self.player, kind, corner)
    }

    /// Riset sendiri berikutnya gratis (`FreeFirstTech`).
    #[must_use]
    pub fn has_free_tech(&self) -> bool {
        self.world.has_free_tech(self.player)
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
        self.world.upgrade_cost(self.player, kind)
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

    /// Hasil per menit rute dagang terbaik yang masih kosong untuk unit ini (`EKO-10`).
    #[must_use]
    pub fn route_offer(&self, kind: u8) -> Option<i32> {
        self.world.route_offer(self.player, kind)
    }

    /// Tujuan terbaik untuk karavan atau pedagang ini: ujung rute, atau barang langka terdekat.
    #[must_use]
    pub fn errand(&self, unit: EntityId) -> Option<EntityId> {
        let row = self.world.units.row(unit)?;
        self.world.errand(row).map(|site| self.world.buildings.id(site))
    }

    /// Barang langka yang dikenal, masih bisa diambil, dan bisa dicapai dengan berjalan dari sini
    /// (`EKO-11`).
    #[must_use]
    pub fn free_goods(&self, from: (i32, i32)) -> usize {
        let place = |site: &usize| (self.world.buildings.shape_of(*site).x, self.world.buildings.shape_of(*site).y);
        self.world.free_goods(self.player).filter(|site| self.is_linked(from, place(site))).count()
    }

    /// Kubu tentara bayaran yang dikenal, masih berisi, dan bisa dicapai dari sini (`EKO-21`).
    #[must_use]
    pub fn camps(&self, from: (i32, i32)) -> Vec<(EntityId, (i32, i32))> {
        let buildings = &self.world.buildings;
        let open = self.known(BuildingKind::Camp, from).filter(|row| buildings.store[*row] > 0);
        open.map(|row| (buildings.id(row), (buildings.shape_of(row).x, buildings.shape_of(row).y))).collect()
    }

    /// Reruntuhan yang dikenal, belum digali siapa pun, dan bisa dicapai dari sini (`EKO-15`).
    #[must_use]
    pub fn ruins(&self, from: (i32, i32)) -> Vec<(i32, i32)> {
        let shapes = self.known(BuildingKind::Ruins, from).map(|row| self.world.buildings.shape_of(row));
        shapes.map(|shape| (shape.x, shape.y)).collect()
    }

    fn known(&self, kind: BuildingKind, from: (i32, i32)) -> impl Iterator<Item = usize> {
        let (buildings, eye) = (&self.world.buildings, 1 << self.player);
        let region = self.world.region_at(Travel::Land, from);
        let known = buildings.rows().filter(move |row| buildings.kind[*row] == kind && buildings.seen[*row] & eye != 0);
        known.filter(move |row| self.world.door(Travel::Land, region, *row, from).is_some())
    }

    /// Harga menyewa satu tentara kelas ini, atau `None` kalau belum bisa.
    #[must_use]
    pub fn hire_cost(&self, class: UnitClass) -> Option<Cost> {
        self.world.mercenary(self.player, class).map(|(_, cost)| cost)
    }

    /// Kota netral yang sudah dikenal.
    #[must_use]
    pub fn known_towns(&self) -> usize {
        let towns = self.world.neutral_towns().map(|row| self.world.buildings.id(row));
        towns.filter(|town| self.world.has_seen(self.player, *town)).count()
    }

    /// Lawan yang masih bertahan, dan hubungannya sekarang (`EKO-13`).
    pub fn rivals(&self) -> impl Iterator<Item = (u8, Pact)> + '_ {
        let others = (0..self.world.player_count()).filter(|other| *other != self.player);
        let standing = others.filter(|other| !self.world.player(*other).is_defeated());
        standing.map(|other| (other, self.world.pact(self.player, other)))
    }

    /// Tawaran pemain itu yang belum dijawab.
    #[must_use]
    pub fn offer_from(&self, other: u8) -> Option<Pact> {
        self.world.bond(other, self.player).offer
    }

    /// Tawaran sendiri yang belum dijawab pemain itu.
    #[must_use]
    pub fn offer_to(&self, other: u8) -> Option<Pact> {
        self.world.bond(self.player, other).offer
    }

    /// Perjanjian dengan pemain itu sedang diakhiri.
    #[must_use]
    pub fn is_ending(&self, other: u8) -> bool {
        self.world.bond(self.player, other).lapse > 0
    }

    #[must_use]
    pub fn may_agree(&self, other: u8, pact: Pact) -> bool {
        self.world.may_agree(self.player, other, pact)
    }

    /// Skor yang terlihat semua pemain di bilah atas (`PETA-9`).
    #[must_use]
    pub fn score(&self, player: u8) -> i32 {
        self.world.score(player)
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
                let hold = world.hold_of(buildings.id(row)).filter(|_| open);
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
            } else if buildings.seen[row] & (1 << self.player) != 0
                && world.is_foe(self.player, owner)
                && !kind.is_wild()
                && !world.is_lasting(row)
            {
                let (fallen, corner) = (buildings.hp[row] <= 0, (buildings.x[row], buildings.y[row]));
                out.enemy_buildings.push(EnemyBuilding { id: buildings.id(row), kind, owner, center, corner, fallen });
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
                    Task::Move
                    | Task::AttackMove
                    | Task::Board
                    | Task::Fish
                    | Task::Land
                    | Task::Settle
                    | Task::Sabotage => Duty::Moving,
                    Task::Trade | Task::Collect => Duty::Trading,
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
                let full = world.unit_max_hp(row);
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
                    trades: def.trades > 0,
                    collects: def.collects > 0,
                    load: if capacity > 0 { world.load_of(units.id(row)) } else { 0 },
                    capacity,
                    duty,
                    role: def.role,
                    kind: kind as u8,
                    ready: (def.is_hero() || def.knack.intrusion().is_some()) && units.ready[row] <= world.tick,
                    freight: world.freight_of(row),
                    planted: world.is_planted(row),
                });
            } else if world.is_foe(self.player, owner)
                && world.sees(self.player, at.0, at.1)
                && !world.is_hidden_from(self.player, row)
            {
                let travel = world.tables.kinds[kind].travel;
                let wired = world.tables.kinds[kind].robot;
                out.enemies.push(EnemyUnit { class, travel, at, population, armed, wired, kind: kind as u8 });
            }
        }
    }
}
