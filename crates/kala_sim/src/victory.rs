//! Merebut kota dan menentukan pemenang (`EKO-19`, `PETA-5`, `PETA-9`).

use crate::avoid::length;
use crate::boons::Moment;
use crate::tables::times;
use crate::units::{NONE, Task};
use crate::world::{Ending, Event, World};
use kala_data::{Effect, Pact, Resource, TICKS_PER_SECOND, TILE, Travel, UnitClass};

const NOBODY: u8 = u8::MAX;

impl World {
    pub(crate) fn capture_cities(&mut self) {
        for row in 0..self.buildings.len() {
            if !self.buildings.alive[row] || !self.is_city(row) {
                continue;
            }
            let captor = if self.buildings.hp[row] > 0 { None } else { self.captor_of(row) };
            let Some(captor) = captor else {
                (self.buildings.captor[row], self.buildings.capture[row]) = (NOBODY, 0);
                continue;
            };
            match captor {
                Hold::Contested => {}
                Hold::By(player) => {
                    let before = self.buildings.captor[row];
                    if before != player {
                        // Sekutunya meneruskan pengepungan yang sudah berjalan.
                        let carries_on = before != NOBODY && self.pact(before, player) == Pact::Alliance;
                        self.buildings.captor[row] = player;
                        self.buildings.capture[row] = if carries_on { self.buildings.capture[row] } else { 0 };
                    }
                    self.buildings.capture[row] += 1;
                    let needed = self.capture_ticks(row);
                    if i32::from(self.buildings.capture[row]) >= needed {
                        self.capture(row, player);
                    }
                }
            }
        }
    }

    /// Tick yang dibutuhkan untuk merebut kota ini.
    pub(crate) fn capture_ticks(&self, row: usize) -> i32 {
        let longer = self.player_total(self.buildings.owner[row], |effect| match effect {
            Effect::CaptureTime { percent } => *percent,
            _ => 0,
        });
        times(self.tables.data.rules.capture_seconds * TICKS_PER_SECOND as i32, (100 + longer).max(10))
    }

    /// Siapa yang menguasai sekitar kota ini. Hanya infanteri yang bisa merebut, dan pemilik kota atau
    /// sekutunya yang masih punya pasukan darat di sana menahannya. Kapal, pesawat, dan penumpangnya tidak
    /// menahan kota. Para sekutu merebut bersama, dan kotanya untuk yang lebih dulu mengepung.
    fn captor_of(&self, row: usize) -> Option<Hold> {
        let shape = self.buildings.shape_of(row);
        let owner = self.buildings.owner[row];
        let radius = shape.half + self.tables.data.rules.capture_radius * TILE;
        let (mut besiegers, mut held) = (0_u16, false);
        self.grid.around(
            (shape.x, shape.y),
            radius,
            |unit| {
                let away = (self.units.x[unit] - shape.x, self.units.y[unit] - shape.y);
                if self.units.hp[unit] <= 0 || length(away.0, away.1) > radius {
                    return;
                }
                let kind = usize::from(self.units.kind[unit]);
                let who = self.units.owner[unit];
                if self.pact(who, owner) == Pact::Alliance {
                    let armed = self.players[usize::from(who)].fighters[kind].attack[0] > 0;
                    held |= armed && self.tables.kinds[kind].travel == Travel::Land;
                } else if (self.tables.kinds[kind].class == UnitClass::Inf || self.is_wild_ai(unit))
                    && self.is_foe(who, owner)
                {
                    besiegers |= 1 << who;
                }
            },
            |_| false,
        );
        if besiegers == 0 {
            return None;
        }
        let first = self.buildings.captor[row];
        let there = first != NOBODY && besiegers >> first & 1 == 1;
        let captor = if there { first } else { besiegers.trailing_zeros() as u8 };
        let rival = |who: u8| besiegers >> who & 1 == 1 && self.pact(captor, who) != Pact::Alliance;
        Some(if held || (0..u16::BITS as u8).any(rival) { Hold::Contested } else { Hold::By(captor) })
    }

    fn capture(&mut self, row: usize, captor: u8) {
        if captor == self.rogue() {
            return self.raze(row);
        }
        let rules = &self.tables.data.rules;
        let calmer = self.player_total(captor, |effect| match effect {
            Effect::Unrest { percent } => *percent,
            _ => 0,
        });
        let unrest = times(rules.unrest_seconds, (100 + calmer).max(0)).cast_unsigned() * TICKS_PER_SECOND;
        let percent = rules.capture_hp_percent;
        let loser = self.buildings.owner[row];
        let bonus = self.raid_bonus(captor);
        self.keep_echo(row);
        self.plunder(loser, captor, &Resource::ALL, bonus);
        self.annex(row, captor);
        self.buildings.hp[row] = self.building_max_hp(row) * percent / 100;
        self.buildings.unrest[row] = self.tick + unrest;
        (self.buildings.captor[row], self.buildings.capture[row]) = (NOBODY, 0);
        self.events.push(Event::Captured { by: captor, from: loser });
        self.players[usize::from(loser)].bereft = self.tick;
        self.refresh_gains(loser.into());
        self.refresh_gains(captor.into());
        self.happen(captor, Moment::CityTaken, Some(row));
        if loser != self.neutral() && self.cities(loser).next().is_none() && self.roving_cities(loser) == 0 {
            self.defeat(loser);
        }
    }

    /// Satu kota dan semua bangunan pemiliknya di wilayah kota itu berganti pemilik.
    pub(crate) fn annex(&mut self, city: usize, owner: u8) {
        let before = self.buildings.owner[city];
        let inside = |other: &usize| {
            self.buildings.owner[*other] == before
                && !self.buildings.kind[*other].is_wild()
                && !self.is_sacred(*other)
                && self.city_of(*other) == Some(city)
        };
        let taken: Vec<usize> = self.buildings.rows().filter(inside).collect();
        for other in taken {
            self.hand_over(other, owner);
        }
        self.hand_over(city, owner);
        self.redraw_borders();
    }

