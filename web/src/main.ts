import './style.css';
import type { FromWorker, ReplayResult, ToWorker } from './generated/messages';
import dataUrl from './generated/pkg/core.bin?url';
import init, { Client, create_gpu } from './generated/pkg/kala_client/kala_client.js';
import { Hud } from './hud';
import { attachInput } from './input';

const MAX_PIXEL_RATIO = 2;
const GPU_ATTEMPTS = 3;

const query = new URLSearchParams(location.search);

function setting(name: string, fallback: number, max: number): number {
  const value = Number.parseInt(query.get(name) ?? '', 10);
  return Number.isFinite(value) ? Math.min(Math.max(value, 1), max) : fallback;
}

/** Permainan yang sedang berjalan. Mode ukur memakainya lewat antarmuka ini. */
export interface Game {
  readonly client: Client;
  readonly data: ArrayBuffer;
  canvas(): HTMLCanvasElement;
  order(x: number, y: number): void;
  verifyReplays(replays: ArrayBuffer[]): Promise<ReplayResult[]>;
  /** Dipanggil setelah tiap frame dengan lama frame dan lama menggambar, dalam milidetik. */
  onFrame: ((frameMs: number, drawMs: number) => void) | undefined;
  onTick: ((tickMs: number) => void) | undefined;
}

async function start(hud: Hud): Promise<void> {
  hud.setNotice('loading');
  const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
  const send = (message: ToWorker, transfer: Transferable[] = []): void => worker.postMessage(message, transfer);
  const [response] = await Promise.all([fetch(dataUrl), init()]);
  if (!response.ok) throw new Error(`data permainan: HTTP ${response.status}`);
  const data = await response.arrayBuffer();

  let game: Game | undefined;
  let tickMs = 0;
  let replaysDone: ((results: ReplayResult[]) => void) | undefined;

  const started = new Promise<Client>((resolve, reject) => {
    let client: Client | undefined;
    worker.onerror = (event) => reject(new Error(event.message || 'worker gagal dimuat'));
    worker.onmessage = ({ data: message }: MessageEvent<FromWorker>) => {
      switch (message.type) {
        case 'map':
          client = new Client(message.size, new Uint8Array(message.blocked));
          break;
        case 'snapshot':
          if (!client) break;
          client.receive(new Uint8Array(message.buffer), performance.now());
          send({ type: 'recycle', buffer: message.buffer }, [message.buffer]);
          tickMs += (message.tick_ms - tickMs) * 0.1;
          game?.onTick?.(message.tick_ms);
          resolve(client);
          break;
        case 'replays':
          replaysDone?.(message.results);
          break;
        case 'failed':
          console.error(message.message);
          reject(new Error(message.message));
          break;
      }
    };
  });
  const copy = data.slice(0);
  const units = setting('units', 1000, 6400);
  const world = { seed: setting('seed', 2026, 2 ** 31), map_size: setting('map', 256, 256), units };
  send({ type: 'start', data: copy, ...world }, [copy]);
  const client = await started;

  let canvas = await prepareGpu(hud, client);
  hud.setNotice(undefined);

  const order = (x: number, y: number): void => {
    const bytes = client.move_order(x, y, performance.now());
    if (!bytes) return;
    hud.dismissHint();
    const buffer = bytes.slice().buffer;
    send({ type: 'command', bytes: buffer }, [buffer]);
  };
  const running: Game = {
    client,
    data,
    order,
    canvas: () => canvas,
    verifyReplays: (replays) =>
      new Promise((resolve) => {
        replaysDone = resolve;
        send({ type: 'verifyReplays', data: data.slice(0), replays }, replays);
      }),
    onFrame: undefined,
    onTick: undefined,
  };
  game = running;
  const moveCamera = attachInput(hud.world, {
    pan: (dx, dy) => client.pan(dx, dy),
    zoom: (factor, x, y) => client.zoom(factor, x, y),
    order,
  });

  new ResizeObserver(() => fit(hud.world, canvas, client)).observe(hud.world);

  let previous = performance.now();
  let frames = 0;
  let counted = previous;
  let restoring = false;
  const frame = (now: number): void => {
    const elapsed = Math.max(0, now - previous);
    previous = now;
    moveCamera(Math.min(elapsed, 100) / 1000);
    const before = performance.now();
    client.draw(before);
    running.onFrame?.(elapsed, performance.now() - before);
    frames += 1;
    if (now - counted >= 500) {
      const fps = (frames * 1000) / (now - counted);
      hud.show({ fps, tickMs, units: client.unit_count(), backend: client.backend() });
      frames = 0;
      counted = now;
    }
    if (client.needs_gpu() && !restoring) {
      // Simulasi tetap berjalan di worker selama tampilan dibuat ulang (`TEK-16`).
      restoring = true;
      hud.setNotice('gpu-restoring');
      prepareGpu(hud, client)
        .then((next) => {
          canvas = next;
          hud.setNotice(undefined);
          restoring = false;
        })
        .catch((error: unknown) => {
          console.error(error);
          hud.setNotice('error-gpu');
        });
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);

  if (import.meta.env.DEV && query.has('report')) {
    const { report } = await import('./report');
    await report(running, query.get('report') || 'tanpa-nama');
  }
}

/** Kanvas yang GPU-nya hilang tidak bisa dipakai lagi, jadi selalu mulai dari kanvas baru. */
async function prepareGpu(hud: Hud, client: Client): Promise<HTMLCanvasElement> {
  let failure: unknown;
  for (let attempt = 0; attempt < GPU_ATTEMPTS; attempt += 1) {
    if (attempt > 0) await new Promise((resolve) => setTimeout(resolve, 500 * attempt));
    const canvas = document.createElement('canvas');
    hud.world.replaceChildren(canvas);
    fit(hud.world, canvas, client);
    try {
      client.attach(await create_gpu(canvas, query.has('gl')));
      canvas.addEventListener('webglcontextlost', () => client.lose_gpu(), { once: true });
      return canvas;
    } catch (error) {
      failure = error;
    }
  }
  throw new GpuUnavailable(String(failure));
}

class GpuUnavailable extends Error {}

function fit(world: HTMLElement, canvas: HTMLCanvasElement, client: Client): void {
  const { clientWidth: width, clientHeight: height } = world;
  if (width === 0 || height === 0) return;
  const ratio = Math.min(devicePixelRatio, MAX_PIXEL_RATIO);
  canvas.width = Math.floor(width * ratio);
  canvas.height = Math.floor(height * ratio);
  client.resize(width, height, ratio);
}

const hud = new Hud();
start(hud).catch((error: unknown) => {
  console.error(error);
  hud.setNotice(error instanceof GpuUnavailable ? 'error-gpu' : 'error-start');
});
