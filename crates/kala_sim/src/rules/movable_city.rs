//! `MovableCity`: kota yang dibongkar menjadi gerobak, berjalan, lalu dipasang di tempat lain. Selama
//! berjalan ia tidak punya wilayah dan bisa dihancurkan. Bangunan yang ditinggalkan tetap bekerja.

use crate::avoid::length;
use crate::units::{NONE, Step, Task};
use crate::world::{Event, World};
use kala_data::{BuildingKind, Effect, EntityId, RuleId, SiteRefusal, TICKS_PER_SECOND, TILE, Travel, When};

/// Unit yang tidak mengangkut bangunan.
pub(crate) const NO_FREIGHT: u8 = u8::MAX;

/// Gerobak yang berhenti sejauh ini dari tapaknya masih bisa memasang, petak.
const ELBOW_ROOM: i32 = 4;

impl World {
    /// Bangunan yang bisa dipindahkan pemain ini: yang umum untuk aturannya, dan yang disebut bonusnya
    /// sendiri.
    pub(crate) fn movable_kinds(&self, player: u8) -> impl Iterator<Item = BuildingKind> {
        let common = &self.tables.data.rules.nomads.kinds;
        let rules = self.tables.powers_of(self.players[usize::from(player)].nation).iter();
        let rules = rules.filter(|power| matches!(power.boon.effect, Effect::Rule(RuleId::MovableCity)));
        let own = rules.flat_map(move |power| if let When::Near(kinds, _) = &power.boon.when { kinds } else { common });
        // Pusat data ikut pindah selama programnya menyala (`ZAI-2`).
        own.copied().chain(self.has_convoy(player).then_some(BuildingKind::DataCenter))
    }

    /// Bangunan ini bisa dibongkar oleh pemiliknya: jenisnya cocok, dan ia sendiri yang mendirikannya.
    pub(crate) fn is_movable(&self, row: usize) -> bool {
        let owner = self.buildings.owner[row];
        self.buildings.founder[row] == owner && self.movable_kinds(owner).any(|kind| kind == self.buildings.kind[row])
    }

