use super::*;
use kala_data::{
    ArtPack, BuildingKind, BuildingView, Code, Deposit, FOG_ROAD, GameData, Lineup, MarkView, SnapshotHeader,
    SnapshotWriter, Terrain,
};
use std::sync::OnceLock;

fn read(file: &str) -> Result<String, kala_artgen::ArtError> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/art/");
    Ok(std::fs::read_to_string(format!("{folder}{file}")).unwrap())
}

fn looks() -> Looks {
    static ART: OnceLock<ArtPack> = OnceLock::new();
    let data = GameData::shipped();
    let art = ART.get_or_init(|| kala_artgen::load(read).unwrap().build(&data).unwrap());
    Looks::new(&data, art, &Lineup::GENERIC).unwrap()
}

/// Kursi pertama Indonesia, kedua Mongolia, sisanya bangsa umum.
fn nations() -> (GameData, ArtPack, Lineup) {
    let lineup = Lineup::new(&["IDN", "MNG"].map(|code| Code::new(code).unwrap()));
    let data = GameData::shipped().joined(&lineup);
    let recipes = kala_artgen::load(read).unwrap();
    let mut art = recipes.build(&GameData::shipped()).unwrap();
    for nation in &data.nations {
        let kit = format!("kits/{}.ron", nation.kit);
        let kit = kala_artgen::load_kit(&kit, &read(&kit).unwrap()).unwrap();
        let own = format!("nations/{}.ron", nation.code);
        let own = kala_artgen::load_nation(&own, &read(&own).unwrap()).unwrap();
        art.join(recipes.build_kit(&nation.kit, &kit).unwrap());
        art.join(recipes.build_nation(nation, &kit, &own).unwrap());
    }
    (data, art, lineup)
}

struct Stage {
    scene: Scene,
    ground: Ground,
    camera: Camera,
    frame: Frame,
}

impl Stage {
    fn new() -> Self {
        Self::with(looks())
    }

    fn with(looks: Looks) -> Self {
        let mut camera = Camera::new(128);
        camera.resize(1600.0, 900.0);
        camera.look_at(20.0, 20.0);
        let ground = Ground::new(&looks, 128, &[0; 128 * 128], &[0; 128 * 128]);
        Self { scene: Scene::new(looks), ground, camera, frame: Frame::default() }
    }

    fn send(&mut self, now: f64, units: &[UnitView], buildings: &[BuildingView], events: &[[u32; 5]]) {
        self.send_with(now, units, buildings, events, &[]);
    }

    fn send_with(&mut self, now: f64, units: &[UnitView], buildings: &[BuildingView], events: &[[u32; 5]], fog: &[u8]) {
        let mut out = Vec::new();
        let mut writer = SnapshotWriter::begin(&mut out, SnapshotHeader::default());
        units.iter().for_each(|unit| writer.unit(unit));
        buildings.iter().for_each(|building| writer.building(building));
        events.iter().for_each(|event| writer.event(*event));
        writer.finish(fog.iter().copied());
        self.scene.receive(&out, now, &mut self.ground).unwrap();
    }

    fn send_marks(&mut self, now: f64, marks: &[MarkView]) {
        let mut out = Vec::new();
        let mut writer = SnapshotWriter::begin(&mut out, SnapshotHeader::default());
        marks.iter().for_each(|mark| writer.mark(mark));
        writer.finish(std::iter::empty());
        self.scene.receive(&out, now, &mut self.ground).unwrap();
    }

    fn draw(&mut self, now: f64, elapsed: f32) {
        self.scene.build(now, elapsed, &self.camera, &mut self.ground, &mut self.frame);
    }

    /// Daftar benda untuk unit jenis pertama.
    fn list(&self) -> &[f32] {
        &self.frame.models[self.scene.looks.unit(0).unwrap().model]
    }

    fn drawn_x(&mut self, now: f64) -> f32 {
        self.draw(now, 0.016);
        assert_eq!(self.list().len(), INSTANCE_FLOATS);
        self.list()[0]
    }
}

fn unit(id: EntityId, x: i32, y: i32) -> UnitView {
    UnitView { id: id.0, x: x * TILE, y: y * TILE, hp: 255, face: [127, 0], ..UnitView::default() }
}

