#![allow(clippy::unwrap_used)]

use kala_data::{Command, EntityId, GameData, PlayerCommand, Replay, Scenario, Snapshot, TILE, UnitClass};
use kala_sim::{FlowCache, Map, Pcg32, World, run_replay};

fn data() -> GameData {
    GameData::from_ron(include_str!("../../../assets/data/units.ron")).unwrap()
}

fn center(tile: i32) -> i32 {
    tile * TILE + TILE / 2
}

fn order(tick: u32, player: u8, seq: u32, units: &[EntityId], x: i32, y: i32) -> PlayerCommand {
    let command = Command::Move { units: units.to_vec(), x: center(x), y: center(y) };
    PlayerCommand { tick, player, seq, command }
}

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.step();
    }
}

fn distance_to_tile(world: &World, id: EntityId, x: i32, y: i32) -> i64 {
    let (px, py) = world.position(id).unwrap();
    let (dx, dy) = (i64::from(px - center(x)), i64::from(py - center(y)));
    i64::try_from((dx * dx + dy * dy).unsigned_abs().isqrt()).unwrap()
}

#[test]
fn tek_1_speed_is_exact_integer_math() {
    let data = data();
    let mut world = World::with_map(&data, 1, Map::open(64));
    let inf = world.spawn(UnitClass::Inf, 0, center(4), center(4)).unwrap();
    let cav = world.spawn(UnitClass::Cav, 0, center(4), center(40)).unwrap();
    world.queue(order(1, 0, 0, &[inf], 60, 4));
    world.queue(order(1, 0, 1, &[cav], 60, 40));
    run(&mut world, 100);
    // §5.2: 10 detik berjalan lurus. INF 107,52 dan CAV 194,56 satuan per tick, dibulatkan.
    assert_eq!(world.position(inf), Some((center(4) + 108 * 100, center(4))));
    assert_eq!(world.position(cav), Some((center(4) + 195 * 100, center(40))));
}

#[test]
fn tek_2_random_numbers_match_the_pcg32_reference() {
    // Keluaran acuan dari pcg32-demo dengan seed 42 dan aliran 54.
    let mut rng = Pcg32::new(42, 54);
    let expected = [0xa15c_02b7, 0x7b47_f409, 0xba1d_3330, 0x83d2_f293, 0xbfa4_784b, 0xcbed_606e];
    assert_eq!(expected.map(|_| rng.next_u32()), expected);
    assert!((0..1000).all(|_| rng.below(7) < 7));
}

#[test]
fn tek_2_same_seed_same_world_other_seed_other_world() {
    let data = data();
    let hash = |seed| {
        let mut world = World::new(&data, &Scenario { seed, map_size: 64, units: 50 });
        run(&mut world, 20);
        world.state_hash()
    };
    assert_eq!(hash(5), hash(5));
    assert_ne!(hash(5), hash(6));
}

#[test]
fn tek_3_hash_and_snapshot_do_not_depend_on_usize() {
    // Nilai ini sama di mesin 64 bit dan Wasm 32 bit; `cargo xtask det` membuktikannya di Wasm.
    let world = World::new(&data(), &Scenario { seed: 9, map_size: 64, units: 30 });
    let mut bytes = Vec::new();
    world.write_snapshot(&mut bytes);
    let mut snapshot = Snapshot::default();
    snapshot.read(&bytes).unwrap();
    assert_eq!(snapshot.header.count, 30);
    assert_eq!(bytes.len(), 7 * 4 + 30 * 16);
}

#[test]
fn tek_4_equal_choices_go_to_the_smallest_id() {
    // Dua unit tepat bertumpuk. Yang ber-ID lebih kecil selalu terdorong ke arah yang sama.
    let mut world = World::with_map(&data(), 1, Map::open(32));
    let first = world.spawn(UnitClass::Inf, 0, center(10), center(10)).unwrap();
    let second = world.spawn(UnitClass::Inf, 0, center(10), center(10)).unwrap();
    run(&mut world, 30);
    let (a, b) = (world.position(first).unwrap(), world.position(second).unwrap());
    assert!(a.0 > b.0, "{a:?} {b:?}");
}

