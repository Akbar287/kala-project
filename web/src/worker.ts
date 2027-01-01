// Simulasi berjalan di sini, terpisah dari layar (`KEP-6`): 10 tick per detik di semua perangkat.
import type { Alert, FromWorker, OnlineEvent, OnlineState, Panel, PointMode, ReplayResult, SaveTo, Setup, ToWorker } from './generated/messages';
import init, { Online, run_golden, Sim } from './generated/pkg/kala_worker/kala_worker.js';
import { BUILD } from './generated/pkg/build';
import { Line } from './online';
import { clearAuto, KEPT_SLOT, LESSON_SLOT, REPORT_SLOT, replaySlot, writeAuto, writeSlot } from './slots';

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
/** Lama satu putaran saat menyusul atau melompat, supaya pesan dari halaman dan server tetap terlayani. */
const SLICE = 40;
/** Keadaan laga bersama atau rekaman yang terakhir dikabarkan. */
let told = '';
let spare: ArrayBuffer[] = [];
/** Menulis satu per satu, supaya dua simpanan tidak berebut file yang sama. */
let writing: Promise<void> = Promise.resolve();
/** Simpanan otomatis yang ada sekarang berasal dari laga ini. */
let autosaved = false;

function send(message: FromWorker, transfer: Transferable[] = []): void {
  port.postMessage(message, transfer);
}

/** Medan dan sumber daya di peta, satu byte per petak. */
function surface(source: Sim): [ArrayBuffer, ArrayBuffer] {
  return [source.terrain().slice().buffer, source.deposits().slice().buffer];
}

function sendSnapshot(source: Sim, tickMs: number): void {
  const length = source.snapshot_len();
  const buffer = spare.pop();
  const target = buffer?.byteLength === length ? buffer : new ArrayBuffer(length);
  source.copy_snapshot(new Uint8Array(target));
  const land = source.has_skipped() ? surface(source) : null;
  send({ type: 'snapshot', buffer: target, tick_ms: tickMs, land, jumped: source.take_jump() }, [target, ...land ?? []]);
}

function sendPanel(source: Sim): void {
  const panel = source.take_panel();
  if (panel !== undefined) send({ type: 'panel', panel: JSON.parse(panel) as Panel });
}

/** Satu laga hanya mengisi satu tempat, sekalipun direkam lagi saat pemainnya keluar. */
let recordSlot: Promise<string> | undefined;
let recorded = false;
/** Rekaman laga ini sudah benar-benar tersimpan. */
let kept = false;

/** Merekam laga yang sudah selesai bagi pemain ini. Yang masih berjalan, terlalu pendek, dan pelajaran dilewati. */
function keepRecord(source: Sim): void {
  const bytes = recorded ? undefined : source.record(BUILD);
  if (bytes === undefined) return;
  recorded = source.is_over();
  recordSlot ??= replaySlot();
  const slot = recordSlot;
  writing = writing.then(async () => {
    await writeSlot(await slot, bytes);
    kept = true;
  }).catch((error: unknown) => {
    recorded = false;
    console.warn('gagal merekam:', error);
  });
}

