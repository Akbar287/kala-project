// Ruang tunggu untuk bermain bersama (§8.2): membuat ruang, mengundang, dan mengatur kursi. Semua aturannya
// ada di server. Layar ini hanya menggambar isi ruang terakhir dan mengirim permintaan pemain.
import { button, find, make, redraw } from './dom';
import type { LevelChoice, PlanFields } from './fields';
import type { Ask, RoomView, SeatView } from './generated/lobby';
import { BUILD } from './generated/pkg/build';
import { language, setLanguage, text } from './i18n';
import { recall, remember } from './menu';
import { type NationPicker, nationKey } from './nations';
import { inviteLink, RoomLine, socketUrl, type Trouble } from './room';
import type { Ticket } from './session';

const NAME_KEY = 'kala.name';
/** Huruf terbanyak dalam nama. Server memotong dan menyaringnya lagi (`TEK-21`). */
const NAME_LENGTH = 16;

type Stage = 'closed' | 'entry' | 'knocking' | 'room';

/** Menyusun ulang sebuah kotak hanya kalau isinya berubah, supaya daftar pilihan yang sedang dibuka tidak tertutup. */
function refill(box: HTMLElement, key: unknown, build: () => Node[]): void {
  const shown = JSON.stringify([language(), key]);
  if (box.dataset.shown === shown) return;
  box.dataset.shown = shown;
  redraw(box, ...build());
}

export class Lobby {
  private readonly root = find('lobby', HTMLElement);
  private readonly line: RoomLine;
  private stage: Stage = 'closed';
  /** Ruang di tautan undangan, atau kosong kalau akan membuat ruang baru. */
  private code: string | undefined;
  private view: RoomView | undefined;
  private trouble: Trouble | undefined;
  private connected = false;
  /** Laga terakhir yang sudah dibuka di halaman ini. Yang ditinggalkan tidak dibuka lagi dengan sendirinya. */
  private played = 0;

  private readonly notice = make('p', 'problem');
  private readonly invite = make('div');
  private readonly seats = make('ul', 'chairs');
  private readonly adding = make('div', 'options');
  private readonly plan = make('p', 'status');
  private readonly choices = make('div', 'plan-fields');
  private readonly details = make('details', 'field');
  private readonly launch = make('div', 'launch');
  private readonly room = make(
    'div', 'room', this.notice, this.invite, this.plan, this.seats, this.adding, this.details, this.launch,
  );

  constructor(
    private readonly plans: PlanFields,
    private readonly levels: readonly LevelChoice[],
    private readonly picker: NationPicker,
    private readonly actions: {
      /** Masuk ke laga yang baru dimulai, atau kembali ke laga yang masih berjalan. */
      play(ticket: Ticket): void;
      /** Bangsa pilihan terakhir pemain ini. */
      nation(): string;
      read(): void;
      leave(): void;
      translate(): void;
    },
  ) {
    this.notice.setAttribute('role', 'alert');
    this.line = new RoomLine(socketUrl(document.baseURI, 'lobby'), BUILD, {
      room: (view) => this.enter(view),
      refused: (why) => {
        [this.stage, this.view, this.trouble] = ['entry', undefined, why];
        this.draw();
      },
      connected: (on) => {
        this.connected = on;
        this.draw();
      },
    });
  }

  get isOpen(): boolean {
    return this.stage !== 'closed';
  }

  /** `code` dari tautan undangan. Yang masih memegang kursinya langsung masuk. */
  open(code?: string): void {
    [this.code, this.trouble, this.stage] = [code, undefined, 'entry'];
    if (code !== undefined && RoomLine.knows(code)) this.knock();
    this.show();
  }

  show(): void {
    this.root.hidden = false;
    this.draw();
    this.root.querySelector<HTMLElement>('.name, .primary')?.focus({ preventScroll: true });
  }

  hide(): void {
    this.root.hidden = true;
  }

