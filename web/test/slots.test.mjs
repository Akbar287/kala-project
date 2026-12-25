import assert from 'node:assert/strict';
import { test } from 'node:test';
import { oldest } from '../src/slots.ts';

test('tek_17 simpanan otomatis tidak pernah menimpa yang terbaru', () => {
  assert.equal(oldest([undefined, undefined]), 0);
  assert.equal(oldest([500, undefined]), 1, 'yang kosong diisi dulu');
  assert.equal(oldest([undefined, 500]), 0);
  assert.equal(oldest([500, 900]), 0);
  assert.equal(oldest([900, 500]), 1);
});
