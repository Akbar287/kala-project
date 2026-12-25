// Mengukur waktu tick di Wasm lewat Node. Dipanggil oleh `cargo xtask bench`.
// Skenario dan tujuannya sama dengan pengukuran native di xtask/src/bench.rs.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const [module, file, count] = process.argv.slice(2);
const { Sim } = createRequire(import.meta.url)(module);
const data = readFileSync(file);
const ticks = Number(count);
const TILE = 1024;
const SMART = 0;
const targets = [[220, 40], [30, 210], [200, 220], [40, 30], [128, 128]];

function measure(label, sim, before = () => {}) {
  const times = [];
  for (let tick = 0; tick < ticks; tick += 1) {
    before(tick);
    const start = performance.now();
    sim.step();
    times.push(performance.now() - start);
  }
  const average = times.reduce((sum, time) => sum + time, 0) / times.length;
  times.sort((a, b) => a - b);
  const percentile = times[Math.floor((times.length * 99) / 100)];
  const show = (value) => value.toFixed(2);
  const line = `rata-rata ${average.toFixed(3)} ms, persentil 99 ${show(percentile)} ms, terburuk ${show(times.at(-1))} ms`;
  console.log(`  ${label.padEnd(34)} ${line}`);
}

const crowd = Sim.crowd(data, 7, 256, 1600);
crowd.select(Uint32Array.from({ length: 1600 }, (_, id) => id));
measure('bergerak, Wasm', crowd, (tick) => {
  if (tick % 300 !== 0) return;
  const [x, y] = targets[(tick / 300) % targets.length];
  crowd.point(SMART, 0, x * TILE, y * TILE, 0, false);
});
measure('bertempur, Wasm', Sim.battle(data, 7, 256, 200, 8, false));
measure('darat, laut, udara, Wasm', Sim.battle(data, 7, 256, 200, 8, true));
