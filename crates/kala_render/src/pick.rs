//! Mencari apa yang ada di bawah kursor atau di dalam kotak pilih (`UI-3`).

use crate::{Camera, Scene};
use kala_data::BuildingView;

/// Jarak klik terjauh dari tengah badan unit, dalam piksel CSS.
const REACH: f32 = 14.0;

impl Scene {
    /// Entitas di bawah satu posisi layar, atau 0. Unit didahulukan dari bangunan.
    #[must_use]
    pub fn pick(&self, camera: &Camera, x: f32, y: f32) -> u32 {
        let scale = camera.pixels_per_tile();
        let near = self.shown_units().filter_map(|(id, _, look, at)| {
            let [sx, sy] = camera.project([at[0], look.altitude + look.height * 0.5, at[1]])?;
            // Badan lebih tinggi daripada lebarnya.
            let reach = (look.radius * scale).max(REACH);
            let away = ((sx - x) / reach).hypot((sy - y) / (reach * 1.35));
            (away <= 1.0).then_some((id, away))
        });
        let unit = near.min_by(|a, b| a.1.total_cmp(&b.1));
        unit.map(|(id, _)| id).or_else(|| self.building_at(camera, x, y).map(|building| building.id)).unwrap_or(0)
    }

    fn building_at(&self, camera: &Camera, x: f32, y: f32) -> Option<&BuildingView> {
        self.snapshot().buildings.iter().find(|building| {
            let size = self.looks().buildings[usize::from(building.kind)].size;
            let dress = self.looks().building(building.founder, building.kind, building.age, building.plain);
            let Some((_, height)) = dress else { return false };
            let (left, top) = (f32::from(building.x), f32::from(building.y));
            // Dinding menutupi petak di belakangnya, jadi beberapa ketinggian ikut diperiksa.
            [0.0, 0.35, 0.7].into_iter().any(|part| {
                let at = camera.plane_at(x, y, height.min(2.6) * part);
                at.is_some_and(|[x, y]| x >= left && x <= left + size && y >= top && y <= top + size)
            })
        })
    }

    /// Unit milik `player` di dalam kotak layar. Petarung didahulukan bersama
    /// pendukungnya, lalu pekerja, lalu pendukung saja.
    #[must_use]
    pub fn pick_box(&self, camera: &Camera, player: u8, from: [f32; 2], to: [f32; 2]) -> Vec<u32> {
        let inside = |axis: usize, value: f32| value >= from[axis].min(to[axis]) && value <= from[axis].max(to[axis]);
        let mut found = Vec::new();
        for (id, view, look, at) in self.shown_units().filter(|(_, view, ..)| view.owner == player) {
            let screen = camera.project([at[0], look.altitude + look.height * 0.5, at[1]]);
            if screen.is_some_and(|screen| inside(0, screen[0]) && inside(1, screen[1])) {
                debug_assert_eq!(view.owner, player);
                found.push((id, look));
            }
        }
        let fighting = found.iter().any(|(_, look)| look.fighter);
        let working = !fighting && found.iter().any(|(_, look)| !look.soldier);
        found.into_iter().filter(|(_, look)| look.soldier != working).map(|(id, _)| id).collect()
    }

    /// Semua unit sejenis milik pemain yang sama di layar, untuk klik ganda.
    #[must_use]
    pub fn pick_same(&self, camera: &Camera, id: u32) -> Vec<u32> {
        let Some(sample) = self.snapshot().units.iter().find(|unit| unit.id == id).copied() else { return vec![id] };
        let visible = camera.visible();
        let same = self.shown_units().filter(|(_, view, _, at)| {
            view.kind == sample.kind && view.owner == sample.owner && visible.contains(at[0], at[1])
        });
        same.map(|(id, ..)| id).collect()
    }

    /// Semua tentara pemain ini, di mana pun.
    #[must_use]
    pub fn army(&self, player: u8) -> Vec<u32> {
        self.shown_units()
            .filter(|(_, view, look, _)| view.owner == player && look.soldier)
            .map(|(id, ..)| id)
            .collect()
    }
}
