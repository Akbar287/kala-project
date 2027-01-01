//! Mengubah snapshot 10 kali per detik menjadi gerak halus di setiap frame.

use crate::look::{TRACKS, UnitLook, pose, sprite_column};
use crate::{Bounds, Camera, Ground, Looks};
use kala_data::{
    BuildingView, Clip, EntityId, Missile, NEUTRAL, Snapshot, SnapshotError, TICKS_PER_SECOND, TILE, UnitView,
    building_state, event, mark, unit_state,
};

/// Jumlah angka per benda: posisi dan ukuran 4, arah, tinggi dan terang 4, pose dan mode 4, warna 4.
pub const INSTANCE_FLOATS: usize = 16;
/// Jumlah angka per gambar datar: posisi 2, petak gambar 2, warna 3, terang 1, sisi 1, tinggi terbang 1.
pub const SPRITE_FLOATS: usize = 10;
/// Jumlah angka per bentuk datar: posisi dan jenis 4, ukuran dan isian 4, warna 4.
pub const SHAPE_FLOATS: usize = 12;

const TICK_MS: f64 = 1000.0 / TICKS_PER_SECOND as f64;
/// Perpindahan klip dihaluskan selama ini, dalam detik.
const BLEND: f32 = 0.16;
/// Unit yang gugur rebah, diam sebentar, lalu memudar (`TMP-9`).
const REST: f32 = 2.2;
const FADE: f32 = 1.0;
const CLIP_SECONDS: f32 = 1.0 / kala_data::CLIP_FPS as f32;
/// Tinggi unit di layar yang memisahkan ketiga tingkat detail, dalam piksel (`SENI-8`).
const DETAIL: [f32; 2] = [36.0, 16.0];
/// Unit rujukan setinggi ini, dalam petak.
const BODY: f32 = 1.2;

/// Laju pesawat yang berputar menunggu, dalam petak per detik.
const ORBIT_SPEED: f32 = 3.2;
/// Penerjun melayang turun selama ini, dari setinggi ini.
const DESCENT: f32 = 1.5;
const JUMP: f32 = 6.0;
/// Tinggi pesawat yang sudah tidak ada di snapshot, misalnya karena baru saja jatuh.
const HIGH: f32 = 3.4;
/// Tinggi badan yang mengeluarkan atau menerima tembakan.
const CHEST: f32 = 0.75;

/// Objek khas di depan kota: ukurannya, jaraknya dari dinding, dan jarak antarobjek dalam petak.
const HEIRLOOM_SCALE: f32 = 0.7;
const HEIRLOOM_AWAY: f32 = 0.55;
const HEIRLOOM_STEP: f32 = 1.2;
/// Titik di depan jejak musuh.
const TRACE_DOTS: i32 = 5;
/// Kilat pada yang lumpuh atau mati lampu: kali per detik.
const BLINKS: f64 = 1.6;
/// Lama satu denyut lingkaran penunjuk pelajaran.
const GUIDE_MS: f64 = 1400.0;

/// Jenis bentuk datar, sama dengan di shader.
mod shape {
    pub const SHADOW: f32 = 0.0;
    pub const BOX_SHADOW: f32 = 1.0;
    pub const RING: f32 = 2.0;
    pub const FRAME: f32 = 3.0;
    pub const PROGRESS: f32 = 4.0;
    pub const DOT: f32 = 5.0;
    pub const BAR: f32 = 10.0;
    /// Titik yang menghadap kamera.
    pub const SPARK: f32 = 11.0;
}

/// Cara shader mewarnai satu benda.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    /// Menggelap di dalam kabut.
    Fogged,
    Clear,
    GhostAllowed,
    GhostBlocked,
}

/// Satu benda yang akan digambar.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    pub at: [f32; 3],
    pub scale: f32,
    pub yaw: f32,
    pub rise: f32,
    pub light: f32,
    pub pose: [f32; 3],
    pub mode: Mode,
    /// 0 utuh, mendekati 1 hilang.
    pub fade: f32,
    pub colour: [f32; 3],
    pub pattern: f32,
}

impl Placed {
    pub fn new([x, y]: [f32; 2]) -> Self {
        Self {
            at: [x, 0.0, y],
            scale: 1.0,
            yaw: 0.0,
            rise: 1.0,
            light: 1.0,
            pose: [0.0; 3],
            mode: Mode::Fogged,
            fade: 0.0,
            colour: [1.0; 3],
            pattern: 0.0,
        }
    }

    pub fn write(&self, list: &mut Vec<f32>) {
        let ([x, y, z], (sin, cos)) = (self.at, self.yaw.sin_cos());
        let ([a, b, mix], [red, green, blue]) = (self.pose, self.colour);
        let mode = f32::from(self.mode as u8) + self.fade.clamp(0.0, 0.99);
        list.extend([x, y, z, self.scale, cos, sin, self.rise, self.light, a, b, mix, mode]);
        list.extend([red, green, blue, self.pattern]);
    }
}

/// Bayangan bangunan yang akan didirikan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ghost {
    pub kind: u8,
    pub owner: u8,
    /// Petak sudut kiri atas.
    pub x: i32,
    pub y: i32,
    pub allowed: bool,
}

/// Isi satu frame, siap dikirim ke GPU.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// Satu daftar per model. Daftar benda diam hanya berubah kalau `statics` benar.
    pub models: Vec<Vec<f32>>,
    pub statics: bool,
    /// Tingkat detail model: 0 dekat, 1 sedang. Tingkat ketiga memakai `sprites`.
    pub level: usize,
    pub sprites: Vec<f32>,
    /// Bayangan, cincin, dan bingkai di tanah.
    pub shapes: Vec<f32>,
    /// Bar HP, digambar paling akhir.
    pub bars: Vec<f32>,
    pub fog_changed: bool,
    /// Medannya berubah di tengah laga.
    pub land_changed: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Motion {
    id: Option<u32>,
    from: [f32; 2],
    to: [f32; 2],
    /// Tempatnya menurut simulasi, lalu tempat gambarnya. Hanya berbeda untuk pesawat yang berputar.
    place: [f32; 2],
    drawn: [f32; 2],
    /// Seberapa jauh putarannya sudah melebar, 0 sampai 1, dan sudutnya sekarang.
    circling: f32,
    angle: f32,
    /// Detik sejak turun dengan parasut.
    descent: f32,
    yaw: f32,
    yaw_target: f32,
    clip: u8,
    /// Lama klip ini berjalan, dalam detik.
    clip_age: f32,
    /// Baris pose terakhir dari klip sebelumnya.
    last_row: f32,
    row: f32,
    /// Bagian siklus langkah yang sudah ditempuh.
    cycle: f32,
    phase: [f32; 2],
    hp: u8,
    hurt: f32,
}