  private close(): void {
    this.line.leave();
    [this.stage, this.view, this.code] = ['closed', undefined, undefined];
    this.hide();
    this.address(undefined);
    this.actions.leave();
  }

  /** Alamat halaman memuat kode ruangnya, jadi memuat ulang halaman kembali ke sini. */
  private address(code: string | undefined): void {
    const url = new URL(location.href);
    if (code) url.searchParams.set('room', code);
    else url.searchParams.delete('room');
    // `?gl` harus tetap `?gl`, bukan `?gl=`.
    history.replaceState(null, '', url.href.replace(/=(?=&|$)/g, ''));
  }

  private knock(): void {
    const name = recall(NAME_KEY) ?? '';
    [this.stage, this.trouble] = ['knocking', undefined];
    if (this.code === undefined) this.line.create(name, this.actions.nation());
    else this.line.join(this.code, name, this.actions.nation());
    this.draw();
  }

  private enter(view: RoomView): void {
    const first = this.stage !== 'room';
    [this.view, this.stage, this.trouble] = [view, 'room', undefined];
    if (first) this.address(view.code);
    this.code = view.code;
    this.draw();
    if (view.playing && view.round !== this.played) this.play(view);
  }

  private play(view: RoomView): void {
    this.played = view.round;
    this.actions.play({ url: socketUrl(document.baseURI, 'match'), build: BUILD, token: view.token });
  }

  private ask(ask: Ask): void {
    this.line.ask(ask);
  }

  private draw(): void {
    if (this.stage === 'closed') return;
    const title = make('h2', '', text(this.stage === 'room' ? 'lobby-title' : this.code ? 'lobby-invited' : 'menu-together'));
    if (this.stage === 'room' && this.view) {
      this.drawRoom(this.view);
      if (!this.room.isConnected || this.root.firstElementChild?.textContent !== title.textContent) {
        this.root.replaceChildren(title, this.room);
      }
    } else if (this.stage === 'knocking') {
      this.root.replaceChildren(title, make('p', 'status', text('lobby-knocking')), this.foot());
    } else {
      this.root.replaceChildren(title, ...this.entry(), this.foot());
    }
  }

  private foot(): HTMLElement {
    const tongue = button('plain', () => {
      setLanguage(language() === 'id' ? 'en' : 'id');
      this.actions.translate();
    }, text('language-switch'));
    tongue.setAttribute('aria-label', text('language-switch-label'));
    return make(
      'div', 'foot', button('plain', () => this.actions.read(), text('library-title')), tongue,
      button('plain', () => this.close(), text(this.stage === 'room' ? 'lobby-leave' : 'lobby-back')),
    );
  }

  // --- Sebelum masuk: nama, lalu membuat ruang atau menerima undangan

  private nameInput(value: string, done: (name: string) => void): HTMLInputElement {
    const input = make('input', 'name');
    Object.assign(input, { type: 'text', maxLength: NAME_LENGTH, value, autocomplete: 'nickname', spellcheck: false });
    input.placeholder = text('lobby-name-hint');
    input.setAttribute('aria-label', text('lobby-name'));
    input.addEventListener('change', () => {
      remember(NAME_KEY, input.value.trim());
      done(input.value);
    });
    return input;
  }

  private entry(): Node[] {
    const input = this.nameInput(recall(NAME_KEY) ?? '', () => undefined);
    const go = (code: string | undefined): void => {
      remember(NAME_KEY, input.value.trim());
      this.code = code;
      this.knock();
    };
    input.addEventListener('keydown', (event) => {
      if (event.key === 'Enter') go(this.code);
    });
    const problem = make('p', 'problem', this.trouble ? text(this.trouble === 'unreachable' ? 'lobby-unreachable' : `refused-${this.trouble}`) : '');
    problem.setAttribute('role', 'alert');
    problem.hidden = !this.trouble;
    const own = button('primary', () => go(undefined), text('lobby-create'));
    const join = button('primary', () => go(this.code), text('lobby-join'));
    const other = button('plain', () => go(undefined), text('lobby-create-own'));
    return [
      make('p', 'tagline', text(this.code ? 'lobby-invited-about' : 'lobby-about')), problem,
      make('fieldset', 'field', make('legend', '', text('lobby-name')), input, make('p', 'status', text('lobby-name-about'))),
      ...(this.code ? [join, other] : [own]),
    ];
  }

