// Penunjuk pelajaran (§8.2) tanpa halaman: dari pesan simulasi dan keadaan layar menjadi satu tindakan.
import type { Button, LessonPanel } from './generated/messages';

type Place = [number, number, number];

/** Satu-satunya hal yang ditunjuk sekarang. */
export type Move =
  | { act: 'pick' | 'place' | 'order'; at: Place }
  | { act: 'army' | 'console' | 'rival' }
  | { act: 'press'; key: string }
  /** Tombol yang masih menunggu tempat akan memakan klik berikutnya. */
  | { act: 'cancel'; key: string }
  | { act: 'wait'; at: Place | null };

/** Yang hanya diketahui HUD: halaman kisi, panel yang terbuka, dan tombol yang menunggu tempat. */
export interface Screen {
  readonly buttons: readonly Pick<Button, 'page' | 'slot' | 'key' | 'open'>[];
  readonly console: readonly Pick<Button, 'key'>[];
  readonly page: number;
  readonly consoleOpen: boolean;
  readonly rivalOpen: boolean;
  /** Kunci tombol yang sudah ditekan dan menunggu klik di peta. */
  readonly mode: string | undefined;
}

type Steps = Pick<LessonPanel, 'pick' | 'army' | 'press' | 'place' | 'look'>;

export function nextMove(lesson: Steps, screen: Screen): Move {
  const { pick, army, press, place, look } = lesson;
  if (screen.mode !== undefined && (pick || (press === null && place))) return { act: 'cancel', key: screen.mode };
  if (pick) return { act: 'pick', at: pick };
  if (army) return { act: 'army' };
  if (press === null) return place ? { act: 'order', at: place } : { act: 'wait', at: look };
  if (place && screen.mode === press) return { act: 'place', at: place };
  if (screen.console.some((item) => item.key === press)) {
    return screen.consoleOpen ? { act: 'press', key: press } : { act: 'console' };
  }
  const target = screen.buttons.find((item) => item.key === press);
  if (!target) return { act: 'wait', at: look };
  if (screen.rivalOpen) return { act: 'rival' };
  if (screen.consoleOpen) return { act: 'console' };
  return { act: 'press', key: route(screen, target.page, press) };
}

/** Tombol yang membawa ke `page` dari halaman sekarang, atau tombolnya sendiri kalau sudah di sana. */
function route(screen: Screen, page: number, key: string): string {
  let wanted = key;
  let at = page;
  // Mundur dari halaman tujuan ke halaman yang membukanya, sampai bertemu halaman sekarang.
  for (let hops = 0; at !== screen.page && hops < 8; hops += 1) {
    const opener = screen.buttons.find((item) => item.open === at && item.key !== 'menu-back');
    if (!opener) return 'menu-back';
    [wanted, at] = [opener.key, opener.page];
  }
  return at === screen.page ? wanted : 'menu-back';
}

/** Pelajaran yang pernah diselesaikan di browser ini, urut seperti di menu. */
export function finishedLessons(saved: string | null, known: readonly string[]): string[] {
  const done = new Set(saved?.split(',') ?? []);
  return known.filter((id) => done.has(id));
}