#[derive(Debug, Clone, Copy)]
struct Fallen {
    kind: u8,
    altitude: f32,
    owner: u8,
    at: [f32; 2],
    yaw: f32,
    age: f32,
}

#[derive(Debug, Clone, Copy)]
struct Flying {
    from: [f32; 2],
    to: [f32; 2],
    /// Tinggi kedua ujungnya.
    heights: [f32; 2],
    missile: Missile,
    age: f32,
    seconds: f32,
}

/// Ledakan di tempat bom, peluru meriam, atau roket jatuh.
#[derive(Debug, Clone, Copy)]
struct Blast {
    at: [f32; 2],
    height: f32,
    /// Garis tengahnya dalam petak.
    size: f32,
    /// Lamanya menyala, detik.
    burn: f32,
    /// Umurnya. Yang belum waktunya meledak umurnya masih negatif.
    age: f32,
}

/// Tanah yang hangus oleh senjata strategis, perlahan memudar.
#[derive(Debug, Clone, Copy)]
struct Scar {
    at: [f32; 2],
    radius: f32,
    age: f32,
}

/// Lingkaran di sekitar kursor selama pemain memilih sasaran.
#[derive(Debug, Clone, Copy)]
pub struct Aim {
    pub at: [f32; 2],
    pub radius: f32,
}

/// Gelombang yang melebar di tanah: serangan siber (`ZAI-4`) atau hempasan ledakan (`TMP-8`).
#[derive(Debug, Clone, Copy)]
struct Wave {
    at: [f32; 2],
    radius: f32,
    colour: [f32; 3],
    age: f32,
}

/// Lingkaran penunjuk pelajaran (§8.2).
#[derive(Debug, Clone, Copy)]
pub struct Guide {
    pub at: [f32; 2],
    pub radius: f32,
    /// Tanpa denyut, untuk pemain yang mengurangi gerakan di layarnya.
    pub still: bool,
}

#[derive(Debug, Clone, Copy)]
struct Ruin {
    kind: u8,
    owner: u8,
    /// Pemain yang mendirikannya, penentu gayanya (`BGS-17`).
    founder: u8,
    plain: bool,
    at: [f32; 2],
    age: f32,
    /// Zaman pemiliknya saat runtuh.
    era: u8,
}

#[derive(Debug)]
pub struct Scene {
    looks: Looks,
    snapshot: Snapshot,
    received_at: f64,
    /// Satu baris per slot entitas.
    motions: Vec<Motion>,
    /// Terurut, supaya pencariannya cepat.
    selected: Vec<u32>,
    ghost: Option<Ghost>,
    fallen: Vec<Fallen>,
    flying: Vec<Flying>,
    blasts: Vec<Blast>,
    waves: Vec<Wave>,
    scars: Vec<Scar>,
    aim: Option<Aim>,
    guide: Option<Guide>,
    ruins: Vec<Ruin>,
    /// Petak rel, stasiun, dan parit yang tampak, terurut.
    joints: Vec<(u8, u8, u8)>,
}

impl Motion {
    /// Pesawat tidak bisa berhenti di udara, jadi selama menunggu gambarnya berputar di sekitar tempatnya.
    /// Simulasi tidak tahu soal putaran ini.
    fn circle(&mut self, orbit: f32, elapsed: f32) {
        let still = (self.to[0] - self.from[0]).hypot(self.to[1] - self.from[1]) < 0.01;
        if still && self.circling < 0.01 {
            // Mulai dari arah terbangnya, supaya tidak berbelok mendadak.
            self.angle = -self.yaw;
        }
        let part = (elapsed * if still { 1.5 } else { 3.0 }).min(1.0);
        self.circling += (f32::from(still) - self.circling) * part;
        self.angle = (self.angle + elapsed * ORBIT_SPEED / orbit).rem_euclid(std::f32::consts::TAU);
        let (sin, cos) = self.angle.sin_cos();
        let reach = orbit * self.circling;
        self.drawn = [self.place[0] + cos * reach, self.place[1] + sin * reach];
        if still {
            self.yaw_target = -self.angle;
        }
    }
}

fn position(value: u32) -> f32 {
    value.cast_signed() as f32 / TILE as f32
}

fn heading(x: i8, y: i8) -> f32 {
    f32::from(x).atan2(f32::from(y))
}

impl Scene {
    #[must_use]
    pub fn new(looks: Looks) -> Self {
        Self {
            looks,
            snapshot: Snapshot::default(),
            received_at: 0.0,
            motions: Vec::new(),
            selected: Vec::new(),
            ghost: None,
            fallen: Vec::new(),
            flying: Vec::new(),
            blasts: Vec::new(),
            waves: Vec::new(),
            scars: Vec::new(),
            aim: None,
            guide: None,
            ruins: Vec::new(),
            joints: Vec::new(),
        }
    }

    /// Snapshot berikutnya dari tempat atau kursi yang lain (`TEK-18`), jadi tidak dilanjutkan dari yang
    /// sedang tampil.
    pub fn forget(&mut self, ground: &mut Ground) {
        (self.snapshot, self.received_at) = (Snapshot::default(), 0.0);
        self.motions.clear();
        self.selected.clear();
        self.fallen.clear();
        self.flying.clear();
        self.blasts.clear();
        self.waves.clear();
        self.scars.clear();
        self.ruins.clear();
        self.joints.clear();
        ground.forget();
    }

    pub(crate) const fn looks(&self) -> &Looks {
        &self.looks
    }

    #[must_use]
    pub const fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn select(&mut self, ids: &[u32]) {
        self.selected.clear();
        self.selected.extend_from_slice(ids);
        self.selected.sort_unstable();
    }

    pub const fn set_aim(&mut self, aim: Option<Aim>) {
        self.aim = aim;
    }

    pub const fn set_guide(&mut self, guide: Option<Guide>) {
        self.guide = guide;
    }

    pub const fn set_ghost(&mut self, ghost: Option<Ghost>) {
        self.ghost = ghost;
    }

    /// Petak sudut kiri atas supaya bangunan ini berada di tengah satu titik.
    #[must_use]
    pub fn footprint(&self, kind: u8, at: [f32; 2]) -> Option<[i32; 2]> {
        let look = self.looks.buildings.get(usize::from(kind))?;
        Some(at.map(|value| (value - look.size / 2.0).round() as i32))
    }

    /// Unit yang ada di snapshot terakhir beserta rupa dan posisi tampilnya.
    pub(crate) fn shown_units(&self) -> impl Iterator<Item = (u32, &UnitView, &UnitLook, [f32; 2])> {
        self.snapshot.units.iter().filter_map(|unit| {
            let motion = &self.motions[EntityId(unit.id).slot() as usize];
            Some((unit.id, unit, self.looks.unit(unit.kind)?, motion.drawn))
        })
    }

