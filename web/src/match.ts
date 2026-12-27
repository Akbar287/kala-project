// Pertandingan yang sedang dimainkan: pilihan, grup, dan arti setiap klik.
import type { Alert, OnlineEvent, Panel, PointMode } from './generated/messages';
import type { Hud } from './hud';
import { SLOT_KEYS } from './hud';
import type { Controls, Point } from './input';
import { lineOfCells } from './line';
import type { Listener, Session } from './session';
import { SAYINGS } from './signals';

/** Sama dengan `EntityId::FIRST_BUILDING`: nomor sebesar ini ke atas adalah bangunan. */
const SLOT_BITS = 20;
const FIRST_BUILDING = 2 ** 19;
const TILE = 1024;

const isBuilding = (id: number): boolean => id % 2 ** SLOT_BITS >= FIRST_BUILDING;

/** `signal` menunjuk tempat untuk pesan ke pemain lain (`UI-8`), jadi tidak sampai ke simulasi. */
export type AimMode = PointMode | 'signal';

/** Seberapa jauh laga ini sudah berakhir bagi pemainnya. Layar akhir dibuka lagi tiap kali nilainya naik. */
const enum Stage {
  Playing,
  /** Kotanya jatuh, tetapi rekan satu timnya masih bermain. */
  Fallen,
  /** Kalah lebih dulu, sedangkan laga bersamanya masih berjalan. */
  Beaten,
  Over,
}

interface Mode {
  mode: AimMode;
  key: string;
  build: [number, number] | null;
  /** Jari-jari yang terkena di sekitar kursor, petak. */
  radius: number | null;
  /** Sudah pernah dipakai, jadi klik berikutnya masuk antrean. */
  used: boolean;
}

/** Panel untuk penonton rekaman: semua angkanya tetap ada, tetapi tidak ada yang bisa diperintah. */
function onlyShown(panel: Panel): Panel {
  const { players, selection, console: ai } = panel;
  return {
    ...panel,
    buttons: [],
    idle_workers: [],
    players: players.map((player) => ({ ...player, deals: [] })),
    selection: selection && { ...selection, queue: selection.queue.map((item) => ({ ...item, cancel: null })) },
    console: ai && { ...ai, programs: [], controls: [] },
  };
}

export class Match implements Controls, Listener {
  panel: Panel | undefined;
  paused = false;
  resigned = false;
  /** `fallen`: kotanya jatuh, tetapi rekan satu timnya masih bermain. */
  onEnd: ((won: boolean, fallen: boolean) => void) | undefined;
  /** Server menutup laga bersama ini, dengan alasannya. */
  onGone: ((why: string) => void) | undefined;
  onMenu: (() => void) | undefined;
  /** Sisa jeda di laga bersama. */
  pauses = 0;
  private selection: number[] = [];
  private groups: number[][] = Array.from({ length: 9 }, () => []);
  private mode: Mode | undefined;
  private ghost: [number, number] | undefined;
  /** Petak terakhir selama tarikan ini, untuk tembok, rel, dan parit. */
  private lastCell: [number, number] | undefined;
  /** Tempat yang sudah diklik dan menunggu jawaban worker, dengan pilihan antreannya. */
  private readonly asked = new Map<string, { queued: boolean; keep: boolean }>();
  private queueNext = false;
  private idleTurn = 0;
  private stage = Stage.Playing;
  private lastPlace: [number, number] | undefined;
  private readonly bandBox = document.createElement('div');

  constructor(
    readonly session: Session,
    private readonly hud: Hud,
    world: HTMLElement,
  ) {
    this.bandBox.className = 'band';
    this.bandBox.hidden = true;
    world.append(this.bandBox);
    session.listen(this);
    session.onPlayback = (playback) => this.hud.showPlayback(playback);
    session.watch((status) => {
      const { paused, pauses } = status.state;
      this.pauses = pauses;
      // Yang sudah melihat akhirnya tidak menunggu siapa pun.
      this.hud.setStatus(this.stage === Stage.Over ? undefined : status);
      if (this.paused === (paused !== null)) return;
      this.paused = paused !== null;
      this.hud.setPaused(this.paused);
    }, (event) => this.hear(event));
  }

