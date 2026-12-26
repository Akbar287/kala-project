//! Menyiapkan pertandingan: peta, titik awal, dan modal awal (`EKO-5`).

use crate::World;
use crate::boons::Moment;
use crate::fog::Fog;
use crate::generate::{Layout, generate};
use kala_data::{BuildingKind, GameData, Lineup, UnitClass};

impl World {
    pub(crate) fn start_match(
        data: &GameData,
        seed: u64,
        size: u8,
        kind: u8,
        players: u8,
        ages: [u8; 2],
        lineup: &Lineup,
    ) -> Self {
        let Layout { map, starts, sites } = generate(data, seed, size.into(), kind.into(), players);
        let mut world = Self::with_nations(data, seed, map, starts.len() as u8, lineup);
        world.contest = true;
        world.map_kind = kind.min(data.map_kinds.len() as u8 - 1);
        // Rentang yang aneh dirapikan, bukan ditolak (`ZMN-5`).
        let first = ages[0].clamp(1, data.max_age);
        world.last_age = ages[1].clamp(first, data.max_age);
        // Pihak netral ikut mulai di zaman yang sama.
        world.players.iter_mut().for_each(|player| player.age = first);
        for player in 0..starts.len() {
            world.refresh_gains(player);
            world.refresh_fighters(player);
        }
        world.fog = Fog::new(world.map.size(), starts.len());
        for (player, corner) in starts.into_iter().enumerate() {
            world.settle(player as u8, corner);
        }
        for site in sites {
            world.place_site(site.kind, site.corner.0, site.corner.1, site.content);
        }
        for player in 0..world.player_count() {
            let home = world.cities(player).next();
            world.happen(player, Moment::Start, home);
            world.reveal(player.into());
        }
        world
    }

    fn settle(&mut self, player: u8, corner: (i32, i32)) {
        self.place_building(player, BuildingKind::TownCenter, corner.0, corner.1, true);
        let rules = &self.tables.data.rules;
        let skipped = self.players[usize::from(player)].age - 1;
        let workers = rules.start_workers + rules.late_start.workers * skipped;
        let extra = rules.late_start.stock.scaled(skipped.into(), 1);
        let stock = rules.start_stock;
        self.players[usize::from(player)].receive(&stock);
        self.players[usize::from(player)].receive(&extra);
        let size = i32::from(self.tables.building(BuildingKind::TownCenter).size);
        let worker = self.tables.data.unit_in_line(UnitClass::Civ, 1);
        let scout = self.tables.data.unit_in_line(UnitClass::Sup, 1);
        // Dua baris di depan Balai Kota, pengintai di ujungnya.
        let crew = (0..workers).filter_map(|_| worker).chain(scout);
        for (index, kind) in crew.enumerate() {
            let place = index as i32;
            let (x, y) = (corner.0 + place % size, corner.1 + size + place / size);
            if let Some(cell) = self.map.cell(x, y).and_then(|cell| self.map.nearest_free(cell)) {
                let (x, y) = self.map.cell_center(cell);
                self.spawn(kind, player, x, y);
            }
        }
    }
}
