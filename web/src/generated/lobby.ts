// Dibuat otomatis dari crates/kala_net/src/lobby.rs oleh `cargo xtask`. Jangan diubah.

export type Refusal = "no-room" | "full" | "playing" | "other-version" | "busy" | "elsewhere" | "kicked" | "unstable" | "strange";

export type Problem = "alone" | "one-side" | "not-ready";

export type SeatView = { 
/**
 * Kosong untuk bot, dan untuk nama yang ditolak penyaring (`TEK-21`).
 */
name: string, 
/**
 * Tingkat bot, kosong untuk orang.
 */
level: string, 
/**
 * Kode bangsa, kosong untuk bangsa umum, atau `?` untuk diundi.
 */
nation: string, 
/**
 * Mulai dari 1. Nol berarti sendirian.
 */
team: number, ready: boolean, online: boolean, };

export type RoomView = { 
/**
 * Kode di tautan undangan.
 */
code: string, 
/**
 * Kunci kursi pemain ini. Tidak pernah dikirim ke pemain lain.
 */
token: string, 
/**
 * Kursi pemain ini, dan kursi pembuat ruang.
 */
seat: number, host: number, seats: Array<SeatView>, 
/**
 * Kursi terbanyak dan tim terbanyak.
 */
most: number, teams: number, 
/**
 * Nomor ukuran dan jenis peta di `maps.ron`.
 */
size: number, kind: number, ages: [number, number], crisis: boolean, 
/**
 * Mengapa laganya belum bisa dimulai.
 */
problem: Problem | null, 
/**
 * Laga di ruang ini sedang berjalan. `round` bertambah tiap kali laga baru dimulai.
 */
playing: boolean, round: number, };

export type Ask = { "type": "create", build: string, name: string, nation: string, } | { "type": "join", build: string, room: string, name: string, nation: string, token: string | null, } | { "type": "name", name: string, } | { "type": "nation", seat: number, nation: string, } | { "type": "team", seat: number, team: number, } | { "type": "ready", ready: boolean, } | { "type": "addBot", level: string, } | { "type": "level", seat: number, level: string, } | { "type": "remove", seat: number, } | { "type": "map", size: number, kind: number, } | { "type": "ages", from: number, to: number, } | { "type": "crisis", on: boolean, } | { "type": "start" } | { "type": "leave" } | { "type": "pulse" };

export type Tell = { "type": "room", room: RoomView, } | { "type": "refused", why: Refusal, } | { "type": "pulse" };
