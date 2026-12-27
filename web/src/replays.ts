// Rekaman laga yang bisa ditonton ulang (`TEK-18`). Worker yang menulisnya.
import type { RecordInfo } from './generated/messages';
import { BUILD } from './generated/pkg/build';
import { record_info } from './generated/pkg/kala_client/kala_client.js';
import { clock, language, text } from './i18n';
import { nationKey } from './nations';
import { readSlot, REPLAY_SLOTS, REPORT_SLOT } from './slots';

export interface Replay {
  readonly info: RecordInfo;
  readonly bytes: ArrayBuffer;
  /** Kapan laganya dimainkan. File yang dibuka dari luar tidak menyebutkannya. */
  readonly when?: number;
}

/** Memeriksa satu rekaman. Kesalahannya berisi kunci teks untuk pemain. */
export function inspectRecord(bytes: ArrayBuffer): Replay {
  return { info: JSON.parse(record_info(BUILD, new Uint8Array(bytes))) as RecordInfo, bytes };
}

/** Rekaman yang masih bisa dibuka, dari yang terbaru. Versi permainan lain dilewati. */
export async function listReplays(): Promise<Replay[]> {
  const files = (await Promise.all(REPLAY_SLOTS.map(readSlot))).filter((file) => file !== undefined);
  const found = await Promise.all(files.map(async (file) => {
    try {
      return { ...inspectRecord(await file.arrayBuffer()), when: file.lastModified };
    } catch (error) {
      console.info(`rekaman ${file.name} dilewati:`, error);
      return undefined;
    }
  }));
  return found.filter((replay) => replay !== undefined).sort((a, b) => b.when - a.when);
}

/** Laporan terakhir tentang keadaan yang berbeda dari pemain lain (`NET-4`). */
export async function splitReport(): Promise<ArrayBuffer | undefined> {
  return (await readSlot(REPORT_SLOT))?.arrayBuffer();
}

/** Nama kursi di rekaman: nama orangnya, atau bangsanya. */
export function seatName({ names, nations, player }: RecordInfo, seat: number): string {
  return names[seat] || (seat === player ? text('menu-seat-own') : text(nationKey(nations[seat] ?? '')));
}

/** Semua pemain, mulai dari yang merekam. */
export function titleOf(info: RecordInfo): string {
  const seats = info.nations.map((_, seat) => seat).filter((seat) => seat !== info.player);
  return [info.player, ...seats].map((seat) => seatName(info, seat)).join(', ');
}

export function dateOf(when: number): string {
  return new Intl.DateTimeFormat(language(), { dateStyle: 'medium', timeStyle: 'short' }).format(when);
}

export function fileName(info: RecordInfo): string {
  return `kala-replay-${clock(info.ticks / 10).replaceAll(':', '-')}.kala`;
}
