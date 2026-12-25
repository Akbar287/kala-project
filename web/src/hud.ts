// HUD pertandingan (`UI-1`). Hanya menampilkan isi `Panel` dan meneruskan tombol, tidak menghitung
// aturan permainan (`KEP-2`).
import { button, find, make, write } from './dom';
import type { Alert, Amount, Button, Panel, PointMode, Selection } from './generated/messages';
import { about, clock, number, text } from './i18n';
import type { Icons } from './icons';
import { Minimap } from './minimap';
import { describe, hideTooltip, refreshTooltip } from './tooltip';

export interface Actions {
  press(command: string): void;
  begin(mode: PointMode, key: string, build: [number, number] | null): void;
  lookAt(x: number, y: number): void;
  orderAt(x: number, y: number): void;
  selectIdle(): void;
  selectArmy(): void;
  recall(group: number): void;
  toggleQueue(): boolean;
  togglePause(): void;
  openMenu(): void;
}

export interface Stats {
  fps: number;
  tickMs: number;
  units: number;
  backend: string;
}

export interface Team {
  colour: string;
  /** Sembilan petak panji, `true` berarti putih (`UI-4`). */
  pattern: boolean[];
}

/** Lama kabar "tidak bisa dibangun di sini" terbaca. */
const REFUSAL_MS = 2500;
const SLOTS = 12;
/** Papan ketik untuk kisi 4×3, mengikuti letak tombolnya. WASD tetap untuk kamera. */
export const SLOT_KEYS = ['Q', 'E', 'R', 'T', 'F', 'G', 'H', 'J', 'Z', 'X', 'C', 'V'] as const;
/** Tombol yang judulnya cukup namanya sendiri. */
const PLAIN_VERBS = new Set(['action-open', 'action-order', 'action-stance', 'action-formation', 'action-focus', 'action-policy']);
const ALERT_MS = 9000;
const MAX_ALERTS = 4;

interface ResourceCell {
  root: HTMLElement;
  stock: HTMLElement;
  income: HTMLElement;
}

export function flag(team: Team | undefined, className = 'flag'): HTMLElement {
  const root = make('span', className);
  root.style.setProperty('--team', team?.colour ?? '#888');
  for (const white of team?.pattern ?? []) root.append(make('i', white ? 'white' : ''));
  return root;
}

export class Hud {
  readonly minimap: Minimap;
  private readonly root = find('hud', HTMLElement);
  private readonly resources = make('div', 'resources');
  private readonly cells = new Map<string, ResourceCell>();
  private readonly population = make('b');
  private readonly workers = make('b');
  private readonly ageName = make('b');
  private readonly ageIcon = make('span', 'icon-m');
  private readonly ageMeter = make('i', 'meter');
  private readonly clockText = make('span', 'clock');
  private readonly pauseButton: HTMLButtonElement;
  private readonly idleButton: HTMLButtonElement;
  private readonly armyButton: HTMLButtonElement;
  private readonly queueButton: HTMLButtonElement;
  private readonly menuButton: HTMLButtonElement;
  private readonly troops: HTMLElement;
  private readonly crew: HTMLElement;
  private readonly age: HTMLElement;
  private readonly rivals = make('div', 'rivals');
  private readonly groups = make('div', 'groups');
  private readonly info = make('section', 'panel info');
  private readonly grid = make('section', 'panel commands');
  private readonly slots: HTMLButtonElement[] = [];
  private readonly news = make('div', 'news');
  private readonly mode = make('p', 'mode');
  private readonly guide = make('section', 'panel guide');
  private readonly touch = matchMedia('(pointer: coarse)');
  private panel: Panel | undefined;
  private page = 0;
  private infoShown = '';
  private modeKey: [string, string] | undefined;
  private refusal: ReturnType<typeof setTimeout> | undefined;
  private guideSeen = false;
  private overseas = false;
  private lastAttack = 0;

