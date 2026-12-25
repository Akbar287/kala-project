// Dibuat otomatis dari crates/kala_data/src/messages.rs oleh `cargo xtask`. Jangan diubah.

export type Buffer = ArrayBuffer;

export type Setup = { "type": "match", seed: number, size: number, kind: number, players: number, level: number, ages: [number, number], } | { "type": "watch", seed: number, size: number, kind: number, players: number, level: number, ages: [number, number], } | { "type": "crowd", seed: number, map_size: number, units: number, } | { "type": "battle", seed: number, map_size: number, units: number, players: number, combined: boolean, };

export type PointMode = "smart" | "attack" | "build" | "rally" | "drop";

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
 * Tempat kejadiannya dalam satuan posisi.
 */
at: [number, number] | null, };

export type Amount = { id: string, value: number, };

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
open: number | null, };

export type QueueItem = { key: string, percent: number, 
/**
 * Selesai tetapi menunggu tempat, misalnya karena populasi penuh.
 */
waiting: boolean, cancel: string, };

export type Group = { key: string, count: number, };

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
 * Hasil bangunan ini per menit.
 */
output: Amount | null, queue: Array<QueueItem>, };

export type PlayerLine = { age: number, score: number, defeated: boolean, };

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
 * Pertandingan diputuskan skor, bukan penaklukan (`PETA-9`).
 */
by_score: boolean, 
/**
 * Sisa detik sebelum skor menentukan pemenang, diisi selama sepuluh menit terakhir.
 */
time_left: number | null, };

export type ToWorker = { "type": "start", data: Buffer, setup: Setup, speed: number, skip: number, } | { "type": "select", ids: Buffer, } | { "type": "point", mode: PointMode, kind: number, x: number, y: number, target: number, queued: boolean, } | { "type": "press", command: string, } | { "type": "ghost", kind: number, x: number, y: number, } | { "type": "pause", paused: boolean, } | { "type": "resign" } | { "type": "recycle", buffer: Buffer, } | { "type": "verifyReplays", data: Buffer, replays: Array<Buffer>, };

export type FromWorker = { "type": "map", size: number, terrain: Buffer, deposits: Buffer, player: number, focus: [number, number], } | { "type": "snapshot", buffer: Buffer, tick_ms: number, } | { "type": "panel", panel: Panel, } | { "type": "alerts", alerts: Array<Alert>, } | { "type": "ghost", kind: number, x: number, y: number, allowed: boolean, } | { "type": "replays", results: Array<ReplayResult>, } | { "type": "failed", message: string, };
