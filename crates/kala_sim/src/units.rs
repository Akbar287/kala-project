use crate::hash::{Hasher, Word};
use crate::rules::NO_FREIGHT;
use kala_data::{EntityId, Focus, Formation, Stance};
use serde::{Deserialize, Serialize};

/// Unit tanpa tujuan.
pub(crate) const NO_GOAL: u32 = u32::MAX;
/// Tanpa sasaran, tempat kerja, atau entitas lain.
pub(crate) const NONE: u32 = u32::MAX;

/// Apa yang sedang dikerjakan unit. Mengejar musuh bukan tugas sendiri: itu terjadi selama `target`
/// terisi, lalu unit kembali ke tugasnya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Task {
    #[default]
    Idle,
    /// Berjalan tanpa menghiraukan musuh.
    Move,
    /// Berjalan sambil menyerang musuh yang terlihat.
    AttackMove,
    /// Menyerang `site` sampai gugur.
    Attack,
    /// Bekerja, membangun, atau memperbaiki `site`.
    Work,
    /// Masuk ke `site`.
    Board,
    /// Menangkap ikan di petak `site`.
    Fish,
    /// Membawa muatan ke dekat petak `site`, lalu menurunkannya.
    Land,
    /// Bolak-balik di rute dagang. `site` ujung yang sedang dituju (`EKO-10`).
    Trade,
    /// Mengumpulkan barang langka di `site` (`EKO-11`).
    Collect,
    /// Membawa bangunan ke petak `site`, lalu memasangnya di sana.
    Settle,
    /// Menyusup ke `site` untuk melumpuhkannya.
    Sabotage,
}

impl Word for Task {
    fn word(self) -> u32 {
        self as u32
    }
}

/// Perintah yang menunggu giliran (`UI-3`, tombol Shift).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Step {
    pub task: Task,
    pub site: u32,
    pub goal: u32,
    pub slot: (i32, i32),
    pub near: i32,
}

