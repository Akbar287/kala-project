//! Mengubah snapshot 10 kali per detik menjadi gerak halus di setiap frame.

use crate::{Bounds, Model, mesh::linear};
use kala_data::{EntityId, Snapshot, SnapshotError, TICKS_PER_SECOND, TILE, UnitClass};

/// Jumlah angka per benda: posisi 3, ukuran 1, arah 2, langkah 2, warna 3, terang 1.
pub const INSTANCE_FLOATS: usize = 12;
const TICK_MS: f64 = 1000.0 / TICKS_PER_SECOND as f64;
/// Panjang satu siklus langkah kaki, dalam petak.
const STRIDE: f32 = 1.3;

/// Warna pemain. Daftar lengkap 12 warna beserta pola panjinya menyusul di M1 (`UI-4`).
const PLAYER_COLOURS: [u32; 4] = [0x0026_6fc4, 0x00d5_4a2b, 0x00e8_b321, 0x0021_9a7a];

/// Data benda untuk satu model, siap dikirim ke GPU.
#[derive(Debug, Clone, Default)]
pub struct Instances(pub Vec<f32>);

impl Instances {
    #[must_use]
    pub const fn count(&self) -> usize {
        self.0.len() / INSTANCE_FLOATS
    }

    fn push(&mut self, position: [f32; 2], scale: f32, yaw: f32, step: [f32; 2], colour: [f32; 3], light: f32) {
        let (sin, cos) = yaw.sin_cos();
        let [r, g, b] = colour;
        self.0.extend([position[0], 0.0, position[1], scale, cos, sin, step[0], step[1], r, g, b, light]);
    }
}

/// Benda bergerak untuk satu frame.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub infantry: Instances,
    pub cavalry: Instances,
}

#[derive(Debug, Clone, Copy, Default)]
struct UnitView {
    id: Option<u32>,
    class: u8,
    owner: u8,
    from: [f32; 2],
    to: [f32; 2],
    drawn: [f32; 2],
    yaw: f32,
    yaw_target: f32,
    phase: f32,
    swing: f32,
}

#[derive(Debug, Default)]
pub struct Scene {
    snapshot: Snapshot,
    received_at: f64,
    /// Satu baris per slot entitas.
    views: Vec<UnitView>,
}

impl Scene {
    /// Menerima snapshot baru. Gerak dilanjutkan dari posisi yang sedang tampil, jadi kedatangan
    /// yang tidak rata tidak membuat unit tersentak.
    pub fn receive(&mut self, bytes: &[u8], now: f64) -> Result<(), SnapshotError> {
        self.snapshot.read(bytes)?;
        self.received_at = now;
        let snapshot = &self.snapshot;
        let highest = snapshot.ids.iter().map(|id| EntityId(*id).slot() as usize + 1).max().unwrap_or(0);
        if self.views.len() < highest {
            self.views.resize(highest, UnitView::default());
        }
        for (index, &id) in snapshot.ids.iter().enumerate() {
            let [class, owner, face_x, face_y] = snapshot.looks[index];
            let to = [snapshot.x[index], snapshot.y[index]].map(|value| value as f32 / TILE as f32);
            let yaw = f32::from(face_x.cast_signed()).atan2(f32::from(face_y.cast_signed()));
            let view = &mut self.views[EntityId(id).slot() as usize];
            if view.id == Some(id) {
                (view.from, view.to, view.yaw_target) = (view.drawn, to, yaw);
            } else {
                *view = UnitView { id: Some(id), from: to, to, drawn: to, yaw, yaw_target: yaw, ..*view };
                view.phase = (id % 16) as f32 / 16.0;
            }
            (view.class, view.owner) = (class, owner);
        }
        Ok(())
    }

    #[must_use]
    pub const fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Menyusun semua unit yang terlihat pada waktu `now`. `elapsed` adalah lama frame dalam detik.
    pub fn build(&mut self, now: f64, elapsed: f32, visible: &Bounds, frame: &mut Frame) {
        frame.infantry.0.clear();
        frame.cavalry.0.clear();
        let progress = ((now - self.received_at) / TICK_MS).clamp(0.0, 1.0) as f32;
        let turn = (elapsed * 10.0).min(1.0);
        for id in &self.snapshot.ids {
            let view = &mut self.views[EntityId(*id).slot() as usize];
            let previous = view.drawn;
            view.drawn = [0, 1].map(|axis| view.from[axis] + (view.to[axis] - view.from[axis]) * progress);
            let moved = (view.drawn[0] - previous[0]).hypot(view.drawn[1] - previous[1]);
            view.phase = (view.phase + moved / STRIDE).fract();
            let walking = (view.to[0] - view.from[0]).hypot(view.to[1] - view.from[1]) > 0.02;
            view.swing += (f32::from(u8::from(walking)) - view.swing) * turn;
            view.yaw += shortest_turn(view.yaw, view.yaw_target) * turn;
            if !visible.contains(view.drawn[0], view.drawn[1]) {
                continue;
            }
            let list = if view.class == UnitClass::Cav as u8 { &mut frame.cavalry } else { &mut frame.infantry };
            let colour = linear(PLAYER_COLOURS[usize::from(view.owner) % PLAYER_COLOURS.len()]);
            let light = 0.94 + (*id % 7) as f32 * 0.02;
            list.push(view.drawn, 1.0, view.yaw, [view.phase, view.swing], colour, light);
        }
    }

