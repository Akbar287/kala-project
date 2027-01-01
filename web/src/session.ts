// Satu pertandingan: worker yang menjalankan simulasi, dan `Client` yang menggambarnya.
import type {
  Alert, FromWorker, OnlineEvent, Panel, PointMode, RecordInfo, ReplayResult, SaveTo, Setup, ToWorker,
} from './generated/messages';
import type { Playback } from './theatre';
import { type Art, Client, create_gpu } from './generated/pkg/kala_client/kala_client.js';
import { loadArt, loadPacks, type NationChoice } from './packs';

const MAX_PIXEL_RATIO = 2;
const GPU_ATTEMPTS = 3;

export interface Listener {
  receivePanel(panel: Panel): void;
  alerts(alerts: Alert[]): void;
  showGhost(kind: number, x: number, y: number, refusal: string | null): void;
}

export interface Assets {
  data: ArrayBuffer;
  /** Paket seni inti. Tiap laga menambahnya dengan rupa bangsa yang ikut. */
  art: Art;
  nations: readonly NationChoice[];
}

/** Umur worker laga bersama setelah ditinggalkan, dalam milidetik. */
const FAREWELL = 1000;

export class GpuUnavailable extends Error {}

/** Server menolak pemain ini. `message` adalah alasannya. */
export class Refused extends Error {}

/** Tanda masuk ke satu kursi di laga bersama (§12.7). */
export interface Ticket {
  url: string;
  build: string;
  token: string;
}

/** Laga baru, simpanan yang dilanjutkan (`TEK-17`), laga bersama, atau rekaman (`TEK-18`). */
export type Beginning =
  | { setup: Setup; skip: number }
  | { file: ArrayBuffer; nations: string[] }
  | { ticket: Ticket }
  | { record: ArrayBuffer; info: RecordInfo };

/** Keadaan laga bersama: siapa yang ditunggu, dan apakah perangkat ini tersambung. */
export type Status = Extract<FromWorker, { type: 'status' }>;

function lineupOf(beginning: Exclude<Beginning, { ticket: Ticket }>): readonly string[] {
  if ('file' in beginning) return beginning.nations;
  if ('record' in beginning) return beginning.info.nations;
  return 'nations' in beginning.setup ? beginning.setup.nations : [];
}

export interface SaveResult {
  done: boolean;
  file: ArrayBuffer | null;
}

export class Session {
  readonly size: number;
  /** Nomor pemain di perangkat ini. */
  readonly player: number;
  /** Titik awal kamera, dalam petak. */
  readonly focus: readonly [number, number];
  listener: Listener | undefined;
  onTick: ((tickMs: number) => void) | undefined;
  /** Simpanan otomatis yang dimulai worker sendiri sudah ditulis, atau ditolak browser. */
  onAutosave: ((done: boolean) => void) | undefined;
  private onStatus: ((status: Status) => void) | undefined;
  private onOnline: ((event: OnlineEvent) => void) | undefined;
  tickMs = 0;
  private lastStatus: Status | undefined;
  onPlayback: ((playback: Playback) => void) | undefined;
  private canvasNow: HTMLCanvasElement | undefined;
  private readonly savers = new Map<SaveTo, ((result: SaveResult) => void)[]>();
  private replaysDone: ((results: ReplayResult[]) => void) | undefined;
  private restoring = false;
  private lastPanel: Panel | undefined;
  private closed = false;

  private constructor(
    readonly client: Client,
    readonly art: Art,
    /** Bangsa tiap pemain, kosong untuk bangsa umum. */
    readonly nations: readonly string[],
    private readonly worker: Worker,
    private readonly world: HTMLElement,
    private readonly forceGl: boolean,
    map: { size: number; focus: [number, number]; player: number },
    /** Para pemain laga bersama. Kosong untuk laga di perangkat ini. */
    readonly shared: RecordInfo | undefined,
    /** Rekaman yang sedang ditonton. */
    readonly replay: RecordInfo | undefined,
  ) {
    this.player = map.player;
    this.size = map.size;
    this.focus = [map.focus[0] / 1024, map.focus[1] / 1024];
  }

