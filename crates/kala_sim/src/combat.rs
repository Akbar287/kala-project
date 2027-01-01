//! Memilih sasaran, menyerang, dan gugur (§5).

use crate::avoid::length;
use crate::lane::NO_REGION;
use crate::tables::{Against, Bonus, Kind, damage, times, units_of};
use crate::units::{NONE, Task};
use crate::world::{Event, World};
use kala_data::{Effect, EntityId, Missile, Stance, Stat, TILE, UnitClass};

/// Sasaran dicari oleh seperempat unit tiap tick (§12.4).
const TARGET_TURNS: usize = 4;
/// Kelonggaran supaya dua badan yang bersentuhan selalu terjangkau.
const CONTACT: i32 = TILE / 16;
/// Jangkauan lebih dari ini berarti penembak.
pub(crate) const MELEE_RANGE: i32 = 2 * TILE;
/// Sejauh ini dari tempat jaganya unit bertahan mau mengejar.
const DEFEND_RANGE: i32 = 5 * TILE;

/// Badan sasaran: kotak untuk bangunan, titik untuk unit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape {
    pub x: i32,
    pub y: i32,
    /// Setengah sisi bangunan, atau 0 untuk unit.
    pub half: i32,
    pub radius: i32,
}

impl Shape {
    /// Titik terdekat di badan sasaran.
    pub fn nearest_point(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x.clamp(self.x - self.half, self.x + self.half), y.clamp(self.y - self.half, self.y + self.half))
    }

    pub fn distance(&self, from: (i32, i32)) -> i32 {
        let point = self.nearest_point(from);
        length(point.0 - from.0, point.1 - from.1)
    }
}

impl World {
    pub(crate) fn shape(&self, id: u32) -> Option<Shape> {
        let id = EntityId(id);
        if id.is_building() {
            return self.buildings.shape(id);
        }
        let row = self.units.row(id).filter(|row| self.units.hp[*row] > 0 && self.units.is_out(*row))?;
        let radius = self.tables.kinds[usize::from(self.units.kind[row])].radius;
        Some(Shape { x: self.units.x[row], y: self.units.y[row], half: 0, radius })
    }

    /// Jarak antarpusat yang cukup untuk menyerang. Dua badan yang bersentuhan selalu cukup.
    pub(crate) fn reach(&self, row: usize, target: &Shape) -> i32 {
        let radius = self.tables.kinds[usize::from(self.units.kind[row])].radius;
        self.range_of(row).max(radius + target.radius + CONTACT)
    }

    pub(crate) fn owner_of(&self, id: u32) -> Option<u8> {
        let id = EntityId(id);
        if id.is_building() {
            self.buildings.row(id).map(|row| self.buildings.owner[row])
        } else {
            self.units.row(id).map(|row| self.units.owner[row])
        }
    }

    /// Berhenti membidik untuk sementara. Perintah menyerang dari pemain tetap diingat, jadi dilanjutkan
    /// begitu unitnya bisa bertempur lagi.
    pub(crate) fn lower_weapon(&mut self, row: usize) {
        if self.units.task[row] != Task::Attack {
            self.units.target[row] = NONE;
        }
    }

    /// Langkah 5 §12.4: seperempat unit memilih musuh terdekat yang terlihat.
    pub(crate) fn find_targets(&mut self) {
        for row in (self.tick as usize % TARGET_TURNS..self.units.len()).step_by(TARGET_TURNS) {
            // Sebagian penumpang kapal menembak dari geladaknya.
            let aboard = self.units.alive[row] && !self.units.is_out(row) && self.ship_of(row).is_some();
            if (!self.units.is_out(row) && !aboard) || self.is_down(row) {
                continue;
            }
            let owner = self.units.owner[row];
            let fighter = &self.players[usize::from(owner)].fighters[self.form_of(row)];
            let (armed, sight, range) = (fighter.attack[0] > 0, self.sight_of(row) * TILE, self.range_of(row));
            let task = self.units.task[row];
            let looks = match task {
                Task::Idle => self.units.stance[row] != Stance::HoldFire,
                Task::Work => self.units.levied[row] > 0 && self.units.stance[row] != Stance::HoldFire,
                Task::AttackMove => true,
                Task::Move => self.tables.data.units[usize::from(self.units.kind[row])].knack.moving_fire,
                Task::Attack
                | Task::Board
                | Task::Fish
                | Task::Land
                | Task::Settle
                | Task::Sabotage
                | Task::Trade
                | Task::Collect => false,
            };
            if !armed || !looks {
                continue;
            }
            let here = (self.units.x[row], self.units.y[row]);
            let against = &self.tables.kinds[self.form_of(row)].against;
            if aboard || task == Task::Move {
                // Menembak yang terjangkau saja, tanpa meninggalkan jalannya.
                self.units.target[row] = self.weakest_in_range(here, owner, range, against).unwrap_or(NONE);
                continue;
            }
            let ranged = range > MELEE_RANGE;
            if !ranged && self.in_reach(row) {
                // Petarung jarak dekat menyelesaikan lawannya dulu.
                continue;
            }
            let found = ranged.then(|| self.weakest_in_range(here, owner, range, against)).flatten();
            let found =
                found.or_else(|| self.nearest_enemy(here, owner, sight, |row| self.can_hit(against, row), Some(row)));
            let found =
                found.or_else(|| (task == Task::AttackMove).then(|| self.nearest_enemy_building(row, sight)).flatten());
            self.units.target[row] = found.filter(|id| self.may_pursue(row, *id)).unwrap_or(NONE);
        }
    }