    /// Posisi tampil satu unit atau tengah satu bangunan.
    #[must_use]
    pub fn position_of(&self, id: u32) -> Option<[f32; 2]> {
        let unit = self.shown_units().find(|(known, ..)| *known == id).map(|(.., at)| at);
        unit.or_else(|| {
            let building = self.snapshot.buildings.iter().find(|building| building.id == id)?;
            let half = self.looks.buildings[usize::from(building.kind)].size / 2.0;
            Some([f32::from(building.x) + half, f32::from(building.y) + half])
        })
    }

    #[must_use]
    pub fn owner_of(&self, id: u32) -> Option<u8> {
        let unit = self.snapshot.units.iter().find(|unit| unit.id == id).map(|unit| unit.owner);
        unit.or_else(|| self.snapshot.buildings.iter().find(|building| building.id == id).map(|found| found.owner))
    }

    /// Ketukan pekerja di bangunan ini berarti bekerja, naik kereta, memperbaiki, atau meneruskan
    /// pembangunannya (`UI-3`).
    #[must_use]
    pub fn takes_workers(&self, id: u32) -> bool {
        let site = self.snapshot.buildings.iter().find(|building| building.id == id);
        site.is_some_and(|site| {
            site.built < u8::MAX || site.hp < u8::MAX || self.looks.buildings[usize::from(site.kind)].workplace
        })
    }

    /// Warna semua pemain, untuk peta mini.
    #[must_use]
    pub fn tints(&self) -> Vec<u32> {
        (0..=NEUTRAL).map(|owner| self.looks.team(owner).hex).collect()
    }

    /// Titik berwarna untuk peta mini: petak dan warna pemiliknya. Bangunan digambar lebih dulu.
    pub fn dots(&self, size: u16) -> impl Iterator<Item = (usize, u32)> {
        let width = usize::from(size);
        let buildings = self.snapshot.buildings.iter().flat_map(move |building| {
            let side = self.looks.buildings[usize::from(building.kind)].size as usize;
            let hex = self.looks.team(building.owner).hex;
            let (x, y) = (usize::from(building.x), usize::from(building.y));
            (0..side * side).map(move |index| ((y + index / side) * width + x + index % side, hex))
        });
        let units = self.snapshot.units.iter().map(move |unit| {
            let cell = |value: i32| (value / TILE).max(0) as usize;
            (cell(unit.y) * width + cell(unit.x), self.looks.team(unit.owner).hex)
        });
        buildings.chain(units)
    }

    /// Menerima snapshot baru. Gerak dilanjutkan dari posisi yang sedang tampil, jadi kedatangan
    /// yang tidak rata tidak membuat unit tersentak.
    pub fn receive(&mut self, bytes: &[u8], now: f64, ground: &mut Ground) -> Result<(), SnapshotError> {
        let first = self.received_at == 0.0 && self.snapshot.units.is_empty();
        self.snapshot.read(bytes)?;
        self.received_at = now;
        if first {
            ground.set_fog(&self.snapshot.fog);
        }
        ground.set_borders(&self.snapshot.fog);
        ground.set_roads(&self.snapshot.fog);
        let size = |kind: u8| self.looks.buildings.get(usize::from(kind)).map_or(0, |look| look.size as u16);
        ground.occupy(self.snapshot.buildings.iter().map(|site| (site.x.into(), site.y.into(), size(site.kind))));
        let highest = self.snapshot.units.iter().map(|unit| EntityId(unit.id).slot() as usize + 1).max().unwrap_or(0);
        if self.motions.len() < highest {
            self.motions.resize(highest, Motion::default());
        }
        for unit in &self.snapshot.units {
            let to = [unit.x, unit.y].map(|value| value as f32 / TILE as f32);
            let yaw = heading(unit.face[0], unit.face[1]);
            let phase = f32::from(unit.phase) / 255.0;
            let motion = &mut self.motions[EntityId(unit.id).slot() as usize];
            if motion.id == Some(unit.id) {
                (motion.from, motion.to, motion.yaw_target) = (motion.place, to, yaw);
                // Ayunan baru mulai lagi dari nol, jadi dianggap maju melewati satu.
                let before = motion.phase[1].fract();
                motion.phase = [before, if phase < before { phase + 1.0 } else { phase }];
                if motion.clip != unit.clip {
                    (motion.clip, motion.clip_age, motion.last_row) = (unit.clip, 0.0, motion.row);
                }
                if unit.hp < motion.hp {
                    motion.hurt = 0.0;
                }
            } else {
                let offset = (unit.id % 16) as f32 / 16.0;
                *motion = Motion {
                    id: Some(unit.id),
                    from: to,
                    to,
                    place: to,
                    drawn: to,
                    descent: f32::MAX,
                    yaw,
                    yaw_target: yaw,
                    clip: unit.clip,
                    clip_age: 1.0 + offset * 3.0,
                    cycle: offset,
                    phase: [phase; 2],
                    hurt: f32::MAX,
                    ..Motion::default()
                };
            }
            motion.hp = unit.hp;
        }
        self.trace_joints();
        let mut explosions = Vec::new();
        for [kind, a, b, c, d] in &self.snapshot.events {
            match *kind as u8 {
                event::SHOT => {
                    let missile = Missile::ALL.get((kind >> 8 & 0xff) as usize).copied().unwrap_or_default();
                    let (from, start) = self.muzzle([*a, *b], kind >> 16 & 1 != 0);
                    let (to, end) = self.muzzle([*c, *d], kind >> 17 & 1 != 0);
                    let seconds = (to[0] - from[0]).hypot(to[1] - from[1]).max((start - end).abs()) / speed(missile);
                    let heights = [start, end];
                    self.flying.push(Flying { from, to, heights, missile, age: 0.0, seconds: seconds.max(0.08) });
                }
                event::FELL => {
                    let [kind, owner, face_x, face_y] = c.to_le_bytes();
                    let mut yaw = heading(face_x.cast_signed(), face_y.cast_signed());
                    let mut at = [position(*a), position(*b)];
                    let altitude = self.looks.unit(kind).map_or(0.0, |look| look.altitude);
                    let lost = self.motions.iter().find(|motion| motion.to == at && motion.circling > 0.0);
                    if let Some(motion) = lost.filter(|_| altitude > 0.0) {
                        (at, yaw) = (motion.drawn, motion.yaw);
                    }
                    self.fallen.push(Fallen { kind, altitude, owner, at, yaw, age: 0.0 });
                }
                event::DROPPED => {
                    let motion = self.motions.get_mut(EntityId(*a).slot() as usize);
                    if let Some(motion) = motion.filter(|motion| motion.id == Some(*a)) {
                        motion.descent = 0.0;
                    }
                }
                event::COLLAPSE => {
                    let [kind, owner, founder, _] = c.to_le_bytes();
                    let at = [position(*a), position(*b)];
                    let [era, plain, ..] = d.to_le_bytes();
                    self.ruins.push(Ruin { kind, owner, founder, at, age: 0.0, era, plain: plain != 0 });
                }
                event::WAVE => {
                    let at = [position(*a), position(*b)];
                    self.waves.push(Wave { at, radius: *c as f32, colour: SPARK, age: 0.0 });
                }
                event::BLAST => explosions.push(([position(*a), position(*b)], *c as f32)),
                event::GROUND => {
                    ground.exhaust(*a);
                    if let Some(terrain) = b.checked_sub(1) {
                        ground.reshape(*a, terrain as u8);
                    }
                }
                _ => {}
            }
        }
        explosions.into_iter().for_each(|(at, radius)| self.explode(at, radius));
        self.drop_warheads();
        Ok(())
    }

