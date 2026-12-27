use super::{Boon, BuildingKind, Cost, DataError, Edge, GameData, Kin, Knack, Role, boon::Bearer, in_range, invalid};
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

    pub const ALL: [Self; Self::COUNT] =
        [Self::Inf, Self::Acv, Self::Rng, Self::Cav, Self::Sge, Self::Nav, Self::Air, Self::Sup, Self::Civ];

    /// Kunci teksnya.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Inf => "class-infantry",
            Self::Acv => "class-anticavalry",
            Self::Rng => "class-ranged",
            Self::Cav => "class-cavalry",
            Self::Sge => "class-siege",
            Self::Nav => "class-naval",
            Self::Air => "class-air",
            Self::Sup => "class-support",
            Self::Civ => "class-civilian",
        }
    }
}

/// Medan yang bisa dilewati satu unit (§4.4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Travel {
    #[default]
    Land,
    /// Kapal kecil: perairan dangkal dan laut dalam.
    Boat,
    /// Kapal besar: hanya laut dalam.
    Ship,
    /// Pesawat: ke mana saja di dalam peta.
    Air,
}

impl Travel {
    pub const ALL: [Self; 4] = [Self::Land, Self::Boat, Self::Ship, Self::Air];

    #[must_use]
    pub const fn is_water(self) -> bool {
        matches!(self, Self::Boat | Self::Ship)
    }

    #[must_use]
    pub const fn is_air(self) -> bool {
        matches!(self, Self::Air)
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
    /// Stat kelas ini dengan angka khusus satu unit.
    #[must_use]
    pub fn tuned(&self, tune: &Tune) -> Self {
        let pick = |own: i32, base: i32| if own == 0 { base } else { own };
        let (own, base) = (tune.cost.amounts(), self.cost.amounts());
        let merged = Cost::from_amounts(std::array::from_fn(|index| pick(own[index], base[index])));
        Self {
            class: self.class,
            cost: tune.price.unwrap_or(merged),
            hp: pick(tune.hp, self.hp),
            attack: pick(tune.attack, self.attack),
            cooldown: pick(tune.cooldown, self.cooldown),
            range: pick(tune.range, self.range),
            splash: pick(tune.splash, self.splash),
            speed: pick(tune.speed, self.speed),
            armor: pick(tune.armor, self.armor),
            train_seconds: pick(tune.train_seconds, self.train_seconds),
            population: pick(tune.population, self.population),
            sight: pick(tune.sight, self.sight),
            radius: pick(tune.radius, self.radius),
        }
    }

    pub(crate) fn validate(&self, name: &str) -> Result<(), DataError> {
        let check = |field, value, min, max| in_range(name, field, value, min, max);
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
        self.cost.validate(name)
    }
}

/// Stat satu unit yang menimpa stat kelasnya. Angka 0 berarti mengikuti kelas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    /// Menimpa atau menambah sebagian harga kelas.
    pub cost: Cost,
    /// Mengganti seluruh harga kelas.
    pub price: Option<Cost>,
    pub hp: i32,
    pub attack: i32,
    pub cooldown: i32,
    pub range: i32,
    pub splash: i32,
    pub speed: i32,
    pub armor: i32,
    pub train_seconds: i32,
    pub population: i32,
    pub sight: i32,
    pub radius: i32,
}

impl Tune {
    /// Angka khusus ini, dan angka `base` untuk yang tidak ditulis.
    #[must_use]
    pub fn over(&self, base: &Self) -> Self {
        let pick = |own: i32, base: i32| if own == 0 { base } else { own };
        let (own, cost) = (self.cost.amounts(), base.cost.amounts());
        Self {
            cost: Cost::from_amounts(std::array::from_fn(|index| pick(own[index], cost[index]))),
            price: self.price.or(base.price),
            hp: pick(self.hp, base.hp),
            attack: pick(self.attack, base.attack),
            cooldown: pick(self.cooldown, base.cooldown),
            range: pick(self.range, base.range),
            splash: pick(self.splash, base.splash),
            speed: pick(self.speed, base.speed),
            armor: pick(self.armor, base.armor),
            train_seconds: pick(self.train_seconds, base.train_seconds),
            population: pick(self.population, base.population),
            sight: pick(self.sight, base.sight),
            radius: pick(self.radius, base.radius),
        }
    }
}

