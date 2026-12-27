// Titik awal halaman: memuat aset, lalu berpindah antara menu dan pertandingan.
import './style.css';
import type { Setup } from './generated/messages';
import artUrl from './generated/pkg/art.bin?url';
import dataUrl from './generated/pkg/core.bin?url';
import init, { Art, age_choices, kind_choices, lesson_choices, level_choices, map_choices } from './generated/pkg/kala_client/kala_client.js';
import { drawLots, RANDOM } from './choose';
import { find } from './dom';
import { Hud, type Team } from './hud';
import { clock, language, setLanguage, text } from './i18n';
import { Icons } from './icons';
import { attachInput, type Controls } from './input';
import { Library } from './library';
import { Match } from './match';
import { type Choice, type KindChoice, type LevelChoice, Menu, Notice, StatsLine } from './menu';
import { download, inspect, listSaves, type SaveFile } from './saves';
import { loadTexts, readNations } from './packs';
import { type Assets, type Beginning, GpuUnavailable, Session } from './session';

const query = new URLSearchParams(location.search);
const LOCAL_PLAYER = 0;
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
    this.menu = new Menu(maps, this.kinds, ages, assets.nations, this.levels, this.lessons, {
      play: (choice) => this.playChoice(choice),
      learn: (lesson) => void this.play({ type: 'lesson', index: Math.max(0, this.lessons.indexOf(lesson)) }),
      resume: () => now((match) => match.setPaused(false)),
      resign: () => now((match) => match.resign()),
      leave: () => void this.leave(),
      again: () => {
        // Simpanan tidak mencatat pilihan menunya, jadi yang dipakai pilihan terakhir di menu.
        if (this.setup && 'seed' in this.setup) void this.play({ ...this.setup, seed: randomSeed() });
        else this.playChoice(this.menu.chosen);
      },
      load: (save) => void this.resume(save),
      openFile: (file) => void this.openFile(file),
      save: async () => (await this.match?.session.save('kept'))?.done ?? false,
      download: () => void this.downloadSave(),
      translate: () => this.translate(),
      read: (code) => this.library.open(code ?? this.match?.session.nations[LOCAL_PLAYER] ?? this.menu.chosen.nations[0] ?? ''),
    });
    const controls: Controls = {
      pan: (dx, dy) => now((match) => match.pan(dx, dy)),
      zoom: (factor, x, y) => now((match) => match.zoom(factor, x, y)),
      select: (at, add, same) => now((match) => match.select(at, add, same)),
      selectBox: (from, to, add) => now((match) => match.selectBox(from, to, add)),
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
      if (!document.hidden || !this.isPlaying) return;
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
    // Teks bangsa yang sedang bermain dimuat per bahasa.
    const { match } = this;
    if (match) void loadTexts(match.session.nations).then(() => this.match === match && this.hud.translate());
  }

  private openPause(): void {
    if (!this.match) return;
    const running = this.match.panel?.ending == null;
    if (running) this.match.setPaused(true);
    this.menu.openPause(running && this.isPlaying, this.match.panel?.lesson?.id);
  }

  /** Laga yang dimainkan orang, baru atau dari simpanan. Hanya ini yang disimpan (`TEK-17`). */
  private get isPlaying(): boolean {
    return this.match !== undefined && (this.setup === undefined || this.setup.type === 'match' || this.setup.type === 'lesson');
  }

  private async leave(): Promise<void> {
    const { turn } = this;
    if (this.isPlaying) {
      const patience = new Promise((resolve) => setTimeout(resolve, SAVE_PATIENCE));
      await Promise.race([this.match?.session.save('auto'), patience]);
    }
    if (turn === this.turn) this.showMenu();
  }

  private async downloadSave(): Promise<void> {
    const saved = await this.match?.session.save('file');
    if (saved?.file) download(saved.file, this.match?.panel?.tick ?? 0);
  }

  private async openFile(file: File): Promise<void> {
    try {
      await this.resume(inspect(this.assets.data, await file.arrayBuffer()));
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

  private resume(save: SaveFile): Promise<void> {
    return this.launch({ file: save.bytes, nations: save.info.nations }, undefined, save.info.map_kind, save.info.levels);
  }

  private async launch(
    beginning: Beginning, setup: Setup | undefined, kind: number | undefined, levels: readonly string[],
  ): Promise<void> {
    this.turn += 1;
    const { turn } = this;
    this.clear();
    this.menu.hideStart();
    this.menu.closeEnd();
    this.notice.set('loading');
    this.setup = setup;
    try {
      const session = await this.open(beginning, Math.max(1, setting('speed', 1, 50)));
      if (turn !== this.turn) return session.close();
      const kit = this.assets.nations.find((nation) => nation.code === session.nations[LOCAL_PLAYER])?.kit;
      await this.icons.use(session.art, LOCAL_PLAYER, kit);
      if (turn !== this.turn) return session.close();
      this.notice.set(undefined);
      const type = setup?.type ?? 'match';
      const overseas = kind !== undefined && (this.kinds[kind]?.overseas ?? false);
      const rivals = levels.map((id) => this.levels.find((level) => level.id === id));
      this.hud.reset(type === 'match', overseas, session.nations, rivals);
      this.hud.visible = type === 'match' || type === 'watch' || type === 'lesson';
      const match = new Match(session, this.hud, this.world);
      session.onAutosave = (done) => {
        if (done) return;
        // Sekali saja. Laga tetap bisa diunduh dari menu jeda.
        session.onAutosave = undefined;
        match.alerts([{ key: 'alert-not-saved', item: null, player: null, amount: null, at: null }]);
      };
      match.onMenu = () => this.openPause();
      match.onEnd = (won) => {
        const { panel } = match;
        const { resigned } = match;
        if (panel?.lesson) {
          this.menu.openLessonEnd({ id: panel.lesson.id, done: panel.lesson.finished });
          return;
        }
        this.menu.openEnd({
          won, resigned, duration: clock((panel?.tick ?? 0) / 10), age: panel?.age ?? '',
          allied: panel !== undefined && panel.winner !== panel.player,
          ending: panel?.ending ?? null, nobody: panel !== undefined && panel.ending !== null && panel.winner === null,
          scores: panel?.players.map((player) => player.score) ?? [],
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
    console.error(error);
    this.notice.set(error instanceof GpuUnavailable ? 'error-gpu' : 'error-start');
  }

  showMenu(): void {
    this.turn += 1;
    const { turn } = this;
    this.clear();
    this.notice.set(undefined);
    this.menu.showStart();
    void listSaves(this.assets.data).then((saves) => turn === this.turn && this.menu.showSaves(saves));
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
    await icons.use(art, LOCAL_PLAYER);
    const app = new App({ data, art, nations: readNations(data) }, icons, notice);
    if (import.meta.env.DEV) Object.assign(window, { kala: app });
    const setup = setupFromQuery();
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
