import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

globalThis.location = { search: '?lang=id' };
globalThis.document = { documentElement: {} };
const file = (path) => fileURLToPath(new URL(path, import.meta.url));
const { module } = await runnerImport(file('../src/signals.ts'), { configFile: false, root: file('..'), logLevel: 'error' });

test('ui_8 pengirim berhenti sebelum server membuang pesannya', () => {
  const pace = new module.Pace();
  assert.deepEqual([0, 100, 200, 300, 400].map((now) => pace.take(now)), [true, true, true, true, false]);
  assert.ok(!pace.take(7900));
  assert.ok(pace.take(8000));
  assert.ok(!pace.take(8050));
});
