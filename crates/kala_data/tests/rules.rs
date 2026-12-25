use kala_data::{
    Checkpoint, Command, DataError, EntityId, GameData, Replay, Scenario, Snapshot, SnapshotError, SnapshotHeader,
    SnapshotWriter, UnitClass, UnitStats,
};

fn sample_snapshot() -> Vec<u8> {
    let mut out = Vec::new();
    let header = SnapshotHeader { tick: 7, count: 2, hash_tick: 0, hash: 0x0123_4567_89ab_cdef };
    let mut writer = SnapshotWriter::begin(&mut out, header);
    writer.ids([5, 9].into_iter());
    writer.positions([1024, -3].into_iter());
    writer.positions([2048, 77].into_iter());
    writer.looks([(UnitClass::Inf, 0, 127, -127), (UnitClass::Cav, 3, 0, 1)].into_iter());
    out
}

#[test]
fn tek_3_snapshot_layout_has_fixed_width() {
    let bytes = sample_snapshot();
    // Kepala 7 kata, lalu 4 kolom berisi 4 byte per unit. Sama di mesin 32 dan 64 bit.
    assert_eq!(bytes.len(), 7 * 4 + 2 * 16);
    assert_eq!(&bytes[..4], b"KALA");
    assert_eq!(&bytes[8..12], &7u32.to_le_bytes());
}

#[test]
fn tek_3_snapshot_round_trip() {
    let mut snapshot = Snapshot::default();
    snapshot.read(&sample_snapshot()).unwrap();
    assert_eq!(snapshot.header.hash, 0x0123_4567_89ab_cdef);
    assert_eq!(snapshot.ids, [5, 9]);
    assert_eq!(snapshot.x, [1024, -3]);
    assert_eq!(snapshot.y, [2048, 77]);
    assert_eq!(snapshot.looks, [[0, 0, 127, 129], [3, 3, 0, 1]]);
}

#[test]
fn tek_3_damaged_snapshot_is_an_error_not_a_panic() {
    let bytes = sample_snapshot();
    let mut snapshot = Snapshot::default();
    for len in 0..bytes.len() {
        assert!(matches!(snapshot.read(&bytes[..len]), Err(SnapshotError::Truncated { .. })), "panjang {len}");
    }
    let mut wrong = bytes.clone();
    wrong[0] = b'X';
    assert_eq!(snapshot.read(&wrong), Err(SnapshotError::BadMagic));
    let mut wrong = bytes;
    wrong[4] = 99;
    assert_eq!(snapshot.read(&wrong), Err(SnapshotError::BadVersion(99)));
}

#[test]
fn tek_6_entity_id_keeps_slot_and_generation() {
    let id = EntityId::new(EntityId::MAX_SLOTS - 1, 0x0fff);
    assert_eq!(id.slot(), EntityId::MAX_SLOTS - 1);
    assert_eq!(id.generation(), 0x0fff);
    assert_ne!(EntityId::new(4, 1), EntityId::new(4, 2));
}

#[test]
fn tek_5_command_round_trip_and_damaged_bytes() {
    let command = Command::Move { units: vec![EntityId(1), EntityId(900)], x: -5, y: 70_000 };
    let bytes = command.encode();
    assert_eq!(Command::decode(&bytes).unwrap(), command);
    assert!(Command::decode(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn data_2_units_file_is_valid_and_survives_packing() {
    let data = GameData::from_ron(include_str!("../../../assets/data/units.ron")).unwrap();
    // §5.2: INF 1,05 dan CAV 1,90 petak per detik.
    assert_eq!(data.stats(UnitClass::Inf).unwrap().speed, 1050);
    assert_eq!(data.stats(UnitClass::Cav).unwrap().speed, 1900);
    assert_eq!(GameData::decode(&data.encode()).unwrap(), data);
}

#[test]
fn data_2_validator_rejects_bad_numbers() {
    let inf = UnitStats { class: UnitClass::Inf, speed: 1050, radius: 300 };
    let cav = UnitStats { class: UnitClass::Cav, speed: 1900, radius: 420 };
    let check = |classes: Vec<UnitStats>| GameData { classes }.validate();
    assert!(check(vec![inf, cav]).is_ok());
    assert!(matches!(check(vec![inf, cav, inf]), Err(DataError::DuplicateClass(UnitClass::Inf))));
    assert!(matches!(check(vec![inf]), Err(DataError::MissingClass(UnitClass::Cav))));
    assert!(matches!(check(vec![UnitStats { speed: 0, ..inf }, cav]), Err(DataError::OutOfRange { .. })));
    assert!(matches!(check(vec![inf, UnitStats { radius: 5000, ..cav }]), Err(DataError::OutOfRange { .. })));
    assert!(matches!(
        GameData::from_ron("(classes: [(class: Inf, speed: 1.05, radius: 300)])"),
        Err(DataError::Ron(_))
    ));
}

#[test]
fn uji_2_first_difference_never_hides_a_mismatch() {
    let point = |tick, hash| Checkpoint { tick, hash };
    let replay = |checkpoints| Replay {
        name: "uji".into(),
        scenario: Scenario { seed: 1, map_size: 64, units: 1 },
        ticks: 200,
        commands: vec![],
        checkpoints,
    };
    let golden = replay(vec![point(100, 7), point(200, 8)]);
    assert_eq!(golden.first_difference(&[point(100, 7), point(200, 8)]), None);
    assert_eq!(golden.first_difference(&[point(100, 7), point(200, 9)]), Some(200));
    assert_eq!(golden.first_difference(&[point(100, 7)]), Some(200), "hasil kurang panjang");
    assert_eq!(golden.first_difference(&[]), Some(100), "tidak ada hasil");
    // Replay tanpa catatan hash tidak boleh dianggap lolos.
    assert_eq!(replay(vec![]).first_difference(&[]), Some(0));
}
