#![allow(clippy::unwrap_used)]
//! Pelajaran singkat (§8.2): bisa diselesaikan hanya dengan mengikuti penunjuknya, dan tidak pernah macet.

use kala_data::{
    Command, EntityId, GameData, LessonPanel, Panel, PlayerCommand, PointMode, Scenario, TICKS_PER_SECOND, TILE,
};
use kala_sim::World;

/// Murid yang hanya mengerjakan apa yang ditunjuk, satu tindakan tiap detik, seperti pemain dengan HUD.
struct Student {
    world: World,
    selected: Vec<EntityId>,
    seq: u32,
}

impl Student {
    fn new(lesson: &str) -> Self {
        let data = GameData::shipped();
        let index = data.lessons.iter().position(|known| known.id == lesson).expect("pelajarannya ada") as u8;
        Self { world: World::new(&data, &Scenario::Lesson { index }), selected: Vec::new(), seq: 0 }
    }

    fn panel(&self) -> Panel {
        self.world.panel(0, &self.selected)
    }

    fn lesson(&self) -> LessonPanel {
        self.panel().lesson.expect("ini pelajaran")
    }

    fn give(&mut self, command: Command) {
        self.world.queue(PlayerCommand { tick: self.world.tick() + 1, player: 0, seq: self.seq, command });
        self.seq += 1;
    }

    fn wait(&mut self, seconds: u32) {
        (0..seconds * TICKS_PER_SECOND).for_each(|_| self.world.step());
        self.selected.retain(|id| self.world.hit_points(*id).is_some());
    }

    /// Milik pemain yang paling dekat dengan titik ini, di dalam lingkarannya.
    fn under(&self, [x, y, radius]: [i32; 3]) -> EntityId {
        let units = self.world.ids().into_iter().filter(|id| self.world.host_of(*id).is_none());
        let units = units.filter_map(|id| Some((id, self.world.position(id)?)));
        let sites = self.world.building_ids(0, None).into_iter();
        let sites = sites.filter_map(|id| Some((id, self.world.center_of(id)?)));
        let away = |(at, _): &((i32, i32), EntityId)| (at.0 - x).abs().max((at.1 - y).abs());
        let own = units.chain(sites).filter(|(id, _)| self.world.owner(*id) == Some(0)).map(|(id, at)| (at, id));
        let nearest = own.min_by_key(|found| (away(found), found.1.0)).unwrap();
        assert!(away(&nearest) <= radius, "tidak ada yang bisa dipilih di dalam lingkaran");
        nearest.1
    }

    /// Mengerjakan satu penunjuk.
    fn act(&mut self) {
        let panel = self.panel();
        let lesson = panel.lesson.clone().unwrap();
        if let Some(spot) = lesson.pick {
            self.selected = vec![self.under(spot)];
            assert!(self.lesson().pick.is_none(), "{}: pilihannya tidak dikenali", lesson.key);
        } else if lesson.army {
            self.selected = self.world.soldiers(0);
            assert!(!self.lesson().army, "{}: tentaranya sudah terpilih", lesson.key);
        } else if let Some(key) = &lesson.press {
            let console = panel.console.iter().flat_map(|console| console.programs.iter().chain(&console.controls));
            let button = panel.buttons.iter().chain(console).find(|button| button.key == *key);
            let button = button.unwrap_or_else(|| panic!("{}: tombol {key} tidak ada", lesson.key));
            assert!(button.enabled, "{}: tombol {key} mati: {:?}", lesson.key, button.reason);
            if let Some(command) = &button.command {
                self.give(Command::from_hex(command).unwrap());
            } else {
                let (kind, size) = button.build.map_or((0, 0), |[kind, size]| (kind, i32::from(size)));
                self.click(button.mode.unwrap(), kind, size, lesson.place.expect("tombol ini butuh tempat"));
            }
        } else if let Some(place) = lesson.place {
            self.click(PointMode::Smart, 0, 0, place);
        }
    }

