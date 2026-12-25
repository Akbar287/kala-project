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

function variables(source, key) {
  const line = source.bundle.getMessage(key)?.value;
  return JSON.stringify(line).match(/"type":"var","name":"[^"]+"/g)?.sort() ?? [];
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
    }
  }
});

test('ui_5 semua kunci yang dipakai kode memang ada', () => {
  const { keys } = messages('id', 'ui.ftl');
  const code = readdirSync(sources).filter((file) => file.endsWith('.ts')).map((file) => readFileSync(new URL(file, sources), 'utf8'));
  const used = [...code.join('\n').matchAll(/'((?:stat|hint|error|language|gpu|world)-[a-z-]+|loading)'/g)].map((match) => match[1]);
  assert.ok(used.length >= 10);
  assert.deepEqual([...new Set(used)].filter((key) => !keys.includes(key)), []);
  assert.deepEqual(keys.filter((key) => !used.includes(key)), [], 'teks yang tidak dipakai');
});
