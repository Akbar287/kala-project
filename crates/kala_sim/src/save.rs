//! Menulis dan membaca seluruh keadaan pertandingan (`TEK-17`).
//!
//! Yang tidak disimpan hanya yang bisa dibuat ulang persis sama: tabel dari data, flow field dari
//! peta, dan buffer kerja.

use crate::{FlowCache, Map, World};
use kala_data::{GameData, SaveError, SaveInfo, Travel};
use serde::{Deserialize, Serialize};

/// Satu daftar kolom untuk menulis dan membaca. Bagian `rebuilt` disebut satu per satu, jadi kolom
/// baru di `World` yang belum diputuskan nasibnya gagal dikompilasi.
macro_rules! state {
    (saved { $($field:ident: $type:ty,)* } rebuilt { $($skipped:ident,)* }) => {
        #[derive(Serialize)]
        struct Written<'a> {
            $($field: &'a $type,)*
        }

        #[derive(Deserialize)]
        struct Read {
            $($field: $type,)*
        }

        impl World {
            #[must_use]
            pub fn save(&self) -> Vec<u8> {
                let Self { $($field,)* $($skipped: _,)* } = self;
                postcard::to_stdvec(&Written { $($field,)* }).expect("menulis ke Vec tidak bisa gagal")
            }

            pub fn load(data: &GameData, bytes: &[u8]) -> Result<Self, SaveError> {
                let state: Read = postcard::from_bytes(bytes).map_err(|_| SaveError::Damaged)?;
                let mut world = Self::with_nations(data, 0, Map::open(16), 1, &state.lineup);
                $(world.$field = state.$field;)*
                world.flow = Self::flows(&world.map);
                world.grid.rebuild(&world.units, world.map.size());
                Ok(world)
            }
        }
    };
}

state! {
    saved {
        tick: u32,
        rng: crate::Pcg32,
        lineup: kala_data::Lineup,
        map: Map,
        players: Vec<crate::players::Player>,
        bonds: Vec<crate::diplomacy::Bond>,
        teams: [u8; kala_data::SEATS],
        foes: Vec<u16>,
        anger: Vec<u32>,
        sway: Vec<crate::neutral::Sway>,
        units: crate::units::Units,
        unit_queues: crate::units::Queues,
        buildings: crate::buildings::Buildings,
        building_queues: Vec<Vec<crate::buildings::Job>>,
        fog: crate::fog::Fog,
        territory: crate::territory::Territory,
        contest: bool,
        map_kind: u8,
        last_age: u8,
        winner: Option<u8>,
        ending: Option<crate::Ending>,
        pending: Vec<kala_data::PlayerCommand>,
        last_hash: (u32, u64),
        crew: Vec<u8>,
        guests: Vec<u8>,
        rails: Vec<u16>,
        glimpses: Vec<crate::heroes::Zone>,
        truces: Vec<crate::heroes::Zone>,
        crisis: crate::crisis::Crisis,
        races: crate::race::Races,
        lesson: Option<crate::lesson::LessonRun>,
    }
    rebuilt {
        tables,
        flow,
        events,
        supplied,
        carriers,
        grid,
        next,
        arrived,
        dying,
        scratch,
        cells,
    }
}

impl World {
    /// Ringkasan untuk menu, dari sudut pandang satu pemain.
    #[must_use]
    pub fn save_info(&self, player: u8) -> SaveInfo {
        let age = self.players[usize::from(player)].age;
        let nations = self.nations().to_vec();
        SaveInfo {
            tick: self.tick,
            age,
            map_kind: self.map_kind,
            players: self.player_count(),
            nations,
            levels: Vec::new(),
            lesson: self.lesson_id().map(str::to_owned),
        }
    }

    /// Peta jalan tiap lajur. Pesawat terbang lurus, jadi lajurnya tidak butuh.
    pub(crate) fn flows(map: &Map) -> Vec<FlowCache> {
        let mut flows = Vec::new();
        Self::add_flows(map, &mut flows);
        flows
    }

    /// Peta jalan untuk lajur yang belum punya.
    pub(crate) fn add_flows(map: &Map, flows: &mut Vec<FlowCache>) {
        for (index, lane) in map.lanes().iter().enumerate().skip(flows.len()) {
            let mut flow = FlowCache::default();
            if index != Travel::Air as usize {
                flow.sync(lane);
            }
            flows.push(flow);
        }
    }
}
