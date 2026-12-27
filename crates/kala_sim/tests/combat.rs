#![allow(clippy::unwrap_used)]
//! Aturan pertempuran §5.

use kala_data::GameData;
use kala_sim::{AIR_DUELS, DUEL_AGE, DUELS, SHORE_DUELS, air_duel, duel, shore_duel};

/// `UJI-3`: pemenang harus benar dan sisanya dalam selisih 10 poin dari §5.3, juga setelah kelasnya
/// memakai senjata api.
#[test]
fn uji_3_tmp_2_duels_match_table_5_3_in_every_age() {
    let data = &GameData::shipped();
    let results: Vec<(String, i32, i32)> = std::thread::scope(|scope| {
        let ages = DUEL_AGE..=GameData::AGES;
        let runs: Vec<_> = ages
            .map(|age| scope.spawn(move || DUELS.map(|(a, b, want)| (a, b, want, duel(data, age, a, b)))))
            .collect();
        let all = runs.into_iter().zip(DUEL_AGE..).flat_map(|(run, age)| {
            run.join().unwrap().map(|(a, b, want, got)| (format!("zaman {age}: {a:?} lawan {b:?}"), want, got))
        });
        all.collect()
    });
    let wrong: Vec<_> = results.iter().filter(|(_, want, got)| (want - got).abs() > 10).collect();
    assert!(wrong.is_empty(), "di luar 10 poin: {wrong:#?}");
}

/// Duel pantai [awal]: artileri menghalau kapal, pemanah melukainya, infanteri dan kavaleri tidak.
#[test]
fn tmp_2_shore_duels_have_the_intended_winner_in_every_age() {
    let data = &GameData::shipped();
    let results = (DUEL_AGE..=GameData::AGES)
        .flat_map(|age| SHORE_DUELS.map(|(class, low, high)| (age, class, low, shore_duel(data, age, class), high)));
    let wrong: Vec<_> = results.filter(|(.., low, got, high)| !(low..=high).contains(&got)).collect();
    assert!(wrong.is_empty(), "zaman, kelas, paling sedikit, hasil, paling banyak: {wrong:?}");
}

/// Duel udara [awal]: antiudara mengalahkan pesawat, pasukan tanpa antiudara tidak bisa membalas.
#[test]
fn tmp_3_air_duels_have_the_intended_winner_in_every_age() {
    let data = &GameData::shipped();
    let results = AIR_DUELS.into_iter().flat_map(|(class, first, low, high)| {
        (first..=GameData::AGES).map(move |age| (age, class, low, air_duel(data, age, class), high))
    });
    let wrong: Vec<_> = results.filter(|(.., low, got, high)| !(low..=high).contains(&got)).collect();
    assert!(wrong.is_empty(), "zaman, kelas, paling sedikit, hasil, paling banyak: {wrong:?}");
}

mod field {
    use kala_data::{
        BuildingKind, Command, Cost, EntityId, Formation, GameData, Lineup, PlayerCommand, Resource, Scenario,
        Snapshot, Stance, TILE, Terrain, event,
    };
    use kala_sim::{Event, Map, World};

    const WORKER: u8 = 0;
    const HEALER: u8 = 2;
    const CLUBMAN: u8 = 4;
    const SWORDSMAN: u8 = 6;
    const ARCHER: u8 = 11;
    const BALLISTA: u8 = 16;

    struct Field {
        world: World,
        seq: u32,
    }

    impl Field {
        fn new(players: u8) -> Self {
            let data = GameData::shipped();
            Self { world: World::with_map(&data, 1, Map::grassland(&data, 96), players), seq: 0 }
        }

        fn unit(&mut self, kind: u8, player: u8, x: i32, y: i32) -> EntityId {
            self.world.spawn(kind, player, x * TILE + 512, y * TILE + 512).unwrap()
        }

        fn block(&mut self, kind: u8, player: u8, count: i32, x: i32, y: i32) -> Vec<EntityId> {
            (0..count).map(|index| self.unit(kind, player, x + index % 6, y + index / 6)).collect()
        }

        fn order(&mut self, player: u8, command: Command) {
            self.seq += 1;
            self.world.queue(PlayerCommand { tick: self.world.tick() + 1, player, seq: self.seq, command });
        }

        fn run(&mut self, ticks: u32) {
            (0..ticks).for_each(|_| self.world.step());
        }

        fn hp(&self, id: EntityId) -> i32 {
            self.world.hit_points(id).unwrap_or(0)
        }

        fn tile(&self, id: EntityId) -> (i32, i32) {
            self.world.position(id).map(|(x, y)| (x / TILE, y / TILE)).unwrap()
        }
    }

    fn march(units: &[EntityId], x: i32, y: i32, attack: bool) -> Command {
        Command::Move { units: units.to_vec(), x: x * TILE + 512, y: y * TILE + 512, attack, queued: false }
    }