    fn click(&mut self, mode: PointMode, kind: u8, size: i32, [x, y, _]: [i32; 3]) {
        // Bayangan bangunan berpusat di kursor, dan perintahnya memakai petak sudutnya.
        let corner = |value: i32| if size > 0 { (value - size * TILE / 2) / TILE * TILE } else { value };
        let at = (corner(x), corner(y));
        // Klik cerdas selalu menunjuk tengah satu bangunan, milik siapa pun.
        let sites = (0..=self.world.player_count()).flat_map(|owner| self.world.building_ids(owner, None));
        let target = sites.into_iter().find(|id| size == 0 && self.world.center_of(*id) == Some((x, y)));
        let command = self.world.point(0, &self.selected, mode, kind, at, target, false);
        self.give(command.unwrap_or_else(|| panic!("klik di {at:?} tidak berarti apa-apa")));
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
    let mut student = Student::new(lesson);
    let seconds = student.finish(limit);
    println!("{lesson}: {seconds} detik");
    assert!(seconds >= 45, "{lesson} selesai sendiri dalam {seconds} detik");
    assert!(!student.world.is_over(), "pelajaran tidak punya pemenang");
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
    let mut student = Student::new("economy");
    student.wait(1);
    let lesson = student.lesson();
    assert_eq!((lesson.id.as_str(), lesson.key.as_str()), ("economy", "lesson-economy-hunt"));
    assert_eq!((lesson.step, lesson.steps, lesson.progress), (1, 6, [0, 1]));
    assert!(lesson.pick.is_some() && lesson.press.is_none(), "pekerja dipilih dulu");
    student.act();
    let lesson = student.lesson();
    assert!(lesson.pick.is_none() && lesson.press.is_some() && lesson.place.is_some(), "lalu tombol dan tempatnya");
}

#[test]
fn s8_2_a_lesson_never_stalls_on_an_empty_store() {
    let mut student = Student::new("economy");
    student.wait(1);
    // Murid yang salah belanja: semua kayunya habis untuk Barak di awal.
    let home = student.world.city_center(0).unwrap();
    let units = student.world.idle_workers(0);
    let spent = student.world.player(0).stock();
    let (x, y) = ((home.0 / TILE - 10) as u16, (home.1 / TILE + 6) as u16);
    student.give(Command::Build { units, kind: kala_data::BuildingKind::Barracks, x, y, queued: false });
    student.wait(1);
    assert!(student.world.player(0).stock() != spent, "Baraknya memang dibangun");
    let seconds = student.finish(500);
    assert!(seconds > 0);
}

#[test]
fn s8_2_a_full_town_is_pointed_to_a_house_first() {
    let mut student = Student::new("combat");
    student.wait(1);
    let (x, y) = student.world.city_center(0).unwrap();
    // Murid yang sudah memenuhi kotanya dengan pengintai sebelum mulai melatih.
    let soldier = student.world.data().unit_index("man-at-arms").unwrap();
    let panel = student.panel();
    let mut left = panel.population_cap - panel.population;
    for step in 0..200 {
        if left > 0 && student.world.spawn(soldier, 0, x + (step % 14 - 7) * TILE, y - (4 + step / 14) * TILE).is_some()
        {
            left -= 1;
        }
    }
    student.wait(1);
    let lesson = student.lesson();
    assert_eq!((lesson.key.as_str(), lesson.note), ("lesson-combat-spears", Some("lesson-note-house")));
    student.finish(600);
}

/// Murid yang tidak sabar: tiap beberapa detik semua unitnya disuruh berhenti, dan sekali waktu ia memilih
/// yang salah. Penunjuknya harus selalu menemukan jalan kembali.
#[test]
fn s8_2_every_lesson_recovers_from_cancelled_orders() {
    for lesson in &GameData::shipped().lessons {
        let mut student = Student::new(&lesson.id);
        for second in 0..1200 {
            let state = student.lesson();
            assert!(!state.lost, "{}: kotanya jatuh", state.key);
            assert_ne!(state.note, Some("lesson-stuck"), "{}: macet di detik {second}", state.key);
            if state.finished {
                break;
            }
            match second % 47 {
                20 => {
                    let own = student.world.ids().into_iter().filter(|id| student.world.owner(*id) == Some(0));
                    let units = own.collect();
                    student.give(Command::Stop { units });
                }
                30 => student.selected.clear(),
                _ => student.act(),
            }
            student.wait(1);
        }
        assert!(student.lesson().finished, "{}: {:?}", lesson.id, student.lesson());
    }
}

#[test]
fn s8_2_losing_the_last_city_ends_the_lesson_not_the_match() {
    let mut student = Student::new("economy");
    student.wait(1);
    student.give(Command::Resign);
    student.wait(1);
    let panel = student.panel();
    let lesson = panel.lesson.unwrap();
    assert!(lesson.lost && !lesson.finished);
    assert!(panel.ending.is_none() && panel.winner.is_none(), "tidak ada layar kalah");
    assert!(lesson.pick.is_none() && lesson.press.is_none() && lesson.place.is_none());
}

#[test]
fn tek_17_a_lesson_continues_after_saving() {
    let mut student = Student::new("economy");
    for _ in 0..40 {
        student.act();
        student.wait(1);
    }
    let lesson = student.lesson();
    assert!(lesson.step > 1 && !lesson.finished && student.world.is_lesson());
    let mut copy = World::load(&GameData::shipped(), &student.world.save()).unwrap();
    assert_eq!(copy.save_info(0).lesson.as_deref(), Some("economy"));
    assert_eq!(copy.panel(0, &student.selected), student.panel());
    for _ in 0..200 {
        copy.step();
        student.world.step();
    }
    assert_eq!(copy.state_hash(), student.world.state_hash());
}

#[test]
fn uji_2_the_progress_of_a_lesson_is_part_of_the_hash() {
    let data = GameData::shipped();
    let (mut a, mut b) = (Student::new("economy"), Student::new("economy"));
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
        },
    );
    assert!(plain.panel(0, &[]).lesson.is_none(), "pertandingan biasa tidak punya pelajaran");
}
