//! Perjanjian antarpemain dan upeti (`EKO-13`), dan siapa yang bermusuhan dengan siapa.

use crate::hash::Hasher;
use crate::players::STOCK_UNIT;
use crate::units::{NONE, Task};
use crate::world::{Event, World};
use kala_data::{Pact, Resource, SEATS, Scenario, TICKS_PER_SECOND};
use serde::{Deserialize, Serialize};

/// Hubungan satu pemain dengan satu pemain lain. `pact`, `next`, dan `lapse` selalu sama di kedua arah.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Bond {
    /// Yang sedang berlaku.
    pub pact: Pact,
    /// Tawaran pemain ini yang belum dijawab, dan tick kedaluwarsanya.
    pub offer: Option<Pact>,
    pub until: u32,
    /// Perjanjian ini turun menjadi `next` di tick ini. 0 berarti tidak sedang diakhiri.
    pub lapse: u32,
    pub next: Pact,
}

impl World {
    /// Nomor pihak netral. Ia pemilik kota netral dan semua tempat di alam bebas.
    pub(crate) const fn neutral(&self) -> u8 {
        self.player_count()
    }

    fn seat(&self, a: u8, b: u8) -> usize {
        usize::from(a) * usize::from(self.player_count()) + usize::from(b)
    }

    pub(crate) fn bond(&self, a: u8, b: u8) -> Bond {
        self.bonds[self.seat(a, b)]
    }

    /// Mengubah hubungan di kedua arah sekaligus.
    fn bind(&mut self, a: u8, b: u8, change: impl Fn(&mut Bond)) {
        let seats = [self.seat(a, b), self.seat(b, a)];
        seats.into_iter().for_each(|seat| change(&mut self.bonds[seat]));
    }

    /// Perjanjian yang berlaku di antara dua pemain. Pihak netral selalu dianggap mitra dagang.
    #[must_use]
    pub fn pact(&self, a: u8, b: u8) -> Pact {
        if a == b {
            Pact::Alliance
        } else if a.max(b) >= self.player_count() {
            if self.is_foe(a, b) { Pact::War } else { Pact::Trade }
        } else {
            self.bond(a, b).pact
        }
    }

    /// Kedua pihak saling menyerang.
    #[must_use]
    pub fn is_foe(&self, a: u8, b: u8) -> bool {
        self.foes[usize::from(a)] & 1 << b != 0
    }

    /// Menyusun ulang daftar musuh dari perjanjian dan kemarahan kota netral.
    pub(crate) fn refresh_foes(&mut self) {
        let count = self.player_count();
        let neutral = self.neutral();
        let mut foes = vec![0_u16; self.players.len()];
        for a in 0..count {
            for b in (0..count).filter(|b| *b != a) {
                if self.bond(a, b).pact == Pact::War {
                    foes[usize::from(a)] |= 1 << b;
                }
            }
            if self.anger[usize::from(a)] > self.tick {
                foes[usize::from(a)] |= 1 << neutral;
                foes[usize::from(neutral)] |= 1 << a;
            }
        }
        // Pihak liar memusuhi semua pemain (`ZAI-7`, `ZAI-9`).
        if let Some(rogue) = foes.get_mut(usize::from(self.rogue())) {
            *rogue = (1 << count) - 1;
            foes[..usize::from(count)].iter_mut().for_each(|foes| *foes |= 1 << self.rogue());
        }
        self.foes = foes;
    }

    /// Menetapkan tim dari lobi (§8.2).
    ///
    /// Rekan satu tim bersekutu sejak awal. Susunan tanpa lawan, atau tanpa seorang rekan pun, dianggap laga
    /// bebas.
    pub fn form_teams(&mut self, teams: [u8; SEATS]) {
        let count = self.player_count();
        self.teams = std::array::from_fn(|seat| if seat < usize::from(count) { teams[seat] } else { 0 });
        let pairs = || (0..count).flat_map(|a| (a + 1..count).map(move |b| (a, b)));
        let mates = pairs().filter(|(a, b)| self.is_teammate(*a, *b)).count();
        if mates == 0 || mates == pairs().count() {
            self.teams = Scenario::FREE;
            return;
        }
        for (a, b) in pairs() {
            if self.is_teammate(a, b) {
                self.settle_pact(a, b, Pact::Alliance);
            }
        }
        if self.fog.is_on() {
            (0..count).for_each(|player| self.reveal(player.into()));
        }
    }

    /// Laga ini dimainkan dengan tim, jadi perjanjiannya tidak bisa berubah.
    pub(crate) fn has_teams(&self) -> bool {
        self.teams != Scenario::FREE
    }

    /// Dua pemain di tim yang sama. Pemain juga rekan bagi dirinya sendiri.
    pub(crate) fn is_teammate(&self, a: u8, b: u8) -> bool {
        a == b || (self.teams[usize::from(a)] > 0 && self.teams[usize::from(a)] == self.teams[usize::from(b)])
    }

    fn stands(&self, player: u8) -> bool {
        player < self.player_count() && !self.players[usize::from(player)].defeated
    }

    /// Perjanjian ini boleh dibuat: zaman kedua pihak cukup, dan aliansi masih menyisakan lawan bersama.
    #[must_use]
    pub fn may_agree(&self, a: u8, b: u8, pact: Pact) -> bool {
        let rules = &self.tables.data.rules.pacts;
        if a == b || self.has_teams() || !self.stands(a) || !self.stands(b) {
            return false;
        }
        let age = if pact == Pact::Alliance { rules.alliance_age } else { rules.age };
        let ready = [a, b].iter().all(|player| self.players[usize::from(*player)].age >= age);
        let outsider = |other: u8| {
            other != a && other != b && [a, b].iter().any(|player| self.pact(*player, other) != Pact::Alliance)
        };
        let rivals = (0..self.player_count()).filter(|other| self.stands(*other)).any(outsider);
        ready && (pact != Pact::Alliance || rivals)
    }

