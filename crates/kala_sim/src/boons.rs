//! Kekuatan bangsa (`BGS-19`) dan sifat unit khas (`BGS-6`) di lapangan.
//!
//! Syarat yang sama untuk seluruh pemain dihitung tiap detik dan disimpan sebagai pengali di
//! `Player::gains`. Syarat yang tergantung tempat dihitung bergilir untuk tiap unit dan bangunan, lalu
//! disimpan sebagai bit di kolom `fits`. Laga tanpa bangsa tidak menjalankan apa pun dari sini.

use crate::World;
use crate::avoid::length;
use crate::lane::NO_REGION;
use crate::tables::{Bonus, POWERS, duration, hastens, raises, rounded, times, units_of};
use crate::units::NONE;
use kala_data::{
    Boon, BuildingKind, Cost, Deposit, Effect, EntityId, Healing, Order, Pact, Resource, Route, Sort, Stat,
    TICKS_PER_SECOND, TILE, Travel, UnitClass, UnitDef, When, Who, sort_by_key,
};

/// Unit dan bangunan dihitung ulang sekali per sekian tick.
const TURNS: usize = 10;
/// Hutan utuh dihitung tiap sekian detik.
const GROVE_SECONDS: u32 = 5;
/// Kenaikan serang dan sejenisnya tidak pernah di bawah ini, persen.
const LEAST: i32 = -90;

/// Kejadian yang bisa memicu hadiah bangsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// Awal pertandingan.
    Start,
    AgeUp,
    Built(BuildingKind),
    /// Kota sendiri diserang.
    Raid,
    CityTaken,
    TownJoined,
}

impl Moment {
    fn matches(self, part: &When) -> bool {
        match part {
            When::OnAgeUp(0) => self == Self::AgeUp,
            When::Built(kinds) => matches!(self, Self::Built(kind) if kinds.contains(&kind)),
            When::CityAttacked { .. } => self == Self::Raid,
            When::CityTaken => self == Self::CityTaken,
            When::TownJoined => self == Self::TownJoined,
            _ => true,
        }
    }
}

/// Satu kekuatan yang sedang dirasakan sebuah unit.
#[derive(Clone, Copy)]
struct Felt<'a> {
    boon: &'a Boon,
    /// Pengalinya, persen.
    scale: i32,
    /// Sama untuk semua unit pemain, jadi stat-nya sudah dihitung di `Player::fighters`.
    common: bool,
}

/// Tambahan bersyarat untuk satu unit, per stat.
#[derive(Debug, Clone, Copy, Default)]
struct Raise {
    own: Bonus,
    /// Dari kawan dan lawan di sekitar. Yang sejenis tidak bertumpuk, jadi hanya yang terbesar dihitung.
    help: i32,
    harm: i32,
}

/// Angka ini setelah tambahan bersyarat, paling banyak `most` (`TMP-1`).
const fn raised(base: i32, up: i16, most: i32) -> i32 {
    if up == 0 {
        return base;
    }
    let value = rounded(base as i64 * (100 + up as i64), 100);
    if value > most { most } else { value }
}

/// Efek ini tergantung siapa yang diserang.
fn is_aimed(boon: &Boon) -> bool {
    boon.when.parts().any(|part| part.sort() == Sort::Strike)
}

impl World {
    /// Ada pemain yang memakai bangsa.
    pub(crate) const fn is_national(&self) -> bool {
        !self.tables.powers.is_empty()
    }

    /// Sudah cukup lama tidak bertempur. 0 berarti belum pernah.
    pub(crate) fn is_calm(&self, since: u32) -> bool {
        let rest = self.tables.data.rules.natives.rest_seconds.cast_unsigned() * TICKS_PER_SECOND;
        since == 0 || self.tick - since >= rest
    }

    /// Jumlah satu angka dari semua efek yang berlaku untuk seluruh milik pemain ini.
    pub(crate) fn player_total(&self, player: u8, number: impl Fn(&Effect) -> i32) -> i32 {
        self.tables.total(self.players[usize::from(player)].perks(), 0, number)
    }

    // Keadaan pemain.

    /// Menghitung ulang pengali semua kekuatan bangsa pemain ini.
    pub(crate) fn refresh_gains(&mut self, player: usize) {
        let state = &self.players[player];
        let Some(nation) = state.nation.map(usize::from) else { return };
        let (before, age, had) = (state.gains, state.age, state.landmark);
        let landmark = self.landmark_of(player as u8).is_some_and(|row| self.is_awake(row));
        let mut gains = [0; POWERS];
        for (gain, power) in gains.iter_mut().zip(&self.tables.powers[nation]) {
            if power.age <= age {
                *gain = self.gain(player as u8, &power.boon.when);
            }
        }
        let friends = self.kind_friends(player as u8);
        let shared = friends != self.players[player].special.friends;
        if gains == before && landmark == had && !shared {
            return;
        }
        (self.players[player].gains, self.players[player].landmark) = (gains, landmark);
        self.players[player].special.friends = friends;
        self.rearm(player);
        let powers = self.tables.powers[nation].iter().enumerate();
        let mut borders = powers.filter(|(_, power)| matches!(power.boon.effect, Effect::Border { .. }));
        if shared || borders.any(|(index, _)| gains[index] != before[index] || landmark != had) {
            self.redraw_borders();
        }
    }

    /// Stat unit berubah di tengah laga. Persentase HP-nya dipertahankan.
    pub(crate) fn rearm(&mut self, player: usize) {
        let before = std::mem::take(&mut self.players[player].fighters);
        self.refresh_fighters(player);
        let fighters = &self.players[player].fighters;
        for row in 0..self.units.len() {
            if !self.units.alive[row] || usize::from(self.units.owner[row]) != player || self.units.hp[row] <= 0 {
                continue;
            }
            let (kind, rank) = (self.form_of(row), usize::from(self.units.rank[row]));
            let (old, now) = (before.get(kind).map_or(0, |fighter| fighter.hp[rank]), fighters[kind].hp[rank]);
            if old != now && old > 0 {
                self.units.hp[row] = (i64::from(self.units.hp[row]) * i64::from(now) / i64::from(old)).max(1) as i32;
            }
        }
    }

    /// Hasil kali semua syarat tingkat pemain.
    fn gain(&self, player: u8, when: &When) -> u8 {
        let parts = when.parts().filter(|part| part.sort() == Sort::Nation);
        parts.map(|part| self.tally(player, part)).product::<i32>().clamp(0, 255) as u8
    }

