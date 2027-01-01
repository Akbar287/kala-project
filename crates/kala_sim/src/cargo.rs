//! Unit di dalam bangunan atau kendaraan. Satu mekanisme untuk garnisun (`TMP-7`) dan semua angkutan.
//!
//! Unit yang berada di dalam tetap memakai tempat populasi, tetapi tidak ada di peta: tidak terlihat,
//! tidak bisa diserang, dan tidak bisa diperintah sampai diturunkan.

use crate::avoid::length;
use crate::lane::NO_REGION;
use crate::units::{NO_GOAL, NONE, Step, Task};
use crate::world::World;
use kala_data::{Effect, EntityId, Hold, Kin, TILE, Travel, UnitClass, sort_by_key};

/// Jarak dari tepi yang cukup untuk masuk.
const DOOR: i32 = 2 * TILE;

/// Tempat kapal bertemu penumpangnya.
#[derive(Clone, Copy)]
struct Pier {
    /// Petak daratan tempat penumpang menunggu.
    shore: u32,
    /// Petak air tempat kapalnya merapat, kalau ia perlu bergeser.
    berth: Option<u32>,
}

impl World {
    /// Daya muat satu bangunan yang sudah jadi atau satu kendaraan.
    pub(crate) fn hold_of(&self, id: EntityId) -> Option<&Hold> {
        if id.is_building() {
            let row = self.buildings.row(id).filter(|row| self.buildings.done[*row] && self.buildings.hp[*row] > 0)?;
            self.def_of(row).hold.as_ref().or_else(|| self.lent_hold(row))
        } else {
            let row = self.units.row(id)?;
            self.tables.data.units[usize::from(self.units.kind[row])].hold.as_ref()
        }
    }

