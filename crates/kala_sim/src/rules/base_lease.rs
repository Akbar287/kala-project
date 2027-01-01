//! `BaseLease`: sekutu boleh menempatkan pasukannya di Dermaga bangsa ini.

use crate::World;
use kala_data::{BuildingKind, EntityId, Hold, Pact, RuleId, sort_by_key};

impl World {
    fn is_leased(&self, row: usize) -> bool {
        self.buildings.kind[row] == BuildingKind::Dock && self.follows(self.buildings.owner[row], RuleId::BaseLease)
    }

    /// Daya muat yang diberikan aturan khusus pemiliknya, di bangunan yang biasanya tidak punya tempat.
    pub(crate) fn lent_hold(&self, row: usize) -> Option<&Hold> {
        let special = &self.tables.data.rules.special;
        if self.is_leased(row) { Some(&special.lease) } else { self.has_tunnel(row).then_some(&special.tunnels.hold) }
    }

    /// Pasukan pemain ini boleh masuk ke sini: milik sendiri, atau dermaga sewaan sekutunya.
    pub(crate) fn admits(&self, player: u8, into: EntityId) -> bool {
        self.owner_of(into.0).is_some_and(|owner| {
            let leased = || self.buildings.row(into).is_some_and(|row| self.is_leased(row));
            owner == player || (self.pact(owner, player) == Pact::Alliance && leased())
        })
    }

    /// Sewa berakhir bersama aliansinya: tamu yang tidak diterima lagi harus keluar.
    pub(crate) fn end_leases(&mut self) {
        let unwelcome = self.units.rows().filter(|row| {
            let host = EntityId(self.units.inside[*row]);
            host.is_building() && !self.admits(self.units.owner[*row], host)
        });
        let mut hosts: Vec<(u32, u8)> = unwelcome.map(|row| (self.units.inside[row], self.units.owner[row])).collect();
        sort_by_key(&mut hosts, |host| *host);
        hosts.dedup();
        hosts.into_iter().for_each(|(host, guest)| self.vacate(EntityId(host), Some(guest)));
    }
}
