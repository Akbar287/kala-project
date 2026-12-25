// Menjalankan replay emas di Wasm lewat Node. Dipanggil oleh `cargo xtask det`.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const [module, data, ...replays] = process.argv.slice(2);
const { run_golden } = createRequire(import.meta.url)(module);
let failed = replays.length === 0;
for (const file of replays) {
  const run = run_golden(readFileSync(data), readFileSync(file));
  const difference = run.first_difference;
  failed ||= difference !== undefined;
  const verdict = difference === undefined ? run.final_hash : `hash berbeda mulai tick ${difference}`;
  console.log(`           ${run.name} ${verdict}`);
}
process.exitCode = failed ? 1 : 0;
