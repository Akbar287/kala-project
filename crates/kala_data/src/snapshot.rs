use thiserror::Error;

const MAGIC: [u8; 4] = *b"KALA";
const VERSION: u32 = 6;
const HEADER_WORDS: usize = 12;
const UNIT_WORDS: usize = 5;
const BUILDING_WORDS: usize = 4;
const EVENT_WORDS: usize = 5;
const MARK_WORDS: usize = 4;

/// Nomor pemilik untuk pihak netral, misalnya kota netral (`EKO-12`). Muat di empat bit wilayah.
pub const NEUTRAL: u8 = 14;
/// Nomor pemilik untuk pihak liar (`ZAI-7`, `ZAI-9`).
pub const ROGUE: u8 = 13;
/// Isi `winner` kalau pertandingan selesai tanpa pemenang (`ZAI-9`).
pub const NOBODY: u32 = 255;

/// Bit byte kabut yang berisi tingkatnya, dan bit yang menandai jalan di petak itu (`AutoRoads`).
pub const FOG_LEVEL: u8 = 3;
pub const FOG_ROAD: u8 = 4;

/// Kepala snapshot. Semua lebar tetap, tanpa `usize` (`TEK-3`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SnapshotHeader {
    pub tick: u32,
    /// Tick saat `hash` terakhir dihitung.
    pub hash_tick: u32,
    pub hash: u64,
    pub units: u32,
    pub buildings: u32,
    pub events: u32,
    /// Byte kabut perang, satu per petak, atau 0 kalau kabutnya tidak berubah di tick ini. Bit
    /// bawah berisi [`FOG_LEVEL`] dan [`FOG_ROAD`], empat bit atas pemilik wilayah ditambah satu.
    pub fog: u32,
    /// Pemenang ditambah satu, atau 0.
    /// Nomor pemenang ditambah satu, 0 selama masih berjalan, atau [`NOBODY`].
    pub winner: u32,
    pub marks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SnapshotError {
    #[error("snapshot terpotong: {got} byte, butuh {need}")]
    Truncated { got: usize, need: usize },
    #[error("bukan snapshot Kala")]
    BadMagic,
    #[error("versi snapshot {0} tidak dikenal")]
    BadVersion(u32),
}

/// Gerakan yang sedang dilakukan unit. Urutannya sama dengan klip animasi di data seni.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clip {
    Idle,
    Walk,
    Run,
    Melee,
    Shoot,
    Work,
    Hurt,
    Fall,
}

impl Clip {
    pub const COUNT: usize = 8;
}

/// Jenis kejadian di snapshot. Kata-kata sesudahnya bergantung pada jenisnya.
pub mod event {
    /// x, y awal; x, y akhir. Bit 8–15 jenis proyektilnya, bit 16 dan 17 penembak dan sasaran di udara.
    pub const SHOT: u8 = 1;
    /// Unit gugur: x, y, rupa.
    pub const FELL: u8 = 2;
    /// Bangunan runtuh: x, y; jenis, pemilik, dan pendirinya; lalu zaman pemiliknya.
    pub const COLLAPSE: u8 = 3;
    /// Deposit habis atau medannya berubah: nomor petak, lalu medannya sekarang ditambah satu.
    pub const GROUND: u8 = 4;
    /// Naik zaman: pemain dan zaman barunya.
    pub const ADVANCED: u8 = 5;
    /// Kota direbut: perebut dan pemilik lama.
    pub const CAPTURED: u8 = 6;
    pub const DEFEATED: u8 = 7;
    /// Riset selesai: pemain dan nomor riset.
    pub const RESEARCHED: u8 = 8;
    /// Lini naik: pemain dan nomor unit barunya.
    pub const UPGRADED: u8 = 9;
    /// Penerjun sampai di tanah: ID unitnya.
    pub const DROPPED: u8 = 10;
    /// Gelombang yang melebar di tanah: x, y, jari-jarinya dalam petak.
    pub const WAVE: u8 = 11;
    /// Senjata strategis jatuh: x, y, jari-jarinya dalam petak.
    pub const BLAST: u8 = 12;
}

/// Jenis tanda di peta, lihat [`MarkView`].
pub mod mark {
    /// Musuh yang baru saja hilang dari pandangan: `kind` jenis unitnya, `face` arah jalannya.
    pub const TRACE: u8 = 1;
    /// Senjata strategis akan jatuh di sini (`TMP-8`). Semua pemain melihatnya. `kind` sisa waktunya dalam
    /// persepuluh detik, paling banyak 255, `part` sisa waktunya terhadap seluruh peringatannya, dan
    /// `radius` jari-jarinya dalam petak.
    pub const WARHEAD: u8 = 2;
    /// Proyek Superinteligensi Selaras berjalan di sini (`ZAI-8`). Semua pemain melihatnya. `part` bagian yang
    /// sudah selesai, `kind` 1 kalau hitungannya berhenti, dan `radius` jari-jari bangunannya dalam petak.
    pub const PROJECT: u8 = 3;
    /// Rantai yang menutup sungai (`RiverChain`), di tengah bentangannya: `kind` panjangnya dalam petak, dan
    /// `face` arah bentangannya. Terlihat bersama bentengnya.
    pub const CHAIN: u8 = 4;
}