    /// Pengganda ini berlaku untuk unit itu, misalnya bukan pedang melawan pesawat (`TMP-3`).
    fn can_hit(&self, against: &Against, row: usize) -> bool {
        against[self.tables.kinds[self.form_of(row)].class as usize] > 0
    }

    /// Sasaran ini sedang terbang.
    fn is_high(&self, target: u32) -> bool {
        self.units.row(EntityId(target)).is_some_and(|row| self.travel_of(row).is_air())
    }

    /// Unit ini punya senjata yang mempan terhadap sasaran itu.
    pub(crate) fn can_harm(&self, row: usize, target: EntityId) -> bool {
        let kind = self.form_of(row);
        let armed = self.players[usize::from(self.units.owner[row])].fighters[kind].attack[0] > 0;
        armed
            && (target.is_building()
                || self.units.row(target).is_some_and(|other| self.can_hit(&self.tables.kinds[kind].against, other)))
    }

    /// Sasaran ini terjangkau sekarang, atau bisa didekati lewat lajur unit itu sendiri.
    fn can_engage(&self, row: usize, target: &Shape) -> bool {
        let travel = self.travel_of(row);
        let region = self.region_of(row);
        region == NO_REGION
            || self.region_at(travel, (target.x, target.y)) == region
            || target.distance((self.units.x[row], self.units.y[row])) <= self.reach(row, target)
    }

    /// Unit bertahan tidak meninggalkan tempat jaganya terlalu jauh.
    fn may_pursue(&self, row: usize, id: u32) -> bool {
        if self.is_planted(row) {
            let here = (self.units.x[row], self.units.y[row]);
            return self.shape(id).is_some_and(|shape| shape.distance(here) <= self.reach(row, &shape));
        }
        if self.units.stance[row] != Stance::Defensive || self.units.task[row] != Task::Idle {
            return true;
        }
        let Some(shape) = self.shape(id) else { return false };
        shape.distance((self.units.home_x[row], self.units.home_y[row])) <= DEFEND_RANGE + self.reach(row, &shape)
    }

    /// Sasaran unit itu masih terjangkau tanpa bergerak.
    pub(crate) fn in_reach(&self, row: usize) -> bool {
        let here = (self.units.x[row], self.units.y[row]);
        self.units.target[row] != NONE
            && self.shape(self.units.target[row]).is_some_and(|shape| shape.distance(here) <= self.reach(row, &shape))
    }

    /// Sasaran penembak: di jarak yang sama, musuh yang sudah terluka didahulukan. Pekerja dan
    /// pendukung baru ditembak kalau tidak ada yang bersenjata.
    fn weakest_in_range(&self, here: (i32, i32), owner: u8, range: i32, against: &Against) -> Option<u32> {
        let units = &self.units;
        let mut best: Option<(bool, i32, i32, u32)> = None;
        self.grid.around(
            here,
            range,
            |row| {
                let foe = self.is_foe(owner, units.owner[row]) && units.hp[row] > 0;
                if !foe || !self.can_hit(against, row) || self.flies_flag(row) {
                    return;
                }
                let distance = length(units.x[row] - here.0, units.y[row] - here.1);
                if distance > range || !self.sees_unit(owner, row) {
                    return;
                }
                let fighter = &self.players[usize::from(units.owner[row])].fighters[self.form_of(row)];
                let key = (fighter.attack[0] == 0, distance / TILE, units.hp[row], units.id(row).0);
                if best.is_none_or(|best| key < best) {
                    best = Some(key);
                }
            },
            |_| false,
        );
        best.map(|(.., id)| id)
    }