#[test]
fn kep_4_motion_is_smooth_between_ticks() {
    let (id, mut stage) = (EntityId::new(3, 0), Stage::new());
    stage.send(0.0, &[unit(id, 10, 20)], &[], &[]);
    assert_eq!(stage.drawn_x(0.0), 10.0);
    stage.send(100.0, &[unit(id, 12, 20)], &[], &[]);
    assert_eq!(stage.drawn_x(100.0), 10.0);
    assert_eq!(stage.drawn_x(150.0), 11.0);
    assert_eq!(stage.drawn_x(200.0), 12.0);
    assert_eq!(stage.drawn_x(900.0), 12.0, "berhenti di posisi terakhir kalau snapshot terlambat");
}

#[test]
fn kep_4_late_snapshot_continues_from_the_drawn_position() {
    let (id, mut stage) = (EntityId::new(0, 0), Stage::new());
    stage.send(0.0, &[unit(id, 10, 20)], &[], &[]);
    stage.send(100.0, &[unit(id, 12, 20)], &[], &[]);
    assert_eq!(stage.drawn_x(150.0), 11.0);
    stage.send(150.0, &[unit(id, 14, 20)], &[], &[]);
    assert_eq!(stage.drawn_x(150.0), 11.0);
}

#[test]
fn tek_6_reused_slot_does_not_slide_from_the_old_unit() {
    let mut stage = Stage::new();
    stage.send(0.0, &[unit(EntityId::new(0, 0), 10, 20)], &[], &[]);
    stage.send(100.0, &[unit(EntityId::new(0, 1), 25, 20)], &[], &[]);
    assert_eq!(stage.drawn_x(100.0), 25.0);
}

#[test]
fn tek_14_units_outside_the_view_are_not_drawn() {
    let mut stage = Stage::new();
    stage.send(0.0, &[unit(EntityId::new(0, 0), 120, 120)], &[], &[]);
    stage.draw(0.0, 0.016);
    assert!(stage.list().is_empty());
}

#[test]
fn seni_8_far_zoom_uses_flat_pictures() {
    let mut stage = Stage::new();
    stage.send(0.0, &[unit(EntityId::new(0, 0), 20, 20)], &[], &[]);
    stage.draw(0.0, 0.016);
    assert_eq!((stage.frame.level, stage.frame.sprites.len()), (0, 0));
    stage.camera.zoom(1.4, 800.0, 450.0);
    stage.draw(0.0, 0.016);
    assert_eq!((stage.frame.level, stage.frame.sprites.len()), (1, 0));
    stage.camera.zoom(100.0, 800.0, 450.0);
    stage.draw(0.0, 0.016);
    assert_eq!(stage.frame.sprites.len(), SPRITE_FLOATS);
    assert!(stage.list().is_empty());
}

#[test]
fn seni_7_swing_lands_when_the_simulation_hits() {
    let (id, mut stage) = (EntityId::new(0, 0), Stage::new());
    let fighting = |phase| UnitView { clip: Clip::Melee as u8, phase, ..unit(id, 20, 20) };
    stage.send(0.0, &[fighting(200)], &[], &[]);
    stage.draw(1000.0, 1.0);
    // Pukulan baru: fase kembali ke 0, dan animasinya maju ke awal klip, bukan mundur.
    stage.send(1000.0, &[fighting(0)], &[], &[]);
    stage.draw(1100.0, 0.1);
    let look = *stage.scene.looks.unit(0).unwrap();
    let first = stage.scene.looks.skeletons[look.skeleton].clips[Clip::Melee as usize].first;
    assert_eq!(stage.list()[8], f32::from(first));
}

#[test]
fn tmp_9_fallen_unit_lies_down_then_fades_away() {
    let mut stage = Stage::new();
    let look = u32::from_le_bytes([0, 1, 127, 0]);
    let at = (20 * TILE).cast_unsigned();
    stage.send(0.0, &[], &[], &[[event::FELL.into(), at, at, look, 0]]);
    stage.draw(0.0, 0.5);
    assert_eq!(stage.list().len(), INSTANCE_FLOATS);
    assert_eq!(stage.list()[11].fract(), 0.0);
    stage.draw(0.0, 3.4);
    assert!(stage.list()[11].fract() > 0.0, "mulai memudar");
    stage.draw(0.0, 1.0);
    assert!(stage.list().is_empty());
}

