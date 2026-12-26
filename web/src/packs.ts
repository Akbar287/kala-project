// Isi satu bangsa: paket datanya dan teksnya, dimuat hanya kalau ikut bermain atau dibuka di Pustaka
// (`TEK-19`).
import { addTexts, type Language, language } from './i18n';

const packUrls = import.meta.glob<string>('./generated/pkg/nations/*.bin', {
  query: '?url', import: 'default', eager: true,
});
const textFiles = import.meta.glob<string>('../../assets/i18n/*/nations/*.ftl', { query: '?raw', import: 'default' });

const packs = new Map<string, Promise<ArrayBuffer>>();
const texts = new Map<string, Promise<void>>();

function pack(code: string): Promise<ArrayBuffer> {
  const known = packs.get(code);
  if (known) return known;
  const url = packUrls[`./generated/pkg/nations/${code}.bin`];
  const loading = (url ? fetch(url) : Promise.reject(new Error(`bangsa ${code} tidak ada`))).then((response) => {
    if (!response.ok) throw new Error(`${code}: HTTP ${response.status}`);
    return response.arrayBuffer();
  });
  // Yang gagal dicoba lagi lain kali.
  loading.catch(() => packs.delete(code));
  packs.set(code, loading);
  return loading;
}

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

/** Paket data bangsa-bangsa ini, sekaligus teksnya. */
export async function loadPacks(codes: readonly string[]): Promise<ArrayBuffer[]> {
  const [loaded] = await Promise.all([Promise.all(distinct(codes).map(pack)), loadTexts(codes)]);
  return loaded;
}
