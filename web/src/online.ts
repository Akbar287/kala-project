// Sambungan ke server selama laga bersama (`NET-6`): membuka, menyambung ulang, dan mengantar byte-nya.
// Isinya urusan `Online` di Wasm. Dipakai worker, dan pemain uji di `web/scripts/net.mjs`.

export interface Talker {
  /** Sambungan baru terbuka. */
  opened(): void;
  receive(bytes: Uint8Array): void;
  /** Pesan berikutnya untuk dikirim. Yang besar menunggu selama antreannya `crowded`. */
  outgoing(crowded: boolean): Uint8Array | undefined;
  /** Pesannya tidak nyambung lagi, jadi sambungannya harus dibuka ulang. */
  broken(): boolean;
}

/** Server menyapa tiap 2 detik. Yang diam selama ini berarti putus tanpa pamit. */
const SILENCE = 8000;
/** Jeda sebelum mencoba lagi, makin lama makin jarang. */
const RETRIES = [250, 500, 1000, 2000, 4000] as const;
const CROWDED = 64 * 1024;

export class Line {
  private socket: WebSocket | undefined;
  private tries = 0;
  private heard = 0;
  private closed = false;
  private retry: ReturnType<typeof setTimeout> | undefined;
  private readonly watch: ReturnType<typeof setInterval>;
  private readonly url: string;
  private readonly talker: Talker;
  private readonly onChange: (connected: boolean) => void;

  // Tanpa singkatan TypeScript di parameternya, supaya Node bisa memuat berkas ini apa adanya.
  constructor(url: string, talker: Talker, onChange: (connected: boolean) => void) {
    [this.url, this.talker, this.onChange] = [url, talker, onChange];
    this.watch = setInterval(() => {
      if (this.socket && performance.now() - this.heard > SILENCE) this.drop();
    }, 1000);
    this.open();
  }

  private open(): void {
    const socket = new WebSocket(this.url);
    socket.binaryType = 'arraybuffer';
    this.socket = socket;
    this.heard = performance.now();
    // Kabar dari sambungan lama diabaikan setelah ada penggantinya.
    const current = (): boolean => this.socket === socket;
    socket.onopen = () => {
      if (!current()) return;
      this.heard = performance.now();
      this.talker.opened();
      this.flush();
    };
    socket.onmessage = ({ data }: MessageEvent<ArrayBuffer>) => {
      if (!current()) return;
      this.tries = 0;
      this.heard = performance.now();
      this.talker.receive(new Uint8Array(data));
      this.onChange(true);
      this.flush();
    };
    socket.onclose = () => {
      if (current()) this.drop();
    };
  }

  /** Mengirim semua yang mengantre. Dipanggil setelah tiap kejadian yang bisa menambah pesan. */
  flush(): void {
    const { socket } = this;
    if (socket?.readyState !== WebSocket.OPEN) return;
    if (this.talker.broken()) {
      this.drop();
      return;
    }
    for (;;) {
      const bytes = this.talker.outgoing(socket.bufferedAmount > CROWDED);
      if (bytes === undefined) return;
      socket.send(bytes as Uint8Array<ArrayBuffer>);
    }
  }

  private drop(): void {
    const { socket } = this;
    this.socket = undefined;
    socket?.close();
    if (this.closed) return;
    this.onChange(false);
    const wait = RETRIES[Math.min(this.tries, RETRIES.length - 1)] ?? 0;
    this.tries += 1;
    clearTimeout(this.retry);
    this.retry = setTimeout(() => this.open(), wait);
  }

  /** Tidak perlu disambung lagi kalau putus. */
  retire(): void {
    this.closed = true;
  }

  /** Selesai. Pesan yang sudah mengantre masih dikirim browser. */
  close(): void {
    this.closed = true;
    clearInterval(this.watch);
    clearTimeout(this.retry);
    this.drop();
  }
}