#[test]
fn ui_3_picking_prefers_units_and_soldiers() {
    let mut stage = Stage::new();
    let kind = |id: &str| GameData::shipped().units.iter().position(|unit| unit.id == id).unwrap() as u8;
    let (worker, soldier) = (EntityId::new(0, 0), EntityId::new(1, 0));
    let house = BuildingView { id: 1 << 19, x: 24, y: 19, kind: 1, built: 255, hp: 255, ..BuildingView::default() };
    let units = [
        UnitView { kind: kind("worker"), ..unit(worker, 18, 20) },
        UnitView { kind: kind("clubman"), ..unit(soldier, 21, 20) },
        UnitView { kind: kind("clubman"), owner: 1, ..unit(EntityId::new(2, 0), 21, 21) },
    ];
    stage.send(0.0, &units, &[house], &[]);
    stage.draw(0.0, 0.016);
    let (scene, camera) = (&stage.scene, &stage.camera);
    let [x, y] = camera.project([21.0, 0.5, 20.0]).unwrap();
    assert_eq!(scene.pick(camera, x, y), Some(soldier.0));
    let [x, y] = camera.project([18.0, 0.5, 20.0]).unwrap();
    assert_eq!(scene.pick(camera, x, y), Some(0), "pekerja pertama bernomor 0, dan ia tetap bisa dipilih");
    let [x, y] = camera.project([25.0, 0.3, 20.0]).unwrap();
    assert_eq!(scene.pick(camera, x, y), Some(house.id));
    assert_eq!(scene.pick(camera, 5.0, 5.0), None);
    assert_eq!(scene.pick_box(camera, 0, [1600.0, 900.0], [0.0, 0.0]), [soldier.0]);
    let [x, y] = camera.project([18.0, 0.5, 20.0]).unwrap();
    assert_eq!(scene.pick_box(camera, 0, [x - 20.0, y - 20.0], [x + 20.0, y + 20.0]), [worker.0]);
    assert_eq!(scene.army(1).len(), 1);
}

/// Pemain memulai dengan enam pekerja dan satu pengintai. Kotak pilih harus mengambil pekerjanya.
#[test]
fn ui_3_a_scout_does_not_push_workers_out_of_the_box() {
    let mut stage = Stage::new();
    let kind = |id: &str| GameData::shipped().units.iter().position(|unit| unit.id == id).unwrap() as u8;
    let ids = [0, 1, 2].map(|slot| EntityId::new(slot, 0));
    let everything = |stage: &Stage| stage.scene.pick_box(&stage.camera, 0, [0.0, 0.0], [1600.0, 900.0]);
    let mut units = vec![
        UnitView { kind: kind("worker"), ..unit(ids[0], 18, 20) },
        UnitView { kind: kind("scout"), ..unit(ids[1], 20, 20) },
    ];
    stage.send(0.0, &units, &[], &[]);
    stage.draw(0.0, 0.016);
    assert_eq!(everything(&stage), [ids[0].0]);
    units.push(UnitView { kind: kind("clubman"), ..unit(ids[2], 21, 20) });
    stage.send(100.0, &units, &[], &[]);
    stage.draw(200.0, 0.016);
    assert_eq!(everything(&stage), [ids[1].0, ids[2].0], "pendukung ikut bersama petarung");
}

#[test]
fn peta_exhausted_deposit_disappears() {
    let mut stage = Stage::new();
    let mut deposits = [0; 128 * 128];
    deposits[20 * 128 + 20] = 2;
    stage.ground = Ground::new(&stage.scene.looks, 128, &[0; 128 * 128], &deposits);
    let trees = |stage: &Stage| {
        let models = stage.scene.looks.props.trees;
        models.iter().map(|model| stage.frame.models[*model].len()).sum::<usize>()
    };
    stage.send(0.0, &[], &[], &[]);
    stage.draw(0.0, 0.016);
    assert_eq!(trees(&stage), INSTANCE_FLOATS);
    stage.send(100.0, &[], &[], &[[event::GROUND.into(), 20 * 128 + 20, 0, 0, 0]]);
    stage.draw(100.0, 0.016);
    assert_eq!(trees(&stage), 0);
}

#[test]
fn tek_18_a_jump_forgets_what_the_old_view_knew() {
    let mut stage = Stage::new();
    let id = EntityId::new(0, 0);
    let cells = 128 * 128;
    stage.send_with(0.0, &[unit(id, 10, 20)], &[], &[], &vec![2 | FOG_ROAD; cells]);
    stage.draw(0.0, 0.016);
    let mut deposits = vec![0; cells];
    deposits[20 * 128 + 20] = 2;
    stage.ground.restore(&[0; 128 * 128], &deposits);
    stage.scene.forget(&mut stage.ground);
    // Dilihat dari kursi lain: unitnya jauh dari tempat lamanya, dan sebagian besar peta belum dikenal.
    let mut fog = vec![0; cells];
    fog[20 * 128 + 20] = 1;
    stage.send_with(100.0, &[unit(id, 30, 20)], &[], &[], &fog);
    assert_eq!(stage.drawn_x(100.0), 30.0, "tidak meluncur dari tempat lamanya");
    assert!(stage.frame.fog_changed, "kabut barunya dikirim ke GPU");
    assert!(stage.ground.fog()[0] < stage.ground.fog()[20 * 128 + 20], "kabutnya langsung berganti");
    assert!(!stage.ground.has_road(20 * 128 + 20), "jalan dari kursi lama tidak diingat");
    let trees = stage.scene.looks.props.trees;
    assert_eq!(trees.iter().map(|model| stage.frame.models[*model].len()).sum::<usize>(), INSTANCE_FLOATS);
}