    /// Menyebar batu dan pohon di petak yang terhalang. Hanya disusun sekali per peta.
    #[must_use]
    pub fn obstacles(size: u16, blocked: &[u8]) -> [(Model, Instances); 2] {
        let (mut rocks, mut pines) = (Instances::default(), Instances::default());
        for (index, _) in blocked.iter().enumerate().filter(|(_, blocked)| **blocked != 0) {
            let (x, y) = (index % usize::from(size), index / usize::from(size));
            // Cukup acak untuk hiasan, dan selalu sama untuk petak yang sama.
            let noise = |salt: u32| {
                let mixed = (index as u32 ^ salt).wrapping_mul(0x9e37_79b1);
                ((mixed ^ (mixed >> 15)).wrapping_mul(0x85eb_ca77) >> 16) as f32 / 65_536.0
            };
            let position = [x as f32 + 0.35 + noise(1) * 0.3, y as f32 + 0.35 + noise(2) * 0.3];
            let (yaw, light) = (noise(3) * std::f32::consts::TAU, 0.85 + noise(4) * 0.3);
            // Satu gugusan memakai jenis yang sama, jadi terbaca sebagai hutan atau bukit batu.
            let is_forest = ((x / 9) * 7 + (y / 9) * 13) % 5 != 0;
            let list = if is_forest { &mut pines } else { &mut rocks };
            list.push(position, 0.85 + noise(5) * 0.45, yaw, [0.0, 0.0], [1.0; 3], light);
        }
        [(Model::Rock, rocks), (Model::Pine, pines)]
    }
}

/// Selisih sudut terpendek, dari −π sampai π.
fn shortest_turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;
    use kala_data::{SnapshotHeader, SnapshotWriter};

    const EVERYWHERE: Bounds = Bounds { min: [-1.0e9; 2], max: [1.0e9; 2] };

    fn snapshot(id: EntityId, x: i32) -> Vec<u8> {
        let mut out = Vec::new();
        let mut writer = SnapshotWriter::begin(&mut out, SnapshotHeader { count: 1, ..SnapshotHeader::default() });
        writer.ids([id.0].into_iter());
        writer.positions([x * TILE].into_iter());
        writer.positions([0].into_iter());
        writer.looks([(UnitClass::Inf, 0, 127, 0)].into_iter());
        out
    }

    fn drawn_x(scene: &mut Scene, now: f64) -> f32 {
        let mut frame = Frame::default();
        scene.build(now, 0.016, &EVERYWHERE, &mut frame);
        assert_eq!(frame.infantry.count(), 1);
        frame.infantry.0[0]
    }

    #[test]
    fn kep_4_motion_is_smooth_between_ticks() {
        let id = EntityId::new(3, 0);
        let mut scene = Scene::default();
        scene.receive(&snapshot(id, 10), 0.0).unwrap();
        assert_eq!(drawn_x(&mut scene, 0.0), 10.0);
        scene.receive(&snapshot(id, 12), 100.0).unwrap();
        assert_eq!(drawn_x(&mut scene, 100.0), 10.0);
        assert_eq!(drawn_x(&mut scene, 150.0), 11.0);
        assert_eq!(drawn_x(&mut scene, 200.0), 12.0);
        assert_eq!(drawn_x(&mut scene, 900.0), 12.0, "berhenti di posisi terakhir kalau snapshot terlambat");
    }

    #[test]
    fn kep_4_late_snapshot_continues_from_the_drawn_position() {
        let id = EntityId::new(0, 0);
        let mut scene = Scene::default();
        scene.receive(&snapshot(id, 0), 0.0).unwrap();
        scene.receive(&snapshot(id, 2), 100.0).unwrap();
        assert_eq!(drawn_x(&mut scene, 150.0), 1.0);
        scene.receive(&snapshot(id, 4), 150.0).unwrap();
        assert_eq!(drawn_x(&mut scene, 150.0), 1.0);
    }

    #[test]
    fn tek_6_reused_slot_does_not_slide_from_the_old_unit() {
        let mut scene = Scene::default();
        scene.receive(&snapshot(EntityId::new(0, 0), 0), 0.0).unwrap();
        scene.receive(&snapshot(EntityId::new(0, 1), 50), 100.0).unwrap();
        assert_eq!(drawn_x(&mut scene, 100.0), 50.0);
    }

    #[test]
    fn tek_14_units_outside_the_view_are_not_drawn() {
        let mut scene = Scene::default();
        scene.receive(&snapshot(EntityId::new(0, 0), 90), 0.0).unwrap();
        let mut frame = Frame::default();
        scene.build(0.0, 0.016, &Bounds { min: [0.0; 2], max: [50.0; 2] }, &mut frame);
        assert_eq!(frame.infantry.count() + frame.cavalry.count(), 0);
    }
}
