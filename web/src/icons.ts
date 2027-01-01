// Ikon dan potret dari paket seni (`SENI-9`), disusun menjadi satu gambar yang dipakai lewat CSS.
import type { Art } from './generated/pkg/kala_client/kala_client.js';

/** Tombol yang gambarnya sama dengan benda lain. */
const SAME: Record<string, string> = {
  'unit-any': 'population',
  'count-project': 'action-project',
  'action-pack-stop': 'action-stop',
  'menu-focus': 'building-town-center',
  'menu-policy': 'building-culture-hall',
  'focus-farming': 'food',
  'focus-industry': 'mineral',
  'focus-trade': 'wealth',
  'focus-science': 'knowledge',
  'focus-military': 'population',
  'local-garden': 'food',
  'local-craft': 'mineral',
  'local-market': 'wealth',
  'policy-agrarian': 'building-farm',
  'policy-trade': 'building-market',
  'policy-science': 'building-university',
  'policy-military': 'building-barracks',
  'policy-industry': 'building-mine',
  'building-garage': 'building-stable',
  'building-artillery-factory': 'building-siege-workshop',
};

/** Elemen yang sudah diberi gambar, siapa yang memberinya, dan kuncinya. */
const shown = new WeakMap<HTMLElement, { by: Icons; key: string }>();

export class Icons {
  /** Zaman pemain ini. Ikon bangunan mengikuti gaya zamannya (`ZMN-3`). */
  age = 1;
  private readonly places = new Map<string, [number, number]>();
  private columns = 1;
  private rows = 1;
  /** Zaman pertama tiap gaya bangunan umum, lalu kit pemain ini (`BGS-17`). */
  private styles: number[] = [];
  private kit = '';
  private kitStyles: number[] = [];
  private address: string | undefined;

  /** Lembar gambarnya berlaku untuk isi `root`. */
  constructor(private readonly root: HTMLElement = document.documentElement) {}

  /** Memakai lembar ikon paket ini. Yang sudah tampil ikut berganti. */
  async use(art: Art, player: number, kit = ''): Promise<void> {
    const [width = 1, height = 1, cell = 1] = art.icon_sizes();
    const names = art.icon_names();
    [this.styles, this.kit, this.kitStyles] = [[...art.building_styles()], kit, [...art.kit_styles(kit)]];
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = [width, height];
    const pixels = new ImageData(new Uint8ClampedArray(art.icons(player)), width, height);
    canvas.getContext('2d')?.putImageData(pixels, 0, 0);
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve));
    [this.columns, this.rows] = [width / cell, height / cell];
    this.places.clear();
    names.forEach((name, index) => {
      if (name !== '') this.places.set(name, [index % this.columns, Math.floor(index / this.columns)]);
    });
    if (blob) {
      const before = this.address;
      this.address = URL.createObjectURL(blob);
      this.root.style.setProperty('--icons', `url("${this.address}")`);
      if (before) URL.revokeObjectURL(before);
    }
    for (const element of this.root.querySelectorAll<HTMLElement>('[data-icon]')) {
      const known = shown.get(element);
      if (known?.by !== this) continue;
      delete element.dataset.icon;
      this.show(element, known.key);
    }
  }

  /** Bangunan memakai rupa kit pemain ini, lalu gaya umum terbaru yang sudah dicapai, atau gaya pertamanya
   * kalau belum terbuka. */
  private styled(name: string): string {
    const versions = (base: string, ages: readonly number[]): { age: number; name: string }[] =>
      ages.map((age, style) => ({ age, name: style === 0 ? base : `${base}-${style + 1}` }));
    const pick = (known: readonly { age: number; name: string }[]): string | undefined => {
      const drawn = known.filter((style) => this.places.has(style.name));
      return (drawn.findLast((style) => style.age <= this.age) ?? drawn[0])?.name;
    };
    if (!name.startsWith('building-')) return pick(versions(name, this.kitStyles)) ?? name;
    // Yang tidak digambar ulang di kit ini berarti sama dengan rupa umumnya.
    const own = versions(`${this.kit}/${name}`, this.kitStyles).findLast((style) => style.age <= this.age)?.name;
    return own !== undefined && this.places.has(own) ? own : (pick(versions(name, this.styles)) ?? name);
  }

  /** Menampilkan satu ikon di elemen berkelas `icon`. Elemen tanpa gambar dibiarkan kosong. */
  show(element: HTMLElement, key: string): void {
    const name = this.styled(key.startsWith('trade-') ? (key.split('-')[1] ?? key) : (SAME[key] ?? key));
    if (element.dataset.icon === name) return;
    element.dataset.icon = name;
    shown.set(element, { by: this, key });
    const place = this.places.get(name);
    element.classList.toggle('icon', place !== undefined);
    if (!place) return;
    const share = (index: number, count: number): string => `${(index / Math.max(count - 1, 1)) * 100}%`;
    element.style.backgroundPosition = `${share(place[0], this.columns)} ${share(place[1], this.rows)}`;
    element.style.backgroundSize = `${this.columns * 100}% ${this.rows * 100}%`;
  }

  create(key: string, className = ''): HTMLSpanElement {
    const element = document.createElement('span');
    element.className = className;
    this.show(element, key);
    return element;
  }
}
