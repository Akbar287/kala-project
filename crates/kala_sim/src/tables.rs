//! Data permainan yang sudah diubah ke satuan simulasi, plus rumus `TMP-1`.

use kala_data::{
    Boon, BuildingAttack, BuildingDef, BuildingKind, Cost, Effect, GameData, Healing, Kin, MAX_POWERS, Order, Origin,
    ProgramDef, Resource, Route, RuleId, Stat, TICKS_PER_SECOND, TILE, Travel, UnitClass, UnitDef, What, When,
};
use serde::{Deserialize, Serialize};

/// Kekuatan bangsa terbanyak. Sifat unit dan bangunan memakai bit sesudahnya.
pub(crate) const POWERS: usize = MAX_POWERS;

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
    /// Daya angkut.
    pub hold: i32,
    /// Angka terbesar setelah semua bonus (`TMP-1`).
    pub most: Most,
}

/// Batas atas stat satu jenis unit. Bonus bersyarat baru diketahui di lapangan, jadi batasnya disimpan.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub(crate) struct Most {
    pub hp: i32,
    pub attack: i32,
    pub range: i32,
    pub speed: i32,
    pub sight: i32,
    /// Jeda serang terpendek.
    pub cooldown: u16,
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
    /// Tokoh (`BGS-8`).
    pub hero: bool,
    /// Punya sifat yang terasa oleh unit atau bangunan di sekitarnya.
    pub aura: bool,
    /// Tokoh, atau unit yang mempercepat pekerjaan di sekitarnya.
    pub helps: bool,
    /// Kawanan drone (`ZAI-3`), dan unit otonom (`ZAI-4`).
    pub swarm: bool,
    pub robot: bool,
    /// Punya sifat yang butuh diam di tempat.
    pub braces: bool,
}

/// Satu kekuatan bangsa di laga ini.
#[derive(Debug, Clone)]
pub(crate) struct Power {
    pub boon: Boon,
    /// Kekuatan utama, yang diperbesar landmark (`BGS-7`).
    pub main: bool,
    /// Berlaku sejak zaman ini.
    pub age: u8,
    /// Syaratnya tergantung tempat, unit, atau pesanan, jadi tidak berlaku untuk semuanya sekaligus.
    pub local: bool,
    /// Berasal dari objek khas (`BGS-9`), dan pengali efeknya dalam persen (`DoubleGood`).
    pub heirloom: bool,
    pub weight: i32,
}

impl Power {
    /// Berlaku di zaman ini, tanpa syarat lain.
    fn is_plain_at(&self, age: u8) -> bool {
        let fits = |part: &When| match part {
            When::AgeRange(first, last) => (*first..=*last).contains(&age),
            part => *part == When::Always,
        };
        self.age <= age && !self.local && !self.boon.foes && self.boon.when.parts().all(fits)
    }
}

/// Yang memberi bonus kepada satu pemain: riset (`EKO-22`) dan barang langka (`EKO-11`), satu bit per
/// nomornya di data, dan bangsanya.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Perks {
    pub techs: u32,
    pub goods: u16,
    pub nation: Option<u8>,
    pub age: u8,
    /// Faktor tiap kekuatan bangsa sekarang. 0 berarti sedang tidak berlaku.
    pub gains: [u8; POWERS],
    pub landmark: bool,
    /// Program AI yang sedang bekerja, satu bit per nomor, dan kelipatan yang tumbuh (`ZAI-2`).
    pub programs: u16,
    pub growth: u8,
    /// Tingkat otonomi (`ZAI-5`).
    pub autonomy: u8,
    /// Bangsa sekutu yang objek khasnya ikut terasa, nomornya ditambah satu (`SharedGoods`).
    pub friends: [u8; 2],
}

/// Bonus satu stat.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Bonus {
    pub flat: i32,
    pub percent: i32,
}

