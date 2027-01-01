//! Matriks 3×4 secukupnya untuk rangka dan bentuk.

use crate::recipe::Vec3;

/// Baris demi baris; kolom keempat adalah geserannya.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat(pub [[f32; 4]; 3]);

impl Mat {
    pub const ONE: Self = Self([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);

    pub const NONE: Self = Self([[0.0; 4]; 3]);

    pub const fn shift([x, y, z]: Vec3) -> Self {
        Self([[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, y], [0.0, 0.0, 1.0, z]])
    }

    /// Putaran x, lalu y, lalu z, dalam derajat.
    pub fn turn(degrees: Vec3) -> Self {
        let [(sx, cx), (sy, cy), (sz, cz)] = degrees.map(|angle| angle.to_radians().sin_cos());
        let x = Self([[1.0, 0.0, 0.0, 0.0], [0.0, cx, -sx, 0.0], [0.0, sx, cx, 0.0]]);
        let y = Self([[cy, 0.0, sy, 0.0], [0.0, 1.0, 0.0, 0.0], [-sy, 0.0, cy, 0.0]]);
        let z = Self([[cz, -sz, 0.0, 0.0], [sz, cz, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);
        z.times(y).times(x)
    }

    pub fn times(self, other: Self) -> Self {
        Self(std::array::from_fn(|row| {
            std::array::from_fn(|column| {
                let sum: f32 = (0..3).map(|k| self.0[row][k] * other.0[k][column]).sum();
                if column == 3 { sum + self.0[row][3] } else { sum }
            })
        }))
    }

    pub fn point(&self, at: Vec3) -> Vec3 {
        self.0.map(|row| row[0] * at[0] + row[1] * at[1] + row[2] * at[2] + row[3])
    }

    pub fn direction(&self, way: Vec3) -> Vec3 {
        self.0.map(|row| row[0] * way[0] + row[1] * way[1] + row[2] * way[2])
    }
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn unit(a: Vec3) -> Vec3 {
    let length = dot(a, a).sqrt().max(1.0e-9);
    a.map(|value| value / length)
}

/// Angka setengah presisi. Cukup untuk pose: ketelitiannya sekitar seperseribu petak.
pub fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff).cast_signed() - 127 + 15;
    if exponent <= 0 {
        return sign;
    }
    if exponent >= 31 {
        return sign | 0x7bff;
    }
    // Dibulatkan ke terdekat; kelebihan mantisa naik ke eksponen dengan benar.
    let rounded = (exponent.cast_unsigned() << 10) + (((bits & 0x007f_ffff) + 0x1000) >> 13);
    sign | rounded.min(0x7bff) as u16
}
