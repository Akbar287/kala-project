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
  const client = new Proxy({ ground: () => [2048, 3072] }, { get: (own, key) => own[key] ?? box });
  const session = {
    shared: { names: ['Ana', 'Budi', 'Cita'], teams: [1, 2, 1] }, client, size: 64, listen() {}, select() {}, pause: (paused) => sent.push(paused),
    signal: (...message) => sent.push(message),
    watch: (status, event) => Object.assign(line, { status, event }),
  };
  const said = [];
  const signals = { toTeam: true, isMuted: (player) => player === 3, maySend: () => true, close() {} };
  const hud = new Proxy({ signals, say: (...line) => said.push(line) }, { get: (own, key) => own[key] ?? box });
  const match = new module.Match(session, hud, box);
  const state = { waiting: [], skips: [0, 0], slow: null, paused: null, mending: false, away: [], pauses: 3, delay: 2 };
  const tell = (change) => line.status({ type: 'status', state: { ...state, ...change }, connected: true, ready: true, behind: 0 });
  return { match, sent, said, tell, hear: line.event };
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

test('peta_5 yang kotanya jatuh lebih dulu tetap melihat hasil timnya', () => {
  const { match, hear } = together();
  const shown = [];
  match.onGone = (why) => shown.push(why);
  match.onEnd = (won, fallen) => shown.push([won, fallen]);
  const line = (defeated) => ({ defeated, deals: [] });
  const at = (ending, won, mate) => ({ ...panel(ending), won, players: [line(true), line(false), line(mate)] });
  match.receivePanel(at(null, false, false));
  match.receivePanel(at(null, false, false));
  assert.deepEqual(shown, [[false, true]], 'timnya masih bermain');
  hear({ type: 'gone', why: 'no-room' });
  match.receivePanel(at('ending-conquest', true, false));
  match.receivePanel(at('ending-conquest', true, false));
  assert.deepEqual(shown, [[false, true], 'no-room', [true, false]]);
});

test('peta_5 yang kalah lebih dulu melihat hasilnya lagi setelah laga bersamanya selesai', () => {
  const { match } = together();
  const shown = [];
  match.onEnd = (won, fallen) => shown.push([won, fallen]);
  const line = (defeated) => ({ defeated, deals: [] });
  const at = (ending) => ({ ...panel(ending), players: [line(true), line(false), line(true)] });
  for (const ending of [null, null, 'ending-conquest', 'ending-conquest']) match.receivePanel(at(ending));
  assert.deepEqual(shown, [[false, false], [false, false]]);
});

test('peta_5 yang kalah dari bot melihat layar akhirnya sekali saja', () => {
  const match = resumed(panel(null));
  let shown = 0;
  match.onEnd = () => { shown += 1; };
  const line = (defeated) => ({ defeated, deals: [] });
  for (const ending of [null, 'ending-conquest']) match.receivePanel({ ...panel(ending), players: [line(true), line(false), line(false)] });
  assert.equal(shown, 1);
});

test('ui_8 pesan yang menunjuk tempat dikirim setelah tempatnya diklik', () => {
  const { match, sent, said } = together();
  match.tell(6);
  assert.deepEqual(sent, [[true, null, 6]], 'yang tidak menunjuk tempat langsung terkirim');
  match.tell(1);
  assert.equal(sent.length, 1);
  match.select({ x: 5, y: 5 }, false, false);
  assert.deepEqual(sent[1], [true, [2048, 3072], 1]);
  match.tell(2);
  match.lookAt(10, 20);
  assert.deepEqual(sent[2], [true, [10240, 20480], 2], 'peta mini juga bisa ditunjuk');
  match.tell(2);
  match.cancel();
  match.select({ x: 5, y: 5 }, false, false);
  assert.equal(sent.length, 3);
  assert.equal(said.length, 3, 'pengirim melihat pesannya sendiri');
});

test('ui_8 pesan dari yang dibisukan, yang tidak dikenal, dan yang menunjuk ke luar peta', () => {
  const { hear, said } = together();
  hear({ type: 'signal', from: 3, team: false, at: null, say: 6 });
  hear({ type: 'signal', from: 1, team: false, at: null, say: 200 });
  assert.equal(said.length, 0);
  hear({ type: 'signal', from: 1, team: true, at: [-5, 2 ** 30], say: 0 });
  assert.deepEqual(said, [[1, 0, [0, 63], true]]);
});

test('ui_8 laga sendirian tidak punya teman bicara', () => {
  const session = { listen() {}, watch() {}, client: box, signal: () => assert.fail('tidak ada yang mendengar') };
  const match = new module.Match(session, box, box);
  match.tell(6);
  assert.equal(match.ping({ x: 1, y: 1 }), false);
});

test('tek_18 rekaman tidak memberi tombol perintah', () => {
  const session = { listen() {}, watch() {}, client: box, replay: { player: 0 } };
  const match = new module.Match(session, box, box);
  const rival = { defeated: false, deals: [{ key: 'action-tribute' }] };
  const console = { trust: [50, 0], programs: [{ key: 'program-shield' }], controls: [{ key: 'control-free' }] };
  const selection = { queue: [{ key: 'unit-worker', cancel: '{}' }] };
  const shown = { buttons: [{ key: 'action-attack' }], idle_workers: [7], players: [rival], console, selection };
  match.receivePanel({ ...panel('ending-score'), ...shown });
  assert.deepEqual([match.panel.buttons, match.panel.idle_workers, match.panel.players[0].deals], [[], [], []]);
  assert.deepEqual(match.panel.console, { trust: [50, 0], programs: [], controls: [] }, 'angkanya tetap terlihat');
  assert.deepEqual(match.panel.selection.queue, [{ key: 'unit-worker', cancel: null }]);
});

test('tek_18 ketukan dan klik kanan saat menonton tidak pernah menjadi perintah', () => {
  const picked = [];
  const client = new Proxy(
    { army: () => [7], pick: () => 9, is_own: (id) => id === 7, ground: () => [1024, 1024], mark: () => assert.fail('tanda perintah') },
    { get: (own, key) => own[key] ?? box },
  );
  const point = () => assert.fail('perintah');
  const session = { listen() {}, watch() {}, client, point, select: (ids) => picked.push(ids), replay: { player: 0 } };
  const match = new module.Match(session, box, box);
  match.selectArmy();
  match.order({ x: 1, y: 1 }, false);
  match.orderAt(3, 3);
  match.tap({ x: 1, y: 1 }, false);
  assert.deepEqual(picked, [[7], [9]], 'mengetuk unit lawan memilihnya');
});