#[test]
fn seni_8_levels_share_one_buffer_without_a_base_vertex() {
    let mesh = |points: usize, indices: &[u16]| kala_data::MeshArt {
        vertices: vec![0; points * kala_data::VERTEX_BYTES],
        indices: indices.to_vec(),
    };
    let (vertices, indices, levels) = crate::look::join_levels(&[mesh(4, &[0, 1, 3]), mesh(3, &[0, 2, 1])]);
    assert_eq!(vertices.len(), 7 * kala_data::VERTEX_BYTES);
    assert_eq!(indices, [0, 1, 3, 4, 6, 5]);
    assert_eq!(levels, [(0, 3), (3, 3)]);
}

fn building(id: u32, kind: BuildingKind, x: u8, y: u8, age: u8) -> BuildingView {
    BuildingView { id, x, y, kind: kind as u8, age, built: 255, hp: 255, ..BuildingView::default() }
}

/// Bangunan memakai rupa zaman pemiliknya, dan hanya empat kali berganti (`ZMN-3`).
#[test]
fn zmn_3_buildings_look_like_their_owners_age() {
    let mut stage = Stage::new();
    let mut seen = Vec::new();
    for age in 1..=10 {
        stage.send(0.0, &[], &[building(1, BuildingKind::House, 20, 20, age)], &[]);
        stage.draw(0.0, 0.016);
        let look = &stage.scene.looks.buildings[BuildingKind::House as usize];
        let shown = look.styles.iter().position(|(model, _)| !stage.frame.models[*model].is_empty());
        seen.push(shown.expect("rumah tampak"));
    }
    assert_eq!(seen, [0, 0, 0, 1, 1, 1, 2, 2, 3, 3]);
}

/// Ruas rel menghadap ke tetangganya, dan belokan digambar dua arah (`EKO-22`).
#[test]
fn eko_22_rails_turn_towards_their_neighbours() {
    let mut stage = Stage::new();
    let rail = |id, x, y| building(id, BuildingKind::Rail, x, y, 7);
    let (model, _) = stage.scene.looks.building(0, BuildingKind::Rail as u8, 7, false).expect("ada rupanya");
    let mut yaws = |list: &[BuildingView]| {
        stage.send(0.0, &[], list, &[]);
        stage.draw(0.0, 0.016);
        stage.frame.models[model].len() / INSTANCE_FLOATS
    };
    assert_eq!(yaws(&[rail(1, 20, 20)]), 1);
    assert_eq!(yaws(&[rail(1, 20, 20), rail(2, 21, 20)]), 2);
    // Belokan: ruas sudut tergambar dua kali.
    assert_eq!(yaws(&[rail(1, 20, 20), rail(2, 21, 20), rail(3, 21, 21)]), 4);
    // Stasiun juga menyambung, bangunan lain tidak.
    assert_eq!(yaws(&[rail(1, 20, 20), rail(2, 21, 20), building(3, BuildingKind::Station, 20, 21, 7)]), 4);
    assert_eq!(yaws(&[rail(1, 20, 20), rail(2, 21, 20), building(3, BuildingKind::Hospital, 20, 21, 7)]), 2);
}

fn plane(stage: &Stage, id: &str) -> (u8, UnitLook) {
    let kind = GameData::shipped().unit_index(id).expect("unitnya ada");
    (kind, *stage.scene.looks.unit(kind).expect("ada rupanya"))
}