  /** Dimainkan bersama orang lain (§12.7). */
  get isShared(): boolean {
    return this.session.shared !== undefined;
  }

  private hear(event: OnlineEvent): void {
    if (event.type === 'split' && event.wrong) {
      this.alerts([{ key: 'alert-split', item: null, player: null, amount: null, at: null }]);
    }
    if (event.type === 'signal') this.listenTo(event);
    // Yang sudah melihat akhirnya tidak perlu tahu bahwa servernya sudah tutup.
    if (event.type === 'gone' && this.stage !== Stage.Over) this.onGone?.(event.why);
  }

  // --- Pesan antarpemain (`UI-8`)

  /** Mengirim satu pesan siap pakai. Yang menunjuk tempat menunggu tempatnya diklik. */
  tell(say: number): void {
    const saying = SAYINGS[say];
    if (!saying || !this.isShared) return;
    if (saying.aims) this.begin('signal', saying.key, null);
    else this.signal(say, null);
  }

  private signal(say: number, at: [number, number] | null): void {
    const { signals } = this.hud;
    if (!signals.maySend()) {
      this.hud.refuse('signals-slow', 'signals-slow');
      return;
    }
    this.session.signal(signals.toTeam, at, say);
    this.listenTo({ from: this.session.player, team: signals.toTeam, at, say });
  }

  private listenTo({ from, team, at, say }: { from: number; team: boolean; at: [number, number] | null; say: number }): void {
    if (!SAYINGS[say] || this.hud.signals.isMuted(from)) return;
    // Pesan dari perangkat lain tidak dipercaya begitu saja.
    const inside = (value: number): number => Math.min(Math.max(value / TILE, 0), this.session.size - 1);
    const place: [number, number] | null = at && [inside(at[0]), inside(at[1])];
    this.hud.say(from, say, place, team);
    if (!place) return;
    this.lastPlace = place;
    this.session.client.mark(place[0] * TILE, place[1] * TILE, false, performance.now());
  }

  /** Alt+klik menunjuk tempat tanpa membuka panel pesan. */
  ping(at: Point): boolean {
    if (!this.isShared || this.hud.signals.opener.hidden) return false;
    const [x, y] = this.session.client.ground(at.x, at.y) ?? [];
    if (x !== undefined && y !== undefined) this.signal(0, [x, y]);
    return true;
  }

  close(): void {
    this.bandBox.remove();
    this.session.close();
  }

  // --- Kabar dari simulasi

  /** Panel lengkap terakhir dari worker. */
  receivePanel(received: Panel): void {
    // Rekaman hanya ditonton, jadi tidak ada yang bisa diperintah.
    const panel = this.session.replay ? onlyShown(received) : received;
    this.panel = panel;
    this.hud.show(panel);
    // Kalah lebih dulu dari yang lain, atau semua langkah pelajarannya selesai.
    const out = panel.players[panel.player]?.defeated === true;
    const over = panel.ending !== null || panel.lesson?.finished === true || (out && !this.isShared);
    const stage = over ? Stage.Over : !out ? Stage.Playing : this.hasStandingMate(panel) ? Stage.Fallen : Stage.Beaten;
    // Panel pertama bisa datang sebelum layar akhirnya siap, misalnya dari simpanan laga yang sudah selesai.
    if (!this.onEnd || stage <= this.stage) return;
    this.stage = stage;
    if (over) this.hud.setStatus(undefined);
    this.cancel();
    this.onEnd(panel.won, stage === Stage.Fallen);
  }

  /** Masih ada rekan satu tim yang bermain, jadi pemain ini masih bisa ikut menang (§8.2). */
  private hasStandingMate({ player, players }: Panel): boolean {
    const teams = this.session.shared?.teams ?? [];
    const own = teams[player] ?? 0;
    return own > 0 && players.some((other, seat) => seat !== player && teams[seat] === own && !other.defeated);
  }

  alerts(alerts: Alert[]): void {
    this.hud.announce(alerts);
    const last = alerts.findLast((alert) => alert.at !== null)?.at;
    if (last) this.lastPlace = [last[0] / TILE, last[1] / TILE];
  }

