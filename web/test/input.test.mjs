import assert from 'node:assert/strict';
import { test } from 'node:test';

/** Elemen tiruan secukupnya: mencatat pendengar dan bisa memicu kejadian. */
class Target {
  listeners = {};
  addEventListener(type, listener) {
    this.listeners[type] = [...(this.listeners[type] ?? []), listener];
  }
  fire(type, event = {}) {
    for (const listener of this.listeners[type] ?? []) listener({ preventDefault() {}, ...event });
  }
  focus() {}
  setPointerCapture() {}
}

globalThis.window = new Target();
globalThis.document = Object.assign(new Target(), { documentElement: new Target() });
globalThis.innerWidth = 1000;
globalThis.innerHeight = 600;
globalThis.WheelEvent = { DOM_DELTA_LINE: 1 };
globalThis.HTMLElement = class {};
const { attachInput } = await import('../src/input.ts');

function setup(placing = false) {
  const world = new Target();
  const calls = [];
  const names = ['pan', 'zoom', 'select', 'selectBox', 'order', 'tap'];
  const record = names.map((name) => [name, (...args) => calls.push([name, ...args])]);
  const ignored = { hover() {}, band() {}, isPlacing: () => placing, key: () => false };
  const update = attachInput(world, { ...Object.fromEntries(record), ...ignored });
  const pointer = (type, pointerId, clientX, clientY, pointerType = 'mouse', button = 0, keys = {}) =>
    world.fire(type, { pointerId, clientX, clientY, pointerType, button, shiftKey: false, ...keys });
  const click = (x, y, button = 0, keys = {}, kind = 'mouse') => {
    pointer('pointerdown', 1, x, y, kind, button, keys);
    pointer('pointerup', 1, x, y, kind, button, keys);
  };
  return { world, calls, update, pointer, click };
}

test('ui_3 klik kiri memilih, klik kanan memberi perintah, Shift menambah', () => {
  const { calls, click } = setup();
  click(300, 200);
  click(400, 200, 2);
  click(500, 250, 0, { shiftKey: true });
  click(600, 200, 2, { shiftKey: true });
  assert.deepEqual(calls, [
    ['select', { x: 300, y: 200 }, false, false],
    ['order', { x: 400, y: 200 }, false],
    ['select', { x: 500, y: 250 }, true, false],
    ['order', { x: 600, y: 200 }, true],
  ]);
});

test('ui_3 klik ganda memilih semua yang sejenis', () => {
  const { calls, click } = setup();
  click(300, 200);
  click(301, 200);
  click(301, 200);
  assert.deepEqual(calls.map(([, , , same]) => same), [false, true, false]);
});

test('ui_3 menyeret tombol kiri menarik kotak pilih, kecuali saat menaruh bangunan', () => {
  for (const placing of [false, true]) {
    const { calls, pointer } = setup(placing);
    pointer('pointerdown', 1, 100, 100);
    pointer('pointermove', 1, 300, 250);
    pointer('pointerup', 1, 300, 250);
    const boxes = calls.filter(([name]) => name === 'selectBox');
    assert.deepEqual(boxes, placing ? [] : [['selectBox', { x: 100, y: 100 }, { x: 300, y: 250 }, false]]);
  }
});

test('ui_3 satu ketukan jari diteruskan sebagai ketukan', () => {
  const { calls, click } = setup();
  click(50, 60, 0, {}, 'touch');
  assert.deepEqual(calls, [['tap', { x: 50, y: 60 }, false]]);
});

test('ui_3 menggeser satu jari menggerakkan kamera, bukan memberi perintah', () => {
  const { calls, pointer } = setup();
  pointer('pointerdown', 5, 100, 100, 'touch');
  pointer('pointermove', 5, 130, 100, 'touch');
  pointer('pointerup', 5, 130, 100, 'touch');
  assert.deepEqual(calls, [['pan', -30, 0]]);
});

test('ui_3 menahan jari lalu menyeret menarik kotak pilih', (context) => {
  context.mock.timers.enable({ apis: ['setTimeout'] });
  const { calls, pointer } = setup();
  pointer('pointerdown', 5, 100, 100, 'touch');
  context.mock.timers.tick(400);
  pointer('pointermove', 5, 200, 180, 'touch');
  pointer('pointerup', 5, 200, 180, 'touch');
  assert.deepEqual(calls, [['selectBox', { x: 100, y: 100 }, { x: 200, y: 180 }, false]]);
});

test('ui_3 mencubit hanya menggerakkan kamera dan tidak pernah memberi perintah', () => {
  const { calls, pointer } = setup();
  pointer('pointerdown', 1, 100, 100, 'touch');
  pointer('pointerdown', 2, 200, 100, 'touch');
  pointer('pointermove', 2, 300, 100, 'touch');
  pointer('pointerup', 2, 300, 100, 'touch');
  pointer('pointerup', 1, 100, 100, 'touch');
  assert.deepEqual(calls.find(([name]) => name === 'zoom'), ['zoom', 0.5, 200, 100]);
  assert.ok(calls.every(([name]) => name === 'zoom' || name === 'pan'));
});

test('ui_3 kamera berhenti saat mouse keluar jendela atau tombol dilepas', () => {
  const { calls, update, pointer } = setup();
  pointer('pointermove', 1, 999, 300);
  update(0.1);
  assert.deepEqual(calls.at(-1), ['pan', 110, 0]);
  document.documentElement.fire('mouseleave');
  calls.length = 0;
  update(0.1);
  assert.deepEqual(calls, []);
  window.fire('keydown', { code: 'KeyW' });
  update(0.1);
  assert.deepEqual(calls.at(-1), ['pan', 0, -110]);
  window.fire('keyup', { code: 'KeyW' });
  calls.length = 0;
  update(0.1);
  assert.deepEqual(calls, []);
});
