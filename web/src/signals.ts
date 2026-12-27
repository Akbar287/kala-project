// Ping dan pesan siap pakai di laga bersama (`UI-8`). Tidak ada kolom untuk mengetik bebas.
import { button, make } from './dom';
import type { RecordInfo } from './generated/messages';
import { text } from './i18n';
import { playerName } from './players';

export interface Saying {
  readonly key: string;
  /** Menunjuk satu tempat di peta. */
  readonly aims: boolean;
}

/** Nomornya dikirim lewat jaringan. Yang pertama hanya menunjuk. */
export const SAYINGS: readonly Saying[] = [
  { key: 'say-look', aims: true },
  { key: 'say-attack', aims: true },
  { key: 'say-help', aims: true },
  { key: 'say-tribute', aims: false },
  { key: 'say-wait', aims: false },
  { key: 'say-ready', aims: false },
  { key: 'say-hello', aims: false },
  { key: 'say-thanks', aims: false },
  { key: 'say-played', aims: false },
];

/** Batas yang sama dengan server: sekian pesan tiap sekian milidetik. */
const [BURST, WINDOW] = [4, 8000];

/** Menahan pesan yang akan dibuang server, supaya pengirim tidak mengira pesannya sampai. */
export class Pace {
  private sent: number[] = [];

  take(now: number): boolean {
    this.sent = this.sent.filter((at) => now - at < WINDOW);
    if (this.sent.length >= BURST) return false;
    this.sent.push(now);
    return true;
  }
}

/** Panel pesan di bawah tombol "Pesan". */
export class Signals {
  readonly root = make('section', 'panel signals');
  readonly opener = button('small', () => this.toggle());
  /** Hanya untuk rekan satu tim. */
  toTeam = false;
  private readonly muted = new Set<number>();
  private pace = new Pace();
  private info: RecordInfo | undefined;

  constructor(private readonly send: (say: number) => void) {
    this.reset(undefined);
  }

  /** Laga baru. Tanpa orang lain, tombolnya tidak ada. */
  reset(info: RecordInfo | undefined): void {
    this.info = info;
    this.muted.clear();
    this.pace = new Pace();
    this.toTeam = this.mates.length > 0;
    this.opener.hidden = this.others.length === 0;
    this.close();
  }

  /** Orang lain di laga ini, tanpa bot. */
  private get others(): number[] {
    const { levels = [], player } = this.info ?? {};
    return levels.flatMap((level, index) => (level === '' && index !== player ? [index] : []));
  }

  private get mates(): number[] {
    const { teams = [], player = 0 } = this.info ?? {};
    return this.others.filter((index) => (teams[player] ?? 0) !== 0 && teams[index] === teams[player]);
  }

  get isOpen(): boolean {
    return !this.root.hidden;
  }

  isMuted(player: number): boolean {
    return this.muted.has(player);
  }

  maySend(): boolean {
    return this.pace.take(performance.now());
  }

  toggle(): void {
    if (this.opener.hidden) return;
    this.root.hidden = this.isOpen;
    this.translate();
  }

  close(): void {
    this.root.hidden = true;
    this.translate();
  }

  /** Mengirim pesan nomor sekian di panel, mulai dari 0. */
  choose(say: number): void {
    if (!SAYINGS[say]) return;
    this.close();
    this.send(say);
  }

  translate(): void {
    this.opener.textContent = text('signals-open');
    this.opener.setAttribute('aria-expanded', String(this.isOpen));
    if (this.isOpen) this.draw();
  }

  private draw(): void {
    const chip = (label: string, pressed: boolean, run: () => void): HTMLButtonElement => {
      const element = button('option', () => {
        run();
        this.draw();
      }, label);
      element.setAttribute('aria-pressed', String(pressed));
      return element;
    };
    const audience = [true, false].map((team) =>
      chip(text(team ? 'signals-team' : 'signals-all'), this.toTeam === team, () => {
        this.toTeam = team;
      }));
    const sayings = SAYINGS.map(({ key }, say) => {
      const element = button('option', () => this.choose(say), make('kbd', '', String(say + 1)), text(key));
      return element;
    });
    const mutes = this.others.map((player) =>
      chip(playerName(player), this.muted.has(player), () => {
        if (!this.muted.delete(player)) this.muted.add(player);
      }));
    const field = (title: string, className: string, ...children: Node[]): HTMLElement =>
      make('fieldset', 'field', make('legend', '', text(title)), make('div', className, ...children));
    this.root.replaceChildren(
      ...(this.mates.length > 0 ? [field('signals-to', 'options', ...audience)] : []),
      field('signals-say', 'sayings', ...sayings),
      field('signals-mute', 'options chips', ...mutes),
    );
  }
}