  // --- Pilihan

  private choose(ids: number[], add = false): void {
    let next = ids;
    if (add) {
      const kept = this.selection.filter((id) => !ids.includes(id));
      // Shift+klik pada unit yang sudah terpilih melepasnya.
      next = ids.length === 1 && kept.length < this.selection.length ? kept : [...kept, ...ids];
      // Unit dan bangunan tidak dicampur dalam satu pilihan.
      const units = next.filter((id) => !isBuilding(id));
      if (units.length > 0) next = units;
    }
    // Yang menunggu tempat milik pilihan lama.
    if (this.mode) this.cancel();
    this.selection = next;
    this.session.select(next);
    this.hud.openPage(0);
  }

  private get commandsUnits(): boolean {
    const [first] = this.selection;
    if (this.session.replay) return false;
    return first !== undefined && !isBuilding(first) && this.session.client.is_own(first);
  }

  private get hasWorkers(): boolean {
    return this.panel?.buttons.some((button) => button.key === 'menu-economy') ?? false;
  }

  select(at: Point, add: boolean, same: boolean): void {
    if (this.mode) {
      // Tembok, rel, dan parit sudah didirikan saat tombol ditekan, supaya bisa ditarik berderet.
      if (!this.isLine) this.use(at, add);
      return;
    }
    const id = this.session.client.pick(at.x, at.y);
    if (id === undefined) {
      if (!add) this.choose([]);
    } else if (same && !isBuilding(id)) {
      this.choose([...this.session.client.pick_same(id)], add);
    } else {
      this.choose([id], add);
    }
  }

  selectBox(from: Point, to: Point, add: boolean): void {
    const ids = [...this.session.client.pick_box(from.x, from.y, to.x, to.y)];
    if (ids.length > 0 || !add) this.choose(ids, add);
  }

  selectIdle(): void {
    const idle = this.panel?.idle_workers ?? [];
    const id = idle[this.idleTurn % Math.max(idle.length, 1)];
    if (id === undefined) return;
    this.idleTurn += 1;
    this.choose([id]);
    this.jumpTo(id);
  }

  selectArmy(): void {
    this.choose([...this.session.client.army()]);
  }

  recall(group: number): void {
    const ids = this.groups[group - 1] ?? [];
    const alive = ids.filter((id) => this.session.client.position_of(id) !== undefined);
    const again = alive.length > 0 && alive.length === this.selection.length && alive.every((id) => this.selection.includes(id));
    const [first] = alive;
    if (again && first !== undefined) this.jumpTo(first);
    else if (alive.length > 0) this.choose(alive);
  }

  private assign(group: number): void {
    this.groups = this.groups.map((ids, index) => (index === group - 1 ? [...this.selection] : ids));
    this.hud.setGroups(this.groups.map((ids) => ids.length));
  }

  private jumpTo(id: number): void {
    const [x, y] = this.session.client.position_of(id) ?? [];
    if (x !== undefined && y !== undefined) this.lookAt(x, y);
  }

  // --- Perintah

  press(command: string): void {
    this.session.press(command);
  }

  /** Menunggu tempat di peta. Tombol yang sama ditekan lagi berarti batal, satu-satunya cara di layar sentuh. */
  begin(mode: AimMode, key: string, build: [number, number] | null, radius: number | null = null): void {
    if (this.mode?.key === key) {
      this.cancel();
      return;
    }
    this.mode = { mode, key, build, radius, used: false };
    this.ghost = undefined;
    this.session.client.hide_ghost();
    this.hud.setMode(mode, key);
  }

  cancel(): boolean {
    const active = this.mode !== undefined;
    this.mode = undefined;
    this.ghost = undefined;
    this.lastCell = undefined;
    this.asked.clear();
    this.session.client.hide_ghost();
    this.hud.setMode();
    return active;
  }

  isPlacing(): boolean {
    return this.mode !== undefined;
  }

  private get isLine(): boolean {
    return this.mode?.build?.[1] === 1;
  }