    /// Memindahkan satu bangunan ke pemilik baru. Persentase HP-nya tetap, antreannya hilang.
    fn hand_over(&mut self, row: usize, owner: u8) {
        if self.buildings.owner[row] == owner {
            return;
        }
        let before = i64::from(self.building_max_hp(row));
        self.buildings.owner[row] = owner;
        (self.buildings.fits[row], self.buildings.shift[row]) = (0, 0);
        self.appraise(row);
        let after = i64::from(self.building_max_hp(row));
        self.buildings.hp[row] = (i64::from(self.buildings.hp[row]) * after / before) as i32;
        self.buildings.seen[row] |= 1 << owner;
        self.building_queues[row].clear();
        self.buildings.progress[row] = 0;
        (self.buildings.rally_x[row], self.buildings.rally_y[row]) = (-1, -1);
        let id = self.buildings.id(row).0;
        for unit in 0..self.units.len() {
            let trading = self.units.task[unit] == Task::Trade;
            if self.units.alive[unit] && !trading && (self.units.target[unit] == id || self.units.site[unit] == id) {
                self.units.target[unit] = NONE;
                self.next_step(unit);
            }
        }
    }

    /// Pemain kalah: semua miliknya hilang dari peta, kecuali situs suci yang sudah berdiri (`BGS-13`).
    pub(crate) fn defeat(&mut self, player: u8) {
        if !self.contest || self.players[usize::from(player)].defeated {
            return;
        }
        self.players[usize::from(player)].defeated = true;
        for row in 0..self.units.len() {
            if self.units.alive[row] && self.units.owner[row] == player {
                self.remove_unit(row, false);
            }
        }
        for row in 0..self.buildings.len() {
            let stays = self.buildings.done[row] && self.is_sacred(row);
            if self.buildings.alive[row] && self.buildings.owner[row] == player && !stays {
                self.remove_building(row);
            }
        }
        self.events.push(Event::Defeated { player });
    }

    /// Skor pemain sekarang: kota, zaman, dan nilai semua yang masih berdiri (`PETA-9`).
    #[must_use]
    pub fn score(&self, player: u8) -> i32 {
        let state = &self.players[usize::from(player)];
        if state.defeated {
            return 0;
        }
        let rules = &self.tables.data.rules.score;
        let own = |row: &usize| self.units.owner[*row] == player && !self.units.militia[*row];
        let army = self.units.rows().filter(own).map(|row| {
            let kind = &self.tables.kinds[usize::from(self.units.kind[row])];
            i64::from(kind.value) * i64::from(self.tables.data.age(kind.age).unit_cost) / 1000
        });
        let standing = |row: &usize| self.buildings.owner[*row] == player && self.buildings.done[*row];
        let town = self.buildings.rows().filter(standing);
        let town = town.map(|row| i64::from(self.def_of(row).cost.total()));
        let value = army.chain(town).sum::<i64>() / i64::from(rules.value_per_point);
        rules.per_city * self.cities(player).count() as i32 + rules.per_age * i32::from(state.age) + value as i32
    }

    /// Tick saat skor tertinggi menang.
    #[must_use]
    pub const fn deadline(&self) -> u32 {
        self.tables.data.rules.score.minutes.cast_unsigned() * 60 * TICKS_PER_SECOND
    }

    /// Pertandingan selesai. Tanpa pemain berarti tidak ada yang menang.
    pub(crate) fn finish(&mut self, player: Option<u8>, ending: Ending) {
        (self.winner, self.ending) = (player, Some(ending));
        self.events.push(Event::Over { player });
    }

    /// Langkah 10 §12.4: yang terakhir bertahan menang (`PETA-5`), atau yang skornya tertinggi saat
    /// waktu habis (`PETA-9`). Seri dimenangkan nomor pemain terkecil (`TEK-4`).
    pub(crate) fn check_victory(&mut self) {
        // Pelajaran selesai dengan caranya sendiri (§8.2).
        if !self.contest || self.is_over() || self.lesson.is_some() {
            return;
        }
        if self.is_doomed() {
            self.finish(None, Ending::Crisis);
            return;
        }
        let standing = |player: &u8| !self.players[usize::from(*player)].defeated;
        let mut left = (0..self.player_count()).filter(standing);
        let first = left.next();
        // Sekutu menang bersama kalau tinggal mereka yang bertahan (`EKO-13`).
        let united = (0..self.player_count()).filter(standing).all(|a| {
            let others = (0..self.player_count()).filter(standing).filter(|b| *b != a);
            others.into_iter().all(|b| self.pact(a, b) == Pact::Alliance)
        });
        if let Some(first) = first.filter(|_| united) {
            self.finish(Some(first), Ending::Conquest);
        } else if self.tick >= self.deadline() {
            // Skor satu tim dijumlahkan (§8.2).
            let score = |player: u8| {
                (0..self.player_count())
                    .filter(|other| self.is_teammate(player, *other))
                    .map(|ally| self.score(ally))
                    .sum::<i32>()
            };
            let best = (0..self.player_count()).max_by_key(|player| (score(*player), std::cmp::Reverse(*player)));
            if let Some(best) = best {
                self.finish(Some(best), Ending::Score);
            }
        }
    }
}

enum Hold {
    By(u8),
    /// Pemiliknya atau penyerang lain masih melawan. Hitungannya berhenti, tidak mengulang.
    Contested,
}
