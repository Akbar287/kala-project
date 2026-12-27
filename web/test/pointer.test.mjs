import assert from 'node:assert/strict';
import { test } from 'node:test';
import { finishedLessons, nextMove } from '../src/pointer.ts';

const button = (page, slot, key, open = null) => ({ page, slot, key, open });
/** Kisi pekerja: halaman pertama membuka halaman ekonomi, yang bersambung ke halaman 17. */
const GRID = [
  button(0, 0, 'menu-economy', 1), button(0, 1, 'menu-military', 2), button(1, 0, 'building-house'),
  button(1, 10, 'menu-more', 17), button(1, 11, 'menu-back', 0), button(17, 0, 'building-market'),
  button(17, 1, 'menu-back', 1), button(2, 0, 'building-barracks'), button(2, 1, 'menu-back', 0),
];
const CONSOLE = [button(0, 0, 'program-logistics'), button(0, 1, 'action-strike')];
const lesson = (given) => ({ pick: null, army: false, press: null, place: null, look: null, note: null, ...given });
const screen = (given) => ({ buttons: GRID, console: CONSOLE, page: 0, consoleOpen: false, rivalOpen: false, mode: undefined, ...given });

test('s8_2 satu penunjuk: pilih dulu, lalu tombol, lalu tempatnya', () => {
  const at = [10, 20, 3];
  assert.deepEqual(nextMove(lesson({ pick: at, press: 'building-house' }), screen({})), { act: 'pick', at });
  assert.deepEqual(nextMove(lesson({ army: true }), screen({})), { act: 'army' });
  const build = lesson({ press: 'building-house', place: at });
  assert.deepEqual(nextMove(build, screen({ page: 1 })), { act: 'press', key: 'building-house' });
  assert.deepEqual(nextMove(build, screen({ page: 1, mode: 'building-house' })), { act: 'place', at });
  assert.deepEqual(nextMove(lesson({ place: at }), screen({})), { act: 'order', at }, 'tanpa tombol berarti klik cerdas');
  assert.deepEqual(nextMove(lesson({ note: 'lesson-wait-build', look: at }), screen({})), { act: 'wait', at });
});

test('s8_2 tombol di halaman lain ditunjuk lewat jalannya', () => {
  const market = lesson({ press: 'building-market', place: [1, 2, 3] });
  const keys = [0, 1, 17].map((page) => nextMove(market, screen({ page })).key);
  assert.deepEqual(keys, ['menu-economy', 'menu-more', 'building-market']);
  assert.equal(nextMove(market, screen({ page: 2 })).key, 'menu-back', 'salah halaman: kembali dulu');
});

test('s8_2 panel yang menutupi tombolnya dibuka atau ditutup dulu', () => {
  const strike = lesson({ press: 'action-strike', place: [1, 2, 3] });
  assert.deepEqual(nextMove(strike, screen({})), { act: 'console' });
  assert.deepEqual(nextMove(strike, screen({ consoleOpen: true })), { act: 'press', key: 'action-strike' });
  const house = lesson({ press: 'building-house', place: [1, 2, 3] });
  assert.deepEqual(nextMove(house, screen({ consoleOpen: true })), { act: 'console' });
  assert.deepEqual(nextMove(house, screen({ rivalOpen: true })), { act: 'rival' });
  // Panel datang sedikit terlambat setelah pilihannya berganti.
  assert.deepEqual(nextMove(lesson({ press: 'age-bronze' }), screen({})), { act: 'wait', at: null });
});

test('ui_3 bangunan yang masih menunggu tempat dibatalkan sebelum memilih yang lain', () => {
  const armed = screen({ page: 1, mode: 'building-house' });
  assert.deepEqual(nextMove(lesson({ pick: [1, 2, 3] }), armed), { act: 'cancel', key: 'building-house' });
  assert.deepEqual(nextMove(lesson({ place: [1, 2, 3] }), armed), { act: 'cancel', key: 'building-house' });
  assert.equal(nextMove(lesson({ press: 'building-market' }), armed).key, 'menu-more', 'tombol lain langsung menggantikannya');
});

test('s8_2 daftar pelajaran yang selesai tahan terhadap isi yang rusak', () => {
  const known = ['economy', 'territory', 'combat', 'ai'];
  assert.deepEqual(finishedLessons(null, known), []);
  assert.deepEqual(finishedLessons('combat,economy,lama,combat', known), ['economy', 'combat']);
});
