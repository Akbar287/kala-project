//! Perencana dagang dan perundingan: karavan (`EKO-10`), barang langka (`EKO-11`), perjanjian
//! (`EKO-13`), dan tentara bayaran (`EKO-21`).

use crate::{Bot, gap};
use kala_data::{Command, Pact, TICKS_PER_SECOND, UnitClass, UnitDef};
use kala_sim::{Duty, View};

const MINUTE: u32 = 60 * TICKS_PER_SECOND;

impl Bot {
    /// Karavan, kapal dagang, dan pedagang, selama masih ada rute atau barang langka untuk mereka.
    pub(crate) fn train_trader(&self, view: &View<'_>) -> Option<Command> {
        let (population, room) = view.me().population();
        // Laga yang sedang gawat lebih butuh tentara.
        if population >= room || self.threat.is_some() {
            return None;
        }
        let plan = &self.level.trade;
        let have = |fits: fn(&kala_sim::OwnUnit) -> bool| self.survey.units.iter().filter(|unit| fits(unit)).count();
        let carriers = have(|unit| unit.trades) < Self::by_age(&plan.carriers, view).cast_unsigned() as usize;
        let wanted = Self::by_age(&plan.merchants, view) + self.glory_hunters(view);
        let merchants = have(|unit| unit.collects) < wanted.cast_unsigned() as usize;
        let merchants = merchants && view.home().is_some_and(|home| view.free_goods(home) > 0);
        if !carriers && !merchants {
            return None;
        }
        self.survey.buildings.iter().filter(|site| site.works() && site.queue == 0).find_map(|site| {
            let kinds = view.trainable_at(site.id);
            let find = |wanted: bool, fits: fn(&UnitDef) -> bool| {
                kinds.iter().copied().rfind(|kind| wanted && fits(&view.data().units[usize::from(*kind)]))
            };
            let carrier = find(carriers, |def| def.trades > 0);
            let carrier = carrier.filter(|kind| view.route_offer(*kind).is_some_and(|rate| rate >= plan.least_route));
            let choice = [find(merchants, |def| def.collects > 0), carrier].into_iter().flatten();
            let mut affordable = choice.filter(|kind| self.can_spend(view, &view.unit_cost(*kind)));
            affordable.next().map(|unit| Command::Train { building: site.id, unit })
        })
    }

    /// Karavan yang tujuannya hilang dan pedagang yang terusir diberi tujuan baru.
    pub(crate) fn send_traders(&self, view: &View<'_>) -> Option<Command> {
        let idle = self.survey.units.iter().filter(|unit| (unit.trades || unit.collects) && unit.duty == Duty::Idle);
        idle.map(|unit| unit.id)
            .find_map(|unit| view.errand(unit).map(|to| Command::Route { units: vec![unit], to, queued: false }))
    }

    /// Menyewa tentara kalau Kekayaannya berlebih dan ada kubu yang bisa dicapai dari kota sendiri.
    pub(crate) fn hire(&self, view: &View<'_>) -> Option<Command> {
        let wanted = self.level.trade.hire_above;
        let spare = view.me().stock()[kala_data::Resource::Wealth as usize];
        let (population, room) = view.me().population();
        let open = population < room && !self.is_large_enough(view);
        let home = view.home().filter(|_| spare >= wanted && wanted > 0 && open)?;
        let camps = view.camps(home).into_iter();
        let (camp, _) = camps.min_by_key(|(id, at)| (gap(*at, home), *id))?;
        let classes: Vec<UnitClass> =
            UnitClass::LAND.into_iter().filter(|class| view.hire_cost(*class).is_some()).collect();
        let class = self.next_class(view.data(), view.me().age(), &classes)?;
        let cost = view.hire_cost(class)?;
        self.can_spend(view, &cost).then_some(Command::Hire { camp, class })
    }

    /// Berunding (`EKO-13`). Bot hanya berdamai selama masih punya lawan lain, paling banyak dengan satu
    /// pemain, dan tidak pernah menawarkan aliansi sendiri.
    pub(crate) fn negotiate(&mut self, view: &View<'_>) -> Option<Command> {
        let rivals: Vec<(u8, Pact)> = view.rivals().collect();
        let friends = || rivals.iter().filter(|(other, pact)| *pact > Pact::War && !view.is_ending(*other));
        let foes = || rivals.iter().filter(|(_, pact)| *pact == Pact::War).map(|(other, _)| *other);
        // Tidak ada lagi yang bisa dilawan: teman yang paling lemah menjadi lawan. Sekutu tetap sekutu,
        // karena mereka sudah menang bersama.
        if foes().next().is_none() && !rivals.iter().any(|(other, _)| view.is_ending(*other)) {
            let weakest = friends().filter(|(_, pact)| *pact < Pact::Alliance);
            let (with, _) = weakest.min_by_key(|(other, _)| (view.score(*other), *other))?;
            return Some(Command::Pact { with: *with, pact: Pact::War });
        }
        // Damai tidak berlaku lagi bagi yang hampir menang sendirian (§8.3).
        let ahead = self.prey.map(|prey| prey.player);
        if let Some((with, _)) = friends().find(|(friend, _)| Some(*friend) == ahead) {
            return Some(Command::Pact { with: *with, pact: Pact::War });
        }
        let mine = view.score(view.player());
        for (other, pact) in &rivals {
            let Some(offer) = view.offer_from(*other) else { continue };
            let enemy_left = foes().any(|foe| foe != *other);
            let alone = friends().all(|(friend, _)| friend == other);
            // Aliansi hanya melawan yang lebih kuat, supaya bot tidak menumpang menang.
            let stronger = foes().any(|foe| foe != *other && view.score(foe) > mine);
            let agrees = enemy_left && alone && (offer < Pact::Alliance || stronger);
            let answer = if agrees && view.may_agree(*other, offer) { offer } else { *pact };
            return Some(Command::Pact { with: *other, pact: answer });
        }
        let now = view.tick();
        let pause = self.level.trade.parley_minutes.cast_unsigned() * MINUTE;
        // Damai yang tidak pernah berakhir membuat laga banyak pemain berhenti berperang.
        let truce = friends().find(|(_, pact)| *pact < Pact::Alliance).map(|(other, _)| *other);
        self.truce = truce.map(|_| self.truce.unwrap_or(now));
        if let Some((with, since)) = truce.zip(self.truce) {
            let length = self.level.trade.truce_minutes.cast_unsigned() * MINUTE;
            if length > 0 && now >= since + length {
                self.parley = now + pause;
                return Some(Command::Pact { with, pact: Pact::War });
            }
        }
        let late = view.me().age() > self.level.trade.parley_age;
        if pause == 0 || late || now < self.parley || friends().next().is_some() || foes().count() < 2 {
            return None;
        }
        self.parley = now + pause;
        // Menawari yang paling kuat: itulah lawan yang paling merugikan kalau ikut menyerang.
        let with = foes().filter(|foe| view.may_agree(*foe, Pact::Trade)).max_by_key(|foe| (view.score(*foe), *foe))?;
        Some(Command::Pact { with, pact: Pact::Trade })
    }
}
