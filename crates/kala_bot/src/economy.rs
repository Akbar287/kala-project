//! Perencana ekonomi (`BOT-2`): pekerja, bangunan, naik zaman, dan pasar.

use crate::site::Search;
use crate::{Bot, gap};
use kala_data::{BuildingKind, Command, Cost, EntityId, Resource, TICKS_PER_SECOND, TILE, UnitClass};
use kala_sim::{Duty, OwnBuilding, View};

/// Tunggu sebelum mencari tempat lagi untuk jenis yang tidak kebagian lahan.
const RETRY_TICKS: u32 = 600;
/// Pembangun untuk satu bangunan baru, ditambah satu tiap sekian pekerja yang dimiliki.
const BUILDERS: usize = 2;
const WORKERS_PER_BUILDER: usize = 25;
const TRADE: u16 = 100;
/// Stok sebanyak ini lebih baik ditukar dengan harga berapa pun daripada didiamkan.
const PLENTY: i32 = 800;

/// Sumber daya yang ditabung untuk naik zaman.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reserve(Cost);

impl Reserve {
    pub fn amounts(&self) -> [i32; Resource::COUNT] {
        self.0.amounts()
    }
}

impl Bot {
    /// Bagian pemasukan yang disisihkan tiap tick, kalau tingkat ini menabung (`UJI-4`).
    pub(crate) fn set_aside(&mut self, view: &View<'_>) {
        if !self.level.savings.is_empty() {
            let income: i32 = view.me().income().iter().sum();
            self.bank += i64::from(income) * i64::from(Self::by_age(&self.level.savings, view));
        }
    }

    /// Biaya naik zaman yang sudah terkumpul di tabungan. Pangan disisihkan terakhir, karena
    /// pekerja baru memerlukannya dan pekerja mempercepat sisanya.
    fn saved_for_age(&self, cost: &Cost) -> Cost {
        let mut left = self.bank / i64::from(100 * 60 * TICKS_PER_SECOND);
        let mut saved = [0; Resource::COUNT];
        for slot in (0..Resource::COUNT).rev() {
            saved[slot] = i64::from(cost.amounts()[slot]).min(left) as i32;
            left -= i64::from(saved[slot]);
        }
        Cost::from_amounts(saved)
    }

    /// Pekerja didahulukan. Setelah cukup dan pertahanan dasarnya ada, bot menabung untuk naik zaman.
    pub(crate) fn plan_savings(&mut self, view: &View<'_>) {
        let (workers, wanted) = (view.me().workers(), Self::by_age(&self.level.workers, view));
        let ready = workers * 10 >= wanted * 8 && self.count(BuildingKind::Barracks) > 0;
        let next = view.advance_cost();
        // Yang menabung menyisihkan sedikit demi sedikit dan tidak memakainya untuk apa pun.
        self.locked = match &next {
            Some(cost) if !self.level.savings.is_empty() => self.saved_for_age(cost),
            _ => Cost::default(),
        };
        let mut saved =
            if self.level.savings.is_empty() { next.filter(|_| ready).unwrap_or_default() } else { self.locked };
        if workers < wanted
            && let Some(kind) = view.data().unit_in_line(UnitClass::Civ, 1)
        {
            saved.food = saved.food.max(view.unit_cost(kind).food);
        }
        // Lini yang tertinggal zaman dinaikkan sebelum pasukannya ditambah.
        if let Some((_, _, kind)) = self.outdated(view) {
            let price = view.upgrade_cost(kind).amounts();
            let kept = saved.amounts();
            saved = Cost::from_amounts(std::array::from_fn(|slot| kept[slot].max(price[slot])));
        }
        // Rumah dan tempat kerja yang sudah dapat lahan tidak boleh kalah cepat dari pasukan baru.
        if let Some(def) = self.search.as_ref().and_then(|search| view.data().building(search.kind)) {
            saved.wood = saved.wood.max(def.cost.wood);
            saved.mineral = saved.mineral.max(def.cost.mineral);
        }
        // Saat diserang semuanya dipakai untuk bertahan.
        self.reserve = Reserve(if self.threat.is_some() { Cost::default() } else { saved });
    }