/// Membuat tabel kolom (`TEK-6`): satu `Vec` per atribut, nomor baris sama dengan nomor slot.
/// Semua kolom ikut di-hash, jadi kolom baru tidak bisa terlupa. Kolom di `nation` hanya terpakai di laga
/// yang punya bangsa. Kolom di `rare` hanya di-hash selama isinya bukan nilai awal, jadi laga yang tidak
/// memakainya tetap punya hash yang sama.
macro_rules! columns {
    ($(#[$meta:meta])* $name:ident { $($(#[$doc:meta])* $field:ident: $type:ty = $default:expr,)* }
        nation { $($(#[$extra_doc:meta])* $extra:ident: $extra_type:ty = $extra_default:expr,)* }
        rare { $($(#[$rare_doc:meta])* $rare:ident: $rare_type:ty = $rare_default:expr,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
        pub(crate) struct $name {
            pub generation: Vec<u16>,
            pub alive: Vec<bool>,
            $($(#[$doc])* pub $field: Vec<$type>,)*
            $($(#[$extra_doc])* pub $extra: Vec<$extra_type>,)*
            $($(#[$rare_doc])* pub $rare: Vec<$rare_type>,)*
            free: Vec<u32>,
        }

        impl $name {
            pub fn len(&self) -> usize {
                self.alive.len()
            }

            /// Baris kosong dengan semua kolom berisi nilai awal.
            fn take_row(&mut self, limit: u32) -> Option<usize> {
                if let Some(slot) = self.free.pop() {
                    let row = slot as usize;
                    self.alive[row] = true;
                    $(self.$field[row] = $default;)*
                    $(self.$extra[row] = $extra_default;)*
                    $(self.$rare[row] = $rare_default;)*
                    return Some(row);
                }
                if self.len() as u32 >= limit {
                    return None;
                }
                self.generation.push(0);
                self.alive.push(true);
                $(self.$field.push($default);)*
                $(self.$extra.push($extra_default);)*
                $(self.$rare.push($rare_default);)*
                Some(self.len() - 1)
            }

            fn release(&mut self, row: usize) {
                self.alive[row] = false;
                self.generation[row] = (self.generation[row] + 1) & EntityId::GENERATION_MASK;
                self.free.push(row as u32);
            }

            pub fn rows(&self) -> impl Iterator<Item = usize> + '_ {
                (0..self.len()).filter(|row| self.alive[*row])
            }

            fn hash_columns(&self, hasher: &mut Hasher, national: bool) {
                for row in 0..self.len() {
                    hasher.word(u32::from(self.generation[row]) << 1 | u32::from(self.alive[row]));
                    if self.alive[row] {
                        $(hasher.word(self.$field[row].word());)*
                        if national {
                            $(hasher.word(self.$extra[row].word());)*
                        }
                        let rare = [$((self.$rare[row].word(), <$rare_type>::word($rare_default)),)*];
                        for (index, (value, _)) in (1_u32..).zip(rare).filter(|(_, (value, plain))| value != plain) {
                            hasher.word(index);
                            hasher.word(value);
                        }
                    }
                }
                // Urutan slot kosong menentukan ID berikutnya, jadi ikut di-hash.
                self.free.iter().for_each(|slot| hasher.word(*slot));
            }
        }
    };
}
pub(crate) use columns;

columns! {
    /// Tabel unit.
    Units {
        /// Nomor unit di data.
        kind: u8 = 0,
        owner: u8 = 0,
        x: i32 = 0,
        y: i32 = 0,
        /// Tick sampai di stasiun tujuan, atau 0 kalau tidak sedang naik kereta.
        ride: u32 = 0,
        face_x: i8 = 0,
        face_y: i8 = 127,
        hp: i32 = 1,
        /// Tick sampai boleh menyerang lagi.
        cooldown: u16 = 0,
        /// Musuh yang sedang diserang atau dikejar.
        target: u32 = NONE,
        task: Task = Task::Idle,
        /// Bangunan tempat bekerja, sasaran perintah serang, atau nomor petak untuk menangkap ikan dan
        /// menurunkan muatan. Nomor petak selalu lebih kecil dari ID bangunan mana pun.
        site: u32 = NONE,
        stance: Stance = Stance::Aggressive,
        formation: Formation = Formation::Line,
        /// Tempat yang dijaga saat bertahan.
        home_x: i32 = 0,
        home_y: i32 = 0,
        /// Nilai lawan yang dijatuhkan, dalam sumber daya, dan tingkat veterannya (`TMP-5`).
        score: i32 = 0,
        rank: u8 = 0,
        /// Detik yang sudah dilewati menunggu peningkatan lini (`ZMN-2`).
        refit: u8 = 0,
        /// Bangunan atau kendaraan yang memuat unit ini, atau `NONE`.
        inside: u32 = NONE,
        /// Detik tanpa suplai di wilayah musuh atau medan berat (`EKO-18`).
        exposed: u16 = 0,
        /// Bagian satuan ikan yang belum dikurangkan dari petaknya.
        carry: i32 = 0,
        /// Pangkal dan tujuan rute dagang, dan apakah barangnya sudah pernah sampai (`EKO-10`).
        hub: u32 = NONE,
        fair: u32 = NONE,
        traded: bool = false,
        /// Petak tujuan bersama satu kelompok, atau `NO_GOAL`.
        goal: u32 = NO_GOAL,
        /// Tempat berdiri unit ini sendiri di sekitar tujuan.
        slot_x: i32 = 0,
        slot_y: i32 = 0,
        /// Dalam jarak ini dari tujuan, unit langsung menuju tempat berdirinya.
        near: i32 = 0,
        /// Jarak terdekat ke tempat berdiri yang pernah dicapai, dan berapa tick tanpa kemajuan.
        best: i32 = 0,
        stall: u16 = 0,
    }
    nation {
        /// Kekuatan bangsa dan sifat unit yang syaratnya sedang terpenuhi, satu bit masing-masing.
        fits: u32 = 0,
        /// Tambahan bersyarat dan dari kawan di sekitar, persen. Pandang dalam petak.
        attack_up: i16 = 0,
        hp_up: i16 = 0,
        speed_up: i16 = 0,
        rate_up: i16 = 0,
        range_up: i16 = 0,
        sight_up: i16 = 0,
        /// Perubahan kerusakan yang diterima berkat kawan di sekitar, persen.
        ward: i16 = 0,
        /// Seruan komandan: tambahan kecepatan dalam persen, sampai tick ini.
        spur: i16 = 0,
        spurred: u32 = 0,
        /// Kemampuan tokoh siap lagi di tick ini.
        ready: u32 = 0,
        /// Pemulihan dari penyembuh di sekitar, per sepuluh ribu HP penuh tiap detik.
        tended: u16 = 0,
        /// Hanya terlihat dari jarak sekian petak, atau 0 kalau tidak bersembunyi, dan siapa yang sudah
        /// melihatnya, satu bit per pemain.
        veil: u8 = 0,
        spotted: u16 = 0,
        /// Tick terakhir menyerang atau diserang, dan tick turun dari kapal.
        fought: u32 = 0,
        landed: u32 = 0,
        /// Racun yang masih bekerja: sampai kapan, dan berapa per sepuluh ribu HP penuh tiap detik.
        poisoned: u32 = 0,
        poison: u16 = 0,
        /// Medan yang tidak memperlambatnya, satu bit per medan.
        sure: u16 = 0,
        /// Kebal atrisi.
        hardy: bool = false,
        /// Milisi (`TMP-11`).
        militia: bool = false,
        /// Bangunan yang diangkut (`MovableCity`), dengan spesialisasi dan umurnya.
        freight: u8 = NO_FREIGHT,
        freight_focus: Option<Focus> = None,
        freight_founded: u32 = 0,
    }
    rare {
        /// Tick terakhir berjalan, hanya dicatat untuk unit yang sifatnya butuh diam.
        moved: u32 = 0,
        /// Tick kelahiran kawanan drone, dan apakah ia mendarat karena komputasinya kurang (`ZAI-3`).
        born: u32 = 0,
        grounded: bool = false,
        /// Lumpuh karena serangan siber sampai tick ini (`ZAI-4`).
        stunned: u32 = 0,
        /// Lepas kendali sampai tick ini, dan pemilik aslinya (`ZAI-7`).
        astray: u32 = 0,
        lord: u8 = u8::MAX,
        /// Nomor jenis unit yang angkanya dipakai saat bertempur, ditambah satu (`MountainLevy`).
        levied: u8 = 0,
        /// Pemain yang sudah menerima tolnya di perjalanan ini, satu bit masing-masing (`SeaToll`).
        tolled: u16 = 0,
        /// Bagian regu yang sedang bertempur di luar wilayahnya (`SafeReturn`).
        sortie: bool = false,
    }
}

/// Perintah antre per unit. Dipisah dari kolom karena panjangnya berbeda-beda.
pub(crate) type Queues = Vec<Vec<Step>>;

impl Units {
    pub fn spawn(&mut self, kind: u8, owner: u8, x: i32, y: i32, hp: i32) -> Option<EntityId> {
        let row = self.take_row(EntityId::FIRST_BUILDING)?;
        (self.kind[row], self.owner[row], self.hp[row]) = (kind, owner, hp);
        (self.x[row], self.y[row]) = (x, y);
        (self.home_x[row], self.home_y[row]) = (x, y);
        Some(self.id(row))
    }

    /// Tidak ada tempat lagi untuk unit baru.
    pub fn is_full(&self) -> bool {
        self.free.is_empty() && self.len() as u32 >= EntityId::FIRST_BUILDING
    }

    pub fn despawn(&mut self, id: EntityId) -> bool {
        let Some(row) = self.row(id) else { return false };
        self.release(row);
        true
    }

    /// Baris untuk ID ini, atau `None` kalau unitnya sudah gugur atau tidak pernah ada.
    pub fn row(&self, id: EntityId) -> Option<usize> {
        let row = id.slot() as usize;
        (row < self.len() && self.alive[row] && self.generation[row] == id.generation()).then_some(row)
    }

    /// Unit ini ada di peta, bukan di dalam bangunan atau kendaraan.
    pub fn is_out(&self, row: usize) -> bool {
        self.alive[row] && self.inside[row] == NONE
    }

    pub fn rows_out(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.len()).filter(|row| self.is_out(*row))
    }

    pub fn id(&self, row: usize) -> EntityId {
        EntityId::new(row as u32, self.generation[row])
    }

    /// Berhenti berjalan tanpa mengubah tugas.
    pub fn halt(&mut self, row: usize) {
        self.goal[row] = NO_GOAL;
        (self.slot_x[row], self.slot_y[row]) = (0, 0);
        (self.near[row], self.best[row], self.stall[row]) = (0, 0, 0);
    }

    /// Selesai bertugas. Tempat sekarang menjadi tempat yang dijaga.
    pub fn idle(&mut self, row: usize) {
        self.halt(row);
        self.task[row] = Task::Idle;
        (self.site[row], self.target[row]) = (NONE, NONE);
        (self.home_x[row], self.home_y[row]) = (self.x[row], self.y[row]);
    }

    pub fn begin(&mut self, row: usize, step: Step) {
        self.halt(row);
        (self.task[row], self.site[row], self.target[row]) = (step.task, step.site, NONE);
        self.goal[row] = step.goal;
        (self.slot_x[row], self.slot_y[row]) = step.slot;
        (self.near[row], self.best[row]) = (step.near, i32::MAX);
        if step.task == Task::Attack {
            self.target[row] = step.site;
        }
    }

    pub fn hash_into(&self, hasher: &mut Hasher, national: bool) {
        self.hash_columns(hasher, national);
    }
}