#[test]
fn tek_5_arrival_order_of_commands_does_not_matter() {
    let build = |reverse: bool| {
        let mut world = World::with_map(&data(), 1, Map::open(64));
        let mine = world.spawn(UnitClass::Inf, 0, center(5), center(5)).unwrap();
        let theirs = world.spawn(UnitClass::Inf, 1, center(9), center(9)).unwrap();
        let mut commands = vec![
            order(3, 0, 0, &[mine], 30, 5),
            order(3, 0, 1, &[mine], 5, 30),
            order(3, 1, 0, &[theirs], 40, 40),
            order(2, 0, 9, &[mine], 50, 50),
        ];
        if reverse {
            commands.reverse();
        }
        commands.into_iter().for_each(|command| world.queue(command));
        run(&mut world, 60);
        (world.state_hash(), world.position(mine).unwrap())
    };
    assert_eq!(build(false), build(true));
    // Perintah terakhir menurut nomor urut yang menang: ke bawah, bukan ke kanan.
    let (_, (x, y)) = build(false);
    assert!(y > x);
}

#[test]
fn tek_5_illegal_commands_change_nothing() {
    let mut world = World::with_map(&data(), 1, Map::open(32));
    let mine = world.spawn(UnitClass::Inf, 0, center(5), center(5)).unwrap();
    let theirs = world.spawn(UnitClass::Inf, 1, center(20), center(20)).unwrap();
    let mut untouched = world.clone();
    world.queue(order(1, 0, 0, &[theirs], 9, 9)); // bukan miliknya
    world.queue(order(1, 0, 1, &[EntityId(77), EntityId(u32::MAX)], 9, 9)); // tidak ada
    world.queue(order(1, 0, 2, &[mine], -4, 9)); // di luar peta
    world.queue(order(1, 0, 3, &[mine], 9, 32));
    world.queue(order(0, 0, 4, &[mine], 9, 9)); // tick sudah lewat
    world.queue(order(1, 0, 5, &[], 9, 9));
    let extreme = Command::Move { units: vec![mine], x: i32::MAX, y: i32::MIN };
    world.queue(PlayerCommand { tick: 1, player: 0, seq: 6, command: extreme });
    run(&mut world, 30);
    run(&mut untouched, 30);
    assert_eq!(world.state_hash(), untouched.state_hash());
}

#[test]
fn tek_6_reused_slot_gets_a_new_generation() {
    let mut world = World::with_map(&data(), 1, Map::open(32));
    let old = world.spawn(UnitClass::Inf, 0, center(5), center(5)).unwrap();
    assert!(world.despawn(old));
    assert!(!world.despawn(old), "sudah gugur");
    let new = world.spawn(UnitClass::Cav, 0, center(8), center(8)).unwrap();
    assert_eq!(new.slot(), old.slot());
    assert_ne!(new, old);
    assert_eq!(world.position(old), None);
    world.queue(order(1, 0, 0, &[old], 20, 20));
    run(&mut world, 5);
    assert!(!world.is_moving(new), "perintah lama tidak boleh mengenai penghuni baru");
}

#[test]
fn tek_7_straight_steps_cost_10_and_diagonal_steps_cost_14() {
    let map = Map::open(16);
    let mut cache = FlowCache::default();
    let field = cache.ensure(&map, 0);
    assert_eq!(cache.walk_cost(field, &map, 0), Some(0));
    assert_eq!(cache.walk_cost(field, &map, 5), Some(50));
    assert_eq!(cache.walk_cost(field, &map, 5 * 16 + 5), Some(70));
    assert_eq!(cache.walk_cost(field, &map, 2 * 16 + 6), Some(2 * 14 + 4 * 10));
}

#[test]
fn tek_7_path_goes_around_walls_without_cutting_corners() {
    let mut map = Map::open(16);
    (0..15).for_each(|y| map.block(8, y));
    let mut cache = FlowCache::default();
    let field = cache.ensure(&map, 0);
    // Dari (15,0) turun ke (9,15), lurus lewat celah (8,15) sampai (7,15), lalu naik ke (0,0).
    let cost = cache.walk_cost(field, &map, 15).unwrap();
    assert_eq!(cost, (6 * 14 + 9 * 10) + 2 * 10 + (7 * 14 + 8 * 10));
    // Dua rintangan bersentuhan sudut tidak boleh diterobos secara diagonal.
    let mut map = Map::open(4);
    map.block(1, 0);
    map.block(0, 1);
    let field = cache_for(&map, 0);
    assert_eq!(field, None);
}

fn cache_for(map: &Map, goal: u32) -> Option<u32> {
    let mut cache = FlowCache::default();
    let field = cache.ensure(map, goal);
    cache.walk_cost(field, map, 5)
}