  constructor(
    private readonly icons: Icons,
    private readonly teams: readonly Team[],
    private readonly actions: Actions,
  ) {
    this.minimap = new Minimap(actions);
    const labelled = (icon: HTMLElement, value: HTMLElement, tip: () => string[]): HTMLElement => {
      const cell = make('div', 'cell', icon, value);
      cell.tabIndex = 0;
      describe(cell, () => {
        const [title = '', ...lines] = tip();
        return [make('strong', '', title), ...lines.map((line) => make('p', '', line))];
      });
      return cell;
    };
    this.troops = labelled(icons.create('population', 'icon-m'), this.population, () => {
      const { population = 0, population_cap: cap = 0 } = this.panel ?? {};
      return [text('bar-population'), text('bar-population-about', { count: population, cap })];
    });
    this.crew = labelled(icons.create('unit-worker', 'icon-m'), this.workers, () => [
      text('bar-workers'), text('bar-workers-about', { count: this.panel?.workers ?? 0 }),
    ]);
    this.age = labelled(this.ageIcon, make('span', 'stack', this.ageName, this.ageMeter), () => {
      const percent = this.panel?.advancing;
      return [text(this.panel?.age ?? ''), ...(percent == null ? [] : [text('bar-advancing', { percent })])];
    });
    const small = (onClick: () => void, tip: string): HTMLButtonElement => {
      const element = button('small', onClick);
      describe(element, () => [make('p', '', text(tip))]);
      return element;
    };
    this.idleButton = small(() => actions.selectIdle(), 'bar-idle-about');
    this.armyButton = small(() => actions.selectArmy(), 'bar-army-about');
    this.queueButton = small(() => {
      this.queueButton.setAttribute('aria-pressed', String(actions.toggleQueue()));
    }, 'bar-queue-about');
    this.queueButton.classList.add('touch-only');
    this.queueButton.setAttribute('aria-pressed', 'false');
    this.pauseButton = button('small', () => actions.togglePause());
    this.menuButton = button('small', () => actions.openMenu());

    const bar = make('header', 'panel bar', this.resources, this.troops, this.crew, this.age, this.rivals);
    const tools = make('div', 'panel tools', this.clockText, this.pauseButton, this.menuButton);
    const quick = make('div', 'quick', this.idleButton, this.armyButton, this.queueButton, this.groups);
    for (let slot = 0; slot < SLOTS; slot += 1) this.grid.append(this.makeSlot(slot));
    this.news.setAttribute('role', 'log');
    this.mode.hidden = true;
    const bottom = make('div', 'bottom', this.minimap.root, make('div', 'middle', quick, this.info), this.grid);
    this.root.append(make('div', 'top', bar, tools), this.news, this.mode, this.guide, bottom);
    this.touch.addEventListener('change', () => this.translate());
    this.translate();
  }

  get visible(): boolean {
    return !this.root.hidden;
  }

  set visible(value: boolean) {
    this.root.hidden = !value;
    if (!value) hideTooltip();
  }

  /** Kembali ke keadaan awal untuk pertandingan baru. */
  reset(guided: boolean, overseas: boolean): void {
    this.panel = undefined;
    this.page = 0;
    this.infoShown = '';
    this.resources.replaceChildren();
    this.cells.clear();
    this.news.replaceChildren();
    this.setMode();
    this.setGroups([]);
    this.overseas = overseas;
    this.showGuide();
    this.guide.hidden = this.guideSeen || !guided;
  }

  private showGuide(): void {
    const either = (mouse: string, touch: string): string => (this.touch.matches ? touch : mouse);
    const steps = [either('guide-gather', 'guide-gather-touch'), 'guide-build', 'guide-train', 'guide-fight'];
    if (this.overseas) steps.push(either('guide-sail', 'guide-sail-touch'));
    const close = button('primary', () => {
      this.guideSeen = true;
      this.guide.hidden = true;
    }, text('guide-close'));
    const list = make('ol', '', ...steps.map((step) => make('li', '', text(step))));
    this.guide.replaceChildren(make('h2', '', text('guide-title')), list, close);
  }

  setPaused(paused: boolean): void {
    this.root.classList.toggle('paused', paused);
    this.pauseButton.setAttribute('aria-pressed', String(paused));
    write(this.pauseButton, text(paused ? 'pause-resume' : 'bar-pause'));
    this.showBanner();
  }

  /** Kembali ke halaman pertama kisi, misalnya setelah pilihan berganti. */
  openPage(page: number): void {
    this.page = page;
    hideTooltip();
    this.showButtons();
  }