  static async open(
    assets: Assets,
    beginning: Beginning,
    world: HTMLElement,
    options: { speed: number; forceGl: boolean; wanted: () => boolean },
  ): Promise<Session> {
    const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    const load = (lineup: readonly string[]): Promise<[ArrayBuffer[], Art]> =>
      Promise.all([loadPacks(lineup), loadArt(assets.art, lineup, assets.nations)]);
    // Bangsa di laga bersama baru diketahui setelah server menerima pemain ini.
    const known = 'ticket' in beginning ? undefined : lineupOf(beginning);
    const replay = 'record' in beginning ? beginning.info : undefined;
    let [packs, art] = known ? await load(known) : [[], undefined];
    const session = await new Promise<Session>((resolve, reject) => {
      let made: Session | undefined;
      let shared: RecordInfo | undefined;
      const early: FromWorker[] = [];
      const post = (message: ToWorker, transfer: Transferable[]): void => worker.postMessage(message, transfer);
      worker.onerror = (event) => reject(new Error(event.message || 'worker gagal dimuat'));
      worker.onmessage = ({ data: message }: MessageEvent<FromWorker>) => {
        if (message.type === 'failed') {
          console.error(message.message);
          reject(new Error(message.message));
        } else if (message.type === 'online' && message.event.type === 'welcome') {
          shared = message.event.info;
          load(shared.nations).then((loaded) => {
            [packs, art] = loaded;
            const [data, copies] = [assets.data.slice(0), packs.map((pack) => pack.slice(0))];
            post({ type: 'packs', data, packs: copies }, [data, ...copies]);
          }).catch(reject);
        } else if (message.type === 'online' && message.event.type === 'gone' && !made) {
          reject(new Refused(message.event.why));
        } else if (message.type === 'map' && art) {
          const { size, terrain, deposits, player, focus, nations } = message;
          const data = new Uint8Array(assets.data);
          const client = new Client(
            data, packs.map((pack) => new Uint8Array(pack)), nations, art, size, new Uint8Array(terrain),
            new Uint8Array(deposits), player,
          );
          client.look_at(focus[0] / 1024, focus[1] / 1024);
          made = new Session(client, art, nations, worker, world, options.forceGl, { size, focus, player }, shared, replay);
          early.forEach((waiting) => made?.handle(waiting));
        } else if (made) {
          made.handle(message);
          if (message.type === 'snapshot') resolve(made);
        } else {
          early.push(message);
        }
      };
      const { speed } = options;
      if ('ticket' in beginning) {
        post({ type: 'join', ...beginning.ticket }, []);
        return;
      }
      const [data, copies] = [assets.data.slice(0), packs.map((pack) => pack.slice(0))];
      if ('file' in beginning) {
        const file = beginning.file.slice(0);
        post({ type: 'resume', data, packs: copies, file, speed }, [data, file, ...copies]);
      } else if ('record' in beginning) {
        const file = beginning.record.slice(0);
        post({ type: 'replay', data, packs: copies, file }, [data, file, ...copies]);
      } else {
        post({ type: 'start', data, packs: copies, ...beginning, speed }, [data, ...copies]);
      }
    }).catch((error: unknown) => {
      worker.terminate();
      throw error;
    });
    // Kalau pemain sudah membuka laga lain, kanvas baru ini akan menutupinya.
    if (options.wanted()) await session.prepareGpu();
    return session;
  }

  get canvas(): HTMLCanvasElement {
    if (!this.canvasNow) throw new Error('kanvas belum siap');
    return this.canvasNow;
  }

  close(): void {
    this.closed = true;
    if (this.shared) {
      // Kabar perginya harus sempat terkirim, supaya yang lain tidak menunggu.
      this.worker.onmessage = null;
      this.send({ type: 'leave' });
      setTimeout(() => this.worker.terminate(), FAREWELL);
    } else {
      this.worker.terminate();
    }
    this.canvasNow?.remove();
    this.client.free();
    this.art.free();
  }

  private send(message: ToWorker, transfer: Transferable[] = []): void {
    this.worker.postMessage(message, transfer);
  }

  private handle(message: FromWorker): void {
    if (this.closed) return;
    switch (message.type) {
      case 'snapshot':
        if (message.land) {
          const [terrain, deposits] = message.land;
          this.client.restore(new Uint8Array(terrain), new Uint8Array(deposits), message.jumped);
        }
        this.client.receive(new Uint8Array(message.buffer), performance.now());
        this.send({ type: 'recycle', buffer: message.buffer }, [message.buffer]);
        this.tickMs += (message.tick_ms - this.tickMs) * 0.1;
        this.onTick?.(message.tick_ms);
        break;
      case 'panel':
        this.lastPanel = message.panel;
        this.listener?.receivePanel(message.panel);
        break;
      case 'alerts':
        this.listener?.alerts(message.alerts);
        break;
      case 'ghost':
        this.listener?.showGhost(message.kind, message.x, message.y, message.refusal);
        break;
      case 'status':
        this.lastStatus = message;
        this.onStatus?.(message);
        break;
      case 'playback':
        this.onPlayback?.(message);
        break;
      case 'online':
        this.onOnline?.(message.event);
        break;
      case 'replays':
        this.replaysDone?.(message.results);
        break;
      case 'saved': {
        const waiting = this.savers.get(message.to) ?? [];
        this.savers.delete(message.to);
        waiting.forEach((finish) => finish({ done: message.done, file: message.file }));
        if (message.to === 'auto') this.onAutosave?.(message.done);
        break;
      }
    }
  }

