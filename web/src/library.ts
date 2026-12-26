// Pustaka: sejarah dan sumber tiap item khas (`UI-7`), dan garis sejarah bangsanya (`BGS-18`).
import type { LibraryItem, NationPage } from './generated/messages';
import { type Art, nation_page } from './generated/pkg/kala_client/kala_client.js';
import { button, make } from './dom';
import { about, attribute, hasText, text } from './i18n';
import { Icons } from './icons';
import { nationKey, origin } from './nations';
import { loadArt, loadPacks, loadTexts, type NationChoice } from './packs';

interface Assets {
  data: ArrayBuffer;
  art: Art;
  nations: readonly NationChoice[];
}

export class Library {
  private readonly sheet = make('dialog', 'sheet wide library');
  private readonly icons = new Icons(this.sheet);
  private readonly pages = new Map<string, NationPage>();
  private shown = '';
  /** Naik tiap kali halaman berganti, supaya yang terlambat dimuat tidak menimpa yang baru. */
  private turn = 0;

  constructor(
    private readonly assets: Assets,
    /** Kunci teks semua zaman, urut dari zaman 1. */
    private readonly ages: readonly string[],
  ) {
    document.body.append(this.sheet);
  }

  open(code: string): void {
    if (!this.sheet.open) this.sheet.showModal();
    void this.show(code || (this.assets.nations[0]?.code ?? ''));
  }

  translate(): void {
    if (this.sheet.open) void this.show(this.shown);
  }

  private async show(code: string): Promise<void> {
    this.turn += 1;
    const { turn } = this;
    this.shown = code;
    this.draw(make('p', 'status', text('loading')));
    try {
      const [[pack], art] = await Promise.all([
        loadPacks([code]), loadArt(this.assets.art, [code], this.assets.nations), loadTexts([code]),
      ]);
      if (turn !== this.turn || !pack) return art.free();
      const kit = this.assets.nations.find((nation) => nation.code === code)?.kit;
      this.icons.age = this.ages.length;
      await this.icons.use(art, 0, kit);
      art.free();
      if (turn !== this.turn) return;
      const page = this.pages.get(code)
        ?? (JSON.parse(nation_page(new Uint8Array(this.assets.data), new Uint8Array(pack))) as NationPage);
      this.pages.set(code, page);
      this.draw(...this.write(page));
    } catch (error) {
      console.error(error);
      if (turn === this.turn) this.draw(make('p', 'status problem', text('library-failed')));
    }
  }

  private draw(...body: HTMLElement[]): void {
    const tabs = this.assets.nations.map(({ code }) => {
      const tab = button('option', () => void this.show(code), text(nationKey(code)));
      tab.setAttribute('aria-current', String(code === this.shown));
      return tab;
    });
    const page = make('article', 'page', ...body);
    this.sheet.replaceChildren(
      make('header', 'foot', make('h2', '', text('library-title')), button('plain', () => this.sheet.close(), text('library-close'))),
      make('div', 'shelf', make('nav', 'options', ...tabs), page),
    );
    page.scrollTop = 0;
  }

  private write(page: NationPage): HTMLElement[] {
    const { code } = page;
    const key = nationKey(code);
    const body = [
      make('h3', 'name', text(key)),
      make('small', 'tags', [...page.styles, page.region].map((tag) => text(tag)).join(' · ')),
      make('p', '', about(key)),
    ];
    if (hasText(`extras-${code}`)) body.push(make('p', '', text(`extras-${code}`)));
    if (hasText(`history-${code}-1`)) {
      const line = this.ages.map((age, index) =>
        make('div', '', make('dt', '', text(age)), make('dd', '', text(`history-${code}-${index + 1}`))));
      body.push(make('h4', '', text('library-history')), make('dl', 'timeline', ...line));
    }
    for (const group of new Set(page.items.map((item) => item.group))) {
      body.push(make('h4', '', text(group)));
      body.push(...page.items.filter((item) => item.group === group).map((item) => this.entry(item)));
    }
    if (hasText(`heritage-${code}`)) {
      body.push(make('h4', '', text('library-heritage')), make('p', '', text(`heritage-${code}`)));
    }
    return body;
  }

  private entry(item: LibraryItem): HTMLElement {
    const [from, to] = item.ages.map((age) => text(this.ages[age - 1] ?? ''));
    const last = item.ages[1] === this.ages.length;
    const span = from === to ? from : text(last ? 'library-since' : 'library-between', { from: from ?? '', to: to ?? '' });
    const kind = item.replaces ? text('library-replaces', { item: text(item.kind) }) : text(item.kind);
    const body = make(
      'div', 'details',
      make('h5', '', text(item.id)),
      make('small', 'tags', [kind, span].filter((part) => part).join(' · ')),
      ...origin(item.id),
      make('p', 'effect', about(item.id)),
      make('p', '', attribute(item.id, 'story')),
    );
    if (item.fiction) body.append(make('p', 'note', text('library-fiction')));
    if (item.draft) body.append(make('p', 'note', text('library-draft')));
    const links = item.sources.map((source) => {
      const link = make('a', '', new URL(source).hostname.replace(/^www\./, ''));
      link.href = source;
      link.target = '_blank';
      link.rel = 'noopener noreferrer';
      return make('li', '', link);
    });
    if (links.length > 0) {
      body.append(make('details', 'sources', make('summary', '', text('library-sources', { count: links.length })), make('ul', '', ...links)));
    }
    return make('section', 'entry', this.icons.create(item.id, 'portrait'), body);
  }
}
