//! `LocalBonus`: tiap kota memilih satu tambahan hasil untuk selamanya.

use crate::World;
use kala_data::{Resource, RuleId};

impl World {
    /// Kota ini masih bisa memilih.
    pub(crate) fn may_pick_local(&self, city: usize) -> bool {
        self.is_city(city)
            && self.buildings.local[city] == 0
            && self.follows(self.buildings.owner[city], RuleId::LocalBonus)
    }

    pub(crate) fn pick_local(&mut self, city: usize, choice: u8) {
        if self.may_pick_local(city) && usize::from(choice) < self.tables.data.rules.special.local.choices.len() {
            self.buildings.local[city] = choice + 1;
        }
    }

    /// Pilihan kota ini: kunci teks dan sumber dayanya. Kota yang direbut bangsa lain kehilangan bonusnya.
    pub(crate) fn local_of(&self, city: usize) -> Option<&(String, Vec<Resource>)> {
        let choice = usize::from(self.buildings.local[city].checked_sub(1)?);
        let choices = &self.tables.data.rules.special.local.choices;
        choices.get(choice).filter(|_| self.follows(self.buildings.owner[city], RuleId::LocalBonus))
    }

    /// Tambahan hasil satu bangunan dari pilihan kotanya, persen.
    pub(crate) fn local_harvest(&self, building: usize, resource: Resource) -> i32 {
        if !self.follows(self.buildings.owner[building], RuleId::LocalBonus) {
            return 0;
        }
        let pick = self.city_of(building).and_then(|city| self.local_of(city));
        pick.filter(|(_, goods)| goods.contains(&resource)).map_or(0, |_| self.tables.data.rules.special.local.percent)
    }
}
