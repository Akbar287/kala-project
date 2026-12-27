// Titik awal halaman: memuat aset, lalu berpindah antara menu dan pertandingan.
import './style.css';
import type { Setup } from './generated/messages';
import artUrl from './generated/pkg/art.bin?url';
import dataUrl from './generated/pkg/core.bin?url';
import init, { Art, age_choices, kind_choices, lesson_choices, level_choices, map_choices } from './generated/pkg/kala_client/kala_client.js';
import { drawLots, RANDOM } from './choose';
import { find } from './dom';
import { type KindChoice, type LevelChoice, PlanFields } from './fields';
import { Hud, type Team } from './hud';
import { clock, language, setLanguage, text } from './i18n';
import { Icons } from './icons';
import { attachInput, type Controls } from './input';
import { Library } from './library';
import { Lobby } from './lobby';
import { Match } from './match';
import { type Choice, Menu, Notice, StatsLine } from './menu';
import { fileName, inspectRecord, listReplays, type Replay, splitReport } from './replays';
import { download, inspect, listSaves, type SaveFile } from './saves';
import { loadTexts, readNations } from './packs';
import { setNames } from './players';
import { invitedTo } from './room';
import { type Assets, type Beginning, GpuUnavailable, Refused, Session, type Ticket } from './session';

const query = new URLSearchParams(location.search);
/** Batas atas parameter alamat. Simulasi menyesuaikannya dengan data. */
const LAST_AGE = 10;
/** Pertandingan di belakang menu mulai dari menit ke-10, saat kotanya sudah ramai. */
const BACKDROP_START = 6000;
/** Keluar ke menu tidak boleh tertahan oleh penyimpanan browser yang macet. */
const SAVE_PATIENCE = 2000;

function setting(name: string, fallback: number, max: number): number {
  const value = Number.parseInt(query.get(name) ?? '', 10);
  return Number.isFinite(value) ? Math.min(Math.max(value, 0), max) : fallback;
}

const randomSeed = (): number => crypto.getRandomValues(new Uint32Array(1))[0] ?? 1;

/** Pertandingan langsung dari alamat, untuk pengujian: `?play`, `&nations=IDN,MNG`, `?watch`, `?crowd=1000`, `?battle=1600`,
 * `?lesson=0` untuk satu pelajaran, `&calm` untuk mematikan Jam Krisis, dan `&combined` untuk menambah kapal dan pesawat ke pertempuran itu. */
function setupFromQuery(): Setup | undefined {
  const seed = setting('seed', 2026, 2 ** 31);
  const players = setting('players', 2, 8);
  const ages: [number, number] = [setting('from', 1, LAST_AGE), setting('to', LAST_AGE, LAST_AGE)];
  const nations = (query.get('nations') ?? '').split(',');
  // `&levels=hard,relaxed` untuk pemain kedua dan seterusnya. Yang terakhir berlaku untuk sisanya.
  const named = (query.get('levels') ?? 'easy').split(',');
  const levels = Array.from({ length: players }, (_, seat) => named[Math.max(0, seat - 1)] ?? named.at(-1) ?? 'easy');
  const match = { seed, size: setting('size', 0, 2), kind: setting('kind', 0, 7), players, levels, ages, nations, crisis: !query.has('calm') };
  if (query.has('play')) return { type: 'match', ...match };
  if (query.has('watch')) return { type: 'watch', ...match };
  if (query.has('lesson')) return { type: 'lesson', index: setting('lesson', 0, 255) };
  const map_size = setting('map', 256, 256);
  if (query.has('battle')) {
    // Jumlahnya untuk semua pemain, seperti di anggaran §14.1.
    const sides = Math.max(2, setting('players', 8, 8));
    const units = Math.floor(setting('battle', 1600, 6400) / sides);
    return { type: 'battle', seed, map_size, units, players: sides, combined: query.has('combined') };
  }
  if (query.has('crowd') || query.has('report')) {
    return { type: 'crowd', seed, map_size, units: setting('crowd', 1000, 6400) };
  }
  return undefined;
}

async function load(url: string): Promise<ArrayBuffer> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return response.arrayBuffer();
}

function teamsOf(art: Art): Team[] {
  const values = [...art.players()];
  const teams: Team[] = [];
  for (let index = 0; index < values.length; index += 2) {
    const [colour = 0, pattern = 0] = values.slice(index, index + 2);
    teams.push({
      colour: `#${colour.toString(16).padStart(6, '0')}`,
      pattern: Array.from({ length: 9 }, (_, cell) => ((pattern >> (8 - cell)) & 1) === 1),
    });
  }
  return teams;
}