/// Pesawat tampak di atas unit darat, dan yang menunggu berputar di sekitar tempatnya (`TMP-3`).
#[test]
fn tmp_3_waiting_aircraft_circle_above_their_place() {
    let mut stage = Stage::new();
    let (kind, look) = plane(&stage, "fighter");
    let id = EntityId::new(0, 0);
    let fighter = UnitView { kind, ..unit(id, 20, 20) };
    let mut seen = Vec::new();
    for step in 0..80 {
        let now = f64::from(step) * 100.0;
        stage.send(now, &[fighter], &[], &[]);
        stage.draw(now + 100.0, 0.1);
        let list = &stage.frame.models[look.model];
        assert_eq!(list[1], look.altitude);
        seen.push([list[0], list[2]]);
    }
    let away = |at: &[f32; 2]| (at[0] - 20.0).hypot(at[1] - 20.0);
    assert!(seen.iter().all(|at| away(at) <= look.orbit + 0.01));
    assert!(seen[40..].iter().all(|at| away(at) > look.orbit * 0.9), "berputar penuh");
    let sides = [seen[40..].iter().any(|at| at[0] < 19.0), seen[40..].iter().any(|at| at[0] > 21.0)];
    assert_eq!(sides, [true; 2]);
    // Klik mengenai pesawatnya, bukan tanah di bawahnya.
    let [x, z] = seen[79];
    let [x, y] = stage.camera.project([x, look.altitude + 0.3, z]).unwrap();
    assert_eq!(stage.scene.pick(&stage.camera, x, y), Some(id.0));
    // Begitu terbang lagi, gambarnya kembali ke tempat menurut simulasi.
    for step in 0..30 {
        let now = 8000.0 + f64::from(step) * 100.0;
        let moving = UnitView { x: fighter.x + step * 200, ..fighter };
        stage.send(now, &[moving], &[], &[]);
        stage.draw(now + 100.0, 0.1);
        seen.push([stage.frame.models[look.model][0], moving.x as f32 / TILE as f32]);
    }
    let [drawn, wanted] = seen[109];
    assert!((drawn - wanted).abs() < 0.1, "{drawn} dan {wanted}");
}

#[test]
fn tmp_3_shots_and_wrecks_come_from_the_sky() {
    let mut stage = Stage::new();
    let (kind, look) = plane(&stage, "helicopter");
    let id = EntityId::new(0, 0);
    let at = |x: i32| (x * TILE).cast_unsigned();
    let shot = u32::from(event::SHOT) | (Missile::Bullet as u32) << 8;
    let bullets = stage.scene.looks.props.missiles[Missile::Bullet as usize];
    let flyer = UnitView { kind, ..unit(id, 20, 20) };
    // Dari pesawat ke darat: bit ke-16.
    stage.send(0.0, &[flyer], &[], &[[shot | 1 << 16, at(20), at(20), at(24), at(20)]]);
    stage.draw(0.0, 0.001);
    assert!(stage.frame.models[bullets][1] > look.altitude);
    stage.draw(0.0, 0.08);
    assert!(stage.frame.models[bullets][1] < 1.5);
    // Yang tertembak jatuh, bukan rebah di udara.
    let fell = u32::from_le_bytes([kind, 1, 127, 0]);
    stage.send(100.0, &[], &[], &[[event::FELL.into(), at(20), at(20), fell, 0]]);
    stage.draw(100.0, 0.05);
    assert!(stage.frame.models[look.model][1] > look.altitude * 0.9);
    stage.draw(100.0, 2.0);
    assert_eq!(stage.frame.models[look.model][1], 0.0);
}

#[test]
fn tmp_3_bombs_explode_where_they_land() {
    let mut stage = Stage::new();
    let blast = stage.scene.looks.props.blast;
    let at = |x: i32| (x * TILE).cast_unsigned();
    let mut size = |missile: Missile| {
        let shot = u32::from(event::SHOT) | (missile as u32) << 8;
        stage.send(0.0, &[], &[], &[[shot, at(20), at(20), at(24), at(20)]]);
        stage.draw(0.0, 0.01);
        assert!(stage.frame.models[blast].is_empty(), "belum sampai");
        // Sampai, lalu membesar.
        stage.draw(0.0, 2.0);
        stage.draw(0.0, 0.1);
        let seen = stage.frame.models[blast].clone();
        // Sebentar kemudian padam.
        stage.draw(0.0, 1.0);
        assert!(stage.frame.models[blast].is_empty(), "tidak padam");
        seen
    };
    let bomb = size(Missile::Bomb);
    assert_eq!((bomb[0], bomb[2]), (24.0, 20.0));
    assert!(size(Missile::Shell).len() == INSTANCE_FLOATS && size(Missile::Rocket).len() == INSTANCE_FLOATS);
    assert!(size(Missile::Bullet).is_empty() && size(Missile::Arrow).is_empty());
}

