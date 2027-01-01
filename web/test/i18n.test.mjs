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
  const list = (language) => readdirSync(new URL(`${language}/`, folder), { recursive: true }).filter((file) => file.endsWith('.ftl')).sort();
  const files = list('id');
  assert.deepEqual(files, list('en'));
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
const sim = new URL('../../crates/kala_sim/src/', import.meta.url);
/** Panel, dan semua aturan simulasi yang ikut mengisinya. */
const panel = readdirSync(sim, { recursive: true }).filter((file) => file.endsWith('.rs')).map((file) => read(new URL(file, sim))).join('');
/** Pilihan yang kuncinya ditulis di samping perintahnya, misalnya spesialisasi kota. */
const choices = read(new URL('../../crates/kala_data/src/command.rs', import.meta.url));
/** Kunci lain yang ditulis di data: alasan penolakan simpanan, dan kelompok di Pustaka. */
const refusals = ['save', 'messages', 'library'].map((file) => read(new URL(`../../crates/kala_data/src/${file}.rs`, import.meta.url))).join('');
/** Pilihan aturan khusus bangsa (§7.7). */
const rules = read(new URL('../../assets/data/rules.ron', import.meta.url));
const special = rules.split('    special: (')[1];
/** Alasan server menolak pemain, dan mengapa laga bersama belum bisa dimulai (§12.7). */
const server = read(new URL('../../crates/kala_net/src/message.rs', import.meta.url));
const waiting = read(new URL('../src/generated/lobby.ts', import.meta.url)).match(/export type Problem = (.+);/)[1];
const found = (source, pattern) => [...source.matchAll(pattern)].map((match) => match[1]);

