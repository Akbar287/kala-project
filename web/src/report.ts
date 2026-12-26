// Mode ukur `?report=<nama>`. Hanya dimuat di server pengembang, tidak ikut ke rilis.
// `&seconds=<n>` memendekkan pengukuran untuk percobaan. Angka resmi memakai 20 detik.
import type { App } from './main';
import wholeUrl from './generated/pkg/whole.bin?url';
import type { Session } from './session';

const MEASURE_MS = Number(new URLSearchParams(location.search).get('seconds') ?? 20) * 1000;
const ORDER_EVERY_MS = MEASURE_MS / 5;
const replayUrls = import.meta.glob<string>('./generated/pkg/replays/*.bin', {
  query: '?url',
  import: 'default',
  eager: true,
});

const wait = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

function summary(values: number[]): { average: number; p99: number; worst: number } {
  const sorted = [...values].sort((a, b) => a - b);
  const pick = (share: number): number => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0;
  const average = values.reduce((sum, value) => sum + value, 0) / Math.max(values.length, 1);
  const round = (value: number): number => Math.round(value * 100) / 100;
  return { average: round(average), p99: round(pick(0.99)), worst: round(pick(1)) };
}

/** Gambar kanvas harus diambil di frame yang sama dengan saat menggambar, sebelum buffernya dilepas. */
function screenshot(app: App, session: Session): Promise<string> {
  return new Promise((resolve) => {
    const previous = app.onFrame;
    app.onFrame = (frameMs, drawMs) => {
      app.onFrame = previous;
      previous?.(frameMs, drawMs);
      resolve(session.canvas.toDataURL('image/png'));
    };
  });
}

async function recovers({ client }: Session): Promise<boolean> {
  client.lose_gpu();
  if (!client.needs_gpu()) return false;
  for (let waited = 0; waited < 10_000 && client.needs_gpu(); waited += 100) await wait(100);
  // Tunggu satu frame sungguhan dari GPU baru, bukan waktu tetap.
  for (let waited = 0; waited < 5_000 && client.draw_calls() === 0; waited += 100) await wait(100);
  return !client.needs_gpu() && client.draw_calls() > 0;
}

/** Semua tentara sendiri bergerak ke satu titik layar. */
function march(session: Session, x: number, y: number): void {
  const { client } = session;
  const [gx, gy] = client.ground(x, y) ?? [];
  if (gx === undefined || gy === undefined) return;
  session.select([...client.army()]);
  session.point('smart', gx, gy);
}

export async function report(app: App, label: string): Promise<void> {
  const { session } = app;
  if (!session) throw new Error('pertandingan untuk diukur tidak berjalan');
  const { client } = session;
  // Browser menahan gambar di jendela yang tertutup, jadi pengukuran seperti itu tidak sah.
  let hidden = document.hidden;
  document.addEventListener('visibilitychange', () => {
    hidden ||= document.hidden;
  });
  await wait(1_000);
  // Menjauh sampai semua unit terlihat, jadi yang diukur adalah beban penuh.
  client.zoom(1.7, innerWidth / 2, innerHeight / 2);
  const startHash = client.state_hash();
  const frames: number[] = [];
  const draws: number[] = [];
  const ticks: number[] = [];
  session.onTick = (tickMs) => ticks.push(tickMs);
  app.onFrame = (frameMs, drawMs) => {
    frames.push(frameMs);
    draws.push(drawMs);
  };
  const targets = [[0.82, 0.3], [0.2, 0.72], [0.75, 0.8], [0.25, 0.25], [0.5, 0.5]] as const;
  const started = performance.now();
  let picture = '';
  for (const [index, [x, y]] of targets.entries()) {
    march(session, innerWidth * x, innerHeight * y);
    await wait(started + (index + 1) * ORDER_EVERY_MS - performance.now() - ORDER_EVERY_MS / 4);
    if (index === 0) picture = await screenshot(app, session);
    await wait(started + (index + 1) * ORDER_EVERY_MS - performance.now());
  }
  const measured = performance.now() - started;
  app.onFrame = undefined;
  session.onTick = undefined;
  const movedHash = client.state_hash();

  const load = async (url: string): Promise<ArrayBuffer> => (await fetch(url)).arrayBuffer();
  const [whole, ...replays] = await Promise.all([wholeUrl, ...Object.values(replayUrls)].map(load));
  if (!whole) throw new Error('data replay tidak ada');
  const replayResults = await session.verifyReplays(whole, replays);
  const backend = client.backend();
  const result = {
    label,
    userAgent: navigator.userAgent,
    backend,
    viewport: `${innerWidth}x${innerHeight}@${devicePixelRatio}`,
    units: client.unit_count(),
    seconds: Math.round(measured / 100) / 10,
    expectedSeconds: MEASURE_MS / 1000,
    hiddenDuringRun: hidden,
    fps: Math.round((frames.length * 10_000) / measured) / 10,
    frameMs: summary(frames),
    drawMs: summary(draws),
    tickMs: summary(ticks),
    ticks: ticks.length,
    drawCalls: client.draw_calls(),
    stateChanged: startHash !== movedHash,
    replays: replayResults,
    gpuRecovered: await recovers(session),
    backendAfterRecovery: client.backend(),
    screenshot: picture,
  };
  const response = await fetch('/__report', { method: 'POST', body: JSON.stringify(result) });
  document.title = response.ok ? 'Kala: laporan terkirim' : 'Kala: laporan gagal';
}