    /// Cukup untuk pekerja dan bangunan, yang hanya menunggu tabungan yang benar-benar disisihkan.
    fn can_pay(&self, view: &View<'_>, cost: &Cost) -> bool {
        let needed = cost.amounts().into_iter().zip(self.locked.amounts());
        view.me().stock().into_iter().zip(needed).all(|(have, (need, kept))| need == 0 || have >= need + kept)
    }

    fn town(&self) -> Option<&OwnBuilding> {
        self.survey.buildings.iter().find(|building| building.kind == BuildingKind::TownCenter && building.done)
    }

    /// Pekerja yang dibutuhkan satu sumber daya: pembagian di data, dikurangi kalau stoknya menumpuk.
    fn wanted_hands(&self, view: &View<'_>, resource: Resource) -> i32 {
        let shares = &self.level.gather;
        let share = shares[usize::from(view.me().age() - 1).min(shares.len() - 1)].amounts();
        let (stock, kept) = (view.me().stock(), self.reserve.amounts());
        let weight = |slot: usize| match stock[slot] - kept[slot] {
            _ if !self.is_reachable(view, Resource::ALL[slot]) => 0,
            ..250 => share[slot] * 4,
            250..500 => share[slot] * 2,
            500..1000 => share[slot],
            _ => 0,
        };
        let total = (0..Resource::COUNT).map(weight).sum::<i32>().max(1);
        // Di atas batas niaga hasilnya terbuang (`EKO-3`).
        let age = view.data().age(view.me().age());
        let useful = (age.commerce_cap + age.worker_rate - 1) / age.worker_rate;
        ((view.me().workers() * weight(resource as usize) + total / 2) / total).min(useful)
    }

