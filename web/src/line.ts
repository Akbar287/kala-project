type Cell = readonly [number, number];

/** Petak dari `from` (tidak ikut) sampai `to`, selalu bersisian supaya tidak ada celah menyerong. */
export function lineOfCells([fromX, fromY]: Cell, [toX, toY]: Cell): Cell[] {
  const cells: Cell[] = [];
  let [x, y] = [fromX, fromY];
  while (x !== toX || y !== toY) {
    const [restX, restY] = [toX - x, toY - y];
    if (Math.abs(restX) >= Math.abs(restY)) x += Math.sign(restX);
    else y += Math.sign(restY);
    cells.push([x, y]);
  }
  return cells;
}
