// Layar di luar permainan: menu mulai, jeda, dan akhir pertandingan (§8.2, `KEP-10`).
import { firstLevels, GENERAL, RANDOM } from './choose';
import { button, find, make, write } from './dom';
import { about, clock, language, number, setLanguage, text } from './i18n';
import { NationPicker, nationKey } from './nations';
import type { NationChoice } from './packs';
import { finishedLessons } from './pointer';
import type { SavedMatch } from './saves';

export interface KindChoice {
  readonly id: string;
  /** Lawan hanya bisa dicapai dengan kapal. */
  readonly overseas: boolean;
}

/** Tingkat bot (§9), dan tambahan pemasukannya dalam persen. */
export interface LevelChoice {
  readonly id: string;
  readonly income: number;
}

export interface MapChoice {
  id: string;
  size: number;
  players: number;
}

export interface Choice {
  rivals: number;
  /** Nomor ukuran peta. */
  map: number;
  /** Nomor jenis peta (`PETA-2`). */
  kind: number;
  /** Zaman awal dan akhir, mulai dari 1 (`ZMN-5`). */
  ages: [number, number];
  /** Bangsa tiap kursi, mulai dari pemain sendiri (`BGS-2`). */
  nations: string[];
  /** Tingkat tiap lawan, mulai dari bot pertama (§9). */
  levels: string[];
  /** Jam Krisis dan senjata strategis dimainkan (`ZAI-9`, `TMP-8`). */
  crisis: boolean;
}

export interface EndFacts {
  won: boolean;
  resigned: boolean;
  duration: string;
  age: string;
  /** Kunci teks cara pertandingan berakhir, atau tidak ada kalau hanya pemain ini yang kalah. */
  ending: string | null;
  /** Pertandingan selesai tanpa pemenang (`ZAI-9`). */
  nobody: boolean;
  /** Menang karena sekutunya yang menjatuhkan lawan terakhir (`EKO-13`). */
  allied: boolean;
  /** Skor semua pemain (`PETA-9`). */
  scores: number[];
}

/** Pelajaran yang baru berakhir (§8.2). */
export interface LessonFacts {
  id: string;
  /** Semua langkahnya selesai. Kalau tidak, kota pemainnya jatuh. */
  done: boolean;
}

/** Penjelasan bagi yang menang dan yang kalah, menurut cara pertandingannya berakhir (§8.3). */
const REASONS: Record<string, readonly [string, string]> = {
  'ending-score': ['end-won-score', 'end-lost-score'],
  'ending-land': ['end-won-land', 'end-lost-land'],
  'ending-glory': ['end-won-glory', 'end-lost-glory'],
  'ending-project': ['end-won-project', 'end-lost-project'],
};
const MAX_RIVALS = 7;
const TEXT_SIZES = [80, 100, 125, 150] as const;
/** Lebar dan tinggi terkecil untuk tata letak penuh, dalam piksel di ukuran teks 100%. */
const [NARROW, SHORT] = [1080, 620];
const TEXT_KEY = 'kala.text-size';
const CHOICE_KEY = 'kala.choice';
const NATIONS_KEY = 'kala.nations';
const LEVELS_KEY = 'kala.levels';
const LESSONS_KEY = 'kala.lessons';

/** Tanda KALA dari segitiga dan balok, meniru deret tumpal pada kain tenun. */
const WORDMARK = `<svg viewBox="0 0 236 64" aria-hidden="true"><path d="M0 0h12v64H0z M16 32 46 0h-16L16 15z M16 32l30 32H30L16 49z"/><path class="tumpal" d="M82 0l30 64H52z"/><path d="M118 0h12v52h30v12h-42z"/><path class="tumpal" d="M202 0l30 64h-60z"/><path class="eye" d="M82 38l9 18H73z M202 38l9 18h-18z"/></svg>`;

function remember(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Pilihan tetap berlaku sampai halaman ditutup.
  }
}

