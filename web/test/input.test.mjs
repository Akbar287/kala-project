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
const { attachInput } = await import('../src/input.ts');

function setup() {
  const world = new Target();
  const calls = [];
  const record = (name) => (...args) => calls.push([name, ...args]);
  const update = attachInput(world, { pan: record('pan'), zoom: record('zoom'), order: record('order') });
  const pointer = (type, pointerId, clientX, clientY, pointerType = 'mouse', button = 0) =>
    world.fire(type, { pointerId, clientX, clientY, pointerType, button });
  return { world, calls, update, pointer };
}

test('ui_3 klik kiri, klik kanan, dan ketukan memberi perintah', () => {
  const { calls, pointer } = setup();
  pointer('pointerdown', 1, 300, 200);
  pointer('pointerup', 1, 302, 201);
  pointer('pointerdown', 1, 400, 200, 'mouse', 2);
  pointer('pointerup', 1, 400, 200, 'mouse', 2);
  pointer('pointerdown', 5, 50, 60, 'touch');
  pointer('pointerup', 5, 50, 60, 'touch');
  assert.deepEqual(calls, [['order', 302, 201], ['order', 400, 200], ['order', 50, 60]]);
});

test('ui_3 menggeser satu jari menggerakkan kamera, bukan memberi perintah', () => {
  const { calls, pointer } = setup();
  pointer('pointerdown', 5, 100, 100, 'touch');
  pointer('pointermove', 5, 130, 100, 'touch');
  pointer('pointerup', 5, 130, 100, 'touch');
  assert.deepEqual(calls, [['pan', -30, 0]]);
});

test('ui_3 mencubit hanya mengubah zoom dan tidak pernah memberi perintah', () => {
  const { calls, pointer } = setup();
  pointer('pointerdown', 1, 100, 100, 'touch');
  pointer('pointerdown', 2, 200, 100, 'touch');
  pointer('pointermove', 2, 300, 100, 'touch');
  pointer('pointerup', 2, 300, 100, 'touch');
  pointer('pointerup', 1, 100, 100, 'touch');
  assert.deepEqual(calls.find(([name]) => name === 'zoom'), ['zoom', 0.5, 200, 100]);
  assert.ok(!calls.some(([name]) => name === 'order'));
});

test('ui_3 kamera berhenti saat mouse keluar jendela atau tombol dilepas', () => {
  const { world, calls, update, pointer } = setup();
  pointer('pointermove', 1, 999, 300);
  update(0.1);
  assert.deepEqual(calls.at(-1), ['pan', 90, 0]);
  document.documentElement.fire('mouseleave');
  calls.length = 0;
  update(0.1);
  assert.deepEqual(calls, []);
  world.fire('keydown', { code: 'KeyW' });
  update(0.1);
  assert.deepEqual(calls.at(-1), ['pan', 0, -90]);
  window.fire('keyup', { code: 'KeyW' });
  calls.length = 0;
  update(0.1);
  assert.deepEqual(calls, []);
});