  listen(listener: Listener): void {
    this.listener = listener;
    if (this.lastPanel) listener.receivePanel(this.lastPanel);
  }

  /** Mengikuti keadaan laga bersama, mulai dari yang terakhir diketahui. */
  watch(onStatus: (status: Status) => void, onOnline: (event: OnlineEvent) => void): void {
    [this.onStatus, this.onOnline] = [onStatus, onOnline];
    if (this.lastStatus) onStatus(this.lastStatus);
  }

  select(ids: readonly number[]): void {
    const list = Uint32Array.from(ids);
    this.client.select(list);
    this.send({ type: 'select', ids: list.buffer }, [list.buffer]);
  }

  point(mode: PointMode, x: number, y: number, target: number | null = null, queued = false, kind = 0): void {
    this.send({ type: 'point', mode, kind, x, y, target, queued });
  }

  press(command: string): void {
    this.send({ type: 'press', command });
  }

  askGhost(kind: number, x: number, y: number): void {
    this.send({ type: 'ghost', kind, x, y });
  }

  pause(paused: boolean): void {
    this.send({ type: 'pause', paused });
  }

  /** Melompat ke tick ini di rekaman (`TEK-18`). */
  seek(tick: number): void {
    this.send({ type: 'seek', tick });
  }

  setSpeed(speed: number): void {
    this.send({ type: 'speed', speed });
  }

  /** Melihat rekaman dari kursi pemain ini, atau seluruh peta. */
  watchAs(player: number | undefined): void {
    if (player !== undefined) this.client.watch_as(player);
    this.send({ type: 'watch', player: player ?? null });
  }

  resign(): void {
    this.send({ type: 'resign' });
  }

  /** Ping atau pesan siap pakai (`UI-8`). `at` dalam satuan simulasi. */
  signal(team: boolean, at: [number, number] | null, say: number): void {
    this.send({ type: 'signal', team, at, say });
  }

  /** Tidak mau menunggu pemain yang putus lebih lama lagi (`NET-5`). */
  skip(): void {
    this.send({ type: 'skip' });
  }


  save(to: SaveTo): Promise<SaveResult> {
    return new Promise((resolve) => {
      this.savers.set(to, [...(this.savers.get(to) ?? []), resolve]);
      this.send({ type: 'save', to });
    });
  }

  /** `data` memuat semua bangsa, karena tiap replay memakai susunannya sendiri. */
  verifyReplays(data: ArrayBuffer, replays: ArrayBuffer[]): Promise<ReplayResult[]> {
    return new Promise((resolve) => {
      this.replaysDone = resolve;
      this.send({ type: 'verifyReplays', data, replays }, [data, ...replays]);
    });
  }

  /** Kanvas mengikuti ukuran elemen dunia. */
  fit(): void {
    const { clientWidth: width, clientHeight: height } = this.world;
    const canvas = this.canvasNow;
    if (!canvas || this.closed || width === 0 || height === 0) return;
    const ratio = Math.min(devicePixelRatio, MAX_PIXEL_RATIO);
    canvas.width = Math.floor(width * ratio);
    canvas.height = Math.floor(height * ratio);
    this.client.resize(width, height, ratio);
  }

  /** Kanvas yang GPU-nya hilang tidak bisa dipakai lagi, jadi selalu mulai dari kanvas baru. */
  private async prepareGpu(): Promise<void> {
    let failure: unknown;
    for (let attempt = 0; attempt < GPU_ATTEMPTS && !this.closed; attempt += 1) {
      if (attempt > 0) await new Promise((resolve) => setTimeout(resolve, 500 * attempt));
      const canvas = document.createElement('canvas');
      this.canvasNow?.remove();
      this.canvasNow = canvas;
      this.world.prepend(canvas);
      this.fit();
      try {
        const gpu = await create_gpu(canvas, this.forceGl);
        if (this.closed) return;
        this.client.attach(gpu, this.art);
        canvas.addEventListener('webglcontextlost', () => this.closed || this.client.lose_gpu(), { once: true });
        return;
      } catch (error) {
        failure = error;
      }
    }
    throw new GpuUnavailable(String(failure));
  }

  /** Simulasi tetap berjalan di worker selama tampilan dibuat ulang (`TEK-16`). */
  restoreGpu(notice: (key: 'gpu-restoring' | 'error-gpu' | undefined) => void): void {
    if (this.restoring || !this.client.needs_gpu()) return;
    this.restoring = true;
    notice('gpu-restoring');
    this.prepareGpu()
      .then(() => {
        notice(undefined);
        this.restoring = false;
      })
      .catch((error: unknown) => {
        console.error(error);
        notice('error-gpu');
      });
  }
}