class App {
  readonly world = find('world', HTMLElement);
  private readonly hud: Hud;
  private readonly menu: Menu;
  private readonly library: Library;
  readonly lobby: Lobby;
  private readonly stats = new StatsLine();
  private readonly showsStats = query.has('stats') || query.has('report');
  private match: Match | undefined;
  /** Pertandingan bot yang berjalan di belakang menu. */
  private backdrop: Session | undefined;
  private setup: Setup | undefined;
  readonly kinds: readonly KindChoice[];
  private readonly levels: readonly LevelChoice[];
  private readonly lessons: readonly string[];
  private readonly moveCamera: (elapsed: number) => void;
  onFrame: ((frameMs: number, drawMs: number) => void) | undefined;
  /** Berubah tiap kali layar berganti, supaya pemuatan yang terlambat tidak menimpa yang baru. */
  private turn = 0;

  constructor(
    private readonly assets: Assets,
    private readonly icons: Icons,
    private readonly notice: Notice,
  ) {
    const now = (run: (match: Match) => void): void => {
      if (this.match) run(this.match);
    };
    const ages = age_choices(new Uint8Array(assets.data));
    this.library = new Library(assets, ages);
    this.hud = new Hud(icons, teamsOf(assets.art), ages, {
      press: (command) => now((match) => match.press(command)),
      begin: (mode, key, build, radius) => now((match) => match.begin(mode, key, build, radius)),
      cancel: () => now((match) => match.cancel()),
      lookAt: (x, y) => now((match) => match.lookAt(x, y)),
      orderAt: (x, y) => now((match) => match.orderAt(x, y)),
      selectIdle: () => now((match) => match.selectIdle()),
      selectArmy: () => now((match) => match.selectArmy()),
      recall: (group) => now((match) => match.recall(group)),
      toggleQueue: () => this.match?.toggleQueue() ?? false,
      togglePause: () => now((match) => match.togglePause()),
      openMenu: () => this.openPause(),
      resume: () => now((match) => match.setPaused(false)),
      skip: () => now((match) => match.session.skip()),
      tell: (say) => now((match) => match.tell(say)),
      seek: (tick) => now((match) => match.session.seek(tick)),
      setSpeed: (speed) => now((match) => match.session.setSpeed(speed)),
      watchAs: (player) => now((match) => match.session.watchAs(player)),
      pointAt: (place) => now((match) => match.pointAt(place)),
    });
    const maps = map_choices(new Uint8Array(assets.data)).map((line) => {
      const [id = '', size, players] = line.split(':');
      return { id, size: Number(size), players: Number(players) };
    });
    this.kinds = kind_choices(new Uint8Array(assets.data)).map((line) => {
      const [id = '', overseas] = line.split(':');
      return { id, overseas: overseas === '1' };
    });
    this.levels = level_choices(new Uint8Array(assets.data)).map((line) => {
      const [id = '', income] = line.split(':');
      return { id, income: Number(income) };
    });
    this.lessons = lesson_choices(new Uint8Array(assets.data));
    const plans = new PlanFields(maps, this.kinds, ages);
    this.menu = new Menu(plans, assets.nations, this.levels, this.lessons, {
      play: (choice) => this.playChoice(choice),
      learn: (lesson) => void this.play({ type: 'lesson', index: Math.max(0, this.lessons.indexOf(lesson)) }),
      together: () => {
        this.menu.hideStart();
        this.lobby.open();
      },
      resume: () => now((match) => match.isShared || match.setPaused(false)),
      pause: () => now((match) => match.setPaused(true)),
      resign: () => now((match) => match.resign()),
      leave: () => void this.leave(),
      again: () => {
        // Simpanan tidak mencatat pilihan menunya, jadi yang dipakai pilihan terakhir di menu.
        if (this.setup && 'seed' in this.setup) void this.play({ ...this.setup, seed: randomSeed() });
        else this.playChoice(this.menu.chosen);
      },
      load: (save) => void this.resume(save),
      openFile: (file) => void this.openFile(file),
      watch: (replay) => void this.watch(replay),
      watchLast: () => void this.watchLast(),
      keep: ({ info, bytes }) => download(bytes, fileName(info)),
      report: () => void splitReport().then((bytes) => bytes && download(bytes, 'kala-split.kala')),
      save: async () => (await this.match?.session.save('kept'))?.done ?? false,
      download: () => void this.downloadSave(),
      translate: () => this.translate(),
      read: (code) => this.library.open(code ?? this.match?.session.nations[this.match.session.player] ?? this.menu.chosen.nations[0] ?? ''),
    });
    this.lobby = new Lobby(plans, this.levels, this.menu.picker, {
      play: (ticket) => void this.playTogether(ticket),
      nation: () => this.menu.favourite,
      read: () => this.library.open(this.menu.chosen.nations[0] ?? ''),
      leave: () => this.menu.showStart(),
      translate: () => {
        this.menu.translate();
        this.translate();
      },
    });
    const controls: Controls = {
      pan: (dx, dy) => now((match) => match.pan(dx, dy)),
      zoom: (factor, x, y) => now((match) => match.zoom(factor, x, y)),
      select: (at, add, same) => now((match) => match.select(at, add, same)),
      selectBox: (from, to, add) => now((match) => match.selectBox(from, to, add)),
      ping: (at) => this.match?.ping(at) ?? false,
      order: (at, queued) => now((match) => match.order(at, queued)),
      tap: (at, same) => now((match) => match.tap(at, same)),
      hover: (at, pressed) => now((match) => match.hover(at, pressed)),
      band: (from, to) => now((match) => match.band(from, to)),
      isPlacing: () => this.match?.isPlacing() ?? false,
      key: (event) => this.match?.key(event) ?? false,
    };
    this.moveCamera = attachInput(this.world, controls);
    new ResizeObserver(() => (this.match?.session ?? this.backdrop)?.fit()).observe(this.world);
    // Pemain yang membuka tab lain tidak boleh kalah karena tidak melihat.
    document.addEventListener('visibilitychange', () => {
      // Laga bersama tidak berhenti karena satu orang membuka tab lain.
      if (!document.hidden || !this.isPlaying || this.match?.isShared) return;
      // Browser ponsel sering menutup tab yang tidak terlihat.
      void this.match?.session.save('auto');
      if (!this.match?.paused) this.openPause();
    });
    this.translate();
    requestAnimationFrame((time) => this.frame(time, time));
  }

