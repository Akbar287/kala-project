// Ikon dan potret dari paket seni (`SENI-9`), disusun menjadi satu gambar yang dipakai lewat CSS.
import type { Art } from './generated/pkg/kala_client/kala_client.js';

/** Tombol yang gambarnya sama dengan benda lain. */
const SAME: Record<string, string> = {
  'unit-any': 'population',
  'action-pack-stop': 'action-stop',
  'menu-focus': 'building-town-center',
  'menu-policy': 'building-culture-hall',
  'focus-farming': 'food',
  'focus-industry': 'mineral',
  'focus-trade': 'wealth',
  'focus-science': 'knowledge',
  'focus-military': 'population',
  'policy-agrarian': 'building-farm',
  'policy-trade': 'building-market',
  'policy-science': 'building-university',
  'policy-military': 'building-barracks',
  'policy-industry': 'building-mine',
  'building-garage': 'building-stable',
  'building-artillery-factory': 'building-siege-workshop',
};

export class Icons {
  /** Zaman pemain ini. Ikon bangunan mengikuti gaya zamannya (`ZMN-3`). */
  age = 1;
  private readonly places = new Map<string, [number, number]>();
  private readonly columns: number;
  private readonly rows: number;

  private constructor(
    names: string[],
    private readonly styles: Uint8Array,
    width: number,
    height: number,
    cell: number,
  ) {
    this.columns = width / cell;
    this.rows = height / cell;
    names.forEach((name, index) => this.places.set(name, [index % this.columns, Math.floor(index / this.columns)]));
  }

  static async create(art: Art, player: number): Promise<Icons> {
    const [width = 1, height = 1, cell = 1] = art.icon_sizes();
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = [width, height];
    const pixels = new ImageData(new Uint8ClampedArray(art.icons(player)), width, height);
    canvas.getContext('2d')?.putImageData(pixels, 0, 0);
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve));
    if (blob) document.documentElement.style.setProperty('--icons', `url("${URL.createObjectURL(blob)}")`);
    return new Icons(art.icon_names(), art.building_styles(), width, height, cell);
  }

  /** Bangunan memakai gaya terbaru yang sudah dicapai, atau gaya pertamanya kalau belum terbuka. */
  private styled(name: string): string {
    if (!name.startsWith('building-')) return name;
    const known = [...this.styles]
      .map((age, style) => ({ age, name: style === 0 ? name : `${name}-${style + 1}` }))
      .filter((style) => this.places.has(style.name));
    return (known.findLast((style) => style.age <= this.age) ?? known[0])?.name ?? name;
  }

  /** Menampilkan satu ikon di elemen berkelas `icon`. Elemen tanpa gambar dibiarkan kosong. */
  show(element: HTMLElement, key: string): void {
    const name = this.styled(key.startsWith('trade-') ? (key.split('-')[1] ?? key) : (SAME[key] ?? key));
    if (element.dataset.icon === name) return;
    element.dataset.icon = name;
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