function recall(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Bangsa pilihan terakhir. Yang belum pernah memilih mendapat bangsa pertama di daftar, lawannya diundi. */
function savedNations(nations: readonly NationChoice[]): string[] {
  const saved = recall(NATIONS_KEY)?.split(',') ?? [];
  const known = (code: string | undefined): code is string =>
    code === RANDOM || code === GENERAL || nations.some((nation) => nation.code === code);
  return Array.from({ length: MAX_RIVALS + 1 }, (_, seat) => {
    const code = saved[seat];
    if (known(code)) return code;
    return seat === 0 ? (nations[0]?.code ?? GENERAL) : RANDOM;
  });
}

function savedChoice(
  maps: number, kinds: number, lastAge: number, nations: readonly NationChoice[], levels: readonly LevelChoice[],
): Choice {
  const last = recall(CHOICE_KEY);
  const saved = (last ?? '').split(':').map(Number);
  const pick = (index: number, least: number, most: number, fallback: number): number => {
    const value = saved[index];
    return value !== undefined && Number.isInteger(value) && value >= least && value <= most ? value : fallback;
  };
  const from = pick(2, 1, lastAge, 1);
  return {
    rivals: pick(0, 1, MAX_RIVALS, 1),
    map: pick(1, 0, maps - 1, 0),
    ages: [from, pick(3, from, lastAge, lastAge)],
    kind: pick(4, 0, kinds - 1, 0),
    nations: savedNations(nations),
    levels: firstLevels(recall(LEVELS_KEY), levels.map((level) => level.id), last !== null, MAX_RIVALS),
    crisis: pick(5, 0, 1, 1) === 1,
  };
}

export class Menu {
  private readonly start = find('menu', HTMLElement);
  private readonly pause = make('dialog', 'sheet');
  private readonly end = make('dialog', 'sheet end');
  private choice: Choice;
  private endFacts: EndFacts | undefined;
  private lessonFacts: LessonFacts | undefined;
  private textSize: number;
  private saves: readonly SavedMatch[] = [];
  /** Alasan file simpanan yang baru dibuka ditolak. */
  private fileProblem: string | undefined;
  private canSave = false;
  /** Yang sedang berjalan adalah pelajaran ini. */
  private lesson: string | undefined;
  private readonly picker: NationPicker;

  constructor(
    private readonly maps: readonly MapChoice[],
    /** Nama semua jenis peta. */
    private readonly kinds: readonly KindChoice[],
    /** Kunci teks semua zaman, urut dari zaman 1. */
    private readonly ages: readonly string[],
    nations: readonly NationChoice[],
    private readonly levels: readonly LevelChoice[],
    /** Nama semua pelajaran, urut seperti di data (§8.2). */
    private readonly lessons: readonly string[],
    private readonly actions: {
      play(choice: Choice): void;
      /** Memulai pelajaran bernama ini dari awal. */
      learn(lesson: string): void;
      resume(): void;
      resign(): void;
      leave(): void;
      again(): void;
      load(save: SavedMatch): void;
      openFile(file: File): void;
      /** Menyimpan di browser. `false` kalau browser menolak. */
      save(): Promise<boolean>;
      download(): void;
      translate(): void;
      /** Membuka Pustaka di bangsa ini, atau di bangsa pemain (`UI-7`). */
      read(code?: string): void;
    },
  ) {
    this.choice = savedChoice(maps.length, kinds.length, ages.length, nations, levels);
    this.picker = new NationPicker(nations, (code) => actions.read(code));
    this.fitMap();
    this.textSize = Number(recall(TEXT_KEY)) || 100;
    this.applyTextSize();
    document.body.append(this.pause, this.end);
    this.pause.addEventListener('cancel', (event) => {
      event.preventDefault();
      this.closePause();
      this.actions.resume();
    });
    this.translate();
  }

  showStart(): void {
    this.fileProblem = undefined;
    this.start.hidden = false;
    this.start.querySelector<HTMLButtonElement>('.primary')?.focus({ preventScroll: true });
  }

  hideStart(): void {
    this.start.hidden = true;
  }

  get chosen(): Choice {
    return { ...this.choice };
  }

  showSaves(saves: readonly SavedMatch[]): void {
    this.saves = saves;
    this.drawStart();
  }

  refuseFile(key: string): void {
    this.fileProblem = key;
    this.drawStart();
  }

  openPause(canSave: boolean, lesson?: string): void {
    this.canSave = canSave;
    this.lesson = lesson;
    this.drawPause();
    if (!this.pause.open) this.pause.showModal();
  }

  closePause(): void {
    if (this.pause.open) this.pause.close();
  }

  openLessonEnd(facts: LessonFacts): void {
    this.lessonFacts = facts;
    if (facts.done) {
      const done = finishedLessons([recall(LESSONS_KEY), facts.id].join(), this.lessons);
      remember(LESSONS_KEY, done.join());
    }
    this.closePause();
    this.translate();
    if (!this.end.open) this.end.showModal();
  }

  openEnd(facts: EndFacts): void {
    this.lessonFacts = undefined;
    this.endFacts = facts;
    this.closePause();
    this.translate();
    if (!this.end.open) this.end.showModal();
  }

  closeEnd(): void {
    if (this.end.open) this.end.close();
  }

  /** Peta harus cukup untuk semua pemain. */
  private fitMap(): void {
    const needed = this.choice.rivals + 1;
    if ((this.maps[this.choice.map]?.players ?? 0) >= needed) return;
    const roomy = this.maps.findIndex((map) => map.players >= needed);
    this.choice.map = roomy < 0 ? this.maps.length - 1 : roomy;
  }

  private change(choice: Partial<Choice>): void {
    this.choice = { ...this.choice, ...choice };
    this.fitMap();
    remember(NATIONS_KEY, this.choice.nations.join(','));
    remember(LEVELS_KEY, this.choice.levels.join(','));
    const { rivals, map, ages, kind, crisis } = this.choice;
    remember(CHOICE_KEY, [rivals, map, ...ages, kind, Number(crisis)].join(':'));
    this.drawStart();
  }

  private applyTextSize(): void {
    document.documentElement.style.setProperty('--text-size', String(this.textSize / 100));
    this.fitLayout();
  }

  /** Teks yang besar menyempitkan layar sama seperti jendela yang kecil, jadi keduanya dihitung bersama (`UI-4`). */
  private fitLayout(): void {
    const { classList } = document.documentElement;
    const [width, height] = [(innerWidth * 100) / this.textSize, (innerHeight * 100) / this.textSize];
    const short = height <= SHORT;
    classList.toggle('short', short);
    classList.toggle('compact', short || width <= NARROW);
  }

  private languageButton(): HTMLButtonElement {
    const element = button('plain', () => {
      setLanguage(language() === 'id' ? 'en' : 'id');
      this.translate();
      this.actions.translate();
    }, text('language-switch'));
    element.setAttribute('aria-label', text('language-switch-label'));
    return element;
  }

  private sizePicker(): HTMLElement {
    const sizes = TEXT_SIZES.map((size) => {
      const element = button('option', () => {
        this.textSize = size;
        remember(TEXT_KEY, String(size));
        this.applyTextSize();
        this.translate();
      }, `${size}%`);
      element.setAttribute('aria-pressed', String(size === this.textSize));
      return element;
    });
    return make('fieldset', 'field', make('legend', '', text('pause-text-size')), make('div', 'options', ...sizes));
  }

  /** Bangsa tiap kursi. Menekannya membuka daftar pilihan (`BGS-2`). */
  private nationField(): HTMLElement {
    const seats = this.choice.nations.slice(0, this.choice.rivals + 1).map((code, seat) => {
      const name = seat === 0 ? text('menu-seat-own') : text('menu-seat-bot', { number: seat });
      const open = (): void => this.picker.open(name, code, (picked) => {
        this.change({ nations: this.choice.nations.map((old, index) => (index === seat ? picked : old)) });
      });
      const element = button('option tall', open, make('span', '', name), make('strong', '', text(nationKey(code))));
      // Kekuatannya hanya untuk pemain sendiri, supaya daftarnya tetap pendek.
      if (seat === 0) element.append(make('span', '', about(nationKey(code))));
      element.classList.toggle('wide', seat === 0);
      return element;
    });
    return make('fieldset', 'field', make('legend', '', text('menu-nations')), make('div', 'options grid', ...seats));
  }

  /** Satu tombol mengatur semua lawan. Kalau lawannya lebih dari satu, tiap bot bisa diubah sendiri (§9). */
  private levelField(): HTMLElement {
    const chosen = this.choice.levels.slice(0, this.choice.rivals);
    const options = this.levels.map(({ id, income }) => {
      const element = button(
        'option tall', () => this.change({ levels: this.choice.levels.map(() => id) }),
        make('strong', '', text(`level-${id}`)),
        make('span', '', about(`level-${id}`)),
        // Pemasukan tambahan ditulis jelas, supaya tidak terasa seperti curang.
        ...(income > 0 ? [make('span', 'extra', text('menu-level-income', { percent: income }))] : []),
      );
      element.setAttribute('aria-pressed', String(chosen.every((level) => level === id)));
      return element;
    });
    const field = make(
      'fieldset', 'field', make('legend', '', text('menu-level')), make('div', 'options grid', ...options),
    );
    if (chosen.length < 2) return field;
    const seats = chosen.map((current, seat) => {
      const name = text('menu-seat-bot', { number: seat + 1 });
      const pick = make('select');
      pick.setAttribute('aria-label', `${text('menu-level')}, ${name}`);
      pick.append(...this.levels.map(({ id }) => new Option(text(`level-${id}`), id, false, id === current)));
      pick.addEventListener('change', () => {
        this.change({ levels: this.choice.levels.map((old, index) => (index === seat ? pick.value : old)) });
      });
      return make('label', '', make('span', '', name), pick);
    });
    field.append(make('p', 'status', text('menu-level-each')), make('div', 'seats', ...seats));
    return field;
  }

  /** Pelajaran singkat (§8.2). Yang sudah selesai ditandai, dan tidak ada yang wajib. */
  private lessonField(done: readonly string[], fresh: boolean): HTMLElement {
    const options = this.lessons.map((id) => {
      const element = button(
        'option tall', () => this.actions.learn(id),
        make('strong', '', text(`lesson-${id}`)),
        make('span', '', about(`lesson-${id}`)),
        ...(done.includes(id) ? [make('span', 'extra', `✓ ${text('menu-lesson-done')}`)] : []),
      );
      return element;
    });
    return make(
      'fieldset', fresh ? 'field fresh' : 'field', make('legend', '', text('menu-lessons')),
      ...(fresh ? [make('p', 'status', text('menu-lessons-new'))] : []),
      make('div', 'options grid', ...options),
    );
  }

  /** Laga yang bisa dilanjutkan, dan tombol untuk membuka file simpanan (`TEK-17`). */
  private savedMatches(): HTMLElement {
    const saves = this.saves.map((save) => {
      const { info } = save;
      const kind = this.kinds[info.map_kind]?.id;
      return button(
        'option tall', () => this.actions.load(save),
        make('strong', '', text(save.key)),
        make('span', '', `${text(this.ages[info.age - 1] ?? '')}, ${clock(info.tick / 10)}`),
        make('span', '', text('save-map', { kind: kind ? text(`kind-${kind}`) : '', count: info.players })),
        ...(info.nations[0] ? [make('span', '', text(nationKey(info.nations[0])))] : []),
        info.lesson
          ? make('span', '', text('lesson-title', { item: text(`lesson-${info.lesson}`) }))
          : make('span', '', text('save-level', { level: this.levelNames(info.levels.slice(1)) })),
      );
    });
    const input = make('input');
    input.type = 'file';
    input.accept = '.kala';
    input.hidden = true;
    input.addEventListener('change', () => {
      const [file] = input.files ?? [];
      if (file) this.actions.openFile(file);
    });
    const open = button(
      'option tall', () => input.click(),
      make('strong', '', text('save-open')), make('span', '', text('save-open-about')),
    );
    const field = make(
      'fieldset', 'field', make('legend', '', text('menu-saves')), make('div', 'options', ...saves, open), input,
    );
    if (this.fileProblem) {
      const problem = make('p', 'problem', text(this.fileProblem));
      problem.setAttribute('role', 'alert');
      field.append(problem);
    }
    return field;
  }

  /** Nama tingkat para lawan, masing-masing sekali. */
  private levelNames(levels: readonly string[]): string {
    const known = this.levels.filter(({ id }) => levels.includes(id));
    return known.map(({ id }) => text(`level-${id}`)).join(', ');
  }

  private drawStart(): void {
    const { rivals, map, kind, ages } = this.choice;
    const mark = make('h1', 'wordmark');
    mark.innerHTML = WORDMARK;
    mark.setAttribute('aria-label', 'Kala');

    /** Angka dengan tombol kurang dan tambah. Tombol yang melewati batas dimatikan. */
    const stepper = (title: string, shown: string, allows: (by: number) => boolean, move: (by: number) => void) => {
      const step = (by: number, sign: string): HTMLButtonElement => {
        const element = button('option step', () => move(by), sign);
        element.setAttribute('aria-label', `${title} ${sign}`);
        element.disabled = !allows(by);
        return element;
      };
      return make(
        'fieldset', 'field', make('legend', '', title),
        make('div', 'options', step(-1, '−'), make('output', '', shown), step(1, '+')),
      );
    };
    const rivalField = stepper(
      text('menu-rivals'), text('menu-rivals-value', { count: rivals }),
      (by) => rivals + by >= 1 && rivals + by <= MAX_RIVALS,
      (by) => this.change({ rivals: rivals + by }),
    );
    const [from, to] = ages;
    const ageField = make(
      'div', 'pair',
      stepper(
        text('menu-from'), text(this.ages[from - 1] ?? ''),
        (by) => from + by >= 1 && from + by <= to,
        (by) => this.change({ ages: [from + by, to] }),
      ),
      stepper(
        text('menu-to'), text(this.ages[to - 1] ?? ''),
        (by) => to + by >= from && to + by <= this.ages.length,
        (by) => this.change({ ages: [from, to + by] }),
      ),
    );
    const kinds = this.kinds.map(({ id }, index) => {
      const element = button(
        'option tall', () => this.change({ kind: index }),
        make('strong', '', text(`kind-${id}`)),
        make('span', '', text(`kind-${id}-about`)),
      );
      element.setAttribute('aria-pressed', String(index === kind));
      return element;
    });
    const kindField = make(
      'fieldset', 'field', make('legend', '', text('menu-kind')), make('div', 'options grid', ...kinds),
    );
    const sizes = this.maps.map((choice, index) => {
      const element = button(
        'option tall', () => this.change({ map: index }),
        make('strong', '', text(`map-${choice.id}`)),
        make('span', '', text('map-size', { size: choice.size })),
        make('span', '', text('map-room', { count: choice.players })),
      );
      element.disabled = choice.players < rivals + 1;
      element.setAttribute('aria-pressed', String(index === map));
      return element;
    });
    const mapField = make(
      'fieldset', 'field', make('legend', '', text('menu-map')), make('div', 'options', ...sizes),
    );
    const crises = [true, false].map((on) => {
      const element = button(
        'option tall', () => this.change({ crisis: on }),
        make('strong', '', text(on ? 'menu-crisis-on' : 'menu-crisis-off')),
        make('span', '', text(on ? 'menu-crisis-on-about' : 'menu-crisis-off-about')),
      );
      element.setAttribute('aria-pressed', String(on === this.choice.crisis));
      return element;
    });
    const crisisField = make(
      'fieldset', 'field', make('legend', '', text('menu-crisis')), make('div', 'options grid', ...crises),
    );
    const play = button('primary', () => this.actions.play({ ...this.choice }), text('menu-start'));
    // Tetap terlihat walaupun pilihannya lebih panjang dari layar.
    const read = button('plain', () => this.actions.read(), text('library-title'));
    const launch = make('div', 'launch', play, make('div', 'foot', read, this.languageButton()));
    const nameOf = (item: Element | null | undefined): string | null | undefined =>
      item?.getAttribute('aria-label') ?? item?.textContent;
    const focused = this.start.contains(document.activeElement) ? nameOf(document.activeElement) : undefined;
    // Yang punya simpanan biasanya datang untuk melanjutkan, jadi simpanannya di atas.
    const fields: HTMLElement[] = [this.nationField(), rivalField, this.levelField(), ageField, kindField, mapField, crisisField];
    // Yang belum pernah bermain ditawari latihan lebih dulu, dan yang sudah mulai belajar bisa langsung melanjutkan.
    const learned = finishedLessons(recall(LESSONS_KEY), this.lessons);
    const fresh = learned.length === 0 && this.saves.length === 0 && recall(CHOICE_KEY) === null;
    const learning = learned.length > 0 && learned.length < this.lessons.length;
    const stack = [{ field: this.lessonField(learned, fresh), first: fresh || learning }, { field: this.savedMatches(), first: this.saves.length > 0 }];
    for (const { field, first } of stack) fields.splice(first ? 0 : fields.length, 0, field);
    this.start.replaceChildren(mark, make('p', 'tagline', text('menu-tagline')), ...fields, launch);
    // Isi menu disusun ulang, jadi fokus papan ketik dikembalikan ke tombol yang sama.
    if (focused) {
      const items = this.start.querySelectorAll<HTMLButtonElement | HTMLSelectElement>('button, select');
      [...items].find((item) => nameOf(item) === focused && !item.disabled)?.focus();
    }
  }

  private saveField(): HTMLElement {
    const status = make('p', 'status', text(this.lesson === undefined ? 'pause-save-about' : 'lesson-save-about'));
    status.setAttribute('role', 'status');
    const keep = button('option', () => {
      keep.disabled = true;
      void this.actions.save().then((done) => {
        keep.disabled = false;
        status.classList.toggle('problem', !done);
        write(status, text(done ? 'save-done' : 'save-refused'));
      });
    }, text('pause-save'));
    const copy = button('option', () => this.actions.download(), text('pause-download'));
    return make('fieldset', 'field', make('legend', '', text('pause-saving')), make('div', 'options', keep, copy), status);
  }

  private drawPause(): void {
    const act = (name: string, key: string, run: () => void): HTMLButtonElement =>
      button(name, () => {
        this.closePause();
        run();
      }, text(key));
    this.pause.replaceChildren(
      make('h2', '', text('pause-title')),
      act('primary', 'pause-resume', () => this.actions.resume()),
      ...(this.canSave ? [this.saveField()] : []),
      this.sizePicker(),
      make(
        'div', 'foot', this.languageButton(),
        button('plain', () => this.actions.read(), text('library-title')),
        this.lesson === undefined
          ? act('plain', 'pause-resign', () => this.actions.resign())
          : act('plain', 'lesson-again', () => this.actions.learn(this.lesson ?? '')),
        act('plain', 'pause-leave', () => this.actions.leave()),
      ),
    );
  }

  private endReason({ won, resigned, ending, nobody, allied }: EndFacts): string {
    if (nobody) return 'end-nobody-about';
    if (resigned) return 'end-resigned-about';
    if (won && allied) return 'end-won-allied';
    // Yang kalah sebelum pertandingannya selesai kehilangan kota terakhirnya.
    const [winning, losing] = REASONS[ending ?? ''] ?? ['end-won-conquest', 'end-lost-conquest'];
    return won ? winning : losing;
  }

  private drawLessonEnd({ id, done }: LessonFacts): void {
    const act = (name: string, label: string, run: () => void): HTMLButtonElement =>
      button(name, () => {
        this.closeEnd();
        run();
      }, label);
    const learned = finishedLessons(recall(LESSONS_KEY), this.lessons);
    const order = this.lessons.indexOf(id);
    // Yang berikutnya di daftar dan belum selesai, lalu yang terlewat sebelumnya.
    const next = [...this.lessons.slice(order + 1), ...this.lessons.slice(0, order)].find((other) => !learned.includes(other));
    const again = act(done ? 'plain' : 'primary', text('lesson-again'), () => this.actions.learn(id));
    const leave = act(done && !next ? 'primary' : 'plain', text('pause-leave'), () => this.actions.leave());
    const words = done ? (next ? 'lesson-finished-about' : 'lesson-finished-all') : 'lesson-lost-about';
    const onward = done && next
      ? [act('primary', text('lesson-next', { item: text(`lesson-${next}`) }), () => this.actions.learn(next))]
      : [];
    const main = done ? (next ? onward : [leave]) : [again];
    this.end.classList.toggle('won', done);
    this.end.replaceChildren(
      make('h2', '', text(done ? 'lesson-finished' : 'lesson-lost')), make('p', '', text(words)), ...main,
      make('div', 'foot', ...[again, leave].filter((item) => !main.includes(item))),
    );
  }

  private drawEnd(): void {
    if (this.lessonFacts) {
      this.drawLessonEnd(this.lessonFacts);
      return;
    }
    const facts = this.endFacts;
    if (!facts) return;
    const act = (name: string, key: string, run: () => void): HTMLButtonElement =>
      button(name, () => {
        this.closeEnd();
        run();
      }, text(key));
    const line2 = (name: string, value: string): HTMLElement =>
      make('div', '', make('dt', '', name), make('dd', '', value));
    const line = (key: string, value: string): HTMLElement => line2(text(key), value);
    const scores = facts.scores.map((score, player) => line2(text('end-score', { player: player + 1 }), number(score)));
    this.end.classList.toggle('won', facts.won);
    this.end.replaceChildren(
      make('h2', '', text(facts.nobody ? 'end-nobody' : facts.won ? 'end-won' : 'end-lost')),
      make('p', '', text(this.endReason(facts))),
      make('dl', 'facts', ...(facts.ending ? [line('end-way', text(facts.ending))] : []), line('end-duration', facts.duration), line('end-age', text(facts.age)), ...scores),
      act('primary', 'end-again', () => this.actions.again()),
      make(
        'div', 'foot',
        act('plain', 'end-watch', () => undefined),
        act('plain', 'pause-leave', () => this.actions.leave()),
      ),
    );
  }

  translate(): void {
    this.drawStart();
    this.drawPause();
    this.drawEnd();
    this.picker.translate();
  }
}

/** Kabar yang menutupi layar: sedang memuat, atau permainan tidak bisa berjalan. */
export class Notice {
  private readonly box = find('notice', HTMLElement);
  private key: string | undefined;

  set(key: 'loading' | 'gpu-restoring' | 'error-gpu' | 'error-start' | undefined): void {
    this.key = key;
    this.translate();
  }

  translate(): void {
    const { key } = this;
    if (!key) {
      this.box.replaceChildren();
    } else if (key.startsWith('error')) {
      this.box.replaceChildren(make('strong', '', text('error-title')), make('p', '', text(key)));
    } else {
      this.box.replaceChildren(make('strong', '', text(key)));
    }
  }
}

/** Angka teknis, hanya tampil dengan `?stats` atau di mode ukur. */
export class StatsLine {
  private readonly root = find('stats', HTMLElement);

  show(stats: { fps: number; tickMs: number; units: number; backend: string }): void {
    this.root.hidden = false;
    const values = [
      ['stat-fps', text('stat-fps-value', { value: number(stats.fps) })],
      ['stat-tick', text('stat-tick-value', { value: number(stats.tickMs, 2) })],
      ['stat-units', number(stats.units)],
      ['stat-gpu', stats.backend],
    ];
    write(this.root, values.map(([key = '', value]) => `${text(key)} ${value}`).join(' · '));
  }
}
