//! Data permainan yang sudah diubah ke satuan simulasi, plus rumus `TMP-1`.

use kala_data::{
    BuildingAttack, BuildingKind, Cost, Effect, GameData, Resource, Route, Stat, TICKS_PER_SECOND, TILE, TimeOf,
    Travel, UnitClass, UnitDef,
};
use serde::{Deserialize, Serialize};

/// Tingkat veteran, termasuk tingkat nol (`TMP-5`).
pub(crate) const RANKS: usize = 4;

/// Pembagian dengan pembulatan setengah ke atas untuk angka tak negatif.
pub(crate) const fn rounded(value: i64, divisor: i64) -> i32 {
    ((value + divisor / 2) / divisor) as i32
}

/// Seperseribu petak menjadi satuan posisi.
pub(crate) const fn units_of(milli_tiles: i32) -> i32 {
    rounded(milli_tiles as i64 * TILE as i64, 1000)
}

/// Stat satu jenis unit milik satu pemain, setelah pengganda zaman dan bonus riset.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub(crate) struct Fighter {
    pub hp: [i32; RANKS],
    pub attack: [i32; RANKS],
    pub armor: i32,
    pub cooldown: u16,
    pub range: i32,
    pub splash: i32,
    /// Satuan posisi per tick.
    pub speed: i32,
    /// Petak.
    pub sight: i32,
}

/// Bagian unit yang tidak berubah selama pertandingan.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Kind {
    pub class: UnitClass,
    pub travel: Travel,
    pub age: u8,
    /// Kendaraan dan mesin perang: diperbaiki, bukan disembuhkan.
    pub machine: bool,
    /// Pengganda persen terhadap tiap kelas (§5.3) dan terhadap bangunan.
    pub against: Against,
    pub versus_building: i32,
    pub train_seconds: i32,
    pub cost: Cost,
    pub radius: i32,
    pub population: i32,
    /// Nilai unit dalam sumber daya, tanpa pengganda biaya zaman.
    pub value: i32,
}

/// Yang memberi bonus kepada satu pemain: riset (`EKO-22`) dan barang langka (`EKO-11`), satu bit per
/// nomornya di data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Perks {
    pub techs: u32,
    pub goods: u16,
}

/// Bonus satu stat untuk satu unit.
#[derive(Debug, Clone, Copy, Default)]
struct Bonus {
    flat: i32,
    percent: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct Tables {
    pub data: GameData,
    pub kinds: Vec<Kind>,
}

/// Pengganda persen terhadap tiap kelas sasaran.
pub(crate) type Against = [i32; UnitClass::COUNT];

const CLASSES: [UnitClass; UnitClass::COUNT] = [
    UnitClass::Inf,
    UnitClass::Acv,
    UnitClass::Rng,
    UnitClass::Cav,
    UnitClass::Sge,
    UnitClass::Nav,
    UnitClass::Air,
    UnitClass::Sup,
    UnitClass::Civ,
];

impl Tables {
    pub fn new(data: &GameData) -> Self {
        let kinds = data.units.iter().map(|unit| {
            let stats = data.unit_stats(unit).expect("validator menjamin setiap kelas punya stat");
            Kind {
                class: unit.class,
                travel: unit.travel,
                age: unit.age,
                machine: unit.is_machine(),
                against: CLASSES.map(|target| {
                    let blind = unit.ground_only && target == UnitClass::Air;
                    if blind { 0 } else { data.matrix.versus_unit(unit.age, unit.class, target) }
                }),
                versus_building: data.matrix.versus_building(unit.age, unit.class),
                train_seconds: stats.train_seconds,
                cost: stats.cost,
                radius: units_of(stats.radius),
                population: stats.population,
                value: stats.cost.total().max(data.rules.worker_cost_base),
            }
        });
        Self { kinds: kinds.collect(), data: data.clone() }
    }

    /// Pengganda serangan bangunan: sama untuk semua sasaran, kecuali udara (`TMP-3`).
    pub fn building_against(&self, attack: &BuildingAttack, age: u8) -> Against {
        let mut against = [self.data.matrix.other; UnitClass::COUNT];
        if attack.antiair == 0 || age < attack.antiair {
            against[UnitClass::Air as usize] = 0;
        }
        against
    }

    pub fn building(&self, kind: BuildingKind) -> &kala_data::BuildingDef {
        self.data.building(kind).expect("validator menjamin setiap bangunan punya data")
    }

    /// Stat zaman: dasar × pengganda / 1000 (`TMP-1`).
    pub fn powered(&self, base: i32, age: u8) -> i32 {
        rounded(i64::from(base) * i64::from(self.data.age(age).power), 1000)
    }

