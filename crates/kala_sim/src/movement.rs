//! Gerak: mengejar sasaran, mengikuti flow field, lalu saling menghindar (langkah 7 §12.4).

use crate::avoid::{length, resize};
use crate::flow::{FlowCache, STRAIGHT};
use crate::units::{NO_GOAL, NONE, Units};
use crate::{Map, World};
use kala_data::TILE;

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
            let kind = usize::from(self.units.kind[row]);
            let full = self.players[usize::from(self.units.owner[row])].fighters[kind].speed;
            let slowness = self.map.cell_at(here.0, here.1).map_or(STRAIGHT, |cell| self.map.slowness(cell));
            let speed = full * STRAIGHT as i32 / slowness.max(STRAIGHT) as i32;
            let walk = match self.pursue(row, speed) {
                Some(walk) => walk,
                None => match steer(&self.map, &mut self.flow, &mut self.units, row, speed) {
                    Walk::By(walk) => walk,
                    Walk::Arrived(walk) => {
                        arrived.push(row as u32);
                        walk
                    }
                },
            };
            if walk != (0, 0) {
                self.face(row, walk);
            }
            let push = self.grid.push(&self.units, &self.tables.kinds, row);
            let mut step = (walk.0 + push.0, walk.1 + push.1);
            // Desakan kerumunan boleh mempercepat unit, tetapi hanya sedikit.
            let limit = (speed + speed / 2).min(MAX_STEP);
            let size = length(step.0, step.1);
            if size > limit {
                step = resize(step, size, limit);
            }
            next.push(slide(&self.map, here, step));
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
        if target == NONE {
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
        if self.map.line_is_free(here, (here.0 + stop.0, here.1 + stop.1)) {
            return Some(direct(point));
        }
        let goal = self.map.cell_at(point.0, point.1).and_then(|cell| self.open_cell_near(cell, here));
        let cell = self.map.cell_at(here.0, here.1)?;
        let field = self.flow.ensure(&self.map, goal?);
        let target = self.flow.heading(field, &self.map, cell);
        Some(target.map_or((0, 0), |target| direct(self.map.cell_center(target))))
    }

    /// Petak bebas di sekitar `cell` yang paling dekat dengan `here`. Dipakai untuk mendekati bangunan.
    pub(crate) fn open_cell_near(&self, cell: u32, here: (i32, i32)) -> Option<u32> {
        if self.map.is_free(cell) {
            return Some(cell);
        }
        let center = self.map.cell_xy(cell);
        for radius in 1..=6 {
            let ring = self.map.disc(center, radius).filter(|cell| self.map.is_free(*cell));
            let nearest = ring.min_by_key(|cell| {
                let (x, y) = self.map.cell_center(*cell);
                (length(x - here.0, y - here.1), *cell)
            });
            if nearest.is_some() {
                return nearest;
            }
        }
        self.map.nearest_free(cell)
    }
}

/// Langkah menuju tujuan perintah.
fn steer(map: &Map, flow: &mut FlowCache, units: &mut Units, row: usize, speed: i32) -> Walk {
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
    let Some(cell) = map.cell_at(x, y) else { return Walk::By((0, 0)) };
    let field = flow.ensure(map, goal);
    match flow.heading(field, map, cell) {
        Some(target) => Walk::By(toward(map.cell_center(target))),
        None => Walk::By((0, 0)),
    }
}

/// Memindahkan unit tanpa memasuki rintangan. Kalau terhalang, unit menyusuri tepinya.
fn slide(map: &Map, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> (i32, i32) {
    [(x + dx, y + dy), (x + dx, y), (x, y + dy)].into_iter().find(|(x, y)| map.is_free_at(*x, *y)).unwrap_or((x, y))
}