/// Yang terlihat melayang saat unit ini menembak. Hanya untuk tampilan. Urutannya menjadi nomor di
/// snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Missile {
    #[default]
    Arrow,
    Bolt,
    Stone,
    Bullet,
    Shell,
    Rocket,
    Bomb,
}

impl Missile {
    pub const ALL: [Self; 7] =
        [Self::Arrow, Self::Bolt, Self::Stone, Self::Bullet, Self::Shell, Self::Rocket, Self::Bomb];

    /// Nama benda di `assets/art/props.ron`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Arrow => "arrow",
            Self::Bolt => "bolt",
            Self::Stone => "stone",
            Self::Bullet => "bullet",
            Self::Shell => "shell",
            Self::Rocket => "rocket",
            Self::Bomb => "bomb",
        }
    }
}

/// Satu unit di lini §3.3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitDef {
    pub id: String,
    pub class: UnitClass,
    pub age: u8,
    #[serde(default)]
    pub tune: Tune,
    #[serde(default)]
    pub missile: Missile,
    /// Tempat latihnya, kalau tidak sama dengan kelasnya.
    #[serde(default)]
    pub at: Vec<BuildingKind>,
    /// Unit pendukung lama yang tidak ditawarkan lagi setelah unit ini terbuka.
    #[serde(default)]
    pub replaces: String,
    #[serde(default)]
    pub heal: Option<Heal>,
    /// Radius suplai yang menghentikan atrisi, petak. 0 berarti bukan unit suplai (`EKO-18`).
    #[serde(default)]
    pub supply: i32,
    /// Unit yang bisa diangkut.
    #[serde(default)]
    pub hold: Option<Hold>,
    #[serde(default)]
    pub travel: Travel,
    /// Hasil menangkap ikan dibanding satu pekerja, persen. 0 berarti bukan nelayan.
    #[serde(default)]
    pub fishes: i32,
    /// Mengangkut barang di rute dagang, hasilnya dibanding karavan biasa, persen. 0 berarti tidak bisa
    /// (`EKO-10`).
    #[serde(default)]
    pub trades: i32,
    /// Mengumpulkan barang langka, hasilnya dibanding satu pekerja, persen (`EKO-11`).
    #[serde(default)]
    pub collects: i32,
    /// Pilihan samping di lini kelasnya: dilatih sendiri, bukan tujuan peningkatan (`ZMN-2`).
    #[serde(default)]
    pub side: bool,
    /// Pengintai tanpa senjata walaupun kelasnya bersenjata. Seperti unit pendukung, ia di luar lini.
    #[serde(default)]
    pub unarmed: bool,
    /// Hanya bisa menyerang yang di darat dan di laut, walaupun kelasnya bisa menyerang udara.
    #[serde(default)]
    pub ground_only: bool,
    /// Bermesin. SGE, NAV, dan AIR selalu dihitung kendaraan (`EKO-8`).
    #[serde(default)]
    pub vehicle: bool,
    /// `false` untuk unit yang datanya ada tetapi belum bisa dilatih.
    #[serde(default = "yes")]
    pub offered: bool,
    /// Tambahan tetap terhadap stat kelasnya.
    #[serde(default)]
    pub edge: Edge,
    #[serde(default)]
    pub knack: Knack,
    /// Sifat unit ini. Efeknya hanya untuk dirinya, kecuali yang punya jangkauan.
    #[serde(default)]
    pub traits: Vec<Boon>,
    /// Bangsa pemiliknya di data laga, kalau ini unit khas atau tokoh.
    #[serde(default)]
    pub nation: Option<u8>,
    /// Zaman terakhir unit khas ini bisa dilatih.
    #[serde(default)]
    pub until: u8,
    #[serde(default)]
    pub role: Option<Role>,
    /// Kunci teks dan rupa unit khas. Kosong untuk unit umum.
    #[serde(default)]
    pub label: String,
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
    /// Unit biasa kelas ini tanpa kekhasan apa pun.
    pub(crate) fn plain(id: String, class: UnitClass, age: u8) -> Self {
        Self {
            id,
            class,
            age,
            tune: Tune::default(),
            missile: Missile::default(),
            at: Vec::new(),
            replaces: String::new(),
            heal: None,
            supply: 0,
            hold: None,
            travel: Travel::default(),
            fishes: 0,
            trades: 0,
            collects: 0,
            side: false,
            unarmed: false,
            ground_only: false,
            vehicle: false,
            offered: true,
            edge: Edge::default(),
            knack: Knack::default(),
            traits: Vec::new(),
            nation: None,
            until: 0,
            role: None,
            label: String::new(),
        }
    }

    /// Kunci teks dan rupanya.
    #[must_use]
    pub fn key(&self) -> String {
        if self.label.is_empty() { format!("unit-{}", self.id) } else { self.label.clone() }
    }

    #[must_use]
    pub const fn is_hero(&self) -> bool {
        self.role.is_some()
    }

    /// Termasuk golongan ini, menurut istilah di Lampiran B.
    #[must_use]
    pub fn is_kin(&self, kin: Kin) -> bool {
        match kin {
            Kin::Native => self.nation.is_some() && !self.is_hero(),
            Kin::Hero => self.is_hero(),
            Kin::Vehicle => {
                (matches!(self.class, UnitClass::Cav | UnitClass::Sge) && self.age >= 8)
                    || (self.vehicle && self.supply > 0)
            }
            // `ZAI-4` hanya mengecualikan Infanteri Eksoskeleton dan Operator Drone, bukan robot khas bangsa.
            Kin::Autonomous => {
                let manned = matches!(self.class, UnitClass::Inf | UnitClass::Rng | UnitClass::Civ);
                self.age == GameData::AGES && !self.is_hero() && (self.nation.is_some() || !manned)
            }
            Kin::SmallShip => {
                self.travel.is_water()
                    && match self.class {
                        UnitClass::Nav => self.age <= 4,
                        _ => self.hold.is_none(),
                    }
            }
            Kin::Army => self.class.has_line() && !self.unarmed,
            Kin::Worker => self.class == UnitClass::Civ,
            Kin::Trader => self.trades > 0,
            Kin::Healer => self.heal.is_some_and(|heal| !heal.machines),
            Kin::Ferry => self.is_ferry(),
            Kin::Swarm => self.is_swarm(),
        }
    }

    /// Unit utama kelasnya, bukan pilihan samping, pengintai, atau unit khas (`ZMN-2`).
    #[must_use]
    pub const fn fits_line(&self) -> bool {
        !self.side && !self.unarmed && self.nation.is_none() && self.role.is_none()
    }

    /// Kawanan drone, umum atau khas bangsa (`ZAI-3`).
    #[must_use]
    pub const fn is_swarm(&self) -> bool {
        matches!(self.class, UnitClass::Air) && self.age == GameData::AGES && !self.unarmed
    }

    /// Badannya mesin: diperbaiki insinyur, bukan disembuhkan tabib.
    #[must_use]
    pub const fn is_machine(&self) -> bool {
        self.vehicle || matches!(self.class, UnitClass::Sge | UnitClass::Nav | UnitClass::Air)
    }

    /// Kapal yang bisa membawa prajurit, bukan pesawat.
    #[must_use]
    pub fn is_ferry(&self) -> bool {
        self.travel.is_water() && self.hold.as_ref().is_some_and(|hold| hold.classes.contains(&UnitClass::Inf))
    }

    pub(crate) fn validate(&self, data: &GameData) -> Result<(), DataError> {
        in_range(&self.id, "zaman", self.age.into(), 1, GameData::AGES.into())?;
        in_range(&self.id, "supply", self.supply, 0, 30)?;
        in_range(&self.id, "fishes", self.fishes, 0, 1_000)?;
        in_range(&self.id, "trades", self.trades, 0, 1_000)?;
        in_range(&self.id, "collects", self.collects, 0, 1_000)?;
        let Some(stats) = data.unit_stats(self) else {
            return invalid(&self.id, format!("kelas {:?} belum punya stat", self.class));
        };
        stats.validate(&self.id)?;
        if !self.replaces.is_empty() && data.unit_index(&self.replaces).is_none() {
            return invalid(&self.id, format!("menggantikan {} yang tidak ada", self.replaces));
        }
        in_range(&self.id, "pierce", self.knack.pierce, 0, 100)?;
        in_range(&self.id, "reveal", self.knack.reveal, 0, 20)?;
        in_range(&self.id, "rank", self.knack.rank.into(), 0, 3)?;
        in_range(&self.id, "remote", self.knack.remote, 0, 20)?;
        if self.knack.remote > 0 && self.knack.intrusion().is_none() {
            return invalid(&self.id, "remote hanya untuk penyusup");
        }
        if self.knack.sabotage.is_some() && self.knack.spies.is_some() {
            return invalid(&self.id, "satu unit hanya bisa menyabotase atau menyadap");
        }
        in_range(&self.id, "jumlah sifat", self.traits.len() as i32, 0, super::MAX_POWERS as i32)?;
        self.traits.iter().try_for_each(|boon| boon.validate(&self.id, Bearer::Unit, data))?;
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
    /// Memperbaiki kendaraan dan bangunan, bukan menyembuhkan orang.
    #[serde(default)]
    pub machines: bool,
    /// Hanya kapal, misalnya di Dermaga.
    #[serde(default)]
    pub ships: bool,
    /// Hanya pesawat, misalnya di Pangkalan Udara.
    #[serde(default)]
    pub planes: bool,
}

