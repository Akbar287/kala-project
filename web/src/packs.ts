// Isi satu bangsa: paket data, teks, dan rupanya, dimuat hanya kalau ikut bermain atau dibuka di Pustaka
// (`TEK-19`).
import { type Art, nation_choices } from './generated/pkg/kala_client/kala_client.js';
import { addTexts, type Language, language } from './i18n';

const packUrls = import.meta.glob<string>('./generated/pkg/nations/*.bin', {
  query: '?url', import: 'default', eager: true,
});
const artUrls = import.meta.glob<string>('./generated/pkg/art/*.bin', { query: '?url', import: 'default', eager: true });
const textFiles = import.meta.glob<string>('../../assets/i18n/*/nations/*.ftl', { query: '?raw', import: 'default' });

const packs = new Map<string, Promise<ArrayBuffer>>();
const texts = new Map<string, Promise<void>>();

/** Satu bangsa di daftar pilihan (`BGS-2`). */
export interface NationChoice {
  code: string;
  kit: string;
  region: string;
  level: string;
  styles: string[];
}

export function readNations(data: ArrayBuffer): NationChoice[] {
  return nation_choices(new Uint8Array(data)).map((line) => {
    const [code = '', kit = '', region = '', level = '', styles = ''] = line.split(':');
    return { code, kit, region, level, styles: styles.split(',').filter((style) => style !== '') };
  });
}

function fetched(url: string | undefined, name: string): Promise<ArrayBuffer> {
  const known = packs.get(url ?? '');
  if (known) return known;
  if (url === undefined) return Promise.reject(new Error(`paket ${name} tidak ada`));
  const loading = fetch(url).then((response) => {
    if (!response.ok) throw new Error(`${name}: HTTP ${response.status}`);
    return response.arrayBuffer();
  });
  // Yang gagal dicoba lagi lain kali.
  loading.catch(() => packs.delete(url));
  packs.set(url, loading);
  return loading;
}

const pack = (code: string): Promise<ArrayBuffer> => fetched(packUrls[`./generated/pkg/nations/${code}.bin`], code);

function textOf(code: string, tongue: Language): Promise<void> {
  const name = `../../assets/i18n/${tongue}/nations/${code}.ftl`;
  const known = texts.get(name);
  if (known) return known;
  const loading = Promise.resolve(textFiles[name]?.()).then((source) => {
    if (source !== undefined) addTexts(tongue, source);
  });
  loading.catch(() => texts.delete(name));
  texts.set(name, loading);
  return loading;
}

const distinct = (codes: readonly string[]): string[] => [...new Set(codes)].filter((code) => code !== '');

/** Teks bangsa-bangsa ini dalam bahasa yang sedang dipakai. */
export async function loadTexts(codes: readonly string[], tongue: Language = language()): Promise<void> {
  await Promise.all(distinct(codes).map((code) => textOf(code, tongue)));
}

/** Paket seni untuk satu laga: paket inti ditambah kit dan rupa bangsa yang ikut. */
export async function loadArt(base: Art, codes: readonly string[], nations: readonly NationChoice[]): Promise<Art> {
  const playing = distinct(codes);
  const kits = distinct(playing.map((code) => nations.find((nation) => nation.code === code)?.kit ?? ''));
  const names = [...kits, ...playing];
  const loaded = await Promise.all(names.map((name) => fetched(artUrls[`./generated/pkg/art/${name}.bin`], name)));
  return base.joined(loaded.map((bytes) => new Uint8Array(bytes)));
}

/** Paket data bangsa-bangsa ini, sekaligus teksnya. */
export async function loadPacks(codes: readonly string[]): Promise<ArrayBuffer[]> {
  const [loaded] = await Promise.all([Promise.all(distinct(codes).map(pack)), loadTexts(codes)]);
  return loaded;
}
