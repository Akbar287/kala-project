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
  const session = { listen: (listener) => listener.receivePanel(first), watch() {}, client: box };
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

test('zai_4 klik kanan di peta mini saat membidik hanya membatalkan bidikannya', () => {
  const orders = [];
  const client = new Proxy({ army: () => [7], is_own: () => true }, { get: (own, key) => own[key] ?? box });
  const session = { listen() {}, watch() {}, select() {}, client, point: (mode) => orders.push(mode) };
  const match = new module.Match(session, box, box);
  match.selectArmy();
  match.begin('strike', 'action-strike', null, 6);
  match.orderAt(10, 10);
  assert.deepEqual(orders, [], 'pasukan yang masih terpilih ikut berjalan');
  match.orderAt(10, 10);
  assert.deepEqual(orders, ['smart'], 'klik berikutnya perintah biasa lagi');
  match.begin('attack', 'action-attack', null, null);
  match.orderAt(10, 10);
  assert.deepEqual(orders, ['smart', 'attack']);
});

/** Laga bersama yang kabar servernya dikirim sendiri oleh test. */
const together = () => {
  const sent = [];
  const line = {};
  const session = {
    shared: { names: ['Ana', 'Budi'] }, client: box, listen() {}, pause: (paused) => sent.push(paused),
    watch: (status, event) => Object.assign(line, { status, event }),
  };
  const match = new module.Match(session, box, box);
  const state = { waiting: [], skips: [0, 0], slow: null, paused: null, mending: false, away: [], pauses: 3, delay: 2 };
  const tell = (change) => line.status({ type: 'status', state: { ...state, ...change }, connected: true, ready: true, behind: 0 });
  return { match, sent, tell, hear: line.event };
};

test('net_5 laga bersama baru berhenti setelah server mengabarkannya', () => {
  const { match, sent, tell } = together();
  match.togglePause();
  assert.deepEqual([sent, match.paused], [[true], false]);
  tell({ paused: 1, pauses: 2 });
  assert.deepEqual([match.paused, match.pauses], [true, 2]);
  // Siapa pun boleh melanjutkan jeda orang lain.
  match.togglePause();
  assert.deepEqual([sent, match.paused], [[true, false], true]);
  tell({ paused: null });
  assert.equal(match.paused, false);
});

test('net_5 sambungan yang ditutup setelah laganya selesai bukan masalah', () => {
  const { match, hear } = together();
  const reasons = [];
  match.onGone = (why) => reasons.push(why);
  match.onEnd = () => undefined;
  hear({ type: 'gone', why: 'elsewhere' });
  match.receivePanel(panel('ending-conquest'));
  hear({ type: 'gone', why: 'no-room' });
  assert.deepEqual(reasons, ['elsewhere']);
});
