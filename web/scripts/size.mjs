// Ukuran file rilis setelah Brotli terhadap anggaran §14.1. Dipanggil oleh `cargo xtask bench`.
import { readdirSync, readFileSync } from 'node:fs';
import { brotliCompressSync } from 'node:zlib';

const folder = new URL('../../dist/assets/', import.meta.url);
const files = readdirSync(folder);
const rows = process.argv.slice(2);
for (let index = 0; index < rows.length; index += 4) {
  const [name, pattern, target, limit] = rows.slice(index, index + 4);
  const matched = files.filter((file) => new RegExp(pattern).test(file));
  const bytes = matched.reduce((sum, file) => sum + brotliCompressSync(readFileSync(new URL(file, folder))).length, 0);
  const size = bytes / 1024;
  const verdict = matched.length === 0 || size > Number(limit) ? 'GAGAL' : size > Number(target) ? 'lewat target' : 'lolos';
  if (verdict === 'GAGAL') process.exitCode = 1;
  console.log(`  ${verdict.padEnd(12)} ${name}: ${size.toFixed(0)} KB, target ${target} KB, batas ${limit} KB`);
}