#[test]
fn tmp_10_paratroopers_float_down() {
    let mut stage = Stage::new();
    let id = EntityId::new(0, 0);
    let chute = stage.scene.looks.props.parachute;
    stage.send(0.0, &[unit(id, 20, 20)], &[], &[[event::DROPPED.into(), id.0, 0, 0, 0]]);
    stage.draw(0.0, 0.1);
    assert_eq!(stage.frame.models[chute].len(), INSTANCE_FLOATS);
    let high = stage.list()[1];
    stage.draw(0.0, 0.7);
    assert!(stage.list()[1] < high && stage.list()[1] > 1.0);
    stage.draw(0.0, 0.9);
    assert!(stage.frame.models[chute].is_empty());
    assert_eq!(stage.list()[1], 0.0);
}

/// Pohonnya mengikuti iklim peta: palem di gurun, pinus bersalju di utara.
#[test]
fn peta_2_trees_follow_the_climate() {
    let mut stage = Stage::new();
    let props = stage.scene.looks.props;
    let mut deposits = vec![0; 128 * 128];
    deposits[20 * 128 + 20] = Deposit::Forest as u8 + 1;
    for (terrain, tree) in [(Terrain::Desert, props.palm), (Terrain::Snow, props.snowy)] {
        let mut land = vec![terrain as u8; 128 * 128];
        land[20 * 128 + 20] = Terrain::Forest as u8;
        stage.ground = Ground::new(&stage.scene.looks, 128, &land, &deposits);
        stage.draw(0.0, 0.0);
        assert_eq!(stage.frame.models[tree].len(), INSTANCE_FLOATS, "{terrain:?}");
        assert!(props.trees.iter().all(|model| stage.frame.models[*model].is_empty()));
    }
}

/// Air yang dikeringkan langsung tampak sebagai daratan, juga setelah ada tick yang dilompati (`Polder`).
#[test]
fn bgs_19_land_won_from_the_sea_is_drawn_at_once() {
    let mut stage = Stage::new();
    let (sea, grass) = (Terrain::Shallow as u8, Terrain::Grass as u8);
    stage.ground = Ground::new(&stage.scene.looks, 128, &[sea; 128 * 128], &[0; 128 * 128]);
    let water = |stage: &Stage| stage.ground.texture().chunks(4).filter(|pixel| pixel[3] == 255).count();
    stage.send(0.0, &[], &[], &[]);
    stage.draw(0.0, 0.016);
    assert!(!stage.frame.land_changed);
    stage.send(100.0, &[], &[], &[[event::GROUND.into(), 5, u32::from(grass) + 1, 0, 0]]);
    stage.draw(100.0, 0.016);
    assert!(stage.frame.land_changed, "medannya dikirim lagi ke GPU");
    assert_eq!(water(&stage), 128 * 128 - 1);
    stage.draw(116.0, 0.016);
    assert!(!stage.frame.land_changed, "hanya sekali");

    let mut land = vec![sea; 128 * 128];
    land[..9].fill(grass);
    stage.ground.restore(&land, &[0; 128 * 128]);
    stage.draw(132.0, 0.016);
    assert!(stage.frame.land_changed);
    assert_eq!(water(&stage), 128 * 128 - 9);

    // Hutan yang habis ditebang menjadi padang rumput di simulasi, tetapi lantainya tidak berganti warna.
    stage.ground = Ground::new(&stage.scene.looks, 128, &[Terrain::Forest as u8; 128 * 128], &[2; 128 * 128]);
    let floor = stage.ground.texture();
    stage.send(200.0, &[], &[], &[[event::GROUND.into(), 5, u32::from(grass) + 1, 0, 0]]);
    assert_eq!(stage.ground.texture(), floor);
}

/// Rantai sungai digambar satu potong per petak, dari tepi ke tepi, ke arah mana pun (`RiverChain`).
#[test]
fn bgs_19_a_river_chain_spans_the_water_from_bank_to_bank() {
    let mut stage = Stage::new();
    let chain = stage.scene.looks.props.chain;
    for (way, cells) in
        [([127, 0], [(18, 20), (19, 20), (20, 20), (21, 20)]), ([0, -127], [(20, 18), (20, 19), (20, 20), (20, 21)])]
    {
        let middle = |axis: usize| {
            let [first, last] = [cells[0], cells[3]].map(|cell| [cell.0, cell.1][axis]);
            (first + last + 1) * TILE / 2
        };
        let mark =
            MarkView { x: middle(0), y: middle(1), what: mark::CHAIN, kind: 4, face: way, ..MarkView::default() };
        stage.send_marks(0.0, &[mark]);
        stage.draw(0.0, 0.016);
        let links = stage.frame.models[chain].chunks(INSTANCE_FLOATS);
        let mut at: Vec<(i32, i32)> = links.map(|item| (item[0].floor() as i32, item[2].floor() as i32)).collect();
        at.sort_unstable();
        assert_eq!(at, cells);
    }
    stage.send_marks(100.0, &[]);
    stage.draw(100.0, 0.016);
    assert!(stage.frame.models[chain].is_empty(), "hilang bersama bentengnya");
}

