# Status pengerjaan

Milestone aktif: **M0 Fondasi**, belum selesai. Kodenya sudah lengkap, tetapi sebagian bukti di perangkat sungguhan belum ada.

## M0 Fondasi

| Kriteria §16 | Status | Bukti |
|---|---|---|
| 1.000 unit bergerak di Chrome | Lolos | Chrome 159, WebGPU dan WebGL2, 25 Desember 2026 |
| 1.000 unit bergerak di Safari | Lolos | Safari 27.0.1, WebGPU dan WebGL2, 25 Desember 2026 |
| 1.000 unit bergerak di Firefox | Lolos | Firefox 162, WebGPU dan WebGL2, 25 Desember 2026 |
| 1.000 unit bergerak di Edge | Belum diuji | Belum dipasang: butuh kata sandi Mac dan ruang disk |
| `UJI-2` lolos | Lolos | `cargo xtask det`, ditambah tiga replay yang sama di Chrome, Safari, dan Firefox |
| Laju gambar di satu laptop | Sebagian | Safari 59 fps, Firefox 59,7 fps. Chrome perlu diukur ulang saat laptop diisi daya |
| Laju gambar di satu ponsel Android | Belum diukur | |
| Laju gambar di satu iPhone | Belum diukur | |
| CI | Ditulis, belum pernah dijalankan | Repo belum ada di GitHub |

### Kode aturan yang sudah punya test

`TEK-1` sampai `TEK-7`, `TEK-9`, `TEK-10`, `TEK-14`, `TEK-18`, `KEP-4`, `KEP-10`, `DATA-2`, `UJI-2`, `UI-3`, `UI-5`, `SENI-1`, `SENI-2`, `SENI-8`.

Sebagian saja:

- `TEK-9`: cache 64 flow field sudah ada. Pembatalan per sektor menunggu bangunan di M1.
- `UI-3`: kamera dan perintah berjalan sudah ada. Memilih unit, grup, dan antrean menyusul di M1.

Diperiksa di browser, belum punya test otomatis: `KEP-6`, `TEK-12`, `TEK-13` (selisih warna WebGPU dan WebGL2 0,00 dari 255 di adegan yang sama), dan `TEK-16` (GPU dimatikan lalu pulih di Chrome, Safari, dan Firefox, kedua jalur).

### Hasil ukur

MacBook Apple M4, 25 Desember 2026.

| Ukuran | Hasil | Target §14.1 |
|---|---|---|
| Tick 1.600 unit, peta 256×256, native | rata-rata 0,33 ms, terburuk 2,62 ms | 4 ms |
| Tick yang sama di Wasm (Node) | rata-rata 0,42 ms, terburuk 3,75 ms | |
| Wasm klien, Brotli | 740 KB | 1.536 KB |
| Wasm worker, Brotli | 33 KB | 512 KB |
| HUD, Brotli | 23 KB | 200 KB |
| Perintah gambar per frame | 9 | 300 |

Laju gambar 1.000 unit, jendela sekitar 1200×870 dengan kerapatan 2×, laptop memakai baterai:

| Browser | WebGPU | WebGL2 | Lama ukur |
|---|---|---|---|
| Safari 27.0.1 | 59 fps | 59,4 fps | 8 detik |
| Firefox 162 | 59,7 fps | 59,7 fps | 20 detik |
| Chrome 159 | 39,5 lalu 46,4 fps | 59,7 fps | 20 detik |
| Chrome 159, baterai 17% | 29,8 fps | 29,8 fps | 6 detik |
| Chrome 159, tanpa batas monitor | 858 fps | 290 fps | 6 detik |

Angka Chrome yang rendah kemungkinan besar datang dari luar Kala. Saat baterai 17%, adegan berisi satu unit pun terkunci di 29,8 fps, sedangkan tanpa batas monitor lajunya ratusan fps. Dugaannya Penghemat Energi Chrome, tetapi mematikannya lewat opsi baris perintah tidak menghilangkan batas itu, jadi penyebab pastinya belum terbukti. Ukur ulang saat diisi daya sebelum kriteria ini dinyatakan lolos. Beban 1.600 unit dari §14.1 juga belum diukur laju gambarnya.

## Cara mengukur di perangkat lain

1. `cargo xtask dev --release`. Untuk ponsel di Wi-Fi yang sama, tambahkan `--lan` dan buka lewat `https://`.
2. Buka `/?report=<nama>`, dan sekali lagi dengan `&gl`. Biarkan halaman tetap di depan sampai judulnya menjadi "laporan terkirim", sekitar 25 detik.
3. Hasil dan tangkapan layarnya ada di `target/reports/`.

Laporan dengan `hiddenDuringRun: true` tidak sah: browser menahan gambar di jendela yang tertutup, dan lajunya bisa turun ke 1 fps. Ulangi pengukurannya.

Laju gambar harus diukur di jendela sungguhan. Tanpa jendela, Chrome membatasi laju gambarnya sendiri. `web/scripts/capture.mjs` hanya untuk tangkapan layar.

## Keputusan pemilik proyek

| Tanggal | Keputusan |
|---|---|
| 25 Desember 2026 | Tipe `Command` dan `Snapshot` tinggal di `kala_data`, karena sim, renderer, dan jaringan tidak boleh saling bergantung |
| 25 Desember 2026 | Dependensi tambahan: `thiserror`, `bytemuck`, `web-sys`, `js-sys`, `wasm-bindgen-futures`, `@fluent/bundle` |
| 25 Desember 2026 | `kala_bot` dan `kala_artgen` dibuat di M1, `kala_net` dan `kala_server` di M6 |
| 25 Desember 2026 | `TEK-8` menyusul di M1 bersama medan, `TEK-15` di M8 |

## Catatan untuk M1

- Kavaleri masih menembus kerumunan infanteri saat berjalan bersama. Setelah sampai, tidak ada unit yang bertumpuk.
- Unit yang tujuannya berbeda-beda lebih dari 64 titik akan membuat ulang flow field terus-menerus. `TEK-8` menyelesaikannya.