    /// Nilai satu syarat tingkat pemain: 0 atau 1, atau hitungannya untuk yang berupa pengali.
    fn tally(&self, player: u8, part: &When) -> i32 {
        let state = &self.players[usize::from(player)];
        let within = |since: u32, seconds: &i32| {
            i32::from(since > 0 && self.tick < since + seconds.cast_unsigned() * TICKS_PER_SECOND)
        };
        let pacts = |least: Pact| {
            let others = (0..self.player_count()).filter(|other| *other != player);
            others
                .filter(|other| !self.players[usize::from(*other)].defeated && self.pact(player, *other) >= least)
                .count() as i32
        };
        match part {
            When::AgeRange(first, last) => i32::from((*first..=*last).contains(&state.age)),
            When::OnAgeUp(seconds) => within(state.aged, seconds),
            When::AfterCityLost(seconds) => within(state.bereft, seconds),
            When::LastCity => i32::from(self.cities(player).take(2).count() == 1),
            When::PerAge { max } => (i32::from(state.age) - 1).min(*max),
            When::PerBuilding { kinds, every, max } => {
                let own = self.finished(player).filter(|row| kinds.contains(&self.buildings.kind[*row]));
                (own.count() as i32 / (*every).max(1)).min(*max)
            }
            When::PerGoldMine { max } => {
                let own = self.finished(player).filter(|row| self.buildings.deposit[*row] == Some(Deposit::Gold));
                (own.count() as i32).min(*max)
            }
            When::PerForest { max } => i32::from(state.groves).min(*max),
            When::PerPact { max } => pacts(Pact::Peace).min(*max),
            When::PerPartner { max } => pacts(Pact::Trade).min(*max),
            When::PerAlliance { max } => pacts(Pact::Alliance).min(*max),
            When::PerRoute { route, max } => self.count_routes(player, *route).min(*max),
            When::PerCityNear { tiles, max } => {
                let near = |city: &usize| {
                    let here = self.buildings.shape_of(*city);
                    self.cities(player).any(|other| {
                        let there = self.buildings.shape_of(other);
                        other != *city && length(there.x - here.x, there.y - here.y) <= tiles * TILE
                    })
                };
                (self.cities(player).filter(near).count() as i32).min(*max)
            }
            When::PerRiverCity { max } => {
                let shore = self.tables.data.rules.natives.river_tiles;
                let near = |city: &usize| {
                    let (corner, size) =
                        ((self.buildings.x[*city], self.buildings.y[*city]), self.buildings.size[*city]);
                    self.has_terrain_near(corner, size, &[kala_data::Terrain::Riverbank], shore)
                };
                (self.cities(player).filter(near).count() as i32).min(*max)
            }
            When::PerIslandCity { max } => self.count_islands(self.cities(player)).min(*max),
            When::PerTakenIsland { max } => {
                let taken = self.cities(player).filter(|city| self.buildings.founder[*city] != player);
                let friends = (0..self.player_count())
                    .filter(|other| *other != player && self.pact(player, *other) == Pact::Alliance)
                    .flat_map(|other| self.cities(other));
                self.count_islands(taken.chain(friends)).min(*max)
            }
            _ => 1,
        }
    }

