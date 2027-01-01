//! `NoStandingArmy`: Barak baru terbuka di zaman tertentu. Kota yang diserang memanggil milisi gratis.

use crate::World;
use kala_data::{BuildingKind, RuleId, TICKS_PER_SECOND, UnitClass};

impl World {
    /// Bangunan ini terkunci lebih lama untuk pemain itu, sampai zaman ini.
    pub(crate) fn locked_until(&self, player: u8, kind: BuildingKind) -> u8 {
        let rules = &self.tables.data.rules.special.people;
        let locked = rules.locks.contains(&kind) && self.follows(player, RuleId::NoStandingArmy);
        if locked { rules.age } else { 0 }
    }

    /// Milisi untuk kota yang sedang diserang ini.
    pub(crate) fn rouse(&mut self, player: u8, city: usize) {
        if self.tick < self.buildings.alarm[city] || !self.follows(player, RuleId::NoStandingArmy) {
            return;
        }
        let rules = &self.tables.data.rules.special.people;
        let (count, wait) = (rules.militia, rules.wait.cast_unsigned() * TICKS_PER_SECOND);
        let age = self.players[usize::from(player)].age;
        if let Some(kind) = self.tables.data.unit_in_line(UnitClass::Inf, age) {
            self.buildings.alarm[city] = self.tick + wait;
            (0..count).for_each(|_| self.call_militia(player, Some(city), kind));
        }
    }
}