#[derive(Debug, Clone)]
pub(crate) struct Tables {
    pub data: GameData,
    pub kinds: Vec<Kind>,
    /// Kekuatan tiap bangsa di laga ini. Kosong kalau semua pemain memakai bangsa umum.
    pub powers: Vec<Vec<Power>>,
    /// Aturan khusus tiap bangsa (§7.7), dan nomor kekuatan yang menyebutnya.
    pub rules: Vec<Vec<(RuleId, usize)>>,
    /// Kekuatan utamanya punya angka yang bisa diperbesar landmark, satu per bangsa (`BGS-7`).
    pub amplified: Vec<bool>,
    /// Unit yang mengangkut bangunan yang berpindah.
    pub cart: Option<u8>,
    /// Kekuatan mana yang mengenai tiap jenis unit, satu bit masing-masing, per bangsa.
    touch: Vec<Vec<u32>>,
    /// Bentuk khas bangunan tiap bangsa, dan zaman pemakainya.
    natives: Vec<(u8, (u8, u8), BuildingDef)>,
}

/// Angka sebuah efek setelah dikalikan, dibulatkan setengah menjauhi nol.
pub(crate) const fn times(value: i32, percent: i32) -> i32 {
    if percent == 100 {
        return value;
    }
    let product = value as i64 * percent as i64;
    ((product + if product < 0 { -50 } else { 50 }) / 100) as i32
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
    pub fn new(data: GameData) -> Self {
        let kinds = data.units.iter().map(|unit| {
            let stats = data.unit_stats(unit).expect("validator menjamin setiap kelas punya stat");
            let cost = stats.cost.scaled(i64::from(100 + unit.edge.cost), 100);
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
                train_seconds: times(stats.train_seconds, 100 + unit.edge.time),
                cost,
                radius: units_of(stats.radius),
                population: stats.population,
                value: cost.total().max(data.rules.worker_cost_base),
                hero: unit.is_hero(),
                aura: unit.traits.iter().any(|boon| boon.reach > 0),
                swarm: unit.is_swarm(),
                robot: unit.is_kin(Kin::Autonomous),
                braces: unit.traits.iter().any(|boon| boon.when.parts().any(|part| matches!(part, When::Still(_)))),
                helps: unit.is_hero() || unit.traits.iter().any(|boon| matches!(boon.effect, Effect::Time { .. })),
            }
        });
        let kinds = kinds.collect();
        let powers: Vec<Vec<Power>> = data
            .nations
            .iter()
            .map(|nation| {
                let powers = nation.powers(&data.rules.heirlooms);
                let doubled = nation.follows(RuleId::DoubleGood);
                let weigh = |heirloom| if heirloom && doubled { data.rules.special.gifts.own_percent } else { 100 };
                powers
                    .into_iter()
                    .map(|(boon, origin, age)| Power {
                        local: !boon.when.is_national(),
                        boon,
                        main: origin == Origin::Main,
                        age,
                        heirloom: origin == Origin::Heirloom,
                        weight: weigh(origin == Origin::Heirloom),
                    })
                    .collect()
            })
            .collect();
        let named = |powers: &Vec<Power>| {
            let wide = powers.iter().enumerate().filter(|(_, power)| !power.local);
            let rules = wide.filter_map(|(index, power)| match power.boon.effect {
                Effect::Rule(rule) => Some((rule, index)),
                _ => None,
            });
            rules.collect()
        };
        let rules = powers.iter().map(named).collect();
        let picks = |powers: &Vec<Power>, unit: &UnitDef| {
            let hit = |power: &Power| power.boon.effect.who().is_some_and(|who| who.picks(unit));
            powers.iter().enumerate().filter(|(_, power)| hit(power)).fold(0, |bits, (index, _)| bits | 1 << index)
        };
        let touch = powers.iter().map(|powers| data.units.iter().map(|unit| picks(powers, unit)).collect()).collect();
        let natives = data.nations.iter().enumerate().flat_map(|(index, nation)| {
            let base = |kind| data.building(kind).expect("validator menjamin setiap bangunan punya data");
            nation.buildings.iter().map(move |own| (index as u8, own.ages, own.applied(base(own.replaces))))
        });
        let grows = |powers: &Vec<Power>| powers.iter().any(|power| power.main && power.boon.effect.has_amount());
        let amplified = powers.iter().map(grows).collect();
        let cart = data.unit_index(&data.rules.nomads.cart);
        Self { kinds, rules, amplified, cart, touch, natives: natives.collect(), powers, data }
    }

    /// Bangunan ini seperti yang didirikan bangsa ini di zaman ini.
    pub fn native(&self, nation: Option<u8>, kind: BuildingKind, age: u8) -> &BuildingDef {
        let own = self
            .natives
            .iter()
            .find(|(owner, ages, def)| Some(*owner) == nation && def.kind == kind && (ages.0..=ages.1).contains(&age));
        own.map_or_else(|| self.building(kind), |(_, _, def)| def)
    }

    /// Bentuk khas semua bangsa: bangsanya, zamannya, dan datanya.
    pub fn natives(&self) -> impl Iterator<Item = &(u8, (u8, u8), BuildingDef)> {
        self.natives.iter()
    }

    pub fn powers_of(&self, nation: Option<u8>) -> &[Power] {
        nation.map_or(&[], |nation| &self.powers[usize::from(nation)])
    }

    /// Kekuatan bangsa ini yang mengenai jenis unit ini.
    pub fn touches(&self, nation: Option<u8>, kind: u8) -> u32 {
        nation.map_or(0, |nation| self.touch[usize::from(nation)][usize::from(kind)])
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

    /// Zaman yang menentukan kekuatan unit ini. Tokoh ikut menguat bersama pemainnya (`BGS-8`), begitu
    /// juga gerobak yang mengangkut kota.
    pub fn prime(&self, unit: &UnitDef, age: u8) -> u8 {
        if unit.is_hero() || unit.id == self.data.rules.nomads.cart { unit.age.max(age) } else { unit.age }
    }

    /// Stat semua jenis unit untuk pemain ini, dengan semua bonus yang berlaku di mana pun.
    pub fn fighters(&self, perks: Perks) -> Vec<Fighter> {
        let bonus = |unit: &UnitDef, wanted: Stat| self.stat_bonus(unit, wanted, perks);
        let rules = &self.data.rules;
        let limit = 100 + rules.stat_bonus_max;
        self.data
            .units
            .iter()
            .map(|unit| {
                let stats = self.data.unit_stats(unit).expect("validator menjamin setiap kelas punya stat");
                let power = i64::from(self.data.age(self.prime(unit, perks.age)).power);
                // Bonus riset dan bonus veteran adalah dua kategori, jadi dikalikan, lalu dibatasi.
                let scaled = |base: i32, stat: Stat, edge: i32, rank: Option<usize>| {
                    let bonus = bonus(unit, stat);
                    let limit = i64::from(limit) * 100;
                    let percent = rank.map_or(limit, |rank| {
                        let veteran = 100 + i64::from(rules.veteran_percent) * rank as i64;
                        (i64::from(100 + bonus.percent) * veteran).min(limit)
                    });
                    if base == 0 {
                        0
                    } else {
                        let own = i64::from(base + bonus.flat) * i64::from(100 + edge);
                        rounded(own * power * percent, 1000 * 100 * 100 * 100)
                    }
                };
                let armor = bonus(unit, Stat::Armor);
                let plain = |base: i32, stat: Stat, most: bool| {
                    let bonus = bonus(unit, stat);
                    let percent = if most { limit } else { (100 + bonus.percent).min(limit) };
                    rounded(i64::from(base + bonus.flat) * i64::from(percent), 100)
                };
                let pace = |speed: i32| rounded(i64::from(speed) * i64::from(TILE), 1000 * i64::from(TICKS_PER_SECOND));
                let pause = |percent: i32| rounded(i64::from(stats.cooldown) * 100, i64::from(percent.max(10))) as u16;
                let edge = unit.edge;
                Fighter {
                    hp: std::array::from_fn(|rank| scaled(stats.hp, Stat::Hp, edge.hp, Some(rank))),
                    attack: std::array::from_fn(|rank| scaled(stats.attack, Stat::Attack, edge.attack, Some(rank))),
                    armor: rounded(
                        i64::from(stats.armor + armor.flat) * power * i64::from((100 + armor.percent).min(limit)),
                        100_000,
                    ),
                    cooldown: pause((100 + bonus(unit, Stat::Rate).percent).min(limit)),
                    range: units_of(plain(stats.range, Stat::Range, false)),
                    splash: units_of(stats.splash),
                    speed: pace(plain(stats.speed, Stat::Speed, false)),
                    sight: plain(stats.sight, Stat::Sight, false),
                    hold: times(
                        unit.hold.as_ref().map_or(0, |hold| hold.capacity.into()),
                        100 + bonus(unit, Stat::Capacity).percent,
                    ),
                    most: Most {
                        hp: scaled(stats.hp, Stat::Hp, edge.hp, None),
                        attack: scaled(stats.attack, Stat::Attack, edge.attack, None),
                        range: units_of(plain(stats.range, Stat::Range, true)),
                        speed: pace(plain(stats.speed, Stat::Speed, true)),
                        sight: plain(stats.sight, Stat::Sight, true),
                        cooldown: pause(limit),
                    },
                }
            })
            .collect()
    }

    fn stat_bonus(&self, unit: &UnitDef, wanted: Stat, perks: Perks) -> Bonus {
        let mut total = Bonus::default();
        for (effect, scale) in self.effects(perks, 0) {
            if let Effect::Stat { stat, who, flat, percent } = effect
                && *stat == wanted
                && who.picks(unit)
            {
                total.flat += times(*flat, scale);
                total.percent += times(*percent, scale);
            }
        }
        total
    }

    /// Semua efek yang berlaku untuk pemain ini, dan pengalinya dalam persen. Yang tergantung tempat hanya
    /// ikut kalau bitnya menyala di `fits`.
    pub fn effects(&self, perks: Perks, fits: u32) -> impl Iterator<Item = (&Effect, i32)> {
        let known = self.data.techs.iter().enumerate().filter(move |(index, _)| perks.techs & (1 << index) != 0);
        let held = self.data.goods.iter().enumerate().filter(move |(index, _)| perks.goods & (1 << index) != 0);
        let common =
            known.flat_map(|(_, tech)| tech.effects.iter()).chain(held.flat_map(|(_, good)| good.effects.iter()));
        let own = self.powers_of(perks.nation).iter().enumerate().filter_map(move |(index, power)| {
            let applies = !power.boon.foes && (!power.local || fits & 1 << index != 0);
            let scale = self.scale(perks, index);
            (applies && scale > 0).then_some((&power.boon.effect, scale))
        });
        let share = self.data.rules.special.gifts.shared_percent;
        let lent = perks.friends.into_iter().filter_map(|friend| friend.checked_sub(1)).flat_map(move |nation| {
            let gifts = self.powers[usize::from(nation)].iter().filter(|power| power.heirloom);
            let gifts = gifts.filter(move |power| power.is_plain_at(perks.age));
            gifts.map(move |power| (&power.boon.effect, power.weight * share / 100))
        });
        let minds = self.running(perks).flat_map(move |(def, scale)| {
            // Potongan waktu program dihitung selagi pekerjaannya berjalan, lihat `hurry`.
            let lasting = def.effects.iter().filter(|effect| !matches!(effect, Effect::Time { .. }));
            lasting.map(move |effect| (effect, scale))
        });
        let level = if perks.autonomy == 0 { None } else { self.data.ai.autonomy.get(usize::from(perks.autonomy)) };
        let free = level.into_iter().flat_map(|level| &level.effects);
        let minds =
            minds.chain(free.filter(|effect| !matches!(effect, Effect::Time { .. })).map(|effect| (effect, 100)));
        common.map(|effect| (effect, 100)).chain(own).chain(lent).chain(minds)
    }

    /// Program yang bisa dipakai bangsa ini beserta nomornya: yang umum, lalu miliknya sendiri.
    pub fn programs(&self, nation: Option<u8>) -> impl Iterator<Item = (usize, &ProgramDef)> {
        let general = &self.data.ai.programs;
        let own = nation.and_then(|nation| self.data.nations[usize::from(nation)].program.as_ref());
        general.iter().chain(own).enumerate()
    }

    /// Program yang sedang bekerja, dan pengali efeknya dalam persen.
    fn running(&self, perks: Perks) -> impl Iterator<Item = (&ProgramDef, i32)> {
        let nation = if perks.programs == 0 { None } else { perks.nation };
        let active = self.programs(nation).filter(move |(index, _)| perks.programs >> index & 1 == 1);
        // Otonomi memperkuat semua program (`ZAI-5`).
        let boost = 100 + self.data.ai.autonomy.get(usize::from(perks.autonomy)).map_or(0, |level| level.boost);
        active.map(move |(_, def)| (def, if def.grows > 0 { boost * i32::from(perks.growth) } else { boost }))
    }

    /// Pekerjaan jenis ini lebih cepat sekian persen berkat program yang sedang bekerja.
    pub fn hurry(&self, perks: Perks, work: &What) -> i32 {
        let level = self.data.ai.autonomy.get(usize::from(perks.autonomy)).filter(|_| perks.autonomy > 0);
        let free = level.map_or(0, |level| level.haste(work));
        free + self.running(perks).map(|(def, scale)| times(def.haste(work), scale)).sum::<i32>()
    }

    /// Pengali satu kekuatan bangsa sekarang, dalam persen. Landmark memperbesar kekuatan utama (`BGS-7`).
    pub fn scale(&self, perks: Perks, power: usize) -> i32 {
        let own = &self.powers_of(perks.nation)[power];
        let raised = if perks.landmark && own.main { self.data.rules.landmark.power_percent } else { 0 };
        i32::from(perks.gains[power]) * (100 + raised) * own.weight / 100
    }

    /// Jumlah satu angka dari semua efek yang berlaku.
    pub fn total(&self, perks: Perks, fits: u32, number: impl Fn(&Effect) -> i32) -> i32 {
        self.effects(perks, fits).map(|(effect, scale)| times(number(effect), scale)).sum()
    }

    /// Tambahan kecepatan satu jenis unit, persen.
    pub fn quickness(&self, kind: u8, perks: Perks) -> i32 {
        self.stat_bonus(&self.data.units[usize::from(kind)], Stat::Speed, perks).percent
    }

    /// Bonus semua bangunan sejenis untuk satu stat, tanpa yang hanya berlaku terhadap unit tertentu.
    pub fn building_bonus(&self, kind: BuildingKind, wanted: Stat, perks: Perks, fits: u32) -> Bonus {
        let (flat, percent) = raises(kind, wanted);
        Bonus { flat: self.total(perks, fits, flat), percent: self.total(perks, fits, percent) }
    }

    /// Tambahan pengganda serangan satu jenis bangunan terhadap satu jenis unit, dalam poin persen.
    pub fn building_versus(&self, kind: BuildingKind, unit: u8, perks: Perks) -> i32 {
        let id = &self.data.units[usize::from(unit)].id;
        self.total(perks, 0, |effect| match effect {
            Effect::BuildingStat { stat: Stat::Attack, buildings, percent, versus, .. }
                if (buildings.is_empty() || buildings.contains(&kind)) && versus.contains(id) =>
            {
                *percent
            }
            _ => 0,
        })
    }

    /// Potongan penukaran di Pasar setelah riset, persen.
    pub fn market_fee(&self, perks: Perks) -> i32 {
        let change = self.total(perks, 0, |effect| match effect {
            Effect::MarketFee { percent } => *percent,
            _ => 0,
        });
        rounded(i64::from(self.data.rules.market.fee) * i64::from((100 + change).max(0)), 100)
    }

    /// Harga ini setelah potongan bangsa. Potongan 100% berarti gratis; yang lain dibatasi (`TMP-1`).
    pub fn discounted(&self, cost: Cost, order: &Order, perks: Perks, fits: u32) -> Cost {
        if perks.nation.is_none() && perks.programs == 0 {
            return cost;
        }
        let amounts = cost.amounts();
        Cost::from_amounts(std::array::from_fn(|slot| {
            let mut total = 0;
            for (effect, scale) in self.effects(perks, fits) {
                if let Effect::Cost { of, resource, percent } = effect
                    && resource.covers(Resource::ALL[slot])
                    && of.covers(order)
                {
                    if *percent <= -100 {
                        return 0;
                    }
                    total += times(*percent, scale);
                }
            }
            times(amounts[slot], 100 + total.max(-self.data.rules.cost_cut_max))
        }))
    }

    /// Potongan kebijakan dan bangsa bersama-sama tetap di dalam batas `TMP-1`.
    pub fn floored(&self, full: Cost, cut: Cost) -> Cost {
        let least = full.scaled(i64::from(100 - self.data.rules.cost_cut_max), 100).amounts();
        let cut = cut.amounts();
        Cost::from_amounts(std::array::from_fn(|slot| if cut[slot] == 0 { 0 } else { cut[slot].max(least[slot]) }))
    }
}

