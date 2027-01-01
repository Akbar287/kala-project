//! Pesan antara main thread dan worker. Bentuk TypeScript-nya dibuat dari sini lewat `ts-rs`.
//!
//! Isi biner (snapshot, peta) dikirim sebagai `ArrayBuffer` yang dipindahkan. Di sisi Rust tipenya
//! hanya penanda, karena pembungkusnya dibuat di TypeScript. Panel dikirim sebagai JSON.

use serde::Serialize;
#[cfg(feature = "tooling")]
use ts_rs::TS;

/// Penanda untuk `ArrayBuffer` JavaScript.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "tooling", derive(TS), ts(type = "ArrayBuffer"))]
pub struct Buffer;

/// Pertandingan yang dijalankan worker.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
pub enum Setup {
    /// Lawan bot. `size` dan `kind` adalah nomor di `maps.ron`, dan `ages` zaman awal dan akhirnya
    /// (`ZMN-5`). `levels` tingkat bot tiap pemain di `bots.ron`, kosong untuk kursi yang dimainkan orang.
    /// `nations` kode bangsa tiap pemain, dan yang kosong berarti bangsa umum.
    /// `crisis` menyalakan Jam Krisis (`ZAI-9`).
    Match {
        seed: u32,
        size: u8,
        kind: u8,
        players: u8,
        levels: Vec<String>,
        ages: [u8; 2],
        nations: Vec<String>,
        crisis: bool,
    },
    /// Bot memainkan semua pihak, termasuk pemain ini.
    Watch {
        seed: u32,
        size: u8,
        kind: u8,
        players: u8,
        levels: Vec<String>,
        ages: [u8; 2],
        nations: Vec<String>,
        crisis: bool,
    },
    /// Kerumunan untuk mengukur laju gambar.
    Crowd { seed: u32, map_size: u16, units: u32 },
    /// Pertempuran besar untuk mengukur laju gambar. `combined` menambah kapal dan pesawat.
    Battle { seed: u32, map_size: u16, units: u32, players: u8, combined: bool },
    /// Pelajaran bernomor ini di `lessons.ron` (§8.2).
    Lesson { index: u8 },
}

/// Arti klik di peta. Nomornya dikirim ke Rust.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS), ts(rename_all = "camelCase"))]
#[serde(rename_all = "camelCase")]
pub enum PointMode {
    /// Perintah cerdas: artinya mengikuti apa yang ditunjuk (`UI-3`).
    Smart,
    /// Maju sambil menyerang.
    Attack,
    /// Mendirikan bangunan bernomor `kind`.
    Build,
    /// Titik kumpul bangunan.
    Rally,
    /// Tempat mendarat pasukan payung (`TMP-10`).
    Drop,
    /// Tempat kemampuan tokoh berlaku (`BGS-8`).
    Cast,
    /// Bangunan lawan yang dilumpuhkan (`BGS-6`).
    Sabotage,
    /// Tempat serangan siber (`ZAI-4`). Tidak memakai unit yang dipilih.
    Strike,
    /// Sasaran senjata strategis (`TMP-8`).
    Launch,
}

impl PointMode {
    /// Urutan nomornya di pesan ke worker.
    pub const ALL: [Self; 9] = [
        Self::Smart,
        Self::Attack,
        Self::Build,
        Self::Rally,
        Self::Drop,
        Self::Cast,
        Self::Sabotage,
        Self::Strike,
        Self::Launch,
    ];
}

/// Mengapa sebuah bangunan tidak boleh berdiri di satu tempat (`EKO-16`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteRefusal {
    Unavailable,
    Unexplored,
    Ground,
    Occupied,
    Outside,
    Foreign,
    CityLimit,
    /// Sudah sebanyak yang dibolehkan.
    Limit,
    CityClose,
    Deposit,
    Beside,
    Shore,
    Unanchored,
    Adrift,
    /// Tidak menempel daratan.
    Detached,
    /// Terlalu jauh dari daratan tempat pekerjanya berdiri.
    Remote,
    /// Sudah menjadi wilayah seseorang.
    Claimed,
    /// Tidak bersambung ke air.
    Landlocked,
}

