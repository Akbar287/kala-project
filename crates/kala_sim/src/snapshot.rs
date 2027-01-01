//! Snapshot untuk tampilan (langkah 11 §12.4). Hanya memuat yang terlihat oleh satu pemain.

use crate::fog::{UNSEEN, VISIBLE};
use crate::units::{NO_GOAL, NONE, Task};
use crate::world::{Event, World};
use kala_data::{
    BuildingKind, BuildingView, Clip, FOG_ROAD, MarkView, NEUTRAL, NOBODY, ROGUE, SnapshotHeader, SnapshotWriter,
    TICKS_PER_SECOND, TILE, UnitView, building_state, event, mark, unit_state,
};

/// Pecahan dalam 255 bagian. Angka yang tidak nol tidak pernah menjadi 0.
fn part(value: i32, full: i32) -> u8 {
    if value <= 0 { 0 } else { (i64::from(value.min(full)) * 255 / i64::from(full.max(1))).max(1) as u8 }
}

impl World {
    /// Menulis keadaan yang terlihat oleh `viewer`, atau semuanya kalau `None`. Kabutnya bergilir antar pemain.
    pub fn write_snapshot(&self, viewer: Option<u8>, out: &mut Vec<u8>) {
        let turn = self.tick as usize % usize::from(self.player_count());
        self.write_view(viewer, self.tick <= 1 || turn == usize::from(viewer.unwrap_or(0)), out);
    }

    /// Seperti `write_snapshot`, selalu dengan kabutnya. Untuk gambar pertama, dan setelah melompat di rekaman.
    pub fn write_full_snapshot(&self, viewer: Option<u8>, out: &mut Vec<u8>) {
        self.write_view(viewer, true, out);
    }

    fn write_view(&self, viewer: Option<u8>, with_fog: bool, out: &mut Vec<u8>) {
        let (hash_tick, hash) = self.last_hash;
        let ended = if self.is_over() { NOBODY } else { 0 };
        let winner = self.winner.map_or(ended, |player| u32::from(player) + 1);
        // Penonton dan pemain yang sudah kalah boleh melihat seluruh peta.
        let viewer = viewer.filter(|player| !self.players[usize::from(*player)].defeated && !self.is_over());
        let header = SnapshotHeader { tick: self.tick, hash_tick, hash, winner, ..SnapshotHeader::default() };
        let mut writer = SnapshotWriter::begin(out, header);
        for row in self.units.rows_out() {
            if viewer.is_none_or(|viewer| self.units.owner[row] == viewer || self.sees_unit(viewer, row)) {
                writer.unit(&self.unit_view(row));
            }
        }
        for row in self.buildings.rows() {
            if viewer.is_none_or(|viewer| self.buildings.seen[row] & (1 << viewer) != 0) {
                writer.building(&self.building_view(row));
            }
        }
        for event in &self.events {
            if let Some(words) = self.event_words(event, viewer) {
                writer.event(words);
            }
        }
        if let Some(viewer) = viewer {
            self.marks(viewer).iter().for_each(|mark| writer.mark(mark));
        }
        // Yang boleh melihat seluruh peta menerima kabut yang sudah terbuka, supaya kabut lamanya hilang.
        let cells = if with_fog && self.fog.is_on() { self.map.cells() as u32 } else { 0 };
        let national = self.is_national();
        // Pemilik wilayah menumpang di empat bit atas, hanya di petak yang sudah dikenal.
        let owners = self.owners().chain(std::iter::repeat(0));
        writer.finish((0..cells).zip(owners).map(|(cell, owner)| {
            let level = viewer.map_or(VISIBLE, |viewer| self.fog.level(viewer, cell));
            // Jalan lawan hanya dikabarkan selama petaknya terlihat. Tampilan yang mengingatnya.
            let paved = || viewer.map_or(self.map.road_at(cell) != 0, |viewer| self.shows_road(viewer, cell, level));
            let road = if national && level != UNSEEN && paved() { FOG_ROAD } else { 0 };
            if level == UNSEEN { 0 } else { level | road | owner << 4 }
        }));
    }