    /// Senjata strategis terlihat jatuh dari langit di detik terakhirnya.
    fn drop_warheads(&mut self) {
        for mark in &self.snapshot.marks {
            let to = [mark.x, mark.y].map(|value| value as f32 / TILE as f32);
            let falling = |shot: &Flying| shot.to == to && shot.heights[0] >= SKY;
            if mark.what == mark::WARHEAD && mark.kind <= FALL_TENTHS && !self.flying.iter().any(falling) {
                let seconds = (f32::from(mark.kind) / 10.0).max(0.08);
                let from = [to[0] - 2.5, to[1] - 2.5];
                self.flying.push(Flying { from, to, heights: [SKY, 0.0], missile: Missile::Rocket, age: 0.0, seconds });
            }
        }
    }

    /// Ledakan senjata strategis: satu bola api besar, ledakan kecil di sekelilingnya, hempasan, dan tanah
    /// yang hangus (`SENI-9`).
    fn explode(&mut self, at: [f32; 2], radius: f32) {
        self.blasts.push(Blast { at, height: 0.0, size: radius * 1.5, burn: 1.6, age: 0.0 });
        for step in 0..8 {
            let angle = step as f32 * std::f32::consts::TAU / 8.0;
            let away = radius * if step % 2 == 0 { 0.75 } else { 0.5 };
            let at = [at[0] + angle.cos() * away, at[1] + angle.sin() * away];
            let age = -0.12 - 0.07 * step as f32;
            self.blasts.push(Blast { at, height: 0.0, size: radius * 0.55, burn: 1.1, age });
        }
        self.waves.push(Wave { at, radius, colour: FIRE, age: 0.0 });
        self.scars.push(Scar { at, radius: radius * 0.8, age: 0.0 });
    }

    /// Letak dan tinggi ujung satu tembakan. Pesawat digambar di jalur putarannya, bukan di tempatnya
    /// menurut simulasi.
    fn muzzle(&self, [x, y]: [u32; 2], high: bool) -> ([f32; 2], f32) {
        let at = [position(x), position(y)];
        if !high {
            return (at, CHEST);
        }
        let here = |unit: &&UnitView| unit.x == x.cast_signed() && unit.y == y.cast_signed();
        let Some(unit) = self.snapshot.units.iter().find(here) else { return (at, HIGH) };
        let altitude = self.looks.unit(unit.kind).map_or(0.0, |look| look.altitude + look.height * 0.4);
        (self.motions[EntityId(unit.id).slot() as usize].drawn, altitude)
    }

    /// Menyusun semua yang terlihat pada waktu `now`. `elapsed` adalah lama frame dalam detik.
    pub fn build(&mut self, now: f64, elapsed: f32, camera: &Camera, ground: &mut Ground, frame: &mut Frame) {
        let visible = camera.visible();
        let body = BODY * camera.pixels_per_tile();
        frame.models.resize(self.looks.models, Vec::new());
        frame.level = usize::from(body <= DETAIL[0]);
        let flat = body < DETAIL[1];
        for look in self.looks.units.iter().flatten() {
            frame.models[look.model].clear();
        }
        for model in self.looks.standing() {
            frame.models[model].clear();
        }
        let props = self.looks.props;
        for model in props.missiles.into_iter().chain([props.rubble, props.parachute, props.blast, props.chain]) {
            frame.models[model].clear();
        }
        frame.sprites.clear();
        frame.shapes.clear();
        frame.bars.clear();
        frame.statics = ground.arrange(&visible, &mut frame.models);
        frame.fog_changed = ground.clear_fog(&self.snapshot.fog, elapsed);
        frame.land_changed = ground.take_reshaped();

        self.build_borders(&visible, ground, frame);
        self.build_buildings(now, &visible, frame);
        self.build_units(now, elapsed, &visible, flat, frame);
        self.build_marks(now, &visible, frame);
        self.build_effects(elapsed, &visible, flat, frame);
        self.build_ghost(frame);
        self.build_aim(frame);
        self.build_guide(now, frame);
    }

