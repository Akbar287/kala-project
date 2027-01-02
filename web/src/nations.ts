// Memilih bangsa untuk satu kursi: pencarian nama, saringan wilayah, dan saringan gaya main (`BGS-2`).
import { byName, GENERAL, matching, RANDOM } from './choose';
import { button, make } from './dom';
import { about, attribute, language, text, textIn } from './i18n';
import type { NationChoice } from './packs';

/** Kunci teks nama satu pilihan. */
export function nationKey(code: string): string {
  if (code === RANDOM) return 'nations-random';
  return code === GENERAL ? 'nations-general' : `nation-${code}`;
}

/** Urut menurut nama dalam bahasa yang dipakai. */
export const sorted = (nations: readonly NationChoice[]): NationChoice[] =>
  byName(nations, (code) => text(nationKey(code)), language());

/** Semua nama satu bangsa, supaya bisa dicari dalam bahasa mana pun. */
export const namesOf = (code: string): string[] => [textIn('id', nationKey(code)), textIn('en', nationKey(code))];

/** Nama asli, arti, dan cara baca satu item (`UI-6`). Kosong untuk benda umum. */
export function origin(key: string): HTMLElement[] {
  const [native, meaning, say] = ['native', 'meaning', 'say'].map((name) => attribute(key, name));
  const lines: HTMLElement[] = [];
  if (native && native !== text(key)) lines.push(make('p', 'native', native));
  if (meaning) lines.push(make('p', 'muted', text('item-meaning', { value: meaning })));
  if (say) lines.push(make('p', 'muted', text('item-say', { value: say })));
  return lines;
}

export class NationPicker {
  private readonly sheet = make('dialog', 'sheet wide picker');
  private search = '';
  private region = '';
  private style = '';
  private redraw: (() => void) | undefined;

  constructor(
    private readonly nations: readonly NationChoice[],
    private readonly read: (code: string) => void,
  ) {
    document.body.append(this.sheet);
    this.sheet.addEventListener('close', () => {
      this.redraw = undefined;
    });
  }

  translate(): void {
    this.redraw?.();
  }

  open(seat: string, chosen: string, pick: (code: string) => void): void {
    this.redraw = () => this.draw(seat, chosen, (code) => {
      this.sheet.close();
      pick(code);
    });
    this.redraw();
    if (!this.sheet.open) this.sheet.showModal();
    this.sheet.querySelector('input')?.focus({ preventScroll: true });
  }

  private draw(seat: string, chosen: string, pick: (code: string) => void): void {
    const list = make('div', 'nations');
    const search = make('input', 'search');
    search.type = 'search';
    search.value = this.search;
    search.placeholder = text('nations-search');
    search.setAttribute('aria-label', text('nations-search'));

    const card = (code: string, tags: readonly string[]): HTMLElement => {
      const key = nationKey(code);
      const element = button(
        'option tall', () => pick(code), make('strong', '', text(key)), make('span', '', about(key)),
      );
      if (tags.length > 0) element.append(make('small', 'tags', tags.map((tag) => text(tag)).join(' · ')));
      element.setAttribute('aria-pressed', String(code === chosen));
      const row = make('div', 'nation', element);
      if (code !== RANDOM && code !== GENERAL) {
        const read = button('plain', () => this.read(code), text('library-title'));
        read.setAttribute('aria-label', `${text('library-title')}: ${text(key)}`);
        row.append(read);
      }
      return row;
    };
    const show = (): void => {
      const found = matching(sorted(this.nations), namesOf, this.search, this.region, this.style);
      const filtered = this.search.trim() !== '' || this.region !== '' || this.style !== '';
      const cards = found.map(({ code, region, styles }) => card(code, [region, ...styles]));
      if (!filtered) cards.unshift(card(RANDOM, []));
      if (!filtered) cards.push(card(GENERAL, []));
      list.replaceChildren(...(cards.length > 0 ? cards : [make('p', 'status', text('nations-none'))]));
    };
    const filter = (title: string, values: readonly string[], now: string, set: (value: string) => void) => {
      const field = make('div', 'options chips');
      field.setAttribute('role', 'group');
      field.setAttribute('aria-label', text(title));
      const chips = ['', ...values].map((value) => {
        const chip = button('option', () => {
          set(value);
          chips.forEach((other) => other.setAttribute('aria-pressed', String(other === chip)));
          show();
        }, text(value === '' ? title : value));
        chip.setAttribute('aria-pressed', String(value === now));
        return chip;
      });
      field.append(...chips);
      return field;
    };
    search.addEventListener('input', () => {
      this.search = search.value;
      show();
    });
    search.addEventListener('keydown', (event) => {
      // Enter memilih hasil pertama, supaya bisa dipakai tanpa mouse.
      if (event.key === 'Enter') list.querySelector<HTMLButtonElement>('.option')?.click();
    });
    const known = (values: readonly string[]): string[] => [...new Set(values)].filter((value) => value !== '');
    show();
    this.sheet.replaceChildren(
      make('h2', '', text('nations-title', { seat })),
      search,
      filter('nations-regions', known(this.nations.map((nation) => nation.region)), this.region, (value) => {
        this.region = value;
      }),
      filter('nations-styles', known(this.nations.flatMap((nation) => nation.styles)), this.style, (value) => {
        this.style = value;
      }),
      list,
      button('plain', () => this.sheet.close(), text('library-close')),
    );
  }
}