impl SiteRefusal {
    /// Kunci teksnya di `assets/i18n/`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Unavailable => "site-unavailable",
            Self::Unexplored => "site-unexplored",
            Self::Ground => "site-ground",
            Self::Occupied => "site-occupied",
            Self::Outside => "site-outside",
            Self::Foreign => "site-foreign",
            Self::CityLimit => "reason-city-limit",
            Self::Limit => "reason-limit",
            Self::CityClose => "site-city-close",
            Self::Deposit => "site-deposit",
            Self::Beside => "site-beside",
            Self::Shore => "site-shore",
            Self::Unanchored => "site-unanchored",
            Self::Adrift => "site-adrift",
            Self::Detached => "site-detached",
            Self::Remote => "site-remote",
            Self::Claimed => "site-claimed",
            Self::Landlocked => "site-landlocked",
        }
    }
}

/// Ke mana simpanan ditulis (`TEK-17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "tooling", derive(TS), ts(rename_all = "camelCase"))]
pub enum SaveTo {
    /// Penyimpanan browser, menimpa simpanan otomatis yang paling lama.
    Auto,
    /// Penyimpanan browser, satu simpanan yang hanya diganti atas permintaan pemain.
    Kept,
    /// Dikirim ke main thread untuk diunduh.
    File,
    /// Rekaman untuk ditonton ulang (`TEK-18`), menimpa rekaman yang paling lama.
    Record,
}

/// Pesan dari main thread ke worker.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
pub enum ToWorker {
    /// `speed` lebih dari 1 mempercepat jam untuk pengujian. Aturan permainannya tidak berubah.
    /// `skip` adalah jumlah tick yang dijalankan sebelum gambar pertama.
    /// `packs` adalah paket semua bangsa yang ikut bermain (`TEK-19`).
    Start {
        data: Buffer,
        packs: Vec<Buffer>,
        setup: Setup,
        speed: u8,
        skip: u32,
    },
    /// Melanjutkan simpanan (`TEK-17`).
    Resume {
        data: Buffer,
        packs: Vec<Buffer>,
        file: Buffer,
        speed: u8,
    },
    Save {
        to: SaveTo,
    },
    /// Yang sedang dipilih pemain: ID sebagai `Uint32Array`.
    Select {
        ids: Buffer,
    },
    /// Klik di peta untuk yang sedang dipilih. `target` adalah entitas di bawah kursor, atau 0.
    Point {
        mode: PointMode,
        kind: u8,
        x: i32,
        y: i32,
        /// Entitas di bawah kursor. Nomor 0 pun sah, jadi kosong bukan 0.
        target: Option<u32>,
        queued: bool,
    },
    /// Tombol panel ditekan. Isinya disalin apa adanya dari `Button::command`.
    Press {
        command: String,
    },
    /// Bolehkah bangunan ini berdiri dengan sudut kiri atas di petak ini.
    Ghost {
        kind: u8,
        x: i32,
        y: i32,
    },
    Pause {
        paused: bool,
    },
    Resign,
    /// Mengembalikan buffer snapshot yang sudah dibaca supaya bisa dipakai lagi.
    Recycle {
        buffer: Buffer,
    },
    /// Bergabung ke laga bersama (§12.7). `build` dan `token` dalam heksadesimal.
    Join {
        url: String,
        build: String,
        token: String,
    },
    /// Data untuk laga bersama, setelah `welcome` menyebutkan bangsa yang ikut.
    Packs {
        data: Buffer,
        packs: Vec<Buffer>,
    },
    /// Tidak mau menunggu pemain yang putus lebih lama lagi (`NET-5`).
    Skip,
    /// Meninggalkan laga bersama. Bot langsung menjaga kotanya.
    Leave,
    /// Ping di peta atau pesan siap pakai (`UI-8`), untuk tim atau semua.
    Signal {
        team: bool,
        at: Option<[i32; 2]>,
        say: u8,
    },
    /// Menonton ulang satu rekaman (`TEK-18`).
    Replay {
        data: Buffer,
        packs: Vec<Buffer>,
        file: Buffer,
    },
    Seek {
        tick: u32,
    },
    /// Sekian kali kecepatan biasa.
    Speed {
        speed: u8,
    },
    /// Melihat dari kursi pemain ini, atau seluruh peta tanpa kabut.
    Watch {
        player: Option<u8>,
    },
    /// Menjalankan replay emas di browser ini. Hanya dipakai mode ukur.
    VerifyReplays {
        data: Buffer,
        replays: Vec<Buffer>,
    },
}