#[test]
fn tek_7_one_group_with_one_goal_shares_one_field() {
    let mut world = World::new(&data(), &Scenario { seed: 3, map_size: 128, units: 400 });
    let ids = world.ids();
    world.queue(order(1, 0, 0, &ids, 100, 30));
    run(&mut world, 50);
    assert_eq!(world.flow_builds(), 1);
}

#[test]
fn tek_9_cache_keeps_the_last_64_fields() {
    let map = Map::open(16);
    let mut cache = FlowCache::default();
    (0..64).for_each(|goal| {
        cache.ensure(&map, goal);
    });
    (0..64).for_each(|goal| {
        cache.ensure(&map, goal);
    });
    assert_eq!(cache.builds(), 64);
    cache.ensure(&map, 100); // mengusir yang paling lama tidak dipakai: tujuan 0
    cache.ensure(&map, 1);
    assert_eq!(cache.builds(), 65);
    cache.ensure(&map, 0);
    assert_eq!(cache.builds(), 66);
}

#[test]
fn tek_10_group_arrives_without_standing_on_each_other() {
    let mut world = World::new(&data(), &Scenario { seed: 11, map_size: 96, units: 200 });
    let ids = world.ids();
    world.queue(order(1, 0, 0, &ids, 80, 80));
    run(&mut world, 1200);
    let still_moving = ids.iter().filter(|id| world.is_moving(**id)).count();
    assert_eq!(still_moving, 0);
    let near = ids.iter().filter(|id| distance_to_tile(&world, **id, 80, 80) < i64::from(16 * TILE)).count();
    assert_eq!(near, 200);
    let mut overlapping = 0;
    for (index, a) in ids.iter().enumerate() {
        for b in &ids[index + 1..] {
            let ((ax, ay), (bx, by)) = (world.position(*a).unwrap(), world.position(*b).unwrap());
            let (dx, dy) = (i64::from(ax - bx), i64::from(ay - by));
            // Badan terkecil berjari-jari 0,3 petak. Toleransinya setengah badan.
            overlapping += u32::from((dx * dx + dy * dy).unsigned_abs().isqrt() < 300);
        }
    }
    assert_eq!(overlapping, 0);
}

#[test]
fn tek_10_units_never_enter_obstacles() {
    let mut world = World::new(&data(), &Scenario { seed: 21, map_size: 96, units: 300 });
    let ids = world.ids();
    for (seq, (x, y)) in [(10, 10), (85, 12), (50, 90), (4, 60)].into_iter().enumerate() {
        world.queue(order(1 + 150 * seq as u32, 0, seq as u32, &ids, x, y));
    }
    for _ in 0..600 {
        world.step();
        for id in &ids {
            let (x, y) = world.position(*id).unwrap();
            assert!(world.map().is_free_at(x, y), "tick {} unit {id:?} di {x},{y}", world.tick());
        }
    }
}

#[test]
fn tek_10_order_into_an_obstacle_ends_next_to_it() {
    let mut map = Map::open(32);
    (18..23).for_each(|y| (18..23).for_each(|x| map.block(x, y)));
    let mut world = World::with_map(&data(), 1, map);
    let id = world.spawn(UnitClass::Inf, 0, center(4), center(20)).unwrap();
    world.queue(order(1, 0, 0, &[id], 20, 20));
    run(&mut world, 400);
    assert!(!world.is_moving(id));
    assert!(distance_to_tile(&world, id, 20, 20) <= i64::from(4 * TILE));
}

#[test]
fn tek_18_replay_repeats_a_match_exactly() {
    let scenario = Scenario { seed: 77, map_size: 64, units: 60 };
    let mut world = World::new(&data(), &scenario);
    let ids = world.ids();
    let commands = vec![order(5, 0, 0, &ids, 50, 50), order(120, 0, 1, &ids[..20], 8, 50)];
    commands.iter().cloned().for_each(|command| world.queue(command));
    run(&mut world, 250);
    let replay = Replay { name: "uji".into(), scenario, ticks: 250, commands, checkpoints: vec![] };
    let checkpoints = run_replay(&data(), &Replay::decode(&replay.encode()).unwrap());
    assert_eq!(checkpoints.iter().map(|point| point.tick).collect::<Vec<_>>(), [100, 200, 250]);
    assert_eq!(checkpoints[2].hash, world.state_hash());
}
