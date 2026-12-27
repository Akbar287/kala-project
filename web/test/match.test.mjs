import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runnerImport } from 'vite';

// Halamannya ditiru seperlunya: bahasa dari alamat, dan kotak yang menerima apa saja.
const box = new Proxy(() => box, { get: () => box, set: () => true });
globalThis.location = { search: '?lang=id' };
globalThis.document = box;
const file = (path) => fileURLToPath(new URL(path, import.meta.url));
const { module } = await runnerImport(file('../src/match.ts'), { configFile: false, root: file('..'), logLevel: 'error' });

const panel = (ending) => ({ player: 0, ending, won: false, winner: null, players: [{ defeated: false }] });

/** Laga yang panel pertamanya datang saat ia dibuat, seperti laga dari simpanan. */
const resumed = (first) => {
  const session = { listen: (listener) => listener.receivePanel(first), client: box };
  return new module.Match(session, box, box);
};

test('tek_17 simpanan dari laga yang sudah berakhir tetap menampilkan hasilnya, sekali saja', () => {
  const match = resumed(panel('ending-crisis'));
  let shown = 0;
  match.onEnd = () => { shown += 1; };
  match.receivePanel(match.panel);
  assert.equal(shown, 1);
  match.receivePanel(match.panel);
  assert.equal(shown, 1);
});

test('tek_17 laga yang masih berjalan tidak menampilkan layar akhir', () => {
  const match = resumed(panel(null));
  match.onEnd = () => assert.fail('laga belum berakhir');
  match.receivePanel(match.panel);
});