function save(source: Sim, to: SaveTo): void {
  if (to === 'record') {
    keepRecord(source);
    void writing.then(() => send({ type: 'saved', to, done: kept, file: null }));
    return;
  }
  if (to === 'file') {
    const file = source.save(BUILD).slice().buffer;
    send({ type: 'saved', to, done: true, file }, [file]);
    return;
  }
  if (to === 'auto' && !source.is_worth_saving()) {
    send({ type: 'saved', to, done: true, file: null });
    return;
  }
  const bytes = source.save(BUILD);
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

/** Mengirim peta dan gambar pertama. */
function present(source: Sim): void {
  sim = source;
  const [terrain, deposits] = surface(source);
  const [x = 0, y = 0] = source.focus();
  const map = {
    size: source.map_size(), terrain, deposits, player: source.player(), focus: [x, y] as [number, number],
    nations: source.nations(),
  };
  send({ type: 'map', ...map }, [terrain, deposits]);
  sendSnapshot(source, 0);
  sendPanel(source);
}

/** Laga di perangkat ini: jamnya sendiri. */
function begin(source: Sim, speed: number): void {
  present(source);
  tickLength = 100 / Math.max(1, speed);
  nextTick = performance.now() + tickLength;
  loop();
}

// --- Tonton ulang (`TEK-18`)

/** Tick yang sedang dituju, kalau penontonnya melompat. */
let target: number | undefined;

function watch(): void {
  if (!sim) return;
  const start = performance.now();
  if (target !== undefined) {
    // Yang dilewati tidak digambar. Tiap putaran pendek, supaya geseran berikutnya langsung didengar.
    let more = sim.tick() < target;
    while (more && performance.now() - start < SLICE) more = sim.advance() && sim.tick() < target;
    if (!more) {
      target = undefined;
      sim.refresh();
      sendSnapshot(sim, 0);
      sendPanel(sim);
    }
    nextTick = performance.now() + tickLength;
  } else if (paused) {
    nextTick = start + tickLength;
  } else {
    for (let ran = 0; ran < MAX_CATCH_UP && start >= nextTick && sim.advance(); ran += 1) {
      sim.refresh();
      sendSnapshot(sim, performance.now() - start);
      const alerts = sim.alerts();
      if (alerts !== undefined) send({ type: 'alerts', alerts: JSON.parse(alerts) as Alert[] });
      nextTick += tickLength;
    }
    sendPanel(sim);
    if (performance.now() > nextTick) nextTick = performance.now() + tickLength;
  }
  tellPlayback(sim);
  setTimeout(watch, target === undefined ? Math.max(0, nextTick - performance.now()) : 0);
}

function tellPlayback(source: Sim): void {
  const [tick, ticks] = [source.tick(), source.replay_ticks()];
  const astray = tick === ticks && target === undefined && !source.is_faithful();
  const playback = { type: 'playback', tick, ticks, seeking: target !== undefined, astray } satisfies FromWorker;
  const now = JSON.stringify(playback);
  if (now === told) return;
  told = now;
  send(playback);
}

// --- Laga bersama (§12.7): jamnya milik server, dan giliran datang lewat `Line`.

/** Lebih dari ini berarti sedang menyusul: yang digambar hanya hasil tiap putaran. */
const FAR_BEHIND = 20;
/** Sambungan dibiarkan sebentar setelah laganya selesai, supaya kabar terakhirnya sampai. */
const FAREWELL = 3000;

let online: Online | undefined;
let line: Line | undefined;
let connected = false;
let state: OnlineState | undefined;

function join(url: string, build: string, token: string): void {
  const shared = new Online(build, token);
  online = shared;
  line = new Line(url, {
    opened: () => shared.opened(),
    receive: (bytes) => {
      const event = shared.receive(bytes);
      if (event !== undefined) hear(JSON.parse(event) as OnlineEvent);
    },
    outgoing: (crowded) => shared.outgoing(crowded),
    broken: () => shared.is_broken(),
  }, (open) => {
    connected = open;
    tellStatus();
  });
}

function hear(event: OnlineEvent): void {
  if (event.type === 'gone') line?.close();
  if (event.type === 'split' && sim) {
    // Kedua sisi menyimpan laporan untuk dibandingkan (`NET-4`).
    const report = sim.save(BUILD);
    writing = writing.then(() => writeSlot(REPORT_SLOT, report)).catch((error: unknown) => console.warn(error));
  }
  send({ type: 'online', event });
}

function tellStatus(): void {
  if (!online) return;
  const changed = online.take_state();
  if (changed !== undefined) state = JSON.parse(changed) as OnlineState;
  if (!state) return;
  const behind = online.behind() > FAR_BEHIND ? Math.ceil(online.behind() / 10) * 10 : 0;
  const status = { type: 'status', state, connected, ready: online.is_ready(), behind } satisfies FromWorker;
  const now = JSON.stringify(status);
  if (now === told) return;
  told = now;
  send(status);
}

/** Mengirim perintah yang baru diberikan, tanpa menunggu putaran berikutnya. */
function forward(): void {
  if (!online) return;
  sim?.forward(online);
  line?.flush();
}

function follow(): void {
  if (!sim || !online) return;
  const start = performance.now();
  let ran = 0;
  while (performance.now() - start < SLICE && sim.follow(online, performance.now())) {
    ran += 1;
    const alerts = online.behind() < FAR_BEHIND ? sim.alerts() : undefined;
    if (alerts !== undefined) send({ type: 'alerts', alerts: JSON.parse(alerts) as Alert[] });
  }
  if (ran > 0) {
    sim.refresh();
    sendSnapshot(sim, (performance.now() - start) / ran);
    sendPanel(sim);
    // Kalau sedang putus, disambung dulu: yang lain menunggu kabar bahwa laganya juga selesai di sini.
    if (sim.is_over() && connected) {
      line?.retire();
      setTimeout(() => line?.close(), FAREWELL);
    }
  }
  tellStatus();
  forward();
  setTimeout(follow, Math.min(20, Math.max(0, online.wait(performance.now()))));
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
      begin(Sim.resume(BUILD, new Uint8Array(data), views(packs), new Uint8Array(file)), speed);
      break;
    }
    case 'replay':
      present(Sim.replay(BUILD, new Uint8Array(message.data), views(message.packs), new Uint8Array(message.file)));
      nextTick = performance.now() + tickLength;
      watch();
      break;
    case 'seek':
      sim?.approach(message.tick);
      target = message.tick;
      break;
    case 'speed':
      tickLength = 100 / Math.max(1, message.speed);
      nextTick = performance.now() + tickLength;
      break;
    case 'watch':
      if (!sim) break;
      sim.watch_as(message.player ?? undefined);
      sendSnapshot(sim, 0);
      sendPanel(sim);
      break;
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
      if (online) online.pause(message.paused);
      else paused = message.paused;
      break;
    case 'resign':
      sim?.resign();
      break;
    case 'join':
      join(message.url, message.build, message.token);
      break;
    case 'packs':
      if (!online || sim) break;
      present(Sim.join(online, new Uint8Array(message.data), views(message.packs)));
      follow();
      break;
    case 'skip':
      online?.skip();
      break;
    case 'leave':
      online?.leave();
      line?.flush();
      line?.close();
      break;
    case 'signal':
      online?.signal(message.team, new Int32Array(message.at ?? []), message.say);
      break;
    case 'recycle':
      if (spare.length < 4) spare.push(message.buffer);
      break;
    case 'verifyReplays':
      send({ type: 'replays', results: verify(message.data, message.replays) });
      break;
  }
  forward();
}

port.onmessage = (event) => {
  handle(event.data).catch((error: unknown) => send({ type: 'failed', message: String(error) }));
};
