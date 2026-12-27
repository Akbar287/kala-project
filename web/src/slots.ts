// Tempat simpanan di penyimpanan browser, OPFS (`TEK-17`). Dipakai worker dan halaman.

/** Dua tempat bergantian, supaya tulisan yang terputus tidak merusak satu-satunya simpanan otomatis. */
export const AUTO_SLOTS = ['auto-0.kala', 'auto-1.kala'] as const;
export const KEPT_SLOT = 'kept.kala';
/** Pelajaran punya tempat sendiri, supaya tidak menimpa laga yang disimpan pemain. */
export const LESSON_SLOT = 'lesson.kala';
/** Laporan terakhir tentang keadaan yang berbeda dari pemain lain (`NET-4`). */
export const REPORT_SLOT = 'split.kala';

/** Rekaman sepuluh laga terakhir (`TEK-18`). */
export const REPLAY_SLOTS: readonly string[] = Array.from({ length: 10 }, (_, slot) => `replay-${slot}.kala`);

/** Cara menulis yang ada di semua browser, tetapi hanya di dalam worker. */
interface DirectAccess {
  truncate(size: number): void;
  write(bytes: Uint8Array): number;
  flush(): void;
  close(): void;
}

export async function readSlot(name: string): Promise<File | undefined> {
  try {
    const root = await navigator.storage.getDirectory();
    return await (await root.getFileHandle(name)).getFile();
  } catch {
    // Belum pernah menyimpan, atau browser melarang penyimpanan di jendela pribadi.
    return undefined;
  }
}

/** Hanya bisa dipanggil dari worker. */
export async function writeSlot(name: string, bytes: Uint8Array): Promise<void> {
  const root = await navigator.storage.getDirectory();
  const handle = (await root.getFileHandle(name, { create: true })) as unknown as {
    createSyncAccessHandle(): Promise<DirectAccess>;
  };
  const access = await handle.createSyncAccessHandle();
  try {
    access.truncate(0);
    if (access.write(bytes) !== bytes.length) throw new Error('penyimpanan browser penuh');
    access.flush();
  } finally {
    access.close();
  }
}

/** Yang belum terisi, atau yang paling lama tidak ditulis. */
export function oldest(ages: readonly (number | undefined)[]): number {
  let choice = 0;
  ages.forEach((age, index) => {
    if ((age ?? 0) < (ages[choice] ?? 0)) choice = index;
  });
  return choice;
}

/** Tempat untuk rekaman baru: yang masih kosong, atau yang paling lama. */
export async function replaySlot(): Promise<string> {
  const files = await Promise.all(REPLAY_SLOTS.map(readSlot));
  return REPLAY_SLOTS[oldest(files.map((file) => file?.lastModified))] ?? '';
}

export async function writeAuto(bytes: Uint8Array): Promise<void> {
  const files = await Promise.all(AUTO_SLOTS.map(readSlot));
  await writeSlot(AUTO_SLOTS[oldest(files.map((file) => file?.lastModified))] ?? AUTO_SLOTS[0], bytes);
}

/** Laga yang sudah selesai tidak perlu dilanjutkan lagi. */
export async function clearAuto(): Promise<void> {
  const root = await navigator.storage.getDirectory();
  await Promise.allSettled(AUTO_SLOTS.map((name) => root.removeEntry(name)));
}