    #[test]
    fn tmp_1_damage_uses_age_power_matrix_and_armor() {
        let mut field = Field::new(2);
        let attacker = field.unit(SWORDSMAN, 0, 20, 20);
        let target = field.unit(CLUBMAN, 1, 21, 20);
        field.order(0, Command::Stance { units: vec![attacker], stance: Stance::Aggressive });
        field.order(1, Command::Stance { units: vec![target], stance: Stance::HoldFire });
        while field.hp(target) == 110 {
            field.run(1);
        }
        // INF zaman 3: 11 × 1,392 = 15. Matriks 100%, armor zaman 1 = 2.
        assert_eq!(field.hp(target), 110 - (15 - 2));
        field.run(10);
        assert_eq!(field.hp(target), 110 - 2 * (15 - 2), "jeda 10 tick");
        // Kerusakan tidak pernah kurang dari 1.
        let worker = field.unit(WORKER, 0, 60, 60);
        assert_eq!(field.hp(worker), 45);
    }

    #[test]
    fn tmp_1_techs_strengthen_units_before_the_age_multiplier() {
        let data = GameData::shipped();
        let tech = |id: &str| data.techs.iter().position(|tech| tech.id == id).unwrap() as u8;
        let mut world = World::with_map(&data, 1, Map::grassland(&data, 96), 2);
        world.set_age(0, 3);
        world.learn(0, tech("stone-point"));
        world.learn(0, tech("bronze-forging"));
        // Serangan 11 × 1,392 × 1,1 = 16,8. Armor (2 + 1) × 1,392 = 4,2.
        assert_eq!(world.fighting_numbers(0, SWORDSMAN), (153, 17, 4));
        assert_eq!(world.fighting_numbers(1, SWORDSMAN), (153, 15, 3));
        assert_eq!(world.fighting_numbers(0, ARCHER).1, 11, "Ujung Batu hanya untuk INF dan ACV");
    }

    #[test]
    fn tmp_4_stances_decide_when_units_fight() {
        let result = |stance| {
            let mut field = Field::new(2);
            let guard = field.unit(SWORDSMAN, 0, 30, 30);
            let bait = field.unit(ARCHER, 1, 37, 30);
            field.order(0, Command::Stance { units: vec![guard], stance });
            field.order(1, Command::Stance { units: vec![bait], stance: Stance::HoldFire });
            field.run(1);
            // Umpan lari ke timur; hanya unit agresif yang terus mengejar.
            field.order(1, march(&[bait], 80, 30, false));
            field.run(150);
            let chased = field.tile(guard).0;
            field.run(250);
            (chased, field.tile(guard).0)
        };
        assert_eq!(result(Stance::HoldFire), (30, 30));
        let (_, home) = result(Stance::Defensive);
        assert!((29..=31).contains(&home), "kembali ke tempat jaganya, sekarang di {home}");
        assert!(result(Stance::Aggressive).0 >= 40);
    }

    #[test]
    fn tmp_4_formations_shape_the_group() {
        let extent = |formation| {
            let mut field = Field::new(1);
            let group = field.block(CLUBMAN, 0, 24, 40, 80);
            field.order(0, Command::Formation { units: group.clone(), formation });
            field.order(0, march(&group, 48, 30, false));
            field.run(700);
            assert!(group.iter().all(|id| !field.world.is_moving(*id)), "{formation:?} belum sampai");
            let tiles: Vec<_> = group.iter().map(|id| field.tile(*id)).collect();
            let span = |pick: fn(&(i32, i32)) -> i32| {
                tiles.iter().map(pick).max().unwrap() - tiles.iter().map(pick).min().unwrap() + 1
            };
            (span(|tile| tile.0), span(|tile| tile.1))
        };
        let (wide, deep) = extent(Formation::Line);
        assert!(wide >= 2 * deep, "baris {wide}×{deep} menghadap arah jalan");
        let (box_wide, box_deep) = extent(Formation::Box);
        assert!((box_wide - box_deep).abs() <= 2, "kotak {box_wide}×{box_deep}");
        let (spread_wide, spread_deep) = extent(Formation::Spread);
        assert!(spread_wide * spread_deep >= 3 * box_wide * box_deep, "menyebar {spread_wide}×{spread_deep}");
    }

