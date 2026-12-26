// Teks antarmuka (`UI-5`, `KEP-10`). Tidak ada teks langsung di kode.
import { FluentBundle, FluentResource } from '@fluent/bundle';
import enNames from '../../assets/i18n/en/names.ftl?raw';
import enNations from '../../assets/i18n/en/nations.ftl?raw';
import enUi from '../../assets/i18n/en/ui.ftl?raw';
import idNames from '../../assets/i18n/id/names.ftl?raw';
import idNations from '../../assets/i18n/id/nations.ftl?raw';
import idUi from '../../assets/i18n/id/ui.ftl?raw';

export type Language = 'id' | 'en';
type Values = Record<string, string | number>;

const STORAGE_KEY = 'kala.language';
const bundles: Record<Language, FluentBundle> = {
  id: bundle('id', idUi, idNames, idNations),
  en: bundle('en', enUi, enNames, enNations),
};

function bundle(language: Language, ...sources: string[]): FluentBundle {
  const result = new FluentBundle(language, { useIsolating: false });
  for (const source of sources) result.addResource(new FluentResource(source));
  return result;
}

/** Menambah teks yang dimuat belakangan, misalnya milik satu bangsa. */
export function addTexts(language: Language, source: string): void {
  bundles[language].addResource(new FluentResource(source));
}

function isLanguage(value: string | null | undefined): value is Language {
  return value === 'id' || value === 'en';
}

function initial(): Language {
  const asked = new URLSearchParams(location.search).get('lang');
  if (isLanguage(asked)) return asked;
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (isLanguage(saved)) return saved;
  } catch {
    // Penyimpanan bisa ditolak di mode privat. Bahasa browser tetap bisa dipakai.
  }
  return navigator.languages.some((tag) => /^(id|ms)\b/i.test(tag)) ? 'id' : 'en';
}

let current = initial();

export function language(): Language {
  return current;
}

export function setLanguage(next: Language): void {
  current = next;
  document.documentElement.lang = next;
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // Pilihan tetap berlaku sampai halaman ditutup.
  }
}

export function text(key: string, values?: Values): string {
  const source = bundles[current];
  const message = source.getMessage(key);
  return message?.value ? source.formatPattern(message.value, values) : key;
}

/** Teks dalam bahasa tertentu, misalnya untuk mencari nama bangsa dalam kedua bahasa. */
export function textIn(tongue: Language, key: string): string {
  const message = bundles[tongue].getMessage(key);
  return message?.value ? bundles[tongue].formatPattern(message.value) : key;
}

export function hasText(key: string): boolean {
  return bundles[current].hasMessage(key);
}

/** Satu bagian tambahan dari sebuah nama, atau kosong kalau tidak ada. */
export function attribute(key: string, name: string): string {
  const source = bundles[current];
  const pattern = source.getMessage(key)?.attributes[name];
  return pattern ? source.formatPattern(pattern) : '';
}

/** Penjelasan satu benda, atau kosong kalau tidak ada. */
export const about = (key: string): string => attribute(key, 'about');

export function number(value: number, digits = 0): string {
  return value.toLocaleString(current, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/** Lama dalam menit dan detik, misalnya 12:05. */
export function clock(seconds: number): string {
  return `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;
}
