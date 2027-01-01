// HUD pertandingan (`UI-1`). Hanya menampilkan isi `Panel` dan meneruskan tombol, tidak menghitung
// aturan permainan (`KEP-2`).
import { button, find, make, write } from './dom';
import type { LevelChoice } from './fields';
import type { Alert, Amount, Button, Console, Forecast, Panel, PlayerLine, PointMode, RecordInfo } from './generated/messages';
import { about, clock, hasText, number, text } from './i18n';
import type { Icons } from './icons';
import { LessonCard } from './lesson';
import { Minimap } from './minimap';
import { nationKey, origin } from './nations';
import { playerName } from './players';
import { type Move, nextMove } from './pointer';
import type { AimMode } from './match';
import type { Status } from './session';
import { SAYINGS, Signals } from './signals';
import { type Playback, Theatre } from './theatre';
import { Together } from './together';
import { describe, hideTooltip, refreshTooltip } from './tooltip';

export interface Actions {
  press(command: string): void;
  begin(mode: PointMode, key: string, build: [number, number] | null, radius: number | null): void;
  /** Berhenti menunggu tempat di peta. */
  cancel(): void;
  lookAt(x: number, y: number): void;
  orderAt(x: number, y: number): void;
  selectIdle(): void;
  selectArmy(): void;
  recall(group: number): void;
  toggleQueue(): boolean;
  togglePause(): void;
  openMenu(): void;
  /** Melanjutkan laga bersama yang dijeda siapa pun. */
  resume(): void;
  /** Tidak menunggu pemain yang putus lebih lama lagi (`NET-5`). */
  skip(): void;
  /** Mengirim pesan siap pakai nomor sekian (`UI-8`). */
  tell(say: number): void;
  /** Kendali tonton ulang (`TEK-18`). */
  seek(tick: number): void;
  setSpeed(speed: number): void;
  watchAs(player: number | undefined): void;
  /** Lingkaran penunjuk pelajaran di peta: x, y, dan jari-jarinya, atau tidak ada. */
  pointAt(place: readonly [number, number, number] | undefined): void;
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
/** Nomor pemilik pihak liar di pilihan, sama dengan di snapshot. */
const ROGUE = 13;
/** Papan ketik untuk kisi 4×3, mengikuti letak tombolnya. WASD tetap untuk kamera. */
export const SLOT_KEYS = ['Q', 'E', 'R', 'T', 'F', 'G', 'H', 'J', 'Z', 'X', 'C', 'V'] as const;
/** Tombol yang gambarnya bukan gambar barangnya. */
const ICONS: Record<string, string> = { 'action-decline': 'action-stop', 'action-pack': 'unit-city-cart' };
/** Tombol yang judulnya cukup namanya sendiri. */
const PLAIN_VERBS = new Set(['action-open', 'action-order', 'action-stance', 'action-formation', 'action-focus', 'action-policy', 'action-ability', 'action-sabotage', 'action-autonomy', 'action-strike', 'action-launch', 'action-project', 'action-choose']);
/** Gambar satu tombol. Program khas bangsa memakai satu gambar bersama. */
function iconOf(item: Button): string {
  if (item.verb.startsWith('action-program') && !item.key.startsWith('program-')) return 'program-native';
  return ICONS[item.verb] ?? item.key;
}

/** Petunjuk memilih bangunan lawan, menurut kemampuan penyusupnya. */
const SABOTAGE_HINTS: Record<string, string> = { 'ability-spy': 'mode-spy', 'ability-breach': 'mode-breach' };

/** Isi kalimat tentang kepercayaan publik. */
function trustValues(state: Console): Record<string, string | number> {
  const [trust = 0, rate = 0] = state.trust ?? [];
  const change = rate > 0 ? `+${number(rate)}` : rate < 0 ? `−${number(-rate)}` : '0';
  return { trust, rate: change, limit: state.incident_at, item: text(state.next_incident ?? '') };
}

/** Perkiraan hasil proyek Superinteligensi Selaras (`ZAI-8`). */
function forecast({ trust, fails_after: fails }: Forecast): HTMLElement {
  return fails === null
    ? make('p', 'good', text('forecast-safe', { trust }))
    : make('p', 'bad', text('forecast-fails', { time: clock(fails) }));
}

/** Kabar yang merugikan pemain. */
const BAD_NEWS = new Set([
  'alert-not-saved', 'alert-away', 'alert-split', 'alert-dark', 'alert-stunned', 'alert-warded-rival', 'alert-program-lost', 'alert-incident',
  'alert-attacked', 'alert-building-lost', 'alert-no-drop', 'alert-city-lost', 'alert-declined', 'alert-ending', 'alert-lapsed',
  'alert-launched-rival', 'alert-clock', 'alert-invaded', 'alert-razed',
  'alert-land-rival', 'alert-land-over', 'alert-glory-rival', 'alert-glory-over', 'alert-project-rival', 'alert-project-failed',
]);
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
  private readonly crisis = make('span', 'crisis');
  private readonly crisisText = make('b');
  private readonly countdowns = make('div', 'countdowns');
  private readonly pauseButton: HTMLButtonElement;
  private readonly idleButton: HTMLButtonElement;
  private readonly armyButton: HTMLButtonElement;
  private readonly queueButton: HTMLButtonElement;
  private readonly menuButton: HTMLButtonElement;
  private readonly troops: HTMLElement;
  private readonly crew: HTMLElement;
  private readonly age: HTMLElement;
  private readonly rivals = make('div', 'rivals');
  private readonly mind: HTMLButtonElement;
  private readonly compute = make('b');
  private readonly trust = make('b');
  private readonly trustCell = make('span', 'trust');
  private readonly groups = make('div', 'groups');
  private readonly info = make('section', 'panel info');
  private readonly grid = make('section', 'panel commands');
  private readonly slots: HTMLButtonElement[] = [];
  private readonly news = make('div', 'news');
  private readonly mode = make('p', 'mode');
  private readonly together: Together;
  readonly signals: Signals;
  private readonly theatre: Theatre;
  /** Yang kotanya sedang dijaga bot (`NET-5`). */
  private away: readonly number[] = [];
  private readonly guide = make('section', 'panel guide');
  private readonly lesson: LessonCard;
  /** Yang sedang ditunjuk pelajaran (§8.2). */
  private move: Move | undefined;
  private readonly touch = matchMedia('(pointer: coarse)');
  private panel: Panel | undefined;
  private page = 0;
  private infoShown = '';
  private modeKey: [string, string] | undefined;
  private refusal: ReturnType<typeof setTimeout> | undefined;
  private guideSeen = false;
  private overseas = false;
  private lastAttack = 0;
  /** Pemain yang diplomasinya sedang dibuka (`EKO-13`). */
  private rival: number | undefined;
  /** Panel Zaman AI sedang dibuka (§6). */
  private consoleOpen = false;
  /** Kode bangsa tiap pemain, kosong untuk bangsa umum. */
  private nations: readonly string[] = [];
  /** Tingkat bot di tiap kursi (§9). Kosong untuk pemain sendiri. */
  private levels: readonly (LevelChoice | undefined)[] = [];