    pub(crate) fn order_pact(&mut self, player: u8, with: u8, wanted: Pact) {
        if player == with || self.is_sealed(player, with, wanted) || !self.stands(with) {
            return;
        }
        let rules = &self.tables.data.rules.pacts;
        let [wait, notice] = [rules.offer_seconds, self.notice_for(player, with, wanted)]
            .map(|seconds| seconds.cast_unsigned() * TICKS_PER_SECOND);
        let (mine, theirs) = (self.bond(player, with), self.bond(with, player));
        let seat = self.seat(player, with);
        if wanted > mine.pact {
            if !self.may_agree(player, with, wanted) {
                return;
            }
            if theirs.offer.is_some_and(|offer| offer >= wanted) {
                self.settle_pact(player, with, wanted);
                self.events.push(Event::Agreed { by: player, with, pact: wanted });
            } else {
                (self.bonds[seat].offer, self.bonds[seat].until) = (Some(wanted), self.tick + wait);
                self.events.push(Event::Offered { by: player, to: with, pact: wanted });
            }
        } else if wanted < mine.pact {
            if mine.lapse > 0 && mine.next <= wanted {
                return;
            }
            let lapse = self.tick + notice;
            self.bind(player, with, |bond| (bond.lapse, bond.next, bond.offer) = (lapse, wanted, None));
            self.events.push(Event::Ending { by: player, with, pact: wanted });
        } else {
            if theirs.offer.is_some() {
                self.events.push(Event::Declined { by: player, to: with });
            }
            self.bind(player, with, |bond| bond.offer = None);
        }
    }

    /// Menetapkan perjanjian tanpa memeriksa aturannya. Untuk test dan perjanjian yang sudah sah.
    pub fn settle_pact(&mut self, a: u8, b: u8, pact: Pact) {
        self.bind(a, b, |bond| *bond = Bond { pact, ..Bond::default() });
        self.refresh_foes();
        self.cease_fire();
        self.end_leases();
    }

    /// Unit yang sedang menyerang pihak yang bukan musuh lagi berhenti.
    fn cease_fire(&mut self) {
        for row in 0..self.units.len() {
            let target = self.units.target[row];
            if !self.units.alive[row] || target == NONE {
                continue;
            }
            if self.owner_of(target).is_some_and(|owner| !self.may_attack(self.units.owner[row], owner)) {
                self.units.target[row] = NONE;
                if self.units.task[row] == Task::Attack {
                    self.next_step(row);
                }
            }
        }
    }

    /// Pemain boleh memerintahkan serangan ke milik pihak ini. Kota netral boleh diserang kapan saja,
    /// dan serangan itulah yang membuatnya marah.
    pub(crate) fn may_attack(&self, player: u8, owner: u8) -> bool {
        self.is_foe(player, owner) || owner == self.neutral()
    }

    /// Tawaran yang kedaluwarsa dan perjanjian yang berakhir, sekali per detik.
    pub(crate) fn run_pacts(&mut self) {
        let count = self.player_count();
        for a in 0..count {
            for b in 0..count {
                let seat = self.seat(a, b);
                let bond = self.bonds[seat];
                if bond.offer.is_some() && bond.until <= self.tick {
                    self.bonds[seat].offer = None;
                }
                if a < b && bond.lapse > 0 && bond.lapse <= self.tick {
                    self.settle_pact(a, b, bond.next);
                    self.events.push(Event::Lapsed { a, b, pact: bond.next });
                }
            }
        }
        self.refresh_foes();
    }

    /// Upeti sampai setelah dipotong (`EKO-13`).
    pub(crate) fn order_tribute(&mut self, player: u8, to: u8, resource: Resource, amount: u16) {
        let stock = i64::from(amount) * STOCK_UNIT;
        let open = [player, to]
            .iter()
            .all(|side| self.stands(*side) && Self::is_open(resource, self.players[usize::from(*side)].age));
        let slot = resource as usize;
        let hostile = self.has_teams() && !self.is_teammate(player, to);
        if player == to || hostile || amount == 0 || !open || self.players[usize::from(player)].stock[slot] < stock {
            return;
        }
        let kept = 100 - i64::from(self.tables.data.rules.pacts.tribute_fee);
        self.players[usize::from(player)].stock[slot] -= stock;
        self.players[usize::from(to)].stock[slot] += stock * kept / 100;
        let amount = i32::from(amount) * kept as i32 / 100;
        self.events.push(Event::Tribute { from: player, to, resource, amount });
    }

    /// Menang sendiri, satu tim dengan pemenang, atau sekutunya yang masih bertahan.
    #[must_use]
    pub fn is_victor(&self, player: u8) -> bool {
        self.winner.is_some_and(|winner| {
            self.is_teammate(player, winner) || (self.stands(player) && self.pact(winner, player) == Pact::Alliance)
        })
    }

    pub(crate) fn hash_pacts(&self, hasher: &mut Hasher) {
        for bond in &self.bonds {
            let offer = bond.offer.map_or(0, |pact| pact as u32 + 1);
            hasher.word(bond.pact as u32 | offer << 8 | (bond.next as u32) << 16);
            hasher.word(bond.until);
            hasher.word(bond.lapse);
        }
        self.anger.iter().for_each(|until| hasher.word(*until));
        if self.has_teams() {
            self.teams.iter().for_each(|team| hasher.word((*team).into()));
        }
    }
}
