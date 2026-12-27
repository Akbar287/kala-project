// Menyiapkan versi .br dan .gz tiap berkas (TEK-20), supaya server tidak mengompres ulang tiap permintaan.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';

const root = process.argv[2];
let [before, after] = [0, 0];
for (const entry of readdirSync(root, { recursive: true, withFileTypes: true })) {
  if (!entry.isFile()) continue;
  const path = join(entry.parentPath, entry.name);
  const data = readFileSync(path);
  const brotli = brotliCompressSync(data, { params: { [constants.BROTLI_PARAM_SIZE_HINT]: data.length } });
  writeFileSync(`${path}.br`, brotli);
  writeFileSync(`${path}.gz`, gzipSync(data, { level: 9 }));
  before += data.length;
  after += brotli.length;
}
if (before === 0) throw new Error(`${root} kosong. Jalankan cargo xtask build dulu.`);
console.log(`${Math.round(before / 1024)} KB menjadi ${Math.round(after / 1024)} KB`);
