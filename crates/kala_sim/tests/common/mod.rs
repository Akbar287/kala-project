#![allow(dead_code, clippy::unwrap_used, reason = "tiap file test hanya memakai sebagian")]
//! Alat bantu yang dipakai beberapa file test.

use kala_data::{BuildingKind, Command, Cost, EntityId, GameData, PlayerCommand, Resource, TILE};
use kala_sim::{Map, World};

pub const WORKER: u8 = 0;

pub struct Game {
    pub world: World,
    pub seq: u32,
}

impl Game {
    /// Dua kota di padang rumput datar, tanpa kabut dan tanpa deposit.
    pub fn new() -> Self {
        // Semua zaman dibuka, walaupun isinya belum lengkap.
        Self::with(&GameData { max_age: GameData::AGES, ..GameData::shipped() })
    }

    pub fn with(data: &GameData) -> Self {
        let mut world = World::with_map(data, 1, Map::grassland(data, 96), 3);
        world.place_building(0, BuildingKind::TownCenter, 20, 20, true).unwrap();
        world.place_building(1, BuildingKind::TownCenter, 70, 70, true).unwrap();
        world.place_building(2, BuildingKind::TownCenter, 70, 20, true).unwrap();
        world.start_contest();
        Self { world, seq: 0 }
    }

    pub fn rich() -> Self {
        let mut game = Self::new();
        let plenty = Cost { food: 5000, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 5000, energy: 0 };
        (0..3).for_each(|player| game.world.grant(player, &plenty));
        game
    }

    pub fn order(&mut self, player: u8, command: Command) {
        self.seq += 1;
        self.world.queue(PlayerCommand { tick: self.world.tick() + 1, player, seq: self.seq, command });
        self.world.step();
    }

    pub fn run(&mut self, seconds: u32) {
        (0..seconds * 10).for_each(|_| self.world.step());
    }

    pub fn unit(&mut self, kind: u8, player: u8, x: i32, y: i32) -> EntityId {
        self.world.spawn(kind, player, x * TILE + 512, y * TILE + 512).unwrap()
    }

    pub fn workers(&mut self, player: u8, count: i32, x: i32, y: i32) -> Vec<EntityId> {
        (0..count).map(|index| self.unit(WORKER, player, x + index % 5, y + index / 5)).collect()
    }

    pub fn place(&mut self, player: u8, kind: BuildingKind, x: i32, y: i32) -> EntityId {
        self.world.place_building(player, kind, x, y, true).unwrap()
    }

    pub fn stock(&self, player: u8, resource: Resource) -> i32 {
        self.world.player(player).stock()[resource as usize]
    }

    pub fn income(&self, player: u8, resource: Resource) -> i32 {
        self.world.player(player).income()[resource as usize]
    }

    pub fn town(&self, player: u8) -> EntityId {
        self.world.building_ids(player, Some(BuildingKind::TownCenter))[0]
    }

    /// Nomor jenis unit di data.
    pub fn kind(&self, id: &str) -> u8 {
        self.world.data().unit_index(id).unwrap()
    }

    pub fn work(&mut self, player: u8, units: &[EntityId], building: EntityId) {
        self.order(player, Command::Work { units: units.to_vec(), building, queued: false });
    }
}