/// Jalan muncul di petaknya, tetap diingat di balik kabut, dan tertutup bangunan di atasnya (`AutoRoads`).
#[test]
fn bgs_19_roads_are_paved_remembered_and_covered_by_buildings() {
    let mut stage = Stage::new();
    let road = stage.scene.looks.props.road;
    let paved = |stage: &mut Stage, now: f64| {
        stage.draw(now, 0.016);
        let mut at: Vec<(i32, i32)> =
            stage.frame.models[road].chunks(INSTANCE_FLOATS).map(|item| (item[0] as i32, item[2] as i32)).collect();
        at.sort_unstable();
        at
    };
    let mut fog = vec![2_u8; 128 * 128];
    stage.send_with(0.0, &[], &[], &[], &fog);
    assert!(paved(&mut stage, 0.0).is_empty());
    for x in 18..23 {
        fog[20 * 128 + x] |= FOG_ROAD;
    }
    stage.send_with(100.0, &[], &[], &[], &fog);
    assert_eq!(paved(&mut stage, 100.0), [(18, 20), (19, 20), (20, 20), (21, 20), (22, 20)]);
    // Petak yang tidak lagi terlihat tidak memberi kabar baru, jadi jalannya tetap tergambar.
    stage.send_with(200.0, &[], &[], &[], &vec![1; 128 * 128]);
    assert_eq!(paved(&mut stage, 200.0).len(), 5);
    let hut = BuildingView { x: 18, y: 19, kind: BuildingKind::House as u8, built: 255, ..BuildingView::default() };
    stage.send_with(300.0, &[], &[hut], &[], &[]);
    assert!(!paved(&mut stage, 300.0).contains(&(18, 20)));
    // Terlihat lagi, dan jalannya memang sudah tidak ada.
    stage.send_with(400.0, &[], &[], &[], &vec![2; 128 * 128]);
    assert!(paved(&mut stage, 400.0).is_empty());
}

#[test]
fn seni_8_buildings_hide_the_rocks_under_them() {
    let mut stage = Stage::new();
    stage.ground = Ground::new(&stage.scene.looks, 128, &[Terrain::Mountain as u8; 128 * 128], &[0; 128 * 128]);
    let props = stage.scene.looks.props;
    let under = |stage: &Stage| {
        let rocks = [props.rock, props.crag].into_iter().flat_map(|model| {
            stage.frame.models[model].chunks(INSTANCE_FLOATS).map(|item| [item[0], item[2]]).collect::<Vec<_>>()
        });
        rocks.filter(|[x, y]| (18.0..22.0).contains(x) && (18.0..22.0).contains(y)).count()
    };
    stage.send(0.0, &[], &[], &[]);
    stage.draw(0.0, 0.016);
    assert!(under(&stage) > 0);
    let town =
        BuildingView { x: 18, y: 18, kind: BuildingKind::TownCenter as u8, built: 255, ..BuildingView::default() };
    stage.send(100.0, &[], &[town], &[]);
    stage.draw(100.0, 0.016);
    assert_eq!(under(&stage), 0);
}