    /// Mengapa bangunan ini belum bisa dibongkar sekarang.
    pub(crate) fn pack_refusal(&self, row: usize) -> Option<&'static str> {
        if !self.building_queues[row].is_empty() {
            Some("reason-pack-queue")
        } else if self.buildings.hp[row] <= 0 || self.buildings.unrest[row] > self.tick {
            Some("reason-pack-unrest")
        } else {
            None
        }
    }

    /// Mulai membongkar, atau membatalkannya kalau sudah mulai.
    pub(crate) fn order_pack(&mut self, player: u8, building: EntityId) {
        let Some(row) = self.own_building(player, building).filter(|row| self.buildings.done[*row]) else { return };
        if self.buildings.shift[row] > 0 {
            self.buildings.shift[row] = 0;
        } else if self.is_movable(row) && self.pack_refusal(row).is_none() {
            let seconds = self.tables.data.rules.nomads.pack_seconds.cast_unsigned();
            self.buildings.shift[row] = self.tick + seconds * TICKS_PER_SECOND;
        }
    }

    /// Bangunan yang diangkut unit ini.
    pub(crate) fn freight_of(&self, row: usize) -> Option<BuildingKind> {
        BuildingKind::ALL.get(usize::from(self.units.freight[row])).copied()
    }

    /// Rombongan kota pemain ini: gerobak yang membawa Balai Kota, atau kota yang sedang dipasang lagi.
    pub(crate) fn roving_cities(&self, player: u8) -> usize {
        if !self.is_national() {
            return 0;
        }
        let town = BuildingKind::TownCenter;
        let carts = self.units.rows().filter(|row| self.units.owner[*row] == player);
        let pitched = self.buildings.rows().filter(|row| {
            self.buildings.owner[*row] == player
                && self.buildings.kind[*row] == town
                && !self.buildings.done[*row]
                && self.buildings.shift[*row] > 0
        });
        carts.filter(|row| self.freight_of(*row) == Some(town)).count() + pitched.count()
    }

    /// Mengapa gerobak ini tidak boleh memasang bangunannya di sini, atau `None` kalau boleh.
    pub(crate) fn camp_refusal(&self, row: usize, corner: (i32, i32)) -> Option<SiteRefusal> {
        let kind = self.freight_of(row)?;
        self.site_problem(self.units.owner[row], kind, corner, Some(self.tables.data.rules.nomads.apart))
    }

    /// Seperti `site_refusal`, dengan mempertimbangkan gerobak yang sedang dipilih.
    #[must_use]
    pub fn ghost_refusal(
        &self,
        player: u8,
        selected: &[EntityId],
        kind: BuildingKind,
        x: i32,
        y: i32,
    ) -> Option<SiteRefusal> {
        match self.cart_among(player, selected, kind) {
            Some(cart) => self.units.row(cart).and_then(|row| self.camp_refusal(row, (x, y))),
            None => self.site_refusal(player, kind, x, y),
        }
    }

    /// Gerobak pertama di antara unit ini yang membawa bangunan jenis itu.
    pub(crate) fn cart_among(&self, player: u8, units: &[EntityId], kind: BuildingKind) -> Option<EntityId> {
        let fits = |row: usize| self.units.owner[row] == player && self.freight_of(row) == Some(kind);
        units.iter().copied().find(|id| self.units.row(*id).is_some_and(fits))
    }

    /// Mengirim gerobak ke tapaknya. Bangunannya dipasang begitu ia sampai.
    pub(crate) fn order_unpack(&mut self, player: u8, unit: EntityId, corner: (i32, i32)) {
        let own = self.units.row(unit).filter(|row| self.units.owner[*row] == player && self.units.is_out(*row));
        let Some((row, kind)) = own.and_then(|row| Some((row, self.freight_of(row)?))) else { return };
        if self.camp_refusal(row, corner).is_some() {
            return;
        }
        let half = i32::from(self.tables.building(kind).size) / 2;
        let Some(site) = self.map.cell(corner.0, corner.1) else { return };
        let Some(middle) = self.map.cell(corner.0 + half, corner.1 + half) else { return };
        let Some(goal) = self.map.lane(Travel::Land).nearest_in(self.region_of(row), middle) else { return };
        let slot = self.map.cell_center(goal);
        self.give(row, Step { task: Task::Settle, site, goal, slot, near: 2 * TILE }, false);
    }

    /// Gerobak sampai di tapaknya: bangunannya mulai dipasang di sana.
    pub(crate) fn pitch_camp(&mut self, row: usize) {
        let (owner, corner) = (self.units.owner[row], self.map.cell_xy(self.units.site[row]));
        let Some(kind) = self.freight_of(row) else { return self.next_step(row) };
        let half = i32::from(self.tables.building(kind).size) * TILE / 2;
        let middle = (corner.0 * TILE + half, corner.1 * TILE + half);
        let away = length(self.units.x[row] - middle.0, self.units.y[row] - middle.1);
        if away > half + ELBOW_ROOM * TILE || self.camp_refusal(row, corner).is_some() {
            self.events.push(Event::Unsettled { player: owner, at: middle });
            return self.next_step(row);
        }
        let share = i64::from(self.units.hp[row]) * 1000 / i64::from(self.unit_max_hp(row).max(1));
        let (focus, founded) = (self.units.freight_focus[row], self.units.freight_founded[row]);
        let Some(id) = self.place_building(owner, kind, corner.0, corner.1, false) else { return self.next_step(row) };
        let site = self.buildings.row(id).expect("baru saja diletakkan");
        let seconds = self.tables.data.rules.nomads.pitch_seconds.cast_unsigned();
        self.buildings.shift[site] = self.tick + seconds * TICKS_PER_SECOND;
        self.buildings.hp[site] = ((i64::from(self.building_max_hp(site)) * share / 1000) as i32).max(1);
        (self.buildings.focus[site], self.buildings.founded[site]) = (focus, founded);
        self.units.freight[row] = NO_FREIGHT;
        self.remove_unit(row, false);
    }

    /// Bongkar dan pasang yang waktunya habis, dan pemain yang kehilangan rombongan terakhirnya.
    pub(crate) fn run_moves(&mut self) {
        if !self.is_national() {
            return;
        }
        for row in 0..self.buildings.len() {
            let until = self.buildings.shift[row];
            if !self.buildings.alive[row] || until == 0 {
                continue;
            }
            if self.buildings.done[row] {
                if self.buildings.hp[row] <= 0 {
                    self.buildings.shift[row] = 0;
                } else if until <= self.tick {
                    self.pack_up(row);
                }
                continue;
            }
            let rules = &self.tables.data.rules.nomads;
            let whole = i64::from(self.tables.building(self.buildings.kind[row]).build_seconds) * 1000;
            let total = i64::from(rules.pitch_seconds) * i64::from(TICKS_PER_SECOND);
            let left = i64::from(until.saturating_sub(self.tick));
            self.buildings.work[row] = (whole * (total - left).max(0) / total) as i32;
            if left == 0 {
                self.finish_building(row);
            }
        }
        for player in 0..self.player_count() {
            let lost = self.follows(player, RuleId::MovableCity)
                && self.cities(player).next().is_none()
                && self.roving_cities(player) == 0;
            if lost {
                self.defeat(player);
            }
        }
    }

    /// Bangunan ini berubah menjadi gerobak yang membawanya.
    pub(crate) fn pack_up(&mut self, row: usize) {
        let (owner, kind) = (self.buildings.owner[row], self.buildings.kind[row]);
        let (Some(cart), false) = (self.tables.cart, self.units.is_full()) else { return };
        let shape = self.buildings.shape_of(row);
        let share = i64::from(self.buildings.hp[row]) * 1000 / i64::from(self.building_max_hp(row).max(1));
        let (focus, founded) = (self.buildings.focus[row], self.buildings.founded[row]);
        for job in std::mem::take(&mut self.building_queues[row]) {
            self.players[usize::from(owner)].receive(&job.paid);
        }
        self.take_down(row);
        let unit = self.spawn(cart, owner, shape.x, shape.y).and_then(|id| self.units.row(id));
        let Some(unit) = unit else { return };
        self.units.freight[unit] = kind as u8;
        (self.units.freight_focus[unit], self.units.freight_founded[unit]) = (focus, founded);
        self.units.hp[unit] = ((i64::from(self.unit_max_hp(unit)) * share / 1000) as i32).max(1);
        self.units.target[unit] = NONE;
    }
}
