// Dibuat otomatis dari crates/kala_data/src/messages.rs oleh `cargo xtask`. Jangan diubah.

export type Buffer = ArrayBuffer;

export type Setup = { "type": "match", seed: number, size: number, kind: number, players: number, levels: Array<string>, ages: [number, number], nations: Array<string>, crisis: boolean, } | { "type": "watch", seed: number, size: number, kind: number, players: number, levels: Array<string>, ages: [number, number], nations: Array<string>, crisis: boolean, } | { "type": "crowd", seed: number, map_size: number, units: number, } | { "type": "battle", seed: number, map_size: number, units: number, players: number, combined: boolean, } | { "type": "lesson", index: number, };

export type PointMode = "smart" | "attack" | "build" | "rally" | "drop" | "cast" | "sabotage" | "strike" | "launch";

export type SaveTo = "auto" | "kept" | "file" | "record";

export type SaveInfo = { tick: number, 
/**
 * Zaman pemain di perangkat ini.
 */
age: number, 
/**
 * Nomor jenis peta di `maps.ron`.
 */
map_kind: number, players: number, 
/**
 * Bangsa tiap pemain, supaya paketnya bisa dimuat dulu (`TEK-19`).
 */
nations: Array<string>, 
/**
 * Tingkat bot tiap pemain, kosong untuk yang dimainkan orang (§9).
 */
levels: Array<string>, 
/**
 * Nama pelajarannya, kalau ini bukan pertandingan biasa (§8.2).
 */
lesson: string | null, };

export type RecordInfo = { ticks: number, player: number, players: number, 
/**
 * Nomor jenis peta di `maps.ron`.
 */
map_kind: number, 
/**
 * Bangsa tiap pemain, supaya paketnya bisa dimuat dulu (`TEK-19`).
 */
nations: Array<string>, names: Array<string>, levels: Array<string>, teams: Array<number>, };

export type LibraryItem = { 
/**
 * Kunci teks, sekaligus nama gambarnya.
 */
id: string, 
/**
 * Kunci teks kelompoknya.
 */
group: string, 
/**
 * Kunci teks jenisnya: kelas unit, peran tokoh, atau bangunan yang digantikan.
 */
kind: string, 
/**
 * Menggantikan bangunan umum di `kind`.
 */
replaces: boolean, 
/**
 * Zaman pertama dan terakhir pemakainya.
 */
ages: [number, number], 
/**
 * Rekaan untuk zaman 10.
 */
fiction: boolean, 
/**
 * Isinya belum disetujui (`BGS-3`).
 */
draft: boolean, sources: Array<string>, };

export type NationPage = { code: string, 
/**
 * Kunci teks wilayah dan gaya mainnya.
 */
region: string, styles: Array<string>, items: Array<LibraryItem>, };

export type ReplayResult = { name: string, matches: boolean, final_hash: string, };

export type Alert = { 
/**
 * Kunci teksnya, misalnya `alert-researched`.
 */
key: string, 
/**
 * Kunci teks benda yang dimaksud, misalnya `tech-plough`.
 */
item: string | null, player: number | null, 
/**
 * Jumlah barangnya, misalnya isi reruntuhan atau upeti.
 */
amount: number | null, 
/**
 * Tempat kejadiannya dalam satuan posisi.
 */
at: [number, number] | null, };

export type Amount = { id: string, value: number, 
/**
 * Untuk harga: yang dimiliki pemain belum cukup.
 */
short: boolean, };

export type ResourceLine = { id: string, stock: number, 
/**
 * Per menit, setelah batas niaga.
 */
income: number, cap: number, 
/**
 * Sebagian hasil terbuang karena batas niaga.
 */
capped: boolean, };

