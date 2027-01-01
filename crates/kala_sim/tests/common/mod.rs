#![allow(dead_code, clippy::unwrap_used, reason = "tiap file test hanya memakai sebagian")]
//! Alat bantu yang dipakai beberapa file test.

use kala_data::{
    BuildingKind, Code, Command, Cost, EntityId, GameData, Lineup, PlayerCommand, Resource, Selection, Sources, TILE,
    Terrain,
};
use kala_sim::{Map, World};

pub const WORKER: u8 = 0;

/// Bangsa uji tingkat C. Kekuatannya kosong, dan objek khasnya baru muncul di zaman 10 supaya tidak
/// mengubah angka di test lain.
pub const NATION: &str = r#"(
    code: "ZZZ", kit: "oceania", level: C, styles: [Maritime],
    bonuses: [],
    units: [(id: "zzz_guard", class: Inf, ages: (4, 5), rig: "human", parts: [], status: Draft, sources: [])],
    heroes: [(id: "zzz_leader", role: Commander, age: 4, died: Some(1364), status: Draft, sources: [])],
    landmark: (id: "zzz_hall", age: 4, recipe: "hall", status: Draft, sources: []),
    goods: [(id: "zzz_shell", category: Military, age: 10, status: Draft, sources: [])],
    shared_heritage: None,
)"#;

/// Kekuatan yang tidak pernah terasa di test, untuk bangsa uji tanpa kekuatan.
const IDLE: &str = "(effect: Gather(resource: Wealth, building: Some(RareGood), percent: 1))";

fn with_power(bonuses: &str) -> String {
    NATION.replace("bonuses: []", &format!("bonuses: [{}]", if bonuses.is_empty() { IDLE } else { bonuses }))
}

/// Isi file bangsa uji dengan kode, kekuatan, dan kategori objek khas ini, yang berlaku sejak zaman 1.
pub fn nation_file(code: &str, bonuses: &str, good: &str) -> String {
    let text = with_power(bonuses).replace("category: Military, age: 10", &format!("category: {good}, age: 1"));
    text.replace("ZZZ", code).replace("zzz_", &format!("{}_", code.to_ascii_lowercase()))
}

/// Data dengan bangsa uji ini, semua zaman terbuka.
pub fn nation_data(text: &str) -> GameData {
    let data = Sources::shipped().with_nation("ZZZ", text).build().unwrap();
    GameData { max_age: GameData::AGES, ..data }
}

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
        Self::seated(data, &Lineup::GENERIC)
    }

    /// Pemain 0 memakai bangsa uji dengan kekuatan ini, dan semua pemain punya stok yang cukup.
    pub fn nation(bonuses: &str) -> Self {
        Self::nation_with(|_| with_power(bonuses))
    }

    /// Seperti `nation`, tetapi seluruh filenya bisa diubah.
    pub fn nation_with(change: impl FnOnce(String) -> String) -> Self {
        let mut game = Self::seated(&nation_data(&change(with_power(""))), &Lineup::new(&[Code::new("ZZZ").unwrap()]));
        let plenty = Cost { food: 5000, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 5000, energy: 0 };
        (0..3).for_each(|player| game.world.grant(player, &plenty));
        game
    }

    /// Bangsa uji di kursi 1, untuk efek yang dirasakan lawannya.
    pub fn rival_nation(bonuses: &str) -> Self {
        let text = with_power(bonuses);
        let lineup = Lineup::new(&[Code::GENERIC, Code::new("ZZZ").unwrap()]);
        let mut game = Self::seated(&nation_data(&text), &lineup);
        let plenty = Cost { food: 5000, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 5000, energy: 0 };
        (0..3).for_each(|player| game.world.grant(player, &plenty));
        game
    }

    /// Beberapa bangsa uji sekaligus, satu per kursi: kode tiga huruf dan isi filenya.
    pub fn nations(files: &[(&str, String)]) -> Self {
        let sources = files.iter().fold(Sources::shipped(), |all, (code, text)| all.with_nation(code, text.as_str()));
        let data = GameData { max_age: GameData::AGES, ..sources.build().unwrap() };
        let codes: Vec<Code> = files.iter().map(|(code, _)| Code::new(code).unwrap()).collect();
        let mut game = Self::seated(&data, &Lineup::new(&codes));
        let plenty = Cost { food: 5000, wood: 5000, mineral: 5000, wealth: 5000, knowledge: 5000, energy: 0 };
        (0..3).for_each(|player| game.world.grant(player, &plenty));
        game
    }

    fn seated(data: &GameData, lineup: &Lineup) -> Self {
        let mut world = World::with_nations(data, 1, Map::grassland(data, 96), 3, lineup);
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

    /// Mengganti medan satu persegi petak.
    pub fn paint(&mut self, terrain: Terrain, columns: std::ops::Range<u32>, rows: std::ops::Range<u32>) {
        let side = u32::from(self.world.map().size());
        for cell in rows.flat_map(|y| columns.clone().map(move |x| y * side + x)) {
            self.world.set_terrain(cell, terrain);
        }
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

    /// Yang tampil di HUD untuk satu unit atau bangunan.
    pub fn shown(&self, player: u8, id: EntityId) -> Selection {
        self.world.panel(player, &[id]).selection.unwrap()
    }

    /// Bangunan ini sudah selesai.
    pub fn built(&self, id: EntityId) -> bool {
        self.world.panel(0, &[id]).selection.is_some_and(|shown| shown.built >= 100)
    }

    pub fn hp(&self, id: EntityId) -> i32 {
        self.world.hit_points(id).unwrap_or(0)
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
