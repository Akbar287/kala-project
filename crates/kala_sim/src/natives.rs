//! Unit khas yang bekerja (`BGS-6`): memperbaiki, mencari kerja sendiri, mendirikan bangunannya sendiri,
//! dan melumpuhkan bangunan lawan.

use crate::avoid::length;
use crate::heroes::Zone;
use crate::players::STOCK_UNIT;
use crate::units::{Step, Task};
use crate::world::{Event, World};
use kala_data::{BuildingKind, Effect, EntityId, Knack, Resource, TICKS_PER_SECOND, TILE, Travel};

/// Jarak dari tepi bangunan yang cukup untuk melumpuhkannya.
const REACH: i32 = 2 * TILE;

impl World {
    pub(crate) fn knack_of(&self, row: usize) -> Knack {
        self.tables.data.units[usize::from(self.units.kind[row])].knack
    }

    fn is_whole(&self, site: usize) -> bool {
        self.buildings.hp[site] >= self.building_max_hp(site)
    }

    // Bekerja.

    /// Unit ini bisa mengerjakan bangunan itu sekarang. Pekerja bisa mengerjakan apa saja.
    pub(crate) fn can_serve(&self, row: usize, site: usize) -> bool {
        if self.is_worker(row) || !self.is_national() {
            return self.is_worker(row);
        }
        let knack = self.knack_of(row);
        let own = knack.raises == Some(self.buildings.kind[site]);
        if !self.buildings.done[site] {
            own
        } else if !self.is_whole(site) {
            own || knack.repairs
        } else {
            self.stays(row) && self.def_of(site).workers > 0
        }
    }

    /// Unit ini boleh menetap di bangunan untuk memanen.
    pub(crate) fn stays(&self, row: usize) -> bool {
        self.is_worker(row) || self.knack_of(row).gathers
    }

    /// Bangunan yang hanya didirikan unit ini.
    pub(crate) fn raises(&self, row: usize) -> Option<BuildingKind> {
        self.knack_of(row).raises
    }

    /// Unit ini bisa mendirikan bangunan jenis itu.
    pub(crate) fn can_raise(&self, row: usize, kind: BuildingKind) -> bool {
        if self.is_worker(row) {
            self.is_offered(self.units.owner[row], kind)
        } else {
            self.knack_of(row).raises == Some(kind)
        }
    }

    /// Bangunan yang hanya didirikan unit khas pemain ini, misalnya kamp.
    pub(crate) fn is_raised(&self, player: u8, kind: BuildingKind) -> bool {
        let nation = self.players[usize::from(player)].nation;
        let mut own = self.tables.data.units.iter().filter(|unit| nation.is_some() && unit.nation == nation);
        own.any(|unit| unit.knack.raises == Some(kind))
    }

    /// Unit yang bekerja tanpa diperintah, sekali per detik. Bangunan yang rusak didahulukan, lalu tempat
    /// kerja terdekat yang masih kosong.
    pub(crate) fn run_errands(&mut self) {
        // Program Logistik membuat semua pekerja pemiliknya mencari kerja sendiri (`ZAI-2`).
        let assigned: Vec<bool> =
            (0..=self.player_count()).map(|p| p < self.player_count() && self.assigns_work(p)).collect();
        if !self.is_national() && !assigned.contains(&true) {
            return;
        }
        for row in 0..self.units.len() {
            if !self.units.alive[row] {
                continue;
            }
            let helper = self.is_worker(row) && assigned[usize::from(self.units.owner[row])];
            let eager = self.knack_of(row).eager;
            if !(eager || helper) || !self.units.is_out(row) || !self.unit_queues[row].is_empty() {
                continue;
            }
            let idle = self.units.task[row] == Task::Idle;
            // Logistik hanya mengatur yang menganggur. Unit yang memang rajin juga meninggalkan panennya.
            let gathering = eager && self.units.task[row] == Task::Work && self.is_gathering(row);
            if !idle && !gathering {
                continue;
            }
            if let Some(site) = self.next_errand(row, idle) {
                let (owner, site) = (self.units.owner[row], self.buildings.id(site));
                self.order_work(owner, &[row], site, false);
            }
        }
    }