/// Pesan dari worker ke main thread.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
pub enum FromWorker {
    /// Medan dan deposit, satu byte per petak. Deposit 0 berarti tidak ada.
    Map {
        size: u16,
        terrain: Buffer,
        deposits: Buffer,
        player: u8,
        focus: [i32; 2],
        /// Kode bangsa tiap pemain.
        nations: Vec<String>,
    },
    Snapshot {
        buffer: Buffer,
        tick_ms: f64,
        /// Medan dan sumber daya di peta, kalau ada tick yang tidak digambar sebelum ini.
        land: Option<[Buffer; 2]>,
        /// Dari tempat lain di rekaman, atau dari kursi lain (`TEK-18`).
        jumped: bool,
    },
    Panel {
        panel: Box<Panel>,
    },
    Alerts {
        alerts: Vec<Alert>,
    },
    Ghost {
        kind: u8,
        x: i32,
        y: i32,
        /// Kunci teks alasannya kalau tidak boleh.
        refusal: Option<String>,
    },
    Replays {
        results: Vec<ReplayResult>,
    },
    /// `file` hanya terisi untuk `SaveTo::File`. `done` salah kalau browser menolak menyimpan.
    Saved {
        to: SaveTo,
        done: bool,
        file: Option<Buffer>,
    },
    /// Kabar dari laga bersama (§12.7).
    Online {
        event: OnlineEvent,
    },
    /// Kemajuan rekaman yang ditonton (`TEK-18`).
    Playback {
        tick: u32,
        ticks: u32,
        /// Sedang melompat ke tempat lain.
        seeking: bool,
        /// Rekamannya habis, tetapi keadaan akhirnya tidak sama dengan yang dicatat.
        astray: bool,
    },
    /// Keadaan laga bersama berubah. `ready` salah selama keadaannya masih disiapkan, dan `behind` adalah
    /// giliran yang masih dikejar pemain yang baru kembali.
    Status {
        state: OnlineState,
        connected: bool,
        ready: bool,
        behind: u32,
    },
    Failed {
        message: String,
    },
}

/// Mengapa laga bersama sedang berhenti, dan siapa yang tidak ada.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct OnlineState {
    /// Pemain yang ditunggu, dan sisa detiknya sebelum bot menjaga kotanya (`NET-5`).
    pub waiting: Vec<[u16; 2]>,
    /// Yang memilih lanjut tanpa mereka, dan berapa yang dibutuhkan.
    pub skips: [u8; 2],
    /// Yang komputernya tertinggal.
    pub slow: Option<u8>,
    pub paused: Option<u8>,
    /// Keadaan yang berbeda sedang disamakan (`NET-4`).
    pub mending: bool,
    /// Yang kotanya dijaga bot.
    pub away: Vec<u8>,
    /// Sisa jeda pemain ini.
    pub pauses: u8,
    /// Perintah berlaku sekian tick kemudian (`NET-1`).
    pub delay: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS), ts(tag = "type", rename_all = "camelCase"))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum OnlineEvent {
    /// Diterima di laga. Paket bangsanya perlu dimuat sebelum mulai.
    Welcome { info: crate::RecordInfo },
    /// Keadaan para pemain berbeda sejak tick ini. `wrong` kalau perangkat ini yang berbeda (`NET-4`).
    Split { tick: u32, wrong: bool },
    /// Ping atau pesan siap pakai dari pemain lain (`UI-8`).
    Signal { from: u8, team: bool, at: Option<[i32; 2]>, say: u8 },
    /// Server menolak. Teksnya `refused-` ditambah isi `why`.
    Gone { why: String },
}

/// Kabar singkat untuk pemain, misalnya riset selesai atau kota diserang.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Alert {
    /// Kunci teksnya, misalnya `alert-researched`.
    pub key: &'static str,
    /// Kunci teks benda yang dimaksud, misalnya `tech-plough`.
    pub item: Option<String>,
    pub player: Option<u8>,
    /// Jumlah barangnya, misalnya isi reruntuhan atau upeti.
    pub amount: Option<i32>,
    /// Tempat kejadiannya dalam satuan posisi.
    pub at: Option<[i32; 2]>,
}

/// Hasil satu replay emas.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct ReplayResult {
    pub name: String,
    pub matches: bool,
    pub final_hash: String,
}