    fn build_units(&mut self, now: f64, elapsed: f32, visible: &Bounds, flat: bool, frame: &mut Frame) {
        let progress = ((now - self.received_at) / TICK_MS).clamp(0.0, 1.0) as f32;
        let turn = (elapsed * 10.0).min(1.0);
        let blink = (now / 1000.0 * BLINKS).fract() < 0.5;
        for unit in &self.snapshot.units {
            let Some(look) = self.looks.unit(unit.kind) else { continue };
            let skeleton = &self.looks.skeletons[look.skeleton];
            let motion = &mut self.motions[EntityId(unit.id).slot() as usize];
            let previous = motion.drawn;
            motion.place = [0, 1].map(|axis| motion.from[axis] + (motion.to[axis] - motion.from[axis]) * progress);
            motion.drawn = motion.place;
            if look.orbit > 0.0 {
                motion.circle(look.orbit, elapsed);
            }
            let moved = (motion.drawn[0] - previous[0]).hypot(motion.drawn[1] - previous[1]);
            let running = motion.clip == Clip::Run as u8;
            motion.cycle = (motion.cycle + moved / skeleton.stride[usize::from(running)]).fract();
            motion.clip_age += elapsed;
            motion.hurt += elapsed;
            motion.descent += elapsed;
            motion.yaw += shortest_turn(motion.yaw, motion.yaw_target) * turn;
            if !visible.contains(motion.drawn[0], motion.drawn[1]) {
                continue;
            }
            let at = motion.drawn;
            let team = self.looks.team(unit.owner);
            let down = unit.state & unit_state::DOWN != 0;
            let light = (0.95 + (unit.id % 7) as f32 * 0.016) * if down { 0.6 } else { 1.0 };
            // Yang mendarat tergeletak di tanah, dan yang lumpuh berkedip.
            let altitude = if down { 0.12 } else { look.altitude };
            let striding = motion.clip == Clip::Walk as u8 || running;
            if flat {
                let stepping = striding && motion.cycle < 0.5;
                let [red, green, blue] = team.colour;
                let [column, row, span] = look.sprite;
                let column = column + sprite_column(motion.yaw, stepping);
                frame.sprites.extend([at[0], at[1], column, row, red, green, blue, light, span, altitude]);
            } else {
                let attacking = motion.clip == Clip::Melee as u8 || motion.clip == Clip::Shoot as u8;
                let hurt = skeleton.clips[Clip::Hurt as usize];
                let hurt_time = motion.hurt / (f32::from(hurt.frames) * CLIP_SECONDS);
                let rows = skeleton.clips[usize::from(motion.clip).min(Clip::COUNT - 1)];
                let mut rows = if attacking {
                    pose(rows, motion.phase[0] + (motion.phase[1] - motion.phase[0]) * progress)
                } else if striding {
                    pose(rows, motion.cycle)
                } else if hurt_time < 1.0 {
                    pose(hurt, hurt_time)
                } else {
                    pose(rows, motion.clip_age / (f32::from(rows.frames) * CLIP_SECONDS))
                };
                motion.row = rows[0];
                if motion.clip_age < BLEND {
                    rows = [motion.last_row, rows[0], motion.clip_age / BLEND];
                }
                let mut placed = Placed::new(at);
                (placed.yaw, placed.light, placed.pose, placed.mode) = (motion.yaw, light, rows, Mode::Clear);
                (placed.colour, placed.pattern) = (team.colour, team.pattern);
                placed.at[1] = altitude;
                if motion.descent < DESCENT {
                    placed.at[1] = JUMP * (1.0 - motion.descent / DESCENT);
                    Placed { pose: [0.0; 3], ..placed }.write(&mut frame.models[self.looks.props.parachute]);
                }
                let high = placed.at[1];
                placed.write(&mut frame.models[look.model]);
                let radius = look.radius * 1.5 + 0.08;
                // Makin tinggi terbangnya, makin jauh bayangannya jatuh.
                shape_at(
                    &mut frame.shapes,
                    [at[0] + 0.1 + high * 0.3, 0.02, at[1] - 0.08 - high * 0.24],
                    shape::SHADOW,
                    [radius; 2],
                    [0.0; 2],
                    SHADE,
                );
            }
            if down && blink {
                let above = [at[0], altitude + look.height + 0.12, at[1]];
                shape_at(&mut frame.bars, above, shape::SPARK, [0.16; 2], [0.0; 2], with_alpha(SPARK, 1.0));
            }
            let selected = self.selected.binary_search(&unit.id).is_ok();
            if selected {
                let radius = look.radius + 0.16;
                let colour = with_alpha(ring_colour(team.colour), 0.95);
                let around = [at[0], altitude + 0.03, at[1]];
                shape_at(&mut frame.shapes, around, shape::RING, [radius; 2], [0.09, 0.0], colour);
            }
            if selected || unit.hp < 255 {
                let width = (look.radius * 1.3).max(0.36);
                let fill = [f32::from(unit.hp) / 255.0, f32::from(unit.rank)];
                let above = [at[0], altitude + look.height + 0.32, at[1]];
                shape_at(&mut frame.bars, above, shape::BAR, [width, 0.06], fill, health_colour(fill[0]));
            }
        }
    }

    /// Batas wilayah: deretan titik sewarna pemiliknya (`EKO-16`).
    fn build_borders(&self, visible: &Bounds, ground: &Ground, frame: &mut Frame) {
        for (at, owner) in ground.borders().iter().filter(|(at, _)| visible.contains(at[0], at[1])) {
            let colour = with_alpha(ring_colour(self.looks.team(*owner).colour), 0.9);
            shape_at(&mut frame.shapes, [at[0], 0.015, at[1]], shape::DOT, [0.2; 2], [0.0; 2], colour);
        }
    }

    /// Mencatat petak rel dan parit, supaya tiap ruas tahu ke mana ia menyambung.
    fn trace_joints(&mut self) {
        self.joints.clear();
        for building in &self.snapshot.buildings {
            let Some(look) = self.looks.buildings.get(usize::from(building.kind)) else { continue };
            if look.joined || look.track {
                let network = if look.track { TRACKS } else { building.kind };
                let side = look.size as u8;
                let cells = (0..side * side).map(|index| (index % side, index / side));
                self.joints.extend(cells.map(|(x, y)| (network, building.x + x, building.y + y)));
            }
        }
        self.joints.sort_unstable();
    }

    /// Apakah ada sambungan ke arah z dan ke arah x.
    fn joins(&self, network: u8, building: &BuildingView) -> [bool; 2] {
        let known = |x: i32, y: i32| {
            let cell = u8::try_from(x).ok().zip(u8::try_from(y).ok());
            cell.is_some_and(|(x, y)| self.joints.binary_search(&(network, x, y)).is_ok())
        };
        let (x, y) = (i32::from(building.x), i32::from(building.y));
        [known(x, y - 1) || known(x, y + 1), known(x - 1, y) || known(x + 1, y)]
    }