test('ui_5 semua kunci yang dipakai kode memang ada, dan tidak ada teks yang menganggur', () => {
  const { keys } = messages('id', 'ui.ftl');
  const groups = [...new Set(keys.map((key) => key.split('-')[0]))].join('|');
  const key = `((?:${groups})(?:-[a-z]+)+|loading|compute|player)`;
  const inScripts = scripts.flatMap((source) => found(source, new RegExp(`'${key}'`, 'g')));
  const inPanel = found(panel + choices + refusals, new RegExp(`"${key}"`, 'g'));
  const sizes = found(read(new URL('../../assets/data/maps.ron', import.meta.url)), /id: "([a-z]+)", size:/g);
  const kinds = found(read(new URL('../../assets/data/maps.ron', import.meta.url)), /id: "([a-z-]+)",\s+start_distance/g);
  assert.ok(inScripts.length >= 60 && inPanel.length >= 20 && sizes.length === 3 && kinds.length >= 4);
  const used = new Set([
    ...inScripts, ...inPanel, ...found(special, /\("([a-z-]+)", \[/g), ...sizes.map((size) => `map-${size}`),
    ...kinds.flatMap((kind) => [`kind-${kind}`, `kind-${kind}-about`]),
    ...found(server, /=> "([a-z-]+)"/g).map((why) => `refused-${why}`),
    ...found(waiting, /"([a-z-]+)"/g).map((problem) => `problem-${problem}`),
  ]);
  // Kelompok tombol yang tidak punya judul sendiri: judulnya adalah nama tombolnya.
  const silent = [
    'action-open', 'action-order', 'action-stance', 'action-formation', 'action-trade', 'action-focus', 'action-policy',
    'action-ability', 'action-sabotage', 'action-autonomy', 'action-strike', 'action-launch',
    'action-project', 'action-choose',
  ];
  const words = [...used].filter((word) => !silent.includes(word));
  assert.deepEqual(words.filter((word) => !keys.includes(word)), [], 'kunci tanpa teks');
  assert.deepEqual(keys.filter((word) => !used.has(word)), [], 'teks yang tidak dipakai');
});

/** Program AI dan tingkat otonomi di ai.ron, dibedakan dari isian pertamanya. */
const GROUPS = { compute: 'program', trust: 'autonomy' };

/** Angka di penjelasan sebuah nama, tanpa nomor zaman. */
function figures(source, key) {
  const { about } = source.bundle.getMessage(key).attributes;
  const words = typeof about === 'string' ? about.replace(/(zaman|age) \d+/gi, '') : '';
  return found(words, /(\d+(?:[.,]\d+)?)/g).map((digits) => Number(digits.replace(',', '.'))).sort((a, b) => a - b);
}

test('data_3 angka di penjelasan sama dengan angka di data, dalam kedua bahasa', () => {
  const [, local] = special.match(/local: \(percent: (\d+)/);
  const [, wagons, ward] = special.match(/wagons: \(.*count: (\d+),.*percent: -(\d+)/);
  const [, notice] = special.match(/notice: \(seconds: (\d+)/);
  const [, usual] = rules.match(/notice_seconds: (\d+)/);
  for (const source of ['id', 'en'].map((language) => messages(language, 'ui.ftl'))) {
    for (const key of found(special, /\("(local-[a-z]+)", \[/g)) assert.deepEqual(figures(source, key), [Number(local)], key);
    assert.deepEqual(figures(source, 'formation-wagon'), [wagons, ward].map(Number));
    assert.deepEqual(figures(source, 'pact-war'), [usual, notice].map(Number));
  }
  const [id, en] = ['id', 'en'].map((language) => messages(language, 'names.ftl'));
  for (const key of id.keys) assert.deepEqual(figures(id, key), figures(en, key), `angka ${key} berbeda antarbahasa`);
  const kinds = new Map([...read(new URL('../../crates/kala_data/src/data/building.rs', import.meta.url))
    .matchAll(/^    (\w+) => "([a-z-]+)"/gm)].map(([, kind, name]) => [kind, `building-${name}`]));
  const rows = (file, start) => [...read(new URL(`../../assets/data/${file}.ron`, import.meta.url)).matchAll(start)];
  const about = [
    ...rows('buildings', /^    \(kind: (\w+),.*$/gm).map(([row, kind]) => [kinds.get(kind), row]),
    ...rows('techs', /^    \(id: "([a-z-]+)",.*$/gm).map(([row, name]) => [`tech-${name}`, row]),
    ...rows('ai', /^        \(id: "([a-z-]+)", (compute|trust):.*$/gm).map(([row, name, kind]) => [`${GROUPS[kind]}-${name}`, row]),
    // Tombol serangan memakai angka programnya.
    ...rows('ai', /^        \(id: "cyber-strike",.*$/gm).map(([row]) => ['action-strike', row]),
    ['action-launch', rows('ai', /^    weapon: .*$|incident: \d+, weapon: \d+/gm).join()],
    ['action-project', rows('ai', /^    project: .*$/gm).join()],
    ...rows('units', /^        \(id: "cyber-team",.*$/gm).map(([row]) => ['ability-breach', row]),
  ].filter(([, row]) => !row.includes('offered: false'));
  assert.ok(about.length >= 60);
  for (const [key, row] of about) {
    // Persen di data kadang ditulis dari 100, dan jarak dalam seperseribu petak.
    // Bonus Rel ditulis di bangunan yang disambungnya, dan aturan pusat data di ai.ron.
    const elsewhere = {
      'building-rail': () => rows('buildings', /rail_boost: \d+/g).join(),
      'building-data-center': () => rows('ai', /centers: .*/g).join(),
      // Hasil tiap pos ada di aturannya, sama untuk semua bangsa yang memakainya.
      'building-trade-post': () => [row, ...found(special, /posts: (.*)/g)].join(),
    };
    const source = elsewhere[key]?.() ?? row;
    const known = found(source, /(\d+)/g).map(Number).flatMap((value) => [value, value - 100, 100 - value, value / 100, value / 1000]);
    const stale = figures(id, key).filter((value) => !known.includes(value));
    assert.deepEqual(stale, [], `${key}: angka ini tidak ada di datanya`);
  }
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
    // Hitung mundur di atas layar.
    ...found(panel, /"(count-[a-z-]+)"/g),
    ...[...read(new URL('../../assets/data/ai.ron', import.meta.url)).matchAll(/^        \(id: "([a-z-]+)", (compute|trust):/gm)]
      .map(([, id, kind]) => `${GROUPS[kind]}-${id}`),
  ];
  assert.ok(buttons.length >= 12);
  assert.deepEqual(buttons.filter((button) => !icons.includes(same.get(button) ?? button)), []);
});
