use kala_data::{
    BuildingView, Checkpoint, Command, EntityId, MarkView, Replay, Scenario, Snapshot, SnapshotError, SnapshotHeader,
    SnapshotWriter, UnitView, building_state, event, mark, unit_state,
};

const UNIT: UnitView = UnitView {
    id: 9,
    x: 1024,
    y: -3,
    kind: 4,
    owner: 3,
    face: [127, -127],
    clip: 2,
    hp: 200,
    rank: 3,
    phase: 77,
    state: unit_state::DOWN,
};
const MARK: MarkView =
    MarkView { x: -5, y: 2048, what: mark::TRACE, kind: 8, owner: 2, radius: 6, face: [-127, 3], part: 99 };
const BUILDING: BuildingView = BuildingView {
    id: 1 << 19,
    x: 7,
    y: 250,
    kind: 3,
    owner: 1,
    built: 255,
    hp: 9,
    capture: 5,
    age: 2,
    founder: 6,
    heirlooms: 5,
    plain: true,
    state: building_state::OFF,
};

fn sample_snapshot(fog: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let header = SnapshotHeader { tick: 7, hash: 0x0123_4567_89ab_cdef, winner: 2, ..SnapshotHeader::default() };
    let mut writer = SnapshotWriter::begin(&mut out, header);
    writer.unit(&UNIT);
    writer.unit(&UnitView { id: 5, ..UNIT });
    writer.building(&BUILDING);
    writer.event([event::SHOT.into(), 1, 2, 3, 4]);
    writer.mark(&MARK);
    writer.finish(fog.iter().copied());
    out
}

#[test]
fn tek_3_snapshot_layout_has_fixed_width() {
    let bytes = sample_snapshot(&[1, 2, 3, 4]);
    // Kepala 12 kata, unit 5, bangunan 4, kejadian 5, tanda 4, lalu kabut. Sama di mesin 32 dan 64 bit.
    assert_eq!(bytes.len(), (12 + 2 * 5 + 4 + 5 + 4) * 4 + 4);
    assert_eq!(&bytes[..4], b"KALA");
    assert_eq!(&bytes[8..12], &7u32.to_le_bytes());
}

#[test]
fn tek_3_snapshot_round_trip() {
    let mut snapshot = Snapshot::default();
    snapshot.read(&sample_snapshot(&[1, 2, 0, 1])).unwrap();
    assert_eq!((snapshot.header.hash, snapshot.header.winner), (0x0123_4567_89ab_cdef, 2));
    assert_eq!(snapshot.units, [UNIT, UnitView { id: 5, ..UNIT }]);
    assert_eq!(snapshot.buildings, [BUILDING]);
    assert_eq!(snapshot.events, [[1, 1, 2, 3, 4]]);
    assert_eq!(snapshot.marks, [MARK]);
    // Kabut dikirim bergiliran, jadi yang lama dipakai sampai ada yang baru.
    snapshot.read(&sample_snapshot(&[])).unwrap();
    assert_eq!(snapshot.fog, [1, 2, 0, 1]);
}

#[test]
fn tek_3_damaged_snapshot_is_an_error_not_a_panic() {
    let bytes = sample_snapshot(&[1; 8]);
    let mut snapshot = Snapshot::default();
    for len in 0..bytes.len() {
        assert!(matches!(snapshot.read(&bytes[..len]), Err(SnapshotError::Truncated { .. })), "panjang {len}");
    }
    let mut wrong = bytes.clone();
    wrong[0] = b'X';
    assert_eq!(snapshot.read(&wrong), Err(SnapshotError::BadMagic));
    let mut wrong = bytes.clone();
    wrong[4] = 99;
    assert_eq!(snapshot.read(&wrong), Err(SnapshotError::BadVersion(99)));
    let mut wrong = bytes;
    wrong[24..28].fill(0xff);
    assert!(matches!(snapshot.read(&wrong), Err(SnapshotError::Truncated { .. })));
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
    let command =
        Command::Move { units: vec![EntityId(1), EntityId(900)], x: -5, y: 70_000, attack: true, queued: false };
    let bytes = command.encode();
    assert_eq!(Command::decode(&bytes).unwrap(), command);
    assert!(Command::decode(&bytes[..bytes.len() - 1]).is_err());
    assert_eq!(Command::from_hex(&command.to_hex()), Some(command));
}

#[test]
fn uji_2_first_difference_never_hides_a_mismatch() {
    let point = |tick, hash| Checkpoint { tick, hash };
    let replay = |checkpoints| Replay {
        name: "uji".into(),
        scenario: Scenario::Crowd { seed: 1, map_size: 64, units: 1 },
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
