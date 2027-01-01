//! `TradePost`: pos dagang di tanah tak bertuan. Hasilnya tetap, dan berhenti selama tanahnya masuk
//! wilayah pemain lain.

use crate::World;
use kala_data::{BuildingKind, Effect, RuleId, When};

impl World {
    /// Kekayaan per menit dari pos dagang ini, atau `None` untuk bangunan lain.
    pub(crate) fn post_income(&self, row: usize) -> Option<i32> {
        let corner = (self.buildings.x[row], self.buildings.y[row]);
        let free = || self.is_unclaimed(self.buildings.owner[row], corner, self.buildings.size[row]);
        (self.buildings.kind[row] == BuildingKind::TradePost)
            .then(|| if free() { self.tables.data.rules.special.posts.wealth } else { 0 })
    }

    /// Syarat tempat tiap kekuatan yang memberi bangsa pemain ini aturan itu. Kosong kalau tidak memakainya.
    fn terms_of(&self, player: u8, rule: RuleId) -> impl Iterator<Item = &When> {
        let nation = self.players.get(usize::from(player)).and_then(|state| state.nation);
        let own = self.tables.powers_of(nation).iter().filter(move |power| power.boon.effect == Effect::Rule(rule));
        own.map(|power| &power.boon.when)
    }

    /// Bangsa pemain ini memakai aturan itu, di mana pun tempatnya.
    pub(crate) fn has_rule(&self, player: u8, rule: RuleId) -> bool {
        self.terms_of(player, rule).next().is_some()
    }

    /// Tempat ini memenuhi syarat aturan itu, misalnya hanya di dekat pantai.
    pub(crate) fn suits_rule(&self, player: u8, rule: RuleId, corner: (i32, i32), size: u8) -> bool {
        self.terms_of(player, rule)
            .any(|when| when.parts().all(|part| self.site_meets(player, corner, size, None, part)))
    }
}