export type Button = { 
/**
 * Halaman kisi dan tempatnya, 0 sampai 11.
 */
page: number, slot: number, 
/**
 * Kunci teks dan ikon, misalnya `unit-axeman`.
 */
key: string, 
/**
 * Kunci teks kata kerjanya, misalnya `action-train`.
 */
verb: string, cost: Array<Amount>, seconds: number, enabled: boolean, 
/**
 * Kunci teks alasan kalau tidak bisa ditekan.
 */
reason: string | null, 
/**
 * Sedang aktif, misalnya sikap yang dipilih.
 */
active: boolean, 
/**
 * Perintah siap kirim, dalam heksadesimal.
 */
command: string | null, 
/**
 * Klik berikutnya di peta memakai mode ini.
 */
mode: PointMode | null, 
/**
 * Nomor dan sisi bangunan untuk `PointMode::Build`.
 */
build: [number, number] | null, 
/**
 * Membuka halaman lain.
 */
open: number | null, 
/**
 * Yang akan didapat dari penukaran ini kalau ditunggu sebentar (`ZAI-2`).
 */
later: number | null, 
/**
 * Jari-jari yang terkena di sekitar titik yang dipilih, petak.
 */
radius: number | null, 
/**
 * Perkiraan hasil proyek kalau dimulai sekarang (`ZAI-8`).
 */
forecast: Forecast | null, };

export type QueueItem = { key: string, percent: number, 
/**
 * Selesai tetapi menunggu tempat, misalnya karena populasi penuh.
 */
waiting: boolean, 
/**
 * Kosong untuk antrean lawan yang sedang disadap.
 */
cancel: string | null, };

export type Group = { key: string, count: number, };

export type Note = { key: string, value: number, };

export type Selection = { groups: Array<Group>, owner: number, hp: number, max_hp: number, attack: number, armor: number, 
/**
 * Sepersepuluh petak.
 */
range: number, rank: number, 
/**
 * Unit sendiri yang sedang melemah karena jauh dari suplai (`EKO-18`).
 */
weary: number, 
/**
 * Tempat di dalamnya yang terpakai dan batasnya, untuk garnisun dan angkutan.
 */
load: [number, number] | null, 
/**
 * Kemajuan pembangunan dalam persen.
 */
built: number, 
/**
 * Pekerja di tempat ini dan batasnya.
 */
staff: [number, number] | null, 
/**
 * Hasil bangunan ini, atau rute dagang yang dipilih, per menit.
 */
output: Amount | null, 
/**
 * Pengaruh sendiri di kota netral ini, tambahannya per menit, dan yang dibutuhkan supaya kota itu
 * bergabung (`EKO-12`).
 */
influence: [number, number, number] | null, 
/**
 * Tentara yang masih bisa disewa di kubu ini (`EKO-21`).
 */
hirable: number | null, 
/**
 * Pemain yang mengumpulkan barang langka ini (`EKO-11`).
 */
holder: number | null, 
/**
 * Pusat data ini mati karena Energinya kurang (`ZAI-1`).
 */
dark: boolean, 
/**
 * Unit terpilih yang mendarat karena komputasinya kurang (`ZAI-3`).
 */
down: number, 
/**
 * Unit terpilih yang lumpuh karena serangan siber (`ZAI-4`).
 */
stunned: number, 
/**
 * Sisa detik bangunan ini lumpuh (`BGS-6`).
 */
halted: number | null, 
/**
 * Sisa detik isi bangunan lawan ini terbaca (`BGS-6`).
 */
exposed: number | null, queue: Array<QueueItem>, 
/**
 * Objek khas yang ada di kota ini (`BGS-9`).
 */
heirlooms: Array<string>, 
/**
 * Keadaan aturan khusus bangsanya (§7.7).
 */
notes: Array<Note>, };

export type PlayerLine = { age: number, score: number, 
/**
 * Persen daratan yang dikuasai dan poin Kejayaan (`PETA-6`, `PETA-7`).
 */
land: number, glory: number, defeated: boolean, 
/**
 * Kunci teks perjanjian yang berlaku dengan pemain ini, misalnya `pact-peace`. Kosong untuk diri
 * sendiri (`EKO-13`).
 */
pact: string | null, 
/**
 * Perjanjian yang ia tawarkan dan yang menunggu jawabannya.
 */
offers: string | null, offered: string | null, 
/**
 * Sisa detik sebelum perjanjian ini berakhir.
 */
ending: number | null, 
/**
 * Yang bisa dilakukan terhadapnya: perjanjian dan upeti.
 */
deals: Array<Button>, };

export type Countdown = { 
/**
 * Kunci teksnya, misalnya `count-weapon`.
 */
key: string, 
/**
 * Pemain yang bersangkutan.
 */
player: number | null, seconds: number, 
/**
 * Sedang berhenti menghitung.
 */
paused: boolean, 
/**
 * Tempat yang bisa dilihat dengan sekali klik, dalam satuan simulasi.
 */
at: [number, number] | null, };

