//! `ScorchedEarth`: bangunan ekonomi yang dihancurkan musuh melukai pasukan musuh di sekitarnya.

use crate::World;
use crate::tables::Against;
use crate::world::Event;
use kala_data::{Missile, RuleId, Source, TILE, UnitClass};

/// Api mengenai semua kelas dengan kekuatan yang sama.
const FIRE: Against = [100; UnitClass::COUNT];

impl World {
    /// Dipanggil tepat sebelum bangunan yang dihancurkan `attacker` ini hilang.
    pub(crate) fn scorch(&mut self, row: usize, attacker: u8) {
        let owner = self.buildings.owner[row];
        let works = self.buildings.done[row] && self.def_of(row).source != Source::None;
        if !works || !self.follows(owner, RuleId::ScorchedEarth) || !self.is_foe(owner, attacker) {
            return;
        }
        let rules = &self.tables.data.rules.special.ruins;
        let (shape, reach) = (self.buildings.shape_of(row), rules.tiles * TILE);
        let attack = self.tables.powered(rules.damage, self.players[usize::from(owner)].age);
        let burnt = self.units.rows_out().filter(|unit| {
            self.is_foe(owner, self.units.owner[*unit])
                && !self.travel_of(*unit).is_air()
                && shape.distance((self.units.x[*unit], self.units.y[*unit])) <= reach
        });
        let burnt: Vec<u32> = burnt.map(|unit| self.units.id(unit).0).collect();
        let at = (shape.x, shape.y);
        self.events.push(Event::Shot { from: at, to: at, missile: Missile::Bomb, high: [false; 2] });
        burnt.into_iter().for_each(|unit| self.wound(unit, attack, &FIRE, None, None));
    }
}