/// Keadaan unit yang terlihat, satu bit masing-masing.
pub mod unit_state {
    /// Tidak bisa berbuat apa-apa: mendarat atau lumpuh.
    pub const DOWN: u8 = 1;
}

/// Keadaan bangunan yang terlihat, satu bit masing-masing.
pub mod building_state {
    /// Berhenti bekerja: disabotase, atau pusat data tanpa Energi.
    pub const OFF: u8 = 1;
}

/// Tanda di peta yang bukan unit atau bangunan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkView {
    pub x: i32,
    pub y: i32,
    /// Salah satu isi [`mark`].
    pub what: u8,
    pub kind: u8,
    pub owner: u8,
    /// Petak.
    pub radius: u8,
    pub face: [i8; 2],
    /// Sisa waktunya, atau kemajuannya, dari 255.
    pub part: u8,
}

/// Satu unit di snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnitView {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub kind: u8,
    pub owner: u8,
    /// Arah hadap, panjangnya 127.
    pub face: [i8; 2],
    pub clip: u8,
    /// Sisa HP, 255 berarti penuh.
    pub hp: u8,
    pub rank: u8,
    /// Kemajuan ayunan serangan, 0 sampai 255.
    pub phase: u8,
    /// Gabungan bit [`unit_state`], paling banyak empat.
    pub state: u8,
}

/// Satu bangunan di snapshot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuildingView {
    pub id: u32,
    /// Petak sudut kiri atas.
    pub x: u8,
    pub y: u8,
    pub kind: u8,
    pub owner: u8,
    /// Kemajuan pembangunan, 255 berarti jadi.
    pub built: u8,
    pub hp: u8,
    /// Kemajuan perebutan, 255 berarti direbut.
    pub capture: u8,
    /// Zaman gaya bangunannya, atau nomor barangnya untuk barang langka (`EKO-11`).
    pub age: u8,
    /// Pemain yang mendirikannya. Bangunan yang direbut tetap memakai gaya pendirinya (`BGS-17`).
    pub founder: u8,
    /// Objek khas pemiliknya yang berdiri di sini, satu bit per objek (`BGS-9`).
    pub heirlooms: u8,
    /// Memakai bentuk umum, walaupun bangsa pendirinya punya bentuk khas.
    pub plain: bool,
    /// Gabungan bit [`building_state`].
    pub state: u8,
}

/// Menulis snapshot ke buffer yang dipakai ulang. Semua kata 4 byte little-endian.
pub struct SnapshotWriter<'a> {
    out: &'a mut Vec<u8>,
    header: SnapshotHeader,
}

impl<'a> SnapshotWriter<'a> {
    pub fn begin(out: &'a mut Vec<u8>, header: SnapshotHeader) -> Self {
        out.clear();
        out.resize(HEADER_WORDS * 4, 0);
        Self { out, header: SnapshotHeader { units: 0, buildings: 0, events: 0, fog: 0, marks: 0, ..header } }
    }

    fn words(&mut self, words: impl IntoIterator<Item = [u8; 4]>) {
        words.into_iter().for_each(|word| self.out.extend_from_slice(&word));
    }

    /// Semua unit, sebelum bangunan.
    pub fn unit(&mut self, unit: &UnitView) {
        let [face_x, face_y] = unit.face.map(i8::cast_unsigned);
        self.words([
            unit.id.to_le_bytes(),
            unit.x.to_le_bytes(),
            unit.y.to_le_bytes(),
            [unit.kind, unit.owner, face_x, face_y],
            [unit.clip, unit.hp, unit.rank | unit.state << 4, unit.phase],
        ]);
        self.header.units += 1;
    }

    /// Semua bangunan, sesudah unit dan sebelum kejadian.
    pub fn building(&mut self, building: &BuildingView) {
        self.words([
            building.id.to_le_bytes(),
            [building.x, building.y, building.kind, building.owner],
            [building.built, building.hp, building.capture, building.age],
            [building.founder, building.heirlooms, building.plain.into(), building.state],
        ]);
        self.header.buildings += 1;
    }

    /// Semua tanda, sesudah kejadian.
    pub fn mark(&mut self, mark: &MarkView) {
        let [face_x, face_y] = mark.face.map(i8::cast_unsigned);
        self.words([
            mark.x.to_le_bytes(),
            mark.y.to_le_bytes(),
            [mark.what, mark.kind, mark.owner, mark.radius],
            [face_x, face_y, mark.part, 0],
        ]);
        self.header.marks += 1;
    }

    /// Semua kejadian, sesudah bangunan.
    pub fn event(&mut self, words: [u32; EVENT_WORDS]) {
        self.words(words.map(u32::to_le_bytes));
        self.header.events += 1;
    }