  show(panel: Panel): void {
    this.panel = panel;
    for (const line of panel.resources) {
      let cell = this.cells.get(line.id);
      if (!cell) {
        cell = this.makeResource(line.id);
        this.cells.set(line.id, cell);
        this.resources.append(cell.root);
      }
      write(cell.stock, number(line.stock));
      write(cell.income, `+${number(line.income)}`);
      cell.root.classList.toggle('capped', line.capped);
    }
    write(this.population, `${number(panel.population)}/${number(panel.population_cap)}`);
    this.troops.classList.toggle('capped', panel.population >= panel.population_cap && panel.population > 0);
    write(this.workers, number(panel.workers));
    this.icons.age = panel.age_number;
    write(this.ageName, text(panel.age));
    this.icons.show(this.ageIcon, panel.age);
    this.ageMeter.style.setProperty('--part', `${panel.advancing ?? 0}%`);
    this.ageMeter.hidden = panel.advancing === null;
    // Menjelang skor menentukan pemenang, jamnya berganti menjadi hitung mundur (`PETA-9`).
    write(this.clockText, panel.time_left === null ? clock(panel.tick / 10) : `−${clock(panel.time_left)}`);
    this.clockText.classList.toggle('last-call', panel.time_left !== null);
    write(this.idleButton, text('bar-idle', { count: panel.idle_workers.length }));
    this.idleButton.classList.toggle('alarm', panel.idle_workers.length > 0);
    this.showRivals(panel);
    this.showInfo(panel.selection);
    this.showButtons();
    refreshTooltip();
  }

  private makeResource(id: string): ResourceCell {
    const [stock, income] = [make('b'), make('small')];
    const root = make('div', 'cell resource', this.icons.create(id, 'icon-m'), make('span', 'stack', stock, income));
    root.tabIndex = 0;
    describe(root, () => {
      const line = this.panel?.resources.find((resource) => resource.id === id);
      if (!line) return [];
      const values = { value: number(line.income), cap: number(line.cap) };
      const lines = [make('strong', '', text(id)), make('p', '', text('bar-income-about', values))];
      if (line.capped) lines.push(make('p', 'bad', text('bar-capped', { cap: number(line.cap) })));
      return lines;
    });
    return { root, stock, income };
  }

  private showRivals(panel: Panel): void {
    const key = JSON.stringify(panel.players);
    if (this.rivals.dataset.shown === key) return;
    this.rivals.dataset.shown = key;
    this.rivals.replaceChildren(
      ...panel.players.map((player, index) => {
        const item = make('span', player.defeated ? 'rival gone' : 'rival', flag(this.teams[index]), String(player.age));
        item.title = text('bar-score', { player: index + 1, score: number(player.score) });
        return item;
      }),
    );
  }

