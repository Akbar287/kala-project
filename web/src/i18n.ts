// Teks antarmuka (`UI-5`, `KEP-10`). Tidak ada teks langsung di kode.
import { FluentBundle, FluentResource } from '@fluent/bundle';
import en from '../../assets/i18n/en/ui.ftl?raw';
import id from '../../assets/i18n/id/ui.ftl?raw';

export type Language = 'id' | 'en';

const STORAGE_KEY = 'kala.language';
const bundles: Record<Language, FluentBundle> = { id: bundle('id', id), en: bundle('en', en) };

function bundle(language: Language, source: string): FluentBundle {
  const result = new FluentBundle(language, { useIsolating: false });
  result.addResource(new FluentResource(source));
  return result;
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
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // Pilihan tetap berlaku sampai halaman ditutup.
  }
}

export function text(key: string, args?: Record<string, string | number>): string {
  const source = bundles[current];
  const message = source.getMessage(key);
  return message?.value ? source.formatPattern(message.value, args) : key;
}

export function number(value: number, digits = 0): string {
  return value.toLocaleString(current, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}
