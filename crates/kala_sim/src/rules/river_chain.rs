//! `RiverChain`: benteng di tepi sungai merentangkan rantai ke seberang. Kapal yang berperang dengan
//! pemiliknya tidak bisa lewat sampai bentengnya jatuh.

use crate::World;
use kala_data::{BuildingKind, RuleId, sort_by_key};

/// Rantai yang terbentang lurus di atas air.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    /// Petak pertamanya, di sisi benteng.
    pub first: (i32, i32),
    pub way: (i32, i32),
    pub tiles: i32,
}

impl Span {
    fn cells(self) -> impl Iterator<Item = (i32, i32)> {
        (0..self.tiles).map(move |step| (self.first.0 + self.way.0 * step, self.first.1 + self.way.1 * step))
    }
}

impl World {
    fn holds_chains(&self, player: u8, kind: BuildingKind) -> bool {
        self.tables.data.rules.special.chains.kinds.contains(&kind) && self.follows(player, RuleId::RiverChain)
    }

    /// Rantai yang sedang terpasang dari bangunan ini.
    pub(crate) fn chain_of(&self, row: usize) -> Option<Span> {
        let stands = self.buildings.done[row] && self.buildings.hp[row] > 0;
        let holds = stands && self.holds_chains(self.buildings.owner[row], self.buildings.kind[row]);
        let corner = (self.buildings.x[row], self.buildings.y[row]);
        holds.then(|| self.chain_from(corner, self.buildings.size[row])).flatten()
    }

    /// Bangunan ini akan merantai air di sampingnya kalau berdiri di sini, dan pemainnya sudah melihat air itu.
    pub(crate) fn would_chain(&self, player: u8, kind: BuildingKind, corner: (i32, i32)) -> bool {
        let known = |(x, y)| self.map.cell(x, y).is_some_and(|cell| self.fog.explored(player, cell));
        let size = self.tables.building(kind).size;
        self.holds_chains(player, kind) && self.chain_from(corner, size).is_some_and(|span| span.cells().all(known))
    }

    /// Rantai dari tapak ini, di bagian air yang paling sempit di sekelilingnya.
    fn chain_from(&self, (x, y): (i32, i32), size: u8) -> Option<Span> {
        let size = i32::from(size);
        let sides = (0..size).flat_map(|step| {
            [
                ((x + size, y + step), (1, 0)),
                ((x - 1, y + step), (-1, 0)),
                ((x + step, y + size), (0, 1)),
                ((x + step, y - 1), (0, -1)),
            ]
        });
        sides.filter_map(|(from, way)| self.narrows(from, way)).min_by_key(|span| (span.tiles, span.first))
    }

    /// Bentangan air pertama dari petak ini ke satu arah, kalau cukup dekat dan cukup sempit.
    fn narrows(&self, (x, y): (i32, i32), (dx, dy): (i32, i32)) -> Option<Span> {
        let rules = &self.tables.data.rules.special.chains;
        let wet = |step: i32| self.map.cell(x + dx * step, y + dy * step).map(|cell| self.is_water(cell));
        let from = (0..=rules.bank).find(|step| wet(*step) == Some(true))?;
        let to = (from..=from + rules.tiles).find(|step| wet(*step) != Some(true))?;
        // Kedua ujungnya menancap di daratan, bukan di tepi peta.
        let span = Span { first: (x + dx * from, y + dy * from), way: (dx, dy), tiles: to - from };
        (wet(to) == Some(false)).then_some(span)
    }

    /// Semua petak yang dirantai dan pemilik rantainya, terurut menurut petak.
    pub(crate) fn chained_cells(&self) -> Vec<(u32, u8)> {
        let mut cells: Vec<(u32, u8)> = Vec::new();
        for (row, span) in self.buildings.rows().filter_map(|row| Some((row, self.chain_of(row)?))) {
            let links = span.cells().filter_map(|(x, y)| self.map.cell(x, y));
            cells.extend(links.map(|cell| (cell, 1 << self.buildings.owner[row])));
        }
        sort_by_key(&mut cells, |link| *link);
        cells.dedup_by(|next, kept| {
            let same = next.0 == kept.0;
            kept.1 |= if same { next.1 } else { 0 };
            same
        });
        cells
    }
}
