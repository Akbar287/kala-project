# AGENTS.md

Petunjuk untuk semua agen pemrograman di repo Kala, RTS browser dengan 10 zaman dan 195 bangsa. `specification.md` menjelaskan apa yang dibangun. File ini mengatur cara mengerjakannya.

## Kondisi awal

Repo bisa saja masih kosong. Kalau folder `crates/` belum ada, tugas pertama adalah M0 di `specification.md` §16: membuat workspace, CI, dan perintah `setup`, `dev`, `check`, `det`, `bench`, `build` di bawah. `data`, `match`, dan `art` menyusul di M1. Perintah yang belum ada berarti belum dibuat, bukan rusak.

## Memulai tugas

1. Milestone aktif adalah yang pertama di §16 yang kriterianya belum lolos semua. Statusnya dicatat di `docs/progress.md`.
2. Baca hanya bagian spesifikasi yang ditunjuk tabel §0. Hampir separuh file itu adalah daftar bangsa.
3. Tulis rencana singkat: kode aturan yang dikerjakan (misalnya `EKO-5`), file yang berubah, test yang ditambah.
4. Kerjakan potongan kecil yang bisa diuji sendiri. Satu PR untuk satu kode aturan atau beberapa yang berkaitan erat.
5. Jalankan `cargo xtask check` sebelum menyatakan selesai, lalu perbarui `docs/progress.md`.

## Perintah

| Perintah | Fungsi |
|---|---|
| `cargo xtask setup` | Memasang target Wasm, `wasm-bindgen-cli`, dan paket npm `web/` sesuai versi terkunci |
| `cargo xtask dev` | Build debug, halaman di `http://localhost:5173`, dan `kala_server` untuk laga bersama |
| `cargo xtask check` | Format, Clippy, test, validasi data, cek TypeScript. Wajib lolos sebelum commit |
| `cargo xtask det` | Menjalankan replay emas di native dan Wasm, lalu membandingkan hash |
| `cargo xtask data` | Memvalidasi `assets/data/` dan `assets/i18n/` |
| `cargo xtask bench` | Mengukur waktu tick dan ukuran file terhadap anggaran §14.1 |
| `cargo xtask match --games 100 --players 2` | Laga bot tanpa layar. Opsi lain: `--size 0..2`, `--kind islands`, `--seed`, `--ages 1-10`, `--levels hard,normal`, `--verbose`, `--p1 IDN --p2 MNG` |
| `cargo xtask duel` | Sepuluh duel `UJI-3` dibandingkan dengan tabel §5.3 |
| `cargo xtask balance --games 100` | Kemenangan tiap bangsa lawan bangsa acak di tiga jenis peta (`UJI-8`), termasuk yang masih draf. Opsi: `--seed`, `--nations JPN,EGY` hanya mereka yang diukur, `--among IDN,MNG,JPN` hanya mereka yang bermain. Untuk semua bangsa, push commit berpesan `ukur: --games 400 --seed 5000` ke cabang `ukur/...` |
| `cargo xtask ladder` | Tiap tingkat bot lawan tingkat di bawahnya di tiga jenis peta, minimal 70% (§16). Opsi: `--maps N`, `--seed`, `--pair hard,normal` |
| `cargo xtask tempo` | Menit masuk tiap zaman oleh bot ekonomi dibanding §3.1 (`UJI-4`) |
| `cargo xtask net` | Laga delapan orang lewat jaringan yang sengaja buruk, tanpa beda hash (`UJI-9`). Opsi: `--minutes`, `--speed`, `--seed`, `--native`, `--wasm`. Laporannya di `target/net/` |
| `cargo xtask art` | Membuat ulang model, tekstur, dan ikon dari resep. Gambar pratinjaunya di `target/art/`. `cargo xtask art IDN` atau `cargo xtask art nusantara` untuk satu bangsa atau kit saja, `cargo xtask art umum` untuk ikon, unit, dan bangunan yang dipakai semua bangsa |
| `cargo xtask types` | Menulis ulang tipe pesan, data, dan paket seni untuk `web/` |
| `cargo xtask build` | Build rilis ke `dist/`. `cargo xtask build --server` membuat server Linux untuk image, ke `target/image/` |