/// Jumlah satu sumber daya. `id` menjadi kunci teks dan ikon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Amount {
    pub id: &'static str,
    pub value: i32,
    /// Untuk harga: yang dimiliki pemain belum cukup.
    pub short: bool,
}

/// Satu sumber daya di bilah atas (`UI-1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct ResourceLine {
    pub id: &'static str,
    pub stock: i32,
    /// Per menit, setelah batas niaga.
    pub income: i32,
    pub cap: i32,
    /// Sebagian hasil terbuang karena batas niaga.
    pub capped: bool,
}

/// Satu tombol di kisi perintah 4×3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Button {
    /// Halaman kisi dan tempatnya, 0 sampai 11.
    pub page: u8,
    pub slot: u8,
    /// Kunci teks dan ikon, misalnya `unit-axeman`.
    pub key: String,
    /// Kunci teks kata kerjanya, misalnya `action-train`.
    pub verb: &'static str,
    pub cost: Vec<Amount>,
    pub seconds: i32,
    pub enabled: bool,
    /// Kunci teks alasan kalau tidak bisa ditekan.
    pub reason: Option<&'static str>,
    /// Sedang aktif, misalnya sikap yang dipilih.
    pub active: bool,
    /// Perintah siap kirim, dalam heksadesimal.
    pub command: Option<String>,
    /// Klik berikutnya di peta memakai mode ini.
    pub mode: Option<PointMode>,
    /// Nomor dan sisi bangunan untuk `PointMode::Build`.
    pub build: Option<[u8; 2]>,
    /// Membuka halaman lain.
    pub open: Option<u8>,
    /// Yang akan didapat dari penukaran ini kalau ditunggu sebentar (`ZAI-2`).
    pub later: Option<i32>,
    /// Jari-jari yang terkena di sekitar titik yang dipilih, petak.
    pub radius: Option<i32>,
    /// Perkiraan hasil proyek kalau dimulai sekarang (`ZAI-8`).
    pub forecast: Option<Forecast>,
}

/// Hasil proyek Superinteligensi Selaras kalau tidak ada yang berubah sampai selesai (`ZAI-8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Forecast {
    /// Kepercayaan publik di akhir proyek.
    pub trust: i32,
    /// Detik sampai proyeknya gagal, kalau akan gagal.
    pub fails_after: Option<i32>,
}

/// Satu pekerjaan di antrean bangunan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct QueueItem {
    pub key: String,
    pub percent: i32,
    /// Selesai tetapi menunggu tempat, misalnya karena populasi penuh.
    pub waiting: bool,
    /// Kosong untuk antrean lawan yang sedang disadap.
    pub cancel: Option<String>,
}

/// Jenis dan jumlah unit di pilihan campuran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Group {
    pub key: String,
    pub count: i32,
}

/// Keterangan tentang yang dipilih.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Selection {
    pub groups: Vec<Group>,
    pub owner: u8,
    pub hp: i32,
    pub max_hp: i32,
    pub attack: i32,
    pub armor: i32,
    /// Sepersepuluh petak.
    pub range: i32,
    pub rank: u8,
    /// Unit sendiri yang sedang melemah karena jauh dari suplai (`EKO-18`).
    pub weary: i32,
    /// Tempat di dalamnya yang terpakai dan batasnya, untuk garnisun dan angkutan.
    pub load: Option<[i32; 2]>,
    /// Kemajuan pembangunan dalam persen.
    pub built: i32,
    /// Pekerja di tempat ini dan batasnya.
    pub staff: Option<[i32; 2]>,
    /// Hasil bangunan ini, atau rute dagang yang dipilih, per menit.
    pub output: Option<Amount>,
    /// Pengaruh sendiri di kota netral ini, tambahannya per menit, dan yang dibutuhkan supaya kota itu
    /// bergabung (`EKO-12`).
    pub influence: Option<[i32; 3]>,
    /// Tentara yang masih bisa disewa di kubu ini (`EKO-21`).
    pub hirable: Option<i32>,
    /// Pemain yang mengumpulkan barang langka ini (`EKO-11`).
    pub holder: Option<u8>,
    /// Pusat data ini mati karena Energinya kurang (`ZAI-1`).
    pub dark: bool,
    /// Unit terpilih yang mendarat karena komputasinya kurang (`ZAI-3`).
    pub down: i32,
    /// Unit terpilih yang lumpuh karena serangan siber (`ZAI-4`).
    pub stunned: i32,
    /// Sisa detik bangunan ini lumpuh (`BGS-6`).
    pub halted: Option<i32>,
    /// Sisa detik isi bangunan lawan ini terbaca (`BGS-6`).
    pub exposed: Option<i32>,
    pub queue: Vec<QueueItem>,
    /// Objek khas yang ada di kota ini (`BGS-9`).
    pub heirlooms: Vec<String>,
    /// Keadaan aturan khusus bangsanya (§7.7).
    pub notes: Vec<Note>,
}