  get session(): Session | undefined {
    return this.match?.session;
  }

  private translate(): void {
    this.world.setAttribute('aria-label', text('world-label'));
    this.hud.translate();
    this.notice.translate();
    this.library.translate();
    this.lobby.translate();
    // Teks bangsa yang sedang bermain dimuat per bahasa.
    const { match } = this;
    if (match) void loadTexts(match.session.nations).then(() => this.match === match && this.hud.translate());
  }

  private openPause(): void {
    if (!this.match) return;
    const { match } = this;
    const running = match.panel?.ending == null;
    if (match.isShared) {
      this.menu.openShared(running && !match.paused ? match.pauses : 0);
      return;
    }
    if (running) match.setPaused(true);
    this.menu.openPause(running && this.isPlaying, match.panel?.lesson?.id, match.session.replay !== undefined);
  }

  /** Laga yang dimainkan orang, baru atau dari simpanan. Hanya ini yang disimpan (`TEK-17`). */
  private get isPlaying(): boolean {
    return this.match !== undefined && !this.match.session.replay && (this.setup === undefined || this.setup.type === 'match' || this.setup.type === 'lesson');
  }

  private async leave(): Promise<void> {
    const { turn } = this;
    const { match } = this;
    if (match && this.isPlaying) {
      const patience = new Promise((resolve) => setTimeout(resolve, SAVE_PATIENCE));
      // Laga bersama tidak bisa dilanjutkan sendirian, tetapi bisa ditonton ulang.
      const saving = [match.session.save('record'), ...(match.isShared ? [] : [match.session.save('auto')])];
      await Promise.race([Promise.all(saving), patience]);
    }
    if (turn === this.turn) this.showMenu();
  }

  private async downloadSave(): Promise<void> {
    const saved = await this.match?.session.save('file');
    const time = clock((this.match?.panel?.tick ?? 0) / 10).replaceAll(':', '-');
    if (saved?.file) download(saved.file, `kala-${time}.kala`);
  }

