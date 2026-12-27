#![allow(clippy::unwrap_used)]
//! Pelajaran singkat (§8.2): bisa diselesaikan hanya dengan mengikuti penunjuknya, dan tidak pernah macet.

use kala_bot::Student;
use kala_data::{BuildingKind, Command, GameData, LessonPanel, Panel, Scenario, TICKS_PER_SECOND, TILE};
use kala_sim::World;

/// Satu pelajaran dan murid yang mengerjakannya, satu tindakan tiap detik.
struct Class {
    world: World,
    student: Student,
}

impl Class {
    fn new(lesson: &str) -> Self {
        let data = GameData::shipped();
        let index = data.lessons.iter().position(|known| known.id == lesson).expect("pelajarannya ada") as u8;
        Self { world: World::new(&data, &Scenario::Lesson { index }), student: Student::default() }
    }

    fn panel(&self) -> Panel {
        self.world.panel(0, &self.student.selected)
    }

    fn lesson(&self) -> LessonPanel {
        self.panel().lesson.expect("ini pelajaran")
    }

    fn give(&mut self, command: Command) {
        let order = self.student.order(&self.world, command);
        self.world.queue(order);
    }

    fn act(&mut self) {
        if let Some(order) = self.student.act(&self.world).unwrap() {
            self.world.queue(order);
        }
    }

    fn wait(&mut self, seconds: u32) {
        (0..seconds * TICKS_PER_SECOND).for_each(|_| self.world.step());
        self.student.selected.retain(|id| self.world.hit_points(*id).is_some());
    }

    /// Mengikuti semua penunjuk sampai langkah ini.
    fn reach(&mut self, step: &str) {
        for _ in 0..600 {
            if self.lesson().key.ends_with(step) {
                return;
            }
            self.act();
            self.wait(1);
        }
        panic!("tidak pernah sampai di {step}");
    }

    /// Unit pemain ini yang jenisnya cocok hilang, misalnya gugur atau tersesat.
    fn lose(&mut self, player: u8, kind: &str) {
        let kind = self.world.data().unit_index(kind).unwrap();
        let units = self.world.ids().into_iter();
        let gone: Vec<_> =
            units.filter(|id| self.world.owner(*id) == Some(player) && self.world.kind_of(*id) == Some(kind)).collect();
        assert!(!gone.is_empty());
        for id in gone {
            self.world.despawn(id);
        }
    }

    /// Satu bangunan jadi di petak kosong pertama dalam kotak ini.
    fn place(&mut self, kind: BuildingKind, corner: (i32, i32), side: i32) {
        let mut spots = (0..side * side).map(|step| (corner.0 + step % side, corner.1 + step / side));
        let built = spots.find_map(|(x, y)| self.world.place_building(0, kind, x, y, true));
        assert!(built.is_some(), "tidak ada tempat untuk {kind:?}");
    }

    /// Mengikuti semua penunjuk sampai pelajarannya selesai. Hasilnya detik yang dibutuhkan.
    fn finish(&mut self, limit: u32) -> u32 {
        for second in 0..limit {
            let lesson = self.lesson();
            assert!(!lesson.lost, "{}: kotanya jatuh", lesson.key);
            assert_ne!(lesson.note, Some("lesson-stuck"), "{}: macet di detik {second}", lesson.key);
            if lesson.finished {
                return second;
            }
            self.act();
            self.wait(1);
        }
        let lesson = self.lesson();
        panic!("belum selesai dalam {limit} detik: {lesson:?}, stok {:?}", self.world.player(0).stock());
    }
}

/// Batas waktunya longgar: yang diuji bisa selesai, tanpa macet dan tanpa kalah.
fn is_finished_by_its_pointers(lesson: &str, limit: u32) {
    let mut class = Class::new(lesson);
    let seconds = class.finish(limit);
    println!("{lesson}: {seconds} detik");
    assert!(seconds >= 45, "{lesson} selesai sendiri dalam {seconds} detik");
    assert!(!class.world.is_over(), "pelajaran tidak punya pemenang");
}

#[test]
fn s8_2_the_economy_lesson_is_finished_by_following_its_pointers() {
    is_finished_by_its_pointers("economy", 360);
}

#[test]
fn s8_2_the_territory_lesson_is_finished_by_following_its_pointers() {
    is_finished_by_its_pointers("territory", 420);
}

#[test]
fn s8_2_the_combat_lesson_is_finished_by_following_its_pointers() {
    is_finished_by_its_pointers("combat", 480);
}

