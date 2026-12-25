import assert from 'node:assert/strict';
import { test } from 'node:test';
import { lineOfCells } from '../src/line.ts';

test('ui_3 tembok yang ditarik tidak punya celah', () => {
  assert.deepEqual(lineOfCells([3, 3], [3, 3]), []);
  assert.deepEqual(lineOfCells([3, 3], [6, 3]), [[4, 3], [5, 3], [6, 3]]);
  const cells = [[0, 0], ...lineOfCells([0, 0], [-4, 7])];
  assert.deepEqual(cells.at(-1), [-4, 7]);
  for (let index = 1; index < cells.length; index += 1) {
    const [[ax, ay], [bx, by]] = [cells[index - 1], cells[index]];
    assert.equal(Math.abs(ax - bx) + Math.abs(ay - by), 1);
  }
});