/// Bangunan memakai gaya bangsa pendirinya, warna dan bendera pemiliknya, dan objek khas berdiri di samping
/// kota tertua (`BGS-7`, `BGS-9`, `BGS-16`, `BGS-17`).
#[test]
fn bgs_16_bgs_17_buildings_show_who_founded_and_who_owns_them() {
    let (data, art, lineup) = nations();
    let mut stage = Stage::with(Looks::new(&data, &art, &lineup).unwrap());
    let mut shown = |buildings: &[BuildingView], events: &[[u32; 5]]| {
        stage.send(0.0, &[], buildings, events);
        stage.draw(0.0, 0.016);
        let drawn = art.models.iter().zip(&stage.frame.models).filter(|(_, list)| !list.is_empty());
        let named = drawn.filter(|(model, _)| !model.id.starts_with("prop-"));
        named.map(|(model, list)| (model.id.clone(), list.clone())).collect::<Vec<_>>()
    };
    let names = |shown: &[(String, Vec<f32>)]| shown.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>();
    let owned = |kind, age, founder, owner| BuildingView { founder, owner, ..building(1, kind, 20, 20, age) };
    // Zaman 5: gaya kedua di kedua kit. Kursi ketiga memakai gaya umum.
    let house = |founder| names(&shown(&[owned(BuildingKind::House, 5, founder, founder)], &[]));
    assert_eq!(
        [0, 1, 2].map(house),
        [["nusantara/building-house-2"], ["steppe/building-house-2"], ["building-house-2"]]
    );

    // Yang direbut tetap bergaya pendirinya, dengan warna pemilik barunya.
    let taken = shown(&[owned(BuildingKind::House, 5, 0, 1)], &[]);
    assert_eq!(names(&taken), ["nusantara/building-house-2"]);
    let blue = |look: &kala_data::PlayerLook| crate::look::linear(look.colour);
    assert_eq!(taken[0].1[12..15], blue(&art.players[1]));

    // Landmark dan bangunan pengganti.
    let of = |shown: Vec<(String, Vec<f32>)>, prefix: &str| {
        shown.iter().filter(|(name, _)| name.starts_with(prefix)).count()
    };
    assert_eq!(names(&shown(&[owned(BuildingKind::Landmark, 5, 0, 0)], &[])), ["idn_borobudur"]);
    assert_eq!(of(shown(&[owned(BuildingKind::TownCenter, 5, 1, 1)], &[]), "mng_kota_ger"), 1);

    // Bendera negara menutupi panji sejak zaman 8, menurut pemiliknya. Bangsa umum tetap berpanji pola.
    let mut flags = |age, owner| of(shown(&[owned(BuildingKind::TownCenter, age, 1, owner)], &[]), "flag-");
    assert_eq!([flags(7, 0), flags(8, 0), flags(8, 2)], [0, 1, 0]);
    let both = shown(&[owned(BuildingKind::TownCenter, 8, 1, 0)], &[]);
    let flag = both.iter().find(|(name, _)| name == "flag-IDN").expect("bendera pemiliknya");
    let city = art
        .models
        .iter()
        .find(|model| {
            model.id
                == both.iter().map(|(name, _)| name).find(|name| name.starts_with("mng_kota_ger")).unwrap().as_str()
        })
        .unwrap();
    assert_eq!(flag.1.len(), city.flags.len() * INSTANCE_FLOATS);
    assert!((flag.1[1] - f32::from(city.flags[0][1]) / 1000.0).abs() < 1e-4);

    // Objek khas: satu bit per objek, berdiri di luar tapak kotanya.
    let with = BuildingView { heirlooms: 0b101, ..owned(BuildingKind::TownCenter, 5, 0, 0) };
    let near = shown(&[with], &[]);
    let goods = &data.nations[0].goods;
    let stands: Vec<bool> = goods.iter().map(|good| near.iter().any(|(name, _)| *name == good.id)).collect();
    assert_eq!(stands, [true, false, true]);
    for (_, list) in near.iter().filter(|(name, _)| goods.iter().any(|good| good.id == *name)) {
        assert!((list[0] - 22.0).abs().max((list[2] - 22.0).abs()) > 2.0, "berdiri di dalam bangunan");
    }

    // Reruntuhan memakai gaya pendirinya.
    let at = 20 * TILE as u32;
    let fell = [event::COLLAPSE.into(), at, at, u32::from_le_bytes([BuildingKind::House as u8, 1, 0, 0]), 5];
    assert_eq!(names(&shown(&[], &[fell])), ["nusantara/building-house-2"]);
}

#[test]
fn ui_3_a_tap_sends_workers_only_where_hands_are_needed() {
    let mut stage = Stage::new();
    let site = |slot: u32, kind: BuildingKind| BuildingView {
        id: (1 << 19) + slot,
        x: 10 + slot as u8 * 5,
        y: 19,
        kind: kind as u8,
        built: 255,
        hp: 255,
        ..BuildingView::default()
    };
    let sites = [
        site(0, BuildingKind::TownCenter),
        site(1, BuildingKind::Farm),
        BuildingView { hp: 200, ..site(2, BuildingKind::Barracks) },
        BuildingView { built: 80, ..site(3, BuildingKind::Barracks) },
        site(4, BuildingKind::Barracks),
        site(5, BuildingKind::Station),
    ];
    stage.send(0.0, &[unit(EntityId::new(0, 0), 5, 5)], &sites, &[]);
    let needy = sites.map(|site| stage.scene.takes_workers(site.id));
    assert_eq!(
        needy,
        [false, true, true, true, false, true],
        "utuh dan bukan tempat kerja atau kereta berarti dipilih"
    );
    assert!(!stage.scene.takes_workers(0), "unit");
}
