// Memilih bangsa dan tingkat lawan tanpa halaman: mencari, menyaring, dan mengundi (`BGS-2`, §9).
import type { NationChoice } from './packs';

/** Kursi yang bangsanya diundi saat laga dimulai, dan kursi tanpa bangsa. */
export const RANDOM = '?';
export const GENERAL = '';

/** Tanpa tanda baca pada huruf, supaya "cote d'ivoire" menemukan "Côte d'Ivoire". */
const plain = (value: string): string => value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** Bangsa yang cocok dengan pencarian dan saringan (`BGS-2`). `names` memberi semua namanya. */
export function matching(
  nations: readonly NationChoice[], names: (code: string) => string[], search: string, region: string, style: string,
): NationChoice[] {
  const wanted = plain(search.trim());
  return nations.filter(({ code, region: home, styles }) => {
    const named = [code, ...names(code)].some((name) => plain(name).includes(wanted));
    return named && (region === '' || home === region) && (style === '' || styles.includes(style));
  });
}

/** Urut menurut nama yang tampil. Datanya urut menurut kode, yang tidak dikenal pemain. */
export function byName(nations: readonly NationChoice[], name: (code: string) => string, language: string): NationChoice[] {
  const { compare } = new Intl.Collator(language);
  return nations.toSorted((a, b) => compare(name(a.code), name(b.code)));
}

/** Bangsa tiap kursi untuk satu laga. Yang diundi tidak kembar selama masih ada pilihan lain. */
export function drawLots(wanted: readonly string[], nations: readonly NationChoice[], random: () => number): string[] {
  const taken = new Set(wanted);
  return wanted.map((code) => {
    if (code !== RANDOM) return code;
    const free = nations.filter((nation) => !taken.has(nation.code));
    const pool = free.length > 0 ? free : nations;
    const drawn = pool[Math.floor(random() * pool.length)]?.code ?? GENERAL;
    taken.add(drawn);
    return drawn;
  });
}

/** Tingkat tiap lawan dari pilihan terakhir (§9). Yang belum pernah bermain mendapat tingkat termudah. */
export function firstLevels(saved: string | null, known: readonly string[], played: boolean, seats: number): string[] {
  const chosen = saved?.split(',') ?? [];
  const usual = (played && known.includes('easy') ? 'easy' : known[0]) ?? '';
  return Array.from({ length: seats }, (_, seat) => {
    const level = chosen[seat];
    return level !== undefined && known.includes(level) ? level : usual;
  });
}