impl Heal {
    /// Merawat unit yang bergerak seperti ini.
    #[must_use]
    pub const fn treats(&self, machine: bool, travel: Travel) -> bool {
        machine == self.machines && (!self.ships || travel.is_water()) && (!self.planes || travel.is_air())
    }

    /// Hanya untuk satu macam kendaraan, jadi tidak ikut memperbaiki bangunan.
    #[must_use]
    pub const fn is_special(&self) -> bool {
        self.ships || self.planes
    }
}

/// Kolom matriks: lima kelas darat, kapal, pesawat, lalu bangunan.
pub type Multipliers = [i32; 8];

/// Matriks pengganda §5.3 dalam persen. 0 berarti tidak bisa diserang (`TMP-3`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Matrix {
    /// Berlaku untuk unit yang lahir sejak zaman ini. Baris yang tidak ditulis mengikuti era sebelumnya.
    pub eras: Vec<(u8, Vec<(UnitClass, Multipliers)>)>,
    /// Untuk pasangan yang tidak ada di §5.3, misalnya sasaran pekerja.
    pub other: i32,
}

impl Matrix {
    /// Kelas menurut urutan kolomnya.
    pub const COLUMNS: [UnitClass; 7] = [
        UnitClass::Inf,
        UnitClass::Acv,
        UnitClass::Rng,
        UnitClass::Cav,
        UnitClass::Sge,
        UnitClass::Nav,
        UnitClass::Air,
    ];