#[test]
fn s8_2_the_ai_lesson_is_finished_by_following_its_pointers() {
    is_finished_by_its_pointers("ai", 360);
}

/// Setiap pelajaran yang ditambah nanti wajib punya test di atas.
#[test]
fn s8_2_there_are_four_lessons() {
    let data = GameData::shipped();
    let ids: Vec<&str> = data.lessons.iter().map(|lesson| lesson.id.as_str()).collect();
    assert_eq!(ids, ["economy", "territory", "combat", "ai"]);
}

#[test]
fn s8_2_one_pointer_at_a_time_follows_the_selection() {
    let mut class = Class::new("economy");
    class.wait(1);
    let lesson = class.lesson();
    assert_eq!((lesson.id.as_str(), lesson.key.as_str()), ("economy", "lesson-economy-hunt"));
    assert_eq!((lesson.step, lesson.steps, lesson.progress), (1, 6, [0, 1]));
    assert!(lesson.pick.is_some() && lesson.press.is_none(), "pekerja dipilih dulu");
    class.act();
    let lesson = class.lesson();
    assert!(lesson.pick.is_none() && lesson.press.is_some() && lesson.place.is_some(), "lalu tombol dan tempatnya");
}

#[test]
fn s8_2_a_lesson_never_stalls_on_an_empty_store() {
    let mut class = Class::new("economy");
    class.wait(1);
    // Murid yang salah belanja: semua kayunya habis untuk Barak di awal.
    let home = class.world.city_center(0).unwrap();
    let units = class.world.idle_workers(0);
    let spent = class.world.player(0).stock();
    let (x, y) = ((home.0 / TILE - 10) as u16, (home.1 / TILE + 6) as u16);
    class.give(Command::Build { units, kind: BuildingKind::Barracks, x, y, queued: false });
    class.wait(1);
    assert!(class.world.player(0).stock() != spent, "Baraknya memang dibangun");
    let seconds = class.finish(500);
    assert!(seconds > 0);
}

#[test]
fn s8_2_a_full_town_is_pointed_to_a_house_first() {
    let mut class = Class::new("combat");
    class.wait(1);
    let (x, y) = class.world.city_center(0).unwrap();
    // Murid yang sudah memenuhi kotanya dengan pengintai sebelum mulai melatih.
    let soldier = class.world.data().unit_index("man-at-arms").unwrap();
    let panel = class.panel();
    let mut left = panel.population_cap - panel.population;
    for step in 0..200 {
        if left > 0 && class.world.spawn(soldier, 0, x + (step % 14 - 7) * TILE, y - (4 + step / 14) * TILE).is_some() {
            left -= 1;
        }
    }
    class.wait(1);
    let lesson = class.lesson();
    assert_eq!((lesson.key.as_str(), lesson.note), ("lesson-combat-spears", Some("lesson-note-house")));
    class.finish(600);
}

/// Murid yang tidak sabar: tiap beberapa detik semua unitnya disuruh berhenti, dan sekali waktu ia memilih
/// yang salah. Penunjuknya harus selalu menemukan jalan kembali.
#[test]
fn s8_2_every_lesson_recovers_from_cancelled_orders() {
    for lesson in &GameData::shipped().lessons {
        let mut class = Class::new(&lesson.id);
        for second in 0..1200 {
            let state = class.lesson();
            assert!(!state.lost, "{}: kotanya jatuh", state.key);
            assert_ne!(state.note, Some("lesson-stuck"), "{}: macet di detik {second}", state.key);
            if state.finished {
                break;
            }
            match second % 47 {
                20 => {
                    let own = class.world.ids().into_iter().filter(|id| class.world.owner(*id) == Some(0));
                    let units = own.collect();
                    class.give(Command::Stop { units });
                }
                30 => class.student.selected.clear(),
                _ => class.act(),
            }
            class.wait(1);
        }
        assert!(class.lesson().finished, "{}: {:?}", lesson.id, class.lesson());
    }
}

#[test]
fn s8_2_losing_the_last_city_ends_the_lesson_not_the_match() {
    let mut class = Class::new("economy");
    class.wait(1);
    class.give(Command::Resign);
    class.wait(1);
    let panel = class.panel();
    let lesson = panel.lesson.unwrap();
    assert!(lesson.lost && !lesson.finished);
    assert!(panel.ending.is_none() && panel.winner.is_none(), "tidak ada layar kalah");
    assert!(lesson.pick.is_none() && lesson.press.is_none() && lesson.place.is_none());
}

