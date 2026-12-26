//! Kota yang berpindah (`MovableCity`, §7.7), untuk dua alasan. Kota yang tidak bisa dipertahankan dibawa
//! pergi sebelum direbut, dan kota yang hutan dan tambangnya habis dipasang di tempat yang masih kaya.
//!
//! Bot tidak mengenal bangsanya: ia hanya bertanya kota mana yang bisa dibongkar (`BOT-4`).

use crate::military::REPEAT_TICKS;
use crate::site::{CITY_REACH, Search};
use crate::{Bot, gap, within};
use kala_data::{BuildingKind, Command, EntityId, TICKS_PER_SECOND, TILE};
use kala_sim::{Duty, View};
use serde::{Deserialize, Serialize};

/// Isi semua deposit di sekitar kota. Di bawah yang pertama kotanya pantas pindah, dan tempat barunya
/// minimal sekaya yang kedua.
const SPENT: i32 = 1500;
const RICH: i32 = 5000;
/// Penyerang sejauh ini dari kota ikut dihitung, petak. Kotanya dibawa pergi kalau mereka minimal sebanyak
/// ini dalam populasi, dan sekian kali pasukan yang menjaganya.
const SIEGE: i32 = 14;
const RAID: i32 = 12;
const ODDS: i32 = 2;
/// Kota dengan HP di atas sekian persen dipertahankan dulu.
const WORN: i32 = 75;
/// Jeda antara dua perpindahan.
const REST_TICKS: u32 = 240 * TICKS_PER_SECOND;
/// Tempat yang sudah dituju sebanyak ini tanpa berhasil dipasang diganti.
const TRIES: u32 = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Nomad {
    search: Option<Search>,
    /// Kota yang akan dibongkar kalau pencarian tempatnya berhasil.
    city: Option<EntityId>,
    /// Petak sudut tempat barunya, dan berapa kali sudah dituju.
    goal: Option<(i32, i32)>,
    tries: u32,
    not_before: u32,
}

impl Nomad {
    pub fn advance(&mut self, view: &View<'_>) {
        if let Some(search) = &mut self.search {
            search.advance(view);
        }
    }

    /// Hasil pencarian yang sudah selesai, sekali saja.
    fn outcome(&mut self) -> Option<Option<(i32, i32)>> {
        self.search.take_if(|search| search.finished).map(|search| search.found())
    }
}

impl Bot {
    /// Membongkar kota yang pasti jatuh, supaya lawan tidak merebutnya. Tempat barunya dicari di dekat kota
    /// lain, selama kotanya dibongkar. Kota terakhir dipertahankan sampai habis.
    pub(crate) fn evacuate(&mut self, view: &View<'_>) -> Option<Command> {
        self.threat.as_ref()?;
        let doomed = |(id, at): &(EntityId, (i32, i32))| {
            // Selama masih kuat, tembakan kotanya sendiri membantu bertahan.
            if self.survey.buildings.iter().any(|site| site.id == *id && site.health > WORN) {
                return false;
            }
            let raiders = self.survey.enemies.iter().filter(|enemy| enemy.armed && within(enemy.at, *at, SIEGE));
            let raiders: i32 = raiders.map(|enemy| enemy.population).sum();
            let guards = self.soldiers().filter(|unit| within(unit.at, *at, SIEGE));
            let guards: i32 = guards.map(|unit| unit.population).sum();
            raiders >= RAID && raiders > guards * ODDS
        };
        let (city, at) = view.movable_cities().into_iter().find(doomed)?;
        let others = view.cities().into_iter().map(|(other, _)| other).filter(|other| *other != at);
        let refuge = others.filter(|other| view.is_linked(*other, at)).min_by_key(|other| (gap(*other, at), *other))?;
        self.nomad =
            Nomad { search: Some(Search::camp(refuge)), not_before: view.tick() + REST_TICKS, ..Nomad::default() };
        Some(Command::Pack { building: city })
    }

    /// Memindahkan kota: mencari tempat, membongkar, lalu memasang.
    pub(crate) fn wander(&mut self, view: &View<'_>) -> Option<Command> {
        let cart = self.survey.units.iter().find(|unit| unit.freight.is_some());
        if let Some((id, at, idle)) = cart.map(|cart| (cart.id, cart.at, cart.duty == Duty::Idle)) {
            return if idle { self.pitch(view, id, at) } else { None };
        }
        if self.threat.is_some() || view.tick() < self.nomad.not_before {
            return None;
        }
        let Some(city) = self.nomad.city else {
            self.choose_city(view);
            return None;
        };
        if !self.survey.buildings.iter().any(|site| site.id == city) {
            self.nomad = Nomad::default();
            return None;
        }
        // Kota yang masih melatih ditunggu sampai antreannya kosong.
        view.movable_cities().iter().find(|(id, _)| *id == city)?;
        let corner = self.nomad.outcome()?;
        self.nomad.city = None;
        self.nomad.not_before = view.tick() + REST_TICKS;
        let half = i32::from(view.data().building(BuildingKind::TownCenter)?.size) / 2;
        let rich = |(x, y): &(i32, i32)| view.riches((x + half, y + half), CITY_REACH) >= RICH;
        let corner = corner.filter(rich)?;
        (self.nomad.goal, self.nomad.tries) = (Some(corner), 0);
        Some(Command::Pack { building: city })
    }

    /// Kota paling miskin yang bisa dibongkar. Satu kota lain harus tetap berdiri.
    fn choose_city(&mut self, view: &View<'_>) {
        let standing = self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::TownCenter);
        if standing.filter(|site| site.works()).count() < 2 {
            return;
        }
        let worth = |at: (i32, i32)| view.riches((at.0 / TILE, at.1 / TILE), CITY_REACH);
        let cities = view.movable_cities().into_iter().map(|(id, at)| (worth(at), id, at));
        if let Some((_, id, at)) = cities.filter(|(worth, ..)| *worth < SPENT).min() {
            self.nomad.city = Some(id);
            self.nomad.search = Some(Search::camp(at));
        } else {
            self.nomad.not_before = view.tick() + REPEAT_TICKS;
        }
    }

    /// Gerobak yang berhenti disuruh ke tempat barunya. Kalau tempat itu tidak bisa lagi, dicarikan yang
    /// lain di dekatnya.
    fn pitch(&mut self, view: &View<'_>, unit: EntityId, at: (i32, i32)) -> Option<Command> {
        let usable = |corner: &(i32, i32)| view.can_pitch(BuildingKind::TownCenter, *corner);
        if let Some(corner) = self.nomad.goal.filter(|_| self.nomad.tries < TRIES).filter(usable) {
            self.nomad.tries += 1;
            return Some(Command::Unpack { unit, x: corner.0 as u16, y: corner.1 as u16 });
        }
        (self.nomad.city, self.nomad.goal) = (None, None);
        if self.nomad.search.is_none() {
            self.nomad.search = Some(Search::camp(at));
        }
        (self.nomad.goal, self.nomad.tries) = (self.nomad.outcome()?, 0);
        None
    }
}