    #[test]
    fn tmp_4_spreading_out_reduces_splash_damage() {
        let losses = |formation| {
            let mut field = Field::new(2);
            let group = field.block(CLUBMAN, 0, 24, 40, 70);
            field.order(0, Command::Formation { units: group.clone(), formation });
            field.order(0, march(&group, 43, 60, false));
            field.run(200);
            let gun = field.unit(BALLISTA, 1, 43, 50);
            field.order(0, Command::Stance { units: group.clone(), stance: Stance::HoldFire });
            field.order(1, Command::Stance { units: vec![gun], stance: Stance::Aggressive });
            let before: i32 = group.iter().map(|id| field.hp(*id)).sum();
            field.run(210);
            before - group.iter().map(|id| field.hp(*id)).sum::<i32>()
        };
        let (tight, loose) = (losses(Formation::Box), losses(Formation::Spread));
        assert!(loose > 0 && loose < tight, "menyebar {loose}, kotak {tight}");
    }

    #[test]
    fn tmp_5_veterans_gain_health_and_attack() {
        let mut field = Field::new(2);
        let hero = field.unit(SWORDSMAN, 0, 20, 20);
        for step in 0..30 {
            field.unit(WORKER, 1, 21, 20);
            field.run(80);
            let rank = field.world.rank_of(hero).unwrap();
            // Pekerja bernilai 40, INF bernilai 80: lima INF setara sepuluh pekerja.
            assert_eq!(rank, u8::from(step + 1 >= 10) + u8::from(step + 1 >= 30), "setelah {} pekerja", step + 1);
        }
        // 110 × 1,392 × 1,10 = 168.
        assert_eq!(field.hp(hero), 169 - 1);
    }

    #[test]
    fn tmp_9_units_that_fall_leave_the_map_quietly() {
        let mut field = Field::new(2);
        field.unit(SWORDSMAN, 0, 20, 20);
        let victim = field.unit(WORKER, 1, 21, 20);
        let mut seen = 0;
        for _ in 0..100 {
            field.run(1);
            seen += field.world.events().iter().filter(|event| matches!(event, Event::Fell { .. })).count();
        }
        assert_eq!(seen, 1);
        assert_eq!(field.world.hit_points(victim), None);
    }

    #[test]
    fn eko_19_empty_city_is_captured_by_infantry_after_15_seconds() {
        let mut field = Field::new(2);
        field.world.place_building(0, BuildingKind::TownCenter, 10, 10, true).unwrap();
        let city = field.world.place_building(1, BuildingKind::TownCenter, 50, 50, true).unwrap();
        field.world.grant(1, &Cost { food: 1000, ..Cost::default() });
        field.world.start_contest();
        let guns = field.block(BALLISTA, 0, 12, 48, 60);
        field.order(0, Command::Attack { units: guns.clone(), target: city, queued: false });
        while field.hp(city) > 0 {
            field.run(1);
            assert!(field.world.tick() < 1500, "kota tidak pernah jatuh");
        }
        field.run(300);
        assert_eq!(field.world.building_ids(1, None), [city], "artileri tidak bisa merebut");
        let squad = field.block(SWORDSMAN, 0, 3, 50, 56);
        field.run(140);
        assert!(!field.world.player(1).is_defeated());
        // Pembela yang masih bersenjata menahan perebutan.
        field.run(20);
        assert!(field.world.player(1).is_defeated());
        assert_eq!(field.world.building_ids(0, Some(BuildingKind::TownCenter)).len(), 2);
        assert_eq!(field.world.winner(), Some(0));
        assert_eq!(field.world.player(0).stock()[Resource::Food as usize], 150, "menjarah 15%");
        assert_eq!(field.hp(squad[0]), 153);
    }

    #[test]
    fn eko_19_defenders_hold_a_city_and_unrest_halves_output() {
        let mut field = Field::new(3);
        for (player, x) in [(0, 10), (1, 50), (2, 80)] {
            field.world.place_building(player, BuildingKind::TownCenter, x, 50, true).unwrap();
        }
        field.world.start_contest();
        let city = field.world.building_ids(1, None)[0];
        field.world.hurt_building(city, i32::MAX);
        let guard = field.unit(SWORDSMAN, 1, 48, 48);
        let raider = field.unit(SWORDSMAN, 0, 56, 55);
        for (player, unit) in [(0, raider), (1, guard)] {
            field.order(player, Command::Stance { units: vec![unit], stance: Stance::HoldFire });
        }
        field.run(300);
        assert_eq!(field.world.building_ids(1, None), [city]);
        field.world.despawn(guard);
        field.run(155);
        assert_eq!(field.world.winner(), None, "pemain ketiga masih bertahan");
        assert!(field.world.player(1).is_defeated());
        let farm = field.world.place_building(0, BuildingKind::Farm, 56, 60, true).unwrap();
        let crew = field.block(WORKER, 0, 5, 56, 64);
        field.order(0, Command::Work { units: crew, building: farm, queued: false });
        field.run(80);
        assert_eq!(field.world.player(0).income()[0], 75, "bergejolak");
        field.run(900);
        assert_eq!(field.world.player(0).income()[0], 150);
    }