  private showInfo(selection: Selection | null): void {
    const key = JSON.stringify(selection);
    if (this.infoShown === key) return;
    this.infoShown = key;
    if (!selection) {
      const hint = this.touch.matches ? 'pick-none-touch' : 'pick-none-mouse';
      this.info.replaceChildren(make('div', 'empty', make('strong', '', text('pick-none')), make('p', '', text(hint))));
      return;
    }
    const [first] = selection.groups;
    if (!first) return;
    const own = selection.owner === this.panel?.player;
    const total = selection.groups.reduce((sum, group) => sum + group.count, 0);
    const portrait = this.icons.create(first.key, 'portrait');
    portrait.style.setProperty('--team', this.teams[selection.owner]?.colour ?? '#888');
    const mixed = selection.groups.length > 1;
    const title = mixed ? text('pick-several', { count: total }) : text(first.key);
    const heading = make('h2', '', title, total > 1 && !mixed ? make('small', '', ` ×${total}`) : '');
    const body = make('div', 'details', heading);
    if (!own) body.append(make('p', 'bad', text('pick-enemy', { player: selection.owner + 1 })));
    if (selection.rank > 0) body.append(make('p', 'good', text('pick-rank', { rank: selection.rank })));

    const part = selection.max_hp > 0 ? selection.hp / selection.max_hp : 0;
    const health = make('div', 'health', make('i'), make('span', '', `${number(selection.hp)} / ${number(selection.max_hp)}`));
    health.style.setProperty('--part', `${part * 100}%`);
    health.classList.toggle('low', part < 0.35);
    health.title = text('pick-hp');
    body.append(health);
    if (selection.weary > 0) {
      body.append(make('p', 'bad', text('pick-weary', { count: selection.weary, total })));
    }
    if (selection.built < 100) body.append(make('p', '', text('pick-building', { percent: selection.built })));

    if (mixed) {
      const groups = selection.groups.map((group) => {
        const item = make('span', 'group', this.icons.create(group.key, 'icon-m'), String(group.count));
        item.title = text(group.key);
        return item;
      });
      body.append(make('div', 'mix', ...groups));
    } else {
      const facts = make('dl', 'facts');
      const fact = (name: string, value: string): void => {
        facts.append(make('div', '', make('dt', '', text(name)), make('dd', '', value)));
      };
      if (selection.attack > 0) fact('pick-attack', number(selection.attack));
      if (selection.armor > 0) fact('pick-armor', number(selection.armor));
      if (selection.range > 10) fact('pick-range', number(selection.range / 10, 1));
      if (facts.childElementCount > 0) body.append(facts);
    }
    if (selection.load) {
      const [count, cap] = selection.load;
      body.append(make('p', '', text('pick-load', { count, cap })));
    }
    if (selection.staff) {
      const [count, cap] = selection.staff;
      const staff = make('p', count === 0 ? 'bad' : '', text('pick-staff', { count, cap }));
      body.append(staff);
      if (selection.output && count > 0) {
        const { id, value } = selection.output;
        staff.append(' · ', text('pick-output', { value: number(value), item: text(id) }));
      }
    }
    if (own && selection.queue.length > 0) {
      const queue = selection.queue.map((item) => {
        const cancel = button('queued', () => this.actions.press(item.cancel), this.icons.create(item.key, 'icon-m'));
        cancel.style.setProperty('--part', `${item.percent}%`);
        cancel.title = item.waiting ? text('pick-waiting') : text('pick-cancel', { item: text(item.key) });
        cancel.setAttribute('aria-label', cancel.title);
        cancel.classList.toggle('waiting', item.waiting);
        return cancel;
      });
      body.append(make('div', 'mix', ...queue));
    }
    this.info.replaceChildren(portrait, body);
  }

  private makeSlot(slot: number): HTMLButtonElement {
    const key = make('kbd', '', SLOT_KEYS[slot] ?? '');
    const element = button('slot', () => this.activate(slot), make('span', 'icon-l'), key);
    describe(element, () => this.explain(this.buttonAt(slot)));
    this.slots.push(element);
    return element;
  }

  private buttonAt(slot: number): Button | undefined {
    return this.panel?.buttons.find((item) => item.page === this.page && item.slot === slot);
  }

  private showButtons(): void {
    // Halaman bangunan hilang kalau pilihannya tidak lagi memuat pekerja.
    if (this.page > 0 && !this.panel?.buttons.some((item) => item.page === this.page)) this.page = 0;
    this.slots.forEach((element, slot) => {
      const item = this.buttonAt(slot);
      element.classList.toggle('vacant', !item);
      element.disabled = !item;
      if (!item) return;
      const icon = element.firstElementChild;
      if (icon instanceof HTMLElement) this.icons.show(icon, item.key);
      element.classList.toggle('active', item.active);
      element.classList.toggle('upgrade', item.verb === 'action-upgrade' || item.verb === 'action-advance');
      element.setAttribute('aria-disabled', String(!item.enabled));
      element.setAttribute('aria-label', this.title(item));
    });
  }

  private title(item: Button): string {
    if (PLAIN_VERBS.has(item.verb)) return text(item.key);
    if (item.verb === 'action-trade') {
      const [, buy = '', bought = ''] = item.key.split('-');
      const [sold] = item.cost;
      const values = { sold: number(sold?.value ?? 0), sell: text(sold?.id ?? ''), bought, buy: text(buy) };
      return text('trade-title', values);
    }
    return text(item.verb, { item: text(item.key) });
  }

  private explain(item: Button | undefined): Node[] {
    if (!item) return [];
    const lines: Node[] = [make('strong', '', this.title(item))];
    const description = about(item.key);
    if (description) lines.push(make('p', '', description));
    if ((item.cost.length > 0 || item.seconds > 0) && item.verb !== 'action-trade') lines.push(this.price(item.cost, item.seconds));
    if (item.reason) lines.push(make('p', item.enabled ? 'warn' : 'bad', text(item.reason)));
    return lines;
  }

