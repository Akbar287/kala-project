// Ukuran file rilis setelah Brotli terhadap anggaran §14.1. Dipanggil oleh `cargo xtask bench`.
import { readdirSync, readFileSync } from 'node:fs';
import { brotliCompressSync } from 'node:zlib';

const folder = new URL('../../dist/assets/', import.meta.url);
const files = readdirSync(folder);
const rows = process.argv.slice(2);

/** Jumlah byte berkas yang cocok, atau kelompok terbesarnya kalau polanya berkurung. */
function largest(pattern) {
  const groups = new Map();
  for (const file of files) {
    const found = new RegExp(pattern).exec(file);
    if (!found) continue;
    const bytes = brotliCompressSync(readFileSync(new URL(file, folder))).length;
    groups.set(found[1], (groups.get(found[1]) ?? 0) + bytes);
  }
  return Math.max(0, ...groups.values());
}

for (let index = 0; index < rows.length; index += 4) {
  const [name, pattern, target, limit] = rows.slice(index, index + 4);
  const parts = pattern.split(' + ').map(largest);
  const size = parts.reduce((sum, bytes) => sum + bytes, 0) / 1024;
  const verdict = parts.includes(0) || size > Number(limit) ? 'GAGAL' : size > Number(target) ? 'lewat target' : 'lolos';
  if (verdict === 'GAGAL') process.exitCode = 1;
  console.log(`  ${verdict.padEnd(12)} ${name}: ${size.toFixed(0)} KB, target ${target} KB, batas ${limit} KB`);
}