  private async openFile(file: File): Promise<void> {
    const bytes = await file.arrayBuffer();
    try {
      // Rekaman punya penanda sendiri. Yang bukan rekaman dicoba sebagai simpanan.
      let replay: Replay | undefined;
      try {
        replay = inspectRecord(bytes);
      } catch (error) {
        if (!(error instanceof Error) || error.message !== 'save-error-other') throw error;
      }
      await (replay ? this.watch(replay) : this.resume(inspect(this.assets.data, bytes)));
    } catch (error) {
      this.menu.refuseFile(error instanceof Error ? error.message : 'save-error-damaged');
    }
  }

  private playChoice({ rivals, map, kind, ages, nations: wanted, levels: rivalLevels, crisis }: Choice): void {
    const nations = drawLots(wanted.slice(0, rivals + 1), this.assets.nations, Math.random);
    // Kursi pemain sendiri tidak punya tingkat.
    const levels = ['', ...rivalLevels.slice(0, rivals)];
    void this.play({ type: 'match', seed: randomSeed(), size: map, kind, players: rivals + 1, levels, ages, nations, crisis });
  }

  private clear(): void {
    this.match?.close();
    this.backdrop?.close();
    this.match = undefined;
    this.backdrop = undefined;
    this.hud.visible = false;
  }

  play(setup: Setup): Promise<void> {
    const kind = 'kind' in setup ? setup.kind : undefined;
    return this.launch({ setup, skip: setting('skip', 0, 60_000) }, setup, kind, 'levels' in setup ? setup.levels : []);
  }

  /** Laga bersama (§12.7), baru dimulai atau yang tadi ditinggalkan. */
  playTogether(ticket: Ticket): Promise<void> {
    return this.launch({ ticket }, undefined, undefined, []);
  }

  /** Menonton ulang satu rekaman (`TEK-18`). */
  watch({ info, bytes }: Replay): Promise<void> {
    return this.launch({ record: bytes, info }, undefined, undefined, []);
  }

  private async watchLast(): Promise<void> {
    await this.match?.session.save('record');
    const [last] = await listReplays();
    if (last) await this.watch(last);
    else this.showMenu();
  }

  private resume(save: SaveFile): Promise<void> {
    return this.launch({ file: save.bytes, nations: save.info.nations }, undefined, save.info.map_kind, save.info.levels);
  }

  private async launch(
    beginning: Beginning, setup: Setup | undefined, wantedKind: number | undefined, wantedLevels: readonly string[],
  ): Promise<void> {
    this.turn += 1;
    const { turn } = this;
    this.clear();
    this.menu.hideStart();
    this.lobby.hide();
    this.menu.closeEnd();
    this.notice.set('loading');
    this.setup = setup;
    try {
      const session = await this.open(beginning, Math.max(1, setting('speed', 1, 50)));
      if (turn !== this.turn) return session.close();
      const { player, shared, replay } = session;
      const info = shared ?? replay;
      const kit = this.assets.nations.find((nation) => nation.code === session.nations[player])?.kit;
      await this.icons.use(session.art, player, kit);
      if (turn !== this.turn) return session.close();
      this.notice.set(undefined);
      const type = setup?.type ?? 'match';
      const [kind, levels] = info ? [info.map_kind, info.levels] : [wantedKind, wantedLevels];
      setNames(info?.names ?? []);
      const overseas = kind !== undefined && (this.kinds[kind]?.overseas ?? false);
      const rivals = levels.map((id) => this.levels.find((level) => level.id === id));
      this.hud.reset(type === 'match' && !replay, overseas, session.nations, rivals, shared, replay);
      this.hud.visible = type === 'match' || type === 'watch' || type === 'lesson';
      const match = new Match(session, this.hud, this.world);
      session.onAutosave = (done) => {
        if (done) return;
        // Sekali saja. Laga tetap bisa diunduh dari menu jeda.
        session.onAutosave = undefined;
        match.alerts([{ key: 'alert-not-saved', item: null, player: null, amount: null, at: null }]);
      };
      match.onMenu = () => this.openPause();
      match.onGone = (why) => this.menu.openGone(why);
      if (!replay) match.onEnd = (won, fallen) => {
        const recording = session.save('record');
        const { panel } = match;
        const { resigned } = match;
        if (panel?.lesson) {
          this.menu.openLessonEnd({ id: panel.lesson.id, done: panel.lesson.finished });
          return;
        }
        this.menu.openEnd({
          shared: match.isShared, won, fallen, resigned, duration: clock((panel?.tick ?? 0) / 10), age: panel?.age ?? '',
          allied: panel !== undefined && panel.winner !== panel.player,
          ending: panel?.ending ?? null, nobody: panel !== undefined && panel.ending !== null && panel.winner === null,
          scores: panel?.players.map((player) => player.score) ?? [],
        });
        // Laga bersama yang masih berjalan tidak ditinggalkan demi rekamannya.
        if (match.isShared && !panel?.ending) return;
        void recording.then(({ done }) => {
          if (done && this.match === match) this.menu.offerReplay();
        });
      };
      this.match = match;
      this.hud.setPaused(false);
      if (match.panel) match.receivePanel(match.panel);
      this.world.focus({ preventScroll: true });
    } catch (error) {
      this.fail(error);
    }
  }