    fn build_buildings(&self, now: f64, visible: &Bounds, frame: &mut Frame) {
        let blink = (now / 1000.0 * BLINKS).fract() < 0.5;
        for building in &self.snapshot.buildings {
            let dress = self.looks.building(building.founder, building.kind, building.age, building.plain);
            let Some((model, height)) = dress else { continue };
            let half = self.looks.buildings[usize::from(building.kind)].size / 2.0;
            let at = [f32::from(building.x) + half, f32::from(building.y) + half];
            let team = self.looks.team(building.owner);
            let ready = building.built == 255;
            if !visible.contains(at[0], at[1]) {
                continue;
            }
            let mut placed = Placed::new(at);
            (placed.colour, placed.pattern) = (team.colour, team.pattern);
            let off = building.state & building_state::OFF != 0;
            if off {
                placed.light = 0.55;
                if blink {
                    let above = [at[0], height + 0.35, at[1]];
                    shape_at(&mut frame.bars, above, shape::SPARK, [0.22; 2], [0.0; 2], with_alpha(SPARK, 1.0));
                }
            }
            if !ready {
                placed.rise = 0.12 + 0.88 * f32::from(building.built) / 255.0;
            }
            let list = &mut frame.models[model];
            if let Some(network) = self.looks.network(building.kind) {
                // Belokan dan simpang digambar sebagai dua arah yang bersilang.
                let [along, across] = self.joins(network, building);
                if along || !across {
                    placed.write(list);
                }
                if across {
                    placed.yaw = std::f32::consts::FRAC_PI_2;
                    placed.write(list);
                }
            } else {
                placed.write(list);
                let wide = half + 0.28;
                shape_at(
                    &mut frame.shapes,
                    [at[0] + 0.16, 0.01, at[1] - 0.14],
                    shape::BOX_SHADOW,
                    [wide; 2],
                    [0.0; 2],
                    SHADE,
                );
            }
            if ready {
                self.build_flags(building, model, placed, frame);
                self.build_heirlooms(building, at, half, frame);
            }
            let selected = self.selected.binary_search(&building.id).is_ok();
            if selected {
                let colour = with_alpha(ring_colour(team.colour), 0.95);
                let side = half + 0.14;
                shape_at(&mut frame.shapes, [at[0], 0.03, at[1]], shape::FRAME, [side; 2], [0.1, 0.0], colour);
            }
            if building.capture > 0 {
                let part = f32::from(building.capture) / 255.0;
                let centre = [at[0], 0.04, at[1]];
                shape_at(
                    &mut frame.shapes,
                    centre,
                    shape::PROGRESS,
                    [half + 0.9; 2],
                    [0.3, part],
                    [1.0, 0.75, 0.2, 0.9],
                );
            }
            if selected || building.hp < 255 || !ready {
                let fill = [f32::from(building.hp) / 255.0, 0.0];
                let above = [at[0], height * placed.rise + 0.5, at[1]];
                shape_at(&mut frame.bars, above, shape::BAR, [half * 0.8, 0.09], fill, health_colour(fill[0]));
            }
        }
    }

    /// Bendera negara pemiliknya menutupi panji pola (`BGS-16`).
    fn build_flags(&self, building: &BuildingView, model: usize, placed: Placed, frame: &mut Frame) {
        let Some((flag, places)) = self.looks.flags(building.owner, building.age, model) else { return };
        for [x, y, z, wide] in places {
            let at = [placed.at[0] + x, *y, placed.at[2] + z];
            Placed { at, scale: *wide, ..placed }.write(&mut frame.models[flag]);
        }
    }

    /// Objek khas berjajar di depan kota tertua (`BGS-9`).
    fn build_heirlooms(&self, building: &BuildingView, at: [f32; 2], half: f32, frame: &mut Frame) {
        let team = self.looks.team(building.owner);
        let models = self.looks.heirlooms(building.owner);
        for (index, model) in models.iter().enumerate().filter(|(index, _)| building.heirlooms >> index & 1 != 0) {
            let along = (index as f32 - (models.len() - 1) as f32 / 2.0) * HEIRLOOM_STEP;
            let mut placed = Placed::new([at[0] + along, at[1] + half + HEIRLOOM_AWAY]);
            (placed.colour, placed.pattern, placed.scale) = (team.colour, team.pattern, HEIRLOOM_SCALE);
            placed.write(&mut frame.models[*model]);
            let shade = [placed.at[0] + 0.05, 0.01, placed.at[2] - 0.05];
            shape_at(&mut frame.shapes, shade, shape::SHADOW, [HEIRLOOM_SCALE * 0.6; 2], [0.0; 2], SHADE);
        }
    }

    fn build_effects(&mut self, elapsed: f32, visible: &Bounds, flat: bool, frame: &mut Frame) {
        const SCAR: f32 = 40.0;
        const SWEEP: f32 = 1.3;
        let looks = &self.looks;
        self.blasts.retain_mut(|blast| {
            blast.age += elapsed;
            let part = blast.age / blast.burn;
            if (0.0..1.0).contains(&part) && visible.contains(blast.at[0], blast.at[1]) {
                let mut placed = Placed::new(blast.at);
                placed.at[1] = blast.height;
                // Cepat membesar, lalu menipis.
                placed.scale = blast.size * (0.35 + 0.65 * (part * 3.0).min(1.0));
                placed.fade = (part * 1.6 - 0.6).max(0.0);
                placed.yaw = blast.at[0] * 5.0 + blast.at[1] * 3.0;
                placed.mode = Mode::Clear;
                placed.write(&mut frame.models[looks.props.blast]);
            }
            part < 1.0
        });
        self.scars.retain_mut(|scar| {
            scar.age += elapsed;
            let part = scar.age / SCAR;
            if part < 1.0 && visible.contains(scar.at[0], scar.at[1]) {
                let colour = with_alpha([0.05, 0.035, 0.03], 0.75 * (1.0 - part * part));
                shape_at(
                    &mut frame.shapes,
                    [scar.at[0], 0.02, scar.at[1]],
                    shape::SHADOW,
                    [scar.radius; 2],
                    [0.0; 2],
                    colour,
                );
            }
            part < 1.0
        });
        self.waves.retain_mut(|wave| {
            wave.age += elapsed;
            let part = wave.age / SWEEP;
            if part < 1.0 && visible.contains(wave.at[0], wave.at[1]) {
                let ground = [wave.at[0], 0.04, wave.at[1]];
                let fade = 1.0 - part * part;
                // Tiga cincin yang saling menyusul, dan batas jangkauannya yang tetap terlihat.
                for step in 0..3 {
                    let reach = wave.radius * (part * 1.7 - step as f32 * 0.24).clamp(0.0, 1.0);
                    if reach > 0.0 {
                        let colour = with_alpha(wave.colour, 0.9 * fade);
                        shape_at(&mut frame.shapes, ground, shape::RING, [reach; 2], [0.14, 0.0], colour);
                    }
                }
                let edge = with_alpha([1.0, 1.0, 1.0], 0.55 * fade);
                shape_at(&mut frame.shapes, ground, shape::RING, [wave.radius; 2], [0.05, 0.0], edge);
            }
            part < 1.0
        });
        let blasts = &mut self.blasts;
        self.flying.retain_mut(|shot| {
            shot.age += elapsed;
            let part = shot.age / shot.seconds;
            if part >= 1.0 {
                let size = blast_size(shot.missile);
                if size > 0.0 {
                    let height = if shot.heights[1] > CHEST { shot.heights[1] } else { 0.0 };
                    blasts.push(Blast { at: shot.to, height, size, burn: BURN, age: 0.0 });
                }
                return false;
            }
            let at = [0, 1].map(|axis| shot.from[axis] + (shot.to[axis] - shot.from[axis]) * part);
            if visible.contains(at[0], at[1]) {
                let mut placed = Placed::new(at);
                // Lintasan melengkung: makin jauh sasarannya, makin tinggi. Peluru lurus, bom jatuh.
                let [start, end] = shot.heights;
                let level = start == end;
                let curve = if shot.missile == Missile::Bullet || !level { 0.0 } else { 1.6 };
                let arc = shot.seconds * curve * 4.0 * part * (1.0 - part);
                let sunk = if shot.missile == Missile::Bomb { part * part } else { part };
                placed.at[1] = start + (end - start) * sunk + arc;
                placed.yaw = (shot.to[0] - shot.from[0]).atan2(shot.to[1] - shot.from[1]);
                placed.mode = Mode::Clear;
                placed.write(&mut frame.models[looks.props.missiles[shot.missile as usize]]);
            }
            true
        });
        self.fallen.retain_mut(|body| {
            body.age += elapsed;
            let Some(look) = looks.unit(body.kind) else { return false };
            let clip = looks.skeletons[look.skeleton].clips[Clip::Fall as usize];
            let seconds = f32::from(clip.frames) * CLIP_SECONDS;
            let gone = (body.age - seconds - REST) / FADE;
            if gone >= 1.0 {
                return false;
            }
            if !flat && visible.contains(body.at[0], body.at[1]) {
                let team = looks.team(body.owner);
                let mut placed = Placed::new(body.at);
                (placed.yaw, placed.pose) = (body.yaw, pose(clip, body.age / seconds));
                (placed.colour, placed.pattern) = (team.colour, team.pattern);
                placed.fade = gone.max(0.0);
                let part = (body.age / seconds).min(1.0);
                placed.at[1] = body.altitude * (1.0 - part * part);
                placed.write(&mut frame.models[look.model]);
            }
            true
        });
        self.ruins.retain_mut(|ruin| {
            const SINK: f32 = 0.7;
            const STAY: f32 = 14.0;
            ruin.age += elapsed;
            let Some(look) = looks.buildings.get(usize::from(ruin.kind)) else { return false };
            if visible.contains(ruin.at[0], ruin.at[1]) {
                let team = looks.team(ruin.owner);
                let mut placed = Placed::new(ruin.at);
                (placed.colour, placed.pattern) = (team.colour, team.pattern);
                if ruin.age < SINK {
                    placed.rise = 1.0 - ruin.age / SINK * 0.9;
                    if let Some((model, _)) = looks.building(ruin.founder, ruin.kind, ruin.era, ruin.plain) {
                        placed.write(&mut frame.models[model]);
                    }
                }
                placed.rise = 1.0;
                placed.scale = look.size * 1.1;
                placed.fade = ((ruin.age - STAY + 2.0) / 2.0).max(0.0);
                placed.write(&mut frame.models[looks.props.rubble]);
            }
            ruin.age < STAY
        });
    }

