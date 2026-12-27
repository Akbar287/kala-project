// Laga tersimpan yang bisa dilanjutkan (`TEK-17`). Worker yang menulisnya.
import type { SaveInfo } from './generated/messages';
import { save_info } from './generated/pkg/kala_client/kala_client.js';
import { clock } from './i18n';
import { AUTO_SLOTS, KEPT_SLOT, LESSON_SLOT, readSlot } from './slots';

export interface SaveFile {
  readonly info: SaveInfo;
  readonly bytes: ArrayBuffer;
}

export interface SavedMatch extends SaveFile {
  readonly key: 'save-auto' | 'save-kept' | 'save-lesson';
}

/** Memeriksa isi simpanan. Kesalahannya berisi kunci teks untuk pemain. */
export function inspect(data: ArrayBuffer, bytes: ArrayBuffer): SaveFile {
  const info = JSON.parse(save_info(new Uint8Array(data), new Uint8Array(bytes))) as SaveInfo;
  return { info, bytes };
}

/** Simpanan otomatis terbaru, simpanan pilihan pemain, dan pelajaran yang ditinggalkan. Yang rusak atau kedaluwarsa dilewati. */
export async function listSaves(data: ArrayBuffer): Promise<SavedMatch[]> {
  const open = async (names: readonly string[], key: SavedMatch['key']): Promise<SavedMatch | undefined> => {
    const files = (await Promise.all(names.map(readSlot))).filter((file) => file !== undefined);
    files.sort((a, b) => b.lastModified - a.lastModified);
    for (const file of files) {
      try {
        return { key, ...inspect(data, await file.arrayBuffer()) };
      } catch (error) {
        console.info(`simpanan ${file.name} dilewati:`, error);
      }
    }
    return undefined;
  };
  const found = await Promise.all([open(AUTO_SLOTS, 'save-auto'), open([KEPT_SLOT], 'save-kept'), open([LESSON_SLOT], 'save-lesson')]);
  return found.filter((save) => save !== undefined);
}

export function download(bytes: ArrayBuffer, tick: number): void {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }));
  link.download = `kala-${clock(tick / 10).replaceAll(':', '-')}.kala`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
}
