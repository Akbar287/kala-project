//! Zaman AI: komputasi pusat data, program, dan kawanan drone (`ZAI-1` sampai `ZAI-3`).

use crate::hash::Hasher;
use crate::players::STOCK_UNIT;
use crate::tables::times;
use crate::units::{NONE, Task};
use crate::world::{Event, World};
use kala_data::{
    BuildingKind, Effect, EntityId, ProgramDef, Resource, Skill, TICKS_PER_SECOND, UnitClass, What, sort_by_key,
};
use serde::{Deserialize, Serialize};

/// Pusat data yang mati baru menyala lagi kalau Energinya cukup untuk sekian detik, supaya tidak berkedip.
const RELIGHT_SECONDS: i64 = 10;

/// Program yang sedang dinyalakan atau sudah menyala.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Running {
    pub program: u8,
    /// Mulai bekerja di tick ini.
    pub ready: u32,
}

/// Musuh yang baru saja hilang dari pandangan (`ZAI-2`, Intelijen Prediktif).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trace {
    pub unit: EntityId,
    pub kind: u8,
    pub owner: u8,
    pub at: (i32, i32),
    /// Arah jalannya saat terakhir terlihat, atau nol kalau diam.
    pub face: (i8, i8),
    /// Tick terakhir terlihat.
    pub seen: u32,
}

/// Keadaan Zaman AI satu pemain. Kosong sebelum ia punya pusat data.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Future {
    /// Urut dari yang paling dulu dinyalakan.
    pub programs: Vec<Running>,
    /// Program yang sudah bekerja, satu bit per nomor.
    pub active: u16,
    /// Komputasi yang tersedia dan yang terpakai.
    pub compute: i32,
    pub used: i32,
    /// Energi per menit untuk pusat data yang menyala.
    pub energy: i32,
    /// Tick saat komputasinya mulai kurang, atau 0.
    pub short: u32,
    /// Kelipatan program yang tumbuh tiap menit tanpa Insiden.
    pub growth: u8,
    /// Riset selesai sejak hadiah terakhir.
    pub studied: u8,
    pub traces: Vec<Trace>,
    /// Tingkat otonomi, dan tick saat boleh diganti lagi (`ZAI-5`).
    pub autonomy: u8,
    pub autonomy_until: u32,
    /// Kepercayaan sudah mulai dihitung, dan nilainya dalam seperenam puluh poin.
    pub open: bool,
    pub trust: i32,
    /// Insiden yang sudah terjadi, dan tick yang terakhir (`ZAI-7`).
    pub incidents: u8,
    pub calm: u32,
    /// Tick saat serangan siber berikutnya siap, dan saat tangkisannya siap lagi (`ZAI-2`).
    pub strike_at: u32,
    pub ward_at: u32,
    /// Tick saat senjata strategis berikutnya boleh diluncurkan (`TMP-8`).
    pub launch_at: u32,
}

impl Future {
    pub fn runs(&self, program: usize) -> bool {
        self.active >> program & 1 == 1
    }

    /// Pemain yang belum menyentuh Zaman AI tidak mengubah hash.
    pub fn hash_into(&self, hasher: &mut Hasher) {
        if *self == Self::default() {
            return;
        }
        for running in &self.programs {
            hasher.word(u32::from(running.program) + 1);
            hasher.word(running.ready);
        }
        for value in [self.compute, self.used, self.energy] {
            hasher.word(value.cast_unsigned());
        }
        hasher.word(self.short);
        hasher.word(u32::from(self.active) << 16 | u32::from(self.growth) << 8 | u32::from(self.studied));
        for trace in &self.traces {
            hasher.word(trace.unit.0);
            hasher.word(trace.at.0.cast_unsigned());
            hasher.word(trace.at.1.cast_unsigned());
            hasher.word(trace.seen);
        }
        hasher.word(u32::from(self.autonomy) | u32::from(self.open) << 8 | u32::from(self.incidents) << 16);
        for value in [self.autonomy_until, self.trust.cast_unsigned(), self.calm] {
            hasher.word(value);
        }
        // Yang belum pernah menyerang atau menangkal tidak mengubah hash.
        for (mark, value) in [(1, self.strike_at), (2, self.ward_at), (3, self.launch_at)] {
            if value > 0 {
                hasher.word(mark);
                hasher.word(value);
            }
        }
    }
}

