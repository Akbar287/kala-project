import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { FluentBundle, FluentResource } from '@fluent/bundle';

const folder = new URL('../../assets/i18n/', import.meta.url);
const sources = new URL('../src/', import.meta.url);

function messages(language, file) {
  const bundle = new FluentBundle(language, { useIsolating: false });
  const source = readFileSync(new URL(`${language}/${file}`, folder), 'utf8');
  assert.deepEqual(bundle.addResource(new FluentResource(source)), [], `kunci ganda di ${language}/${file}`);
  const keys = [...source.matchAll(/^([a-z][\w-]*) *=/gm)].map((match) => match[1]);
  return { bundle, keys };
}

/** Isian yang dipakai satu pesan, termasuk di penjelasannya. */
function variables(source, key) {
  const message = JSON.stringify(source.bundle.getMessage(key));
  return [...new Set(message.match(/"type":"var","name":"[^"]+"/g))].sort();
}

test('kep_10 setiap teks ada dalam bahasa Indonesia dan Inggris', () => {
  const files = readdirSync(new URL('id/', folder));
  assert.deepEqual(files, readdirSync(new URL('en/', folder)));
  assert.ok(files.length > 0);
  for (const file of files) {
    const [id, en] = ['id', 'en'].map((language) => messages(language, file));
    assert.deepEqual(id.keys.toSorted(), en.keys.toSorted(), file);
    for (const key of id.keys) {
      assert.ok(id.bundle.getMessage(key)?.value && en.bundle.getMessage(key)?.value, `${file}: ${key} kosong`);
      assert.deepEqual(variables(id, key), variables(en, key), `${file}: isian ${key} berbeda`);
      const [aboutId, aboutEn] = [id, en].map(({ bundle }) => Object.keys(bundle.getMessage(key).attributes).sort());
      assert.deepEqual(aboutId, aboutEn, `${file}: penjelasan ${key} hanya ada di satu bahasa`);
    }
  }
});

const read = (url) => readFileSync(url, 'utf8');
const scripts = readdirSync(sources).filter((file) => file.endsWith('.ts')).map((file) => read(new URL(file, sources)));
const panel = read(new URL('../../crates/kala_sim/src/panel.rs', import.meta.url));
/** Pilihan yang kuncinya ditulis di samping perintahnya, misalnya spesialisasi kota. */
const choices = read(new URL('../../crates/kala_data/src/command.rs', import.meta.url));
const refusals = ['save', 'messages'].map((file) => read(new URL(`../../crates/kala_data/src/${file}.rs`, import.meta.url))).join('');
const found = (source, pattern) => [...source.matchAll(pattern)].map((match) => match[1]);

test('ui_5 semua kunci yang dipakai kode memang ada, dan tidak ada teks yang menganggur', () => {
  const { keys } = messages('id', 'ui.ftl');
  const groups = [...new Set(keys.map((key) => key.split('-')[0]))].join('|');
  const key = `((?:${groups})(?:-[a-z]+)+|loading)`;
  const inScripts = scripts.flatMap((source) => found(source, new RegExp(`'${key}'`, 'g')));
  const inPanel = found(panel + choices + refusals, new RegExp(`"${key}"`, 'g'));
  const sizes = found(read(new URL('../../assets/data/maps.ron', import.meta.url)), /id: "([a-z]+)", size:/g);
  const kinds = found(read(new URL('../../assets/data/maps.ron', import.meta.url)), /id: "([a-z-]+)",\s+start_distance/g);
  assert.ok(inScripts.length >= 60 && inPanel.length >= 20 && sizes.length === 3 && kinds.length >= 4);
  const used = new Set([
    ...inScripts, ...inPanel, ...sizes.map((size) => `map-${size}`),
    ...kinds.flatMap((kind) => [`kind-${kind}`, `kind-${kind}-about`]),
  ]);
  // Kelompok tombol yang tidak punya judul sendiri: judulnya adalah nama tombolnya.
  const silent = ['action-open', 'action-order', 'action-stance', 'action-formation', 'action-trade', 'action-focus', 'action-policy'];
  const words = [...used].filter((word) => !silent.includes(word));
  assert.deepEqual(words.filter((word) => !keys.includes(word)), [], 'kunci tanpa teks');
  assert.deepEqual(keys.filter((word) => !used.has(word)), [], 'teks yang tidak dipakai');
});

test('ui_1 setiap tombol HUD punya ikon', () => {
  const recipes = (file) => found(read(new URL(`../../assets/art/${file}.ron`, import.meta.url)), /^    \(id: "([a-z-]+)"/gm);
  const icons = [
    ...recipes('icons'),
    ...recipes('buildings').map((id) => `building-${id}`),
    ...recipes('units').map((id) => `unit-${id}`),
  ];
  const aliases = [...read(new URL('icons.ts', sources)).matchAll(/^  '([a-z-]+)': '([a-z-]+)',$/gm)];
  const same = new Map(aliases.map(([, key, target]) => [key, target]));
  const buttons = [
    ...found(panel, /push\(\w+, "([a-z-]+)"/g),
    ...found(panel, /\("((?:stance|formation)-[a-z-]+)", /g),
    ...found(choices, /"((?:focus|policy)-[a-z-]+)"/g),
  ];
  assert.ok(buttons.length >= 12);
  assert.deepEqual(buttons.filter((button) => !icons.includes(same.get(button) ?? button)), []);
});