  // --- Di dalam ruang

  private drawRoom(view: RoomView): void {
    const leads = view.seat === view.host;
    const own = view.seats[view.seat];
    const [locked, wanted] = [view.playing || !this.connected, recall(NAME_KEY) ?? ''];
    const notice = !this.connected ? 'lobby-lost' : own?.name === '' && wanted !== '' ? 'lobby-name-refused' : undefined;
    this.notice.hidden = notice === undefined;
    refill(this.notice, notice, () => (notice ? [new Text(text(notice))] : []));
    refill(this.invite, view.code, () => [this.invitation(view.code)]);
    this.drawSeats(view, leads, locked);

    const free = view.most - view.seats.length;
    this.adding.hidden = !leads || view.playing;
    refill(this.adding, [free > 0, locked], () => {
      const add = button('option', () => this.ask({ type: 'addBot', level: this.levels[0]?.id ?? '' }), text('lobby-add-bot'));
      add.disabled = locked || free <= 0;
      return [add];
    });
    const { size: map, kind, ages, crisis } = view;
    const plan = { map, kind, ages, crisis };
    refill(this.plan, plan, () => [make('strong', '', text('lobby-plan')), new Text(`: ${this.plans.describe(plan)}`)]);
    this.details.hidden = !leads || view.playing;
    refill(this.choices, [plan, view.seats.length], () => this.plans.draw(plan, view.seats.length, (next) => {
      if (next.ages) this.ask({ type: 'ages', from: next.ages[0], to: next.ages[1] });
      else if (next.crisis !== undefined) this.ask({ type: 'crisis', on: next.crisis });
      else this.ask({ type: 'map', size: next.map ?? map, kind: next.kind ?? kind });
    }));
    refill(this.details, 0, () => [make('summary', '', text('lobby-plan-change')), this.choices]);
    refill(this.launch, [view.playing, leads, view.problem, own?.ready, locked], () => this.start(view, leads, own));
  }

  private invitation(code: string): HTMLElement {
    const link = make('input', 'link');
    Object.assign(link, { type: 'text', readOnly: true, value: inviteLink(document.baseURI, code) });
    link.setAttribute('aria-label', text('lobby-link'));
    link.addEventListener('focus', () => link.select());
    const status = make('p', 'status', text('lobby-link-about'));
    status.setAttribute('role', 'status');
    const copy = button('option', () => {
      const told = (key: string): void => status.replaceChildren(text(key));
      // Papan klip hanya ada di HTTPS. Di luar itu tautannya dipilih, tinggal disalin sendiri.
      const copied = navigator.clipboard?.writeText(link.value) ?? Promise.reject(new Error('tanpa papan klip'));
      copied.then(() => told('lobby-copied')).catch(() => {
        link.focus();
        told('lobby-copy-self');
      });
    }, text('lobby-copy'));
    return make('fieldset', 'field', make('legend', '', text('lobby-link')), make('div', 'options', link, copy), status);
  }

  /** Hanya baris yang berubah yang disusun ulang. */
  private drawSeats(view: RoomView, leads: boolean, locked: boolean): void {
    while (this.seats.childElementCount > view.seats.length) this.seats.lastElementChild?.remove();
    let bots = 0;
    view.seats.forEach((seat, index) => {
      if (seat.level !== '') bots += 1;
      const bot = bots;
      const row = this.seats.children[index] ?? this.seats.appendChild(make('li', 'chair'));
      if (!(row instanceof HTMLElement)) return;
      const role = { own: index === view.seat, host: index === view.host, leads, locked };
      refill(row, [seat, index, role, bot, view.teams], () => this.chair(view, seat, index, role, bot));
    });
  }