    /// Musuh terdekat yang bisa melawan, atau kalau tidak ada, musuh terdekat apa pun.
    /// `by` membatasi pilihan ke musuh yang bisa dihadapi unit itu.
    fn nearest_enemy(
        &self,
        here: (i32, i32),
        owner: u8,
        radius: i32,
        can_hit: impl Fn(usize) -> bool,
        by: Option<usize>,
    ) -> Option<u32> {
        let units = &self.units;
        let mut armed = (radius, NONE);
        let mut other = (radius, NONE);
        let best = std::cell::Cell::new(radius);
        self.grid.around(
            here,
            radius,
            |row| {
                let foe = self.is_foe(owner, units.owner[row]) && units.hp[row] > 0;
                if !foe || !can_hit(row) || self.flies_flag(row) {
                    return;
                }
                let distance = length(units.x[row] - here.0, units.y[row] - here.1);
                let fighter = &self.players[usize::from(units.owner[row])].fighters[self.form_of(row)];
                let slot = if fighter.attack[0] > 0 { &mut armed } else { &mut other };
                // Jarak yang sama dimenangkan ID terkecil (`TEK-4`).
                let better = distance < slot.0 || (distance == slot.0 && units.id(row).0 < slot.1);
                let engages = |by: usize| self.shape(units.id(row).0).is_some_and(|shape| self.can_engage(by, &shape));
                if better && self.sees_unit(owner, row) && by.is_none_or(engages) {
                    *slot = (distance, units.id(row).0);
                    if fighter.attack[0] > 0 {
                        best.set(distance);
                    }
                }
            },
            |covered| best.get() <= covered,
        );
        [armed.1, other.1].into_iter().find(|id| *id != NONE)
    }

    fn nearest_enemy_building(&self, by: usize, radius: i32) -> Option<u32> {
        let (here, owner) = ((self.units.x[by], self.units.y[by]), self.units.owner[by]);
        let near = self.buildings.rows().filter(|row| self.is_target(*row, owner));
        let near = near.filter_map(|row| {
            let id = self.buildings.id(row);
            let shape = self.buildings.shape(id)?;
            let distance = shape.distance(here);
            let close = distance <= radius && self.sees(owner, shape.x, shape.y);
            (close && self.can_engage(by, &shape)).then_some((distance, id.0))
        });
        near.min().map(|(_, id)| id)
    }

    /// Langkah 6 §12.4. Kerusakan langsung berlaku; proyektil hanya digambar.
    pub(crate) fn attack(&mut self) {
        let count = self.units.len();
        if count == 0 {
            return;
        }
        // Titik mulainya berputar, jadi tidak ada pemain yang selalu menyerang lebih dulu.
        let start = (u64::from(self.tick) * 7919 % count as u64) as usize;
        for index in 0..count {
            let row = (start + index) % count;
            if !self.units.alive[row] || self.units.hp[row] <= 0 {
                continue;
            }
            self.units.cooldown[row] = self.units.cooldown[row].saturating_sub(1);
            let target = self.units.target[row];
            if target == NONE || self.is_down(row) {
                continue;
            }
            let flagged = self.units.row(EntityId(target)).is_some_and(|target| self.flies_flag(target));
            let Some(shape) = self.shape(target).filter(|_| !flagged) else {
                self.units.target[row] = NONE;
                continue;
            };
            let here = (self.units.x[row], self.units.y[row]);
            if !self.truces.is_empty() && (self.is_truce(here) || self.is_truce((shape.x, shape.y))) {
                continue;
            }
            if self.units.cooldown[row] == 0 && shape.distance(here) <= self.reach(row, &shape) {
                self.strike(row, target, &shape);
            }
        }
    }

