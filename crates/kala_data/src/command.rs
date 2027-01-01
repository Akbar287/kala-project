use crate::{BuildingKind, DataError, Resource, UnitClass};
use serde::{Deserialize, Serialize};

/// ID entitas bergenerasi (`TEK-6`): 20 bit nomor slot dan 12 bit generasi.
///
/// Slot dipakai ulang setelah entitas gugur. Generasi memastikan perintah lama tidak mengenai
/// penghuni slot yang baru.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(pub u32);

impl EntityId {
    pub const SLOT_BITS: u32 = 20;
    pub const MAX_SLOTS: u32 = 1 << Self::SLOT_BITS;
    pub const GENERATION_MASK: u16 = 0x0fff;
    /// Slot mulai dari sini milik bangunan, sebelumnya milik unit.
    pub const FIRST_BUILDING: u32 = 1 << 19;

    #[must_use]
    pub const fn new(slot: u32, generation: u16) -> Self {
        Self((slot & (Self::MAX_SLOTS - 1)) | (((generation & Self::GENERATION_MASK) as u32) << Self::SLOT_BITS))
    }

    #[must_use]
    pub const fn is_building(self) -> bool {
        self.slot() >= Self::FIRST_BUILDING
    }

    #[must_use]
    pub const fn slot(self) -> u32 {
        self.0 & (Self::MAX_SLOTS - 1)
    }

    #[must_use]
    pub const fn generation(self) -> u16 {
        (self.0 >> Self::SLOT_BITS) as u16
    }
}

/// Sikap unit terhadap musuh (`TMP-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stance {
    /// Mengejar musuh yang terlihat.
    #[default]
    Aggressive,
    /// Melawan di sekitar tempatnya, lalu kembali.
    Defensive,
    /// Tidak menyerang sebelum diperintah.
    HoldFire,
}

/// Susunan kelompok di tempat tujuan (`TMP-4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Formation {
    /// Melebar menghadap arah jalan, berjarak satu petak.
    #[default]
    Line,
    /// Rapat, berjarak tiga perempat petak.
    Box,
    /// Jarak antarunit dua petak, supaya percikan mengenai lebih sedikit unit.
    Spread,
    /// Gerobak melingkar dan tidak bergerak (`WagonFort`).
    WagonFort,
}

/// Spesialisasi kota (`EKO-7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Focus {
    Farming,
    Industry,
    Trade,
    Science,
    Military,
}

impl Focus {
    pub const ALL: [Self; 5] = [Self::Farming, Self::Industry, Self::Trade, Self::Science, Self::Military];

    /// Kunci teks dan ikon.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Farming => "focus-farming",
            Self::Industry => "focus-industry",
            Self::Trade => "focus-trade",
            Self::Science => "focus-science",
            Self::Military => "focus-military",
        }
    }
}

/// Kebijakan nasional (`EKO-8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Policy {
    Agrarian,
    Trade,
    Science,
    Military,
    Industry,
}

impl Policy {
    pub const ALL: [Self; 5] = [Self::Agrarian, Self::Trade, Self::Science, Self::Military, Self::Industry];

    /// Kunci teks dan ikon.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Agrarian => "policy-agrarian",
            Self::Trade => "policy-trade",
            Self::Science => "policy-science",
            Self::Military => "policy-military",
            Self::Industry => "policy-industry",
        }
    }
}

/// Perjanjian antara dua pemain (`EKO-13`), dari yang paling longgar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum Pact {
    #[default]
    War,
    Peace,
    /// Damai, dan karavannya boleh berkunjung.
    Trade,
    /// Dagang, berbagi pandangan, dan menang bersama.
    Alliance,
}

impl Pact {
    pub const ALL: [Self; 4] = [Self::War, Self::Peace, Self::Trade, Self::Alliance];

    /// Kunci teks dan ikon.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::War => "pact-war",
            Self::Peace => "pact-peace",
            Self::Trade => "pact-trade",
            Self::Alliance => "pact-alliance",
        }
    }
}