Satu test saja: `cargo test -p kala_sim eko_5`. Tambahkan `?gl` di URL untuk memaksa jalur WebGL2.

## Peta repo

```text
crates/
  kala_data/     tipe data, pemuat, validator
  kala_sim/      simulasi deterministik, inti permainan
  kala_bot/      bot
  kala_net/      protokol perintah dan giliran
  kala_render/   renderer wgpu
  kala_client/   Wasm di main thread
  kala_worker/   Wasm di Web Worker
  kala_server/   lobi dan relay
  kala_artgen/   generator model dan tekstur
xtask/           perintah pengembang
web/             HUD dan menu (TypeScript, Vite)
assets/data/     angka dan konten dalam RON
assets/art/      resep seni
assets/i18n/     teks per bahasa
tests/replays/   replay emas
docs/            progress.md dan catatan keputusan
deploy/          image dan compose untuk server, dibuat CI di tiap push
```

## Aturan yang tidak boleh dilanggar

1. **Simulasi deterministik.** Di `kala_sim` dan `kala_bot` tidak ada `f32`, `f64`, `HashMap`, `HashSet`, waktu sistem, atau acak dari luar. `usize` tidak masuk ke hash, snapshot, atau simpanan. Rinciannya di §12.3, dan Clippy menegakkannya. Jangan mematikan lint itu.
2. **Arah dependensi.** `kala_sim` tidak mengenal render, browser, atau jaringan. `kala_render` dan `kala_client` hanya mengenal `Snapshot` dan `Command`. HUD di `web/` tidak menghitung aturan permainan.
3. **Bangsa adalah data.** Dilarang membuat percabangan berdasarkan kode bangsa di Rust atau TypeScript. Kekuatan bangsa memakai efek §13.3 atau `RuleId` di §7.7.
4. **Angka ada di data.** Biaya, HP, durasi, dan persentase dibaca dari `assets/data/`, bukan ditulis di kode.
5. **Keunikan.** Unit unik, tokoh, landmark, dan objek khas dimiliki tepat satu bangsa.
6. **WebGL2 wajib.** Fitur yang hanya jalan di WebGPU harus opsional.
7. **Teks lewat i18n.** Setiap teks baru ditulis dalam bahasa Indonesia dan Inggris.
8. **Aset milik sendiri.** Jangan menyalin nama, gambar, suara, teks, atau tata letak dari Age of Empires, Rise of Nations, atau game lain. Catat asal dan lisensi setiap aset di `assets/ASSETS.md`.
9. **Hormati budaya.** Ikuti `BGS-10` sampai `BGS-15`: tanpa sifat negatif, tanpa nabi atau sosok suci, tanpa tokoh yang wafat kurang dari 70 tahun lalu.
10. **Jangan mengakali test.** Jangan melemahkan test, anggaran, atau replay emas agar perubahan lolos. Kalau perilakunya memang sengaja berubah, jelaskan alasannya di pesan commit.

## Gaya kode

- Rust edisi 2024, `cargo fmt`, Clippy tanpa peringatan.
- Nama di kode memakai bahasa Inggris. Dokumen memakai bahasa Indonesia.
- Nama test memuat kode aturan: `fn eko_5_starting_resources()`.
- Library memakai `thiserror`. Di luar test, pakai `expect("alasan")`, bukan `unwrap()`.
- Perintah pemain yang tidak sah diabaikan oleh simulasi, tidak boleh membuat panic.
- Dalam satu tick jangan mengalokasikan memori per unit. Pakai ulang buffer.
- `unsafe` dilarang, kecuali di `kala_render`, `kala_client`, dan `kala_worker` dengan komentar `// SAFETY:`.
- TypeScript memakai mode `strict`, tanpa `any`. Tipe pesan dibuat dari Rust lewat `ts-rs`, jangan ditulis ulang.

## Versi dan API

Versi terkunci ada di Lampiran C spesifikasi. Jangan menaikkannya tanpa diminta.

