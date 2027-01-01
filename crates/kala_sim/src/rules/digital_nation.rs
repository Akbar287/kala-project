//! `DigitalNation`: kota yang jatuh tetap memberi pengetahuan dan komputasi lewat jaringan untuk beberapa
//! menit, seolah semua tempat kerjanya masih terisi. Satu kota hanya sekali.

use super::state::Echo;
use crate::World;
use kala_data::{BuildingKind, Resource, RuleId, TICKS_PER_SECOND};

impl World {
    /// Dipanggil tepat sebelum kota ini berganti pemilik atau hancur.
    pub(crate) fn keep_echo(&mut self, city: usize) {
        let owner = self.buildings.owner[city];
        if self.buildings.echoed[city] || !self.follows(owner, RuleId::DigitalNation) {
            return;
        }
        self.buildings.echoed[city] = true;
        let boosters = self.boosters();
        let inside = |row: &usize| {
            self.buildings.owner[*row] == owner && self.buildings.done[*row] && self.city_of(*row) == Some(city)
        };
        let sites: Vec<usize> = self.buildings.rows().filter(inside).collect();
        let taught = sites.iter().filter_map(|row| self.yield_by(*row, self.def_of(*row).workers, &boosters));
        let knowledge = taught.filter(|(resource, _)| *resource == Resource::Knowledge).map(|(_, amount)| amount).sum();
        let centers = sites.iter().filter(|row| self.buildings.kind[**row] == BuildingKind::DataCenter);
        let age = self.players[usize::from(owner)].age;
        let compute = centers.count() as i32 * self.tables.data.ai.center_compute(age);
        if knowledge > 0 || compute > 0 {
            let seconds = self.tables.data.rules.special.echo.seconds.cast_unsigned();
            let until = self.tick + seconds * TICKS_PER_SECOND;
            self.players[usize::from(owner)].special.echoes.push(Echo { until, knowledge, compute });
        }
    }

    /// Hasil kota-kota yang sudah jatuh selama satu detik.
    pub(crate) fn run_echoes(&mut self, raw: &mut [[i64; Resource::COUNT]]) {
        let tick = self.tick;
        for (player, raw) in self.players.iter_mut().zip(raw) {
            player.special.echoes.retain(|echo| echo.until > tick);
            raw[Resource::Knowledge as usize] += player.special.echoes.iter().map(|echo| echo.knowledge).sum::<i64>();
        }
    }

    /// Komputasi dari kota-kota yang sudah jatuh.
    pub(crate) fn echoed_compute(&self, player: u8) -> i32 {
        self.players[usize::from(player)].special.echoes.iter().map(|echo| echo.compute).sum()
    }

    /// Sisa detik hasil kota yang jatuh paling akhir.
    pub(crate) fn echo_left(&self, player: u8) -> Option<i32> {
        let last = self.players[usize::from(player)].special.echoes.iter().map(|echo| echo.until).max()?;
        Some(last.saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND).cast_signed())
    }
}
