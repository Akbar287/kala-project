// Kabar laga bersama di atas layar: siapa yang ditunggu, dan mengapa laganya berhenti (§12.7).
import { button, make, write } from './dom';
import { text } from './i18n';
import { playerName } from './players';
import type { Status } from './session';

export class Together {
  readonly root = make('section', 'panel together');
  private readonly title = make('strong');
  private readonly about = make('p', 'muted');
  private readonly bar = make('progress');
  private readonly act: HTMLButtonElement;
  private status: Status | undefined;
  /** Giliran yang harus dikejar saat baru kembali, untuk batang kemajuannya. */
  private distance = 0;

  constructor(private readonly actions: { resume(): void; skip(): void }) {
    this.act = button('primary', () => {
      if (this.status?.state.paused != null) this.actions.resume();
      else this.actions.skip();
    });
    const words = make('div', '', this.title, this.about);
    words.setAttribute('role', 'status');
    this.root.append(words, this.bar, this.act);
    this.show(undefined);
  }

  show(status: Status | undefined): void {
    this.status = status;
    const lines = status && this.describe(status);
    this.root.hidden = !lines;
    if (!lines) return;
    const [title, about = '', act = ''] = lines;
    write(this.title, title);
    write(this.about, about);
    write(this.act, act);
    this.about.hidden = about === '';
    this.act.hidden = act === '';
    this.distance = status.behind > 0 ? Math.max(this.distance, status.behind) : 0;
    this.bar.hidden = status.behind === 0 || !status.connected;
    this.bar.value = this.distance > 0 ? 1 - status.behind / this.distance : 0;
    this.bar.setAttribute('aria-label', title);
  }

  /** Judul, penjelasan, dan tulisan tombolnya. Kosong kalau laganya berjalan biasa. */
  private describe({ state, connected, ready, behind }: Status): [string, string?, string?] | undefined {
    if (!connected) return [text('together-lost'), text('together-lost-about')];
    if (!ready) return [text('together-loading')];
    if (behind > 0) return [text('together-behind')];
    if (state.mending) return [text('together-mending')];
    if (state.paused !== null) {
      return [text('together-paused', { player: playerName(state.paused) }), text('together-paused-about'), text('pause-resume')];
    }
    const [votes, needed] = state.skips;
    const skip = text('together-skip', { votes, needed });
    if (state.waiting.length > 0) {
      const names = state.waiting.map(([player = 0]) => playerName(player)).join(', ');
      const seconds = Math.min(...state.waiting.map(([, left = 0]) => left));
      return [text('together-waiting', { player: names }), text('together-waiting-about', { seconds }), skip];
    }
    if (state.slow !== null) {
      return [text('together-slow', { player: playerName(state.slow) }), text('together-slow-about'), skip];
    }
    return undefined;
  }

  translate(): void {
    this.show(this.status);
  }
}