- Sebelum menulis kode `wgpu`, baca sumbernya di `~/.cargo/registry/src/*/wgpu-31.0.1/src/api/`. API-nya sering berubah dan contoh di internet biasanya untuk versi lama. Di versi 31:
  - `Surface::get_current_texture()` mengembalikan enum `CurrentSurfaceTexture`, bukan `Result`.
  - Frame ditampilkan dengan `queue.present(texture)`.
  - `VertexState::buffers` dan `PipelineLayoutDescriptor::bind_group_layouts` berisi `Option`.
- `wasm-bindgen` dan `wasm-bindgen-cli` harus versi yang sama persis.
- Jangan memakai `wasm-opt --all-features`; hasilnya ditolak browser. Pakai daftar ini:

```bash
wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int \
  --enable-sign-ext --enable-mutable-globals --enable-multivalue \
  --enable-reference-types in.wasm -o out.wasm
```

## Resep: menambah satu bangsa

1. Ambil barisnya di Lampiran B, misalnya `grep '^| KEN ' specification.md`.
2. Periksa faktanya di minimal dua sumber per item: nama, zaman, asal, dan tahun wafat tokoh. Kalau ada yang keliru, usulkan perbaikan baris Lampiran B di PR yang sama. Jangan menggantinya diam-diam.
3. Buat `assets/data/nations/<KODE>.ron` mengikuti §13.1 dan isi `sources`.
4. Tulis teks Indonesia dan Inggris: nama, terjemahan, cara baca, dan penjelasan Pustaka 2–3 kalimat.
5. Buat resep seni. Unit unik butuh minimal satu bagian siluet sendiri, landmark butuh model sendiri.
6. Jalankan `cargo xtask data`, lalu `cargo xtask match --p1 <KODE> --p2 random --games 100`. Targetnya menang 45–55%.

Menambah bangsa tidak boleh menyentuh kode Rust, kecuali menulis `RuleId` yang sudah terdaftar di §7.7.

## Selesai berarti

- [ ] `cargo xtask check` lolos, dan `cargo xtask det` lolos kalau simulasi atau bot berubah.
- [ ] Setiap kode aturan yang dikerjakan punya test.
- [ ] Perubahan visual sudah dilihat di WebGPU dan WebGL2, dengan tangkapan layar di PR.
- [ ] Tidak ada kenaikan melewati anggaran §14.1.
- [ ] Teks baru ada dalam dua bahasa.
- [ ] `docs/progress.md` diperbarui.

## Tanya pemilik proyek dulu sebelum

- Menambah dependensi, efek data, atau `RuleId`.
- Mengubah format data, format simpanan, atau protokol jaringan.
- Mengubah cakupan, urutan milestone, atau keputusan `KEP-1` sampai `KEP-10`.
- Memakai aset, layanan, atau font berbayar.
- Menghapus data bangsa yang sudah berstatus `Final`.
- Menerbitkan ke internet atau membuat repo menjadi publik.

Kalau tiga percobaan gagal pada masalah yang sama, berhenti. Tulis apa yang sudah dicoba, pesan errornya, dan dua pilihan jalan keluar.

## Kerja paralel

Beberapa agen boleh bekerja bersamaan kalau areanya terpisah:

| Area | Folder |
|---|---|
| Simulasi dan bot | `kala_sim`, `kala_bot` |
| Tampilan | `kala_render`, `kala_client`, `kala_artgen` |
| Antarmuka | `web/`, `assets/i18n/` |
| Jaringan | `kala_net`, `kala_server` |
| Konten bangsa | `assets/data/nations/`, `assets/art/`, satu agen per kit budaya |

`kala_data` dipakai semua area. Perubahan di sana dikerjakan satu agen, digabung lebih dulu, lalu yang lain melanjutkan.

## Git

- Kerjakan di cabang seperti `m1/eko-5-modal-awal`, jangan langsung di `main`.
- Pesan commit diawali kode aturan: `EKO-5: modal awal pemain`.
- PR menyebut kode aturan, ringkasan perilaku, dan keluaran `cargo xtask check`.
- Jangan pernah meng-commit rahasia, token, atau file `.env`.