export type Forecast = { 
/**
 * Kepercayaan publik di akhir proyek.
 */
trust: number, 
/**
 * Detik sampai proyeknya gagal, kalau akan gagal.
 */
fails_after: number | null, };

export type Console = { 
/**
 * Komputasi yang terpakai dan yang tersedia (`ZAI-1`).
 */
compute: [number, number], 
/**
 * Energi yang dipakai semua pusat data per menit.
 */
energy: number, 
/**
 * Pusat data yang mati karena Energinya kurang.
 */
dark: number, 
/**
 * Kawanan drone dan batasnya (`ZAI-3`).
 */
swarms: [number, number], 
/**
 * Program AI. Kosong sebelum terbuka.
 */
programs: Array<Button>, 
/**
 * Kepercayaan publik dan perubahannya per menit (`ZAI-5`).
 */
trust: [number, number] | null, 
/**
 * Kepercayaan yang memicu Insiden, dan kunci teks Insiden berikutnya (`ZAI-7`).
 */
incident_at: number, next_incident: string | null, 
/**
 * Pilihan otonomi. Kosong sebelum terbuka.
 */
controls: Array<Button>, 
/**
 * Perkiraan hasil proyek Superinteligensi Selaras, sebelum dan selama berjalan (`ZAI-8`).
 */
forecast: Forecast | null, };

export type LessonPanel = { 
/**
 * Nama pelajarannya, misalnya `economy`.
 */
id: string, 
/**
 * Langkah ke berapa dari berapa, mulai dari 1.
 */
step: number, steps: number, 
/**
 * Kunci teks langkahnya, misalnya `lesson-economy-hunt`.
 */
key: string, 
/**
 * Yang sudah tercapai dan yang dibutuhkan.
 */
progress: [number, number], 
/**
 * Kunci teks untuk keadaan khusus: apa yang ditunggu, atau apa yang perlu dikerjakan dulu.
 */
note: string | null, 
/**
 * Yang perlu dipilih di peta: x, y, dan jari-jarinya dalam satuan simulasi.
 */
pick: [number, number, number] | null, 
/**
 * Semua tentara perlu dipilih.
 */
army: boolean, 
/**
 * Kunci tombol yang perlu ditekan.
 */
press: string | null, 
/**
 * Tempat yang perlu diklik: x, y, dan jari-jarinya dalam satuan simulasi.
 */
place: [number, number, number] | null, 
/**
 * Yang sedang ditunggu, kalau tidak ada yang perlu dikerjakan.
 */
look: [number, number, number] | null, 
/**
 * Semua langkah selesai.
 */
finished: boolean, 
/**
 * Kota terakhir pemain jatuh.
 */
lost: boolean, };

export type Panel = { tick: number, player: number, resources: Array<ResourceLine>, population: number, population_cap: number, workers: number, idle_workers: Array<number>, 
/**
 * Kunci teks zaman, misalnya `age-stone`.
 */
age: string, age_number: number, 
/**
 * Kemajuan riset zaman dalam persen, atau tidak ada.
 */
advancing: number | null, players: Array<PlayerLine>, selection: Selection | null, buttons: Array<Button>, 
/**
 * Pemenang kalau pertandingan sudah selesai.
 */
winner: number | null, 
/**
 * Kunci teks cara pertandingan berakhir (§8.3), atau tidak ada selama masih berjalan. Ada tanpa
 * pemenang kalau Jam Krisis penuh (`ZAI-9`).
 */
ending: string | null, 
/**
 * Pemain ini menang, sendiri atau bersama sekutunya.
 */
won: boolean, 
/**
 * Sisa detik sebelum skor menentukan pemenang, diisi selama sepuluh menit terakhir.
 */
time_left: number | null, 
/**
 * Persen daratan dan poin Kejayaan yang dibutuhkan untuk menang (`PETA-6`, `PETA-7`).
 */
goals: [number, number], 
/**
 * Hitung mundur yang diketahui semua pemain, misalnya senjata yang akan jatuh.
 */
countdowns: Array<Countdown>, 
/**
 * Jam Krisis, angka datangnya AI Liar, dan batasnya. Ada kalau dimainkan dan sudah ada yang bisa
 * menaikkannya (`ZAI-9`).
 */
crisis: [number, number, number] | null, 
/**
 * Isi panel Zaman AI, sejak zaman pusat data.
 */
console: Console | null, 
/**
 * Langkah pelajaran yang sedang dikerjakan, kalau ini pelajaran (§8.2).
 */
lesson: LessonPanel | null, };

