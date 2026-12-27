//! Pesan biner antara worker dan server selama laga (`NET-6`). Isinya `postcard`.

use kala_data::{Command, Deed, MatchSetup};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Dinaikkan setiap kali bentuk pesan berubah. Versi permainannya sendiri dicek lewat `build` (`NET-3`).
pub const PROTOCOL: u16 = 1;
/// Perintah yang lebih besar dari ini pasti bukan dari permainan. Memilih seribu unit pun masih muat.
pub const MAX_ORDER: usize = 8 * 1024;
/// Jatah byte perintah satu pemain: sekian di awal, ditambah sekian tiap tick. Seratus perintah semenit untuk
/// seratus unit sekaligus masih muat, selama apa pun laganya.
pub const MAX_ORDERS: (usize, usize) = (512 * 1024, 64);
/// Salinan keadaan dikirim sepotong-sepotong, supaya klik pemiliknya tidak tertahan di belakangnya.
pub const COPY_PART: usize = 32 * 1024;
/// Salinan terbesar yang diteruskan server.
pub const MAX_COPY: usize = 12 * 1024 * 1024;

/// Kunci satu kursi. Yang memegangnya bisa kembali ke laga.
pub type Token = u128;

/// Isi giliran. Server meneruskan perintah tanpa membacanya (`NET-2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cue {
    /// [`Command`] dalam `postcard`.
    Order(Vec<u8>),
    Away,
    Back,
}

impl Cue {
    /// Perbuatan untuk meja laga. Perintah yang rusak diabaikan, sama di semua perangkat (`TEK-5`).
    #[must_use]
    pub fn deed(&self) -> Option<Deed> {
        match self {
            Self::Order(bytes) => Command::decode(bytes).ok().map(Deed::Order),
            Self::Away => Some(Deed::Away),
            Self::Back => Some(Deed::Back),
        }
    }
}

/// Isi satu tick: siapa, dan apa. Sudah berurutan.
pub type Cues = Vec<(u8, Cue)>;

/// Kabar singkat antarpemain (`UI-8`). Tidak pernah masuk ke simulasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signal {
    /// Tempat yang ditunjuk, dalam satuan simulasi.
    pub at: Option<[i32; 2]>,
    /// Nomor pesan siap pakai. Nol berarti hanya menunjuk.
    pub say: u8,
}

/// Dari pemain ke server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Up {
    /// Pesan pertama. `have` adalah tick terakhir yang sudah dijalankan, kalau halamannya masih terbuka.
    Hello {
        protocol: u16,
        build: u64,
        token: Token,
        have: Option<u32>,
    },
    Order(Vec<u8>),
    /// Keadaan awal, salinan, atau keadaan sebelum putus sudah siap di tick ini.
    Loaded {
        tick: u32,
        hash: u64,
    },
    /// Sudah menjalankan sampai tick ini. `hash` diisi tiap 10 tick (`NET-4`).
    Progress {
        tick: u32,
        hash: Option<u64>,
    },
    /// Sepotong salinan keadaan untuk pemain `to` (`NET-5`).
    Copy {
        to: u8,
        part: u16,
        last: bool,
        tick: u32,
        hash: u64,
        bytes: Vec<u8>,
    },
    Pause,
    Resume,
    /// Tidak mau menunggu pemain yang putus lebih lama lagi.
    Skip,
    Signal {
        team: bool,
        signal: Signal,
    },
    /// Kotanya sudah jatuh. Laga tidak perlu menunggunya lagi.
    Out,
    /// Laganya sudah selesai di perangkat ini.
    Over,
    /// Keluar dengan sengaja. Bot langsung menjaga kotanya.
    Leave,
    Pong {
        stamp: u64,
    },
}

/// Dari server ke pemain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Down {
    Welcome {
        player: u8,
        setup: MatchSetup,
        names: Vec<String>,
    },
    /// Semua giliran dari `from` sampai `upto`. Tick yang tidak disebut di `cues` kosong. `from` nol berarti
    /// mulai dari awal laga.
    Turns {
        from: u32,
        upto: u32,
        cues: Vec<(u32, u8, Cue)>,
    },
    /// Giliran berikutnya.
    Turn {
        tick: u32,
        cues: Cues,
    },
    /// Pemain ini diminta menyalin keadaannya untuk `to`.
    WantCopy {
        to: u8,
    },
    Copy {
        part: u16,
        last: bool,
        tick: u32,
        bytes: Vec<u8>,
    },
    Status(Status),
    /// Keadaan para pemain berbeda sejak tick ini (`NET-4`). Yang `wrong` akan menerima salinan baru.
    Split {
        tick: u32,
        wrong: bool,
    },
    Signal {
        from: u8,
        team: bool,
        signal: Signal,
    },
    Refused(Refusal),
    Ping {
        stamp: u64,
    },
}

/// Mengapa laga sedang berhenti, dan siapa yang tidak ada.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// Pemain yang ditunggu, dan sisa detiknya.
    pub waiting: Vec<(u8, u16)>,
    /// Yang memilih lanjut tanpa mereka, dan berapa yang dibutuhkan.
    pub skips: [u8; 2],
    /// Yang komputernya tertinggal.
    pub slow: Option<u8>,
    pub paused: Option<u8>,
    /// Keadaannya sedang disamakan lagi.
    pub mending: bool,
    /// Yang kotanya dijaga bot.
    pub away: Vec<u8>,
    /// Sisa jeda pemain ini.
    pub pauses: u8,
    /// Perintah dijadwalkan sekian tick ke depan (`NET-1`).
    pub delay: u8,
}

impl Status {
    /// Jam laga sedang berhenti.
    #[must_use]
    pub const fn is_stopped(&self) -> bool {
        !self.waiting.is_empty() || self.slow.is_some() || self.paused.is_some() || self.mending
    }
}

/// Mengapa server menolak. Teks untuk pemain memakai kunci `refused-` ditambah namanya.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Error)]
#[cfg_attr(feature = "tooling", derive(ts_rs::TS), ts(rename_all = "kebab-case"))]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    #[error("ruang ini tidak ada")]
    NoRoom,
    #[error("ruang ini penuh")]
    Full,
    #[error("laga di ruang ini sudah berjalan")]
    Playing,
    #[error("versi permainannya berbeda")]
    OtherVersion,
    #[error("server sedang penuh")]
    Busy,
    #[error("kursi ini dibuka di tempat lain")]
    Elsewhere,
    #[error("dikeluarkan pembuat ruang")]
    Kicked,
    #[error("keadaannya terlalu sering berbeda")]
    Unstable,
    #[error("pesan tidak dikenal")]
    Strange,
}

impl Refusal {
    /// Namanya di JSON dan di kunci teks.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::NoRoom => "no-room",
            Self::Full => "full",
            Self::Playing => "playing",
            Self::OtherVersion => "other-version",
            Self::Busy => "busy",
            Self::Elsewhere => "elsewhere",
            Self::Kicked => "kicked",
            Self::Unstable => "unstable",
            Self::Strange => "strange",
        }
    }
}

macro_rules! coded {
    ($($type:ty),*) => {
        $(impl $type {
            #[must_use]
            pub fn encode(&self) -> Vec<u8> {
                postcard::to_stdvec(self).expect("menulis ke Vec tidak bisa gagal")
            }

            /// Tidak ada kalau pesannya rusak.
            #[must_use]
            pub fn decode(bytes: &[u8]) -> Option<Self> {
                postcard::from_bytes(bytes).ok()
            }
        })*
    };
}

coded!(Up, Down);
