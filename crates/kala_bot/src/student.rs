//! Murid buatan: hanya mengerjakan apa yang ditunjuk pelajaran (§8.2), seperti pemain baru dengan HUD.
//! Dipakai untuk membuktikan setiap pelajaran bisa diselesaikan, dan untuk merekam replay emasnya.

use kala_data::{Command, EntityId, PlayerCommand, PointMode, TILE};
use kala_sim::World;

/// Pemain yang belajar selalu yang pertama.
const LEARNER: u8 = 0;

/// Yang sedang dipilih murid, dan nomor perintah berikutnya.
#[derive(Debug, Default)]
pub struct Student {
    pub selected: Vec<EntityId>,
    seq: u32,
}

impl Student {
    pub fn order(&mut self, world: &World, command: Command) -> PlayerCommand {
        self.seq += 1;
        PlayerCommand { tick: world.tick() + 1, player: LEARNER, seq: self.seq - 1, command }
    }

    /// Mengerjakan satu penunjuk: memilih, menekan tombol, atau mengklik tempatnya.
    ///
    /// # Errors
    ///
    /// Kalau penunjuknya tidak bisa diikuti, beserta alasannya.
    pub fn act(&mut self, world: &World) -> Result<Option<PlayerCommand>, String> {
        self.selected.retain(|id| world.hit_points(*id).is_some());
        let panel = world.panel(LEARNER, &self.selected);
        let Some(lesson) = &panel.lesson else { return Err("ini bukan pelajaran".into()) };
        let fail = |what: &str| format!("{}: {what}", lesson.key);
        let still = |selected: &[EntityId]| world.panel(LEARNER, selected).lesson;
        if let Some(spot) = lesson.pick {
            self.selected = vec![under(world, spot).ok_or(fail("tidak ada yang bisa dipilih di dalam lingkaran"))?];
            let known = still(&self.selected).is_some_and(|lesson| lesson.pick.is_none());
            return if known { Ok(None) } else { Err(fail("pilihannya tidak dikenali")) };
        }
        if lesson.army {
            self.selected = world.soldiers(LEARNER);
            let known = still(&self.selected).is_some_and(|lesson| !lesson.army);
            return if known { Ok(None) } else { Err(fail("tentaranya sudah terpilih")) };
        }
        let command = if let Some(key) = &lesson.press {
            let console = panel.console.iter().flat_map(|console| console.programs.iter().chain(&console.controls));
            let button = panel.buttons.iter().chain(console).find(|button| button.key == *key);
            let button = button.ok_or(fail(&format!("tombol {key} tidak ada")))?;
            if !button.enabled {
                return Err(fail(&format!("tombol {key} mati: {:?}", button.reason)));
            }
            match (&button.command, button.mode, lesson.place) {
                (Some(command), ..) => Command::from_hex(command),
                (None, Some(mode), Some(place)) => {
                    let (kind, size) = button.build.map_or((0, 0), |[kind, size]| (kind, i32::from(size)));
                    self.click(world, mode, kind, size, place)
                }
                _ => return Err(fail(&format!("tombol {key} butuh tempat"))),
            }
        } else if let Some(place) = lesson.place {
            self.click(world, PointMode::Smart, 0, 0, place)
        } else {
            return Ok(None);
        };
        let command = command.ok_or(fail("kliknya tidak berarti apa-apa"))?;
        Ok(Some(self.order(world, command)))
    }

    fn click(&self, world: &World, mode: PointMode, kind: u8, size: i32, [x, y, _]: [i32; 3]) -> Option<Command> {
        // Bayangan bangunan berpusat di kursor, dan perintahnya memakai petak sudutnya.
        let corner = |value: i32| if size > 0 { (value - size * TILE / 2) / TILE * TILE } else { value };
        // Klik cerdas selalu menunjuk tengah satu bangunan, milik siapa pun.
        let mut sites = (0..=world.player_count()).flat_map(|owner| world.building_ids(owner, None));
        let target = sites.find(|id| size == 0 && world.center_of(*id) == Some((x, y)));
        world.point(LEARNER, &self.selected, mode, kind, (corner(x), corner(y)), target, false)
    }
}

/// Milik murid yang paling dekat dengan titik ini, di dalam lingkarannya.
fn under(world: &World, [x, y, radius]: [i32; 3]) -> Option<EntityId> {
    let units = world.ids().into_iter().filter(|id| world.host_of(*id).is_none());
    let units = units.filter_map(|id| Some((id, world.position(id)?)));
    let sites = world.building_ids(LEARNER, None).into_iter();
    let sites = sites.filter_map(|id| Some((id, world.center_of(id)?)));
    let own = units.chain(sites).filter(|(id, _)| world.owner(*id) == Some(LEARNER));
    let away = own.map(|(id, at)| ((at.0 - x).abs().max((at.1 - y).abs()), id));
    away.filter(|(away, _)| *away <= radius).min_by_key(|(away, id)| (*away, id.0)).map(|(_, id)| id)
}