  /** Memakai mode yang sedang aktif di satu titik layar. `keep` membiarkan mode tetap aktif. */
  private use(at: Point, keep: boolean): void {
    const { mode } = this;
    const { client } = this.session;
    if (!mode) return;
    if (mode.build) {
      const [kind] = mode.build;
      const [x, y] = client.footprint(kind, at.x, at.y) ?? [];
      if (x !== undefined && y !== undefined) this.askToBuild(kind, x, y, keep);
      return;
    }
    const [x, y] = client.ground(at.x, at.y) ?? [];
    if (x === undefined || y === undefined) return;
    if (mode.mode === 'signal') {
      this.cancel();
      this.signal(SAYINGS.findIndex((saying) => saying.key === mode.key), [x, y]);
      return;
    }
    this.session.point(mode.mode, x, y, null, keep || this.queueNext || mode.used);
    client.mark(x, y, mode.mode === 'attack', performance.now());
    mode.used = true;
    if (!keep) this.cancel();
  }

  /** Bangunan baru didirikan setelah worker memastikan tempatnya boleh dipakai. */
  private askToBuild(kind: number, x: number, y: number, keep: boolean): void {
    const queued = keep || this.queueNext || this.mode?.used === true;
    this.asked.set(`${x},${y}`, { queued, keep });
    this.session.askGhost(kind, x, y);
  }

  order(at: Point, queued: boolean): void {
    if (this.cancel() || this.session.replay) return;
    const { client } = this.session;
    const [x, y] = client.ground(at.x, at.y) ?? [];
    if (x === undefined || y === undefined || this.selection.length === 0) return;
    const target = client.pick(at.x, at.y) ?? null;
    this.session.point('smart', x, y, target, queued || this.queueNext);
    client.mark(x, y, target !== null && !client.is_own(target), performance.now());
  }

  /** Perintah dari peta mini, dalam petak. */
  orderAt(x: number, y: number): void {
    const [px, py] = [Math.floor(x * TILE), Math.floor(y * TILE)];
    const attack = this.mode?.mode === 'attack';
    // Seperti klik kanan di peta: bidikan lain dibatalkan, dan pasukan yang terpilih tetap di tempat.
    if (!attack && this.cancel()) return;
    if (!this.commandsUnits) return;
    this.session.point(attack ? 'attack' : 'smart', px, py, null, this.queueNext);
    this.session.client.mark(px, py, attack, performance.now());
    this.cancel();
  }

  tap(at: Point, same: boolean): void {
    if (this.mode) {
      if (this.isLine) this.use(at, true);
      else this.use(at, false);
      return;
    }
    const { client } = this.session;
    const id = client.pick(at.x, at.y);
    const own = id !== undefined && client.is_own(id);
    // Bangunan sendiri yang butuh tenaga menerima pekerja; selain itu ketukan pada milik sendiri berarti memilih.
    const chooses = own && !(this.hasWorkers && client.takes_workers(id));
    if (this.commandsUnits && !chooses) this.order(at, false);
    else this.select(at, false, same);
  }

  toggleQueue(): boolean {
    this.queueNext = !this.queueNext;
    return this.queueNext;
  }

  hover(at: Point, pressed: boolean): void {
    if (this.mode?.radius) {
      const [x, y] = this.session.client.ground(at.x, at.y) ?? [];
      if (x !== undefined && y !== undefined) this.session.client.show_aim(x, y, this.mode.radius);
      return;
    }
    if (!this.mode?.build) return;
    const [kind] = this.mode.build;
    const [x, y] = this.session.client.footprint(kind, at.x, at.y) ?? [];
    if (x === undefined || y === undefined) return;
    if (this.ghost?.[0] !== x || this.ghost[1] !== y) {
      this.ghost = [x, y];
      this.session.askGhost(kind, x, y);
    }
    if (!this.isLine) return;
    if (!pressed) {
      this.lastCell = undefined;
      return;
    }
    // Mouse yang cepat melompati petak, jadi celahnya diisi supaya temboknya tidak berlubang.
    const from = this.lastCell;
    const cells = from ? lineOfCells(from, [x, y]) : [[x, y] as const];
    for (const [cellX, cellY] of cells) this.askToBuild(kind, cellX, cellY, true);
    this.lastCell = [x, y];
  }

