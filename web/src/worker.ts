// Simulasi berjalan di sini, terpisah dari layar (`KEP-6`): 10 tick per detik di semua perangkat.
import type { FromWorker, ReplayResult, ToWorker } from './generated/messages';
import init, { run_golden, Sim } from './generated/pkg/kala_worker/kala_worker.js';

interface Port {
  postMessage(message: FromWorker, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent<ToWorker>) => void) | null;
}

const TICK_MS = 100;
/** Setelah tersendat, simulasi mengejar paling banyak sekian tick sekaligus. */
const MAX_CATCH_UP = 3;

const port = self as unknown as Port;
const ready = init();
let sim: Sim | undefined;
let nextTick = 0;
let spare: ArrayBuffer[] = [];

function send(message: FromWorker, transfer: Transferable[] = []): void {
  port.postMessage(message, transfer);
}

function sendSnapshot(source: Sim, tickMs: number): void {
  const length = source.snapshot_len();
  const buffer = spare.pop();
  const target = buffer?.byteLength === length ? buffer : new ArrayBuffer(length);
  source.copy_snapshot(new Uint8Array(target));
  send({ type: 'snapshot', buffer: target, tick_ms: tickMs }, [target]);
}

function loop(): void {
  if (!sim) return;
  const now = performance.now();
  for (let ran = 0; ran < MAX_CATCH_UP && now >= nextTick; ran += 1) {
    const start = performance.now();
    sim.step();
    sendSnapshot(sim, performance.now() - start);
    nextTick += TICK_MS;
  }
  // Tertinggal terlalu jauh, misalnya laptop baru bangun: lanjut dari sekarang, jangan ngebut.
  if (performance.now() > nextTick) nextTick = performance.now() + TICK_MS;
  setTimeout(loop, Math.max(0, nextTick - performance.now()));
}

function verify(data: ArrayBuffer, replays: ArrayBuffer[]): ReplayResult[] {
  return replays.map((replay) => {
    const run = run_golden(new Uint8Array(data), new Uint8Array(replay));
    return { name: run.name, matches: run.first_difference === undefined, final_hash: run.final_hash };
  });
}

async function handle(message: ToWorker): Promise<void> {
  await ready;
  switch (message.type) {
    case 'start': {
      sim = new Sim(new Uint8Array(message.data), message.seed, message.map_size, message.units);
      const blocked = sim.map_blocked().slice().buffer;
      send({ type: 'map', size: sim.map_size(), blocked }, [blocked]);
      sendSnapshot(sim, 0);
      nextTick = performance.now() + TICK_MS;
      loop();
      break;
    }
    case 'command':
      sim?.command(new Uint8Array(message.bytes));
      break;
    case 'recycle':
      if (spare.length < 4) spare.push(message.buffer);
      break;
    case 'verifyReplays':
      send({ type: 'replays', results: verify(message.data, message.replays) });
      break;
  }
}

port.onmessage = (event) => {
  handle(event.data).catch((error: unknown) => send({ type: 'failed', message: String(error) }));
};