    fn strike(&mut self, row: usize, target: u32, shape: &Shape) {
        let (owner, kind) = (self.units.owner[row], self.form_of(row));
        let fighter = self.players[usize::from(owner)].fighters[kind];
        let Kind { against, versus_building, class, .. } = self.tables.kinds[kind];
        let attack = self.attack_of(row, Some(target)) * (100 + self.opening(row, target)) / 100;
        self.units.cooldown[row] = self.pause_of(row);
        self.lower_flag(row);
        (self.units.fought[row], self.units.veil[row]) = (self.tick, 0);
        let point = shape.nearest_point((self.units.x[row], self.units.y[row]));
        let missile = self.tables.data.units[kind].missile;
        // Bom dijatuhkan dari dekat, tetapi jatuhnya tetap digambar.
        if fighter.range > MELEE_RANGE || missile == Missile::Bomb {
            self.events.push(Event::Shot {
                from: (self.units.x[row], self.units.y[row]),
                to: point,
                missile,
                high: [self.travel_of(row).is_air(), self.is_high(target)],
            });
        }
        if EntityId(target).is_building() {
            let hit = damage(attack, versus_building, self.building_armor(target));
            self.damage_building(target, hit, owner, Some(row));
        } else if fighter.splash == 0 {
            self.wound(target, attack, &against, Some(class), Some(row));
        }
        if fighter.splash > 0 {
            // Ledakan di darat tidak mengenai pesawat di atasnya, dan sebaliknya.
            let high = self.is_high(target);
            let mut hit = std::mem::take(&mut self.scratch);
            hit.clear();
            self.grid.around(
                (shape.x, shape.y),
                fighter.splash,
                |other| {
                    let away = (self.units.x[other] - shape.x, self.units.y[other] - shape.y);
                    let level = self.travel_of(other).is_air() == high;
                    if level && self.is_foe(owner, self.units.owner[other]) && length(away.0, away.1) <= fighter.splash
                    {
                        hit.push(self.units.id(other).0);
                    }
                },
                |_| false,
            );
            hit.iter().for_each(|id| self.wound(*id, attack, &against, Some(class), Some(row)));
            self.scratch = hit;
        }
    }

    /// Potongan kerusakan dari parit sendiri di bawah unit ini, persen.
    fn cover_of(&self, row: usize) -> i32 {
        let cell = self.map.cell_at(self.units.x[row], self.units.y[row]);
        let site = cell.and_then(|cell| self.map.building_at(cell)).and_then(|id| self.buildings.row(EntityId(id)));
        let site =
            site.filter(|site| self.buildings.done[*site] && self.buildings.owner[*site] == self.units.owner[row]);
        let cover = site.and_then(|site| self.def_of(site).cover.as_ref());
        let class = self.tables.kinds[self.form_of(row)].class;
        cover.filter(|cover| cover.classes.contains(&class)).map_or(0, |cover| cover.percent)
    }

    /// Melukai satu unit. `against` adalah pengganda penyerangnya (§5.3), dan `from` kelasnya.
    pub(crate) fn wound(
        &mut self,
        id: u32,
        attack: i32,
        against: &Against,
        from: Option<UnitClass>,
        by: Option<usize>,
    ) {
        let Some(row) = self.units.row(EntityId(id)).filter(|row| self.units.hp[*row] > 0) else { return };
        if self.flies_flag(row) {
            return;
        }
        let kind = self.form_of(row);
        let owner = usize::from(self.units.owner[row]);
        let armor = self.players[owner].fighters[kind].armor - by.map_or(0, |by| self.piercing(by));
        let hit = damage(attack, against[self.tables.kinds[kind].class as usize], armor.max(0));
        let hit = (hit * (100 - self.cover_of(row)) / 100).max(1);
        let hit = if self.is_national() { self.softened(row, hit, from).max(1) } else { hit };
        self.units.hp[row] -= hit;
        (self.units.fought[row], self.units.veil[row]) = (self.tick, 0);
        if self.units.hp[row] > 0 {
            if let Some(by) = by.filter(|_| self.is_national()) {
                self.envenom(by, row);
            }
            self.answer(row, by);
            return;
        }
        self.dying.push(row as u32);
        if let Some(by) = by {
            self.reward(by, self.tables.kinds[kind].value);
            self.drop_goods(row, by);
        }
    }

    /// Armor yang diabaikan unit ini.
    fn piercing(&self, row: usize) -> i32 {
        let def = &self.tables.data.units[usize::from(self.units.kind[row])];
        if def.knack.pierce == 0 { 0 } else { self.tables.powered(def.knack.pierce, def.age) }
    }

    /// Unit yang diserang tanpa sedang bertugas membalas, walaupun penyerangnya di luar pandangannya.
    fn answer(&mut self, row: usize, by: Option<usize>) {
        let idle = self.units.task[row] == Task::Idle && self.units.target[row] == NONE;
        if let Some(by) = by
            && idle
            && self.units.stance[row] == Stance::Aggressive
            && self.can_harm(row, self.units.id(by))
            && self.shape(self.units.id(by).0).is_some_and(|shape| self.can_engage(row, &shape))
        {
            self.units.target[row] = self.units.id(by).0;
        }
    }