    /// Bangunan yang bisa menghasilkan sumber daya ini, dari yang paling disukai.
    const fn makers(resource: Resource, age: u8) -> &'static [BuildingKind] {
        match resource {
            // Hewan buruan habis dalam hitungan menit, jadi hanya untuk pembukaan.
            Resource::Food if age > 1 => &[BuildingKind::Farm, BuildingKind::Ranch],
            Resource::Food => &[BuildingKind::HuntersLodge, BuildingKind::Farm, BuildingKind::Ranch],
            Resource::Wood => &[BuildingKind::LumberCamp],
            Resource::Mineral => &[BuildingKind::Mine],
            Resource::Wealth => &[BuildingKind::Mine, BuildingKind::Plantation],
            Resource::Knowledge => &[BuildingKind::University],
            // Dari hasil per pekerja yang terbaik. Yang tidak kebagian tempat dilewati.
            Resource::Energy => &[
                BuildingKind::FusionPlant,
                BuildingKind::SolarFarm,
                BuildingKind::WindFarm,
                BuildingKind::EnergyWell,
                BuildingKind::GeothermalPlant,
                BuildingKind::HydroPlant,
                BuildingKind::NuclearPlant,
            ],
        }
    }

    /// Boleh didirikan di zaman ini, dan belum lama ini gagal mendapat tempat.
    fn is_open(&self, view: &View<'_>, kind: BuildingKind) -> bool {
        let known = view.data().building(kind).is_some_and(|def| def.offered && def.age <= view.me().age());
        known && self.no_room[kind as usize] <= view.tick()
    }

    /// Masih ada tempat kerjanya, atau masih bisa dibuatkan. Deposit bisa habis (`EKO-6`).
    fn is_reachable(&self, view: &View<'_>, resource: Resource) -> bool {
        self.survey.buildings.iter().any(|site| site.resource == Some(resource))
            || Self::makers(resource, view.me().age()).iter().any(|kind| self.is_open(view, *kind))
    }

    fn hands_on(&self, resource: Resource) -> i32 {
        let sites = self.survey.buildings.iter().filter(|building| building.resource == Some(resource));
        sites.map(|building| building.staff).sum()
    }

    /// Sumber daya yang paling kekurangan pekerja dulu.
    fn shortages(&self, view: &View<'_>) -> Vec<(i32, Resource)> {
        let gaps =
            Resource::ALL.map(|resource| (self.wanted_hands(view, resource) - self.hands_on(resource), resource));
        let mut gaps: Vec<_> = gaps.into_iter().filter(|(gap, _)| *gap > 0).collect();
        gaps.sort_by_key(|(gap, resource)| (-gap, *resource));
        gaps
    }

    fn nearest<'a>(sites: impl Iterator<Item = &'a OwnBuilding>, from: (i32, i32)) -> Option<&'a OwnBuilding> {
        sites.min_by_key(|building| (gap(building.center, from), building.id))
    }

    /// Memberi kerja pada pekerja yang menganggur, dan pembangun pada bangunan yang terbengkalai.
    pub(crate) fn employ(&mut self, view: &View<'_>) -> Option<Command> {
        let workers = || self.survey.units.iter().filter(|unit| unit.class == UnitClass::Civ);
        if let Some(site) = self.survey.buildings.iter().find(|building| !building.done && building.staff == 0) {
            let free = |unit: &&kala_sim::OwnUnit| !matches!(unit.duty, Duty::Working(id) if self.is_unfinished(id));
            let helper = workers().filter(free).min_by_key(|unit| (gap(unit.at, site.center), unit.id))?;
            return Some(Command::Work { units: vec![helper.id], building: site.id, queued: false });
        }
        let first = workers().find(|unit| unit.duty == Duty::Idle)?;
        let open = |resource: Option<Resource>| {
            let sites = self.survey.buildings.iter();
            let sites = sites.filter(move |site| site.done && site.staff < site.places && site.resource.is_some());
            Self::nearest(sites.filter(move |site| resource.is_none() || site.resource == resource), first.at)
        };
        let shortages = self.shortages(view);
        let site = shortages.iter().find_map(|(_, resource)| open(Some(*resource)));
        let short = shortages.iter().find(|(_, resource)| site.is_some_and(|site| site.resource == Some(*resource)));
        // Lebih baik mengerjakan apa saja daripada menganggur.
        let site = site.or_else(|| open(None))?;
        let limit = (site.places - site.staff).min(short.map_or(1, |(gap, _)| *gap)).max(1) as usize;
        let mut idle: Vec<_> = workers().filter(|unit| unit.duty == Duty::Idle).collect();
        idle.sort_by_key(|unit| (gap(unit.at, site.center), unit.id));
        let units = idle.into_iter().take(limit).map(|unit| unit.id).collect();
        Some(Command::Work { units, building: site.id, queued: false })
    }

    fn is_unfinished(&self, id: EntityId) -> bool {
        self.survey.buildings.iter().any(|building| building.id == id && !building.done)
    }

    pub(crate) fn train_worker(&self, view: &View<'_>) -> Option<Command> {
        // Kota yang antreannya paling pendek, jadi kota baru ikut melatih.
        let towns = self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::TownCenter && site.done);
        let coming: usize = towns.clone().map(|town| town.queue).sum();
        let town = towns.min_by_key(|town| (town.queue, town.id)).filter(|town| town.queue < 2)?;
        let kind = view.data().unit_in_line(UnitClass::Civ, 1)?;
        let enough = view.me().workers() + coming as i32 >= Self::by_age(&self.level.workers, view);
        let affordable = self.can_pay(view, &view.unit_cost(kind));
        (!enough && affordable).then_some(Command::Train { building: town.id, unit: kind })
    }

    /// Bangunan berikutnya: yang kedua adalah sumber daya yang dicari sebuah tambang.
    fn next_building(&self, view: &View<'_>) -> Option<(BuildingKind, Option<Resource>)> {
        let me = view.me();
        let (age, workers) = (me.age(), me.workers());
        let allowed = |kind: BuildingKind| self.is_open(view, kind);
        let (population, room) = me.population();
        let limit = view.data().age(age).population_cap;
        let coming = self.survey.buildings.iter().filter(|site| site.kind == BuildingKind::House && !site.done).count();
        if room < limit && coming == 0 && population + 4 + 2 * i32::from(age) >= room && allowed(BuildingKind::House) {
            return Some((BuildingKind::House, None));
        }
        // Tempat kerja untuk sumber daya yang pekerjanya kurang.
        for (short, resource) in self.shortages(view) {
            let sites = self.survey.buildings.iter().filter(|site| site.resource == Some(resource));
            let free: i32 = sites.map(|site| (site.places - site.staff).max(0)).sum();
            if free >= short {
                continue;
            }
            if let Some(kind) = Self::makers(resource, age).iter().copied().find(|kind| allowed(*kind)) {
                return Some((kind, Some(resource)));
            }
        }
        // Kota baru membuka lahan dan deposit baru (`EKO-16`).
        if view.has_room_for_city()
            && age >= 3
            && workers >= 20
            && self.threat.is_none()
            && allowed(BuildingKind::TownCenter)
        {
            return Some((BuildingKind::TownCenter, None));
        }
        // Bangunan militer menyusul setelah ekonominya jalan.
        let due = self.level.buildings.iter().find(|(kind, hands, count)| {
            workers >= *hands && self.count(*kind) < usize::from(*count) && allowed(*kind)
        });
        due.map(|(kind, ..)| (*kind, None))
    }

    /// Mencari tempat, lalu mendirikan bangunan setelah stoknya cukup.
    pub(crate) fn build(&mut self, view: &View<'_>) -> Option<Command> {
        let Some(search) = self.search.take_if(|search| search.finished) else {
            if self.search.is_none() {
                let centers: Vec<_> = self.survey.buildings.iter().map(|building| building.center).collect();
                self.search = self
                    .next_building(view)
                    .map(|(kind, wanted)| Search::new(kind, wanted, Search::around(kind, view, &centers)));
            }
            return None;
        };
        let kind = search.kind;
        let Some((x, y)) = search.found() else {
            self.no_room[kind as usize] = view.tick() + RETRY_TICKS;
            return None;
        };
        // Selama mencari, keadaan bisa berubah.
        if !view.can_place(kind, x, y) {
            return None;
        }
        let def = view.data().building(kind)?;
        if !self.can_pay(view, &view.building_cost(kind)) {
            // Tempatnya diingat sampai stoknya cukup, kecuali ada kebutuhan lain yang lebih mendesak.
            let wanted = search.wanted;
            if self.next_building(view) == Some((kind, wanted)) {
                self.search = Some(search);
            }
            return None;
        }
        let half = i32::from(def.size) * TILE / 2;
        let center = (x * TILE + half, y * TILE + half);
        let mut hands: Vec<_> = self.survey.units.iter().filter(|unit| unit.class == UnitClass::Civ).collect();
        hands.retain(|unit| !matches!(unit.duty, Duty::Working(site) if self.is_unfinished(site)));
        let crew = BUILDERS + hands.len() / WORKERS_PER_BUILDER;
        // Yang menganggur dulu, lalu yang terdekat.
        hands.sort_by_key(|unit| (unit.duty != Duty::Idle, gap(unit.at, center), unit.id));
        let units: Vec<EntityId> = hands.into_iter().take(crew).map(|unit| unit.id).collect();
        let (x, y) = (x as u16, y as u16);
        (!units.is_empty()).then_some(Command::Build { units, kind, x, y, queued: false })
    }

    pub(crate) fn advance(&self, view: &View<'_>) -> Option<Command> {
        let cost = view.advance_cost().filter(|cost| self.reserve.0.total() >= cost.total())?;
        let town = self.town()?;
        let stock = view.me().stock();
        let enough = stock.into_iter().zip(cost.amounts()).all(|(have, need)| have >= need);
        enough.then_some(Command::AdvanceAge { building: town.id })
    }

    /// Spesialisasi kota baru dan kebijakan nasional, menurut urutan di data (`EKO-7`, `EKO-8`).
    pub(crate) fn govern(&self, view: &View<'_>) -> Option<Command> {
        if let Some(city) = view.unfocused_city() {
            let turn = self.count(BuildingKind::TownCenter).saturating_sub(1).min(self.level.focus.len() - 1);
            return Some(Command::Specialize { city, focus: self.level.focus[turn] });
        }
        let (_, policy) = *self.level.policies.iter().rfind(|(age, _)| *age <= view.me().age())?;
        view.may_choose(policy).then_some(Command::Policy { policy })
    }

    pub(crate) fn research(&mut self, view: &View<'_>) -> Option<Command> {
        for site in self.survey.buildings.iter().filter(|site| site.done && site.queue == 0) {
            let options = view.researchable(site.kind);
            let affordable = options.into_iter().filter(|tech| self.can_spend(view, &view.research_cost(*tech)));
            let choices: Vec<u8> = affordable.collect();
            // Balai Kota mengutamakan pekerja, jadi risetnya menunggu sampai pekerjanya cukup.
            let busy = site.kind == BuildingKind::TownCenter
                && view.me().workers() * 10 < Self::by_age(&self.level.workers, view) * 7;
            if !choices.is_empty() && !busy {
                let tech = choices[self.rng.below(choices.len() as u32) as usize];
                return Some(Command::Research { building: site.id, tech });
            }
        }
        None
    }

    /// Menukar yang berlimpah dengan yang paling kurang (`EKO-9`).
    pub(crate) fn trade(&self, view: &View<'_>) -> Option<Command> {
        self.survey.buildings.iter().find(|site| site.kind == BuildingKind::Market && site.done)?;
        let stock = view.me().stock();
        let kept = self.reserve.amounts();
        let spare = |good: Resource| stock[good as usize] - kept[good as usize];
        let goods: Vec<Resource> = Resource::ALL.into_iter().filter(|good| view.may_trade(*good)).collect();
        let sell = goods.iter().copied().max_by_key(|good| (spare(*good), std::cmp::Reverse(*good)))?;
        let buy = goods.iter().copied().min_by_key(|good| (spare(*good), *good))?;
        // Harga jelek tetap diterima kalau barangnya menumpuk, atau kalau pasar satu-satunya sumbernya,
        // misalnya setelah hutan terakhir habis.
        let quote = view.quote(sell, buy, TRADE);
        let last_resort = spare(sell) >= PLENTY || view.me().income()[buy as usize] == 0;
        let worthwhile = quote * 2 >= i32::from(TRADE) || (quote > 0 && last_resort);
        (spare(sell) >= 200 && spare(buy) < 60 && worthwhile).then_some(Command::Trade { sell, buy, amount: TRADE })
    }

    /// Memindahkan pekerja dari sumber daya yang kelebihan ke yang kekurangan.
    pub(crate) fn rebalance(&self, view: &View<'_>) -> Option<Command> {
        let surplus = |resource: &Resource| self.hands_on(*resource) - self.wanted_hands(view, *resource);
        let from =
            Resource::ALL.into_iter().max_by_key(|resource| (surplus(resource), std::cmp::Reverse(*resource)))?;
        let (_, to) = *self.shortages(view).iter().find(|(gap, _)| *gap >= 2).filter(|_| surplus(&from) >= 2)?;
        let site = self
            .survey
            .buildings
            .iter()
            .find(|site| site.done && site.resource == Some(to) && site.staff < site.places)?;
        let leaves = |unit: &&kala_sim::OwnUnit| match unit.duty {
            Duty::Working(id) => {
                self.survey.buildings.iter().any(|building| building.id == id && building.resource == Some(from))
            }
            _ => false,
        };
        let units = self.survey.units.iter().filter(leaves).take(2).map(|unit| unit.id).collect();
        Some(Command::Work { units, building: site.id, queued: false })
    }
}