  constructor(
    private readonly icons: Icons,
    private readonly teams: readonly Team[],
    /** Kunci teks semua zaman, urut dari zaman 1. */
    private readonly ages: readonly string[],
    private readonly actions: Actions,
  ) {
    this.minimap = new Minimap(actions);
    this.together = new Together(actions);
    this.theatre = new Theatre(actions);
    this.signals = new Signals((say) => actions.tell(say));
    this.lesson = new LessonCard(() => {
      const at = this.move && 'at' in this.move ? this.move.at : null;
      if (at) this.actions.lookAt(at[0] / 1024, at[1] / 1024);
    });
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
      const lines = [text(this.panel?.age ?? '')];
      const own = this.nations[this.panel?.player ?? 0];
      if (own) {
        const period = this.period(this.panel?.age ?? '');
        lines.push([text(nationKey(own)), period].filter((part) => part).join(': '), about(nationKey(own)));
      }
      return percent == null ? lines : [...lines, text('bar-advancing', { percent })];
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

    this.mind = button('cell mind', () => this.openConsole(!this.consoleOpen), icons.create('compute', 'icon-m'), this.compute, this.trustCell);
    this.trustCell.append(icons.create('trust', 'icon-m'), this.trust);
    describe(this.mind, () => {
      const state = this.panel?.console;
      if (!state) return [];
      const [used = 0, total = 0] = state.compute;
      const about = text('bar-compute-about', { used, total, energy: state.energy });
      const lines = [make('strong', '', text('bar-compute')), make('p', '', about)];
      if (state.trust) lines.push(make('strong', '', text('bar-trust')), make('p', '', text('bar-trust-about', trustValues(state))));
      return [...lines, make('p', '', text('bar-compute-open'))];
    });
    this.mind.hidden = true;
    const bar = make('header', 'panel bar', this.resources, this.troops, this.crew, this.age, this.mind, this.rivals);
    this.crisis.append(icons.create('crisis', 'icon-m'), this.crisisText);
    this.crisis.tabIndex = 0;
    describe(this.crisis, () => {
      const [value = 0, from = 0, limit = 0] = this.panel?.crisis ?? [];
      return [make('strong', '', text('bar-crisis')), make('p', '', text('bar-crisis-about', { value, from, limit }))];
    });
    this.crisis.hidden = true;
    const tools = make('div', 'panel tools', this.crisis, this.clockText, this.signals.opener, this.pauseButton, this.menuButton, this.signals.root);
    const quick = make('div', 'quick', this.idleButton, this.armyButton, this.queueButton, this.groups);
    for (let slot = 0; slot < SLOTS; slot += 1) this.grid.append(this.makeSlot(slot));
    // Nama asli dan artinya untuk satu item khas yang sedang dipilih (`UI-6`).
    describe(this.info, () => {
      const groups = this.panel?.selection?.groups ?? [];
      const [first] = groups;
      if (!first || groups.length > 1 || this.rival !== undefined) return [];
      const lines = origin(first.key);
      return lines.length > 0 ? [make('strong', '', text(first.key)), ...lines, make('p', '', about(first.key))] : [];
    });
    this.news.setAttribute('role', 'log');
    this.mode.hidden = true;
    const bottom = make('div', 'bottom', this.minimap.root, make('div', 'middle', quick, this.info), this.grid);
    const upper = make(
      'div', 'upper', make('div', 'centre', this.theatre.root, this.together.root, this.countdowns, this.mode), make('div', 'side', this.lesson.root, this.guide, this.news),
    );
    this.root.append(make('div', 'top', bar, tools), upper, bottom);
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
  reset(
    guided: boolean, overseas: boolean, nations: readonly string[], levels: readonly (LevelChoice | undefined)[],
    shared?: RecordInfo, replay?: RecordInfo,
  ): void {
    this.signals.reset(shared);
    this.theatre.reset(replay);
    this.root.classList.toggle('watching', replay !== undefined);
    this.panel = undefined;
    this.nations = nations;
    this.levels = levels;
    this.page = 0;
    this.rival = undefined;
    this.consoleOpen = false;
    this.infoShown = '';
    this.resources.replaceChildren();
    this.cells.clear();
    this.news.replaceChildren();
    this.countdowns.replaceChildren();
    this.setMode();
    this.setGroups([]);
    this.overseas = overseas;
    this.showGuide();
    this.guide.hidden = this.guideSeen || !guided;
    this.lesson.reset();
    this.setStatus(undefined);
    this.queueButton.setAttribute('aria-pressed', 'false');
    this.showLesson();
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

  showPlayback(playback: Playback): void {
    this.theatre.show(playback);
  }

  /** Keadaan laga bersama. Yang pergi dan yang kembali dikabarkan sekali. */
  setStatus(status: Status | undefined): void {
    this.together.show(status);
    const away = status?.state.away ?? [];
    const news = (key: string, players: readonly number[]): Alert[] =>
      players.map((player) => ({ key, player, item: null, amount: null, at: null }));
    if (status) {
      const own = this.panel?.player;
      this.announce([
        ...news('alert-away', away.filter((player) => player !== own && !this.away.includes(player))),
        ...news('alert-back', this.away.filter((player) => player !== own && !away.includes(player))),
      ]);
    }
    if (away.join() === this.away.join()) return;
    this.away = away;
    delete this.rivals.dataset.shown;
    this.infoShown = '';
    if (this.panel) this.show(this.panel);
  }

  setPaused(paused: boolean): void {
    this.root.classList.toggle('paused', paused);
    this.theatre.setPaused(paused);
    this.pauseButton.setAttribute('aria-pressed', String(paused));
    write(this.pauseButton, text(paused ? 'pause-resume' : 'bar-pause'));
    this.showBanner();
  }

  /** Kembali ke halaman pertama kisi, misalnya setelah pilihan berganti. */
  openPage(page: number): void {
    this.page = page;
    this.openRival(undefined);
  }

  /** Diplomasi atau panel Zaman AI sedang menutupi pilihan di peta. */
  get topicOpen(): boolean {
    return this.rival !== undefined || this.consoleOpen;
  }

  /** Membuka panel Zaman AI, atau kembali ke pilihan di peta. */
  openConsole(open: boolean): void {
    this.openRival(undefined);
    this.consoleOpen = open && Boolean(this.panel?.console);
    if (this.panel) this.showInfo(this.panel);
    this.mind.setAttribute('aria-pressed', String(this.consoleOpen));
    this.showButtons();
  }

  /** Membuka diplomasi dengan satu pemain, atau kembali ke pilihan di peta. */
  openRival(rival: number | undefined): void {
    this.rival = rival;
    this.consoleOpen = false;
    this.mind.setAttribute('aria-pressed', 'false');
    hideTooltip();
    if (this.panel) {
      this.showRivals(this.panel);
      this.showInfo(this.panel);
    }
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
    this.crisis.hidden = panel.crisis === null;
    if (panel.crisis) {
      const [value = 0, from = 0, limit = 0] = panel.crisis;
      write(this.crisisText, `${number(value)}/${number(limit)}`);
      this.crisis.classList.toggle('alarmed', value >= from);
      this.crisis.setAttribute('aria-label', `${text('bar-crisis')} ${value}/${limit}`);
    }
    this.showCountdowns(panel);
    write(this.idleButton, text('bar-idle', { count: panel.idle_workers.length }));
    this.idleButton.classList.toggle('alarm', panel.idle_workers.length > 0);
    this.mind.hidden = panel.console === null;
    if (panel.console) {
      const [used = 0, total = 0] = panel.console.compute;
      write(this.compute, `${number(used)}/${number(total)}`);
      // Pelajaran menyebut tombol ini dengan namanya, bukan angkanya.
      const spoken = [`${text('bar-compute')} ${number(used)}/${number(total)}`];
      if (panel.console.trust) spoken.push(`${text('bar-trust')} ${number(panel.console.trust[0] ?? 0)}`);
      this.mind.setAttribute('aria-label', spoken.join(', '));
      this.compute.classList.toggle('alarmed', used > total);
      this.trustCell.hidden = panel.console.trust === null;
      if (panel.console.trust) {
        const [trust = 0, rate = 0] = panel.console.trust;
        write(this.trust, `${number(trust)}${rate > 0 ? '↑' : rate < 0 ? '↓' : ''}`);
        this.trust.classList.toggle('alarmed', trust < panel.console.incident_at + 10 && rate < 0);
      }
    } else this.consoleOpen = false;
    this.showRivals(panel);
    this.showInfo(panel);
    this.showButtons();
    refreshTooltip();
  }

  /** Hitung mundur yang menentukan nasib semua pemain. Menekannya menggeser layar ke tempatnya. */
  private showCountdowns(panel: Panel): void {
    const { children } = this.countdowns;
    panel.countdowns.forEach((item, index) => {
      let line = children[index];
      if (!(line instanceof HTMLButtonElement)) {
        line = button('countdown', () => {
          const at = this.panel?.countdowns[index]?.at;
          if (at) this.actions.lookAt(at[0] / 1024, at[1] / 1024);
        }, make('span', 'icon-m'), make('span'), make('b'));
        this.countdowns.append(line);
      }
      const [icon, title, time] = line.children;
      if (icon instanceof HTMLElement) this.icons.show(icon, item.key);
      if (title instanceof HTMLElement) write(title, text(item.key, { player: playerName(item.player ?? 0) }));
      if (time instanceof HTMLElement) write(time, item.paused ? text('count-paused') : clock(item.seconds));
      line.classList.toggle('own', item.player === panel.player);
    });
    while (children.length > panel.countdowns.length) children[children.length - 1]?.remove();
  }

  /** Nama bangsa pemain ini pada satu zaman, atau kosong kalau bangsanya tidak punya garis sejarah. */
  private period(age: string): string {
    const key = `history-${this.nations[this.panel?.player ?? 0]}-${this.ages.indexOf(age) + 1}`;
    return hasText(key) ? text(key) : '';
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
    const key = JSON.stringify([this.rival, panel.players.map(({ deals, ...line }) => [line, deals.length])]);
    if (this.rivals.dataset.shown === key) return;
    this.rivals.dataset.shown = key;
    this.rivals.replaceChildren(
      ...panel.players.map((player, index) => {
        const item = button(player.defeated ? 'rival gone' : 'rival', () => {
          this.openRival(this.rival === index ? undefined : index);
        }, flag(this.teams[index]), String(player.age));
        if (player.pact && player.pact !== 'pact-war') item.append(this.icons.create(player.pact, 'icon-s'));
        item.classList.toggle('offering', player.offers !== null);
        item.classList.toggle('away', this.away.includes(index));
        item.setAttribute('aria-pressed', String(this.rival === index));
        const nation = this.nations[index];
        const line = text('bar-score', { player: playerName(index), score: number(player.score) });
        const score = nation ? `${text(nationKey(nation))}. ${line}` : line;
        item.title = index === panel.player ? score : `${score}. ${text('bar-rival-about')}`;
        return item;
      }),
    );
  }

  /** Keadaan perjanjian dengan pemain yang diplomasinya dibuka. */
  private describeRival(index: number, line: PlayerLine): void {
    const body = make('div', 'details', make('h2', '', text('rival-title', { player: playerName(index) })));
    const add = (className: string, key: string, values: Record<string, string | number> = {}): void => {
      body.append(make('p', className, text(key, values)));
    };
    const nation = this.nations[index];
    if (nation) body.append(make('p', '', make('strong', '', text(nationKey(nation))), ` ${about(nationKey(nation))}`));
    const level = this.levels[index];
    if (level && index !== this.panel?.player) {
      add('', 'rival-level', { level: text(`level-${level.id}`) });
      if (level.income > 0) add('muted', 'menu-level-income', { percent: level.income });
    }
    if (this.away.includes(index)) add('bad', 'rival-away');
    add('', 'rival-score', { score: number(line.score) });
    const [land = 0, glory = 0] = this.panel?.goals ?? [];
    if (!line.defeated) {
      add('', 'rival-land', { value: line.land, goal: land });
      add('', 'rival-glory', { value: line.glory, goal: glory });
    }
    if (index === this.panel?.player) add('', 'rival-self');
    else if (line.defeated) add('bad', 'rival-gone');
    else if (line.pact) add(line.pact === 'pact-war' ? 'bad' : 'good', 'rival-now', { item: text(line.pact) });
    if (line.ending !== null) add('bad', 'rival-ending', { value: line.ending });
    if (line.offers) add('good', 'rival-offers', { item: text(line.offers) });
    if (line.offered) add('', 'rival-offered', { item: text(line.offered) });
    if (index === this.panel?.player) add('muted', 'rival-ways');
    this.info.replaceChildren(flag(this.teams[index], 'flag banner'), body);
  }

  /** Semua tombol panel Zaman AI. */
  private consoleButtons(): Button[] {
    const state = this.consoleOpen ? this.panel?.console : undefined;
    return state ? [...state.programs, ...state.controls] : [];
  }

  /** Ringkasan Zaman AI: komputasi, Energi, dan program yang menyala. */
  private describeConsole(state: Console): void {
    const body = make('div', 'details', make('h2', '', text('console-title')));
    const add = (className: string, key: string, values: Record<string, string | number> = {}): void => {
      body.append(make('p', className, text(key, values)));
    };
    const [used = 0, total = 0] = state.compute;
    const [count = 0, cap = 0] = state.swarms;
    if (state.dark > 0) add('bad', 'console-dark', { count: state.dark });
    if (total === 0 && used === 0 && state.dark === 0) add('bad', 'console-none');
    else add(used > total ? 'bad' : '', 'console-compute', { used, total });
    if (state.energy > 0) add('', 'console-energy', { value: number(state.energy) });
    if (state.programs.length === 0) add('', 'console-early');
    else add('', 'console-swarms', { count, cap });
    if (state.trust) {
      const values = trustValues(state);
      add(Number(values.trust) < state.incident_at + 10 ? 'bad' : '', 'console-trust', values);
      add('', 'console-incident', values);
    }
    if (state.forecast) {
      const started = this.panel?.countdowns.some((item) => item.key === 'count-project' && item.player === this.panel?.player);
      add('', started ? 'console-project' : 'console-project-idle');
      if (started) body.append(forecast(state.forecast));
    }
    const running = state.programs.filter((item) => item.active).map((item) => text(item.key));
    if (running.length > 0) add('good', 'console-running', { items: running.join(', ') });
    for (const item of state.programs) {
      const booting = item.verb === 'action-program-stop' && !item.active;
      if (booting) add('', 'console-booting', { item: text(item.key), seconds: item.seconds });
    }
    this.info.replaceChildren(this.icons.create('compute', 'portrait'), body);
  }

  private showInfo(panel: Panel): void {
    const { selection } = panel;
    const line = this.rival === undefined ? undefined : panel.players[this.rival];
    const state = this.consoleOpen ? panel.console : null;
    const key = JSON.stringify(line ? [this.rival, { ...line, deals: [] }] : (state ?? selection));
    if (this.infoShown === key) return;
    this.infoShown = key;
    if (state) {
      this.describeConsole(state);
      return;
    }
    if (line && this.rival !== undefined) {
      this.describeRival(this.rival, line);
      return;
    }
    if (!selection) {
      const hint = this.touch.matches ? 'pick-none-touch' : 'pick-none-mouse';
      this.info.replaceChildren(make('div', 'empty', make('strong', '', text('pick-none')), make('p', '', text(hint))));
      return;
    }
    const [first] = selection.groups;
    if (!first) return;
    const own = selection.owner === panel.player;
    const owner = panel.players[selection.owner];
    const free = !owner;
    const total = selection.groups.reduce((sum, group) => sum + group.count, 0);
    const portrait = this.icons.create(first.key, 'portrait');
    portrait.style.setProperty('--team', this.teams[selection.owner]?.colour ?? '#888');
    const mixed = selection.groups.length > 1;
    const title = mixed ? text('pick-several', { count: total }) : text(first.key);
    const heading = make('h2', '', title, total > 1 && !mixed ? make('small', '', ` ×${total}`) : '');
    const body = make('div', 'details', heading);
    if (free) {
      const rogue = selection.owner === ROGUE;
      const line = rogue ? 'pick-rogue' : selection.influence ? 'pick-neutral-town' : 'pick-neutral';
      body.append(make('p', rogue ? 'bad' : '', text(line)));
      // Penjelasan Balai Kota dan Rumah ditulis untuk pemiliknya, jadi hanya tempat liar yang dijelaskan.
      const description = selection.max_hp === 0 ? about(first.key) : '';
      if (description) body.append(make('p', 'good', description));
    } else if (!own) {
      const values = { player: playerName(selection.owner), pact: text(owner.pact ?? 'pact-war') };
      const hostile = !owner.pact || owner.pact === 'pact-war';
      body.append(make('p', hostile ? 'bad' : 'good', text(hostile ? 'pick-enemy' : 'pick-friend', values)));
    }
    if (selection.rank > 0) body.append(make('p', 'good', text('pick-rank', { rank: selection.rank })));

    const part = selection.max_hp > 0 ? selection.hp / selection.max_hp : 0;
    const health = make('div', 'health', make('i'), make('span', '', `${number(selection.hp)} / ${number(selection.max_hp)}`));
    health.style.setProperty('--part', `${part * 100}%`);
    health.classList.toggle('low', part < 0.35);
    health.title = text('pick-hp');
    if (selection.max_hp > 0) body.append(health);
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
    if (!selection.staff && selection.output) {
      const { id, value } = selection.output;
      body.append(make('p', 'good', text('pick-route', { value: number(value), item: text(id) })));
    }
    if (selection.influence) {
      const [count, rate, cap] = selection.influence;
      body.append(make('p', '', text('pick-influence', { count, rate, cap })));
    }
    if (selection.heirlooms.length > 0) {
      const items = selection.heirlooms.map((item) => text(item)).join(', ');
      body.append(make('p', 'good', text('pick-heirlooms', { items })));
    }
    for (const { key, value } of selection.notes) {
      const detail = about(key);
      body.append(make('p', 'good', text(key, { value }), detail ? `. ${detail}` : ''));
    }
    if (selection.dark) body.append(make('p', 'bad', text('pick-dark')));
    if (selection.down > 0) body.append(make('p', 'bad', text('pick-down', { count: selection.down })));
    if (selection.stunned > 0) body.append(make('p', 'bad', text('pick-stunned', { count: selection.stunned })));
    if (selection.halted !== null) body.append(make('p', 'bad', text('pick-halted', { seconds: selection.halted })));
    if (selection.exposed !== null) body.append(make('p', 'good', text('pick-exposed', { seconds: selection.exposed })));
    if (selection.hirable !== null) body.append(make('p', '', text('pick-hirable', { count: selection.hirable })));
    if (first.key.startsWith('good-')) {
      const { holder } = selection;
      if (holder === null) body.append(make('p', '', text('pick-holder-none')));
      else if (holder === panel.player) body.append(make('p', 'good', text('pick-holder-own')));
      else body.append(make('p', 'bad', text('pick-holder', { player: playerName(holder) })));
    }
    if (selection.queue.length > 0) {
      const queue = selection.queue.map((item) => {
        const { cancel: undo } = item;
        const cancel = button('queued', () => { if (undo !== null) this.actions.press(undo); }, this.icons.create(item.key, 'icon-m'));
        cancel.disabled = undo === null;
        cancel.style.setProperty('--part', `${item.percent}%`);
        const title = undo === null ? text(item.key) : text('pick-cancel', { item: text(item.key) });
        cancel.title = item.waiting ? text('pick-waiting') : title;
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
    if (this.rival !== undefined) return this.panel?.players[this.rival]?.deals[slot];
    if (this.consoleOpen) return this.consoleButtons()[slot];
    return this.panel?.buttons.find((item) => item.page === this.page && item.slot === slot);
  }

  /** Menyorot satu hal yang perlu dikerjakan sekarang, dan mengisi kartu langkahnya (§8.2). */
  private showLesson(): void {
    const { panel } = this;
    const lesson = panel?.lesson ?? null;
    const active = panel && lesson && !lesson.finished && !lesson.lost;
    const move = active ? nextMove(lesson, {
      buttons: panel.buttons,
      console: panel.console ? [...panel.console.programs, ...panel.console.controls] : [],
      page: this.page, consoleOpen: this.consoleOpen, rivalOpen: this.rival !== undefined, mode: this.modeKey?.[1],
    }) : undefined;
    this.move = move;
    const pressed = move && 'key' in move ? move.key : undefined;
    this.slots.forEach((element, slot) => {
      element.classList.toggle('hinted', pressed !== undefined && this.buttonAt(slot)?.key === pressed);
    });
    this.armyButton.classList.toggle('hinted', move?.act === 'army');
    this.mind.classList.toggle('hinted', move?.act === 'console');
    [...this.rivals.children].forEach((element, index) => {
      element.classList.toggle('hinted', move?.act === 'rival' && index === this.rival);
    });
    const place = move && 'at' in move ? (move.at ?? undefined) : undefined;
    this.minimap.guide = place && [place[0] / 1024, place[1] / 1024];
    this.actions.pointAt(place);
    this.lesson.root.hidden = !active;
    // Pelajaran punya penunjuknya sendiri, juga setelah dilanjutkan dari simpanan.
    if (lesson) this.guide.hidden = true;
    if (!active || !move) return;
    const names: Partial<Record<Move['act'], string>> = { army: 'bar-army', console: 'bar-compute' };
    const key = names[move.act] ?? pressed;
    this.lesson.draw(lesson, move, key ? text(key) : '', panel.tick, this.touch.matches);
  }

  private showButtons(): void {
    // Halaman bangunan hilang kalau pilihannya tidak lagi memuat pekerja.
    if (this.page > 0 && !this.panel?.buttons.some((item) => item.page === this.page)) this.page = 0;
    this.slots.forEach((element, slot) => {
      const item = this.buttonAt(slot);
      element.classList.toggle('vacant', !item);
      element.disabled = !item;
      if (!item) {
        element.classList.remove('active', 'upgrade');
        return;
      }
      const icon = element.firstElementChild;
      // Menolak memakai kunci yang sama dengan menerima, jadi gambarnya yang membedakan.
      if (icon instanceof HTMLElement) this.icons.show(icon, iconOf(item));
      element.classList.toggle('active', item.active);
      element.classList.toggle('upgrade', item.verb === 'action-upgrade' || item.verb === 'action-advance');
      element.setAttribute('aria-disabled', String(!item.enabled));
      element.setAttribute('aria-label', this.title(item));
    });
    this.showLesson();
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
    lines.push(...origin(item.key));
    const description = about(item.verb) || about(item.key);
    if (description) lines.push(make('p', '', description));
    if ((item.cost.length > 0 || item.seconds > 0) && item.verb !== 'action-trade') lines.push(this.price(item.cost, item.seconds));
    if (item.later !== null) {
      const [, buy = ''] = item.key.split('-');
      lines.push(make('p', '', text('trade-later', { value: number(item.later), item: text(buy) })));
    }
    if (item.forecast) lines.push(forecast(item.forecast));
    if (item.reason) lines.push(make('p', item.enabled ? 'warn' : 'bad', text(item.reason)));
    return lines;
  }

  private price(cost: Amount[], seconds: number): HTMLElement {
    const line = make('p', 'price');
    for (const { id, value, short } of cost) {
      const item = make('span', short ? 'bad' : '', this.icons.create(id, 'icon-s'), number(value));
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
    if (item.open !== null) {
      // Tombol yang masih menunggu tempat ikut hilang bersama halamannya.
      this.actions.cancel();
      this.openPage(item.open);
    } else if (item.mode !== null) this.actions.begin(item.mode, item.key, item.build, item.radius);
    else if (item.command !== null) this.actions.press(item.command);
  }

  /** Petunjuk singkat selama pemain memilih tempat di peta. */
  setMode(mode?: AimMode, key = ''): void {
    const touch = this.touch.matches ? 'mode-build-touch' : 'mode-build';
    const hints: Record<AimMode, string> = {
      smart: '', signal: 'mode-signal', attack: 'mode-attack', rally: 'mode-rally', drop: 'mode-drop', cast: 'mode-cast', build: touch,
      sabotage: SABOTAGE_HINTS[key] ?? 'mode-sabotage', strike: 'mode-strike', launch: 'mode-launch',
    };
    this.modeKey = mode && mode !== 'smart' ? [hints[mode], key] : undefined;
    this.root.classList.toggle('aiming', this.modeKey !== undefined);
    this.showBanner();
    this.showLesson();
  }

  /** Tempat yang dipilih tidak bisa dipakai, beserta alasannya. `key` untuk penolakan lain. */
  refuse(reason: string, key = 'mode-blocked'): void {
    clearTimeout(this.refusal);
    this.mode.classList.add('refused');
    write(this.mode, text(key, { reason: text(reason) }));
    this.mode.hidden = false;
    this.refusal = setTimeout(() => this.showBanner(), REFUSAL_MS);
  }

  /** Pita di atas layar: cara memakai mode yang aktif, atau arti perintah saat jeda. */
  private showBanner(): void {
    clearTimeout(this.refusal);
    this.mode.classList.remove('refused');
    const [hint, item] = this.modeKey ?? ['pause-hint', ''];
    // Rekaman yang dijeda tidak menunggu perintah apa pun.
    const waits = this.pauseButton.getAttribute('aria-pressed') === 'true' && !this.root.classList.contains('watching');
    this.mode.hidden = !this.modeKey && !waits;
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

  private addNews(line: HTMLElement): void {
    this.news.append(line);
    while (this.news.childElementCount > MAX_ALERTS) this.news.firstElementChild?.remove();
    setTimeout(() => line.remove(), ALERT_MS);
  }

  /** Pesan dari pemain lain, atau dari pemain ini sendiri. `at` dalam petak. */
  say(from: number, say: number, at: readonly [number, number] | null, team: boolean): void {
    const line = button('news-item said', () => at && this.actions.lookAt(...at), flag(this.teams[from]));
    line.append(make('strong', '', playerName(from)), text(SAYINGS[say]?.key ?? ''));
    if (team) line.append(make('small', '', text('signals-team')));
    if (at) this.minimap.ping(...at, this.teams[from]?.colour);
    this.addNews(line);
  }

  announce(alerts: readonly Alert[]): void {
    for (const alert of alerts) {
      if (alert.at) this.minimap.ping(alert.at[0] / 1024, alert.at[1] / 1024);
      if (alert.key === 'alert-attacked') {
        // Pertempuran besar tidak boleh membanjiri layar dengan kabar yang sama.
        if (performance.now() - this.lastAttack < ALERT_MS) continue;
        this.lastAttack = performance.now();
      }
      const values = { item: alert.item ? text(alert.item) : '', player: playerName(alert.player ?? 0), amount: number(alert.amount ?? 0) };
      const { at, player } = alert;
      const line = button('news-item', () => {
        if (at) this.actions.lookAt(at[0] / 1024, at[1] / 1024);
        else if (alert.key === 'alert-offered' && player !== null) this.openRival(player);
      });
      if (alert.item) line.append(this.icons.create(alert.item, 'icon-m'));
      line.append(text(alert.key, values));
      if (alert.key === 'alert-advanced') {
        // Garis sejarah bangsanya di zaman ini (`BGS-18`).
        const period = this.period(alert.item ?? '');
        if (period) line.append(make('strong', 'period', period));
      }
      line.classList.toggle('bad', BAD_NEWS.has(alert.key));
      this.addNews(line);
    }
  }

  translate(): void {
    write(this.armyButton, text('bar-army'));
    write(this.queueButton, text('bar-queue'));
    write(this.menuButton, text('bar-menu'));
    this.setPaused(this.root.classList.contains('paused'));
    this.minimap.root.setAttribute('aria-label', text('minimap-label'));
    this.together.translate();
    this.signals.translate();
    this.theatre.translate();
    this.showGuide();
    this.infoShown = '';
    delete this.rivals.dataset.shown;
    this.showBanner();
    if (this.panel) this.show(this.panel);
  }
}
