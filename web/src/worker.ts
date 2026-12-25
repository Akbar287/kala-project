// Simulasi berjalan di sini, terpisah dari layar (`KEP-6`): 10 tick per detik di semua perangkat.
import type { Alert, FromWorker, Panel, PointMode, ReplayResult, Setup, ToWorker } from './generated/messages';
import init, { run_golden, Sim } from './generated/pkg/kala_worker/kala_worker.js';

interface Port {
  postMessage(message: FromWorker, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent<ToWorker>) => void) | null;
}

/** Setelah tersendat, simulasi mengejar paling banyak sekian tick sekaligus. */
const MAX_CATCH_UP = 3;
const MODES: readonly PointMode[] = ['smart', 'attack', 'build', 'rally', 'drop'];

const port = self as unknown as Port;
const ready = init();
let sim: Sim | undefined;
let tickLength = 100;
let nextTick = 0;
let paused = false;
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

function sendPanel(source: Sim): void {
  const panel = source.take_panel();
  if (panel !== undefined) send({ type: 'panel', panel: JSON.parse(panel) as Panel });
}

function loop(): void {
  if (!sim) return;
  const now = performance.now();
  if (paused) {
    nextTick = now + tickLength;
  } else {
    for (let ran = 0; ran < MAX_CATCH_UP && now >= nextTick; ran += 1) {
      const start = performance.now();
      sim.step();
      sendSnapshot(sim, performance.now() - start);
      const alerts = sim.alerts();
      if (alerts !== undefined) send({ type: 'alerts', alerts: JSON.parse(alerts) as Alert[] });
      nextTick += tickLength;
    }
    sendPanel(sim);
    // Tertinggal terlalu jauh, misalnya laptop baru bangun: lanjut dari sekarang, jangan ngebut.
    if (performance.now() > nextTick) nextTick = performance.now() + tickLength;
  }
  setTimeout(loop, Math.max(0, nextTick - performance.now()));
}

function create(data: Uint8Array, setup: Setup): Sim {
  switch (setup.type) {
    case 'match':
    case 'watch':
      return Sim.start_match(
        data, setup.seed, setup.size, setup.kind, setup.players, setup.level, new Uint8Array(setup.ages), setup.type === 'watch',
      );
    case 'crowd':
      return Sim.crowd(data, setup.seed, setup.map_size, setup.units);
    case 'battle':
      return Sim.battle(data, setup.seed, setup.map_size, setup.units, setup.players, setup.combined);
  }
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
      sim = create(new Uint8Array(message.data), message.setup);
      tickLength = 100 / Math.max(1, message.speed);
      for (let tick = 0; tick < message.skip; tick += 1) sim.step();
      const terrain = sim.terrain().slice().buffer;
      const deposits = sim.deposits().slice().buffer;
      const [x = 0, y = 0] = sim.focus();
      const map = { size: sim.map_size(), terrain, deposits, player: sim.player(), focus: [x, y] as [number, number] };
      send({ type: 'map', ...map }, [terrain, deposits]);
      sendSnapshot(sim, 0);
      sendPanel(sim);
      nextTick = performance.now() + tickLength;
      loop();
      break;
    }
    case 'select':
      sim?.select(new Uint32Array(message.ids));
      if (sim) sendPanel(sim);
      break;
    case 'point': {
      const { mode, kind, x, y, target, queued } = message;
      const known = sim?.point(MODES.indexOf(mode), kind, x, y, target, queued);
      if (!known && mode === 'drop') {
        send({ type: 'alerts', alerts: [{ key: 'alert-no-drop', item: null, player: null, amount: null, at: null }] });
      }
      break;
    }
    case 'press':
      sim?.press(message.command);
      break;
    case 'ghost': {
      const { kind, x, y } = message;
      if (sim) send({ type: 'ghost', kind, x, y, allowed: sim.can_place(kind, x, y) });
      break;
    }
    case 'pause':
      paused = message.paused;
      break;
    case 'resign':
      sim?.resign();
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