  private chair(
    view: RoomView, seat: SeatView, index: number, role: { own: boolean; host: boolean; leads: boolean; locked: boolean }, bot: number,
  ): Node[] {
    const isBot = seat.level !== '';
    const mine = role.own || (role.leads && isBot);
    const name = isBot ? text('menu-seat-bot', { number: bot }) : seat.name || text('player', { number: index + 1 });
    const label = (key: string): string => `${text(key)}, ${name}`;

    const tags = [...(role.host ? ['lobby-host'] : []), ...(role.own ? ['lobby-you'] : [])].map((key) => make('small', '', text(key)));
    const state = isBot || (role.host && seat.online) ? undefined : !seat.online ? 'lobby-away' : seat.ready ? 'lobby-ready' : 'lobby-not-ready';
    if (state) tags.push(make('small', state === 'lobby-away' ? 'bad' : state === 'lobby-ready' ? 'good' : '', text(state)));
    const title = role.own && !role.locked
      ? this.nameInput(seat.name, (wanted) => this.ask({ type: 'name', name: wanted }))
      : make('strong', '', name);
    const head = make('div', 'chair-head', title, ...tags);
    if (role.leads && !role.own) {
      const remove = button('small', () => this.ask({ type: 'remove', seat: index }), '×');
      remove.setAttribute('aria-label', label(isBot ? 'lobby-remove-bot' : 'lobby-remove'));
      remove.disabled = role.locked;
      head.append(remove);
    }

    const nation = button('option', () => this.picker.open(name, seat.nation, (picked) => {
      this.ask({ type: 'nation', seat: index, nation: picked });
    }), text(nationKey(seat.nation)));
    nation.setAttribute('aria-label', `${label('lobby-nation')}: ${text(nationKey(seat.nation))}`);
    nation.disabled = !mine || role.locked;
    const pick = (key: string, options: readonly (readonly [string, string])[], now: string, set: (value: string) => void) => {
      const element = make('select');
      element.setAttribute('aria-label', label(key));
      element.append(...options.map(([value, shown]) => new Option(shown, value, false, value === now)));
      element.disabled = !mine || role.locked;
      element.addEventListener('change', () => set(element.value));
      return element;
    };
    const teams = Array.from({ length: view.teams + 1 }, (_, team) =>
      [String(team), team === 0 ? text('lobby-alone') : text('lobby-team', { number: team })] as const);
    const picks = make('div', 'chair-picks', nation, pick('lobby-teams', teams, String(seat.team), (team) => {
      this.ask({ type: 'team', seat: index, team: Number(team) });
    }));
    if (isBot) {
      const levels = this.levels.map(({ id }) => [id, text(`level-${id}`)] as const);
      picks.append(pick('menu-level', levels, seat.level, (level) => this.ask({ type: 'level', seat: index, level })));
    }
    return [head, picks];
  }

  private start(view: RoomView, leads: boolean, own: SeatView | undefined): Node[] {
    const status = (key: string): HTMLElement => make('p', 'status', text(key));
    if (view.playing) return [status('lobby-playing'), button('primary', () => this.play(view), text('lobby-return')), this.foot()];
    if (leads) {
      const go = button('primary', () => this.ask({ type: 'start' }), text('menu-start'));
      go.disabled = view.problem !== null || !this.connected;
      return [status(view.problem ? `problem-${view.problem}` : 'lobby-all-ready'), go, this.foot()];
    }
    const ready = own?.ready ?? false;
    const toggle = button('primary', () => this.ask({ type: 'ready', ready: !ready }), text(ready ? 'lobby-unready' : 'lobby-ready-now'));
    toggle.setAttribute('aria-pressed', String(ready));
    toggle.disabled = !this.connected;
    return [status(ready ? 'lobby-wait-host' : 'lobby-teams-about'), toggle, this.foot()];
  }

  translate(): void {
    this.draw();
  }
}
