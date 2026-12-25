//! Kamera miring khas RTS (`KEP-7`). Satu satuan dunia adalah satu petak, sumbu y ke atas.

/// Kemiringan kamera terhadap tanah, dalam radian. Gambar datar unit memakai sudut yang sama.
pub(crate) const PITCH: f32 = 0.95;
const FIELD_OF_VIEW: f32 = 0.56;
const NEAR: f32 = 1.0;
const FAR: f32 = 400.0;
const CLOSEST: f32 = 10.0;
const FARTHEST: f32 = 130.0;
/// Pada jarak ini unit setinggi 1,2 petak tampil sekitar 40 piksel di layar setinggi 900 (`SENI-1`).
const DEFAULT_DISTANCE: f32 = 47.0;

/// Kotak tanah yang terlihat, dalam petak.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Bounds {
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.min[0] && x <= self.max[0] && y >= self.min[1] && y <= self.max[1]
    }

    /// Kotak lain seluruhnya ada di dalam kotak ini.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        self.contains(other.min[0], other.min[1]) && self.contains(other.max[0], other.max[1])
    }
}

#[derive(Debug, Clone)]
pub struct Camera {
    focus: [f32; 2],
    distance: f32,
    viewport: [f32; 2],
    map_size: f32,
}

impl Camera {
    #[must_use]
    pub fn new(map_size: u16) -> Self {
        let map_size = f32::from(map_size);
        Self { focus: [map_size / 2.0; 2], distance: DEFAULT_DISTANCE, viewport: [1.0, 1.0], map_size }
    }

    /// Ukuran kanvas dalam piksel CSS, sama dengan satuan posisi penunjuk.
    pub fn resize(&mut self, width: f32, height: f32) {
        self.viewport = [width.max(1.0), height.max(1.0)];
    }

    #[must_use]
    pub const fn focus(&self) -> [f32; 2] {
        self.focus
    }