    /// Tanda di peta: jejak musuh yang baru saja hilang, dengan titik-titik ke arah jalannya (`ZAI-2`).
    fn build_marks(&self, now: f64, visible: &Bounds, frame: &mut Frame) {
        for mark in &self.snapshot.marks {
            let at = [mark.x, mark.y].map(|value| value as f32 / TILE as f32);
            let team = self.looks.team(mark.owner);
            if mark.what == mark::CHAIN {
                // Satu potong per petak, dari tepi ke tepi sungai.
                let way = mark.face.map(|part| f32::from(part) / 127.0);
                for step in 0..mark.kind {
                    let along = f32::from(step) - f32::from(mark.kind - 1) / 2.0;
                    let mut placed = Placed::new([at[0] + way[0] * along, at[1] + way[1] * along]);
                    (placed.colour, placed.pattern) = (team.colour, team.pattern);
                    placed.yaw = way[1].atan2(way[0]);
                    if visible.contains(placed.at[0], placed.at[2]) {
                        placed.write(&mut frame.models[self.looks.props.chain]);
                    }
                }
                continue;
            }
            if !visible.contains(at[0], at[1]) {
                continue;
            }
            let fresh = f32::from(mark.part) / 255.0;
            if mark.what == mark::WARHEAD {
                // Batasnya tetap, dan cincin di dalamnya mengecil sampai senjatanya jatuh.
                let (ground, radius) = ([at[0], 0.05, at[1]], f32::from(mark.radius));
                let blink = if mark.kind / 5 % 2 == 0 { 1.0 } else { 0.55 };
                shape_at(&mut frame.shapes, ground, shape::DOT, [radius; 2], [0.0; 2], with_alpha(ALARM, 0.16));
                shape_at(&mut frame.shapes, ground, shape::RING, [radius; 2], [0.16, 0.0], with_alpha(ALARM, blink));
                let left = (radius * fresh).max(0.2);
                shape_at(&mut frame.shapes, ground, shape::RING, [left; 2], [0.1, 0.0], with_alpha([1.0; 3], 0.9));
            }
            if mark.what == mark::PROJECT {
                // Cincin yang terisi sampai selesai, dan butir cahaya yang naik berputar di sekelilingnya.
                let (running, radius) = (mark.kind == 0, f32::from(mark.radius) + 0.6);
                let glow = if running { HOPE } else { [0.6; 3] };
                let (ground, high) = ([at[0], 0.05, at[1]], [at[0], 0.04, at[1]]);
                shape_at(&mut frame.shapes, high, shape::DOT, [radius * 1.25; 2], [0.0; 2], with_alpha(glow, 0.22));
                let ring = with_alpha(ring_colour(team.colour), 0.95);
                shape_at(&mut frame.shapes, ground, shape::RING, [radius + 0.3; 2], [0.1, 0.0], ring);
                shape_at(&mut frame.shapes, ground, shape::PROGRESS, [radius; 2], [0.26, fresh], with_alpha(glow, 1.0));
                let time = (now / 1000.0 / LIGHT_SECONDS).fract() as f32;
                for step in 0..if running { LIGHTS } else { 0 } {
                    let climb = (time + step as f32 / LIGHTS as f32).fract();
                    let turn = (climb * 1.5 + (step % 2) as f32 * 0.5) * std::f32::consts::TAU;
                    let away = radius * (1.0 - 0.55 * climb);
                    let point = [at[0] + turn.cos() * away, 0.3 + climb * 5.0, at[1] + turn.sin() * away];
                    let colour = with_alpha(glow, (1.0 - climb) * 0.95);
                    shape_at(&mut frame.bars, point, shape::SPARK, [0.3 - 0.12 * climb; 2], [0.0; 2], colour);
                }
            }
            if mark.what == mark::TRACE
                && let Some(look) = self.looks.unit(mark.kind)
            {
                let mut placed = Placed::new(at);
                (placed.colour, placed.pattern, placed.mode) = (team.colour, team.pattern, Mode::Clear);
                (placed.yaw, placed.fade) = (heading(mark.face[0], mark.face[1]), 0.45 + 0.4 * (1.0 - fresh));
                placed.at[1] = look.altitude;
                let still = mark.face == [0, 0];
                placed.write(&mut frame.models[look.model]);
                let colour = with_alpha(ring_colour(team.colour), 0.35 + 0.6 * fresh);
                let ring = [at[0], 0.03, at[1]];
                shape_at(&mut frame.shapes, ring, shape::RING, [look.radius + 0.3; 2], [0.06, 0.0], colour);
                for step in 1..=if still { 0 } else { TRACE_DOTS } {
                    let away = look.radius + 0.3 + step as f32 * 0.55;
                    let ahead = [mark.face[0], mark.face[1]].map(|way| f32::from(way) / 127.0 * away);
                    let size = 0.2 - 0.02 * step as f32;
                    let dot = [at[0] + ahead[0], 0.03, at[1] + ahead[1]];
                    shape_at(&mut frame.shapes, dot, shape::DOT, [size; 2], [0.0; 2], colour);
                }
            }
        }
    }

