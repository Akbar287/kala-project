// Sambungan ke ruang tunggu (§8.2), tanpa halaman: membuat ruang, masuk lewat tautan, dan kembali ke kursi.
import type { Ask, Refusal, RoomView, Tell } from './generated/lobby';

/** Kursi terakhir di browser ini. Dengan kuncinya, pemain kembali ke laga setelah halamannya tertutup (`NET-5`). */
const SEAT_KEY = 'kala.room';
const RETRIES = [250, 500, 1000, 2000, 4000] as const;
/** Server yang belum pernah menjawab setelah sekian kali dicoba dianggap tidak bisa dihubungi. */
const PATIENCE = 3;
/** Proxy menutup sambungan yang diam sekitar satu menit. */
const PULSE = 25_000;

/** `unreachable` berarti servernya tidak menjawab sama sekali. */
export type Trouble = Refusal | 'unreachable';

export interface Listener {
  room(view: RoomView): void;
  refused(why: Trouble): void;
  connected(on: boolean): void;
}

interface Seat {
  code: string;
  token: string;
}

function lastSeat(): Seat | undefined {
  try {
    const [code, token] = localStorage.getItem(SEAT_KEY)?.split(':') ?? [];
    return code && token ? { code, token } : undefined;
  } catch {
    return undefined;
  }
}

function keepSeat(seat: Seat | undefined): void {
  try {
    if (seat) localStorage.setItem(SEAT_KEY, `${seat.code}:${seat.token}`);
    else localStorage.removeItem(SEAT_KEY);
  } catch {
    // Kursinya tetap dipegang sampai halaman ditutup.
  }
}

/** Tautan undangan: alamat halaman ini tanpa pilihan lain. */
export function inviteLink(page: string, code: string): string {
  const url = new URL(page);
  url.hash = '';
  url.search = `?room=${code}`;
  return url.href;
}

/** Kode ruang di alamat, kalau pemain datang lewat undangan. */
export function invitedTo(search: string): string | undefined {
  const code = new URLSearchParams(search).get('room')?.trim().toUpperCase() ?? '';
  return /^[A-Z0-9]{4,20}$/.test(code) ? code : undefined;
}

export function socketUrl(page: string, name: 'lobby' | 'match'): string {
  const url = new URL(`ws/${name}`, page);
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
  url.hash = '';
  url.search = '';
  return url.href;
}

export class RoomLine {
  private socket: WebSocket | undefined;
  private tries = 0;
  /** Pernah diterima di ruang ini, jadi putusnya hanya sementara. */
  private entered = false;
  private hello: Ask | undefined;
  private retry: ReturnType<typeof setTimeout> | undefined;
  private pulse: ReturnType<typeof setInterval> | undefined;
  private readonly url: string;
  private readonly build: string;
  private readonly listener: Listener;

  // Tanpa singkatan TypeScript di parameternya, supaya test memuat berkas ini apa adanya.
  constructor(url: string, build: string, listener: Listener) {
    [this.url, this.build, this.listener] = [url, build, listener];
  }

  /** Browser ini masih memegang kursi di ruang itu. */
  static knows(code: string): boolean {
    return lastSeat()?.code === code;
  }

  create(name: string, nation: string): void {
    this.start({ type: 'create', build: this.build, name, nation });
  }

  join(code: string, name: string, nation: string): void {
    const seat = lastSeat();
    const token = seat?.code === code ? seat.token : null;
    this.start({ type: 'join', build: this.build, room: code, name, nation, token });
  }

  ask(ask: Ask): void {
    if (this.socket?.readyState === WebSocket.OPEN) this.socket.send(JSON.stringify(ask));
  }

  /** Keluar dari ruang dan melepas kursinya. */
  leave(): void {
    this.ask({ type: 'leave' });
    keepSeat(undefined);
    this.close();
  }

  close(): void {
    const { socket } = this;
    [this.socket, this.hello, this.entered] = [undefined, undefined, false];
    clearTimeout(this.retry);
    clearInterval(this.pulse);
    socket?.close();
  }

  private start(hello: Ask): void {
    this.close();
    this.tries = 0;
    this.hello = hello;
    this.pulse = setInterval(() => this.ask({ type: 'pulse' }), PULSE);
    this.open();
  }

  private open(): void {
    const socket = new WebSocket(this.url);
    this.socket = socket;
    const current = (): boolean => this.socket === socket;
    socket.onopen = () => {
      if (current() && this.hello) this.ask(this.hello);
    };
    socket.onmessage = ({ data }: MessageEvent<string>) => {
      if (current()) this.hear(JSON.parse(data) as Tell);
    };
    socket.onclose = () => {
      if (current()) this.drop();
    };
  }

  private hear(tell: Tell): void {
    if (tell.type === 'refused') {
      // Yang pindah ke tab lain tetap memegang kursinya di sana.
      if (tell.why === 'no-room' || tell.why === 'kicked') keepSeat(undefined);
      this.close();
      this.listener.refused(tell.why);
    } else if (tell.type === 'room') {
      const { code, token } = tell.room;
      if (!this.entered || this.tries > 0) this.listener.connected(true);
      [this.entered, this.tries] = [true, 0];
      keepSeat({ code, token });
      // Kalau putus, sambungan berikutnya kembali ke kursi ini.
      this.hello = { type: 'join', build: this.build, room: code, name: '', nation: '', token };
      this.listener.room(tell.room);
    }
  }

  private drop(): void {
    this.socket = undefined;
    this.tries += 1;
    if (this.entered) {
      this.listener.connected(false);
    } else if (this.tries >= PATIENCE) {
      this.close();
      this.listener.refused('unreachable');
      return;
    }
    this.retry = setTimeout(() => this.open(), RETRIES[Math.min(this.tries, RETRIES.length) - 1] ?? 0);
  }
}
