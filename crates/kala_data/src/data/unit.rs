use super::{Cost, DataError, GameData, in_range, invalid};
use serde::{Deserialize, Serialize};

/// Kelas unit §3.3. Urutannya menjadi nomor di snapshot, jadi kelas baru ditambah di belakang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum UnitClass {
    Inf,
    Acv,
    Rng,
    Cav,
    Sge,
    Nav,
    Air,
    Sup,
    /// Pekerja.
    Civ,
}

impl UnitClass {
    pub const COUNT: usize = 9;
    /// Kelas di matriks §5.3, menurut urutan kolomnya.
    pub const LAND: [Self; 5] = [Self::Inf, Self::Acv, Self::Rng, Self::Cav, Self::Sge];
    /// Kelas yang naik lewat peningkatan lini (`ZMN-2`). SUP dan pekerja tidak punya lini.
    #[must_use]
    pub const fn has_line(self) -> bool {
        !matches!(self, Self::Sup | Self::Civ)
    }
}

/// Stat dasar satu kelas (§5.2). Semua angka bilangan bulat (`DATA-2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitStats {
    pub class: UnitClass,
    #[serde(default)]
    pub cost: Cost,
    pub hp: i32,
    #[serde(default)]
    pub attack: i32,
    /// Jeda antarserangan dalam tick.
    #[serde(default)]
    pub cooldown: i32,
    /// Seperseribu petak.
    #[serde(default)]
    pub range: i32,
    /// Jari-jari percikan, seperseribu petak. Nol berarti hanya mengenai sasaran.
    #[serde(default)]
    pub splash: i32,
    /// Seperseribu petak per detik.
    pub speed: i32,
    #[serde(default)]
    pub armor: i32,
    pub train_seconds: i32,
    /// Populasi tempur (`EKO-4`).
    pub population: i32,
    /// Petak.
    pub sight: i32,
    /// Jari-jari badan, seperseribu petak.
    pub radius: i32,
}

impl UnitStats {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let name = format!("{:?}", self.class);
        let check = |field, value, min, max| in_range(&name, field, value, min, max);
        // Batas atas kecepatan menjaga unit tidak melompati satu petak penuh dalam satu tick.
        check("speed", self.speed, 1, 9_000)?;
        // Kisi saling menghindar berpetak 2x2, jadi badan tidak boleh lebih lebar dari itu.
        check("radius", self.radius, 50, 900)?;
        check("hp", self.hp, 1, 100_000)?;
        check("attack", self.attack, 0, 10_000)?;
        check("cooldown", self.cooldown, i32::from(self.attack > 0), 600)?;
        check("range", self.range, 0, 20_000)?;
        check("splash", self.splash, 0, 3_000)?;
        check("armor", self.armor, 0, 1_000)?;
        check("train_seconds", self.train_seconds, 1, 600)?;
        check("population", self.population, 0, 10)?;
        check("sight", self.sight, 1, 20)?;
        self.cost.validate(&name)
    }
}

/// Satu unit di lini §3.3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitDef {
    pub id: String,
    pub class: UnitClass,
    pub age: u8,
    /// Mengganti jarak pandang kelasnya.
    #[serde(default)]
    pub sight: Option<i32>,
    #[serde(default)]
    pub heal: Option<Heal>,
    /// Radius suplai yang menghentikan atrisi, petak. 0 berarti bukan unit suplai (`EKO-18`).
    #[serde(default)]
    pub supply: i32,
    /// Unit yang bisa diangkut.
    #[serde(default)]
    pub hold: Option<Hold>,
    /// Kendaraan di luar SGE, NAV, dan AIR, yang selalu dihitung kendaraan (`EKO-8`).
    #[serde(default)]
    pub vehicle: bool,
    /// `false` untuk unit yang datanya ada tetapi belum bisa dilatih.
    #[serde(default = "yes")]
    pub offered: bool,
}

/// Muatan bangunan atau kendaraan. Unit memakai tempat sebanyak populasinya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub capacity: u8,
    pub classes: Vec<UnitClass>,
}

impl Hold {
    pub(crate) fn validate(&self, item: &str) -> Result<(), DataError> {
        in_range(item, "capacity", self.capacity.into(), 1, 200)?;
        if self.classes.is_empty() {
            return invalid(item, "muatannya tidak menerima kelas apa pun");
        }
        Ok(())
    }
}

impl UnitDef {
    pub(crate) fn validate(&self) -> Result<(), DataError> {
        in_range(&self.id, "zaman", self.age.into(), 1, GameData::AGES.into())?;
        in_range(&self.id, "supply", self.supply, 0, 30)?;
        self.hold.as_ref().map_or(Ok(()), |hold| hold.validate(&self.id))
    }
}

pub(crate) const fn yes() -> bool {
    true
}

/// Kemampuan menyembuhkan unit kawan di sekitar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heal {
    pub hp_per_second: i32,
    /// Petak.
    pub radius: i32,
}

/// Matriks pengganda §5.3 dalam persen. Kolomnya INF, ACV, RNG, CAV, SGE, lalu bangunan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Matrix {
    pub rows: Vec<(UnitClass, [i32; 6])>,
    /// Untuk pasangan yang tidak ada di §5.3, misalnya sasaran pekerja.
    pub other: i32,
}

impl Matrix {
    #[must_use]
    pub fn versus_unit(&self, attacker: UnitClass, target: UnitClass) -> i32 {
        let column = UnitClass::LAND.iter().position(|class| *class == target);
        column.and_then(|column| self.row(attacker).map(|row| row[column])).unwrap_or(self.other)
    }

    #[must_use]
    pub fn versus_building(&self, attacker: UnitClass) -> i32 {
        self.row(attacker).map_or(self.other, |row| row[5])
    }

    fn row(&self, attacker: UnitClass) -> Option<&[i32; 6]> {
        self.rows.iter().find(|(class, _)| *class == attacker).map(|(_, row)| row)
    }

    pub(crate) fn validate(&self) -> Result<(), DataError> {
        for class in UnitClass::LAND {
            let Some(row) = self.row(class) else { return invalid("matrix.ron", format!("baris {class:?} tidak ada")) };
            row.iter().try_for_each(|value| in_range("matrix.ron", "pengganda", *value, 1, 1_000))?;
        }
        in_range("matrix.ron", "other", self.other, 1, 1_000)
    }
}
