// Mengukur waktu tick di Wasm lewat Node. Dipanggil oleh `cargo xtask bench`.
// Tujuannya memakai perintah yang sama dengan pengukuran native di xtask/src/bench.rs.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const [module, data, seed, size, units, ticks] = process.argv.slice(2);
const { Sim } = createRequire(import.meta.url)(module);
const sim = new Sim(readFileSync(data), Number(seed), Number(size), Number(units));

const TILE = 1024;
const targets = [[220, 40], [30, 210], [200, 220], [40, 30], [128, 128]];

/** Bilangan `postcard`: 7 bit per byte, bertanda memakai zigzag. */
function varint(value) {
  const bytes = [];
  let rest = value;
  while (rest > 127) {
    bytes.push((rest % 128) + 128);
    rest = Math.floor(rest / 128);
  }
  return [...bytes, rest];
}
const signed = (value) => varint(value >= 0 ? value * 2 : -value * 2 - 1);

function move([x, y]) {
  const ids = Array.from({ length: Number(units) }, (_, id) => varint(id)).flat();
  return Uint8Array.from([0, ...varint(Number(units)), ...ids, ...signed(x * TILE), ...signed(y * TILE)]);
}

const times = [];
for (let tick = 0; tick < Number(ticks); tick += 1) {
  if (tick % 300 === 0) sim.command(move(targets[(tick / 300) % targets.length]));
  const start = performance.now();
  sim.step();
  times.push(performance.now() - start);
}
const average = times.reduce((sum, time) => sum + time, 0) / times.length;
times.sort((a, b) => a - b);
const percentile = times[Math.floor((times.length * 99) / 100)];
const show = (value) => value.toFixed(2);
console.log(
  `rata-rata ${show(average)} ms, persentil 99 ${show(percentile)} ms, terburuk ${show(times.at(-1))} ms ` +
    `(Node ${process.version} ${process.arch})`,
);