    /// Menggeser pandangan sejauh sekian piksel layar.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let tiles_per_pixel = 2.0 * self.distance * (FIELD_OF_VIEW / 2.0).tan() / self.viewport[1];
        // Tanah terlihat miring, jadi gerak vertikal menempuh jarak lebih jauh.
        self.look_at(self.focus[0] + dx * tiles_per_pixel, self.focus[1] + dy * tiles_per_pixel / PITCH.sin());
    }

    pub fn look_at(&mut self, x: f32, y: f32) {
        self.focus = [x.clamp(0.0, self.map_size), y.clamp(0.0, self.map_size)];
    }

    /// Mendekat atau menjauh sambil menjaga titik tanah di bawah penunjuk tetap di tempatnya.
    pub fn zoom(&mut self, factor: f32, x: f32, y: f32) {
        let before = self.ground_at(x, y);
        self.distance = (self.distance * factor).clamp(CLOSEST, FARTHEST);
        if let (Some(before), Some(after)) = (before, self.ground_at(x, y)) {
            self.look_at(self.focus[0] + before[0] - after[0], self.focus[1] + before[1] - after[1]);
        }
    }

    fn eye(&self) -> [f32; 3] {
        [self.focus[0], self.distance * PITCH.sin(), self.focus[1] + self.distance * PITCH.cos()]
    }

    /// Piksel CSS per petak di tengah layar.
    #[must_use]
    pub fn pixels_per_tile(&self) -> f32 {
        self.viewport[1] / (2.0 * self.distance * (FIELD_OF_VIEW / 2.0).tan())
    }

    /// Posisi satu titik dunia di layar, dalam piksel CSS.
    #[must_use]
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let m = self.view_projection();
        let row = |r: usize| m[0][r] * point[0] + m[1][r] * point[1] + m[2][r] * point[2] + m[3][r];
        let w = row(3);
        let [width, height] = self.viewport;
        (w > 0.0).then(|| [(row(0) / w + 1.0) / 2.0 * width, (1.0 - row(1) / w) / 2.0 * height])
    }

    /// Titik tanah di bawah satu posisi layar.
    #[must_use]
    pub fn ground_at(&self, x: f32, y: f32) -> Option<[f32; 2]> {
        self.plane_at(x, y, 0.0)
    }

    /// Titik pada bidang datar setinggi `height` di bawah satu posisi layar.
    #[must_use]
    pub fn plane_at(&self, x: f32, y: f32, height: f32) -> Option<[f32; 2]> {
        let half = (FIELD_OF_VIEW / 2.0).tan();
        let right = (2.0 * x / self.viewport[0] - 1.0) * half * self.viewport[0] / self.viewport[1];
        let up = (1.0 - 2.0 * y / self.viewport[1]) * half;
        // Sumbu kamera: kanan (1,0,0), atas (0, cos, -sin), depan (0, -sin, -cos).
        let (sin, cos) = PITCH.sin_cos();
        let ray = [right, up * cos - sin, -up * sin - cos];
        if ray[1] >= -0.001 {
            return None;
        }
        let eye = self.eye();
        let distance = (height - eye[1]) / ray[1];
        Some([eye[0] + ray[0] * distance, eye[2] + ray[2] * distance])
    }

    /// Empat sudut layar di tanah, searah jarum jam dari kiri atas.
    #[must_use]
    pub fn corners(&self) -> [[f32; 2]; 4] {
        let [width, height] = self.viewport;
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
            .map(|(x, y)| self.ground_at(x, y).unwrap_or([if x == 0.0 { 0.0 } else { self.map_size }, 0.0]))
    }

    /// Bagian tanah yang terlihat, ditambah ruang untuk benda tinggi di tepi layar.
    #[must_use]
    pub fn visible(&self) -> Bounds {
        const MARGIN: f32 = 3.0;
        let mut bounds = Bounds { min: [f32::MAX; 2], max: [f32::MIN; 2] };
        for corner in self.corners() {
            for axis in 0..2 {
                bounds.min[axis] = bounds.min[axis].min(corner[axis] - MARGIN);
                bounds.max[axis] = bounds.max[axis].max(corner[axis] + MARGIN);
            }
        }
        bounds
    }

    /// Matriks dunia ke layar, per kolom, dengan kedalaman 0 sampai 1.
    #[must_use]
    pub fn view_projection(&self) -> [[f32; 4]; 4] {
        let eye = self.eye();
        let (sin, cos) = PITCH.sin_cos();
        let (right, up, back) = ([1.0, 0.0, 0.0], [0.0, cos, -sin], [0.0, sin, cos]);
        let dot = |a: [f32; 3]| a[0] * eye[0] + a[1] * eye[1] + a[2] * eye[2];
        let scale_y = 1.0 / (FIELD_OF_VIEW / 2.0).tan();
        let scale_x = scale_y * self.viewport[1] / self.viewport[0];
        let depth = FAR / (NEAR - FAR);
        let column = |axis: usize| [scale_x * right[axis], scale_y * up[axis], depth * back[axis], -back[axis]];
        let offset = [-scale_x * dot(right), -scale_y * dot(up), -depth * dot(back) + depth * NEAR, dot(back)];
        [column(0), column(1), column(2), offset]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(camera: &Camera, point: [f32; 3]) -> [f32; 2] {
        camera.project(point).unwrap()
    }

    fn camera() -> Camera {
        let mut camera = Camera::new(256);
        camera.resize(1600.0, 900.0);
        camera
    }

    #[test]
    fn ui_3_click_position_matches_what_is_drawn() {
        let camera = camera();
        for (x, y) in [(800.0, 450.0), (10.0, 880.0), (1500.0, 40.0), (300.0, 200.0)] {
            let ground = camera.ground_at(x, y).unwrap();
            let screen = project(&camera, [ground[0], 0.0, ground[1]]);
            assert!((screen[0] - x).abs() < 0.1 && (screen[1] - y).abs() < 0.1, "{x},{y} menjadi {screen:?}");
        }
    }

    #[test]
    fn ui_3_zoom_keeps_the_point_under_the_pointer() {
        let mut camera = camera();
        let before = camera.ground_at(1100.0, 300.0).unwrap();
        camera.zoom(0.6, 1100.0, 300.0);
        let after = camera.ground_at(1100.0, 300.0).unwrap();
        assert!((before[0] - after[0]).abs() < 0.01 && (before[1] - after[1]).abs() < 0.01);
    }

    #[test]
    fn ui_3_camera_stays_on_the_map() {
        let mut camera = camera();
        camera.pan(-1.0e6, 1.0e6);
        assert_eq!(camera.focus(), [0.0, 256.0]);
        camera.zoom(0.0001, 0.0, 0.0);
        camera.zoom(1.0e6, 0.0, 0.0);
        assert!(camera.focus().iter().all(|value| (0.0..=256.0).contains(value)));
    }

    #[test]
    fn seni_1_default_zoom_shows_units_about_40_pixels_tall() {
        let camera = camera();
        let [x, y] = camera.focus();
        let height = project(&camera, [x, 0.0, y])[1] - project(&camera, [x, 1.2, y])[1];
        // Dilihat dari atas, tinggi 1,2 petak memendek sebesar cos(kemiringan); badan menambah sisanya.
        let body = project(&camera, [x, 0.0, y + 0.35])[1] - project(&camera, [x, 0.0, y - 0.35])[1];
        assert!((35.0..50.0).contains(&(height + body)), "{}", height + body);
    }
}