  /** Jawaban worker untuk petak yang ditunjuk: boleh, atau alasan mengapa tidak. */
  showGhost(kind: number, x: number, y: number, refusal: string | null): void {
    const { mode } = this;
    if (mode?.build?.[0] !== kind) return;
    this.session.client.show_ghost(kind, x, y, refusal === null);
    const place = `${x},${y}`;
    const wish = this.asked.get(place);
    if (!wish) return;
    this.asked.delete(place);
    if (refusal !== null) {
      // Mode tetap aktif supaya pemain bisa langsung memilih tempat lain.
      if (!this.isLine) this.hud.refuse(refusal);
      return;
    }
    this.session.point('build', x * TILE, y * TILE, null, wish.queued || mode.used, kind);
    mode.used = true;
    if (!wish.keep) this.cancel();
  }

  band(from?: Point, to?: Point): void {
    this.bandBox.hidden = !from || !to;
    if (!from || !to) return;
    const { style } = this.bandBox;
    style.left = `${Math.min(from.x, to.x)}px`;
    style.top = `${Math.min(from.y, to.y)}px`;
    style.width = `${Math.abs(from.x - to.x)}px`;
    style.height = `${Math.abs(from.y - to.y)}px`;
  }

  // --- Kamera

  pan(dx: number, dy: number): void {
    this.session.client.pan(dx, dy);
  }

  zoom(factor: number, x: number, y: number): void {
    this.session.client.zoom(factor, x, y);
  }

  lookAt(x: number, y: number): void {
    const { mode } = this;
    if (mode?.mode === 'signal') {
      this.cancel();
      this.signal(SAYINGS.findIndex((saying) => saying.key === mode.key), [Math.floor(x * TILE), Math.floor(y * TILE)]);
      return;
    }
    this.session.client.look_at(x, y);
  }

  // --- Jeda dan papan ketik

  /** Lingkaran penunjuk pelajaran di peta (§8.2). */
  pointAt(place: readonly [number, number, number] | undefined): void {
    const { client } = this.session;
    if (place) client.show_guide(...place, matchMedia('(prefers-reduced-motion: reduce)').matches);
    else client.hide_guide();
  }

  setPaused(paused: boolean): void {
    this.session.pause(paused);
    // Di laga bersama, server yang memutuskan dan mengabari semua pemain.
    if (this.isShared) return;
    this.paused = paused;
    this.hud.setPaused(paused);
  }

  resign(): void {
    this.resigned = true;
    if (!this.isShared) this.setPaused(false);
    this.session.resign();
  }

  togglePause(): void {
    if (this.stage < Stage.Beaten) this.setPaused(!this.paused);
  }

  openMenu(): void {
    this.onMenu?.();
  }

  key(event: KeyboardEvent): boolean {
    const digit = /^(?:Digit|Numpad)([1-9])$/.exec(event.code)?.[1];
    if (digit && this.hud.signals.isOpen) {
      this.hud.signals.choose(Number(digit) - 1);
      return true;
    }
    if (digit) {
      // Alt+angka tersedia untuk browser yang memakai Ctrl+angka sendiri.
      if (event.ctrlKey || event.metaKey || event.altKey) this.assign(Number(digit));
      else this.recall(Number(digit));
      return true;
    }
    if (event.ctrlKey || event.metaKey || event.altKey) return false;
    const slot = SLOT_KEYS.findIndex((key) => event.code === `Key${key}`);
    if (slot >= 0) {
      this.hud.activate(slot);
      return true;
    }
    switch (event.code) {
      case 'Escape':
        if (this.cancel()) return true;
        if (this.hud.signals.isOpen) this.hud.signals.close();
        else if (this.hud.topicOpen) this.hud.openRival(undefined);
        else this.openMenu();
        return true;
      case 'Enter':
        if (!this.isShared) return false;
        this.hud.signals.toggle();
        return true;
      case 'KeyP':
        this.togglePause();
        return true;
      case 'Period':
        this.selectIdle();
        return true;
      case 'Comma':
        this.selectArmy();
        return true;
      case 'Space':
        if (this.lastPlace) this.lookAt(...this.lastPlace);
        else this.lookAt(...this.session.focus);
        return true;
      default:
        return false;
    }
  }
}