    #[test]
    fn peta_5_resigning_ends_the_match() {
        let data = GameData::shipped();
        let mut world = World::new(
            &data,
            &Scenario::Match {
                seed: 1,
                size: 0,
                kind: 0,
                players: 2,
                ages: [1, 10],
                nations: Lineup::GENERIC,
                crisis: false,
                income: Scenario::EVEN,
                teams: Scenario::FREE,
            },
        );
        world.queue(PlayerCommand { tick: 5, player: 0, seq: 0, command: Command::Resign });
        (0..5).for_each(|_| world.step());
        assert_eq!(world.winner(), Some(1));
        assert!(world.building_ids(0, None).is_empty());
        let mut bytes = Vec::new();
        world.write_snapshot(Some(1), &mut bytes);
        let mut snapshot = Snapshot::default();
        snapshot.read(&bytes).unwrap();
        assert_eq!(snapshot.header.winner, 2);
        assert!(snapshot.events.iter().any(|words| words[0] == u32::from(event::DEFEATED)));
    }

    #[test]
    fn bot_1_fog_hides_what_the_player_cannot_see() {
        let data = GameData::shipped();
        let mut world = World::new(
            &data,
            &Scenario::Match {
                seed: 4,
                size: 0,
                kind: 0,
                players: 2,
                ages: [1, 10],
                nations: Lineup::GENERIC,
                crisis: false,
                income: Scenario::EVEN,
                teams: Scenario::FREE,
            },
        );
        (0..4).for_each(|_| world.step());
        let read = |world: &World, viewer| {
            let mut bytes = Vec::new();
            world.write_snapshot(viewer, &mut bytes);
            let mut snapshot = Snapshot::default();
            snapshot.read(&bytes).unwrap();
            snapshot
        };
        let mine = read(&world, Some(0));
        assert_eq!((mine.units.len(), mine.buildings.len()), (7, 1));
        assert!(mine.units.iter().all(|unit| unit.owner == 0));
        assert_eq!(read(&world, None).units.len(), 14);
        // Perintah menyerang sesuatu yang belum pernah terlihat diabaikan.
        let target = world.building_ids(1, None)[0];
        let soldier =
            world.spawn(SWORDSMAN, 0, world.city_center(0).unwrap().0, world.city_center(0).unwrap().1 + 3 * TILE);
        world.queue(PlayerCommand {
            tick: world.tick() + 1,
            player: 0,
            seq: 0,
            command: Command::Attack { units: vec![soldier.unwrap()], target, queued: false },
        });
        let before = world.position(soldier.unwrap());
        (0..30).for_each(|_| world.step());
        assert_eq!(world.position(soldier.unwrap()), before);
    }

    #[test]
    fn peta_2_forests_hide_units_from_afar() {
        let data = GameData::shipped();
        let mut map = Map::grassland(&data, 96);
        let trees = map.cell(47, 40).unwrap();
        map.set_terrain(trees, Terrain::Forest);
        let mut world = World::with_map(&data, 1, map, 2);
        world.enable_fog();
        let archer = world.spawn(ARCHER, 0, 40 * TILE + 512, 40 * TILE + 512).unwrap();
        world.spawn(WORKER, 1, 47 * TILE + 512, 40 * TILE + 512).unwrap();
        world.queue(PlayerCommand {
            tick: 1,
            player: 0,
            seq: 0,
            command: Command::Stance { units: vec![archer], stance: Stance::HoldFire },
        });
        (0..4).for_each(|_| world.step());
        assert!(!world.sees(0, 47 * TILE + 512, 40 * TILE + 512), "7 petak, di dalam hutan");
        assert!(world.sees(0, 47 * TILE + 512, 41 * TILE + 512), "petak terbuka di sebelahnya terlihat");
        world.spawn(ARCHER, 0, 44 * TILE + 512, 40 * TILE + 512).unwrap();
        (0..4).for_each(|_| world.step());
        assert!(world.sees(0, 47 * TILE + 512, 40 * TILE + 512), "3 petak");
    }

    #[test]
    fn eko_16_towers_and_cities_shoot_and_healers_heal() {
        let mut field = Field::new(2);
        field.world.set_age(0, 2);
        field.world.place_building(0, BuildingKind::Tower, 30, 30, true).unwrap();
        let raider = field.unit(SWORDSMAN, 1, 36, 30);
        field.order(1, Command::Stance { units: vec![raider], stance: Stance::HoldFire });
        field.run(40);
        assert!(field.hp(raider) < 153);
        let friend = field.unit(SWORDSMAN, 1, 60, 60);
        field.world.hurt_unit(friend, 30);
        field.unit(HEALER, 1, 62, 60);
        field.run(51);
        assert_eq!(field.hp(friend), 153 - 30 + 15, "3 HP per detik");
        field.run(100);
        assert_eq!(field.hp(friend), 153);
    }
}
