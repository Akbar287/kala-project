//! Perlombaan menang (§8.3) untuk bot: memulai proyek Superinteligensi Selaras kalau perkiraannya aman,
//! mengejar Kejayaan yang tinggal sedikit, dan menghentikan lawan yang sudah menghitung mundur.

use crate::Bot;
use kala_data::{Command, Pact};
use kala_sim::{EnemyBuilding, View};

/// Kepercayaan di akhir proyek paling sedikit sekian poin di atas batas gagalnya.
const SPARE_TRUST: i32 = 4;
/// Pedagang tambahan kalau barang langka yang tersisa cukup untuk menang.
const COLLECTORS: i32 = 4;

/// Lawan yang sedang menghitung mundur, dan tempat proyeknya.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Prey {
    pub player: u8,
    site: Option<(i32, i32)>,
}

impl Bot {
    /// Mencatat lawan yang paling dekat dengan kemenangan. Hitung mundurnya diketahui semua pemain.
    pub(crate) fn watch_races(&mut self, view: &View<'_>) {
        let rivals = view.racers().into_iter().filter(|racer| view.pact_with(racer.player) < Pact::Alliance);
        let first = rivals.min_by_key(|racer| (racer.seconds, racer.player));
        self.prey = first.map(|racer| Prey { player: racer.player, site: racer.site });
    }

    /// Makin kecil makin pantas diserang: tempat proyeknya, lalu milik pemain itu, lalu yang lain.
    pub(crate) fn urgency(&self, site: &EnemyBuilding) -> u8 {
        match self.prey {
            Some(prey) if prey.site == Some(site.center) => 0,
            Some(prey) if prey.player == site.owner => 1,
            _ => 2,
        }
    }

    /// Bisa memulai proyek sekarang dan hasilnya aman, jadi harganya ditabung (`ZAI-8`).
    pub(crate) fn plans_project(&self, view: &View<'_>) -> bool {
        let floor = view.data().ai.project.fails_below + SPARE_TRUST;
        let offer = view.project_offer().filter(|_| self.level.projects && self.threat.is_none());
        offer.is_some_and(|(_, forecast)| forecast.fails_after.is_none() && forecast.trust >= floor)
    }

    pub(crate) fn begin_project(&self, view: &View<'_>) -> Option<Command> {
        let (building, _) = view.project_offer().filter(|_| self.plans_project(view))?;
        Self::keeps_wood(view, &view.data().ai.project.cost).then_some(Command::Project { building })
    }

    /// Pedagang tambahan yang membuat Kejayaannya cukup, atau 0 kalau masih terlalu jauh (`PETA-7`).
    pub(crate) fn glory_hunters(&self, view: &View<'_>) -> i32 {
        let (mine, goal) = view.glory();
        let free = view.home().map_or(0, |home| view.free_goods(home)) as i32;
        let within_reach = mine < goal && mine + free * view.data().rules.glory.good >= goal;
        if within_reach { COLLECTORS } else { 0 }
    }
}