    /// Yang akan terkena kalau pemain mengeklik di sini.
    fn build_aim(&self, frame: &mut Frame) {
        let Some(aim) = self.aim else { return };
        let ground = [aim.at[0], 0.05, aim.at[1]];
        shape_at(&mut frame.shapes, ground, shape::DOT, [aim.radius; 2], [0.0; 2], [1.0, 0.85, 0.3, 0.14]);
        shape_at(&mut frame.shapes, ground, shape::RING, [aim.radius; 2], [0.12, 0.0], [1.0, 0.85, 0.3, 0.95]);
    }

    /// Tempat yang ditunjuk pelajaran. Tepi gelapnya membuatnya terbaca di salju dan di rumput.
    fn build_guide(&self, now: f64, frame: &mut Frame) {
        let Some(guide) = self.guide else { return };
        let ground = [guide.at[0], 0.06, guide.at[1]];
        let mut ring = |radius: f32, width: f32, colour: [f32; 4]| {
            shape_at(&mut frame.shapes, ground, shape::RING, [radius; 2], [width, 0.0], colour);
        };
        ring(guide.radius + 0.08, 0.3, [0.05, 0.07, 0.12, 0.75]);
        ring(guide.radius, 0.16, [1.0, 1.0, 1.0, 1.0]);
        if !guide.still {
            let wave = (now / GUIDE_MS).fract() as f32;
            ring(guide.radius + wave * 1.6, 0.14, [1.0, 1.0, 1.0, 1.0 - wave]);
        }
    }

    fn build_ghost(&self, frame: &mut Frame) {
        let Some(ghost) = self.ghost else { return };
        let Some(look) = self.looks.buildings.get(usize::from(ghost.kind)) else { return };
        let own = self.snapshot.buildings.iter().filter(|building| building.owner == ghost.owner);
        let age = own.map(|building| building.age).max().unwrap_or(1);
        let Some((model, _)) = self.looks.building(ghost.owner, ghost.kind, age, false) else { return };
        let half = look.size / 2.0;
        let at = [ghost.x as f32 + half, ghost.y as f32 + half];
        let mut placed = Placed::new(at);
        placed.mode = if ghost.allowed { Mode::GhostAllowed } else { Mode::GhostBlocked };
        placed.write(&mut frame.models[model]);
        let colour = if ghost.allowed { [0.25, 1.0, 0.35, 0.95] } else { [1.0, 0.2, 0.12, 0.95] };
        shape_at(&mut frame.shapes, [at[0], 0.04, at[1]], shape::FRAME, [half + 0.06; 2], [0.1, 0.0], colour);
    }
}

/// Laju benda yang ditembakkan, dalam petak per detik.
const fn speed(missile: Missile) -> f32 {
    match missile {
        Missile::Bomb => 5.0,
        Missile::Bolt | Missile::Stone => 16.0,
        Missile::Arrow => 20.0,
        Missile::Rocket => 22.0,
        Missile::Shell => 30.0,
        Missile::Bullet => 45.0,
    }
}

/// Garis tengah ledakannya dalam petak, atau 0 kalau tidak meledak.
const fn blast_size(missile: Missile) -> f32 {
    match missile {
        Missile::Bomb => 2.4,
        Missile::Shell => 1.0,
        Missile::Rocket => 0.8,
        Missile::Bolt | Missile::Stone | Missile::Arrow | Missile::Bullet => 0.0,
    }
}

/// Kedip pada yang lumpuh.
const SPARK: [f32; 3] = [0.35, 0.9, 1.0];
/// Cahaya proyek Superinteligensi Selaras: warnanya, banyak butirnya, dan lama satu butir naik, detik.
const HOPE: [f32; 3] = [0.6, 1.0, 0.86];
const LIGHTS: usize = 14;
const LIGHT_SECONDS: f64 = 4.0;
/// Hempasan ledakan, dan lingkaran peringatan sebelum senjatanya jatuh.
const FIRE: [f32; 3] = [1.0, 0.55, 0.18];
const ALARM: [f32; 3] = [1.0, 0.16, 0.1];
/// Lama ledakan peluru biasa, detik.
const BURN: f32 = 0.45;
/// Senjata strategis mulai terlihat di ketinggian ini, sekian persepuluh detik sebelum jatuh.
const SKY: f32 = 16.0;
const FALL_TENTHS: u8 = 11;
const SHADE: [f32; 4] = [0.02, 0.03, 0.05, 0.62];

fn shape_at(list: &mut Vec<f32>, at: [f32; 3], kind: f32, size: [f32; 2], fill: [f32; 2], colour: [f32; 4]) {
    list.extend([at[0], at[1], at[2], kind, size[0], size[1], fill[0], fill[1]]);
    list.extend(colour);
}

const fn with_alpha([red, green, blue]: [f32; 3], alpha: f32) -> [f32; 4] {
    [red, green, blue, alpha]
}

/// Cincin pilihan memakai warna pemain yang diterangkan, supaya terbaca di rumput gelap.
fn ring_colour(colour: [f32; 3]) -> [f32; 3] {
    colour.map(|value| value * 0.45 + 0.55)
}

fn health_colour(part: f32) -> [f32; 4] {
    let (red, green) = if part > 0.5 { (2.0 - part * 2.0, 0.75) } else { (0.95, part * 1.5) };
    [red * 0.9, green, 0.08, 1.0]
}

/// Selisih sudut terpendek, dari −π sampai π.
fn shortest_turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