/// Lama pekerjaan dalam tick, setelah bonus waktu sekian persen.
pub(crate) fn duration(seconds: i32, change: i32) -> u32 {
    let percent = i64::from((100 + change).max(10));
    rounded(i64::from(seconds) * i64::from(TICKS_PER_SECOND) * percent, 100).cast_unsigned()
}

/// Hasil kumpul satu sumber daya: yang umum, atau khusus satu jenis bangunan. Dalam persen.
pub(crate) fn gathers(resource: Resource, only: Option<BuildingKind>) -> impl Fn(&Effect) -> i32 {
    move |effect| match effect {
        Effect::Gather { resource: what, building, percent } if what.covers(resource) && *building == only => *percent,
        _ => 0,
    }
}

/// Tambahan hasil rute dagang lewat jalan ini, persen (`EKO-10`).
pub(crate) fn trades(by: Route) -> impl Fn(&Effect) -> i32 {
    move |effect| match effect {
        Effect::TradeIncome { route, percent } if *route == by || (*route == Route::All && by != Route::Guests) => {
            *percent
        }
        _ => 0,
    }
}

/// Lama pekerjaan ini, persen.
pub(crate) fn hastens(order: &Order) -> impl Fn(&Effect) -> i32 {
    move |effect| match effect {
        Effect::Time { of, percent } if of.covers(order) => *percent,
        _ => 0,
    }
}

