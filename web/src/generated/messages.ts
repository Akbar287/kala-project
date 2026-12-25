// Dibuat otomatis dari crates/kala_data/src/messages.rs oleh `cargo xtask`. Jangan diubah.

export type Buffer = ArrayBuffer;

export type ReplayResult = { name: string, matches: boolean, final_hash: string, };

export type ToWorker = { "type": "start", data: Buffer, seed: number, map_size: number, units: number, } | { "type": "command", bytes: Buffer, } | { "type": "recycle", buffer: Buffer, } | { "type": "verifyReplays", data: Buffer, replays: Array<Buffer>, };

export type FromWorker = { "type": "map", size: number, blocked: Buffer, } | { "type": "snapshot", buffer: Buffer, tick_ms: number, } | { "type": "replays", results: Array<ReplayResult>, } | { "type": "failed", message: string, };