  private open(beginning: Beginning, speed: number): Promise<Session> {
    const { turn } = this;
    const wanted = (): boolean => turn === this.turn;
    return Session.open(this.assets, beginning, this.world, { speed, forceGl: query.has('gl'), wanted });
  }

  fail(error: unknown): void {
    if (error instanceof Refused) {
      this.notice.set(undefined);
      this.showMenu();
      this.menu.openGone(error.message);
      return;
    }
    console.error(error);
    this.notice.set(error instanceof GpuUnavailable ? 'error-gpu' : 'error-start');
  }

  showMenu(): void {
    this.turn += 1;
    const { turn } = this;
    this.clear();
    this.notice.set(undefined);
    if (this.lobby.isOpen) this.lobby.show();
    else this.menu.showStart();
    void listSaves(this.assets.data).then((saves) => turn === this.turn && this.menu.showSaves(saves));
    void Promise.all([listReplays(), splitReport()]).then(([replays, report]) => {
      if (turn === this.turn) this.menu.showReplays(replays, report !== undefined);
    });
    // Dua bot bertanding di belakang menu, jadi pemain langsung melihat permainannya.
    const nations = drawLots([RANDOM, RANDOM], this.assets.nations, Math.random);
    const setup: Setup = {
      type: 'watch', seed: randomSeed(), size: 0, kind: 0, players: 2, levels: ['easy', 'easy'], ages: [1, LAST_AGE], nations, crisis: false,
    };
    this.open({ setup, skip: BACKDROP_START }, 1)
      .then((session) => {
        if (turn !== this.turn) return session.close();
        this.backdrop = session;
        session.client.zoom(0.62, innerWidth / 2, innerHeight / 2);
      })
      .catch((error: unknown) => this.fail(error));
  }

  private counted = 0;
  private frames = 0;

  private frame(now: number, previous: number): void {
    requestAnimationFrame((time) => this.frame(time, now));
    const session = this.match?.session ?? this.backdrop;
    if (!session) return;
    const elapsed = Math.max(0, now - previous);
    if (this.match) {
      this.moveCamera(Math.min(elapsed, 100) / 1000);
    } else {
      const [x, y] = session.focus;
      const turn = now / 26_000;
      const calm = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 6;
      session.client.look_at(x + Math.sin(turn) * calm - 4, y + Math.cos(turn) * calm);
    }
    const before = performance.now();
    session.client.draw(before);
    this.onFrame?.(elapsed, performance.now() - before);
    if (this.match && this.hud.visible) this.hud.minimap.draw(session.client, session.size, before);
    session.restoreGpu((key) => this.notice.set(key));
    this.frames += 1;
    if (now - this.counted >= 500) {
      const fps = (this.frames * 1000) / (now - this.counted);
      const { client, tickMs } = session;
      if (this.showsStats) {
        this.stats.show({ fps, tickMs, units: client.unit_count(), backend: client.backend() });
      }
      this.frames = 0;
      this.counted = now;
    }
  }
}

async function start(): Promise<void> {
  setLanguage(language());
  const notice = new Notice();
  notice.set('loading');
  try {
    const [data, artBytes] = await Promise.all([load(dataUrl), load(artUrl), init()]);
    const art = new Art(new Uint8Array(artBytes));
    const icons = new Icons();
    await icons.use(art, 0);
    const app = new App({ data, art, nations: readNations(data) }, icons, notice);
    if (import.meta.env.DEV) Object.assign(window, { kala: app });
    const setup = setupFromQuery();
    const invited = invitedTo(location.search);
    if (invited !== undefined) app.lobby.open(invited);
    if (setup) await app.play(setup);
    else app.showMenu();
    if (import.meta.env.DEV && query.has('report')) {
      const { report } = await import('./report');
      await report(app, query.get('report') || 'tanpa-nama');
    }
  } catch (error) {
    console.error(error);
    notice.set('error-start');
  }
}

export type { App };
void start();