#[test]
fn tek_17_a_lesson_continues_after_saving() {
    let mut class = Class::new("economy");
    for _ in 0..40 {
        class.act();
        class.wait(1);
    }
    let lesson = class.lesson();
    assert!(lesson.step > 1 && !lesson.finished && class.world.is_lesson());
    let mut copy = World::load(&GameData::shipped(), &class.world.save()).unwrap();
    assert_eq!(copy.save_info(0).lesson.as_deref(), Some("economy"));
    assert_eq!(copy.panel(0, &class.student.selected), class.panel());
    for _ in 0..200 {
        copy.step();
        class.world.step();
    }
    assert_eq!(copy.state_hash(), class.world.state_hash());
}

#[test]
fn uji_2_the_progress_of_a_lesson_is_part_of_the_hash() {
    let data = GameData::shipped();
    let (mut a, mut b) = (Class::new("economy"), Class::new("economy"));
    a.finish(420);
    while b.world.tick() < a.world.tick() {
        b.wait(1);
    }
    assert_ne!(a.world.state_hash(), b.world.state_hash());
    let plain = World::new(
        &data,
        &Scenario::Match {
            seed: 1,
            size: 0,
            kind: 0,
            players: 2,
            ages: [1, 10],
            nations: kala_data::Lineup::GENERIC,
            crisis: false,
            income: Scenario::EVEN,
            teams: Scenario::FREE,
        },
    );
    assert!(plain.panel(0, &[]).lesson.is_none(), "pertandingan biasa tidak punya pelajaran");
}

/// Otonomi "dibantu" menurunkan kepercayaan. Murid yang lama berlatih tidak boleh terkunci dari proyeknya.
#[test]
fn s8_2_low_trust_does_not_lock_the_final_project() {
    let mut class = Class::new("ai");
    class.reach("project");
    class.world.set_trust(0, 41);
    class.finish(200);
}

/// Lembaga Keamanan mengambil sebagian komputasi, jadi tiga Pusat Data tidak lagi cukup.
#[test]
fn s8_2_a_safety_institute_does_not_lock_the_final_project() {
    let mut class = Class::new("ai");
    class.reach("project");
    let (x, y) = class.world.city_center(0).unwrap();
    class.place(BuildingKind::SafetyInstitute, (x / TILE - 14, y / TILE - 14), 20);
    class.finish(900);
}

#[test]
fn s8_2_the_cyber_strike_always_gets_a_target() {
    for (player, kind) in [(0, "scout"), (1, "autonomous-tank")] {
        let mut class = Class::new("ai");
        class.reach("strike");
        class.lose(player, kind);
        class.finish(300);
    }
}

/// Pasar yang terlalu dekat dengan kota netralnya tidak bisa menjadi pangkal rute (`EKO-10`).
#[test]
fn s8_2_a_market_too_close_to_every_town_is_replaced() {
    let mut class = Class::new("territory");
    class.reach("town");
    class.lose(0, "caravan");
    let markets = class.world.building_ids(0, Some(BuildingKind::Market));
    markets.into_iter().for_each(|market| class.world.hurt_building(market, 1_000_000));
    // Hanya satu kota netral yang tersisa, dan Pasar barunya tepat di sebelahnya.
    let neutral = class.world.player_count();
    let mut towns = class.world.building_ids(neutral, Some(BuildingKind::TownCenter));
    let town = class.world.center_of(towns.pop().unwrap()).unwrap();
    towns.into_iter().for_each(|town| class.world.hurt_building(town, 1_000_000));
    class.wait(1);
    class.place(BuildingKind::Market, (town.0 / TILE - 8, town.1 / TILE - 8), 16);
    assert_eq!(class.lesson().note, None);
    class.finish(900);
}

/// Tanpa satu pun pekerja dan tanpa Pangan, tidak ada yang bisa mengumpulkan apa pun.
#[test]
fn s8_2_losing_every_worker_does_not_end_the_economy_lesson() {
    let mut class = Class::new("economy");
    class.wait(1);
    let worker = class.world.data().unit_index("worker").unwrap();
    let town = class.world.building_ids(0, Some(BuildingKind::TownCenter))[0];
    for _ in 0..8 {
        class.give(Command::Train { building: town, unit: worker });
    }
    class.wait(60);
    class.lose(0, "worker");
    assert!(class.world.player(0).stock()[0] < 50, "Pangannya harus habis: {:?}", class.world.player(0).stock());
    class.finish(600);
}
