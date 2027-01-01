//! `WagonFort`: gerobak dan kendaraan membentuk lingkaran. Pasukan jalan kaki di dalamnya lebih tahan, dan
//! bentengnya tidak bisa bergerak sampai formasinya diganti.

use crate::World;
use crate::avoid::length;
use crate::units::{NONE, Step, Task};
use kala_data::{Formation, RuleId, TILE, sort_by};

/// Jarak antargerobak di lingkarannya.
const SPACING: i32 = 2 * TILE;

/// Urutan keliling tanpa bilangan pecahan: setengah lingkaran atas dulu, lalu menurut hasil kali silang.
fn turning(a: (i32, i32), b: (i32, i32)) -> std::cmp::Ordering {
    let lower = |(x, y): (i32, i32)| y > 0 || (y == 0 && x > 0);
    let cross = i64::from(a.0) * i64::from(b.1) - i64::from(a.1) * i64::from(b.0);
    lower(a).cmp(&lower(b)).then(0.cmp(&cross))
}

impl World {
    /// Unit ini bisa menjadi dinding benteng gerobak.
    fn is_wagon(&self, row: usize) -> bool {
        self.tables.data.rules.special.wagons.walls.picks(&self.tables.data.units[usize::from(self.units.kind[row])])
    }

    /// Pemain ini bisa membentuk benteng dari unit-unit ini.
    pub(crate) fn may_circle(&self, player: u8, rows: &[usize]) -> bool {
        let needed = self.tables.data.rules.special.wagons.count.cast_unsigned() as usize;
        self.follows(player, RuleId::WagonFort) && rows.iter().filter(|row| self.is_wagon(**row)).count() >= needed
    }

    /// Unit ini bagian dinding benteng yang sudah berdiri, jadi tidak bergerak.
    pub(crate) fn is_planted(&self, row: usize) -> bool {
        self.units.formation[row] == Formation::WagonFort && self.units.task[row] != Task::Move
    }

    /// Gerobak di antara unit-unit ini melingkari titik tengahnya.
    pub(crate) fn circle_wagons(&mut self, player: u8, rows: &[usize]) {
        if !self.may_circle(player, rows) {
            return;
        }
        let mut wagons: Vec<usize> = rows.iter().copied().filter(|row| self.is_wagon(*row)).collect();
        let count = wagons.len() as i32;
        let sum =
            |axis: &[i32]| (wagons.iter().map(|row| i64::from(axis[*row])).sum::<i64>() / i64::from(count)) as i32;
        let middle = (sum(&self.units.x), sum(&self.units.y));
        let Some(center) = self.map.cell_at(middle.0, middle.1) else { return };
        // Keliling lingkaran kira-kira 6,3 kali jari-jarinya.
        let radius = (count * SPACING * 10 / 63).max(2 * TILE);
        let region = self.region_of(wagons[0]);
        let from = |cell: u32| {
            let (x, y) = self.map.cell_center(cell);
            (x - middle.0, y - middle.1)
        };
        let on_ring = |cell: &u32| {
            let (x, y) = from(*cell);
            (length(x, y) - radius).abs() <= TILE / 2 && self.map.is_free(*cell) && self.map.region(*cell) == region
        };
        let near = self.map.disc(self.map.cell_xy(center), radius / TILE + 2);
        let mut ring: Vec<u32> = near.into_iter().filter(on_ring).collect();
        if ring.len() < wagons.len() {
            return;
        }
        sort_by(&mut ring, &mut |a, b| turning(from(*a), from(*b)).then(a.cmp(b)));
        let here = |row: usize| (self.units.x[row] - middle.0, self.units.y[row] - middle.1);
        sort_by(&mut wagons, &mut |a, b| turning(here(*a), here(*b)).then(a.cmp(b)));
        let places: Vec<u32> = (0..wagons.len()).map(|index| ring[index * ring.len() / wagons.len()]).collect();
        for (row, goal) in wagons.into_iter().zip(places) {
            self.units.formation[row] = Formation::WagonFort;
            let slot = self.map.cell_center(goal);
            self.give(row, Step { task: Task::Move, site: NONE, goal, slot, near: 3 * TILE }, false);
        }
    }

    /// Potongan kerusakan untuk unit yang berada di dalam benteng gerobak, persen.
    pub(crate) fn fort_ward(&self, row: usize) -> i32 {
        let (owner, rules) = (self.units.owner[row], &self.tables.data.rules.special.wagons);
        let class = self.tables.kinds[usize::from(self.units.kind[row])].class;
        if !rules.shelters.contains(&class) || !self.follows(owner, RuleId::WagonFort) {
            return 0;
        }
        let here = (self.units.x[row], self.units.y[row]);
        let mut walls = Vec::new();
        self.grid.around(
            here,
            rules.tiles * TILE,
            |other| {
                let at = (self.units.x[other], self.units.y[other]);
                let close = length(at.0 - here.0, at.1 - here.1) <= rules.tiles * TILE;
                if close && self.units.owner[other] == owner && self.is_planted(other) {
                    walls.push(at);
                }
            },
            |_| false,
        );
        let count = walls.len() as i32;
        if count < rules.count {
            return 0;
        }
        let sum = walls.iter().fold((0, 0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
        let middle = (sum.0 / count, sum.1 / count);
        let radius = walls.iter().map(|at| length(at.0 - middle.0, at.1 - middle.1)).sum::<i32>() / count;
        if length(here.0 - middle.0, here.1 - middle.1) <= radius { rules.percent } else { 0 }
    }
}