    /// Bangunan pemain ini yang sudah jadi.
    fn finished(&self, player: u8) -> impl Iterator<Item = usize> + '_ {
        self.buildings.rows().filter(move |row| self.buildings.owner[*row] == player && self.buildings.done[*row])
    }

    /// Daratan berbeda yang ditempati kota-kota ini.
    fn count_islands(&self, cities: impl Iterator<Item = usize>) -> i32 {
        let mut islands: Vec<u16> = cities.map(|city| self.island_of(city)).filter(|it| *it != NO_REGION).collect();
        islands.sort_unstable();
        islands.dedup();
        islands.len() as i32
    }

    /// Daratan tempat satu bangunan berdiri. Tapaknya sendiri tertutup, jadi dilihat dari depan pintunya.
    fn island_of(&self, row: usize) -> u16 {
        self.island_at((self.buildings.x[row], self.buildings.y[row]), self.buildings.size[row])
    }

    fn island_at(&self, (x, y): (i32, i32), size: u8) -> u16 {
        let side = i32::from(size);
        let gate = ((x * 2 + side) * TILE / 2, (y + side) * TILE + TILE / 2);
        let cell = self.map.cell(x + side / 2, y + side / 2);
        let cell = cell.and_then(|cell| self.open_cell_near(Travel::Land, NO_REGION, cell, gate));
        cell.map_or(NO_REGION, |cell| self.map.region(cell))
    }

    /// Salah satu medan ini ada dalam sekian petak dari tepi tapak.
    pub(crate) fn has_terrain_near(
        &self,
        (x, y): (i32, i32),
        size: u8,
        wanted: &[kala_data::Terrain],
        tiles: i32,
    ) -> bool {
        let half = i32::from(size) / 2;
        self.map.disc((x + half, y + half), tiles + half).any(|cell| wanted.contains(&self.map.terrain_at(cell)))
    }

    /// Rute dagang yang sudah berjalan: milik sendiri, atau tamu yang singgah di sini.
    fn count_routes(&self, player: u8, route: Route) -> i32 {
        let running = self.units.rows().filter(|row| {
            let water = self.travel_of(*row).is_water();
            let mine = self.units.owner[*row] == player;
            self.units.task[*row] == crate::units::Task::Trade
                && self.units.traded[*row]
                && match route {
                    Route::Land => mine && !water,
                    Route::Sea => mine && water,
                    Route::All => mine,
                    Route::Guests => !mine && self.owner_of(self.units.fair[*row]) == Some(player),
                }
        });
        running.count() as i32
    }

    /// Kelompok hutan yang masih utuh di wilayah pemain ini.
    fn count_groves(&self, player: u8) -> u8 {
        let full = self.tables.data.deposit(Deposit::Forest).map_or(0, |def| def.amount);
        let least = self.tables.data.rules.natives.grove_cells;
        let owned: Vec<bool> = self.owners().map(|owner| owner == player + 1).collect();
        let whole = |cell: u32| {
            owned.get(cell as usize).copied().unwrap_or(false)
                && matches!(self.map.deposit_at(cell), Some((Deposit::Forest, amount)) if i32::from(amount) >= full)
        };
        let mut open: Vec<bool> = (0..self.map.cells() as u32).map(whole).collect();
        let (mut groves, mut stack) = (0_u8, Vec::new());
        for start in 0..open.len() as u32 {
            if !std::mem::replace(&mut open[start as usize], false) {
                continue;
            }
            stack.push(start);
            let mut cells = 0;
            while let Some(cell) = stack.pop() {
                cells += 1;
                let (x, y) = self.map.cell_xy(cell);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Some(next) = self.map.cell(x + dx, y + dy)
                        && std::mem::replace(&mut open[next as usize], false)
                    {
                        stack.push(next);
                    }
                }
            }
            groves = groves.saturating_add(u8::from(cells >= least));
        }
        groves
    }

    // Unit.

    /// Semua kekuatan yang sedang dirasakan unit ini.
    fn felt(&self, row: usize) -> impl Iterator<Item = Felt<'_>> {
        let (kind, fits) = (self.units.kind[row], self.units.fits[row]);
        let perks = self.players[usize::from(self.units.owner[row])].perks();
        let touch = self.tables.touches(perks.nation, kind);
        let shared = self.tables.powers_of(perks.nation).iter().enumerate().filter_map(move |(index, power)| {
            let relevant = touch >> index & 1 == 1 && !power.boon.foes;
            let active = relevant && (!power.local || fits >> index & 1 == 1);
            let scale = if active { self.tables.scale(perks, index) } else { 0 };
            (scale > 0).then_some(Felt { boon: &power.boon, scale, common: !power.local })
        });
        let traits = self.tables.data.units[usize::from(kind)].traits.iter().enumerate();
        let inborn = traits.filter(move |(index, _)| fits >> (POWERS + index) & 1 == 1);
        shared.chain(inborn.map(|(_, boon)| Felt { boon, scale: 100, common: false }))
    }

    /// Jumlah satu angka dari semua kekuatan yang dirasakan unit ini, untuk serangan ke `target`.
    pub(crate) fn unit_total(&self, row: usize, target: Option<u32>, number: impl Fn(&Effect) -> i32) -> i32 {
        if !self.is_national() {
            return 0;
        }
        let felt = self.felt(row).filter(|felt| self.is_meant_for(felt.boon, target));
        felt.map(|felt| times(number(&felt.boon.effect), felt.scale)).sum()
    }

    /// Efek ini berlaku terhadap sasaran itu. Yang tidak memilih sasaran selalu berlaku.
    fn is_meant_for(&self, boon: &Boon, target: Option<u32>) -> bool {
        boon.when.parts().all(|part| match part {
            When::Against(who) => target.and_then(|id| self.units.row(EntityId(id))).is_some_and(|row| {
                let def = &self.tables.data.units[usize::from(self.units.kind[row])];
                who.picks(def)
            }),
            When::AgainstBuildings => target.is_some_and(|id| EntityId(id).is_building()),
            _ => true,
        })
    }

    /// Satu syarat tempat atau keadaan, dilihat dari unit ini. `lord` pemilik kekuatannya.
    pub(crate) fn unit_meets(&self, row: usize, lord: u8, part: &When) -> bool {
        let here = (self.units.x[row], self.units.y[row]);
        let Some(cell) = self.map.cell_at(here.0, here.1) else { return false };
        match part {
            When::Terrain(wanted) => wanted.contains(&self.map.terrain_at(cell)),
            When::NearTerrain(wanted, tiles) => {
                self.map.disc(self.map.cell_xy(cell), *tiles).any(|cell| wanted.contains(&self.map.terrain_at(cell)))
            }
            When::Near(kinds, tiles) => self
                .finished(lord)
                .filter(|site| kinds.contains(&self.buildings.kind[*site]))
                .any(|site| self.buildings.shape_of(site).distance(here) <= tiles * TILE),
            When::NearHero(tiles) => self.is_near_hero(lord, here, *tiles),
            When::Any(parts) => parts.iter().any(|part| self.unit_meets(row, lord, part)),
            When::Inside(kinds) => {
                let host = self.buildings.row(EntityId(self.units.inside[row]));
                host.is_some_and(|host| kinds.contains(&self.buildings.kind[host]))
            }
            When::OwnTerritory => self.in_territory(lord, here),
            When::HomeIsland => {
                let region = self.map.region(cell);
                region != NO_REGION && self.cities(lord).any(|city| self.island_of(city) == region)
            }
            When::OutOfCombat => self.is_calm(self.units.fought[row]),
            When::JustLanded(seconds) => {
                let landed = self.units.landed[row];
                landed > 0 && self.tick - landed < seconds.cast_unsigned() * TICKS_PER_SECOND
            }
            When::Ranks { count, tiles } => self.count_ranks(row, *tiles) >= *count,
            When::InFormation(formation) => self.units.formation[row] == *formation,
            When::Still(seconds) => self.tick - self.units.moved[row] >= seconds.cast_unsigned() * TICKS_PER_SECOND,
            When::Beside(who, tiles) => self.has_companion(row, who, *tiles),
            // Hadiah sekali beri, bukan keadaan yang bertahan.
            _ => part.sort() != Sort::Event,
        }
    }

    fn is_near_hero(&self, player: u8, here: (i32, i32), tiles: i32) -> bool {
        self.carriers.iter().map(|row| *row as usize).any(|row| {
            let away = (self.units.x[row] - here.0, self.units.y[row] - here.1);
            self.units.owner[row] == player
                && self.tables.kinds[usize::from(self.units.kind[row])].hero
                && length(away.0, away.1) <= tiles * TILE
        })
    }

    /// Rekan sekelas dalam sekian petak.
    fn count_ranks(&self, row: usize, tiles: i32) -> i32 {
        let here = (self.units.x[row], self.units.y[row]);
        let class = |row: usize| self.tables.kinds[usize::from(self.units.kind[row])].class;
        let mut count = 0;
        self.grid.around(
            here,
            tiles * TILE,
            |other| {
                let away = (self.units.x[other] - here.0, self.units.y[other] - here.1);
                let mate = other != row && self.units.owner[other] == self.units.owner[row];
                count += i32::from(mate && class(other) == class(row) && length(away.0, away.1) <= tiles * TILE);
            },
            |_| false,
        );
        count
    }

    /// Unit sendiri seperti ini ada dalam sekian petak.
    fn has_companion(&self, row: usize, who: &Who, tiles: i32) -> bool {
        let here = (self.units.x[row], self.units.y[row]);
        let mut found = false;
        self.grid.around(
            here,
            tiles * TILE,
            |other| {
                let away = (self.units.x[other] - here.0, self.units.y[other] - here.1);
                found |= other != row
                    && self.units.owner[other] == self.units.owner[row]
                    && who.picks(&self.tables.data.units[usize::from(self.units.kind[other])])
                    && length(away.0, away.1) <= tiles * TILE;
            },
            |_| false,
        );
        found
    }

    fn unit_fits(&self, row: usize) -> u32 {
        let (kind, owner) = (self.units.kind[row], self.units.owner[row]);
        let nation = self.players[usize::from(owner)].nation;
        let touch = self.tables.touches(nation, kind);
        let mut fits = 0;
        for (index, power) in self.tables.powers_of(nation).iter().enumerate() {
            let relevant = power.local && !power.boon.foes && touch >> index & 1 == 1;
            if relevant && power.boon.when.parts().all(|part| self.unit_meets(row, owner, part)) {
                fits |= 1 << index;
            }
        }
        for (index, boon) in self.tables.data.units[usize::from(kind)].traits.iter().enumerate() {
            let own = boon.reach == 0 && !boon.foes && self.gain(owner, &boon.when) > 0;
            if own && boon.when.parts().all(|part| self.unit_meets(row, owner, part)) {
                fits |= 1 << (POWERS + index);
            }
        }
        fits
    }

    /// Menghitung ulang semua yang bersyarat untuk satu unit.
    pub(crate) fn refresh_unit(&mut self, row: usize) {
        self.levy(row);
        self.units.fits[row] = self.unit_fits(row);
        let (kind, owner) = (usize::from(self.units.kind[row]), self.units.owner[row]);
        let here = (self.units.x[row], self.units.y[row]);
        let def = &self.tables.data.units[kind];
        let mut raises = [Raise::default(); Stat::COUNT];
        let mut veil = def.knack.reveal;
        let (mut sure, mut hardy, mut ward, mut tended) = (0_u16, false, self.fort_ward(row), 0);
        for Felt { boon, scale, common } in self.felt(row) {
            match &boon.effect {
                Effect::Stat { stat, flat, percent, .. } if !common && !is_aimed(boon) => {
                    let raise = &mut raises[*stat as usize].own;
                    raise.flat += times(*flat, scale);
                    raise.percent += times(*percent, scale);
                }
                Effect::Stealth { tiles, .. } => veil = if veil == 0 { *tiles } else { veil.min(*tiles) },
                Effect::TerrainImmune { terrain, .. } => {
                    terrain.iter().for_each(|terrain| sure |= 1 << *terrain as u16);
                }
                Effect::AttritionImmune { .. } => hardy = true,
                _ => {}
            }
        }
        // Yang ditujukan ke lawan terasa selama ia berada di wilayah pemilik kekuatannya.
        if let Some(lord) = self.land_owner(here).filter(|lord| self.is_foe(*lord, owner)) {
            let perks = self.players[usize::from(lord)].perks();
            let touch = self.tables.touches(perks.nation, kind as u8);
            for (index, power) in self.tables.powers_of(perks.nation).iter().enumerate() {
                let scale = self.tables.scale(perks, index);
                if power.boon.foes
                    && touch >> index & 1 == 1
                    && scale > 0
                    && let Effect::Stat { stat, percent, .. } = &power.boon.effect
                    && power.boon.when.parts().all(|part| self.unit_meets(row, lord, part))
                {
                    raises[*stat as usize].own.percent += times(*percent, scale);
                }
            }
        }
        for carrier in self.carriers.iter().map(|carrier| *carrier as usize) {
            let lord = self.units.owner[carrier];
            let away = (self.units.x[carrier] - here.0, self.units.y[carrier] - here.1);
            let distance = length(away.0, away.1);
            for boon in &self.tables.data.units[usize::from(self.units.kind[carrier])].traits {
                let side = if boon.foes { self.is_foe(lord, owner) } else { lord == owner };
                let near = boon.reach > 0 && distance <= boon.reach * TILE;
                if !side
                    || !near
                    || !boon.effect.who().is_some_and(|who| who.picks(def))
                    || !boon.when.parts().all(|part| self.unit_meets(row, lord, part))
                {
                    continue;
                }
                match &boon.effect {
                    Effect::Stat { stat, percent, .. } => {
                        let raise = &mut raises[*stat as usize];
                        (raise.help, raise.harm) = (raise.help.max(*percent), raise.harm.min(*percent));
                    }
                    Effect::DamageTaken { percent, .. } => ward = ward.min(*percent),
                    Effect::Heal { per_10k, .. } => tended = tended.max(*per_10k),
                    _ => {}
                }
            }
        }
        if self.units.spurred[row] > self.tick {
            raises[Stat::Speed as usize].own.percent += i32::from(self.units.spur[row]);
        }
        let stats = self.tables.data.unit_stats(def).expect("validator menjamin setiap kelas punya stat");
        let up = |stat: Stat, base: i32| {
            let Raise { own, help, harm } = raises[stat as usize];
            // Tambahan datar dijadikan persen dari angka dasarnya, supaya ikut dibatasi bersama yang lain.
            let flat = if own.flat == 0 { 0 } else { own.flat * 100 / base.max(1) };
            (own.percent + flat + help + harm).clamp(LEAST, 1_000) as i16
        };
        let ups = [
            up(Stat::Attack, stats.attack),
            up(Stat::Hp, stats.hp),
            up(Stat::Speed, stats.speed),
            up(Stat::Rate, 100),
            self.reach_up(row, raises[Stat::Range as usize]),
            up(Stat::Sight, stats.sight),
        ];
        let fighting = !self.is_calm(self.units.fought[row]);
        let veil = if fighting { 0 } else { veil.clamp(0, 255) as u8 };
        let spotted = if veil > 0 { self.watchers(owner, here, i32::from(veil) * TILE) } else { 0 };
        let units = &mut self.units;
        (units.attack_up[row], units.hp_up[row], units.speed_up[row]) = (ups[0], ups[1], ups[2]);
        (units.rate_up[row], units.range_up[row], units.sight_up[row]) = (ups[3], ups[4], ups[5]);
        (units.ward[row], units.tended[row]) = (ward as i16, tended as u16);
        (units.sure[row], units.hardy[row]) = (sure, hardy);
        (units.veil[row], units.spotted[row]) = (veil, spotted);
    }

    /// Tambahan jangkauan dalam satuan posisi, karena persen terlalu kasar untuk satu petak.
    fn reach_up(&self, row: usize, Raise { own, help, harm }: Raise) -> i16 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[self.form_of(row)];
        let more = times(fighter.range, own.percent + help + harm) + units_of(own.flat);
        more.clamp(-fighter.range, i16::MAX.into()) as i16
    }

    /// Pemain lain yang punya unit atau bangunan sedekat ini, satu bit masing-masing.
    fn watchers(&self, owner: u8, here: (i32, i32), radius: i32) -> u16 {
        let mut found = 0;
        self.grid.around(
            here,
            radius,
            |other| {
                let away = (self.units.x[other] - here.0, self.units.y[other] - here.1);
                if self.units.owner[other] != owner && length(away.0, away.1) <= radius {
                    found |= 1 << self.units.owner[other];
                }
            },
            |_| false,
        );
        for site in self.buildings.rows().filter(|site| !self.buildings.kind[*site].is_wild()) {
            if self.buildings.owner[site] != owner && self.buildings.shape_of(site).distance(here) <= radius {
                found |= 1 << self.buildings.owner[site];
            }
        }
        found
    }

    /// Unit ini sedang bersembunyi dari pemain itu.
    pub(crate) fn is_hidden_from(&self, player: u8, row: usize) -> bool {
        self.units.veil[row] > 0
            && self.units.spotted[row] & 1 << player == 0
            && self.pact(player, self.units.owner[row]) != Pact::Alliance
    }

    /// HP penuh unit ini menurut pangkatnya. Milisi lebih lemah (`TMP-11`).
    pub(crate) fn unit_max_hp(&self, row: usize) -> i32 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[self.form_of(row)];
        let full = fighter.hp[usize::from(self.units.rank[row])];
        if self.units.militia[row] { full * self.tables.data.rules.militia.hp_percent / 100 } else { full }
    }

    /// Berapa kali lipat unit ini lebih tahan berkat HP bersyarat: angka penuhnya, dan angka semula.
    pub(crate) fn toughness(&self, row: usize) -> (i32, i32) {
        let full = self.unit_max_hp(row);
        let most = self.players[usize::from(self.units.owner[row])].fighters[self.form_of(row)].most.hp;
        (raised(full, self.units.hp_up[row], most.max(full)), full)
    }

    /// Serangan unit ini terhadap satu sasaran, atau angka umumnya kalau tanpa sasaran.
    pub(crate) fn attack_of(&self, row: usize, target: Option<u32>) -> i32 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[self.form_of(row)];
        let base = fighter.attack[usize::from(self.units.rank[row])];
        if !self.is_national() || base == 0 {
            return base;
        }
        let aimed = self.felt(row).filter(|felt| is_aimed(felt.boon) && self.is_meant_for(felt.boon, target));
        let aimed: i32 = aimed
            .map(|felt| match &felt.boon.effect {
                Effect::Stat { stat: Stat::Attack, percent, .. } => times(*percent, felt.scale),
                _ => 0,
            })
            .sum();
        let up = (i32::from(self.units.attack_up[row]) + aimed).clamp(LEAST, 1_000) as i16;
        raised(base, up, fighter.most.attack)
    }

    /// Tambahan serangan pertama setelah lama tidak bertempur, persen.
    pub(crate) fn opening(&self, row: usize, target: u32) -> i32 {
        if !self.is_national() || !self.is_calm(self.units.fought[row]) {
            return 0;
        }
        self.unit_total(row, Some(target), |effect| match effect {
            Effect::FirstStrike { percent, .. } => *percent,
            _ => 0,
        })
    }

    pub(crate) fn range_of(&self, row: usize) -> i32 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[self.form_of(row)];
        let range = fighter.range + i32::from(self.units.range_up[row]);
        if range == fighter.range { range } else { range.clamp(0, fighter.most.range.max(fighter.range)) }
    }

    /// Jeda serangnya setelah tambahan laju.
    pub(crate) fn pause_of(&self, row: usize) -> u16 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[self.form_of(row)];
        let up = i64::from(self.units.rate_up[row]);
        if up == 0 {
            return fighter.cooldown;
        }
        (rounded(i64::from(fighter.cooldown) * 100, 100 + up) as u16).max(fighter.most.cooldown)
    }

    pub(crate) fn speed_of(&self, row: usize) -> i32 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[usize::from(self.units.kind[row])];
        raised(fighter.speed, self.units.speed_up[row], fighter.most.speed)
    }

    /// Jarak pandang unit ini, petak.
    pub(crate) fn sight_of(&self, row: usize) -> i32 {
        let fighter = &self.players[usize::from(self.units.owner[row])].fighters[usize::from(self.units.kind[row])];
        raised(fighter.sight, self.units.sight_up[row], fighter.most.sight)
    }

    /// Kerusakan yang benar-benar terasa: dikurangi sifat dan HP bersyarat unit yang diserang.
    pub(crate) fn softened(&self, row: usize, hit: i32, from: Option<UnitClass>) -> i32 {
        let less = self.unit_total(row, None, |effect| match effect {
            Effect::DamageTaken { from: classes, percent, .. }
                if classes.is_empty() || from.is_some_and(|from| classes.contains(&from)) =>
            {
                *percent
            }
            _ => 0,
        });
        let percent = (100 + less + i32::from(self.units.ward[row])).max(10);
        let (stout, full) = self.toughness(row);
        rounded(i64::from(hit) * i64::from(percent) * i64::from(full), 100 * i64::from(stout.max(1)))
    }

    /// Unit yang baru dikenai `by` juga keracunan, kalau penyerangnya bisa.
    pub(crate) fn envenom(&mut self, by: usize, row: usize) {
        let poisons = self.felt(by).filter_map(|felt| match &felt.boon.effect {
            Effect::Poison { percent, seconds, .. } => Some((times(percent * 100, felt.scale) / seconds, *seconds)),
            _ => None,
        });
        let Some((rate, seconds)) = poisons.max() else { return };
        let (old, mut until) = (self.units.poisoned[row], self.tick + seconds.cast_unsigned() * TICKS_PER_SECOND);
        if old >= self.tick && old > 0 {
            // Iramanya dipertahankan, supaya serangan yang rapat tidak menunda racunnya terus-menerus.
            until = if until > old { until - (until - old) % TICKS_PER_SECOND } else { old };
        }
        self.units.poisoned[row] = until;
        self.units.poison[row] = self.units.poison[row].max(rate as u16);
    }

    fn run_poison(&mut self) {
        for row in 0..self.units.len() {
            let until = self.units.poisoned[row];
            if until == 0 || !self.units.alive[row] {
                continue;
            }
            if self.tick > until {
                (self.units.poisoned[row], self.units.poison[row]) = (0, 0);
            } else if (until - self.tick).is_multiple_of(TICKS_PER_SECOND) && self.units.hp[row] > 0 {
                let left = i64::from((until - self.tick) / TICKS_PER_SECOND) + 1;
                let full = i64::from(self.unit_max_hp(row)) * i64::from(self.units.poison[row]);
                // Selisih dua pembagian, jadi jumlahnya tepat. Racun saja tidak membunuh.
                let loss = (full * left / 10_000 - full * (left - 1) / 10_000) as i32;
                self.units.hp[row] = (self.units.hp[row] - loss).max(1);
            }
        }
    }

    // Bangunan.

    /// Satu syarat, dilihat dari satu tapak. `row` bangunan yang sudah berdiri di sana.
    pub(crate) fn site_meets(&self, owner: u8, corner: (i32, i32), size: u8, row: Option<usize>, part: &When) -> bool {
        let half = i32::from(size) * TILE / 2;
        let center = (corner.0 * TILE + half, corner.1 * TILE + half);
        match part {
            When::Terrain(wanted) => {
                self.map.cell_at(center.0, center.1).is_some_and(|cell| wanted.contains(&self.map.terrain_at(cell)))
            }
            When::NearTerrain(wanted, tiles) => self.has_terrain_near(corner, size, wanted, *tiles),
            When::Near(kinds, tiles) => self
                .finished(owner)
                .filter(|other| Some(*other) != row && kinds.contains(&self.buildings.kind[*other]))
                .any(|other| self.buildings.shape_of(other).distance(center) - half <= tiles * TILE),
            When::NearHero(tiles) => self.is_near_hero(owner, center, *tiles),
            When::Any(parts) => parts.iter().any(|part| self.site_meets(owner, corner, size, row, part)),
            When::OwnTerritory => self.is_home_ground(owner, corner, size),
            When::HomeIsland => {
                let island = self.island_at(corner, size);
                island != NO_REGION && self.cities(owner).any(|city| self.island_of(city) == island)
            }
            // Ditentukan saat antreannya berjalan, lihat `echo`.
            When::Repeat => false,
            _ => true,
        }
    }

    /// Kekuatan bersyarat yang berlaku untuk bangunan ini. Yang pertama dari jenisnya dan yang mengganti
    /// bangunan runtuh ditentukan saat memesan, jadi bitnya dipertahankan.
    fn site_fits(&self, row: usize) -> u32 {
        let owner = self.buildings.owner[row];
        let (corner, size) = ((self.buildings.x[row], self.buildings.y[row]), self.buildings.size[row]);
        let kept = self.buildings.fits[row];
        let meets = |bit: usize, when: &When| {
            when.parts().all(|part| match part {
                When::First | When::Rebuilt => kept >> bit & 1 == 1,
                When::Builders(hands) => self.crew.get(row).is_some_and(|crew| crew >= hands),
                When::Inside(kinds) => kinds.contains(&self.buildings.kind[row]),
                When::OutOfCombat => self.is_calm(self.buildings.struck[row]),
                _ => self.site_meets(owner, corner, size, Some(row), part),
            })
        };
        let mut fits = 0;
        let nation = self.players[usize::from(owner)].nation;
        for (index, power) in self.tables.powers_of(nation).iter().enumerate() {
            if power.local && !power.boon.effect.is_personal() && meets(index, &power.boon.when) {
                fits |= 1 << index;
            }
        }
        for (index, boon) in self.def_of(row).traits.iter().enumerate() {
            if self.gain(owner, &boon.when) > 0 && meets(POWERS + index, &boon.when) {
                fits |= 1 << (POWERS + index);
            }
        }
        fits
    }

    /// Kekuatan bersyarat yang berlaku kalau pemain memesan sesuatu di sini: bangunan ini, atau unit dari
    /// bangunan sejenis ini kalau `corner` kosong dan `inside` menyala.
    pub(crate) fn order_fits(&self, player: u8, kind: BuildingKind, corner: Option<(i32, i32)>, inside: bool) -> u32 {
        let state = &self.players[usize::from(player)];
        let (bit, size) = (1_u64 << kind as u32, self.tables.building(kind).size);
        let meets = |part: &When| match part {
            When::First => !inside && state.built & bit == 0,
            When::Rebuilt => !inside && state.razed & bit != 0,
            When::Builders(_) => false,
            When::Inside(kinds) => inside && kinds.contains(&kind),
            _ if part.sort() == Sort::Nation => true,
            _ => corner.is_some_and(|corner| self.site_meets(player, corner, size, None, part)),
        };
        let powers = self.tables.powers_of(state.nation).iter().enumerate();
        let fits = powers.filter(|(_, power)| power.local && power.boon.when.parts().all(meets));
        fits.fold(0, |bits, (index, _)| bits | 1 << index)
    }

    /// Tambahan hasil di tempat ini saja, kalau bangunan itu berdiri di sini, persen. Yang berlaku di
    /// mana-mana tidak dihitung, jadi angkanya hanya untuk membandingkan tempat.
    pub(crate) fn ground_bonus(&self, player: u8, kind: BuildingKind, at: (i32, i32), resource: Resource) -> i32 {
        let state = &self.players[usize::from(player)];
        let fits = self.order_fits(player, kind, Some(at), false);
        let powers = self.tables.powers_of(state.nation).iter().enumerate();
        let here = powers.filter(|(index, _)| fits >> index & 1 == 1).map(|(_, power)| match &power.boon.effect {
            Effect::Gather { resource: goods, building, percent }
                if goods.covers(resource) && building.is_none_or(|own| own == kind) =>
            {
                *percent
            }
            _ => 0,
        });
        here.sum()
    }

    /// Kekuatan `when` ini dipakai bangunan itu saat dipesan.
    pub(crate) fn used(&self, row: usize, when: &When) -> bool {
        let nation = self.players[usize::from(self.buildings.owner[row])].nation;
        let powers = self.tables.powers_of(nation).iter().enumerate();
        let mut powers = powers.filter(|(index, _)| self.buildings.fits[row] >> index & 1 == 1);
        powers.any(|(_, power)| power.boon.when.parts().any(|part| part == when))
    }

    /// Jumlah satu angka untuk satu bangunan: dari pemiliknya, dan dari sifat bangunan itu sendiri.
    pub(crate) fn site_total(&self, row: usize, number: impl Fn(&Effect) -> i32) -> i32 {
        let perks = self.players[usize::from(self.buildings.owner[row])].perks();
        let fits = self.buildings.fits[row];
        let shared = self.tables.total(perks, fits, &number);
        if fits >> POWERS == 0 {
            return shared;
        }
        let traits = self.def_of(row).traits.iter().enumerate().filter(|(at, _)| fits >> (POWERS + at) & 1 == 1);
        shared + traits.map(|(_, boon)| number(&boon.effect)).sum::<i32>()
    }

    /// Bonus satu stat bangunan ini.
    pub(crate) fn site_bonus(&self, row: usize, stat: Stat) -> Bonus {
        let (flat, percent) = raises(self.buildings.kind[row], stat);
        let limit = self.tables.data.rules.stat_bonus_max;
        Bonus { flat: self.site_total(row, flat), percent: self.site_total(row, percent).clamp(LEAST, limit) }
    }

    /// Menghitung ulang syarat dan tambahan HP satu bangunan, tanpa mengubah HP-nya.
    pub(crate) fn appraise(&mut self, row: usize) {
        if self.is_national() {
            self.buildings.fits[row] = self.site_fits(row);
            self.buildings.sturdy[row] = self.site_bonus(row, Stat::Hp).percent as i16;
        }
    }

    /// HP bangunan mengikuti HP penuhnya yang baru.
    pub(crate) fn rescale(&mut self, row: usize, before: i32) {
        let after = self.building_max_hp(row);
        if after != before && self.buildings.hp[row] > 0 {
            let hp = i64::from(self.buildings.hp[row]) * i64::from(after) / i64::from(before.max(1));
            self.buildings.hp[row] = hp.max(1) as i32;
        }
    }

    /// Sekali per detik untuk tiap bangunan.
    fn refresh_site(&mut self, row: usize) {
        let before = self.building_max_hp(row);
        self.appraise(row);
        self.rescale(row, before);
        let kind = self.buildings.kind[row];
        let mend = self.site_total(row, |effect| match effect {
            Effect::Heal { of: Healing::Buildings(kinds), per_10k, .. }
                if kinds.is_empty() || kinds.contains(&kind) =>
            {
                *per_10k
            }
            _ => 0,
        });
        let full = self.building_max_hp(row);
        if mend > 0 && self.buildings.done[row] && (1..full).contains(&self.buildings.hp[row]) {
            let gain = (i64::from(full) * i64::from(mend) / 10_000).max(1) as i32;
            self.buildings.hp[row] = (self.buildings.hp[row] + gain).min(full);
        }
    }

    // Putaran tiap tick.

    /// Menghitung ulang syarat bergilir, lalu semua yang berjalan terus: racun, pulih, dan milisi.
    pub(crate) fn run_boons(&mut self) {
        if !self.is_national() {
            return;
        }
        for player in 0..usize::from(self.player_count()) {
            if self.players[player].nation.is_none() || self.players[player].defeated {
                continue;
            }
            if self.tick.is_multiple_of(GROVE_SECONDS * TICKS_PER_SECOND) && self.counts_groves(player) {
                self.players[player].groves = self.count_groves(player as u8);
            }
            if self.tick.is_multiple_of(TICKS_PER_SECOND) {
                self.refresh_gains(player);
            }
        }
        let carrier = |row: &usize| {
            let kind = &self.tables.kinds[usize::from(self.units.kind[*row])];
            (kind.hero || kind.aura) && self.units.hp[*row] > 0
        };
        let mut carriers = std::mem::take(&mut self.carriers);
        carriers.extend(self.units.rows_out().filter(carrier).map(|row| row as u32));
        self.carriers = carriers;
        let turn = self.tick as usize % TURNS;
        for row in (turn..self.units.len()).step_by(TURNS) {
            if self.units.alive[row] && self.units.hp[row] > 0 {
                self.refresh_unit(row);
                self.recover(row);
            }
        }
        for row in (turn..self.buildings.len()).step_by(TURNS) {
            if self.buildings.alive[row] && !self.buildings.kind[row].is_wild() {
                self.refresh_site(row);
            }
        }
        // Dikosongkan, supaya unit yang lahir sebelum giliran berikutnya tidak membaca daftar yang basi.
        self.carriers.clear();
        self.run_poison();
        if self.tick.is_multiple_of(TICKS_PER_SECOND) {
            self.dismiss_militia();
        }
    }

    fn counts_groves(&self, player: usize) -> bool {
        let powers = self.tables.powers_of(self.players[player].nation);
        powers.iter().any(|power| power.boon.when.parts().any(|part| matches!(part, When::PerForest { .. })))
    }

    /// Pulih sendiri, dari kawan di sekitar, atau dari garnisunnya. Sekali per detik.
    fn recover(&mut self, row: usize) {
        let full = self.unit_max_hp(row);
        if self.units.hp[row] >= full {
            return;
        }
        let mend = self.unit_total(row, None, |effect| match effect {
            Effect::Heal { of: Healing::Units(_), per_10k, .. } => *per_10k,
            _ => 0,
        });
        let rest = self.buildings.row(EntityId(self.units.inside[row])).map_or(0, |host| {
            self.site_total(host, |effect| match effect {
                Effect::Garrison { heal_per_10k, .. } => *heal_per_10k,
                _ => 0,
            })
        });
        let total = mend + rest + i32::from(self.units.tended[row]);
        if total > 0 {
            let gain = (i64::from(full) * i64::from(total) / 10_000).max(1) as i32;
            self.units.hp[row] = (self.units.hp[row] + gain).min(full);
        }
    }

    /// Tambahan perawatan untuk unit ini, persen: dari bangsanya, dan dari yang merawatnya.
    pub(crate) fn care(&self, row: usize, by: Option<usize>) -> i32 {
        if !self.is_national() {
            return 0;
        }
        let own = self.unit_total(row, None, |effect| match effect {
            Effect::Heal { of: Healing::Units(_), percent, .. } => *percent,
            _ => 0,
        });
        let kind = by.map(|site| self.buildings.kind[site]);
        let care = crate::tables::cares(kind);
        own + by.map_or_else(|| self.player_total(self.units.owner[row], &care), |site| self.site_total(site, &care))
    }

    // Kejadian.

    /// Memberi hadiah bangsa untuk satu kejadian. `site` bangunan tempat hadiahnya muncul.
    pub(crate) fn happen(&mut self, player: u8, moment: Moment, site: Option<usize>) {
        let state = &self.players[usize::from(player)];
        let Some(nation) = state.nation.map(usize::from).filter(|_| !state.defeated) else { return };
        if let Some(city) = site.filter(|_| moment == Moment::Raid) {
            self.rouse(player, city);
        }
        for index in 0..self.tables.powers[nation].len() {
            let scale = self.tables.scale(self.players[usize::from(player)].perks(), index);
            let when = &self.tables.powers[nation][index].boon.when;
            let timely = when.is_event() != (moment == Moment::Start) && when.parts().all(|part| moment.matches(part));
            if scale == 0 || !timely {
                continue;
            }
            let wait = when.parts().find_map(|part| match part {
                When::CityAttacked { wait } => Some(wait.cast_unsigned() * TICKS_PER_SECOND),
                _ => None,
            });
            if let Some((city, wait)) = site.zip(wait) {
                if self.tick < self.buildings.alarm[city] {
                    continue;
                }
                self.buildings.alarm[city] = self.tick + wait;
            }
            match self.tables.powers[nation][index].boon.effect.clone() {
                Effect::Grant { stock, units, soldiers, militia } => {
                    self.players[usize::from(player)].receive(&stock.scaled(scale.into(), 100));
                    let many = |count: u8| times(count.into(), scale);
                    for (id, count) in units {
                        if let Some(kind) = self.tables.data.unit_index(&id) {
                            for _ in 0..many(count) {
                                self.bestow(player, site, kind);
                            }
                        }
                    }
                    let age = self.players[usize::from(player)].age;
                    if let Some(kind) = self.tables.data.unit_in_line(UnitClass::Inf, age) {
                        for _ in 0..many(soldiers) {
                            self.bestow(player, site, kind);
                        }
                        for _ in 0..many(militia) {
                            self.call_militia(player, site, kind);
                        }
                    }
                }
                Effect::Reveal { seconds, islands } => self.chart(player, seconds, islands),
                Effect::Heal { of: Healing::Units(who), per_10k, .. } => {
                    self.heal_all(player, &who, times(per_10k, scale));
                }
                _ => {}
            }
        }
    }

    /// Satu unit gratis di tepi bangunan ini. Kapal muncul di dermaga. Kalau tidak ada tempat yang cocok,
    /// pemain mendapat harganya.
    pub(crate) fn bestow(&mut self, player: u8, site: Option<usize>, kind: u8) -> Option<usize> {
        let mut hosts: Vec<usize> = site.into_iter().chain(self.finished(player)).collect();
        if self.tables.kinds[usize::from(kind)].travel.is_water() {
            sort_by_key(&mut hosts, |host| self.buildings.kind[*host] != BuildingKind::Dock);
        }
        let spot = hosts.into_iter().find_map(|host| {
            let cell = self.launch_cell(host, kind, self.gathering_point(host))?;
            Some((host, cell))
        });
        if let Some((host, cell)) = spot {
            return self.muster(host, kind, cell);
        }
        let worth = self.unit_cost(player, kind);
        self.players[usize::from(player)].receive(&worth);
        None
    }

    /// Milisi: prajurit yang lebih lemah, tidak memakan populasi, dan bubar sendiri (`TMP-11`).
    pub(crate) fn call_militia(&mut self, player: u8, site: Option<usize>, kind: u8) {
        if let Some(row) = self.bestow(player, site, kind) {
            self.units.militia[row] = true;
            self.units.hp[row] = self.unit_max_hp(row);
            self.units.fought[row] = self.tick;
        }
    }

    fn dismiss_militia(&mut self) {
        let wait = self.tables.data.rules.militia.seconds.cast_unsigned() * TICKS_PER_SECOND;
        for row in 0..self.units.len() {
            if self.units.alive[row] && self.units.militia[row] && self.tick - self.units.fought[row] >= wait {
                self.remove_unit(row, false);
            }
        }
    }

    /// Peta terbuka: terlihat selama sekian detik, atau hanya dikenal kalau 0.
    fn chart(&mut self, player: u8, seconds: i32, islands: bool) {
        if !self.fog.is_on() {
            return;
        }
        if seconds > 0 {
            self.players[usize::from(player)].glimpse = self.tick + seconds.cast_unsigned() * TICKS_PER_SECOND;
            return;
        }
        for cell in 0..self.map.cells() as u32 {
            if !islands || self.map.region(cell) != NO_REGION {
                self.fog.stamp(player.into(), cell, 0, crate::fog::EXPLORED);
            }
        }
    }

    fn heal_all(&mut self, player: u8, who: &Who, per_10k: i32) {
        for row in 0..self.units.len() {
            let own = self.units.alive[row] && self.units.owner[row] == player && self.units.hp[row] > 0;
            if own && who.picks(&self.tables.data.units[usize::from(self.units.kind[row])]) {
                let full = self.unit_max_hp(row);
                let gain = (i64::from(full) * i64::from(per_10k) / 10_000) as i32;
                self.units.hp[row] = (self.units.hp[row] + gain).min(full);
            }
        }
    }

    // Aturan lain yang membaca kekuatan bangsa.

    /// Lama satu pekerjaan di bangunan ini, dalam tick.
    pub(crate) fn lead_time(&self, row: usize, seconds: i32, order: &Order) -> u32 {
        duration(seconds, self.site_total(row, hastens(order)))
    }

    /// Pesanan yang sama dengan yang baru saja selesai dikerjakan sekian persen lebih singkat, atau `None`
    /// kalau bangunan ini tidak punya sifat itu.
    pub(crate) fn echo(&self, row: usize, kind: u8) -> Option<i32> {
        let order = Order::Unit(&self.tables.data.units[usize::from(kind)]);
        let traits = self.def_of(row).traits.iter();
        let mut again = traits.filter(|boon| boon.when.parts().any(|part| *part == When::Repeat)).peekable();
        again.peek()?;
        let faster = again.map(|boon| -hastens(&order)(&boon.effect)).sum();
        Some(if self.buildings.latest[row] == kind { faster } else { 0 })
    }

    /// Lama latih yang berubah karena sifat unit itu sendiri di tempat latihnya, persen.
    pub(crate) fn head_start(&self, row: usize, unit: &UnitDef) -> i32 {
        let owner = self.buildings.owner[row];
        let (corner, size) = ((self.buildings.x[row], self.buildings.y[row]), self.buildings.size[row]);
        let own = unit.traits.iter().filter(|boon| {
            let inside = boon.when.parts().any(|part| matches!(part, When::Inside(_)));
            boon.reach == 0
                && !inside
                && self.gain(owner, &boon.when) > 0
                && boon.when.parts().all(|part| self.site_meets(owner, corner, size, None, part))
        });
        own.map(|boon| hastens(&Order::Unit(unit))(&boon.effect)).sum()
    }

    /// Tambahan jarahan pasukan pemain ini saat merebut kota, persen.
    pub(crate) fn raid_bonus(&self, player: u8) -> i32 {
        let age = self.players[usize::from(player)].age;
        let Some(kind) = self.tables.data.unit_in_line(UnitClass::Inf, age) else { return 0 };
        let def = &self.tables.data.units[usize::from(kind)];
        self.player_total(player, |effect| match effect {
            Effect::Plunder { who, percent } if who.picks(def) => *percent,
            _ => 0,
        })
    }

    /// Hadiah reruntuhan pemain ini, persen dari biasanya (`EKO-15`).
    pub(crate) fn finders_share(&self, player: u8) -> i32 {
        100 + self.player_total(player, |effect| match effect {
            Effect::ExploreReward { percent } => *percent,
            _ => 0,
        })
    }

    /// Kota netral ini di bawah perlindungan pemain lain, sehingga pengaruh `player` tidak bertambah.
    pub(crate) fn is_shielded(&self, town: usize, player: u8) -> bool {
        let shape = self.buildings.shape_of(town);
        let immune = |effect: &Effect| i32::from(matches!(effect, Effect::InfluenceImmune));
        self.is_national()
            && (0..self.player_count()).filter(|other| *other != player).any(|other| {
                self.player_total(other, immune) > 0
                    && self.cities(other).any(|city| {
                        let reach = self.city_radius(city) * TILE;
                        self.buildings.shape_of(city).distance((shape.x, shape.y)) <= reach
                    })
            })
    }

    /// Zaman bangunan ini terbuka untuk pemain itu.
    #[must_use]
    pub fn opens_at(&self, player: u8, kind: BuildingKind) -> u8 {
        let perks = self.players[usize::from(player)].perks();
        if kind == BuildingKind::Landmark {
            let nation = perks.nation.map(|nation| &self.tables.data.nations[usize::from(nation)]);
            return nation.map_or(u8::MAX, |nation| nation.landmark.age);
        }
        let base = self.tables.building(kind).age;
        let early = self.tables.powers_of(perks.nation).iter().filter_map(|power| match power.boon.effect {
            Effect::Unlock { building, age } if building == kind => Some(age),
            _ => None,
        });
        early.min().map_or(base, |age| age.min(base)).max(self.locked_until(player, kind))
    }

    /// Harga ini setelah potongan bangsa. Bersama potongan lain tetap di dalam batas `TMP-1`, kecuali
    /// yang memang gratis.
    pub(crate) fn bargain(&self, player: u8, order: &Order, full: Cost, cut: Cost, fits: u32) -> Cost {
        let perks = self.players[usize::from(player)].perks();
        if perks.nation.is_none() && perks.programs == 0 {
            return cut;
        }
        self.tables.floored(full, self.tables.discounted(cut, order, perks, fits))
    }

    /// Atrisi tambahan untuk unit ini di wilayah pemain itu, persen.
    pub(crate) fn harshness(&self, row: usize, lord: u8) -> i32 {
        let perks = self.players[usize::from(lord)].perks();
        let powers = self.tables.powers_of(perks.nation).iter().enumerate();
        let felt = powers.map(|(index, power)| match &power.boon.effect {
            Effect::Attrition { percent } if power.boon.when.parts().all(|part| self.unit_meets(row, lord, part)) => {
                times(*percent, self.tables.scale(perks, index))
            }
            _ => 0,
        });
        felt.sum()
    }

    /// Penumpang yang menembak dari kapalnya ikut bergerak bersama kapal itu.
    pub(crate) fn carry_along(&mut self) {
        if !self.is_national() {
            return;
        }
        for row in 0..self.units.len() {
            if self.units.alive[row]
                && self.units.inside[row] != NONE
                && let Some(ship) = self.ship_of(row)
            {
                (self.units.x[row], self.units.y[row]) = (self.units.x[ship], self.units.y[ship]);
            }
        }
    }

    /// Kapal tempat unit ini bisa menembak, kalau ia sedang menumpang di sana.
    pub(crate) fn ship_of(&self, row: usize) -> Option<usize> {
        let shoots = self.tables.data.units[usize::from(self.units.kind[row])].knack.fires_aboard;
        let ship = self.units.row(EntityId(self.units.inside[row])).filter(|_| shoots)?;
        (self.travel_of(ship).is_water() && self.units.is_out(ship)).then_some(ship)
    }
}