/// Perintah pemain. Satu-satunya cara mengubah jalannya simulasi dari luar.
///
/// Posisi `x` dan `y` dalam satuan simulasi, 1 petak = [`crate::TILE`]. `queued` berarti perintah
/// dikerjakan setelah yang sebelumnya selesai.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Berjalan ke satu titik. Dengan `attack`, musuh yang terlihat di jalan ikut diserang.
    Move {
        units: Vec<EntityId>,
        x: i32,
        y: i32,
        attack: bool,
        queued: bool,
    },
    Attack {
        units: Vec<EntityId>,
        target: EntityId,
        queued: bool,
    },
    /// Bekerja di bangunan sendiri, atau membangun dan memperbaikinya kalau perlu.
    Work {
        units: Vec<EntityId>,
        building: EntityId,
        queued: bool,
    },
    Stop {
        units: Vec<EntityId>,
    },
    Stance {
        units: Vec<EntityId>,
        stance: Stance,
    },
    Formation {
        units: Vec<EntityId>,
        formation: Formation,
    },
    /// Mendirikan bangunan. `x` dan `y` adalah petak sudut kiri atas.
    Build {
        units: Vec<EntityId>,
        kind: BuildingKind,
        x: u16,
        y: u16,
        queued: bool,
    },
    /// Melatih unit menurut nomornya di data.
    Train {
        building: EntityId,
        unit: u8,
    },
    Research {
        building: EntityId,
        tech: u8,
    },
    AdvanceAge {
        building: EntityId,
    },
    /// Peningkatan lini satu kelas ke zaman sekarang (`ZMN-2`).
    Upgrade {
        building: EntityId,
        class: UnitClass,
    },
    /// Membatalkan antrean ke-`index` dan mengembalikan biayanya.
    Cancel {
        building: EntityId,
        index: u8,
    },
    Rally {
        building: EntityId,
        x: i32,
        y: i32,
    },
    /// Menukar `amount` satuan di Pasar (`EKO-9`).
    Trade {
        sell: Resource,
        buy: Resource,
        amount: u16,
    },
    Resign,
    /// Memilih spesialisasi satu kota (`EKO-7`).
    Specialize {
        city: EntityId,
        focus: Focus,
    },
    /// Memilih kebijakan nasional (`EKO-8`).
    Policy {
        policy: Policy,
    },
    /// Masuk ke bangunan atau kendaraan sendiri (`TMP-7`).
    Board {
        units: Vec<EntityId>,
        into: EntityId,
        queued: bool,
    },
    /// Menurunkan semua muatan. Titik di luar peta berarti di tempat.
    Unload {
        from: Vec<EntityId>,
        x: i32,
        y: i32,
    },
    /// Rute dagang karavan dan kapal dagang ke bangunan ini (`EKO-10`), atau pedagang ke barang langka
    /// ini (`EKO-11`).
    Route {
        units: Vec<EntityId>,
        to: EntityId,
        queued: bool,
    },
    /// Hubungan yang diinginkan dengan pemain lain (`EKO-13`). Yang lebih erat dari sekarang menjadi
    /// tawaran, yang lebih longgar mengakhiri perjanjian, dan yang sama menolak tawarannya.
    Pact {
        with: u8,
        pact: Pact,
    },
    /// Memberi upeti (`EKO-13`).
    Tribute {
        to: u8,
        resource: Resource,
        amount: u16,
    },
    /// Menyewa satu tentara bayaran di kubu ini (`EKO-21`).
    Hire {
        camp: EntityId,
        class: UnitClass,
    },
    /// Memakai kemampuan tokoh (`BGS-8`). Titiknya hanya dibaca kemampuan yang memilih tempat.
    Cast {
        unit: EntityId,
        x: i32,
        y: i32,
    },
    /// Membongkar bangunan yang bisa berpindah, atau membatalkannya (`MovableCity`, §7.7).
    Pack {
        building: EntityId,
    },
    /// Memasang lagi bangunan yang diangkut gerobak ini. Petak sudut kiri atasnya.
    Unpack {
        unit: EntityId,
        x: u16,
        y: u16,
    },
    /// Melumpuhkan satu bangunan lawan untuk sementara (`BGS-6`).
    Sabotage {
        units: Vec<EntityId>,
        target: EntityId,
        queued: bool,
    },
    /// Menyalakan atau mematikan satu program AI menurut nomornya (`ZAI-2`).
    Program {
        program: u8,
        on: bool,
    },
    /// Memilih tingkat otonomi menurut nomornya (`ZAI-5`).
    Autonomy {
        level: u8,
    },
    /// Serangan siber ke satu tempat (`ZAI-4`).
    CyberStrike {
        x: i32,
        y: i32,
    },
    /// Meluncurkan senjata strategis ke satu tempat (`TMP-8`).
    Launch {
        x: i32,
        y: i32,
    },
    /// Memulai proyek Superinteligensi Selaras di pusat data ini (`ZAI-8`).
    Project {
        building: EntityId,
    },
    /// Memilih satu kali untuk aturan khusus bangsanya (§7.7), dari kota ini.
    Choose {
        site: EntityId,
        choice: u8,
    },
}

impl Command {
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DataError> {
        postcard::from_bytes(bytes).map_err(DataError::Binary)
    }

    /// Bentuk teks untuk tombol panel. HUD mengirimkannya kembali apa adanya.
    #[must_use]
    pub fn to_hex(&self) -> String {
        self.encode().iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.as_bytes();
        let pair = |pair: &[u8; 2]| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok();
        let (pairs, rest) = digits.as_chunks::<2>();
        let bytes: Vec<u8> = pairs.iter().map(pair).collect::<Option<_>>()?;
        if rest.is_empty() { Self::decode(&bytes).ok() } else { None }
    }
}

/// Perintah yang sudah dijadwalkan. Kunci urutnya tick, pemain, lalu nomor urut (`TEK-5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCommand {
    pub tick: u32,
    pub player: u8,
    pub seq: u32,
    pub command: Command,
}

impl PlayerCommand {
    #[must_use]
    pub const fn order_key(&self) -> (u32, u8, u32) {
        (self.tick, self.player, self.seq)
    }
}