  private price(cost: Amount[], seconds: number): HTMLElement {
    const line = make('p', 'price');
    for (const { id, value } of cost) {
      const stock = this.panel?.resources.find((resource) => resource.id === id)?.stock ?? 0;
      const item = make('span', stock < value ? 'bad' : '', this.icons.create(id, 'icon-s'), number(value));
      item.title = text(id);
      line.append(item);
    }
    if (seconds > 0) line.append(make('span', 'muted', text('time-seconds', { value: seconds })));
    return line;
  }

  /** Menekan tombol di satu tempat kisi, dari klik atau papan ketik. */
  activate(slot: number): void {
    const item = this.buttonAt(slot);
    if (!item?.enabled) return;
    if (item.open !== null) this.openPage(item.open);
    else if (item.mode !== null) this.actions.begin(item.mode, item.key, item.build);
    else if (item.command !== null) this.actions.press(item.command);
  }

  /** Petunjuk singkat selama pemain memilih tempat di peta. */
  setMode(mode?: PointMode, key = ''): void {
    const touch = this.touch.matches ? 'mode-build-touch' : 'mode-build';
    const hints = { smart: '', attack: 'mode-attack', rally: 'mode-rally', drop: 'mode-drop', build: touch };
    this.modeKey = mode && mode !== 'smart' ? [hints[mode], key] : undefined;
    this.showBanner();
  }

  /** Tempat yang dipilih tidak bisa dipakai. */
  refuse(): void {
    clearTimeout(this.refusal);
    this.mode.classList.add('refused');
    write(this.mode, text('mode-blocked'));
    this.refusal = setTimeout(() => this.showBanner(), REFUSAL_MS);
  }

  /** Pita di atas layar: cara memakai mode yang aktif, atau arti perintah saat jeda. */
  private showBanner(): void {
    clearTimeout(this.refusal);
    this.mode.classList.remove('refused');
    const [hint, item] = this.modeKey ?? ['pause-hint', ''];
    this.mode.hidden = !this.modeKey && this.pauseButton.getAttribute('aria-pressed') !== 'true';
    write(this.mode, text(hint, { item: text(item) }));
  }

  setGroups(sizes: readonly number[]): void {
    this.groups.replaceChildren(
      ...sizes.flatMap((size, index) => {
        if (size === 0) return [];
        const recall = button('small group-tab', () => this.actions.recall(index + 1), String(index + 1));
        recall.append(make('small', '', String(size)));
        recall.setAttribute('aria-label', text('group-label', { number: index + 1 }));
        return [recall];
      }),
    );
  }

  announce(alerts: readonly Alert[]): void {
    for (const alert of alerts) {
      if (alert.at) this.minimap.ping(alert.at[0] / 1024, alert.at[1] / 1024);
      if (alert.key === 'alert-attacked') {
        // Pertempuran besar tidak boleh membanjiri layar dengan kabar yang sama.
        if (performance.now() - this.lastAttack < ALERT_MS) continue;
        this.lastAttack = performance.now();
      }
      const values = { item: alert.item ? text(alert.item) : '', player: (alert.player ?? 0) + 1 };
      const { at } = alert;
      const line = button('news-item', () => at && this.actions.lookAt(at[0] / 1024, at[1] / 1024));
      if (alert.item) line.append(this.icons.create(alert.item, 'icon-m'));
      line.append(text(alert.key, values));
      line.classList.toggle('bad', ['alert-attacked', 'alert-building-lost', 'alert-no-drop'].includes(alert.key));
      this.news.append(line);
      while (this.news.childElementCount > MAX_ALERTS) this.news.firstElementChild?.remove();
      setTimeout(() => line.remove(), ALERT_MS);
    }
  }

  translate(): void {
    write(this.armyButton, text('bar-army'));
    write(this.queueButton, text('bar-queue'));
    write(this.menuButton, text('bar-menu'));
    this.setPaused(this.root.classList.contains('paused'));
    this.minimap.root.setAttribute('aria-label', text('minimap-label'));
    this.showGuide();
    this.infoShown = '';
    delete this.rivals.dataset.shown;
    this.showBanner();
    if (this.panel) this.show(this.panel);
  }
}