    /// Tanda di peta untuk pemain ini.
    fn marks(&self, viewer: u8) -> Vec<MarkView> {
        let traces = self.traces(viewer).into_iter().map(|trace| MarkView {
            x: trace.at.0,
            y: trace.at.1,
            what: mark::TRACE,
            kind: trace.kind,
            owner: self.shown(trace.owner),
            radius: 0,
            face: [trace.face.0, trace.face.1],
            part: self.trace_strength(viewer, &trace),
        });
        let seconds = self.tables.data.ai.weapon.warning;
        let warheads = self.warheads().iter().map(|warhead| {
            let left = warhead.lands.saturating_sub(self.tick);
            MarkView {
                x: warhead.at.0,
                y: warhead.at.1,
                what: mark::WARHEAD,
                kind: (left * 10 / TICKS_PER_SECOND).min(255) as u8,
                owner: warhead.by,
                radius: self.tables.data.ai.weapon.tiles as u8,
                face: [0, 0],
                part: part(left.cast_signed(), seconds * TICKS_PER_SECOND.cast_signed()),
            }
        });
        let projects = self.projects().iter().filter_map(|project| {
            let shape = self.buildings.shape_of(self.buildings.row(project.site)?);
            Some(MarkView {
                x: shape.x,
                y: shape.y,
                what: mark::PROJECT,
                kind: project.paused.into(),
                owner: project.by,
                radius: (shape.half / TILE + 1) as u8,
                face: [0, 0],
                part: part(project.work, self.project_seconds()),
            })
        });
        let seen = self.buildings.rows().filter(|row| self.buildings.seen[*row] & 1 << viewer != 0);
        let chains = seen.filter_map(|row| {
            let span = self.chain_of(row)?;
            let half = |from: i32, way: i32| from * TILE + TILE / 2 + way * (span.tiles - 1) * TILE / 2;
            Some(MarkView {
                x: half(span.first.0, span.way.0),
                y: half(span.first.1, span.way.1),
                what: mark::CHAIN,
                kind: span.tiles as u8,
                owner: self.shown(self.buildings.owner[row]),
                radius: 0,
                face: [span.way.0 as i8 * 127, span.way.1 as i8 * 127],
                part: u8::MAX,
            })
        });
        traces.chain(warheads).chain(projects).chain(chains).collect()
    }

    /// Nomor pemilik di tampilan. Pihak netral selalu bernomor sama, berapa pun pemainnya.
    pub(crate) const fn shown(&self, owner: u8) -> u8 {
        if owner == self.neutral() {
            NEUTRAL
        } else if owner == self.rogue() {
            ROGUE
        } else {
            owner
        }
    }

    fn unit_view(&self, row: usize) -> UnitView {
        let units = &self.units;
        let (kind, owner) = (units.kind[row], units.owner[row]);
        let fighter = &self.players[usize::from(owner)].fighters[usize::from(kind)];
        let swing = i32::from(self.pause_of(row));
        let fighting = units.target[row] != NONE && (units.cooldown[row] > 0 || self.in_reach(row));
        let walking = units.goal[row] != NO_GOAL || units.target[row] != NONE;
        let clip = if fighting {
            if fighter.range > crate::combat::MELEE_RANGE { Clip::Shoot } else { Clip::Melee }
        } else if walking && !self.is_ashore(row) {
            if fighter.speed > TILE * 15 / 100 { Clip::Run } else { Clip::Walk }
        } else if matches!(units.task[row], Task::Work | Task::Fish) {
            Clip::Work
        } else {
            Clip::Idle
        };
        UnitView {
            id: units.id(row).0,
            x: units.x[row],
            y: units.y[row],
            kind,
            owner: self.shown(owner),
            face: [units.face_x[row], units.face_y[row]],
            clip: clip as u8,
            hp: part(units.hp[row], self.unit_max_hp(row)),
            rank: units.rank[row],
            phase: part(swing - i32::from(units.cooldown[row]), swing),
            state: if self.is_down(row) { unit_state::DOWN } else { 0 },
        }
    }