    /// Veteran naik tingkat menurut nilai lawan yang dijatuhkan (`TMP-5`).
    pub(crate) fn reward(&mut self, row: usize, value: i32) {
        let kind = usize::from(self.units.kind[row]);
        let faster = self.unit_total(row, None, |effect| match effect {
            Effect::Veterancy { percent, .. } => *percent,
            _ => 0,
        });
        self.units.score[row] = self.units.score[row].saturating_add(value * (100 + faster) / 100);
        let own = self.tables.kinds[kind].value;
        let kills = self.tables.data.rules.veteran_kills;
        let rank = kills.iter().filter(|needed| self.units.score[row] >= **needed * own).count() as u8;
        if rank > self.units.rank[row] {
            let hp = self.players[usize::from(self.units.owner[row])].fighters[kind].hp;
            self.units.hp[row] += hp[usize::from(rank)] - hp[usize::from(self.units.rank[row])];
            self.units.rank[row] = rank;
        }
    }

    /// Unit yang sudah terlatih mulai dari tingkat ini, seperti yang menjatuhkan lawan secukupnya.
    pub(crate) fn promote(&mut self, row: usize, rank: u8) {
        let own = self.tables.kinds[usize::from(self.units.kind[row])].value;
        let needed = self.tables.data.rules.veteran_kills[usize::from(rank) - 1] * own;
        self.reward(row, needed);
    }

    /// Langkah 8 §12.4: unit yang gugur meninggalkan peta.
    pub(crate) fn bury(&mut self) {
        for row in std::mem::take(&mut self.dying) {
            let row = row as usize;
            if self.units.alive[row] {
                self.break_squad(row);
                self.remove_unit(row, true);
            }
        }
    }

    /// Menara dan Balai Kota menembak musuh terdekat dalam jangkauan.
    pub(crate) fn buildings_attack(&mut self) {
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] {
                continue;
            }
            let kind = self.buildings.kind[row];
            let Some(attack) = self.tables.building(kind).attack else { continue };
            self.buildings.cooldown[row] = self.buildings.cooldown[row].saturating_sub(1);
            let idle = !self.buildings.done[row] || self.buildings.hp[row] <= 0 || self.is_halted(row);
            if self.buildings.cooldown[row] > 0 || idle {
                continue;
            }
            let Some(shape) = self.buildings.shape(self.buildings.id(row)) else { continue };
            let owner = self.buildings.owner[row];
            if self.foes[usize::from(owner)] == 0 {
                continue;
            }
            let reach = units_of(self.gun_range(row)) + shape.half;
            let age = self.players[usize::from(owner)].age;
            let perks = self.players[usize::from(owner)].perks();
            let mut against = self.tables.building_against(&attack, age);
            let versus = |unit: usize| self.tables.building_versus(kind, self.units.kind[unit], perks);
            let can_hit = |unit: usize| self.can_hit(&against, unit) || versus(unit) > 0;
            let Some(target) = self.nearest_enemy((shape.x, shape.y), owner, reach, can_hit, None) else {
                // Tidak perlu mencari lagi tiap tick.
                self.buildings.cooldown[row] = 3;
                continue;
            };
            if let Some(unit) = self.units.row(EntityId(target)) {
                let class = self.tables.kinds[usize::from(self.units.kind[unit])].class;
                against[class as usize] += versus(unit);
            }
            let Some(to) = self.shape(target) else { continue };
            if !self.truces.is_empty() && (self.is_truce((shape.x, shape.y)) || self.is_truce((to.x, to.y))) {
                continue;
            }
            self.buildings.cooldown[row] = attack.cooldown as u16;
            let armed = age >= self.tables.data.rules.firearms_age;
            let missile = if armed { Missile::Bullet } else { Missile::Arrow };
            let high = [false, self.is_high(target)];
            self.events.push(Event::Shot { from: (shape.x, shape.y), to: (to.x, to.y), missile, high });
            self.wound(target, self.firepower(row), &against, None, None);
        }
    }

    /// Serangan bangunan ini bersama garnisunnya. 0 berarti tidak menembak.
    pub(crate) fn firepower(&self, row: usize) -> i32 {
        let Some(attack) = self.def_of(row).attack else { return 0 };
        let power = self.tables.powered(attack.attack, self.players[usize::from(self.buildings.owner[row])].age);
        times(power, 100 + self.site_bonus(row, Stat::Attack).percent) * (100 + self.garrison_bonus(row)) / 100
    }

    /// Jangkauan bangunan ini, seperseribu petak.
    pub(crate) fn gun_range(&self, row: usize) -> i32 {
        let Bonus { flat, percent } = self.site_bonus(row, Stat::Range);
        self.def_of(row).attack.map_or(0, |attack| times(attack.range + flat * 1000, 100 + percent))
    }
}
