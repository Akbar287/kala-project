// Simulasi berjalan di sini, terpisah dari layar (`KEP-6`): 10 tick per detik di semua perangkat.
import type { Alert, FromWorker, Panel, PointMode, ReplayResult, SaveTo, Setup, ToWorker } from './generated/messages';
import init, { run_golden, Sim } from './generated/pkg/kala_worker/kala_worker.js';
import { clearAuto, KEPT_SLOT, LESSON_SLOT, writeAuto, writeSlot } from './slots';

interface Port {
  postMessage(message: FromWorker, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent<ToWorker>) => void) | null;
}

/** Setelah tersendat, simulasi mengejar paling banyak sekian tick sekaligus. */
const MAX_CATCH_UP = 3;
/** Simpan otomatis tiap 2 menit permainan (`TEK-17`). */
const SAVE_EVERY = 1200;
const MODES: readonly PointMode[] = ['smart', 'attack', 'build', 'rally', 'drop', 'cast', 'sabotage', 'strike', 'launch'];

const port = self as unknown as Port;
const ready = init();
let sim: Sim | undefined;
let tickLength = 100;
let nextTick = 0;
let paused = false;
let spare: ArrayBuffer[] = [];
/** Menulis satu per satu, supaya dua simpanan tidak berebut file yang sama. */
let writing: Promise<void> = Promise.resolve();
/** Simpanan otomatis yang ada sekarang berasal dari laga ini. */
let autosaved = false;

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

function save(source: Sim, to: SaveTo): void {
  if (to === 'file') {
    const file = source.save().slice().buffer;
    send({ type: 'saved', to, done: true, file }, [file]);
    return;
  }
  if (to === 'auto' && !source.is_worth_saving()) {
    send({ type: 'saved', to, done: true, file: null });
    return;
  }
  const bytes = source.save();
  const slot = source.is_lesson() ? LESSON_SLOT : KEPT_SLOT;
  autosaved ||= to === 'auto';
  writing = writing
    .then(() => (to === 'auto' ? writeAuto(bytes) : writeSlot(slot, bytes)))
    .then(() => send({ type: 'saved', to, done: true, file: null }))
    .catch((error: unknown) => {
      console.warn('gagal menyimpan:', error);
      send({ type: 'saved', to, done: false, file: null });
    });
}

function forgetFinished(source: Sim): void {
  if (!autosaved || !source.is_over()) return;
  autosaved = false;
  writing = writing.then(clearAuto).catch((error: unknown) => console.warn(error));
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
      if (sim.tick() % SAVE_EVERY === 0 && sim.is_worth_saving()) save(sim, 'auto');
      forgetFinished(sim);
      nextTick += tickLength;
    }
    sendPanel(sim);
    // Tertinggal terlalu jauh, misalnya laptop baru bangun: lanjut dari sekarang, jangan ngebut.
    if (performance.now() > nextTick) nextTick = performance.now() + tickLength;
  }
  setTimeout(loop, Math.max(0, nextTick - performance.now()));
}

const views = (buffers: ArrayBuffer[]): Uint8Array[] => buffers.map((buffer) => new Uint8Array(buffer));

function create(data: Uint8Array, packs: Uint8Array[], setup: Setup): Sim {
  switch (setup.type) {
    case 'match':
    case 'watch':
      return Sim.start_match(
        data, packs, setup.seed, setup.size, setup.kind, setup.players, setup.levels, new Uint8Array(setup.ages),
        setup.nations, setup.crisis, setup.type === 'watch',
      );
    case 'lesson':
      return Sim.start_lesson(data, setup.index);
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

/** Mengirim peta dan gambar pertama, lalu menjalankan jamnya. */
function begin(source: Sim, speed: number): void {
  sim = source;
  tickLength = 100 / Math.max(1, speed);
  const terrain = source.terrain().slice().buffer;
  const deposits = source.deposits().slice().buffer;
  const [x = 0, y = 0] = source.focus();
  const map = {
    size: source.map_size(), terrain, deposits, player: source.player(), focus: [x, y] as [number, number],
    nations: source.nations(),
  };
  send({ type: 'map', ...map }, [terrain, deposits]);
  sendSnapshot(source, 0);
  sendPanel(source);
  nextTick = performance.now() + tickLength;
  loop();
}

async function handle(message: ToWorker): Promise<void> {
  await ready;
  switch (message.type) {
    case 'start': {
      const made = create(new Uint8Array(message.data), views(message.packs), message.setup);
      for (let tick = 0; tick < message.skip; tick += 1) made.step();
      begin(made, message.speed);
      break;
    }
    case 'resume': {
      const { data, packs, file, speed } = message;
      autosaved = true;
      begin(Sim.resume(new Uint8Array(data), views(packs), new Uint8Array(file)), speed);
      break;
    }
    case 'save':
      if (sim) save(sim, message.to);
      break;
    case 'select':
      sim?.select(new Uint32Array(message.ids));
      if (sim) sendPanel(sim);
      break;
    case 'point': {
      const { mode, kind, x, y, target, queued } = message;
      const known = sim?.point(MODES.indexOf(mode), kind, x, y, target ?? undefined, queued);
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
      if (sim) send({ type: 'ghost', kind, x, y, refusal: sim.site_refusal(kind, x, y) ?? null });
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