    fn next_errand(&self, row: usize, idle: bool) -> Option<usize> {
        let (owner, here) = (self.units.owner[row], (self.units.x[row], self.units.y[row]));
        let reach = self.tables.data.rules.natives.errand_tiles * TILE;
        let sites = self.buildings.rows().filter(|site| {
            self.buildings.owner[*site] == owner && self.buildings.done[*site] && self.can_serve(row, *site)
        });
        let sites = sites.filter_map(|site| {
            let (distance, broken) = (self.buildings.shape_of(site).distance(here), !self.is_whole(site));
            let staff = self.staff(self.buildings.id(site).0);
            let open = if broken { idle || staff == 0 } else { idle && staff < usize::from(self.def_of(site).workers) };
            (open && distance <= reach).then_some((!broken, distance, site))
        });
        sites.min().map(|(_, _, site)| site)
    }

    // Melumpuhkan bangunan.

    /// Lama kerja dan masa tunggu penyusup ini: melumpuhkan bangunan, atau membaca isinya.
    pub(crate) fn sabotage_of(&self, row: usize) -> Option<(i32, i32)> {
        self.knack_of(row).intrusion()
    }

    /// Bangunan ini sedang dibaca pemain itu. Sisa detiknya.
    pub(crate) fn exposed_to(&self, player: u8, site: usize) -> Option<i32> {
        let left = self.buildings.read_until[site].saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND);
        (self.buildings.reader[site] == player && left > 0).then_some(left.cast_signed())
    }

    /// Detik sampai unit ini bisa menyusup lagi.
    pub(crate) fn sabotage_wait(&self, row: usize) -> i32 {
        self.units.ready[row].saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND).cast_signed()
    }

    /// Bangunan ini sedang lumpuh: tidak berproduksi, tidak menghasilkan, dan tidak menembak.
    pub(crate) fn is_halted(&self, site: usize) -> bool {
        self.buildings.halted[site] > self.tick
    }

    /// Sisa detik lumpuhnya.
    pub(crate) fn halted_for(&self, site: usize) -> Option<i32> {
        let left = self.buildings.halted[site].saturating_sub(self.tick).div_ceil(TICKS_PER_SECOND);
        (left > 0).then_some(left.cast_signed())
    }

    /// Bangunan ini bisa dilumpuhkan pemain itu.
    pub(crate) fn can_halt(&self, player: u8, target: EntityId) -> bool {
        self.buildings.row(target).is_some_and(|site| {
            self.is_foe(player, self.buildings.owner[site])
                && self.buildings.done[site]
                && self.buildings.hp[site] > 0
                && !self.is_untouchable(target)
                && self.has_seen(player, target)
        })
    }

    /// Penyusup ini cocok untuk bangunan itu. Yang bekerja dari jauh hanya bisa memasuki yang berjaringan.
    pub(crate) fn can_enter(&self, row: usize, target: EntityId) -> bool {
        let wired = self.buildings.row(target).is_some_and(|site| self.def_of(site).wired);
        self.sabotage_of(row).is_some() && (self.knack_of(row).remote == 0 || wired)
    }

    /// Titik tempat penyusup ini mulai bekerja: di tepi bangunan, atau di batas jangkauannya.
    fn doorstep(&self, row: usize, door: (i32, i32)) -> (i32, i32) {
        let here = (self.units.x[row], self.units.y[row]);
        let way = (here.0 - door.0, here.1 - door.1);
        let (away, reach) = (length(way.0, way.1), (self.knack_of(row).remote - 1).max(0) * TILE);
        if reach == 0 {
            door
        } else if away <= reach {
            here
        } else {
            let part = |side: i32| (i64::from(side) * i64::from(reach) / i64::from(away)) as i32;
            (door.0 + part(way.0), door.1 + part(way.1))
        }
    }

    pub(crate) fn order_sabotage(&mut self, player: u8, rows: &[usize], target: EntityId, queued: bool) {
        let Some(shape) = self.shape(target.0).filter(|_| self.can_halt(player, target)) else { return };
        for &row in rows {
            if !self.can_enter(row, target) || self.units.ready[row] > self.tick {
                continue;
            }
            let here = (self.units.x[row], self.units.y[row]);
            let door = self.doorstep(row, shape.nearest_point(here));
            let cell = self.map.cell_at(door.0, door.1);
            let goal = cell.and_then(|cell| self.open_cell_near(Travel::Land, self.region_of(row), cell, here));
            let Some(goal) = goal else { continue };
            let slot = self.map.cell_center(goal);
            self.give(row, Step { task: Task::Sabotage, site: target.0, goal, slot, near: TILE }, queued);
        }
    }

    /// Sampai di bangunan sasaran. Setelah beraksi, pelakunya terlihat sebentar.
    pub(crate) fn halt_site(&mut self, row: usize) {
        let (target, by) = (EntityId(self.units.site[row]), self.units.owner[row]);
        let ready = self.sabotage_of(row).filter(|_| self.units.ready[row] <= self.tick && self.can_halt(by, target));
        let site = self.buildings.row(target).zip(ready);
        if let Some((site, (seconds, wait))) = site {
            let shape = self.buildings.shape_of(site);
            let (remote, at) = (self.knack_of(row).remote * TILE, (shape.x, shape.y));
            if shape.distance((self.units.x[row], self.units.y[row])) <= REACH.max(remote) {
                let (owner, kind) = (self.buildings.owner[site], self.buildings.kind[site]);
                let ticks = |seconds: i32| seconds.cast_unsigned() * TICKS_PER_SECOND;
                self.units.ready[row] = self.tick + ticks(wait);
                // Serangan lewat jaringan melawan pertahanan siber pemiliknya (`ZAI-2`).
                let left = if remote > 0 { self.breach(by, owner, at) } else { Some(100) };
                let until = self.tick + ticks(seconds) * left.unwrap_or(0).cast_unsigned() / 100;
                let spies = self.knack_of(row).spies.is_some();
                if !spies {
                    (self.units.fought[row], self.units.veil[row]) = (self.tick, 0);
                }
                if left.is_none() {
                    // Ditangkal seluruhnya.
                } else if spies {
                    // Penyadap tetap tersembunyi, dan pemilik bangunannya tidak diberi tahu.
                    (self.buildings.reader[site], self.buildings.read_until[site]) = (by, until);
                    let radius = self.def_of(site).sight;
                    self.glimpses.push(Zone { owner: by, at, radius, until });
                    self.events.push(Event::Read { by, kind, at });
                } else {
                    self.buildings.halted[site] = self.buildings.halted[site].max(until);
                    self.events.push(Event::Halted { by, owner, kind, at });
                }
            }
        }
        self.next_step(row);
    }

    // Karavan.

    /// Pengangkut barang yang jatuh meninggalkan muatannya: hasil rutenya selama sekian detik (`EKO-10`).
    pub(crate) fn drop_goods(&mut self, row: usize, by: usize) {
        if self.units.task[row] != Task::Trade || !self.units.traded[row] {
            return;
        }
        let (victim, raider) = (self.units.owner[row], self.units.owner[by]);
        let kept = self.player_total(victim, |effect| match effect {
            Effect::LootProtect { resource, percent, caravans: true } if resource.covers(Resource::Wealth) => *percent,
            _ => 0,
        });
        let more = self.unit_total(by, Some(self.units.id(row).0), |effect| match effect {
            Effect::Plunder { percent, .. } => *percent,
            _ => 0,
        });
        let seconds = self.tables.data.rules.trade.spoils_seconds;
        let goods = self.route_income(self.units.id(row)).unwrap_or(0) * seconds / 60;
        let amount = goods * (100 + more) / 100 * (100 - kept).max(0) / 100;
        if amount > 0 {
            let at = (self.units.x[row], self.units.y[row]);
            self.players[usize::from(raider)].stock[Resource::Wealth as usize] += i64::from(amount) * STOCK_UNIT;
            self.events.push(Event::Raided { player: raider, amount, at });
        }
    }
}