/// Satu keterangan: kunci teksnya, dan angka yang ditulis di dalamnya.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Note {
    pub key: String,
    pub value: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct PlayerLine {
    pub age: u8,
    pub score: i32,
    /// Persen daratan yang dikuasai dan poin Kejayaan (`PETA-6`, `PETA-7`).
    pub land: i32,
    pub glory: i32,
    pub defeated: bool,
    /// Kunci teks perjanjian yang berlaku dengan pemain ini, misalnya `pact-peace`. Kosong untuk diri
    /// sendiri (`EKO-13`).
    pub pact: Option<&'static str>,
    /// Perjanjian yang ia tawarkan dan yang menunggu jawabannya.
    pub offers: Option<&'static str>,
    pub offered: Option<&'static str>,
    /// Sisa detik sebelum perjanjian ini berakhir.
    pub ending: Option<i32>,
    /// Yang bisa dilakukan terhadapnya: perjanjian dan upeti.
    pub deals: Vec<Button>,
}

/// Satu hitung mundur di atas layar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Countdown {
    /// Kunci teksnya, misalnya `count-weapon`.
    pub key: &'static str,
    /// Pemain yang bersangkutan.
    pub player: Option<u8>,
    pub seconds: i32,
    /// Sedang berhenti menghitung.
    pub paused: bool,
    /// Tempat yang bisa dilihat dengan sekali klik, dalam satuan simulasi.
    pub at: Option<[i32; 2]>,
}

/// Panel Zaman AI (§6): komputasi, program, dan semua yang dipilih pemain di sana.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Console {
    /// Komputasi yang terpakai dan yang tersedia (`ZAI-1`).
    pub compute: [i32; 2],
    /// Energi yang dipakai semua pusat data per menit.
    pub energy: i32,
    /// Pusat data yang mati karena Energinya kurang.
    pub dark: i32,
    /// Kawanan drone dan batasnya (`ZAI-3`).
    pub swarms: [i32; 2],
    /// Program AI. Kosong sebelum terbuka.
    pub programs: Vec<Button>,
    /// Kepercayaan publik dan perubahannya per menit (`ZAI-5`).
    pub trust: Option<[i32; 2]>,
    /// Kepercayaan yang memicu Insiden, dan kunci teks Insiden berikutnya (`ZAI-7`).
    pub incident_at: i32,
    pub next_incident: Option<&'static str>,
    /// Pilihan otonomi. Kosong sebelum terbuka.
    pub controls: Vec<Button>,
    /// Perkiraan hasil proyek Superinteligensi Selaras, sebelum dan selama berjalan (`ZAI-8`).
    pub forecast: Option<Forecast>,
}

/// Langkah pelajaran dan penunjuknya (§8.2). Urutannya: pilih yang di `pick`, tekan tombol `press`, lalu
/// klik di `place`. Yang kosong dilewati. HUD menunjukkan satu saja, yang belum dikerjakan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct LessonPanel {
    /// Nama pelajarannya, misalnya `economy`.
    pub id: String,
    /// Langkah ke berapa dari berapa, mulai dari 1.
    pub step: u8,
    pub steps: u8,
    /// Kunci teks langkahnya, misalnya `lesson-economy-hunt`.
    pub key: String,
    /// Yang sudah tercapai dan yang dibutuhkan.
    pub progress: [i32; 2],
    /// Kunci teks untuk keadaan khusus: apa yang ditunggu, atau apa yang perlu dikerjakan dulu.
    pub note: Option<&'static str>,
    /// Yang perlu dipilih di peta: x, y, dan jari-jarinya dalam satuan simulasi.
    pub pick: Option<[i32; 3]>,
    /// Semua tentara perlu dipilih.
    pub army: bool,
    /// Kunci tombol yang perlu ditekan.
    pub press: Option<String>,
    /// Tempat yang perlu diklik: x, y, dan jari-jarinya dalam satuan simulasi.
    pub place: Option<[i32; 3]>,
    /// Yang sedang ditunggu, kalau tidak ada yang perlu dikerjakan.
    pub look: Option<[i32; 3]>,
    /// Semua langkah selesai.
    pub finished: bool,
    /// Kota terakhir pemain jatuh.
    pub lost: bool,
}