    /// Pengganda unit kelas `attacker` yang lahir di zaman `age`.
    #[must_use]
    pub fn versus_unit(&self, age: u8, attacker: UnitClass, target: UnitClass) -> i32 {
        let column = Self::COLUMNS.iter().position(|class| *class == target);
        column.and_then(|column| self.row(age, attacker).map(|row| row[column])).unwrap_or(self.other)
    }

    #[must_use]
    pub fn versus_building(&self, age: u8, attacker: UnitClass) -> i32 {
        self.row(age, attacker).map_or(self.other, |row| row[Self::COLUMNS.len()])
    }

    fn row(&self, age: u8, attacker: UnitClass) -> Option<&Multipliers> {
        let open = self.eras.iter().rev().filter(|(from, _)| *from <= age);
        open.flat_map(|(_, rows)| rows).find(|(class, _)| *class == attacker).map(|(_, row)| row)
    }

    pub(crate) fn validate(&self) -> Result<(), DataError> {
        let item = "matrix.ron";
        if self.eras.first().is_none_or(|(from, _)| *from != 1) || !self.eras.is_sorted_by_key(|(from, _)| *from) {
            return invalid(item, "era harus urut dan mulai dari zaman 1");
        }
        for class in Self::COLUMNS {
            if self.row(1, class).is_none() {
                return invalid(item, format!("baris {class:?} tidak ada"));
            }
        }
        let rows = self.eras.iter().flat_map(|(_, rows)| rows);
        rows.flat_map(|(_, row)| row).try_for_each(|value| in_range(item, "pengganda", *value, 0, 1_000))?;
        in_range(item, "other", self.other, 1, 1_000)
    }
}
