//! Gerak: mengejar sasaran, mengikuti flow field, lalu saling menghindar (langkah 7 §12.4).

use crate::World;
use crate::avoid::{length, resize};
use crate::flow::FlowCache;
use crate::lane::{Lane, NO_REGION, Way};
use crate::units::{NO_GOAL, NONE, Task, Units};
use kala_data::{TILE, Travel};

/// Unit berhenti kalau selama ini tidak bisa lebih dekat ke tempat berdirinya.
const GIVE_UP_TICKS: u16 = 40;
/// Perpindahan terjauh dalam satu tick. Kurang dari satu petak, jadi rintangan tidak terlompati.
const MAX_STEP: i32 = TILE - 1;

/// Langkah yang diinginkan unit untuk tick ini, sebelum desakan dari unit lain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walk {
    By((i32, i32)),
    /// Sampai di tempat berdirinya, atau tidak bisa lebih dekat lagi.
    Arrived((i32, i32)),
}

impl World {
    pub(crate) fn move_units(&mut self) {
        let mut next = std::mem::take(&mut self.next);
        let mut arrived = std::mem::take(&mut self.arrived);
        next.clear();
        arrived.clear();
        for row in 0..self.units.len() {
            let here = (self.units.x[row], self.units.y[row]);
            if !self.units.is_out(row) {
                next.push(here);
                continue;
            }
            if self.is_down(row) {
                // Perintahnya menunggu sampai ia pulih.
                next.push(here);
                continue;
            }
            if self.is_planted(row) {
                if let Some(target) = self.shape(self.units.target[row]).filter(|_| self.in_reach(row)) {
                    self.face(row, (target.x - here.0, target.y - here.1));
                }
                next.push(here);
                continue;
            }
            let kind = usize::from(self.units.kind[row]);
            let way = self.way_of(row);
            let speed = self.pace(row, way.travel);
            let walk = match self.pursue(row, speed) {
                Some(walk) => walk,
                None => {
                    let flow = &mut self.flow[usize::from(way.lane)];
                    match steer(self.map.lane(way), way.travel, flow, &mut self.units, row, speed) {
                        Walk::By(walk) => walk,
                        Walk::Arrived(walk) => {
                            arrived.push(row as u32);
                            walk
                        }
                    }
                }
            };
            if walk != (0, 0) {
                self.face(row, walk);
                if self.tables.kinds[kind].braces {
                    self.units.moved[row] = self.tick;
                }
            }
            let push = self.grid.push(&self.units, &self.tables.kinds, row);
            let mut step = (walk.0 + push.0, walk.1 + push.1);
            // Desakan kerumunan boleh mempercepat unit, tetapi hanya sedikit.
            let limit = (speed + speed / 2).min(MAX_STEP);
            let size = length(step.0, step.1);
            if size > limit {
                step = resize(step, size, limit);
            }
            next.push(slide(self.map.lane(way), here, step));
        }
        for (row, (x, y)) in next.iter().copied().enumerate() {
            (self.units.x[row], self.units.y[row]) = (x, y);
        }
        arrived.iter().for_each(|row| self.arrive(*row as usize));
        self.next = next;
        self.arrived = arrived;
    }

    fn face(&mut self, row: usize, way: (i32, i32)) {
        let (x, y) = resize(way, length(way.0, way.1), 127);
        (self.units.face_x[row], self.units.face_y[row]) = (x as i8, y as i8);
    }

    /// Langkah menuju musuh yang sedang diserang, atau `None` kalau tidak ada sasaran.
    fn pursue(&mut self, row: usize, speed: i32) -> Option<(i32, i32)> {
        let target = self.units.target[row];
        // Yang menembak sambil berjalan tidak mengejar sasarannya.
        if target == NONE || self.units.task[row] == Task::Move {
            return None;
        }
        let shape = self.shape(target)?;
        let here = (self.units.x[row], self.units.y[row]);
        let point = shape.nearest_point(here);
        let way = (point.0 - here.0, point.1 - here.1);
        let distance = length(way.0, way.1);
        if distance <= self.reach(row, &shape) {
            if way != (0, 0) {
                self.face(row, way);
            }
            return Some((0, 0));
        }
        let direct = |to: (i32, i32)| {
            let way = (to.0 - here.0, to.1 - here.1);
            let distance = length(way.0, way.1);
            if distance <= speed { way } else { resize(way, distance, speed) }
        };
        // Dinding bangunan sasaran sendiri tidak dihitung sebagai penghalang.
        let stop = resize(way, distance, (distance - self.reach(row, &shape)).max(1));
        let way = self.way_of(row);
        let lane = self.map.lane(way);
        if way.travel.is_air() || lane.line_is_free(here, (here.0 + stop.0, here.1 + stop.1)) {
            return Some(direct(point));
        }
        // Sasaran yang tidak bisa didekati lagi ditunggu di tempat, bukan dikejar.
        let Some(goal) =
            lane.cell_at(point.0, point.1).and_then(|cell| self.open_cell_near(way, self.region_of(row), cell, here))
        else {
            return Some((0, 0));
        };
        let cell = lane.cell_at(here.0, here.1)?;
        let flow = &mut self.flow[usize::from(way.lane)];
        let field = flow.ensure(lane, goal);
        let target = flow.heading(field, lane, cell);
        Some(target.map_or((0, 0), |target| direct(lane.cell_center(target))))
    }

