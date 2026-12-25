// HUD sederhana M0. Hanya menampilkan angka, tidak menghitung aturan permainan (`KEP-2`).
import { language, number, setLanguage, text } from './i18n';

export interface Stats {
  fps: number;
  tickMs: number;
  units: number;
  backend: string;
}

type Notice = 'loading' | 'gpu-restoring' | 'error-gpu' | 'error-start' | undefined;

const STATS = ['stat-fps', 'stat-tick', 'stat-units', 'stat-gpu'] as const;

function element<T extends HTMLElement>(id: string, type: new () => T): T {
  const found = document.getElementById(id);
  if (found instanceof type) return found;
  throw new Error(`elemen #${id} tidak ada`);
}

export class Hud {
  readonly world = element('world', HTMLDivElement);
  private readonly bar = element('hud', HTMLElement);
  private readonly list = element('stats', HTMLDListElement);
  private readonly button = element('language', HTMLButtonElement);
  private readonly hint = element('hint', HTMLParagraphElement);
  private readonly noticeBox = element('notice', HTMLDivElement);
  private readonly touch = matchMedia('(pointer: coarse)');
  private readonly labels: HTMLElement[] = [];
  private readonly values: HTMLElement[] = [];
  private stats: Stats = { fps: 0, tickMs: 0, units: 0, backend: '' };
  private notice: Notice;
  private hintSeen = false;

  constructor() {
    for (const _ of STATS) {
      const group = document.createElement('div');
      const label = document.createElement('dt');
      const value = document.createElement('dd');
      group.append(label, value);
      this.list.append(group);
      this.labels.push(label);
      this.values.push(value);
    }
    this.button.addEventListener('click', () => {
      setLanguage(language() === 'id' ? 'en' : 'id');
      this.translate();
    });
    this.touch.addEventListener('change', () => this.translate());
    this.translate();
  }

  show(stats: Stats): void {
    this.stats = stats;
    this.bar.hidden = false;
    this.hint.hidden = this.hintSeen;
    const values = [
      text('stat-fps-value', { value: number(stats.fps) }),
      text('stat-tick-value', { value: number(stats.tickMs, 2) }),
      number(stats.units),
      stats.backend,
    ];
    values.forEach((value, index) => {
      const cell = this.values[index];
      if (cell && cell.textContent !== value) cell.textContent = value;
    });
  }

  /** Pemain sudah tahu caranya, jadi petunjuk tidak perlu menutupi layar lagi. */
  dismissHint(): void {
    this.hintSeen = true;
    this.hint.hidden = true;
  }

  setNotice(notice: Notice): void {
    this.notice = notice;
    if (!notice) {
      this.noticeBox.replaceChildren();
      return;
    }
    const heading = document.createElement('strong');
    if (!notice.startsWith('error')) {
      heading.textContent = text(notice);
      this.noticeBox.replaceChildren(heading);
      return;
    }
    heading.textContent = text('error-title');
    const detail = document.createElement('p');
    detail.textContent = text(notice);
    this.noticeBox.replaceChildren(heading, detail);
  }

  private translate(): void {
    document.documentElement.lang = language();
    STATS.forEach((key, index) => {
      const label = this.labels[index];
      if (label) label.textContent = text(key);
    });
    this.button.textContent = text('language-switch');
    this.button.setAttribute('aria-label', text('language-switch-label'));
    this.world.setAttribute('aria-label', text('world-label'));
    this.hint.textContent = text(this.touch.matches ? 'hint-touch' : 'hint-mouse');
    this.setNotice(this.notice);
    if (!this.bar.hidden) this.show(this.stats);
  }
}