    fn building_view(&self, row: usize) -> BuildingView {
        let buildings = &self.buildings;
        let def = self.def_of(row);
        // Barang langka memakai warna pemain yang sedang mengumpulkannya (`EKO-11`).
        let holder = self.units.row(kala_data::EntityId(buildings.holder[row]));
        let owner = holder.map_or(buildings.owner[row], |unit| self.units.owner[unit]);
        let capture_ticks = self.capture_ticks(row);
        BuildingView {
            id: buildings.id(row).0,
            x: buildings.x[row] as u8,
            y: buildings.y[row] as u8,
            kind: buildings.kind[row] as u8,
            owner: self.shown(owner),
            built: if buildings.done[row] { 255 } else { part(buildings.work[row], def.build_seconds * 1000).min(254) },
            hp: part(buildings.hp[row], self.building_max_hp(row)),
            capture: part(buildings.capture[row].into(), capture_ticks),
            age: if buildings.kind[row] == BuildingKind::RareGood {
                buildings.content[row]
            } else {
                self.style_age(row)
            },
            founder: buildings.founder[row],
            heirlooms: self.heirlooms_at(row),
            plain: buildings.plain[row],
            state: if buildings.dark[row] || self.is_halted(row) { building_state::OFF } else { 0 },
        }
    }

    /// Zaman gaya bangunan ini. Setelah naik zaman, bangunan berganti satu demi satu (`ZMN-3`).
    fn style_age(&self, row: usize) -> u8 {
        let player = &self.players[usize::from(self.buildings.owner[row])];
        let seconds = self.tables.data.rules.restyle_seconds.cast_unsigned();
        let turn = (row as u32 * 7) % seconds.max(1) + 1;
        let waiting = player.aged != 0 && self.tick < player.aged + turn * TICKS_PER_SECOND;
        if waiting && seconds > 0 { player.age - 1 } else { player.age }
    }

    fn event_words(&self, event: &Event, viewer: Option<u8>) -> Option<[u32; 5]> {
        let visible = |(x, y): (i32, i32)| viewer.is_none_or(|viewer| self.sees(viewer, x, y));
        let word = |value: i32| value.cast_unsigned();
        let two = |a: u8, b: u8| u32::from(a) | (u32::from(b) << 8);
        Some(match *event {
            Event::Shot { from, to, missile, high } if visible(from) || visible(to) => {
                let high = u32::from(high[0]) | (u32::from(high[1]) << 1);
                let kind = u32::from(event::SHOT) | ((missile as u32) << 8) | (high << 16);
                [kind, word(from.0), word(from.1), word(to.0), word(to.1)]
            }
            Event::Fell { at, kind, owner, face } if visible(at) => {
                let look =
                    u32::from_le_bytes([kind, self.shown(owner), face.0.cast_unsigned(), face.1.cast_unsigned()]);
                [event::FELL.into(), word(at.0), word(at.1), look, 0]
            }
            Event::Collapse { at, kind, owner, founder, age, plain } if visible(at) => [
                event::COLLAPSE.into(),
                word(at.0),
                word(at.1),
                two(kind as u8, self.shown(owner)) | (u32::from(founder) << 16),
                two(age, plain.into()),
            ],
            Event::Dropped { unit } if self.shape(unit.0).is_some_and(|shape| visible((shape.x, shape.y))) => {
                [event::DROPPED.into(), unit.0, 0, 0, 0]
            }
            Event::Struck { at, tiles, .. } if visible(at) => {
                [event::WAVE.into(), word(at.0), word(at.1), word(tiles), 0]
            }
            Event::Blast { at, tiles } if visible(at) => [event::BLAST.into(), word(at.0), word(at.1), word(tiles), 0],
            Event::Ground { cell } => [event::GROUND.into(), cell, self.map.terrain_at(cell) as u32 + 1, 0, 0],
            Event::Advanced { player, age } => [event::ADVANCED.into(), two(player, age), 0, 0, 0],
            Event::Captured { by, from } => [event::CAPTURED.into(), two(by, self.shown(from)), 0, 0, 0],
            Event::Defeated { player } => [event::DEFEATED.into(), player.into(), 0, 0, 0],
            Event::Researched { player, tech } if viewer.is_none_or(|viewer| viewer == player) => {
                [event::RESEARCHED.into(), two(player, tech), 0, 0, 0]
            }
            Event::Upgraded { player, unit } if viewer.is_none_or(|viewer| viewer == player) => {
                [event::UPGRADED.into(), two(player, unit), 0, 0, 0]
            }
            _ => return None,
        })
    }
}
