//! Mencari tempat bangunan. Pekerjaannya dibagi ke banyak tick (`BOT-3`).

use kala_data::{BuildingKind, Deposit, Resource, Source, TILE};
use kala_sim::View;

/// Tempat yang diperiksa per tick.
const STEPS: i32 = 20;

#[derive(Debug, Clone)]
pub struct Search {
    pub kind: BuildingKind,
    /// Tambang hanya mau deposit yang menghasilkan ini.
    pub wanted: Option<Resource>,
    next: i32,
    best: Option<(i32, (i32, i32))>,
    pub finished: bool,
}

impl Search {
    pub const fn new(kind: BuildingKind, wanted: Option<Resource>) -> Self {
        Self { kind, wanted, next: 0, best: None, finished: false }
    }

    /// Petak sudut kiri atas yang terbaik.
    pub fn found(&self) -> Option<(i32, i32)> {
        self.best.map(|(_, corner)| corner)
    }

    pub fn advance(&mut self, view: &View<'_>) {
        let Some(home) = view.home().filter(|_| !self.finished) else {
            self.finished = true;
            return;
        };
        let radius = view.territory_radius();
        let side = 2 * radius + 1;
        let (left, top) = (home.0 / TILE - radius, home.1 / TILE - radius);
        for _ in 0..STEPS {
            if self.next >= side * side {
                self.finished = true;
                return;
            }
            let corner = (left + self.next % side, top + self.next / side);
            self.next += 1;
            let score = self.score(view, corner, (home.0 / TILE, home.1 / TILE));
            if let Some(score) = score.filter(|score| self.best.is_none_or(|(best, _)| *score > best)) {
                self.best = Some((score, corner));
            }
        }
    }

    fn score(&self, view: &View<'_>, corner: (i32, i32), home: (i32, i32)) -> Option<i32> {
        if !view.can_place(self.kind, corner.0, corner.1) {
            return None;
        }
        let def = view.data().building(self.kind)?;
        let size = i32::from(def.size);
        // Lorong satu petak di sekelilingnya, supaya tidak ada yang terkurung. Lahan boleh dilewati.
        let solid = !matches!(def.source, Source::Land(..));
        let edge = |index: i32| (corner.0 - 1 + index % (size + 2), corner.1 - 1 + index / (size + 2));
        let crowded = (0..(size + 2).pow(2)).map(edge).filter(|(x, y)| !view.is_clear(*x, *y)).count() as i32;
        if solid && crowded > 0 {
            return None;
        }
        let away = (corner.0 + size / 2 - home.0).abs().max((corner.1 + size / 2 - home.1).abs());
        // Halaman Balai Kota dibiarkan kosong untuk pasukan dan pekerja baru.
        if away < 4 + size / 2 {
            return None;
        }
        Some(match &def.source {
            Source::Deposits(_) => {
                let (deposit, amount) = view.deposit_value(self.kind, corner)?;
                if self.wanted.is_some_and(|wanted| !gives(view, deposit, wanted)) {
                    return None;
                }
                // Deposit yang hampir habis tidak sebanding dengan harga bangunannya.
                if amount < 200 {
                    return None;
                }
                amount.min(2500) - 40 * away
            }
            Source::Land(..) => -20 * away - 8 * crowded,
            Source::Indoor(_) | Source::None if def.attack.is_some() => 10 * away.min(9),
            Source::Indoor(_) | Source::None => -10 * away,
        })
    }
}

fn gives(view: &View<'_>, deposit: Deposit, wanted: Resource) -> bool {
    view.data().deposit(deposit).is_some_and(|def| def.resource == wanted)
}
