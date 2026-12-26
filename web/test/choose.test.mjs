import assert from 'node:assert/strict';
import { test } from 'node:test';
import { drawLots, GENERAL, matching, RANDOM } from '../src/choose.ts';

const nation = (code, region, ...styles) => ({ code, kit: 'x', region, level: 'A', styles });
const NATIONS = [
  nation('AAA', 'region-asia', 'style-maritime', 'style-trade'),
  nation('BBB', 'region-africa', 'style-trade'),
  nation('CCC', 'region-asia', 'style-cavalry'),
];
const NAMES = { AAA: ['Pulau Éden', 'Eden Isle'], BBB: ["Côte d'Uji", 'Test Coast'], CCC: ['Padang', 'Steppe'] };
const names = (code) => NAMES[code];
const codes = (...filters) => matching(NATIONS, names, ...filters).map((found) => found.code);

test('bgs_2 bangsa dicari menurut nama dalam kedua bahasa, wilayah, dan gaya main', () => {
  assert.deepEqual(codes('', '', ''), ['AAA', 'BBB', 'CCC']);
  assert.deepEqual(codes(' eden ', '', ''), ['AAA']);
  assert.deepEqual(codes("COTE D'U", '', ''), ['BBB']);
  assert.deepEqual(codes('ccc', '', ''), ['CCC']);
  assert.deepEqual(codes('', 'region-asia', ''), ['AAA', 'CCC']);
  assert.deepEqual(codes('', 'region-asia', 'style-trade'), ['AAA']);
  assert.deepEqual(codes('steppe', 'region-africa', ''), []);
});

test('bgs_2 bangsa yang diundi tidak kembar selama masih ada pilihan lain', () => {
  for (const roll of [0, 0.4, 0.999]) {
    const drawn = drawLots(['AAA', RANDOM, RANDOM, GENERAL], NATIONS, () => roll);
    assert.deepEqual([drawn[0], drawn[3]], ['AAA', GENERAL]);
    assert.deepEqual(drawn.slice(1, 3).toSorted(), ['BBB', 'CCC']);
  }
  // Pemain lebih banyak daripada bangsa: boleh kembar, tetapi tetap bangsa sungguhan.
  const crowd = drawLots(Array(6).fill(RANDOM), NATIONS, () => 0.5);
  assert.ok(crowd.every((code) => NAMES[code]));
  assert.deepEqual(drawLots([RANDOM], [], () => 0), [GENERAL]);
});