    pub fn finish(mut self, fog: impl Iterator<Item = u8>) {
        let before = self.out.len();
        self.out.extend(fog);
        self.header.fog = (self.out.len() - before) as u32;
        let header = self.header;
        let hash = [header.hash as u32, (header.hash >> 32) as u32];
        let words = [
            u32::from_le_bytes(MAGIC),
            VERSION,
            header.tick,
            header.hash_tick,
            hash[0],
            hash[1],
            header.units,
            header.buildings,
            header.events,
            header.fog,
            header.winner,
            header.marks,
        ];
        for (index, word) in words.into_iter().enumerate() {
            self.out[index * 4..][..4].copy_from_slice(&word.to_le_bytes());
        }
    }
}

/// Snapshot yang sudah dibaca. Buffernya dipakai ulang, jadi tidak ada alokasi per snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub header: SnapshotHeader,
    pub units: Vec<UnitView>,
    pub buildings: Vec<BuildingView>,
    /// Kata pertama berisi jenisnya, lihat [`event`].
    pub events: Vec<[u32; EVENT_WORDS]>,
    pub marks: Vec<MarkView>,
    /// Kabut terakhir yang diterima. Tidak dikosongkan kalau snapshot tidak membawanya.
    pub fog: Vec<u8>,
}

impl Snapshot {
    pub fn read(&mut self, bytes: &[u8]) -> Result<(), SnapshotError> {
        let truncated = |need| SnapshotError::Truncated { got: bytes.len(), need };
        let (words, _) = bytes.as_chunks::<4>();
        let head: &[[u8; 4]; HEADER_WORDS] = words.first_chunk().ok_or(truncated(HEADER_WORDS * 4))?;
        if head[0] != MAGIC {
            return Err(SnapshotError::BadMagic);
        }
        let word = |index: usize| u32::from_le_bytes(head[index]);
        if word(1) != VERSION {
            return Err(SnapshotError::BadVersion(word(1)));
        }
        let (units, buildings, events, fog) = (word(6) as usize, word(7) as usize, word(8) as usize, word(9) as usize);
        let marks = word(11) as usize;
        let body = |count: usize, size: usize| count.saturating_mul(size * 4);
        let need = (HEADER_WORDS * 4)
            .saturating_add(body(units, UNIT_WORDS))
            .saturating_add(body(buildings, BUILDING_WORDS))
            .saturating_add(body(events, EVENT_WORDS))
            .saturating_add(body(marks, MARK_WORDS))
            .saturating_add(fog);
        if bytes.len() < need {
            return Err(truncated(need));
        }
        self.header = SnapshotHeader {
            tick: word(2),
            hash_tick: word(3),
            hash: u64::from(word(4)) | (u64::from(word(5)) << 32),
            units: word(6),
            buildings: word(7),
            events: word(8),
            fog: word(9),
            winner: word(10),
            marks: word(11),
        };
        let (unit_words, rest) = words[HEADER_WORDS..].split_at(units * UNIT_WORDS);
        let (building_words, rest) = rest.split_at(buildings * BUILDING_WORDS);
        self.units.clear();
        self.units.extend(unit_words.as_chunks::<UNIT_WORDS>().0.iter().map(|[id, x, y, look, state]| UnitView {
            id: u32::from_le_bytes(*id),
            x: i32::from_le_bytes(*x),
            y: i32::from_le_bytes(*y),
            kind: look[0],
            owner: look[1],
            face: [look[2].cast_signed(), look[3].cast_signed()],
            clip: state[0],
            hp: state[1],
            rank: state[2] & 15,
            state: state[2] >> 4,
            phase: state[3],
        }));
        self.buildings.clear();
        self.buildings.extend(building_words.as_chunks::<BUILDING_WORDS>().0.iter().map(
            |[id, place, state, roots]| BuildingView {
                id: u32::from_le_bytes(*id),
                x: place[0],
                y: place[1],
                kind: place[2],
                owner: place[3],
                built: state[0],
                hp: state[1],
                capture: state[2],
                age: state[3],
                founder: roots[0],
                heirlooms: roots[1],
                plain: roots[2] != 0,
                state: roots[3],
            },
        ));
        let (event_words, rest) = rest.split_at(events * EVENT_WORDS);
        self.events.clear();
        self.events.extend(event_words.as_chunks::<EVENT_WORDS>().0.iter().map(|words| words.map(u32::from_le_bytes)));
        self.marks.clear();
        self.marks.extend(rest[..marks * MARK_WORDS].as_chunks::<MARK_WORDS>().0.iter().map(|[x, y, look, state]| {
            MarkView {
                x: i32::from_le_bytes(*x),
                y: i32::from_le_bytes(*y),
                what: look[0],
                kind: look[1],
                owner: look[2],
                radius: look[3],
                face: [state[0].cast_signed(), state[1].cast_signed()],
                part: state[2],
            }
        }));
        if fog > 0 {
            self.fog.clear();
            self.fog.extend_from_slice(&bytes[need - fog..need]);
        }
        Ok(())
    }
}