/// Tambahan perawatan dari bangunan jenis ini, atau dari unit penyembuh kalau `None`, persen.
pub(crate) fn cares(by: Option<BuildingKind>) -> impl Fn(&Effect) -> i32 {
    move |effect| match (effect, by) {
        (Effect::Heal { of: Healing::By(kinds), percent, .. }, Some(kind)) if kinds.contains(&kind) => *percent,
        (Effect::Heal { of: Healing::Medics, percent, .. }, None) => *percent,
        _ => 0,
    }
}

/// Tambahan satu stat bangunan: angka datar dan persennya.
pub(crate) fn raises(
    kind: BuildingKind,
    wanted: Stat,
) -> (impl Fn(&Effect) -> i32 + Copy, impl Fn(&Effect) -> i32 + Copy) {
    let read = move |effect: &Effect| match effect {
        Effect::BuildingStat { stat, buildings, flat, percent, versus }
            if *stat == wanted && versus.is_empty() && (buildings.is_empty() || buildings.contains(&kind)) =>
        {
            (*flat, *percent)
        }
        _ => (0, 0),
    };
    (move |effect: &Effect| read(effect).0, move |effect: &Effect| read(effect).1)
}

/// Kerusakan satu serangan (`TMP-1`).
pub(crate) const fn damage(attack: i32, matrix: i32, armor: i32) -> i32 {
    let hit = rounded(attack as i64 * matrix as i64, 100) - armor;
    if hit < 1 { 1 } else { hit }
}
