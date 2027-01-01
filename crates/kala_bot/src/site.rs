//! Mencari tempat bangunan. Pekerjaannya dibagi ke banyak tick (`BOT-3`).

use kala_data::{BuildingKind, Deposit, Resource, Source, TILE, sort_by_key};
use kala_sim::View;
use serde::{Deserialize, Serialize};

/// Tempat yang diperiksa per tick.
const STEPS: i32 = 20;
/// Deposit sejauh ini dari kota baru ikut dinilai, petak.
pub const CITY_REACH: i32 = 11;
/// Kota baru dicari sejauh ini dari kota pertama, petak.
const FRONTIER: i32 = 42;
/// Pos dagang dicari sejauh ini di luar batas kota, petak.
const OUTSKIRTS: i32 = 7;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Search {
    pub kind: BuildingKind,
    /// Tambang hanya mau deposit yang menghasilkan ini.
    pub wanted: Option<Resource>,
    /// Bangunannya sudah ada di gerobak, jadi syarat tempatnya lain (`MovableCity`).
    carted: bool,
    /// Pusat kota yang diperiksa dan radiusnya, dari yang paling diutamakan.
    around: Vec<((i32, i32), i32)>,
    next: i32,
    best: Option<(i32, (i32, i32))>,
    pub finished: bool,
}

impl Search {
    pub const fn new(kind: BuildingKind, wanted: Option<Resource>, around: Vec<((i32, i32), i32)>) -> Self {
        Self { kind, wanted, carted: false, around, next: 0, best: None, finished: false }
    }

    /// Tempat baru untuk kota yang berpindah, di sekitar satu titik.
    pub fn camp(from: (i32, i32)) -> Self {
        Self { carted: true, ..Self::new(BuildingKind::TownCenter, None, vec![(from, FRONTIER)]) }
    }

    /// Daerah yang diperiksa untuk satu jenis bangunan. Bangunan ekonomi mengisi kota yang paling sepi
    /// dulu, sisanya dekat kota pertama.
    pub fn around(kind: BuildingKind, view: &View<'_>, centers: &[(i32, i32)]) -> Vec<((i32, i32), i32)> {
        let mut cities = view.cities();
        if kind == BuildingKind::TownCenter {
            cities.truncate(1);
            cities.iter_mut().for_each(|(_, radius)| *radius = FRONTIER);
        } else if view.data().building(kind).is_some_and(|def| def.unclaimed) {
            // Tepat di luar batas kota.
            cities.iter_mut().for_each(|(_, radius)| *radius += OUTSKIRTS);
        } else if view.data().building(kind).is_some_and(|def| def.source != Source::None) {
            let crowd = |(at, radius): &((i32, i32), i32)| {
                centers.iter().filter(|center| crate::within(**center, *at, *radius)).count()
            };
            sort_by_key(&mut cities, crowd);
        }
        cities
    }

    /// Petak sudut kiri atas yang terbaik.
    pub fn found(&self) -> Option<(i32, i32)> {
        self.best.map(|(_, corner)| corner)
    }

    pub fn advance(&mut self, view: &View<'_>) {
        let Some((home, radius)) = self.around.first().copied().filter(|_| !self.finished) else {
            self.finished = true;
            return;
        };
        // Tempat kota cukup diperiksa jarang-jarang, karena daerahnya jauh lebih luas.
        let stride = if self.kind == BuildingKind::TownCenter { 3 } else { 1 };
        let side = 2 * radius / stride + 1;
        // Kisi yang jarang dipusatkan di kota, supaya semua titik awal diperiksa dengan cara yang sama.
        let half = view.data().building(self.kind).map_or(0, |def| i32::from(def.size) / 2);
        let shift = radius + if stride > 1 { half } else { 0 };
        let (left, top) = (home.0 / TILE - shift, home.1 / TILE - shift);
        for _ in 0..STEPS {
            if self.next >= side * side {
                // Kota berikutnya hanya diperiksa kalau yang ini penuh.
                self.around.remove(0);
                self.next = 0;
                self.finished = self.best.is_some() || self.around.is_empty();
                return;
            }
            let corner = (left + self.next % side * stride, top + self.next / side * stride);
            self.next += 1;
            let score = self.score(view, corner, (home.0 / TILE, home.1 / TILE));
            if let Some(score) = score.filter(|score| self.best.is_none_or(|(best, _)| *score > best)) {
                self.best = Some((score, corner));
            }
        }
    }

    fn score(&self, view: &View<'_>, corner: (i32, i32), home: (i32, i32)) -> Option<i32> {
        let open =
            if self.carted { view.can_pitch(self.kind, corner) } else { view.can_place(self.kind, corner.0, corner.1) };
        if !open || !view.can_walk_to((home.0 * TILE, home.1 * TILE), self.kind, corner) {
            return None;
        }
        let def = view.data().building(self.kind)?;
        let size = i32::from(def.size);
        let away = (corner.0 + size / 2 - home.0).abs().max((corner.1 + size / 2 - home.1).abs());
        if def.becomes.is_some() {
            // Teluk kecil dulu, supaya daratan barunya lebar dan tidak berupa jalur sempit.
            return Some(10 * view.land_around(corner) - 10 * away);
        }
        // Lorong satu petak di sekelilingnya, supaya tidak ada yang terkurung. Lahan boleh dilewati.
        let solid = !matches!(def.source, Source::Land(..));
        let edge = |index: i32| (corner.0 - 1 + index % (size + 2), corner.1 - 1 + index / (size + 2));
        // Di tepi laut airnya memang terhalang bagi pejalan kaki.
        let wades = || view.may_wade(self.kind, corner);
        let coastal = def.beside.is_some() || !solid && view.is_water(corner.0, corner.1) || solid && wades();
        let shut = |(x, y): &(i32, i32)| !view.is_clear(*x, *y) && !(coastal && view.is_water(*x, *y));
        let crowded = (0..(size + 2).pow(2)).map(edge).filter(shut).count() as i32;
        if solid && crowded > 0 {
            return None;
        }
        // Halaman Balai Kota dibiarkan kosong untuk pasukan dan pekerja baru.
        if away < 4 + size / 2 {
            return None;
        }
        if self.kind == BuildingKind::TownCenter {
            // Dekat dengan banyak deposit, tetapi tidak terlalu jauh dari rumah.
            let riches = view.riches((corner.0 + size / 2, corner.1 + size / 2), CITY_REACH);
            return Some(riches.min(12_000) / 10 - 25 * away);
        }
        if def.boost.is_some() {
            let helped = view.fields_helped(self.kind, Some(corner));
            return (helped >= crate::economy::FIELDS_PER_BOOSTER).then_some(100 * helped - 10 * away);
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
            // Satu persen kesuburan sebanding dengan berjalan sepertiga petak lebih jauh.
            Source::Land(..) => 7 * view.fertility(self.kind, corner) - 20 * away - 8 * crowded,
            Source::Indoor(_) | Source::None if def.attack.is_some() => {
                // Rantai di sungai lebih berharga dari beberapa petak jarak.
                10 * away.min(9) + if view.chains_water(self.kind, corner) { 100 } else { 0 }
            }
            Source::Indoor(_) | Source::None => -10 * away,
        })
    }
}

fn gives(view: &View<'_>, deposit: Deposit, wanted: Resource) -> bool {
    view.data().deposit(deposit).is_some_and(|def| def.resource == wanted)
}