    /// Petak bebas di daerah ini, di sekitar `cell` dan paling dekat dengan `here`. Dipakai untuk
    /// mendekati bangunan. Tanpa daerah berarti di mana saja.
    pub(crate) fn open_cell_near(&self, way: impl Into<Way>, region: u16, cell: u32, here: (i32, i32)) -> Option<u32> {
        let lane = self.map.lane(way);
        let fits = |cell: &u32| lane.is_free(*cell) && (region == NO_REGION || lane.region(*cell) == region);
        if fits(&cell) {
            return Some(cell);
        }
        let (cell_wanted, center) = (cell, lane.cell_xy(cell));
        for radius in (1..=6).chain([12, 24, 48]) {
            let ring = lane.disc(center, radius).filter(fits);
            let nearest = ring.min_by_key(|cell| {
                // Di sekitar bangunan dipilih sisi yang dekat dengan unit; di seberang air, tepi yang
                // dekat dengan sasaran.
                let from = if radius <= 6 { here } else { lane.cell_center(cell_wanted) };
                let (x, y) = lane.cell_center(*cell);
                (length(x - from.0, y - from.1), *cell)
            });
            if nearest.is_some() {
                return nearest;
            }
        }
        lane.nearest_in(region, cell)
    }

    /// Cara gerak unit ini.
    pub(crate) fn travel_of(&self, row: usize) -> Travel {
        self.tables.kinds[usize::from(self.units.kind[row])].travel
    }

    /// Jalan yang dipakai unit ini, yang bisa berbeda menurut bangsa pemiliknya.
    pub(crate) fn way_of(&self, row: usize) -> Way {
        self.map.way(self.units.owner[row], self.travel_of(row))
    }

    /// Daerah tempat unit ini berada di lajurnya sendiri.
    pub(crate) fn region_of(&self, row: usize) -> u16 {
        self.region_at(self.way_of(row), (self.units.x[row], self.units.y[row]))
    }

    /// Daerah di satu titik untuk satu lajur.
    pub(crate) fn region_at(&self, way: impl Into<Way>, (x, y): (i32, i32)) -> u16 {
        let lane = self.map.lane(way);
        lane.cell_at(x, y).map_or(NO_REGION, |cell| lane.region(cell))
    }
}

/// Langkah menuju tujuan perintah.
fn steer(map: &Lane, travel: Travel, flow: &mut FlowCache, units: &mut Units, row: usize, speed: i32) -> Walk {
    let goal = units.goal[row];
    if goal == NO_GOAL {
        return Walk::By((0, 0));
    }
    let (x, y) = (units.x[row], units.y[row]);
    let toward = |(tx, ty): (i32, i32)| {
        let way = (tx - x, ty - y);
        let distance = length(way.0, way.1);
        if distance <= speed { way } else { resize(way, distance, speed) }
    };
    let (goal_x, goal_y) = map.cell_center(goal);
    if length(goal_x - x, goal_y - y) <= units.near[row] {
        let slot = (units.slot_x[row], units.slot_y[row]);
        let distance = length(slot.0 - x, slot.1 - y);
        if distance <= speed / 2 {
            return Walk::Arrived((slot.0 - x, slot.1 - y));
        }
        if distance < units.best[row] {
            units.best[row] = distance;
            units.stall[row] = 0;
        } else {
            units.stall[row] += 1;
            if units.stall[row] >= GIVE_UP_TICKS {
                return Walk::Arrived((0, 0));
            }
        }
        let walk = toward(slot);
        if map.is_free_at(x + walk.0, y + walk.1) {
            return Walk::By(walk);
        }
    }
    if travel.is_air() {
        return Walk::By(toward((goal_x, goal_y)));
    }
    let Some(cell) = map.cell_at(x, y) else { return Walk::By((0, 0)) };
    let field = flow.ensure(map, goal);
    match flow.heading(field, map, cell) {
        Some(target) => Walk::By(toward(map.cell_center(target))),
        None => Walk::By((0, 0)),
    }
}

/// Memindahkan unit tanpa memasuki rintangan. Kalau terhalang, unit menyusuri tepinya.
fn slide(map: &Lane, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> (i32, i32) {
    [(x + dx, y + dy), (x + dx, y), (x, y + dy)].into_iter().find(|(x, y)| map.is_free_at(*x, *y)).unwrap_or((x, y))
}
