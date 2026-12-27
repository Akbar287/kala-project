// Pilihan laga yang sama di menu mulai dan di ruang tunggu (§8.2): zaman, jenis dan ukuran peta, Jam Krisis.
import { button, make } from './dom';
import { text } from './i18n';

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

export interface Plan {
  /** Nomor ukuran peta. */
  map: number;
  /** Nomor jenis peta (`PETA-2`). */
  kind: number;
  /** Zaman awal dan akhir, mulai dari 1 (`ZMN-5`). */
  ages: [number, number];
  /** Jam Krisis dan senjata strategis dimainkan (`ZAI-9`, `TMP-8`). */
  crisis: boolean;
}

/** Angka dengan tombol kurang dan tambah. Tombol yang melewati batas dimatikan. */
export function stepper(title: string, shown: string, allows: (by: number) => boolean, move: (by: number) => void): HTMLElement {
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
}

export class PlanFields {
  constructor(
    readonly maps: readonly MapChoice[],
    /** Nama semua jenis peta. */
    readonly kinds: readonly KindChoice[],
    /** Kunci teks semua zaman, urut dari zaman 1. */
    readonly ages: readonly string[],
  ) {}

  draw({ map, kind, ages: [from, to], crisis }: Plan, players: number, change: (plan: Partial<Plan>) => void): HTMLElement[] {
    const ageField = make(
      'div', 'pair',
      stepper(
        text('menu-from'), text(this.ages[from - 1] ?? ''),
        (by) => from + by >= 1 && from + by <= to,
        (by) => change({ ages: [from + by, to] }),
      ),
      stepper(
        text('menu-to'), text(this.ages[to - 1] ?? ''),
        (by) => to + by >= from && to + by <= this.ages.length,
        (by) => change({ ages: [from, to + by] }),
      ),
    );
    const kinds = this.kinds.map(({ id }, index) => {
      const element = button(
        'option tall', () => change({ kind: index }),
        make('strong', '', text(`kind-${id}`)),
        make('span', '', text(`kind-${id}-about`)),
      );
      element.setAttribute('aria-pressed', String(index === kind));
      return element;
    });
    const sizes = this.maps.map((choice, index) => {
      const element = button(
        'option tall', () => change({ map: index }),
        make('strong', '', text(`map-${choice.id}`)),
        make('span', '', text('map-size', { size: choice.size })),
        make('span', '', text('map-room', { count: choice.players })),
      );
      element.disabled = choice.players < players;
      element.setAttribute('aria-pressed', String(index === map));
      return element;
    });
    const crises = [true, false].map((on) => {
      const element = button(
        'option tall', () => change({ crisis: on }),
        make('strong', '', text(on ? 'menu-crisis-on' : 'menu-crisis-off')),
        make('span', '', text(on ? 'menu-crisis-on-about' : 'menu-crisis-off-about')),
      );
      element.setAttribute('aria-pressed', String(on === crisis));
      return element;
    });
    return [
      ageField,
      make('fieldset', 'field', make('legend', '', text('menu-kind')), make('div', 'options grid', ...kinds)),
      make('fieldset', 'field', make('legend', '', text('menu-map')), make('div', 'options', ...sizes)),
      make('fieldset', 'field', make('legend', '', text('menu-crisis')), make('div', 'options grid', ...crises)),
    ];
  }

  /** Pilihan yang sama dalam satu baris, untuk yang tidak boleh mengubahnya. */
  describe({ map, kind, ages: [from, to], crisis }: Plan): string {
    const [size, sort] = [this.maps[map]?.id, this.kinds[kind]?.id];
    const ages = [from, to].map((age) => text(this.ages[age - 1] ?? '')).join(' – ');
    return [
      sort ? text(`kind-${sort}`) : '', size ? text(`map-${size}`) : '', ages,
      `${text('menu-crisis')}: ${text(crisis ? 'menu-crisis-on' : 'menu-crisis-off')}`,
    ].join(' · ');
  }
}