export type OnlineState = { 
/**
 * Pemain yang ditunggu, dan sisa detiknya sebelum bot menjaga kotanya (`NET-5`).
 */
waiting: Array<[number, number]>, 
/**
 * Yang memilih lanjut tanpa mereka, dan berapa yang dibutuhkan.
 */
skips: [number, number], 
/**
 * Yang komputernya tertinggal.
 */
slow: number | null, paused: number | null, 
/**
 * Keadaan yang berbeda sedang disamakan (`NET-4`).
 */
mending: boolean, 
/**
 * Yang kotanya dijaga bot.
 */
away: Array<number>, 
/**
 * Sisa jeda pemain ini.
 */
pauses: number, 
/**
 * Perintah berlaku sekian tick kemudian (`NET-1`).
 */
delay: number, };

export type OnlineEvent = { "type": "welcome", info: RecordInfo, } | { "type": "split", tick: number, wrong: boolean, } | { "type": "signal", from: number, team: boolean, at: [number, number] | null, say: number, } | { "type": "gone", why: string, };

export type ToWorker = { "type": "start", data: Buffer, packs: Array<Buffer>, setup: Setup, speed: number, skip: number, } | { "type": "resume", data: Buffer, packs: Array<Buffer>, file: Buffer, speed: number, } | { "type": "save", to: SaveTo, } | { "type": "select", ids: Buffer, } | { "type": "point", mode: PointMode, kind: number, x: number, y: number, 
/**
 * Entitas di bawah kursor. Nomor 0 pun sah, jadi kosong bukan 0.
 */
target: number | null, queued: boolean, } | { "type": "press", command: string, } | { "type": "ghost", kind: number, x: number, y: number, } | { "type": "pause", paused: boolean, } | { "type": "resign" } | { "type": "recycle", buffer: Buffer, } | { "type": "join", url: string, build: string, token: string, } | { "type": "packs", data: Buffer, packs: Array<Buffer>, } | { "type": "skip" } | { "type": "leave" } | { "type": "signal", team: boolean, at: [number, number] | null, say: number, } | { "type": "replay", data: Buffer, packs: Array<Buffer>, file: Buffer, } | { "type": "seek", tick: number, } | { "type": "speed", speed: number, } | { "type": "watch", player: number | null, } | { "type": "verifyReplays", data: Buffer, replays: Array<Buffer>, };

export type FromWorker = { "type": "map", size: number, terrain: Buffer, deposits: Buffer, player: number, focus: [number, number], 
/**
 * Kode bangsa tiap pemain.
 */
nations: Array<string>, } | { "type": "snapshot", buffer: Buffer, tick_ms: number, 
/**
 * Medan dan sumber daya di peta, kalau ada tick yang tidak digambar sebelum ini.
 */
land: [Buffer, Buffer] | null, 
/**
 * Dari tempat lain di rekaman, atau dari kursi lain (`TEK-18`).
 */
jumped: boolean, } | { "type": "panel", panel: Panel, } | { "type": "alerts", alerts: Array<Alert>, } | { "type": "ghost", kind: number, x: number, y: number, 
/**
 * Kunci teks alasannya kalau tidak boleh.
 */
refusal: string | null, } | { "type": "replays", results: Array<ReplayResult>, } | { "type": "saved", to: SaveTo, done: boolean, file: Buffer | null, } | { "type": "online", event: OnlineEvent, } | { "type": "playback", tick: number, ticks: number, 
/**
 * Sedang melompat ke tempat lain.
 */
seeking: boolean, 
/**
 * Rekamannya habis, tetapi keadaan akhirnya tidak sama dengan yang dicatat.
 */
astray: boolean, } | { "type": "status", state: OnlineState, connected: boolean, ready: boolean, behind: number, } | { "type": "failed", message: string, };