impl World {
    /// Program pemain ini sedang bekerja dan punya kemampuan khusus: kemampuannya.
    pub(crate) fn skills(&self, player: u8) -> impl Iterator<Item = Skill> + '_ {
        let state = &self.players[usize::from(player)];
        let running = self.tables.programs(state.nation).filter(|(index, _)| state.future.runs(*index));
        running.filter_map(|(_, program)| program.skill)
    }

    /// Semua yang terjadi di Zaman AI, sekali per detik (langkah 9 §12.4).
    pub(crate) fn run_ai(&mut self) {
        for player in 0..self.player_count() {
            let state = &self.players[usize::from(player)];
            if state.defeated || state.age < self.first_center_age() {
                continue;
            }
            self.power_centers(player);
            self.settle_programs(player);
            self.balance_compute(player);
            // Yang baru saja dimatikan langsung berhenti bekerja.
            self.settle_programs(player);
            self.watch_enemies(player);
            self.run_trust(player);
        }
        self.run_rogues();
        self.run_selfguard();
    }

    /// Zaman pusat data pertama kali berguna.
    fn first_center_age(&self) -> u8 {
        self.tables.data.ai.centers.compute.first().map_or(u8::MAX, |(age, _)| *age)
    }

    /// Program dan otonomi sudah terbuka untuk pemain ini.
    pub(crate) fn has_ai(&self, player: u8) -> bool {
        self.players[usize::from(player)].age >= self.tables.data.ai.age
    }

    /// Bangunan sejenis ini milik pemain yang sudah jadi, dari yang paling tua.
    fn elders(&self, player: u8, kind: BuildingKind) -> Vec<usize> {
        let own = self.buildings.rows().filter(|row| {
            self.buildings.owner[*row] == player && self.buildings.kind[*row] == kind && self.buildings.done[*row]
        });
        let mut own: Vec<usize> = own.collect();
        sort_by_key(&mut own, |row| (self.buildings.founded[*row], *row));
        own
    }

    /// Energi satu pusat data per menit.
    fn center_draw(&self, player: u8) -> i32 {
        if !self.has_ai(player) {
            return 0;
        }
        let less = self.player_total(player, |effect| match effect {
            Effect::EnergyUse { buildings, percent } if buildings.contains(&BuildingKind::DataCenter) => *percent,
            _ => 0,
        });
        times(self.tables.data.ai.centers.energy, (100 + less).max(0))
    }

    /// Pusat data membayar Energinya. Yang paling baru mati lebih dulu kalau stoknya kurang (`ZAI-1`).
    fn power_centers(&mut self, player: u8) {
        let draw = self.center_draw(player);
        let second = i64::from(draw) * STOCK_UNIT / 60;
        let (mut lit, mut short) = (0, false);
        for row in self.elders(player, BuildingKind::DataCenter) {
            let stock = &mut self.players[usize::from(player)].stock[Resource::Energy as usize];
            let needed = if self.buildings.dark[row] { second * RELIGHT_SECONDS } else { second };
            short |= *stock < needed;
            if short != self.buildings.dark[row] {
                self.buildings.dark[row] = short;
                if short {
                    let shape = self.buildings.shape_of(row);
                    self.events.push(Event::Dark { player, at: (shape.x, shape.y) });
                }
            }
            if !short {
                *stock -= second;
                lit += 1;
            }
        }
        self.players[usize::from(player)].future.energy = draw * lit;
    }

    /// Pusat data pemain ini yang mati karena Energinya kurang.
    pub(crate) fn dark_centers(&self, player: u8) -> i32 {
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        own.filter(|row| self.buildings.dark[*row]).count() as i32
    }

    /// Pusat data ini sedang menghitung.
    pub(crate) fn is_computing(&self, row: usize) -> bool {
        self.buildings.done[row] && self.buildings.hp[row] > 0 && !self.buildings.dark[row] && !self.is_halted(row)
    }

    /// Komputasi yang tersedia sekarang.
    fn supply_of(&self, player: u8) -> i32 {
        let each = self.tables.data.ai.center_compute(self.players[usize::from(player)].age);
        let centers = self.elders(player, BuildingKind::DataCenter);
        let mut total = centers.into_iter().filter(|row| self.is_computing(*row)).count() as i32 * each;
        for skill in self.skills(player) {
            match skill {
                Skill::Convoy { percent } => {
                    let carts = self.units.rows().filter(|row| {
                        self.units.owner[*row] == player && self.freight_of(*row) == Some(BuildingKind::DataCenter)
                    });
                    total += carts.count() as i32 * times(each, percent);
                }
                Skill::Lease { compute } => total += compute,
                _ => {}
            }
        }
        let flat = self.player_total(player, |effect| match effect {
            Effect::Compute { flat, .. } => *flat,
            _ => 0,
        });
        let more = self.player_total(player, |effect| match effect {
            Effect::Compute { percent, .. } => *percent,
            _ => 0,
        });
        times(total + flat, 100 + more) + self.echoed_compute(player)
    }

    /// Lembaga yang kebagian komputasi, sebanyak yang cukup: komputasinya dan kepercayaan yang ditambahnya
    /// per menit (`ZAI-6`). Mereka selalu didahulukan.
    pub(crate) fn institutes(&self, player: u8, supply: i32) -> (i32, i32) {
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player && self.buildings.done[*row]);
        let own = own.filter(|row| self.buildings.hp[*row] > 0 && !self.is_halted(*row));
        let defs = own.map(|row| self.tables.building(self.buildings.kind[row])).filter(|def| def.compute > 0);
        defs.fold((0, 0), |(used, trust), def| {
            if used + def.compute <= supply { (used + def.compute, trust + def.trust) } else { (used, trust) }
        })
    }

    pub(crate) fn program(&self, player: u8, program: u8) -> Option<&ProgramDef> {
        let nation = self.players[usize::from(player)].nation;
        self.tables.programs(nation).find(|(index, _)| *index == usize::from(program)).map(|(_, def)| def)
    }

    fn program_use(&self, player: u8) -> i32 {
        let running = self.players[usize::from(player)].future.programs.iter();
        running.filter_map(|running| self.program(player, running.program)).map(|def| def.compute).sum()
    }

    /// Kawanan drone pemain ini, dari yang paling lama. Yang memakai komputasi saja kalau `hungry`.
    pub(crate) fn flocks(&self, player: u8, hungry: bool) -> Vec<usize> {
        let own = self.units.rows().filter(|row| {
            let kind = usize::from(self.units.kind[*row]);
            self.units.owner[*row] == player
                && self.tables.kinds[kind].swarm
                && !(hungry && self.tables.data.units[kind].knack.frugal)
        });
        let mut own: Vec<usize> = own.collect();
        sort_by_key(&mut own, |row| (self.units.born[*row], self.units.id(*row)));
        own
    }

    /// Komputasi yang kurang mematikan program yang paling baru, lalu mendaratkan kawanan yang paling baru.
    fn balance_compute(&mut self, player: u8) {
        let supply = self.supply_of(player);
        let ((institutes, _), each) = (self.institutes(player, supply), self.tables.data.ai.swarms.compute);
        // Proyek Selaras didahulukan setelah lembaga. Kalau tidak cukup, ia menunggu dan tetap menyitanya.
        let fixed = institutes + self.project_use(player).min(supply - institutes);
        let flocks = self.flocks(player, true);
        let wanted = |world: &Self| fixed + world.program_use(player) + flocks.len() as i32 * each;
        if wanted(self) > supply && !self.is_backed_up(player) {
            // Mematikan yang tidak memakai komputasi tidak menolong.
            let hungry = |world: &Self| {
                let running = &world.players[usize::from(player)].future.programs;
                running.iter().rposition(|it| world.program(player, it.program).is_some_and(|def| def.compute > 0))
            };
            while wanted(self) > supply
                && let Some(last) = hungry(self)
            {
                let lost = self.players[usize::from(player)].future.programs.remove(last);
                self.events.push(Event::ProgramLost { player, program: lost.program });
            }
        } else if wanted(self) <= supply {
            self.players[usize::from(player)].future.short = 0;
        }
        let left = (supply - fixed - self.program_use(player)).max(0);
        let aloft = if each > 0 { (left / each) as usize } else { usize::MAX };
        let calm = self.players[usize::from(player)].future.short > 0;
        for (index, row) in flocks.iter().copied().enumerate() {
            self.ground(row, index >= aloft && !calm);
        }
        let used = fixed + self.program_use(player) + flocks.len().min(aloft) as i32 * each;
        let future = &mut self.players[usize::from(player)].future;
        (future.compute, future.used) = (supply, used);
    }

    /// Kekurangannya masih ditoleransi karena pusat data di kota lain mencadangkannya.
    fn is_backed_up(&mut self, player: u8) -> bool {
        let seconds = self.skills(player).find_map(|skill| match skill {
            Skill::Backup { seconds } => Some(seconds),
            _ => None,
        });
        let Some(seconds) = seconds.filter(|_| !self.elders(player, BuildingKind::DataCenter).is_empty()) else {
            return false;
        };
        let tick = self.tick;
        let short = &mut self.players[usize::from(player)].future.short;
        if *short == 0 {
            *short = tick;
        }
        let spent = tick - *short;
        let kept = spent < seconds.cast_unsigned() * TICKS_PER_SECOND;
        if !kept {
            *short = 0;
        }
        kept
    }

    /// Kawanan yang mendarat berhenti di tempat dan tidak bertempur.
    fn ground(&mut self, row: usize, down: bool) {
        if self.units.grounded[row] != down {
            self.units.grounded[row] = down;
            if down {
                self.lower_weapon(row);
            }
        }
    }

    /// Unit ini sedang tidak bisa berbuat apa-apa.
    pub(crate) fn is_down(&self, row: usize) -> bool {
        self.units.grounded[row] || self.is_stunned(row)
    }

    /// Program yang sudah siap mulai bekerja, dan yang waktunya habis dimatikan.
    fn settle_programs(&mut self, player: u8) {
        let tick = self.tick;
        let lasts = |world: &Self, program: u8| world.program(player, program).map_or(0, |def| def.lasts);
        let over: Vec<u8> = self.players[usize::from(player)]
            .future
            .programs
            .iter()
            .filter(|running| {
                let lasts = lasts(self, running.program).cast_unsigned() * TICKS_PER_SECOND;
                lasts > 0 && tick >= running.ready + lasts
            })
            .map(|running| running.program)
            .collect();
        let future = &mut self.players[usize::from(player)].future;
        future.programs.retain(|running| !over.contains(&running.program));
        let ready = future.programs.iter().filter(|running| running.ready <= tick);
        let active = ready.clone().fold(0, |bits, running| bits | 1_u16 << running.program);
        // Program yang tumbuh dihitung sejak ia menyala.
        let minutes = |since: u32| (tick - since) / (60 * TICKS_PER_SECOND);
        let ready: Vec<Running> = ready.copied().collect();
        let growth = ready.iter().filter_map(|running| {
            let def = self.program(player, running.program).filter(|def| def.grows > 0)?;
            // Insiden mengulang hitungannya dari awal.
            let calm = self.players[usize::from(player)].future.calm;
            Some(minutes(running.ready.max(calm)).min(def.grows.cast_unsigned()))
        });
        let growth = growth.max().unwrap_or(0) as u8;
        let future = &mut self.players[usize::from(player)].future;
        if (future.active, future.growth) != (active, growth) {
            (future.active, future.growth) = (active, growth);
            self.refresh_fighters(usize::from(player));
        }
    }

    // Perintah.

    /// Mengapa program ini belum bisa dinyalakan, atau `None` kalau bisa. Harganya tidak diperiksa.
    pub(crate) fn program_refusal(&self, player: u8, def: &ProgramDef) -> Option<&'static str> {
        let future = &self.players[usize::from(player)].future;
        if future.programs.len() >= usize::from(self.tables.data.ai.slots) {
            Some("reason-program-slots")
        } else if def.compute > future.compute - future.used || future.compute == 0 {
            Some("reason-compute")
        } else {
            None
        }
    }

    pub(crate) fn order_program(&mut self, player: u8, program: u8, on: bool) {
        let running = self.players[usize::from(player)].future.programs.iter().any(|it| it.program == program);
        if !on {
            self.players[usize::from(player)].future.programs.retain(|running| running.program != program);
            // Mati seketika (`ZAI-2`).
            if self.has_ai(player) {
                self.balance_compute(player);
                self.settle_programs(player);
            }
            return;
        }
        let Some(def) = self.program(player, program).filter(|_| self.has_ai(player) && !running) else { return };
        let price = def.price;
        if self.program_refusal(player, def).is_some() || !self.players[usize::from(player)].pay(&price) {
            return;
        }
        let ready = self.tick + self.tables.data.ai.boot_seconds.cast_unsigned() * TICKS_PER_SECOND;
        self.players[usize::from(player)].future.programs.push(Running { program, ready });
        self.balance_compute(player);
    }

    // Kawanan drone.

    /// Kawanan pemain ini dan batasnya.
    pub(crate) fn swarm_room(&self, player: u8) -> [i32; 2] {
        let more = self.skills(player).map(|skill| if let Skill::Swarms { more } = skill { more } else { 0 });
        [self.flocks(player, false).len() as i32, self.tables.data.ai.swarms.limit + more.sum::<i32>()]
    }

    /// Mengapa satu kawanan lagi belum bisa dibuat. `None` juga untuk unit yang bukan kawanan.
    pub(crate) fn swarm_refusal(&self, player: u8, kind: u8) -> Option<&'static str> {
        if !self.tables.kinds[usize::from(kind)].swarm {
            return None;
        }
        let own = self.buildings.rows().filter(|row| self.buildings.owner[*row] == player);
        let queued = own.flat_map(|row| self.building_queues[row].iter());
        let queued = queued.filter(|job| {
            matches!(job.what, crate::buildings::JobKind::Train(kind) if self.tables.kinds[usize::from(kind)].swarm)
        });
        let queued = queued.count() as i32;
        let [have, limit] = self.swarm_room(player);
        let future = &self.players[usize::from(player)].future;
        let frugal = self.tables.data.units[usize::from(kind)].knack.frugal;
        if have + queued >= limit {
            Some("reason-swarm-limit")
        } else if !frugal && future.used + (queued + 1) * self.tables.data.ai.swarms.compute > future.compute {
            Some("reason-compute")
        } else {
            None
        }
    }

    // Kemampuan program.

    /// Pekerjaan jenis ini selesai sekian persen lebih cepat berkat program yang menyala.
    pub(crate) fn hurried(&self, player: u8, work: &What) -> i32 {
        self.tables.hurry(self.players[usize::from(player)].perks(), work).clamp(0, 80)
    }

    /// Hasil sampingan satu bangunan: sumber daya dan jumlahnya, dari hasil sebanyak ini.
    pub(crate) fn byproduct(&self, row: usize, amount: i64) -> Option<(Resource, i64)> {
        let player = &self.players[usize::from(self.buildings.owner[row])];
        if player.future.active == 0 {
            return None;
        }
        self.skills(self.buildings.owner[row]).find_map(|skill| match skill {
            Skill::Byproduct { building, resource, percent } if building == self.buildings.kind[row] => {
                Some((resource, amount * i64::from(percent) / 100))
            }
            _ => None,
        })
    }

    /// Potongan harga riset yang sudah dimiliki lawan mana pun, persen.
    pub(crate) fn borrowed_wisdom(&self, player: u8, tech: u8) -> i32 {
        let percent = self.skills(player).find_map(|skill| match skill {
            Skill::Library { percent } => Some(percent),
            _ => None,
        });
        let known = |percent: &i32| {
            *percent > 0
                && (0..self.player_count())
                    .any(|other| other != player && self.players[usize::from(other)].knows(tech.into()))
        };
        percent.filter(known).unwrap_or(0)
    }

    /// Riset selesai: beberapa kali riset memberi satu unit otonom gratis.
    pub(crate) fn count_study(&mut self, player: u8, site: usize) {
        let every = self.skills(player).find_map(|skill| match skill {
            Skill::Workshop { every } => Some(every),
            _ => None,
        });
        let Some(every) = every else { return };
        let future = &mut self.players[usize::from(player)].future;
        future.studied += 1;
        if i32::from(future.studied) < every {
            return;
        }
        future.studied = 0;
        if let Some(kind) = self.tables.data.unit_in_line(UnitClass::Cav, self.tables.data.ai.age) {
            self.bestow(player, Some(site), kind);
        }
    }

    /// Sejauh mana harga pasar bisa diramal, detik.
    pub(crate) fn foresees_prices(&self, player: u8) -> Option<i32> {
        self.skills(player).find_map(|skill| if let Skill::Forecast { seconds } = skill { Some(seconds) } else { None })
    }

    /// Pusat data ini boleh ikut pindah bersama kotanya.
    pub(crate) fn has_convoy(&self, player: u8) -> bool {
        self.skills(player).any(|skill| matches!(skill, Skill::Convoy { .. }))
    }

    /// Pekerja pemain ini mencari kerja sendiri.
    pub(crate) fn assigns_work(&self, player: u8) -> bool {
        self.skills(player).any(|skill| skill == Skill::Assign)
    }

    // Intelijen prediktif.

    /// Musuh yang baru saja hilang dari pandangan pemain ini.
    #[must_use]
    pub fn traces(&self, player: u8) -> Vec<Trace> {
        let state = &self.players[usize::from(player)];
        let hidden = |trace: &&Trace| self.units.row(trace.unit).is_none_or(|row| !self.sees_unit(player, row));
        state.future.traces.iter().filter(hidden).copied().collect()
    }

    /// Seberapa baru jejak ini, dari 255.
    pub(crate) fn trace_strength(&self, player: u8, trace: &Trace) -> u8 {
        let seconds = self.skills(player).find_map(|skill| match skill {
            Skill::Foresight { seconds } => Some(seconds.cast_unsigned()),
            _ => None,
        });
        let full = (seconds.unwrap_or(1) * TICKS_PER_SECOND).max(1);
        (255 * full.saturating_sub(self.tick - trace.seen) / full).clamp(1, 255) as u8
    }

    /// Mencatat semua musuh yang terlihat, dan melupakan yang sudah terlalu lama hilang.
    fn watch_enemies(&mut self, player: u8) {
        let seconds = self.skills(player).find_map(|skill| match skill {
            Skill::Foresight { seconds } => Some(seconds),
            _ => None,
        });
        let mut traces = std::mem::take(&mut self.players[usize::from(player)].future.traces);
        let Some(seconds) = seconds else { return };
        let oldest = self.tick.saturating_sub(seconds.cast_unsigned() * TICKS_PER_SECOND);
        // Yang gugur di depan mata tidak perlu diingat. Yang gugur jauh dari pandangan tetap diingat, karena
        // pemain belum tahu.
        let witnessed = |trace: &Trace| trace.seen + TICKS_PER_SECOND >= self.tick;
        traces.retain(|trace| trace.seen > oldest && (self.units.row(trace.unit).is_some() || !witnessed(trace)));
        let mut seen = Vec::new();
        for row in 0..self.units.len() {
            if !self.units.is_out(row) || !self.is_foe(player, self.units.owner[row]) || !self.sees_unit(player, row) {
                continue;
            }
            let walks = self.units.task[row] != Task::Idle && self.units.goal[row] != crate::units::NO_GOAL
                || self.units.target[row] != NONE;
            seen.push(Trace {
                unit: self.units.id(row),
                kind: self.units.kind[row],
                owner: self.units.owner[row],
                at: (self.units.x[row], self.units.y[row]),
                face: if walks { (self.units.face_x[row], self.units.face_y[row]) } else { (0, 0) },
                seen: self.tick,
            });
        }
        traces.retain(|trace| !seen.iter().any(|now| now.unit == trace.unit));
        traces.extend(seen);
        sort_by_key(&mut traces, |trace| trace.unit);
        self.players[usize::from(player)].future.traces = traces;
    }
}