/// Semua angka di HUD. HUD hanya menampilkannya, tidak menghitung aturan permainan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "tooling", derive(TS))]
pub struct Panel {
    pub tick: u32,
    pub player: u8,
    pub resources: Vec<ResourceLine>,
    pub population: i32,
    pub population_cap: i32,
    pub workers: i32,
    pub idle_workers: Vec<u32>,
    /// Kunci teks zaman, misalnya `age-stone`.
    pub age: String,
    pub age_number: u8,
    /// Kemajuan riset zaman dalam persen, atau tidak ada.
    pub advancing: Option<i32>,
    pub players: Vec<PlayerLine>,
    pub selection: Option<Selection>,
    pub buttons: Vec<Button>,
    /// Pemenang kalau pertandingan sudah selesai.
    pub winner: Option<u8>,
    /// Kunci teks cara pertandingan berakhir (§8.3), atau tidak ada selama masih berjalan. Ada tanpa
    /// pemenang kalau Jam Krisis penuh (`ZAI-9`).
    pub ending: Option<&'static str>,
    /// Pemain ini menang, sendiri atau bersama sekutunya.
    pub won: bool,
    /// Sisa detik sebelum skor menentukan pemenang, diisi selama sepuluh menit terakhir.
    pub time_left: Option<i32>,
    /// Persen daratan dan poin Kejayaan yang dibutuhkan untuk menang (`PETA-6`, `PETA-7`).
    pub goals: [i32; 2],
    /// Hitung mundur yang diketahui semua pemain, misalnya senjata yang akan jatuh.
    pub countdowns: Vec<Countdown>,
    /// Jam Krisis, angka datangnya AI Liar, dan batasnya. Ada kalau dimainkan dan sudah ada yang bisa
    /// menaikkannya (`ZAI-9`).
    pub crisis: Option<[i32; 3]>,
    /// Isi panel Zaman AI, sejak zaman pusat data.
    pub console: Option<Console>,
    /// Langkah pelajaran yang sedang dikerjakan, kalau ini pelajaran (§8.2).
    pub lesson: Option<LessonPanel>,
}

/// Isi file TypeScript yang memuat semua pesan.
#[cfg(feature = "tooling")]
#[must_use]
pub fn typescript() -> String {
    let cfg = ts_rs::Config::new();
    let mut out =
        String::from("// Dibuat otomatis dari crates/kala_data/src/messages.rs oleh `cargo xtask`. Jangan diubah.\n");
    for decl in [
        Buffer::decl(&cfg),
        Setup::decl(&cfg),
        PointMode::decl(&cfg),
        SaveTo::decl(&cfg),
        crate::SaveInfo::decl(&cfg),
        crate::RecordInfo::decl(&cfg),
        crate::LibraryItem::decl(&cfg),
        crate::NationPage::decl(&cfg),
        ReplayResult::decl(&cfg),
        Alert::decl(&cfg),
        Amount::decl(&cfg),
        ResourceLine::decl(&cfg),
        Button::decl(&cfg),
        QueueItem::decl(&cfg),
        Group::decl(&cfg),
        Note::decl(&cfg),
        Selection::decl(&cfg),
        PlayerLine::decl(&cfg),
        Countdown::decl(&cfg),
        Forecast::decl(&cfg),
        Console::decl(&cfg),
        LessonPanel::decl(&cfg),
        Panel::decl(&cfg),
        OnlineState::decl(&cfg),
        OnlineEvent::decl(&cfg),
        ToWorker::decl(&cfg),
        FromWorker::decl(&cfg),
    ] {
        out.push_str("\nexport ");
        out.push_str(&decl);
        out.push('\n');
    }
    out
}