    /// Stat semua jenis unit untuk pemain yang sudah punya riset ini.
    pub fn fighters(&self, perks: Perks) -> Vec<Fighter> {
        let bonus = |unit: &UnitDef, wanted: Stat| self.stat_bonus(unit, wanted, perks);
        let rules = &self.data.rules;
        self.data
            .units
            .iter()
            .map(|unit| {
                let stats = self.data.unit_stats(unit).expect("validator menjamin setiap kelas punya stat");
                let power = i64::from(self.data.age(unit.age).power);
                // Bonus riset dan bonus veteran adalah dua kategori, jadi dikalikan, lalu dibatasi.
                let scaled = |base: i32, stat: Stat, rank: usize| {
                    let bonus = bonus(unit, stat);
                    let veteran = 100 + i64::from(rules.veteran_percent) * rank as i64;
                    let percent =
                        (i64::from(100 + bonus.percent) * veteran).min(i64::from(100 + rules.stat_bonus_max) * 100);
                    if base == 0 {
                        0
                    } else {
                        rounded(i64::from(base + bonus.flat) * power * percent, 1000 * 100 * 100)
                    }
                };
                let armor = bonus(unit, Stat::Armor);
                let plain = |base: i32, stat: Stat| {
                    let bonus = bonus(unit, stat);
                    rounded(i64::from(base + bonus.flat) * i64::from(100 + bonus.percent), 100)
                };
                Fighter {
                    hp: std::array::from_fn(|rank| scaled(stats.hp, Stat::Hp, rank)),
                    attack: std::array::from_fn(|rank| scaled(stats.attack, Stat::Attack, rank)),
                    armor: rounded(
                        i64::from(stats.armor + armor.flat) * power * i64::from(100 + armor.percent),
                        100_000,
                    ),
                    cooldown: stats.cooldown as u16,
                    range: units_of(plain(stats.range, Stat::Range)),
                    splash: units_of(stats.splash),
                    speed: rounded(
                        i64::from(plain(stats.speed, Stat::Speed)) * i64::from(TILE),
                        1000 * i64::from(TICKS_PER_SECOND),
                    ),
                    sight: plain(stats.sight, Stat::Sight),
                }
            })
            .collect()
    }

    fn stat_bonus(&self, unit: &UnitDef, wanted: Stat, perks: Perks) -> Bonus {
        let mut total = Bonus::default();
        for effect in self.effects(perks) {
            if let Effect::Stat { stat, classes, units, flat, percent } = effect
                && *stat == wanted
                && (classes.contains(&unit.class) || units.contains(&unit.id))
            {
                total.flat += flat;
                total.percent += percent;
            }
        }
        total
    }

    pub fn effects(&self, perks: Perks) -> impl Iterator<Item = &Effect> {
        let known = self.data.techs.iter().enumerate().filter(move |(index, _)| perks.techs & (1 << index) != 0);
        let held = self.data.goods.iter().enumerate().filter(move |(index, _)| perks.goods & (1 << index) != 0);
        known.flat_map(|(_, tech)| tech.effects.iter()).chain(held.flat_map(|(_, good)| good.effects.iter()))
    }

    /// Tambahan kecepatan satu jenis unit, persen.
    pub fn quickness(&self, kind: u8, perks: Perks) -> i32 {
        self.stat_bonus(&self.data.units[usize::from(kind)], Stat::Speed, perks).percent
    }

    /// Tambahan hasil rute dagang lewat jalan ini, persen (`EKO-10`).
    pub fn trade_bonus(&self, perks: Perks, by: Route) -> i32 {
        let bonus = |effect: &Effect| match effect {
            Effect::TradeIncome { route, percent } if *route == by || *route == Route::All => *percent,
            _ => 0,
        };
        self.effects(perks).map(bonus).sum()
    }

    /// Bonus riset untuk satu sumber daya: yang umum, atau khusus satu jenis bangunan. Dalam persen.
    pub fn gather_bonus(&self, perks: Perks, resource: Resource, only: Option<BuildingKind>) -> i32 {
        let bonus = |effect: &Effect| match effect {
            Effect::Gather { resource: what, building, percent } if *what == resource && *building == only => *percent,
            _ => 0,
        };
        self.effects(perks).map(bonus).sum()
    }

    /// Tambahan pandang satu jenis bangunan dalam petak.
    pub fn building_sight_bonus(&self, kind: BuildingKind, perks: Perks) -> i32 {
        let sight = self.effects(perks).map(|effect| match effect {
            Effect::BuildingStat { stat: Stat::Sight, building, flat, .. }
                if building.is_none_or(|only| only == kind) =>
            {
                *flat
            }
            _ => 0,
        });
        sight.sum()
    }

    /// Tambahan pengganda serangan satu jenis bangunan terhadap satu jenis unit, dalam poin persen.
    pub fn building_versus(&self, kind: BuildingKind, unit: u8, perks: Perks) -> i32 {
        let id = &self.data.units[usize::from(unit)].id;
        let bonus = |effect: &Effect| match effect {
            Effect::BuildingStat { stat: Stat::Attack, building, percent, versus, .. }
                if building.is_none_or(|only| only == kind) && versus.contains(id) =>
            {
                *percent
            }
            _ => 0,
        };
        self.effects(perks).map(bonus).sum()
    }

    /// Potongan penukaran di Pasar setelah riset, persen.
    pub fn market_fee(&self, perks: Perks) -> i32 {
        let change: i32 = self
            .effects(perks)
            .map(|effect| match effect {
                Effect::MarketFee { percent } => *percent,
                _ => 0,
            })
            .sum();
        rounded(i64::from(self.data.rules.market.fee) * i64::from((100 + change).max(0)), 100)
    }

    /// Lama pekerjaan dalam tick setelah bonus waktu.
    pub fn duration(&self, seconds: i32, of: TimeOf, perks: Perks) -> u32 {
        let percent: i32 = self
            .effects(perks)
            .map(|effect| match effect {
                Effect::Time { of: what, percent } if *what == of => *percent,
                _ => 0,
            })
            .sum();
        let ticks = i64::from(seconds) * i64::from(TICKS_PER_SECOND) * i64::from((100 + percent).max(10));
        rounded(ticks, 100).cast_unsigned()
    }
}

/// Kerusakan satu serangan (`TMP-1`).
pub(crate) const fn damage(attack: i32, matrix: i32, armor: i32) -> i32 {
    let hit = rounded(attack as i64 * matrix as i64, 100) - armor;
    if hit < 1 { 1 } else { hit }
}