    fn guest_rows(&self, id: EntityId) -> impl Iterator<Item = usize> + '_ {
        self.units.rows().filter(move |row| self.units.inside[*row] == id.0)
    }

    /// Unit yang sedang berada di dalam.
    #[must_use]
    pub fn guests_of(&self, id: EntityId) -> Vec<EntityId> {
        self.guest_rows(id).map(|row| self.units.id(row)).collect()
    }

    /// Tempat yang sudah terpakai. Unit besar memakai tempat sebanyak populasinya.
    pub(crate) fn load_of(&self, id: EntityId) -> i32 {
        self.guest_rows(id).map(|row| self.room_for(row)).sum()
    }

    pub(crate) fn room_for(&self, row: usize) -> i32 {
        self.tables.kinds[usize::from(self.units.kind[row])].population.max(1)
    }

    /// Unit ini boleh masuk, kalau masih ada tempat. Pasukan payung hanya bisa dilatih di pangkalannya.
    pub(crate) fn fits(&self, row: usize, into: EntityId) -> bool {
        let class = self.tables.kinds[usize::from(self.units.kind[row])].class;
        if self.drops(into, class) {
            return false;
        }
        if self.perches(row, into) || self.studies_in(row, into) {
            return true;
        }
        let floats = self.travel_of(row).is_water();
        !floats && self.units.id(row) != into && self.hold_of(into).is_some_and(|hold| hold.classes.contains(&class))
    }

    /// Masih ada `needed` tempat di dalam.
    pub(crate) fn has_room(&self, into: EntityId, needed: i32) -> bool {
        self.capacity_of(into).is_some_and(|capacity| capacity - self.load_of(into) >= needed)
    }

    /// Daya muatnya sekarang, setelah bonus pemiliknya.
    pub(crate) fn capacity_of(&self, id: EntityId) -> Option<i32> {
        let hold = self.hold_of(id)?;
        let row = self.units.row(id);
        Some(row.map_or_else(
            || hold.capacity.into(),
            |row| self.players[usize::from(self.units.owner[row])].fighters[usize::from(self.units.kind[row])].hold,
        ))
    }

    /// Unit ini boleh menumpang di atas kendaraan itu, walaupun kendaraannya bukan pengangkut.
    fn perches(&self, row: usize, into: EntityId) -> bool {
        let hops = self.tables.data.units[usize::from(self.units.kind[row])].knack.hops;
        let Some(host) = self.units.row(into).filter(|host| hops && *host != row) else { return false };
        let def = &self.tables.data.units[usize::from(self.units.kind[host])];
        let room = usize::from(self.tables.data.rules.natives.perch);
        def.is_kin(Kin::Vehicle) && self.guest_rows(into).filter(|guest| *guest != row).count() < room
    }

    pub(crate) fn order_board(&mut self, player: u8, rows: &[usize], into: EntityId, queued: bool) {
        if !self.admits(player, into) {
            return;
        }
        let Some(shape) = self.shape(into.0) else { return };
        let ship = self.units.row(into).filter(|ship| self.travel_of(*ship).is_water());
        let mut pier: Option<(u16, Pier)> = None;
        for &row in rows {
            if !self.fits(row, into) {
                continue;
            }
            let region = self.region_of(row);
            let (goal, near) = if self.travel_of(row).is_air() {
                // Pesawat langsung menuju tempat mendaratnya di mana pun.
                (self.map.cell_at(shape.x, shape.y), TILE)
            } else if let Some(ship) = ship {
                // Penumpang dari pulau yang sama bertemu kapal di satu pantai.
                if pier.is_none_or(|(at, _)| at != region) {
                    let Some(found) = self.pier(ship, row) else { continue };
                    if let (None, Some(berth)) = (pier, found.berth) {
                        self.order_move(&[ship], self.map.cell_center(berth), Task::Move, true);
                    }
                    pier = Some((region, found));
                }
                (pier.map(|(_, pier)| pier.shore), TILE)
            } else {
                let here = (self.units.x[row], self.units.y[row]);
                let door = shape.nearest_point(here);
                let cell = self.map.cell_at(door.0, door.1);
                (cell.and_then(|cell| self.open_cell_near(Travel::Land, region, cell, here)), 3 * TILE)
            };
            let Some(goal) = goal else { continue };
            let slot = self.map.cell_center(goal);
            self.give(row, Step { task: Task::Board, site: into.0, goal, slot, near }, queued);
        }
    }

    /// Pantai tempat penumpang bisa naik ke satu kapal: tempat merapat yang paling dekat dengan kapalnya
    /// dan bersebelahan dengan daratan yang bisa dicapai penumpang, jadi bukan yang tertutup dermaga.
    fn pier(&mut self, ship: usize, walker: usize) -> Option<Pier> {
        let (region, waters) = (self.region_of(walker), self.region_of(ship));
        let (sea, land) = (self.map.lane(self.way_of(ship)), self.map.lane(Travel::Land));
        let from = land.cell_at(self.units.x[walker], self.units.y[walker])?;
        // Kapal yang sedang berlayar menjemput setelah sampai di tujuannya.
        let moored = self.units.task[ship] == Task::Idle;
        let end = if moored { NO_GOAL } else { self.units.goal[ship] };
        let here = if end == NO_GOAL { sea.cell_at(self.units.x[ship], self.units.y[ship])? } else { end };
        let apart = |a: u32, b: u32| {
            let ((ax, ay), (bx, by)) = (sea.cell_xy(a), sea.cell_xy(b));
            (ax - bx).pow(2) + (ay - by).pow(2)
        };
        // Satu petak lebih dekat dari jarak naik, supaya kapal yang sedikit terdorong tetap terjangkau.
        let reach = (self.tables.data.rules.naval.landing_reach - 1).max(1);
        let coast = land.nearest_in(region, here)?;
        let mut closed = Vec::new();
        for center in [here, sea.nearest_in(waters, coast)?] {
            let mut berths: Vec<u32> = sea.disc(sea.cell_xy(center), 12).collect();
            berths.retain(|cell| sea.is_free(*cell) && sea.region(*cell) == waters && self.is_water(*cell));
            sort_by_key(&mut berths, |cell| (apart(*cell, here), *cell));
            for berth in berths {
                let mut shores: Vec<u32> = land.disc(land.cell_xy(berth), reach).collect();
                shores.retain(|cell| land.is_free(*cell) && land.region(*cell) == region && !closed.contains(cell));
                sort_by_key(&mut shores, |cell| (apart(*cell, berth), *cell));
                for shore in shores {
                    let flow = &mut self.flow[Travel::Land as usize];
                    let field = flow.ensure(land, shore);
                    if flow.walk_cost(field, land, from).is_some() {
                        return Some(Pier { shore, berth: (berth != here).then_some(berth) });
                    }
                    closed.push(shore);
                }
            }
        }
        Some(Pier { shore: coast, berth: None })
    }

    /// Jarak dari tepi yang cukup untuk naik. Ke kapal lebih jauh, karena harus lewat air dangkal.
    fn doorway(&self, into: EntityId) -> i32 {
        let ship = self.units.row(into).is_some_and(|row| self.travel_of(row).is_water());
        if ship { self.tables.data.rules.naval.landing_reach * TILE } else { DOOR }
    }

    /// Mendekat ke satu tempat di daratan, lalu menurunkan muatan di sana. `berths` berisi tempat merapat
    /// kapal lain dalam rombongan yang sama. `false` kalau unit ini bukan pengangkut atau tujuannya air.
    pub(crate) fn order_landing(&mut self, row: usize, at: (i32, i32), queued: bool, berths: &mut Vec<u32>) -> bool {
        let (way, region) = (self.way_of(row), self.region_of(row));
        let (floats, lane) = (way.travel.is_water(), self.map.lane(way));
        let Some(to) = lane.cell_at(at.0, at.1) else { return false };
        let lands = |hold: &Hold| !hold.classes.contains(&UnitClass::Air);
        if !self.hold_of(self.units.id(row)).is_some_and(lands)
            || (floats && (self.map.region(to) == NO_REGION || self.map.lane(way.travel).region(to) != NO_REGION))
        {
            return false;
        }
        let Some(nearest) = lane.nearest_in(region, to) else { return false };
        let apart = |a: u32, b: u32| {
            let ((ax, ay), (bx, by)) = (lane.cell_xy(a), lane.cell_xy(b));
            (ax - bx).pow(2) + (ay - by).pow(2)
        };
        let beach = |cell: &u32| self.map.disc(lane.cell_xy(*cell), 2).any(|cell| self.map.is_free(cell));
        let berth = lane
            .disc(lane.cell_xy(nearest), 12)
            .filter(|cell| lane.is_free(*cell) && lane.region(*cell) == region && beach(cell))
            .filter(|cell| !floats || self.is_water(*cell))
            .filter(|cell| berths.iter().all(|other| apart(*cell, *other) >= 4))
            .min_by_key(|cell| (apart(*cell, nearest), *cell));
        let goal = berth.unwrap_or(nearest);
        berths.push(goal);
        let slot = lane.cell_center(goal);
        self.give(row, Step { task: Task::Land, site: to, goal, slot, near: 2 * TILE }, queued);
        true
    }

    /// Kapal sampai di pantai: muatannya turun, lalu berjalan ke tempat yang ditunjuk.
    pub(crate) fn come_ashore(&mut self, row: usize) {
        let (id, to) = (self.units.id(row), self.map.cell_center(self.units.site[row]));
        let rows: Vec<usize> = self.guest_rows(id).collect();
        self.unload(id);
        let ashore: Vec<usize> = rows.into_iter().filter(|row| self.units.is_out(*row)).collect();
        self.order_move(&ashore, to, Task::Move, false);
        self.next_step(row);
    }

    /// Kendaraan hancur: muatan kendaraan darat turun, muatan kapal ikut tenggelam.
    pub(crate) fn lose_cargo(&mut self, id: EntityId) {
        let carries = self.hold_of(id).is_some() || self.is_national();
        let Some(row) = self.units.row(id).filter(|_| carries) else { return };
        if !self.travel_of(row).is_water() {
            self.unload(id);
        }
        for guest in self.guest_rows(id).collect::<Vec<_>>() {
            self.break_squad(guest);
            self.remove_unit(guest, false);
        }
    }

    /// Unit yang sudah sampai di pintu masuk, selama masih ada tempat.
    pub(crate) fn board_units(&mut self) {
        for row in 0..self.units.len() {
            if !self.units.alive[row] || self.units.task[row] != Task::Board {
                continue;
            }
            let into = EntityId(self.units.site[row]);
            let own = self.admits(self.units.owner[row], into);
            let Some(shape) = self.shape(into.0).filter(|_| own && self.fits(row, into)) else {
                self.next_step(row);
                continue;
            };
            let here = (self.units.x[row], self.units.y[row]);
            if shape.distance(here) > self.doorway(into) + shape.radius {
                // Kapal Induk boleh sambil berlayar: pesawatnya mengejar.
                if self.travel_of(row).is_air()
                    && let Some(cell) = self.map.cell_at(shape.x, shape.y)
                {
                    self.units.goal[row] = cell;
                    (self.units.slot_x[row], self.units.slot_y[row]) = (shape.x, shape.y);
                }
                continue;
            }
            let guest = self.studies_in(row, into) && !self.is_occupied(into);
            if guest || self.perches(row, into) || self.has_room(into, self.room_for(row)) {
                self.unit_queues[row].clear();
                self.units.idle(row);
                self.units.inside[row] = into.0;
            } else {
                self.next_step(row);
            }
        }
    }

    /// Menurunkan semua muatan di sekitar tempatnya sekarang. Kapal harus dekat dengan daratan.
    pub(crate) fn unload(&mut self, id: EntityId) {
        let Some(row) = self.units.row(id) else { return self.vacate(id, None) };
        let here = (self.units.x[row], self.units.y[row]);
        let rows: Vec<usize> = self.guest_rows(id).collect();
        let far = |cell: u32| {
            let (x, y) = self.map.cell_center(cell);
            length(x - here.0, y - here.1) > self.doorway(id) + TILE / 2
        };
        let shore = self.map.cell_at(here.0, here.1).and_then(|cell| self.map.nearest_free(cell));
        let ashore = !self.travel_of(row).is_water() || shore.is_some_and(|cell| !far(cell));
        let (flyers, walkers): (Vec<usize>, Vec<usize>) =
            rows.into_iter().partition(|row| self.travel_of(*row).is_air());
        self.set_down(Travel::Air, &flyers, here);
        if ashore {
            self.set_down(Travel::Land, &walkers, here);
        }
        if self.travel_of(row).is_water() {
            for walker in walkers {
                if self.units.is_out(walker) {
                    self.units.landed[walker] = self.tick;
                }
            }
        }
    }

    /// Mengosongkan satu bangunan, atau hanya dari milik satu pemain.
    pub(crate) fn vacate(&mut self, id: EntityId, whose: Option<u8>) {
        let Some(shape) = self.shape(id.0) else { return };
        let (x, y) = (shape.x, shape.y + shape.half + TILE);
        // Penumpang kereta yang belum sampai hanya ikut turun kalau stasiunnya hancur.
        let ruined = self.buildings.row(id).is_some_and(|row| self.buildings.hp[row] <= 0);
        let own = |row: &usize| whose.is_none_or(|player| self.units.owner[*row] == player);
        let (mut rows, flying): (Vec<usize>, Vec<usize>) =
            self.guest_rows(id).filter(own).partition(|row| self.units.ride[*row] == 0);
        if ruined && self.launches(id) {
            // Yang sudah terbang tetap mendarat di tujuannya.
            for row in flying {
                self.touch_down(&[row], (self.units.x[row], self.units.y[row]));
            }
        } else if ruined {
            rows.extend(flying);
            sort_by_key(&mut rows, |row| *row);
        }
        self.set_down(Travel::Land, &rows, (x, y));
    }

    /// Menaruh unit di petak bebas sekitar satu titik. Yang tidak kebagian tempat tetap di dalam.
    pub(crate) fn set_down(&mut self, travel: Travel, rows: &[usize], (x, y): (i32, i32)) {
        let lane = self.map.lane(travel);
        let Some(center) = lane.cell_at(x, y).filter(|_| !rows.is_empty()) else { return };
        let Some(nearest) = lane.nearest_free(center) else { return };
        let mut cells = std::mem::take(&mut self.cells);
        let flow = &mut self.flow[travel as usize];
        flow.nearest_cells(lane, nearest, rows.len(), &mut cells);
        if cells.len() < rows.len() {
            // Petak terdekat bisa terkurung, misalnya di antara dermaga dan air. Cari yang lapang.
            let reach = self.tables.data.rules.naval.landing_reach;
            let mut others: Vec<u32> = lane.disc(lane.cell_xy(center), reach).collect();
            others.retain(|cell| lane.is_free(*cell) && !cells.contains(cell));
            sort_by_key(&mut others, |cell| {
                let (at_x, at_y) = lane.cell_center(*cell);
                (length(at_x - x, at_y - y), *cell)
            });
            let mut wide = Vec::new();
            for other in others {
                flow.nearest_cells(lane, other, rows.len(), &mut wide);
                if wide.len() > cells.len() {
                    std::mem::swap(&mut cells, &mut wide);
                }
                if cells.len() >= rows.len() {
                    break;
                }
            }
        }
        for (&row, &cell) in rows.iter().zip(&cells) {
            (self.units.x[row], self.units.y[row]) = self.map.cell_center(cell);
            (self.units.inside[row], self.units.ride[row]) = (NONE, 0);
            self.units.idle(row);
        }
        self.cells = cells;
    }

    /// Tambahan serangan bangunan dari garnisunnya, dalam persen.
    pub(crate) fn garrison_bonus(&self, building: usize) -> i32 {
        let guests = i32::from(self.guests.get(building).copied().unwrap_or(0));
        if guests == 0 {
            return 0;
        }
        let better = self.site_total(building, |effect| match effect {
            Effect::Garrison { percent, .. } => *percent,
            _ => 0,
        });
        guests * self.tables.data.rules.garrison_percent * (100 + better) / 100
    }
}
