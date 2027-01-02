@AGENTS.md

# Khusus Claude Code

`AGENTS.md` berlaku penuh dan dimuat lewat baris impor di atas. Jangan menghapus baris itu: kalau repo punya `CLAUDE.md`, Claude Code tidak membaca `AGENTS.md` dengan sendirinya. Bagian ini hanya menambah hal khusus Claude Code.

## Membaca spesifikasi

- `specification.md` panjangnya lebih dari 1.300 baris. Jangan mengimpornya dengan `@` dan jangan membacanya utuh.
- Cari judulnya dengan `grep -n '^##' specification.md`, lalu baca rentang baris yang perlu saja.
- Untuk satu bangsa, cukup `grep '^| IDN ' specification.md`. Notasi kolomnya dijelaskan di awal Lampiran B.

## Alur kerja

- Pakai plan mode di awal milestone, dan untuk perubahan di `kala_sim`, `kala_net`, atau format data. Tunggu persetujuan sebelum menulis kode.
- Perubahan lain langsung dikerjakan tanpa meminta izin.
- Untuk pekerjaan lebih dari tiga langkah, buat daftar tugas dengan satu kode aturan per tugas.
- Tulis test untuk kode aturan lebih dulu, lihat test itu gagal, baru tulis implementasinya.

## Membuktikan hasil

- Jangan menyatakan selesai karena kodenya terlihat benar. Jalankan perintahnya dan kutip hasilnya.
- Simulasi atau bot berubah: `cargo xtask det` dan `cargo xtask bench`.
- Tampilan berubah: `cargo xtask dev`, buka di browser, ambil tangkapan layar normal dan dengan `?gl`, lalu lihat gambarnya.
- Data bangsa berubah: `cargo xtask data`, lalu laga bot untuk bangsa itu.
- Kalau ada yang tidak bisa diuji di mesin ini, misalnya Safari atau ponsel, katakan terus terang.

## Subagen

- Cocok untuk membaca sumber crate yang besar, memeriksa fakta sejarah satu bangsa, dan meninjau perubahan tanpa melihat proses pembuatannya.
- Di M7, satu subagen menangani empat sampai enam bangsa. Subagen konten hanya boleh menulis di `assets/data/nations/`, `assets/i18n/`, `assets/art/`, dan `docs/sumber/`, tidak di `crates/`.
- Hasil subagen tetap diperiksa dengan `cargo xtask check` sebelum digabung.

## Menjaga file ini tetap pendek

`CLAUDE.md` dan `AGENTS.md` dimuat di setiap sesi. Jaga masing-masing di bawah 200 baris. Aturan yang hanya berlaku untuk satu folder masuk ke `.claude/rules/`, misalnya `.claude/rules/simulasi.md`:

```markdown
---
paths:
  - "crates/kala_sim/**/*.rs"
  - "crates/kala_bot/**/*.rs"
---

Perubahan di sini wajib lolos `cargo xtask det`.
```

## Saat konteks dirangkum

Simpan di ringkasan: milestone aktif, kode aturan yang sedang dikerjakan, file yang sudah diubah, perintah terakhir beserta hasilnya, dan keputusan pemilik proyek.

## Komunikasi

Jawab pemilik proyek dalam bahasa Indonesia yang sederhana. Jelaskan dampaknya bagi pemain, bukan hanya perubahan kodenya.
