# Status pengerjaan

| Milestone | Status |
|---|---|
| **M0 Fondasi** | Belum selesai. Kodenya lengkap, sebagian bukti dari perangkat belum ada |
| **M1 Inti RTS** | Kriteria §16 lolos. `BOT-4` dipindah ke M2. Menunggu penilaian pemilik proyek setelah bermain |
| **M2 Sepuluh zaman** | Kriteria §16 lolos di cabang `m2/sepuluh-zaman`. Menunggu penilaian pemilik proyek setelah bermain |
| **M3 Sistem bangsa** | Diterima pemilik dengan catatan, di cabang `m3/bangsa`. `UJI-8` belum lolos untuk Italia, Meksiko, dan Mongolia, dan diukur lagi di M5 |
| **M4 Zaman AI** | Diterima pemilik dengan catatan, di cabang `m4/zaman-ai`. Angka proyek Superinteligensi diukur lagi di M5 |
| **M5 Bot dan latihan** | Selesai di cabang `m5/bot-latihan`. Kriteria tingkat bot lolos. Uji latihan oleh pemain baru dilewati atas keputusan pemilik. `UJI-8` belum lolos untuk Mali, Jepang, dan Amerika Serikat. Diterima pemilik dengan catatan, 28 Desember 2026 |
| **M6 Multiplayer** | Kodenya selesai. Kriteria §16, `UJI-9` lolos tujuh malam berturut-turut, sedang berjalan sejak 29 Desember 2026. Menunggu percobaan pemilik di VPS |
| **M7 195 bangsa** | Sedang dikerjakan di cabang `m7/195-bangsa` sejak 1 Januari 2027 |

## M7 195 bangsa

Rencana disetujui pemilik 1 Januari 2027, dikerjakan sampai selesai. `main` digabung di akhir tiap gelombang yang lolos semua pemeriksaan, paling cepat setelah malam ketujuh `UJI-9`.

| Tahap | Isi | Status |
|---|---|---|
| 1 | Alat: 185 draf data, `balance` dengan lawan acak, alur ukur di GitHub, gambar yang hanya dibuat ulang kalau berubah, pemeriksa tautan sumber | Selesai |
| 2 | 27 aturan khusus (§7.7) | Selesai |
| 3 | Penyetelan angka (`BGS-20`) | Sedang dikerjakan. Gaya bot dan kota kedua bot sudah disetel, angka tiap bangsa sedang diukur |
| 4 | Percontohan: lima bangsa Nusantara | Selesai |
| 5 | Enam gelombang: 180 bangsa dan 15 kit | 15 kit dan gelombang 1 (Asia, 20 bangsa) selesai. Gelombang 2 (Timur Tengah dan Afrika Utara) sedang dikerjakan |
| 6 | 24 bangsa tingkat menengah | Rancangan dan efeknya selesai, isinya ditulis bersama gelombangnya |
| 7 | Ukur akhir, tinjauan terpisah, browser, dan catatan | |

### Keputusan pemilik, 1 Januari 2027

- Daftar bangsa tetap 195. Bangsa di luar daftar PBB belum dimasukkan (§18).
- 24 bangsa tingkat B: Malaysia, Filipina, Vietnam, Tiongkok, Korea Selatan, India, Iran, Turki, Etiopia, Angola, Afrika Selatan, Madagaskar, Yunani, Spanyol, Prancis, Britania Raya, Jerman, Swedia, Polandia, Bulgaria, Haiti, Peru, Brasil, Selandia Baru. Masih bisa diganti sampai tahap 6.
- Fakta yang keliru di Lampiran B diperbaiki di commit yang sama dan dicatat di satu tabel. Yang peka dilaporkan di akhir tiap gelombang.
- Tempat ibadah yang masih dipakai diganti bangunan lain (`BGS-13`).
- Bangsa yang kekuatannya baru terasa di akhir laga atau butuh sekutu boleh mendapat bekal kecil di awal laga.
- Kekuatan Qatar menjadi "batas niaga energi 2× dan energi aman dari jarahan", jadi efek `Storage` dihapus dari §13.3.
- Bendera mengikuti yang dikibarkan di PBB. Tulisan suci diganti bidang polos.
- `UJI-8` diukur 400 laga per bangsa di peta baru. Yang di luar 45–55% diulang 1.200 laga, dan hasil itu yang dicatat.
- Format baru: tiga bangunan, satu perintah, dan satu formasi. Simpanan dan rekaman lama tidak bisa dibuka lagi.

### Yang diubah pada bot saat menyetel, 2 Januari 2027

Kekuatan bangsa diukur lewat laga bot, jadi kebiasaan bot yang merugikan ikut terbaca sebagai bangsa yang lemah atau kuat.

| Hal | Dulu | Sekarang |
|---|---|---|
| Kota kedua (`BOT-2`) | Bot menabung untuk Balai Kota sejak Zaman 3 dengan 20 pekerja, dan berhenti melatih pasukan selama itu. San Marino dan Vatikan, yang hanya boleh punya satu kota, menang 73% dan 68% tanpa bonus apa pun | Didirikan kalau pekerjanya sudah 80% dari sasaran zamannya dan harganya terbayar saat itu juga. Keduanya jadi 49% dan 48% dari 300 laga. Angkanya di `bots.ron` |
| Tokoh (`BGS-7`) | Tidak pernah terpanggil selama Balai Kota satu-satunya terus melatih dua pekerja | Mengantre di belakang dua pekerja itu |
| Gaya Bertahan (`BOT-4`) | Tambahan pemanah dan kendaraan. Menang 44,4% lawan gaya lain | Campuran pasukan tingkatnya sendiri. Menang 50,7% ±1,5 |
| Gaya Maritim (`BOT-4`) | Mengejar dua perahu nelayan tambahan di awal. Menang 46,9% | Tanpa tambahan itu. Menang 50,6% ±1,7 |

Karena itu bonus hasil negara kota sekarang kecil di tengah laga dan besar di akhir: 5% mulai Zaman 5, 15% mulai Zaman 7, dan 30% mulai Zaman 9, saat lawannya bisa punya lima kota.

### Tafsiran aturan khusus yang dipilih saat membuatnya `[awal]`

Bunyi akhirnya sudah ditulis di tabel §7.7. Yang dicatat di sini pilihan yang tidak tersurat di baris bangsanya.

| Aturan | Pilihan |
|---|---|
| `Guardians` (Andorra) | "Pendapatan dagang" berarti seluruh pemasukan Kekayaan, supaya terasa juga sebelum ada Pasar |
| `LocalBonus` (Papua Nugini) | Tiga pilihan per kota: Pangan; Kayu, Mineral, dan Energi; Kekayaan dan Pengetahuan |
| `SharedGoods` (Komoro) | Hanya objek khas yang terasa di seluruh negeri, bukan yang butuh bangunan sekutunya |
| `SafeReturn` (Liechtenstein) | Regunya semua prajurit dalam 12 petak dari pertempuran di luar wilayah sendiri |
| `MountainLevy` (Montenegro) | Berlaku juga di kaki gunung sampai 2 petak, karena tidak ada tempat kerja tepat di pegunungan |
| `WarNotice` (Swiss) | Di laga tim pun mulai damai dengan tim lawan. Setelah perang diumumkan, tidak bisa damai lagi |
| `WagonFort` (Ceko) | Alat kepung ikut dihitung, karena kendaraan baru ada di zaman 7 |
| `BaseLease` (Djibouti) | Bot tidak memakainya. Bagi bot, yang terasa hanya tambahan Kekayaannya |
| `Polder` (Belanda) | Satu petak satu bangunan, dan bisa ditarik berderet. Batas 60 petak menghitung yang sudah jadi |
| `TradePost` (Portugal, Kanada) | Pos yang kemudian masuk wilayah sendiri tetap membayar |
| `AtollCity` (Maladewa) | Tempat ikan di sekitar pulau baru dibiarkan, dan kapal di sana menyingkir |
| `BorrowedBuilding` (Suriname) | Tiga pilihannya masih sementara: Sawah Nickerie, Warung, dan Kampung Maroon. Diteliti ulang saat Suriname dibuat |
| `RiverChain` (Paraguay) | Batasnya 12 petak, bukan 6, karena sungai di peta "Sungai Besar" lebarnya 11. Dengan 6 petak rantainya tidak pernah terpasang di sana. Kapal di tempatnya menyingkir, dan kapal dagang lawan mencari rute lain |
| `Canal` (Panama) | Bot tidak menggali kanal. Bagi bot, yang terasa hanya kekuatan Panama yang lain |
| `Portage` (Nikaragua) | "Kapal kecil" berarti semua kapal yang bisa masuk air dangkal, jadi kapal perang besar tetap harus memutar |

## M6 Multiplayer

Rencana disetujui pemilik 28 Desember 2026, dikerjakan sampai selesai lalu dinilai. Cabang digabung ke `main` dan di-push di akhir tahap kalau semua pemeriksaan lolos.

| Tahap | Isi | Status |
|---|---|---|
| 1 | Tim tetap (§8.2, `EKO-13`, `PETA-5`), `LICENSE` | Selesai |
| 2 | Meja laga: dunia, bot, bot pengganti, dan catatan perintah (`TEK-18`, `BOT-3`) | Selesai |
| 3 | Protokol dan ruang sebagai logika murni (`NET-1` sampai `NET-5`) | Selesai |
| 4 | `kala_server` (`NET-2`, `NET-6`, `TEK-21`) | Selesai |
| 5 | `cargo xtask net` dan uji malam (`UJI-9`) | Selesai. Hitungan tujuh malam dimulai setelah kode jaringan terakhir masuk |
| 6 | Laga bersama di browser (`NET-1`, `NET-5`) | Selesai |
| 7 | Lobi dan tautan undangan (§8.2, `BGS-2`) | Selesai |
| 8 | Ping dan pesan siap pakai (`UI-8`) | Selesai |
| 9 | Tonton ulang (`TEK-18`) | Selesai |
| 10 | Image, ukuran, tinjauan terpisah, dan catatan (`TEK-20`, `UJI-6`) | Selesai |

### Keputusan pemilik, 28 Desember 2026

- Pemain yang putus ditunggu paling lama 60 detik, lalu bot menjaga kotanya sampai ia kembali.
- Repo tetap publik dengan semua hak dilindungi. "Kala" menjadi nama rilis.
- Dependensi baru hanya untuk server dan alat uji: `axum`, `tokio`, `tokio-tungstenite`, `serde_json`, `getrandom`. Yang dipakai akhirnya `tungstenite` 0.29.0, bagian dalam `tokio-tungstenite` dengan versi yang sama, karena alat ujinya tidak butuh lapisan tokio-nya.

### Aturan laga bersama yang tidak ada di spesifikasi `[awal]`

Angkanya di `assets/data/online.ron`.

| Hal | Aturan |
|---|---|
| Jam | Server mengirim satu giliran tiap 100 milidetik. Tiap perangkat menjalankannya 2 sampai 6 tick kemudian, menurut jeda pemain paling lambat |
| Putus | Laga berhenti paling lama 60 detik, dengan jatah 3 menit per orang sepanjang laga. Lebih dari separuh yang tersisa bisa memilih lanjut |
| Keluar sendiri | Bot langsung masuk, tanpa menunggu |
| Bot pengganti | Tingkat Sedang tanpa tambahan pemasukan. Pemiliknya mengambil alih begitu kembali |
| Kembali | Halaman yang masih terbuka menerima giliran yang terlewat. Halaman baru menerima salinan keadaan dari pemain tercepat, atau mengulang dari awal kalau laganya belum satu menit |
| Jeda | 3 kali per pemain. Siapa pun boleh melanjutkan, dan pindah tab tidak menjeda |
| Komputer lambat | Yang lain menunggu kalau ada yang tertinggal lebih dari 3 detik, dan bisa memilih lanjut. Yang ditunggu tidak ikut memilih |
| Salinan keadaan | Kalau cacat atau tidak kunjung selesai, diminta ke pemain lain. Yang sedang mengunduhnya dianggap putus setelah 60 detik diam, bukan 8 detik |
| Akhir laga | Laga berakhir setelah semua yang masih ditunggu melihat akhirnya, atau setelah semua orangnya kalah dan pergi. Yang kalah lebih dulu melihat hasilnya lagi saat laganya selesai |
| Hash berbeda | Laga dijeda, laporan disimpan, lalu yang berbeda menyalin dari kelompok terbanyak, atau dari pembuat ruang kalau seri. Lebih dari 3 kali berarti kursinya diserahkan ke bot |
| Ruang | Kode 10 huruf acak. Hilang begitu semua orang keluar, atau setelah semua halamannya tertutup 10 menit. Kursi yang halamannya tertutup disimpan 60 detik selama masih ada orang lain di ruang itu |
| Batas server | 500 ruang dan 4.000 sambungan. Per alamat: 16 ruang dan 64 sambungan. Per sambungan laga: 30 perintah dan 1.000 pesan tiap detik, 8 kali menyambung ulang tiap 20 detik, dan jatah byte perintah yang tumbuh bersama lamanya laga. Memori kontainernya dibatasi 512 MB |
| Nama | 2 sampai 16 huruf dan disaring. Yang ditolak menjadi "Pemain 3" |
| Rekaman | Sepuluh laga terakhir disimpan di browser, kalau lamanya paling sedikit satu menit. Isinya hanya perintah, jadi rekaman hanya terbuka di versi permainan yang sama |
| Menonton | Kecepatan 1, 2, 4, atau 8 kali. Bisa melompat maju dan mundur, serta melihat dari kursi siapa pun atau seluruh peta tanpa kabut |

### Uji jaringan buruk, tahap 5

`cargo xtask net` menjalankan server sungguhan dengan empat pemain native dan empat pemain Wasm. Tiap pemain lewat perantara yang menunda 100 sampai 250 milidetik per arah, menahan paket, dan memutus sambungan. Setelah selesai, rekamannya diputar ulang dan hash akhirnya dibandingkan.

| Laga, 28 Desember 2026 | Putus | Halaman dimuat ulang | Salinan keadaan | Bot pengganti | Beda hash |
|---|---|---|---|---|---|
| Seed 2, 20 menit, dua tim | 27 | 41 | 18 | 7 | Tidak ada |
| Seed 3, 20 menit, tanpa tim | 16 | 32 | 10 | 2 | Tidak ada |
| Seed 4, 20 menit, dua tim | 34 | 39 | 12 | 11 | Tidak ada |

Ketiganya memakai jam lima kali lebih cepat. Satu versi yang sengaja dirusak di satu pemain terdeteksi 10 tick kemudian, dan alatnya menunjuk pemain yang benar. Kolom salinan hanya menghitung pemain native, dan di tabel ini sebagian terlewat karena kesalahan alat ujinya.

### Hasil ukur akhir

| Pemeriksaan, 28 Desember 2026 | Hasil | Batas |
|---|---|---|
| `cargo xtask check` | 629 test Rust dan 44 test web | Semua lolos |
| `cargo xtask det` | 15 replay emas tidak berubah, native sama dengan Wasm | Harus sama |
| Satu tick, 1.600 unit | Rata-rata 0,34 sampai 0,45 ms native, 0,50 sampai 1,91 ms Wasm | 4 ms |
| Tujuh bot Sangat Sulit | Rata-rata 0,038 ms per tick | 1 ms |
| Wasm klien, worker, dan HUD | 871 KB, 498 KB, dan 150 KB | 1.536, 512, dan 200 KB |
| Aset inti | 1.111 KB | 5 MB |
| `cargo xtask duel` dan `tempo` | Selisih terbesar 10 poin dan 7,7%, tidak berubah | 10 poin dan 15% |

`cargo xtask net` dengan kode akhir, 20 menit, jam lima kali lebih cepat. Sekarang kira-kira sepertiga pemain memakai sambungan 1 Mbit per detik:

| Laga | Putus | Halaman dimuat ulang | Salinan ke pemain native | Bot pengganti | Beda hash |
|---|---|---|---|---|---|
| Seed 2, dua tim | 33 | 41 | 20 | 7 | Tidak ada |
| Seed 3, tanpa tim | 31 | 44 | 20 | 15 | Tidak ada |
| Seed 4, dua tim | 36 | 40 | 19 | 7 | Tidak ada |

### Diperiksa di browser

Dua orang bermain lewat klik di halaman pengembang, dan sekali lagi lewat image di belakang Caddy dan Nginx Proxy Manager 2.17.1 di laptop.

| Hal | Hasil |
|---|---|
| Lobi, tautan, tim, bangsa, bot, main lagi bersama | Berjalan, bahasa Indonesia dan Inggris, WebGPU dan WebGL2 |
| Satu halaman ditutup lalu dibuka lagi | Kembali dalam 0,5 detik, hash sama |
| Chrome bersama Firefox 162 | Hash sama di 211 tick lewat WebGPU dan 212 tick lewat WebGL2, termasuk setelah Firefox menerima salinan dari Chrome |
| Jeda 70 detik lewat proxy | Tetap tersambung |
| Tonton ulang | Keduanya melihat laga yang sama, juga setelah melompat mundur, dan setelah rekamannya diunduh lalu dibuka lagi |
| Server dinyalakan ulang di tengah laga | Pemain diberi tahu bahwa laganya terputus karena server baru menyala |
| Teks 80% dan 150% | Lobi, layar menunggu, pesan, dan tonton ulang terbaca dan tidak terpotong |

### Tinjauan terpisah

Dua peninjau membaca kodenya tanpa melihat proses pembuatannya: satu untuk tim, rekaman, dan layar, satu untuk jaringan dan server. Semua temuan yang bisa diperbaiki sudah diperbaiki, masing-masing dengan test yang gagal lebih dulu. Yang paling terasa bagi pemain:

- Dua sekutu yang mengepung kota yang sama justru saling menghentikan pengepungannya.
- Laga yang ramai menunggu jauh lebih lama dari 60 detik, dan pemain yang komputernya tertinggal tidak bisa dilewati.
- Pemain dengan internet lambat diputus terus saat menerima salinan laga besar.
- Ruang hilang 20 detik setelah pembuatnya membuka aplikasi lain di ponsel, misalnya untuk mengirim tautannya.
- Satu orang bisa menghabiskan memori atau semua ruang di server.

**Yang tidak bisa dicegah dengan cara ini (`NET-7`):**

- Pemain yang mengubah programnya bisa melihat seluruh peta.
- Di laga satu lawan satu, hash yang berbeda dimenangkan pembuat ruang, karena server tidak menjalankan simulasi.
- Salinan keadaan yang sengaja dirusak bisa menghentikan halaman penerimanya. Setelah halamannya dimuat ulang, salinannya diminta ke pemain lain.
- Batas per alamat memakai alamat yang dikabarkan Cloudflare. Kalau Nginx Proxy Manager bisa dicapai langsung dari internet, alamat itu bisa dipalsukan. Batas seluruh server tetap berlaku.

### Yang belum diuji di M6

- Tujuh malam `UJI-9`. Uji malamnya hanya berjalan dari `main`, tiap 01.17 WIB, dan hitungannya kembali ke nol kalau gagal.
- VPS dan Cloudflare milik pemilik, dan internet sungguhan antarkota.
- Ponsel, Safari, dan Edge.
- Rasa bermain bersama orang sungguhan. Semua lawan di pengujian ini skrip atau bot.

## Image untuk VPS

Keputusan pemilik, 27 Desember 2026: tiap `git push` diperiksa GitHub Actions, dan hasilnya image di GHCR. Dikerjakan sebelum M6. Repo-nya sudah di GitHub, dan cabang utamanya `main`.

- `.github/workflows/ci.yml` berjalan di tiap push. `check`, `det`, dan `bench` bersamaan, lalu job `image` membuat dan mengirim image kalau ketiganya lolos.
- Nama image `ghcr.io/<pemilik>/<repo>`. Cabang utama mendapat `latest`, cabang dan tag lain memakai namanya sendiri, dan semuanya punya `sha-<commit>` untuk kembali ke versi lama.
- `deploy/Dockerfile` memuat `dist/`, Caddy, dan `kala_server`, untuk `linux/amd64` dan `linux/arm64`. Keduanya di satu image supaya versinya selalu cocok (`NET-3`). Sejak M6, CI juga menjalankan `compose.yml`, membuka halamannya, dan membuat satu ruang sebelum menerbitkan image. Berkas `.br` dan `.gz` dibuat saat image dibangun (`TEK-20`). Tidak perlu header COOP/COEP (`KEP-6`).
- `deploy/compose.yml` untuk VPS pemilik: kontainer `kala` di jaringan `proxy-net`, dan `kala-server` yang hanya bisa dicapai dari `kala`. Tidak ada port terbuka. Nginx Proxy Manager meneruskan ke `http://kala:80`, dan HTTPS diurus di depannya. Tanpa HTTPS, browser menutup WebGPU dan permainan memakai WebGL2.
- Memperbarui image mengakhiri laga bersama yang sedang berjalan. `docker compose exec kala wget -qO- http://kala-server:8080/health` menampilkan banyaknya ruang, laga, dan sambungan.
- Di Nginx Proxy Manager, `Websockets Support` harus menyala dan `Cache Assets` harus mati. `Cache Assets` mengganti `Cache-Control`, membuang `Vary`, dan menyimpan versi Brotli untuk semua peminta.

| Bukti, 27 Desember 2026 | Hasil |
|---|---|
| Langkah CI di kontainer Linux arm64 dengan salinan repo yang segar | `setup`, `check` (542 test Rust, 25 test web), `det` (15 replay), `bench`, dan `build` lolos |
| `bench` di Linux | Tick rata-rata paling berat 0,88 ms native dan 3,4 ms Wasm, target 4 ms |
| Image dibuka di Chrome | Menu dan laga berjalan tanpa galat, normal dan `?gl` |
| Server di image | Berkas dikirim dengan Brotli dan isinya sama, `assets/` disimpan browser setahun, dan `index.html` selalu ditanyakan ulang |
| Workflow di GitHub | Lolos di percobaan pertama, 10 menit 26 detik untuk commit `77fdaa3`. Image `latest`, `main`, dan `sha-77fdaa3` terbit untuk amd64 dan arm64 |
| Image amd64 dari GHCR di belakang Nginx Proxy Manager 2.17.1 | Laga berjalan di Chrome tanpa galat, normal dan `?gl`, dan tetap tersambung setelah kontainernya diganti. Amd64 dijalankan lewat emulasi |
| `actionlint` | Tanpa temuan |

**Belum diuji:** VPS dan domain sungguhan, termasuk Cloudflare di depannya.

## M5 Bot dan latihan

Dikerjakan di cabang `m5/bot-latihan` sampai selesai, lalu dinilai pemilik.

| Tahap | Isi | Status |
|---|---|---|
| 1 | Tingkat dan tambahan pemasukan tiap pemain, `cargo xtask ladder` (`BOT-3`, `EKO-3`) | Selesai |
| 2 | Data lima tingkat dan titik awal tangganya (§9) | Selesai |
| 3 | Kecakapan ekonomi (`BOT-2`) | Selesai |
| 4 | Kecakapan militer (`BOT-1`, `BOT-2`, `TMP-8`) | Selesai |
| 5 | Kalibrasi tangga (§16) | Selesai |
| 6 | Pilihan tingkat di menu (§9, `UI-5`) | Selesai |
| 7 | Mesin latihan dan pelajaran Ekonomi (§8.2) | Selesai |
| 8 | Pelajaran Wilayah, Tempur, dan Zaman AI (§8.2) | Selesai |
| 9 | Keseimbangan bangsa dan proyek dengan bot Sulit (`UJI-8`, `ZAI-8`) | Selesai. Lima dari delapan bangsa di 45–55% |
| 10 | Laga ukur, replay baru, tinjauan terpisah, dan catatan ini (`UJI-2`, `4`, `6`) | Selesai |

### Hasil ukur akhir

**Kriteria §16 "tiap tingkat menang minimal 70% melawan tingkat di bawahnya" lolos.** Diukur 27 Desember 2026, 240 laga tiap pasangan, tempat ditukar, di peta yang tidak pernah dipakai menyetel.

| Pasangan | Menang tingkat atas | Benua | Kepulauan | Stepa |
|---|---|---|---|---|
| Mudah lawan Santai | 100% | 100% | 100% | 100% |
| Sedang lawan Mudah | 83,8% ± 4,7 | 88% | 81% | 83% |
| Sulit lawan Sedang | 84,2% ± 4,6 | 93% | 76% | 84% |
| Sangat Sulit lawan Sulit | 99,6% | 99% | 100% | 100% |

**Kriteria "pemain baru menyelesaikan latihan tanpa bantuan" dilewati atas keputusan pemilik,** bukan lolos. Yang ada hanya bukti dari skrip.

| Pemeriksaan | Hasil | Batas |
|---|---|---|
| Satu tick, 1.600 unit, native | Rata-rata 0,34 sampai 0,44 ms | 4 ms |
| Satu tick, 1.600 unit, Wasm | Rata-rata 0,48 sampai 1,87 ms, terburuk 13,7 ms | Tidak ada batas untuk laptop |
| Tujuh bot Sangat Sulit | Rata-rata 0,036 ms per tick, terburuk 0,20 ms | 1 ms |
| Wasm klien, worker, dan HUD | 878 KB, 490 KB, dan 137 KB | 1.536, 512, dan 200 KB |
| Aset inti | 1.111 KB | 5 MB |
| `cargo xtask det` | 15 replay emas, native sama dengan Wasm. Yang baru `m5_mixed_levels` dan `m5_combat_lesson` | Harus sama |
| `cargo xtask duel` | Selisih terbesar 10 poin, tidak berubah | 10 poin |
| `cargo xtask tempo` | Selisih terbesar 7,7%, di zaman 5, tidak berubah | 15% |
| `cargo xtask check` | 542 test Rust dan 25 test web | Semua lolos |

**Wasm worker tinggal 22 KB dari targetnya.** M6 menambah kode jaringan, jadi ukurannya perlu diawasi sejak awal.

**Replay yang direkam ulang:** `m3_idn_mng`, `m3_eight_nations`, `m4_ai_age`, dan `m5_mixed_levels`, karena memuat bangsa yang angkanya disetel. Sebelas replay lain tidak berubah sejak M4 atau sejak dibuat di M5.

**Ditambahkan ke `bots.ron` di luar daftar rencana:** `army_limit` (batas pasukan, hanya dipakai Santai) dan `landmark_workers` (pekerja minimal sebelum menabung untuk landmark). Nilai untuk bot Mudah sama dengan perilaku lamanya.

### Tinjauan terpisah

Dua peninjau membaca perubahan M5 tanpa mengikuti pembuatannya, sebelum Santai dan bangsa disetel di tahap 9. Temuan yang terbukti sudah diperbaiki (`f6c20f1`). Yang paling terasa bagi pemain:

| Temuan | Akibat sebelum diperbaiki |
|---|---|
| Kepercayaan publik turun di pelajaran Zaman AI | Proyek terakhir bisa gagal dimulai, dan pelajarannya buntu |
| Pasar dibangun terlalu dekat dengan semua kota | Rute dagang tidak bisa dibuka, tanpa penjelasan |
| Simpanan pelajaran | Menimpa laga yang disimpan pemain |
| Teks 125% sampai 150% | Tombol perintah keluar dari layar |
| Mode membangun di layar sentuh | Tetap menyala saat pindah halaman, jadi ketukan berikutnya mendirikan bangunan |
| Gaya bangsa di bot Sulit | Mendirikan menara dan kandang terlalu dini |

Tiga dugaan peninjau tidak terbukti saat diuji, jadi kodenya tidak diubah: pondasi di pulau terpisah, kehilangan semua pekerja, dan bot Sulit yang menunggu tanpa akhir.

### Yang belum diuji di M5

- Orang sungguhan: apakah pelajarannya jelas, dan apakah tiap tingkat terasa pas.
- Ponsel, Safari, Firefox, dan Edge.

### Titik awal tangga, tahap 2

Semua tingkat bermain dengan otak yang sama. Bedanya hanya jatah perintah, jeda reaksi, dan pemasukan. 60 laga tiap pasangan.

| Pasangan | Menang tingkat atas |
|---|---|
| Mudah lawan Santai | 98,3% |
| Sedang lawan Mudah | 35,0% |
| Sulit lawan Sedang | 45,0% |
| Sangat Sulit lawan Sulit | 93,3%, hampir seluruhnya dari pemasukan +15% |

**Bot yang lebih cepat tidak lebih kuat.** Bot Mudah hanya memakai separuh jatah perintahnya. Yang menahannya adalah jumlah pekerja yang dituju dan pasukan yang habis menyerbu kota yang dijaga.

### Yang membuat tiap tingkat lebih kuat, tahap 3 sampai 5

Tiap perubahan diadu 60 laga atau lebih melawan tingkat di bawahnya, di Benua, Kepulauan, dan Stepa.

| Perubahan | Hasil | Dipakai |
|---|---|---|
| Lebih banyak pekerja | 83% lawan Mudah | Sedang ke atas |
| Bangunan militer ditunda, tanpa menara, benteng, dan rumah sakit | 75% lawan Sedang | Sulit ke atas |
| Peta pengaruh ditambah mundur dari pertempuran yang pasti kalah | 60% lawan bot yang sama tanpa itu | Sulit ke atas |
| Armada dua kali lebih besar dan pesawat lebih banyak | 57% menjadi 75% di Kepulauan | Sulit ke atas |
| Peta pengaruh tanpa mundur | 53%, tidak berbeda nyata | Hanya bersama mundur |
| Lebih banyak pekerja di ladang | 42–47%, memperburuk | Tidak |
| Lebih banyak nelayan | 40% di Kepulauan, memperburuk | Tidak |
| Bangunan militer ditunda lebih lama lagi | 0%, kotanya jatuh lebih dulu | Tidak |

**Berbeda dari rencana:** produksi, riset terarah, tembakan terpusat, dan gangguan ke pekerja tidak dibuat. Tangganya sudah melewati 70% tanpa itu.

### Tingkat lawan yang tidak ada di spesifikasi `[awal]`

| Hal | Aturan |
|---|---|
| Pemasukan +15% | Dihitung setelah batas niaga, dan tidak berlaku untuk jarahan, pasar, dan upeti |
| Pilihan awal menu | Santai bagi yang belum pernah bermain, Mudah bagi yang pernah bermain sebelum ada pilihan tingkat |
| Santai | Pasukannya dibatasi tiap zaman (`army_limit` di `bots.ron`), tanpa menara, benteng, dan bunker. Serangan pertamanya paling cepat menit 12 di zaman 3. Ia tidak memakai senjata strategis atau proyek Superinteligensi |
| Senjata strategis | Mudah dan Sedang hanya membalas. Sulit dan Sangat Sulit juga menembak lawan yang sedang menghitung mundur, tetapi tidak pernah kalau itu memenuhi Jam Krisis |

### Santai harus bisa dikalahkan pemula

Skrip yang memainkan satu laga penuh lewat klik **kalah tiga kali** dari Santai yang lama, di menit 24 sampai 25, walaupun punya 44 tentara di menit 15. Memperlambat ekonominya saja membuat pasukannya justru lebih besar dan pemain kalah lebih cepat. Yang menolong adalah membatasi pasukannya dan menghapus menaranya.

| Bukti | Hasil |
|---|---|
| Skrip yang sama lawan Santai yang baru | Menang di menit 17, tanpa galat |
| Mudah lawan Santai yang baru | Menang 60 dari 60 laga |
| Pemula tiruan tanpa layar, 2 prajurit per menit, tidak pernah menyerang | Bertahan sampai menit 45 di 6 dari 6 laga |
| Pemula tiruan, 4 prajurit per menit, menyerang sejak menit 18 | Menang 6 dari 6 laga |
| Pemula tiruan, 3 prajurit per menit, menyerang sejak menit 20 | Menang 2, kalah 3, dan 1 belum selesai dari 6 laga |
| Pemula tiruan, 2 prajurit per menit, menyerang sejak menit 24 | Kalah 5 dan 1 belum selesai dari 6 laga. Menyerang dengan pasukan kecil lalu kehilangan semuanya tetap dihukum |

### Keseimbangan bangsa dengan bot Sulit, tahap 9

Persen menang melawan tujuh bangsa lain di tiga jenis peta, zaman 1 sampai 10, dua pemain. Ukuran akhir memakai sepuluh peta yang tidak pernah dipakai menyetel.

| Bangsa | Sebelum disetel, 168 laga | Ukuran akhir, 420 laga | Benua | Kepulauan | Stepa |
|---|---|---|---|---|---|
| **Mali** | 61% | **57,6%** | 67% | 55% | 51% |
| Indonesia | 65% | 54,5% | 60% | 37% | 66% |
| Mongolia | 45% | 53,8% | 58% | 46% | 57% |
| Meksiko | 44% | 51,9% | 49% | 61% | 46% |
| Italia | 56% | 48,1% | 43% | 53% | 48% |
| Mesir | 44% | 47,4% | 49% | 42% | 52% |
| **Jepang** | 45% | **43,3%** | 41% | 48% | 41% |
| **Amerika Serikat** | 41% | **43,3%** | 34% | 57% | 39% |

Ketelitiannya ±4,8 poin untuk kolom ukuran akhir, dan sekitar ±8 poin untuk angka per jenis peta.

**`UJI-8` belum lolos untuk tiga bangsa,** tetapi ketiganya kurang dari 3 poin di luar batas 45–55%. Penyetelan dihentikan setelah dua putaran, sesuai rencana yang disetujui.

**Penyebab terbesarnya ternyata bot, bukan angka bangsanya.** Bot membeli landmark begitu punya 44 pekerja. Bot Sulit mencapai jumlah itu jauh lebih cepat daripada Mudah, jadi bangsa yang landmark-nya terbuka di zaman 2 sampai 4 tertinggal, dan Amerika Serikat (zaman 7) terlihat terlalu kuat. Sekarang syaratnya ada di data tiap tingkat (`landmark_workers`): 44 untuk Mudah, 60 untuk Sedang, 80 untuk Sulit dan Sangat Sulit. Di laga bangsa yang sama, 60 menang 54% lawan 44, dan 80 menang 56% lawan 60 (144 laga tiap pasangan).

**Angka yang disetel.** `specification.md`, teks dua bahasa, dan data sudah sama.

| Bangsa | Sebelumnya | Sekarang | Yang terlihat saat mengukur |
|---|---|---|---|
| Indonesia | Kapal dagang +20%, batas niaga +5% per pulau berkota | +35% dan +2% | Batas niaga berlaku juga di peta tanpa laut, dan di sanalah Indonesia menang 80%. Kekuatannya digeser ke laut |
| Mali | Universitas −25% biaya | −10% | Turun sekitar 7 poin |
| Amerika Serikat | Pekerja gratis tiap naik zaman | Sejak zaman 4 | Dari awal 60%, sejak zaman 5 41% |
| Mongolia | Kavaleri khas zaman 3 sampai 5 berharga biasa | −15% biaya | Naik sekitar 14 poin. Kota berpindah bukan penyebab lemahnya |
| Mesir | Gaya Bertahan | Gaya Kavaleri, Kereta Perang dan Mamluk −15% biaya, serangan Kereta Perang −5% (tadinya −15%) | Unit khasnya kavaleri, tetapi bot jarang melatihnya. Di saringan menu, Mesir sekarang ada di bawah Kavaleri |
| Jepang | Tiap 3 Tambang +2% serangan infanteri, maksimal 6% | Tiap Tambang +3%, maksimal 9% | Bonusnya tadinya baru terasa setelah 3 sampai 9 Tambang |
| Meksiko | HP infanteri +5% | +10% | |
| Italia | Bangunan pertama −5% biaya, Universitas +5% Pengetahuan | −2% dan +2% | |
| Gaya Dagang dan Ilmu | Kebijakan Ilmu sejak zaman 3, pekerja Pengetahuan +25% | Militer sejak zaman 3, Ilmu sejak zaman 7 untuk gaya Ilmu, pekerja Pengetahuan +5% | Bot Sulit tertinggal pasukannya di zaman 3 |

**Yang dicoba dan tidak berpengaruh:** kecepatan jalan Italia, kekuatan Legiun dan Samurai, bonus ladang tepi sungai Mesir sampai 40%, potongan harga landmark Mesir, Nilometer, Perpustakaan Aleksandria, HP Indonesia di pulau sendiri, dan harga unit Jepang. Bonus panen hampir tidak berarti bagi bot, kemungkinan karena pemasukannya sudah menyentuh batas niaga.

**168 laga terlalu sedikit untuk menyetel.** Angka yang hampir sama memberi Indonesia 57% di satu ukuran dan 67% di ukuran berikutnya. Percobaan sebaiknya memakai minimal 336 laga per bangsa, dan keputusan akhirnya diambil di peta baru.

### Proyek Superinteligensi dengan bot Sulit, tahap 9

Zaman 8 sampai 10, delapan bangsa, di tiga jenis peta.

| Laga | Banyak | Penaklukan | Wilayah | Kejayaan | Proyek | Proyek menang, bot Mudah di M4 |
|---|---|---|---|---|---|---|
| 4 pemain | 60 | 51 | 1 | 0 | 8 (13%) | 73% |
| 8 pemain | 36 | 7 | 0 | 10 | 19 (53%) | 95% |

Dugaan di M4 cocok dengan hasil ini: proyek terlalu sering menang karena bot Mudah tidak sanggup menghentikannya. Bot Sulit menggagalkan 31 dari 60 proyek di laga delapan pemain. Hasilnya di bawah batas 80% yang disepakati, jadi angka `ZAI-8` tidak diubah.

### Latihan, tahap 7 dan 8

Empat pelajaran bisa dibuka dari menu. Lamanya diukur dari murid buatan di `crates/kala_bot/tests/lessons.rs`, yang hanya mengerjakan apa yang ditunjuk, satu tindakan tiap detik.

| Pelajaran | Langkah | Lama |
|---|---|---|
| Ekonomi, zaman 1–2 | 6 | 2 menit 3 detik |
| Wilayah, zaman 3 | 5 | 4 menit 20 detik |
| Tempur, zaman 4 | 4 | 3 menit 4 detik |
| Zaman AI | 5 | 1 menit 19 detik |

**Uji di browser.** Skrip yang hanya menekan yang disorot, lewat klik atau ketukan sungguhan, menyelesaikan 16 percobaan: keempat pelajaran dalam ID dan EN, dengan mouse, layar sentuh, dan layar ukuran ponsel, normal dan `?gl`. Satu di antaranya baru selesai setelah menu jeda di ponsel mendatar diperbaiki, karena tautan Keluar tadinya berada di bawah layar. Semuanya di Chrome di Mac ini, bukan di ponsel sungguhan. Menyimpan lalu melanjutkan di tengah pelajaran juga berjalan.

**Tata letak** diperiksa di 16 kombinasi ukuran jendela dan ukuran teks 80% sampai 150%. Tidak ada tombol yang terpotong atau tertutup.

**Yang ditemukan murid buatan itu dan sudah diperbaiki, berlaku juga di laga biasa:**

- Pekerja pertama di setiap laga tidak bisa dipilih dengan klik, karena nomornya 0 dan peta mengartikannya "tidak ada apa-apa".
- Di layar sentuh, bangunan sendiri tidak bisa dipilih selama ada pekerja yang terpilih. Sekarang ketukannya menyuruh pekerja hanya kalau bangunannya tempat kerja, rusak, atau belum jadi.
- Di layar sentuh, bangunan yang menunggu tempat tidak bisa dibatalkan. Sekarang tombolnya ditekan lagi untuk batal.

Aturan yang tidak ada di spesifikasi `[awal]`:

| Hal | Aturan |
|---|---|
| Kalah | Tidak ada. Kalau Balai Kota jatuh, pelajarannya ditawarkan untuk diulang |
| Stok | Kalau kurang untuk langkah sekarang, stoknya dilengkapi tiap 30 detik supaya tidak macet |
| Proyek Superinteligensi | Pelajarannya selesai begitu proyeknya dimulai, jadi tidak perlu menunggu 6 menit |
| Simpanan | Pelajaran tidak disimpan otomatis. Tombol Simpan memakai tempat sendiri, jadi simpanan laga biasa tidak tertimpa |

**Belum terbukti:** petunjuknya jelas bagi skrip, tetapi belum dicoba oleh orang yang baru pertama kali bermain. Uji itu dilewati atas keputusan pemilik.

## M4 Zaman AI

Dikerjakan di cabang `m4/zaman-ai` sampai selesai, lalu dinilai pemilik.

| Tahap | Isi | Status |
|---|---|---|
| 1 | 17 perbaikan sejarah (`BGS-10` sampai `13`, `BGS-19`) | Selesai |
| 2 | Komputasi, enam program umum, dan delapan program bangsa (`ZAI-1`, `2`, `3`, §13.3) | Selesai |
| 3 | Otonomi, kepercayaan publik, Lembaga Keselamatan, Audit AI, dan tiga Insiden (`ZAI-5`, `6`, `7`) | Selesai |
| 4 | Serangan Siber, Pertahanan Siber, dan Tim Siber (`ZAI-2`, `ZAI-4`) | Selesai |
| 5 | Senjata strategis, Jam Krisis, AI Liar, dan akhir tanpa pemenang (`TMP-8`, `ZAI-9`) | Selesai |
| 6 | Wilayah, Kejayaan, dan Superinteligensi Selaras (`PETA-6`, `7`, `8`, `ZAI-8`) | Selesai |
| 7 | Rupa bangunan digital di gaya umum dan delapan kit, Tim Siber, robot AI Liar, cahaya proyek, dan ledakan (`SENI-3`, `5`, `6`, `9`) | Selesai |
| 8 | Laga ukur, tinjauan terpisah, replay Zaman AI, dan catatan ini (`UJI-2`, `4`, `6`, `8`) | Selesai |

### Aturan Zaman AI yang tidak ada di spesifikasi `[awal]`

| Hal | Aturan |
|---|---|
| Pusat Data zaman 9 | Memberi 10 komputasi tanpa memakai Energi, karena program baru terbuka di zaman 10 |
| Pusat data yang mati | Menyala lagi kalau Energinya cukup untuk 10 detik, supaya tidak berkedip |
| Komputasi kurang | Program yang paling baru mati dulu, lalu kawanan drone paling baru mendarat. Lembaga Keselamatan selalu didahulukan |
| Program yang tidak memakai komputasi | Tidak ikut dimatikan saat komputasi kurang, karena tidak menolong |
| Logistik | Hanya mengatur pekerja yang menganggur. Yang sedang bekerja tidak dipindahkan |
| Program yang mati sendiri | Tidak menyala lagi tanpa ditekan pemain, dan butuh 20 detik lagi |
| Batas kawanan drone | 8, menjadi 12 dengan Komando Kawanan. Kawanan khas bangsa ikut dihitung |
| Pesawat berawak | Jet tetap bisa dilatih setelah lini udara naik ke zaman 10, karena kawanan drone butuh komputasi. Jet yang sudah ada hanya menjadi kawanan kalau komputasinya cukup |
| Pabrik Robot | Melatih semua unit otonom darat dan kawanan drone, dua sekaligus |
| Riset, melatih, dan membangun lebih cepat | Berlaku selagi programnya menyala, bukan saat memesan |
| Modal Ventura | Tidak memakai komputasi sendiri, supaya 20 komputasi sewaannya ada gunanya |
| Jaringan Nusantara | Berlaku selama masih ada satu pusat data, di kota mana pun |
| Bengkel Renaisans | Hadiahnya Tank Otonom |
| Kepercayaan | Mulai dihitung begitu masuk zaman 10, dan tidak pernah lebih dari 100 |
| Lembaga Keselamatan tanpa komputasi | Tidak menambah kepercayaan |
| Batas pusat data | Yang sedang diangkut gerobak Mongolia ikut dihitung |
| Drone lepas kendali | Menjadi milik pihak liar yang memusuhi semua pemain, menyerang kota terdekat bekas pemiliknya, lalu kembali setelah 60 detik. Yang sedang di dalam kapal tidak ikut lepas |
| Peta terbuka bagi lawan | Semua lawan melihat seluruh peta selama 20 detik |
| Unit otonom di otonomi penuh | Mundur ke kota terdekat, atau ke Pangkalan Udara untuk pesawat, kalau HP-nya di bawah 35%. Menyebar kalau ada senjata berledakan di sekitar. Perintah langsung dari pemain tidak dibantah |
| Serangan Siber | Tempatnya harus sedang terlihat dan ada unit otonom lawan yang tampak di sana, jadi klik yang meleset tidak menghabiskan jedanya. Unit yang lumpuh melanjutkan perintahnya setelah pulih. Otonomi memperpanjang lumpuhnya 10% atau 25% |
| Pertahanan siber | Semua tahan siber dijumlahkan, paling banyak 80%. Pusat Siber memberi 20%, dan yang kedua tidak menambah lagi |
| Tim Siber | Menghentikan pembangkit, pabrik, pangkalan udara, pusat antariksa, dan bangunan digital lawan selama 15 detik dari jarak 6 petak, jeda 60 detik. Barak dan rumah tidak bisa diretas |
| Senjata strategis | Diluncurkan dari Pangkalan Udara ke tempat yang pernah dilihat, jeda 3 menit. Sampai 2 petak dari pusatnya unit hancur dan bangunan kehilangan 60% HP, lalu melemah menjadi 30% dan 20% di tepinya. Milik sendiri ikut terkena. Tidak bisa dibidikkan ke dekat bangunan pemain yang sedang berdamai. Situs suci dan Gencatan Senjata kebal |
| Peringatan 15 detik | Lingkaran merah di peta, hitung mundur di atas layar, dan kabar, untuk semua pemain |
| Jam Krisis dimatikan | Senjata strategis ikut mati. Pilihannya di menu, awalnya menyala |
| AI Liar | Mulai angka 6, sekali per 60 detik: 6 robot, bertambah 3 tiap angka berikutnya, paling banyak 40 di peta. Datang dari tepi peta lewat darat, atau sebagai kawanan drone kalau kotanya tidak bisa didatangi lewat darat. Sasarannya pemain zaman 10 yang kepercayaannya paling rendah. Kota yang jatuh hancur |
| Balasan bot | Satu senjata untuk tiap senjata yang jatuh di dekat bangunannya, dan tidak pernah kalau itu akan memenuhi Jam Krisis. Harganya baru ditabung setelah bot punya Pangkalan Udara di zaman 8. Diatur `retaliates` di `bots.ron`. Pasukannya menjauh dari lingkaran merah, pekerjanya tidak |
| Daratan untuk Wilayah | Semua petak yang bisa dipijak, termasuk milik kota netral. Air, gunung, dan deposit tidak dihitung |
| Hitung mundur Wilayah dan Kejayaan | Diumumkan ke semua pemain. Kalau syaratnya hilang, hitungannya mulai lagi dari awal. Ibu kotanya hanya ditunjukkan kepada yang pernah melihatnya |
| Kota netral untuk Kejayaan | Hanya yang bergabung lewat pengaruh, dan hanya selama masih dikuasai pemain itu. Yang direbut paksa tidak dihitung |
| Landmark lawan untuk Kejayaan | Situs suci dihitung bagi pemilik kota tempatnya berdiri |
| Proyek Selaras | Ditempatkan di satu Pusat Data. Tempatnya terlihat oleh semua pemain selama 15 detik, dan hitung mundurnya terus tampil. Pusat data itu hancur atau direbut berarti gagal tanpa Insiden. Kepercayaan di bawah 50 berarti gagal dengan Insiden |
| Komputasi proyek | Didahulukan setelah Lembaga Keselamatan. Program dan kawanan drone yang tidak kebagian mati. Kalau tetap kurang, hitungannya berhenti sementara kepercayaan terus turun |
| Dua pemain menang di detik yang sama | Pemain dengan nomor lebih kecil yang menang |
| Bot dan cara menang | Memulai proyek kalau kepercayaan akhirnya diperkirakan paling sedikit 54. Menambah 4 Pedagang kalau barang langka yang tersisa cukup untuk Kejayaan. Lawan yang menghitung mundur diserang lebih dulu, dengan 60% pasukan biasa dan tanpa menunggu menit serangan pertama |

### Cara menang di laga bot, tahap 8

Bot Mudah, zaman 8 sampai 10, 27 Desember 2026, dengan simulasi akhir M4. Laga dua pemain memakai bangsa umum, laga empat dan delapan pemain memakai bangsa acak.

| Laga | Banyak | Penaklukan | Wilayah | Kejayaan | Proyek | Skor | Lama tengah |
|---|---|---|---|---|---|---|---|
| Benua, 2 pemain | 40 | 40 | 0 | 0 | 0 | 0 | 23 menit |
| Kepulauan, 2 pemain | 80 | 60 | 6 | 0 | 14 | 0 | 28–29 menit |
| Stepa, 2 pemain | 40 | 40 | 0 | 0 | 0 | 0 | 22 menit |
| Benua, 4 pemain | 80 | 27 | 0 | 2 | 51 | 0 | 31–33 menit |
| Kepulauan, 4 pemain | 120 | 7 | 0 | 0 | 111 | 2 | 32 menit |
| Stepa, 4 pemain | 120 | 45 | 0 | 2 | 73 | 0 | 31–34 menit |
| Benua, 8 pemain | 20 | 0 | 0 | 0 | 20 | 0 | 35–37 menit |
| Kepulauan, 8 pemain | 20 | 0 | 0 | 0 | 20 | 0 | 31 menit |
| Stepa, 8 pemain | 20 | 0 | 0 | 3 | 17 | 0 | 33–36 menit |
| **Jumlah** | **540** | **219** | **6** | **7** | **306** | **2** | |

**Kriteria §16 lolos:** kelima cara menang pernah terjadi. Akhir tanpa pemenang karena Jam Krisis tidak pernah terjadi di laga bot, karena bot Mudah hanya membalas. Itu dibuktikan lewat test dan di browser.

- **Skor sangat jarang.** Di 300 laga pertama tidak ada. Dua laga Kepulauan di 240 laga tambahan habis di menit 75.
- **Proyek terlalu sering menang di laga ramai:** 235 dari 320 laga empat pemain dan 57 dari 60 laga delapan pemain. Dari 667 proyek yang dimulai, 191 gagal (29%). Dugaannya, pasukan bot Mudah terlalu kecil untuk menembus kota pemilik proyek dalam 6 menit. Ini belum dibuktikan.
- **Angkanya belum diubah.** Harga, 60 komputasi, dan 6 menitnya tertulis di `ZAI-8`, bukan `[awal]`. Dua pilihan dibawa ke pemilik: menunggu bot yang lebih pandai di M5, atau memperlama proyeknya sekarang.
- **Wilayah dan Kejayaan** dihitung mundur 57 dan 46 kali, tetapi berhasil 6 dan 7 kali. Sisanya batal karena syaratnya hilang, atau laganya lebih dulu dimenangkan dengan cara lain.
- **Dari Zaman 1,** diukur setelah tahap 6 dengan simulasi sebelum tinjauan: di 10 laga empat pemain 9 Penaklukan dan 1 proyek, tengah 54 menit. Di 5 laga delapan pemain 4 proyek dan 1 Kejayaan, tengah 65 menit.
- **Tempat awal tidak berat sebelah.** Di 200 laga empat pemain, pemain 4 menang 65 kali, padahal wajarnya 50. Diuji lagi di 120 laga baru, ia menang 29 kali, dan wajarnya 30.

### Hasil ukur setelah tahap 8

Diukur 27 Desember 2026 di MacBook pengembang, dengan simulasi akhir M4.

| Pemeriksaan | Hasil | Batas |
|---|---|---|
| Satu tick, 1.600 unit, native | Rata-rata 0,34 sampai 0,44 ms | 4 ms |
| Satu tick, 1.600 unit, Wasm | Rata-rata 0,48 sampai 1,85 ms, terburuk 13,6 ms | Tidak ada batas untuk laptop |
| Tujuh bot | Rata-rata 0,030 ms per tick | 1 ms |
| Wasm klien, worker, dan HUD | 871 KB, 462 KB, dan 130 KB | 1.536, 512, dan 200 KB |
| Aset inti | 1.111 KB | 5 MB |
| Paket satu bangsa dan kitnya | 378 KB | 1 MB |
| `cargo xtask det` | 13 replay emas, native sama dengan Wasm. `m4_ai_age` memuat Insiden, 5 serangan siber, 4 senjata strategis, 15 kedatangan AI Liar, dan 2 proyek | Harus sama |
| `cargo xtask duel` | Selisih terbesar 10 poin | 10 poin |
| `cargo xtask tempo` | Selisih terbesar 7,7%, di zaman 5 | 15% |
| `cargo xtask check` | 510 test Rust dan 19 test web | Semua lolos |
| Perintah gambar | Paling banyak 57, WebGPU dan WebGL2 | 300 |

**Keseimbangan bangsa (`UJI-8`) belum lolos,** seperti yang sudah diterima pemilik di M3. Diukur lagi dengan bot Mudah, zaman 1 sampai 10, dua pemain, cara yang sama dengan M3. Angkanya persen menang melawan tujuh bangsa lain.

| Bangsa | Akhir M3, 630 laga | Setelah perbaikan sejarah, 336 laga | Akhir M4, 336 laga |
|---|---|---|---|
| **Italia** | 59,7% | 58,0% | **63,4%** |
| Mali | 54,5% | 53,3% | 53,9% |
| Indonesia | 52,1% | 49,5% | 53,3% |
| Mesir | 51,1% | 53,0% | 49,1% |
| Meksiko | 44,8% | 44,0% | 48,5% |
| Amerika Serikat | 47,6% | 46,1% | 46,7% |
| **Mongolia** | 43,8% | 48,8% | **44,3%** |
| **Jepang** | 46,5% | 47,3% | **40,8%** |

Ketelitian dua kolom terakhir sekitar ±5 poin, jadi perubahan kecil bisa saja kebetulan. Italia jelas terlalu kuat di ketiga ukuran. Jepang baru di ukuran ini jauh di bawah batas, jadi ikut diawasi di M5 bersama Italia, Meksiko, dan Mongolia. Tidak ada angka bangsa yang disetel di M4.

### Tinjauan terpisah sebelum selesai

Satu peninjau membaca seluruh perubahan M4 tanpa mengikuti pembuatannya. Dua belas temuannya diberi test yang gagal dulu, lalu diperbaiki (`4d021ba`). Yang paling terasa bagi pemain:

| Temuan | Akibat sebelum diperbaiki |
|---|---|
| Robot AI Liar melewati reruntuhan | Laga berhenti dengan galat |
| Unit yang lumpuh karena siber, atau drone yang mendarat | Membeku setelah pulih, tidak melanjutkan serangannya |
| Program Logistik | Memindahkan pekerja yang sedang bekerja |
| Bot menabung untuk membalas | Menabung terus walaupun tidak punya Pangkalan Udara atau sudah berdamai |
| Hitung mundur lawan | Membocorkan letak ibu kota yang belum pernah dilihat |
| Komputasi kurang | Program yang tidak memakai komputasi ikut dimatikan |
| Klik kanan di peta mini saat membidik | Sekaligus menyuruh pasukan berjalan |

`m2_ten_ages` direkam ulang karena perbaikan Logistik saja. Dengan perbaikan itu dimatikan, hasilnya sama dengan rekaman lama.

### Uji klik di browser, tahap 8

Satu laga Zaman AI dimainkan lewat klik di Chrome, sekali di WebGPU berbahasa Indonesia dan sekali di WebGL2 berbahasa Inggris, tanpa galat: membangun Pusat Data, menyalakan program, mengganti otonomi, melumpuhkan tiga tank lewat Serangan Siber, meluncurkan senjata strategis, memulai proyek, menyimpan, membuka simpanannya, lalu menang lewat Superinteligensi Selaras.

### Yang belum diuji di M4

- Ponsel, Safari, Firefox, dan Edge.
- Rasa bermain manusia: apakah panel AI mudah dipahami, dan apakah Jam Krisis terasa adil.
- Cara baca nama perlu diperiksa penutur asli, dan `BGS-14` menunggu komunitas budaya terkait.

### Rupa Zaman AI di tahap 7

- **Bangunan digital mengikuti gaya bangsa.** Pusat Data, Pusat Siber, Pabrik Robot, dan Lembaga Keselamatan punya pintu masuk atau atap yang dibentuk kit budayanya. Bentuk dasarnya sama di semua bangsa, supaya tetap dikenali sekali lihat.
- **Piringan Pusat Siber** tadinya terlihat seperti bola putih dari kamera biasa. Sekarang cekung, abu-abu, dan bertiang.
- **Anggaran.** Model terberat 898 dari 900 segitiga. Paket kit terbesar 374 KB dan paket bangsa terbesar 165 KB, di bawah batas 1 MB.
- **Yang dilihat di browser,** normal dan `?gl`: keempat bangunan untuk delapan bangsa, rombongan AI Liar, Tim Siber, pusat data yang lumpuh, dan layar akhir tanpa pemenang.
- **Kesalahan yang ditemukan:** simpanan dari laga yang sudah berakhir dibuka tanpa layar hasil. Sekarang layarnya muncul (`TEK-17`, `web/test/match.test.mjs`).

### Perbaikan sejarah di tahap 1

Pemilik menyetujui semua usul periset di bagian M3. Lampiran A dan B di `specification.md` ikut diubah, termasuk sepuluh nama yang sudah lebih dulu berbeda. Semua item tetap `Draft`.

| Bangsa | Perubahan |
|---|---|
| Mali | Sankoré menjadi Perpustakaan Timbuktu di zaman 5, bukan situs suci lagi. Sofa menjadi Prajurit Manden |
| Italia | Julius Caesar menjadi Marcus Agrippa, berjalan kaki. Condottieri menjadi Lance Condotta. Balestrieri menembak 20% lebih cepat setelah diam 2 detik. Arsenale mempercepat kapal sejenis berikutnya 25%, bukan dua kapal sekaligus |
| Jepang | Kekuatan utama riset Militer −20% biaya. Samurai lebih kuat di dekat Ashigaru Teppo. Shinobi membaca isi bangunan, tidak menghentikannya. Dojo hanya di zaman 6 |
| Mesir | Infanteri Nizam hanya di zaman 7. Garis sejarah 6 dan 7 diperbaiki |
| Meksiko | Sor Juana di zaman 6. Ocelotl tahan terhadap RNG, bukan kuat melawan INF |
| Amerika Serikat | Milisi Siaga selesai dilatih dengan satu tingkat veteran. Garis sejarah 5 menyebut Powhatan |
| Niger | Sarraounia menjadi Diplomat. Nama landmark dan objek khasnya diperjelas |

Sumber tambahan yang dibaca 27 Desember 2026: dua biografi Agrippa ([Livius](https://www.livius.org/articles/person/vipsanius-agrippa/vipsanius-agrippa-2), [Imperium Romanum](https://imperiumromanum.pl/en/biographies/marcus-vipsanius-agrippa/)). Keduanya menyebut ia memadamkan pemberontakan Kantabria pada 19 SM tanpa menyebut pembantaian atau perbudakan. Halaman World History Encyclopedia tidak bisa dibuka.

Kemampuan data baru: syarat `Still` (diam sekian detik), `Beside` (dekat unit tertentu), dan `Repeat` (pesanan yang sama berturut-turut, hanya untuk bangunan khas), serta sifat unit `spies` (membaca bangunan) dan `rank` (mulai berpengalaman).

## M3 Sistem bangsa

Dikerjakan di cabang `m3/bangsa`. Bagian A (tahap 1 sampai 6) disetujui pemilik setelah Indonesia lawan Mongolia bisa dimainkan, lalu Bagian B dikerjakan sampai selesai.

| Tahap | Isi | Status |
|---|---|---|
| 1 | Format file bangsa, pemeriksanya, dan laga yang hanya memuat bangsa yang ikut | Selesai |
| 2 | 32 efek, syaratnya, sifat kelas `BGS-6`, dan batas `TMP-1` | Selesai |
| 3 | Landmark, tokoh, objek khas (`BGS-7`, `8`, `9`, `EKO-20`, `TMP-6`) | Selesai |
| 4 | Isi Indonesia dan Mongolia, `MovableCity`, kit `nusantara` dan `steppe`, bendera (`BGS-3`, `16`, `17`, `19`, `SENI-2`, `4`, `5`, `6`) | Selesai. Perbaikan sejarahnya di bawah |
| 5 | Pilih bangsa, Pustaka, nama asli di tooltip, garis sejarah saat naik zaman (`BGS-2`, `18`, `UI-6`, `7`) | Selesai |
| 6 | Bot memakai kekhasan bangsa, lalu diukur (`BOT-4`, `UJI-2`, `UJI-6`) | Selesai. Bagian A disetujui pemilik |
| 7 | Enam perbaikan sejarah yang disetujui (`BGS-11`, `12`, `13`) | Selesai |
| 8 | Jepang, Mesir, Italia, Meksiko, Mali, Amerika Serikat, masing-masing dengan kitnya. `AutoRoads`, `LakeFarm`, rampasan karavan (`BGS-3`, `6`, `17`, `19`, `EKO-10`, `ZAI-4`) | Selesai |
| 9 | Tunisia dan Niger, hanya lewat data, serta rangka gajah dan unta (`BGS-4`, `SENI-4`) | Selesai. Kedua commit-nya tidak memuat satu pun file `.rs` atau `.ts` |
| 10 | Keseimbangan, Kepulauan empat pemain, dan anggaran (`UJI-8`, `BGS-20`) | Diukur dan disetel. Lima dari delapan bangsa ada di 45–55% |

### Hasil ukur setelah tahap 10

Diukur 27 Desember 2026 dengan bot Mudah, zaman 1 sampai 10, dua pemain di peta kecil. Tiap pasangan bangsa bertemu di Benua, Kepulauan, dan Stepa, dan tiap peta dimainkan dua kali dengan tempat awal yang ditukar. Peta untuk mengukur berbeda dari peta yang dipakai menyetel.

| Bangsa | Sebelum disetel, 168 laga | Ukuran akhir, 630 laga | Benua | Kepulauan | Stepa |
|---|---|---|---|---|---|
| Mali | 73% | 54,5% | 44% | 78% | 42% |
| Indonesia | 38% | 52,1% | 52% | 47% | 56% |
| Mesir | 40,5% | 51,1% | 52% | 54% | 47% |
| Amerika Serikat | 72% | 47,6% | 52% | 42% | 50% |
| Jepang | 43% | 46,5% | 41% | 55% | 44% |
| **Italia** | 56,5% | **59,7%** | 59% | 60% | 60% |
| **Meksiko** | 46% | **44,8%** | 48% | 34% | 52% |
| **Mongolia** | 31% | **43,8%** | 52% | 30% | 50% |

Ketelitiannya sekitar ±4 poin, dan ±7 poin untuk angka per jenis peta.

**`UJI-8` belum lolos untuk tiga bangsa.** Lima bangsa ada di 45–55%. Meksiko dan Mongolia sedikit di bawah batas, sedangkan Italia jelas di atasnya. Penyetelan dihentikan setelah dua putaran yang gagal di peta baru dan dua pencarian penyebab:

| Yang dicoba | Hasil |
|---|---|
| Jalan, bangunan pertama, dan Condottieri Italia dilemahkan | 50,9% di 336 laga penyetelan, tetapi 59,7% di 630 laga peta baru. Yang pertama ternyata kebetulan |
| Universitas Italia +3%, Akuaduk 9 petak, ladang danau Meksiko +25%, gaya Kavaleri dengan satu Kandang dan kebijakan Ilmu | 630 laga di peta baru lagi: Italia 62,9%, Meksiko 43,0%, Mongolia 42,9%. Tidak menolong, jadi semuanya dikembalikan |
| Tokoh dilemahkan atau dimahalkan, karena Italia punya Komandan paling awal | Tanpa Caesar pun Italia menang 48% atas kembarannya, 168 laga. Bukan ini penyebabnya |
| Gaya bot diadu pada bangsa tanpa kekuatan apa pun, 336 laga per gaya | Industri 51%, Kavaleri 51%, Bertahan 48%, Bahari 48%, Dagang 45%, Ilmu 58%. Bukan penyebab Italia kuat |

Kekuatan Italia tampaknya jumlah dari banyak kelebihan kecil di awal laga, dan tidak ada satu angka yang terbukti menentukan. Dua pilihan dibawa ke pemilik proyek, dan pemilik memilih yang pertama:

1. **Dibiarkan sampai bot lebih pandai di M5** dan ada penilaian pemain sungguhan. Ini yang disarankan, karena bot jarang memakai kekuatan utama Meksiko (ladang danau) dan Mongolia (kota berpindah, sekitar sekali per laga).
2. **Salah satu kekuatan Italia dibuang,** misalnya bonus universitas atau bangunan pertama. Itu mengubah Lampiran A, jadi perlu persetujuan.

**Ketimpangan menurut peta.** Mali menang 78% di Kepulauan, sedangkan Mongolia 30% dan Meksiko 34%. Sebagian wajar, karena Mongolia bangsa kavaleri dan Mali punya armada sungai dan dagang. Rata-ratanya masuk target, tetapi pemain akan merasakannya kalau memilih peta itu.

**Penyebab ketimpangan yang ditemukan.** Sebagian besar bukan soal angka, melainkan bot:

| Temuan | Akibat | Perbaikan |
|---|---|---|
| Saat keadaan aman, bot mengusir semua isi bangunan, termasuk Cendekia dan pekerja pabrik, lalu memasukkannya lagi | Bot Amerika Serikat menghabiskan sekitar 200 perintah tiap enam menit dan menang 20% saja di Kepulauan | Yang bekerja di dalam dibiarkan |
| Bot tidak pernah membangun Waduk | Subak, Nilometer, dan Akuaduk tidak terpakai | Didirikan kalau menolong paling sedikit tiga ladang |
| Bot tidak pernah mengirim lima pembangun | Gotong royong Indonesia tidak terpakai | Jumlah pembangun mengikuti syarat kekuatan bangsanya |
| Landmark dibeli sejak 24 pekerja | Bangsa yang landmark-nya di Zaman 2 dan 3 tertinggal | Menunggu 44 pekerja |
| Gaya Dagang memakai kebijakan Militer | Lebih lemah daripada kebijakan Ilmu | Kebijakan Ilmu |

**Angka yang berbeda dari spesifikasi.** `BGS-20` mengizinkan penyetelan lewat angka. Pemilik menyetujuinya pada 27 Desember 2026, jadi tabel `BGS-9` dan Lampiran A dan B di `specification.md` sudah disamakan.

| Hal | Sebelumnya | Sekarang | Alasan |
|---|---|---|---|
| Objek khas ekonomi | Kekayaan 2 pekerja sejak awal | 1 pekerja sejak Zaman 5 | Menang 61% sampai 73% atas kembarannya yang tanpa objek itu |
| Objek khas pangan | Pangan 2 pekerja sejak awal | 2 pekerja sejak Zaman 3 | 67% sampai 69% |
| Objek khas ilmu | Pengetahuan 1 pekerja sejak Zaman 3 | sejak Zaman 5 | 56% sampai 69% |
| Objek khas teknologi | Riset 5% lebih cepat | 10% | Yang 5% tidak terasa |
| Italia, jalan | Unit 20% lebih cepat di jalan | 10%, dan jalan dalam kota 4 petak | 71% |
| Italia, bangunan pertama | 10% lebih murah | 5% | 70% |
| Italia, Condottieri | Seharga kelasnya | 240 Kekayaan | Langsung datang tanpa dilatih |
| Amerika Serikat, naik zaman | 3 pekerja gratis | 1 | 88%. Yang 2 masih membuatnya menang 58% sampai 65% |
| Mali, tambang emas | +25% Kekayaan | +10% | 65% |
| Mali, Pasar Djenné | Biaya tukar 10% | 15% | 65% |
| Indonesia, gotong royong | 15% lebih cepat | 25% | Terlalu lemah |
| Indonesia, Subak | +15% pangan | +25% | Terlalu lemah |
| Mongolia, kavaleri | Dilatih 20% lebih cepat | 30% | Terlalu lemah |
| Mesir, Perpustakaan Aleksandria | +20% Pengetahuan | +10% | Sedikit terlalu kuat |

Bonus tempur, misalnya HP atau kecepatan serang infanteri, hampir tidak mengubah kemenangan bot. Yang menentukan adalah ekonomi di lima zaman pertama. Manusia bisa merasakannya lain, jadi angka-angka ini perlu dinilai lagi setelah dimainkan.

**Kepulauan dengan empat pemain.** Kayu dan Mineral ditambah kalau pemainnya empat atau lebih. Di peta sedang, 22 dari 28 laga (79%) masih diputus lewat skor di menit 75, sebelumnya 37 dari 40. Membaik sedikit, belum beres. Benua dengan empat pemain selesai semua sebelum menit 75, nilai tengah 54 menit.

**Ladang danau Meksiko jarang terpakai.** Dari 20 laga, tidak ada satu pun yang punya tempat ladang danau di wilayah awal. Di menit 35 tempatnya 14 sampai 140 petak di Sungai Besar dan 4 sampai 36 di Benua, tetapi hampir tidak ada di Kepulauan.

**Tunisia dan Niger (tingkat C).** Diadu dengan delapan bangsa di atas dan satu sama lain, 408 laga dua kali: Tunisia menang 40,5% dan Niger 27%. Tidak ada kekuatannya yang rusak. Kekuatan Niger baru terasa saat karavannya dirampok atau setelah punya Pembangkit Nuklir, padahal laga ditentukan di lima zaman pertama. **Untuk M7:** bangsa tingkat C yang kekuatannya baru terasa di akhir laga perlu satu kekuatan kecil di awal, atau `UJI-8` tidak akan lolos.

| Bukti lain | Hasil |
|---|---|
| `det` | 12 replay emas, native dan Wasm sama. `m3_idn_mng` direkam ulang karena angka bangsanya disetel. Yang baru `m3_eight_nations`: delapan bangsa sejak zaman 4, 15 menit |
| `duel` dan `tempo` | Selisih terbesar 10 poin dan 7,7%, sama dengan M2, jadi bangsa umum tidak berubah |
| `bench`, tick rata-rata | Paling berat 0,62 ms di native dan 2,8 ms di Wasm, target 4 ms. Tujuh bot 0,04 ms |
| Ukuran setelah Brotli | Klien 859 KB, worker 399 KB, HUD 122 KB, aset inti 1.051 KB, paket satu bangsa dan kitnya paling besar 358 KB |
| Perintah gambar, delapan bangsa sekaligus | Paling banyak 110 di WebGPU dan 113 di WebGL2, batas 300. Diukur di layar paling ramai: 88 bangunan dan 244 unit |

### Hasil ukur setelah tahap 6

Diukur 26 Desember 2026, dua pemain, peta kecil, zaman 1 sampai 10, bot Mudah. Posisi pemain ditukar, dan semua laga punya pemenang.

| Laga | Indonesia | Mongolia | Lama, nilai tengah | Lewat skor |
|---|---|---|---|---|
| Benua, 200 laga | 128 | 72 | 42 menit | 1 |
| Kepulauan, 100 laga | 49 | 51 | 49 menit | 12 |
| Stepa, 100 laga | 65 | 35 | 43 menit | 0 |
| Sungai Besar, 100 laga | 62 | 38 | 48 menit | 2 |
| **Semua, 500 laga** | **61%** | **39%** | | |

**Belum seimbang.** Target `UJI-8` adalah 45–55%. Penyetelannya di tahap 10, bersama enam bangsa lain.

| Bukti lain | Hasil |
|---|---|
| Bot bangsa umum tidak berubah | Lima laga bot direkam ulang dengan kode sebelum dan sesudah tahap ini, semua perintahnya sama |
| `det` | 11 replay emas, native dan Wasm sama. Yang baru `m3_idn_mng`: kota berpindah, tokoh, landmark, dan unit khas |
| `duel` dan `tempo` | Selisih terbesar 10 poin dan 7,7%, sama dengan M2 |
| `bench`, tick rata-rata | Paling berat 0,64 ms di native dan 2,8 ms di Wasm, target 4 ms. Laptop sedang sibuk, beban 10 |
| `bench`, tujuh bot | 0,04 ms per tick |
| Ukuran setelah Brotli | Klien 854 KB, worker 380 KB, HUD 75 KB, aset inti 1.038 KB, paket satu bangsa dan kitnya 328 KB |
| Yang dipakai bot dalam 10 laga Benua | Landmark 10 dari 10 untuk kedua bangsa, sebelumnya 2 dan 1. Keshig, Pemanah Mundur-Serang, Bhayangkara, dan Inong Balee kini dilatih, sebelumnya tidak masuk 40 unit terbanyak |

Diuji lewat klik biasa di Chrome tanpa jendela, WebGPU dan `?gl`, bahasa Indonesia dan Inggris, tanpa galat: memilih bangsa, membuka Pustaka, memanggil tokoh, melatih unit khas, memakai kemampuan tokoh, dan mendirikan landmark. Membongkar dan memasang Kota Ger lewat klik diuji di `?gl`, bahasa Inggris. Stok penuhnya berasal dari simpanan yang dibuat khusus untuk uji.

Belum diuji: ponsel, Safari, Firefox, Edge, dan rasa bermain manusia.

**Gaya bot.** `assets/data/styles.ron` berisi satu rencana untuk tiap gaya di `BGS-2`, diterapkan di atas tingkat bot. Kecepatan berpikir, jumlah pekerja, dan besar pasukan bot Mudah tidak disentuh. Semua angkanya `[awal]`.

| Dicoba | Hasil |
|---|---|
| Kota pertama bangsa dagang langsung menjadi kota dagang | Kemenangan Indonesia turun dari 79% ke 50% karena pangannya kurang. Sekarang kota kedua yang berdagang |
| Dermaga di peta darat untuk bangsa maritim | Dibuang. Tidak ada kapal dagang yang berlayar di empat jenis peta |
| Kota berpindah karena lahannya habis | Jarang terjadi, karena di menit 34 satu kota masih menyimpan 11.000 bahan atau lebih |
| Kota yang terluka dan kalah jumlah 2 banding 1 dibawa pergi | Dipakai. Sekitar satu kali per laga, dan tidak mengubah angka kemenangan |

### Bukti setelah tahap 2

- Kesepuluh replay emas dari M0 sampai M2 menghasilkan hash yang sama di native dan Wasm, jadi laga bangsa umum tidak berubah.
- `duel`: selisih terbesar 10 poin. `tempo`: selisih terbesar 7,7%. Keduanya sama dengan M2.
- Kekuatan 195 bangsa di Lampiran B bisa ditulis dalam format baru, kecuali yang menunggu M4 dan `Storage` Qatar.

### Aturan yang tidak ada di spesifikasi `[awal]`

| Hal | Aturan |
|---|---|
| Pengaruh ke sekitar | Yang sejenis tidak bertumpuk. Tiga Komandan yang berdekatan sama dengan satu |
| Potongan harga | Paling banyak 40% bersama potongan kebijakan. Yang tertulis gratis tetap gratis |
| HP bersyarat, misalnya "+20% di dekat Balai Kota" | Dihitung sebagai kerusakan yang lebih kecil, supaya HP tidak naik turun saat unit berjalan. Panel tetap menampilkannya sebagai HP |
| Unit khas | Hanya dilatih di zamannya, dan langsung versi zaman itu tanpa membeli peningkatan. Setelah zaman terakhirnya, yang masih hidup ikut lini umum begitu pemain membeli peningkatannya |
| Kota sungai | Ada tepi sungai dalam 8 petak |
| Hutan utuh | Paling sedikit 25 petak bersambung di wilayah sendiri yang belum ditebang |
| Istirahat | 10 detik tanpa menyerang atau diserang |
| Kapal hadiah tanpa Dermaga | Pemain mendapat harganya |
| Milisi | 60% HP, tidak memakan populasi, bubar 60 detik setelah pertempuran terakhir |
| Kapal dagang yang mengangkut pasukan | Tidak menghasilkan dagang, kecuali yang memang bisa keduanya |
| Pesawat kecil yang menumpang | Paling banyak dua di satu kendaraan |
| Tokoh | Dipanggil di Balai Kota atau Benteng, seharga empat unit kelasnya di zaman pemain. Yang sedang dipanggil dan yang menunggu kembali ikut dihitung dalam batas dua tokoh |
| Kemampuan yang tidak ada gunanya | Tidak menghabiskan jedanya, misalnya Pencerahan saat tidak ada riset |
| Pencerahan | Memotong riset yang sisanya paling lama, termasuk riset zaman dan peningkatan |
| Cendekia | Satu orang per Universitas. Tombol kemampuannya juga ada di panel Universitas itu |
| Gencatan Senjata | Tidak ada yang bisa menyerang dari dalam atau ke dalam lingkarannya, termasuk bangunan |
| Landmark | Bisa dihancurkan selama dibangun, tidak bisa diserang setelah jadi. Pemain yang landmark-nya direbut tidak bisa mendirikan yang kedua |
| Bangunan dengan beberapa jalur kerja | Antreannya berjalan sebanyak itu kali lebih cepat |
| Kota Ger | Balai Kota dan Peternakan dibongkar 20 detik, berjalan sebagai gerobak, lalu dipasang 20 detik, paling dekat 15 petak dari kota lain. Selama berjalan tidak punya wilayah. Bangunan yang ditinggal tetap bekerja, dan pemainnya kalah kalau gerobak kota terakhirnya hancur |
| Kota berpindah, untuk bot | Dibawa pergi kalau HP-nya 75% ke bawah dan penyerangnya lebih dari dua kali penjaganya, atau kalau hutan dan tambang di sekitarnya hampir habis. Kota terakhir tidak pernah dibongkar bot |
| Rupa bangunan | Mengikuti bangsa yang mendirikannya, walaupun sudah direbut. Warna dan benderanya milik pemilik sekarang |
| Jalan Italia | Muncul sendiri 30 detik setelah kota jadi: 4 petak ke empat arah di dalam kota, dan satu jalan ke kota terdekat |
| Ladang danau | Perairan dangkal yang luasnya paling banyak 4.000 petak dihitung danau. Yang lebih besar dihitung laut |
| Landmark, untuk bot | Ditabung setelah punya 44 pekerja |
| Waduk, untuk bot | Didirikan kalau menolong paling sedikit tiga ladang |
| Bendera negara | Sejak zaman 8, dalam bingkai warna pemain supaya pemiliknya tetap terbaca. Bangsa umum tetap memakai panji pola |

### Rupa bangsa

| Paket | Isi | Ukuran |
|---|---|---|
| Kit `nusantara` dan `steppe` | 83 model bangunan masing-masing, empat gaya mulai zaman 2, 4, 7, dan 9 | 316 dan 320 KB |
| Indonesia | 18 model: unit khas, tokoh, bangunan, objek khas, bendera | 144 KB |
| Mongolia | 20 model | 148 KB |

Paketnya hanya diunduh kalau bangsanya ikut bermain. Test seni memeriksa semua bangsa sekaligus: batas 900 dan 300 segitiga, minimal 15% warna pemain, bagian badan sendiri untuk tiap unit khas (`SENI-5`), panji di setiap kota, dan ukuran paket. Sudah dilihat di WebGPU dan WebGL2 di zaman 2, 5, dan 9; paling banyak 49 perintah gambar.

### Perbaikan sejarah yang disetujui pemilik, 26 Desember 2026

Sumber lengkapnya di `docs/sumber/`. Baris Lampiran A dan B di `specification.md` ikut diubah.

| Item | Masalah | Keputusan |
|---|---|---|
| Borobudur (landmark) | Masih dipakai beribadah (`BGS-13`) | Tetap, tetapi tidak bisa diserang, direbut, atau dihancurkan, juga selama dibangun |
| Mangudai | Nama satuannya tidak terbukti, dan sama dengan unit di game lain (`BGS-12`) | Menjadi "Pemanah Mundur-Serang" |
| Chinggis Khan | Masih dihormati secara keagamaan, dan perangnya menewaskan banyak orang (`BGS-11`) | Tetap, teksnya menyebut korban perangnya |
| Inong Balee dan Malahayati | Namanya hanya dikenal dari tradisi | Tetap, dengan label "menurut tradisi Aceh" |
| Jong Majapahit | Majapahit runtuh sekitar 1527, janggal di zaman 5 | Menjadi "Jong Jawa" |
| Kawanan Garuda | Dekat dengan lambang negara | Menjadi "Kawanan Elang Jawa" |

Aturan situs suci (`BGS-13`) ditulis di data bangsa dengan `sacred: true`. Kalau kotanya jatuh, situsnya tetap milik pendirinya tetapi tidak bekerja sampai kotanya kembali. Kalau pemiliknya kalah, situs yang sudah jadi tetap berdiri di peta.

Merampok karavan (`EKO-10`) memberi perampoknya hasil rute itu selama 60 detik. Karavan Niger dikawal, jadi perampoknya tidak mendapat apa-apa.

### Enam bangsa baru: yang berbeda dari Lampiran

Pemilik menyetujui semuanya pada 27 Desember 2026, dan Lampiran A dan B diubah di M4 tahap 1. Semua item masih `Draft`. Sumber dan alasan lengkapnya ada di bagian "Ringkasan masalah" tiap berkas `docs/sumber/`.

Yang sudah memakai nama lain, karena nama di Lampiran sama persis dengan unit di game lain (`BGS-12`) atau ejaannya keliru:

| Bangsa | Di Lampiran | Yang tampil sekarang | Alasan |
|---|---|---|---|
| Meksiko | Prajurit Jaguar | Ocelotl | Nama, kelas, dan bonusnya sama dengan unit Age of Empires II |
| Meksiko | Prajurit Elang | Quimichin, mata-mata Mexica | Sama dengan unit Age of Empires II, dan prajurit elang bukan pengintai |
| Meksiko | Insurgente | Pengumban Insurgen | Sama dengan unit Age of Empires III. Senapan langka, umban lazim |
| Meksiko | Adelita | Soldadera | Tokoh lagu, bukan sebutan pasukan |
| Meksiko | Lapangan Tlachtli | Lapangan Bola Karet | Sama dengan bangunan Civilization VI, dan tlachtli sudah berarti lapangan bola |
| Meksiko | Garis sejarah 4 | Toltek dan Mixtek | Mexica baru berkuasa di zaman 5 |
| Mali | Mandekalu | Kavaleri Manden | Artinya "orang Manden", dan sama dengan unit Civilization V dan VI |
| Amerika Serikat | Minuteman | Milisi Siaga | Sama dengan unit Age of Empires III |
| Amerika Serikat | Tank Sherman | Tank M4 | Jenderal Sherman pernah menulis soal memusnahkan orang Sioux. Namanya disebut di Pustaka saja |
| Italia | Kolosseum | Koloseum | Ejaan Jerman |

Yang masih mengikuti Lampiran, tetapi periset menyarankan perubahan:

| Bangsa | Item | Usul |
|---|---|---|
| Mali | Sankoré, masjid yang masih dipakai (`BGS-13`) | Ganti dengan Perpustakaan Timbuktu. Untuk sementara `sacred: true` seperti Borobudur, tanpa orang di modelnya |
| Mali | Sofa, nama unit Mali di Age of Empires IV | "Prajurit Manden" |
| Italia | Julius Caesar: perang Galia menewaskan dan memperbudak sangat banyak orang (`BGS-11`) | Ganti dengan Marcus Agrippa, atau tetap dengan teks yang jujur seperti sekarang |
| Italia | Bonus Balestrieri melawan kavaleri, tanpa dasar sejarah dan sama dengan Age of Empires II | Ganti bonusnya |
| Italia | Arsenale membuat dua kapal sekaligus, mirip Civilization VI | Ganti efeknya |
| Italia | Condottieri, nama unit Age of Empires II | "Lance Condotta" |
| Jepang | Bonus Samurai melawan unit khas, dan infanteri menyerang lebih cepat, mirip Age of Empires II | Ganti keduanya |
| Jepang | Shinobi menghentikan bangunan, mirip Age of Empires IV | Jadikan pengumpul kabar |
| Jepang | Dojo sejak zaman 4, padahal arti "ruang bela diri" baru muncul di masa Edo | Zaman 6 saja |
| Jepang | Tokugawa Ieyasu, didewakan sejak 1617 (`BGS-11`) | Tetap, ditampilkan sebagai pemimpin manusia |
| Mesir | Nizami di zaman 6, padahal dibentuk 1822 | Zaman 7 saja, bernama "Infanteri Nizam" |
| Mesir | Garis sejarah 6 dan 7 | "Mesir Utsmaniyah", lalu "Mesir Muhammad Ali dan Khedivat" |
| Meksiko | Sor Juana di zaman 5, padahal hidup sampai 1695 | Zaman 6 |
| Meksiko | Bonus Ocelotl melawan infanteri | Ganti bonusnya |
| Amerika Serikat | Bonus Milisi Siaga dekat Balai Kota, mirip Age of Empires III | Ganti bonusnya |
| Amerika Serikat | Garis sejarah 5 | "Negeri Powhatan dan koloni pesisir timur" |
| Niger | Sarraounia sebagai Komandan, padahal sumber menyebutnya pemimpin agama | Peran Diplomat. Sekarang diberi label tokoh legenda |
| Niger | Kota Tua Agadez, perak Agadez | "Istana Sultan Agadez", "Perhiasan Perak Agadez" |

**Menunggu tinjauan masyarakatnya (`BGS-14`):** dua belas item Meksiko, zaman 1 sampai 4 Amerika Serikat, dan item Tuareg serta Azna di Niger. Untuk Mali, periset juga menyarankan tinjauan warga Sorko, griot, dan pemilik manuskrip. Semua cara baca masih perkiraan dan perlu didengar penutur asli.

## M2 Sepuluh zaman

| Tahap | Status |
|---|---|
| 1. Kota dan wilayah | Selesai: `PETA-9`, `BOT-4`, `EKO-1` (pajak), `EKO-7`, `8`, `16`, `17`, `18`, `TMP-7` |
| 2. Sepuluh zaman di darat | Selesai: `ZMN-1`, `2`, `3`, `5`, `EKO-1`, `6`, `22`, `TMP-1`, `2`, `7`, `SENI-9`, `BOT-2`, `UJI-3`, `UJI-4` |
| 3. Laut | Selesai: `TEK-7`, `TEK-8`, `EKO-1`, `4`, `6`, `9`, `19`, `PETA-2` (Kepulauan, Sungai Besar, Delta), `TMP-2` pantai, `BOT-2` |
| 4. Udara | Selesai: `TMP-3`, `TMP-10`, `EKO-1`, `4`, `18`, `19` untuk pesawat, `BOT-2` |
| 5. Peta lain | Selesai: `PETA-2` (Gurun dan Oasis, Stepa, Pegunungan, Utara Bersalju), `EKO-18` di medan, `BOT-2` |
| 6. Dagang dan diplomasi | Selesai: `EKO-10`, `11`, `12`, `13`, `15`, `21`, `22` (Roda, Perisai Drone), `EKO-6` (isi deposit), `TEK-17`, `BOT-2` |
| 7. Penyetelan akhir | Selesai: `BOT-2`, `EKO-5`, `13`, `16`, `22`, `UI-1`, `DATA-3`, `UJI-2`, `UJI-6`. Yang belum beres dicatat di bawah |

### Hasil ukur setelah tahap 7

Diukur 26 Desember 2026, dari zaman 1 sampai 10. Semua laga punya pemenang.

| Laga | Lama, nilai tengah | Lewat skor | Menang per posisi |
|---|---|---|---|
| Benua, 2 pemain, 100 laga | 43,2 menit (30–67) | 0 | 48 dan 52 |
| Kepulauan, 2 pemain, 60 laga | 46,5 menit (29–75) | 7 | 30 dan 30 |
| Sungai Besar, 30 laga | 46,4 menit | 0 | 16 dan 14 |
| Delta dan Bakau, 30 laga | 44,5 menit | 0 | 10 dan 20 |
| Gurun dan Oasis, 30 laga | 42,4 menit | 0 | 17 dan 13 |
| Stepa, 30 laga | 44,3 menit | 0 | 10 dan 20 |
| Pegunungan, 30 laga | 45,1 menit | 0 | 18 dan 12 |
| Utara Bersalju, 30 laga | 44,6 menit | 0 | 15 dan 15 |

| Empat pemain, 24 laga | Lewat skor, sebelum | Sesudah |
|---|---|---|
| Benua | 8 | 0 |
| Stepa | 7 | 0 |
| Utara Bersalju | 8 | 2 |
| Gurun | | 1 |
| Kepulauan | 23 | 20 |

| Mulai dari zaman akhir, 30 laga | Lama, nilai tengah |
|---|---|
| Zaman 6 sampai 10 | 24,8 menit |
| Zaman 8 sampai 10 | 23,5 menit |
| Zaman 10 saja | 23,3 menit |

`UJI-4` 20 seed: selisih terbesar 7,7% di zaman 3. `UJI-3`: pemenang sama di semua zaman, selisih terbesar 10 poin.
`UJI-2`: replay emas `m2_ten_ages` memainkan satu laga penuh sampai zaman 10, hash native dan Wasm sama.

Anggaran §14.1 (`UJI-6`): tick 1.600 unit 0,41 ms di native dan 1,82 ms di Wasm, campuran darat, laut, dan udara 0,33
dan 0,47 ms, tujuh bot 0,02 ms, Wasm klien 805 KB, worker 285 KB, HUD 54 KB, aset inti 1.018 KB.

Dicoba di Chrome tanpa jendela:

| Hal | Cara | Hasil |
|---|---|---|
| Menang di zaman 10, dimulai dari zaman 1 | Bot memegang pihak pemain, `/?watch&seed=7007&kind=1` | Menang di menit 56:32, sama dengan laga native |
| Kalah lewat penaklukan | Klik dan papan ketik saja | Layar akhir benar, dalam ID, EN, dan `?gl` |
| Kalah lewat skor | `/?watch&seed=3001&kind=1&size=1&players=4` | Layar akhir menyebut skor, menit 75:00 |
| Laga zaman 8 sampai 10 dari menu, spesialisasi kota, kebijakan | Klik | Jalan |
| Kapal Induk menerima dan melepas pesawat | Klik | Jalan |
| Empat gaya bangunan, normal dan `?gl` | Tangkapan layar | Kedua jalur sama |

### Aturan baru di tahap 7 `[awal]`

| Hal | Aturan |
|---|---|
| Damai dengan bot | Berakhir setelah 8 menit. Bot tidak menawarkan damai lagi setelah zaman 5, tetapi masih menerima tawaran pemain |
| Kamp Kayu pertama (`EKO-5`) | Dibayar dengan Pangan kalau Kayu pemain kurang dan ia belum punya satu pun. Tanpa ini laganya buntu. Kalau dibatalkan saat Kayunya masih kurang, biayanya tidak kembali |
| Menu bangunan | Pasar dan Universitas ada di halaman pertama. Embung, Kebun, dan Balai Budaya di halaman kedua |
| Bangunan yang ditolak (`EKO-16`) | Pemain diberi tahu sebabnya: terisi, di luar wilayah, belum dijelajahi, dan seterusnya |

### Yang belum beres di tahap 7

- **Belum ada yang menang lawan bot Mudah lewat klik.** Skrip yang bermain dengan mouse, sekitar 230 klik per menit,
  sudah mencoba tiga cara: membangun dulu lalu bertahan, laga zaman 9 sampai 10 dengan 100 pasukan, dan serbuan awal
  dengan 16 prajurit. Semuanya kalah, di menit 15 sampai 33. Skripnya bermain kaku, jadi ini belum bukti bahwa Mudah
  terlalu sulit bagi manusia, tetapi cukup untuk dicurigai. Pilihannya: tingkat Santai (§9) ditarik maju dari M5, atau
  angka bot Mudah di `bots.ron` dilunakkan. Diputuskan setelah pemilik proyek bermain.
- **Kepulauan dengan empat pemain.** 20 dari 24 laga diputus lewat skor di menit 75. Tiga cara sudah dicoba: kapal
  angkut diperbanyak, bot mengejar lawan terlemah, dan damai dimatikan. Para bot saling merebut kota bergiliran
  sampai Kayu dan Mineral di pulau habis. Pilihannya: deposit dan jarak pulau disetel khusus untuk empat pemain,
  atau batas waktu skornya dipercepat di peta ini. Pilihan pertama dikerjakan di M3 tahap 10, hasilnya di sana.
- **Zaman 10 jarang tercapai** kalau dua bot bertarung dari zaman 1 di Benua (3 dari 80 pemain). Di Kepulauan
  tercapai di sebagian besar laga (29 dari 80 pemain).
- Bot belum memakai Rel, Parit, Insinyur, mobil suplai, Jembatan, Anjungan Lepas Pantai, pasukan payung, Kapal Induk,
  dan Pusat Antariksa. Pemain bisa memakainya.

### Hasil ukur setelah tahap 6

Diukur 26 Desember 2026, dari zaman 1 sampai 10, setelah isi deposit dinaikkan (`EKO-6`). Semua laga punya pemenang.

| Laga | Lama, nilai tengah | Lewat skor |
|---|---|---|
| Benua, 2 pemain, 60 laga | 42,6 menit (30–57) | 0 |
| Kepulauan, 2 pemain, 150 laga | 49,7 menit | 24 |
| Benua, 4 pemain, 12 laga | | 2 |
| Kepulauan, 4 pemain, 12 laga | | 10 |

Pemain 0 dan 1 sekarang seimbang: 28 lawan 32 di Benua, 75 lawan 75 di Kepulauan. `UJI-4` 20 seed: selisih
terbesar 7,7% di zaman 3.

Simpanan `TEK-17`: 383 KB untuk dua pemain dan 1,9 MB untuk delapan, ditulis dalam 0,8 dan 4 ms. Laga yang dimuat
berlanjut dengan hash dan keputusan bot yang sama. `cargo xtask det` di Wasm sekarang menyimpan dan memuat
setiap replay emas di tengah jalan.

Anggaran §14.1: tick 1.600 unit 0,6 ms di native dan 2,6 ms di Wasm, tujuh bot 0,04 ms, Wasm klien 805 KB, worker
284 KB, HUD 54 KB, aset inti 1.018 KB.

Dilihat di Chrome, WebGPU dan `?gl`, Indonesia dan Inggris, juga di layar 844×390: karavan, kapal dagang,
pedagang di barang langka, panel diplomasi, tawaran damai yang ditolak bot, menu jeda, menyimpan, melanjutkan,
membuka file simpanan, dan penolakan file asing atau rusak. Tombol unduh di jendela browser biasa belum dicoba,
begitu juga simpanan di Safari dan Firefox.

### Aturan dagang dan diplomasi yang tidak ada di spesifikasi `[awal]`

| Hal | Aturan |
|---|---|
| Rute dagang | Jarak 14 sampai 80 petak. Rute sejauh 40 petak setara satu pekerja |
| Barang langka | Satu pedagang duduk di sana dan mengirim bonusnya. Diserang berarti bonusnya hilang |
| Kota netral | Pengaruh datang dari setiap Balai Budaya dan dari rute dagang ke sana. Kota yang diserang marah selama 60 detik |
| Perjanjian | Damai dan dagang mulai zaman 3, aliansi mulai zaman 6. Tawaran berlaku 60 detik, dan berakhir 20 detik setelah dibatalkan. Sekutu menang bersama |
| Reruntuhan | Sumber daya dikali zaman penemunya, atau peta di sekitarnya terbuka |
| Tentara bayaran | Tiap kubu menyimpan enam prajurit dan mengisi satu tiap 20 detik |
| Perisai Drone | Benteng, yang tidak menembak ke udara, jadi bisa menembak drone |
| Simpan otomatis | Tiap 2 menit permainan, saat tab disembunyikan, dan saat keluar. Terhapus kalau laganya selesai |
| Simpanan versi lama | Ditolak kalau data permainannya sudah berubah, karena hasilnya tidak akan sama |

### Hasil ukur setelah tahap 5

Diukur 26 Desember 2026, dari zaman 1 sampai 10. Semua laga punya pemenang.

| Jenis peta | 2 pemain, 50 laga | Lewat skor | 4 pemain, 6 laga | Lewat skor |
|---|---|---|---|---|
| Gurun dan Oasis | 46,6 menit | 3 | 62,3 menit | 1 |
| Stepa | 45,8 menit | 3 | 66,7 menit | 1 |
| Pegunungan | 46,6 menit | 0 | 53,3 menit | 0 |
| Utara Bersalju | 46,7 menit | 3 | 55,8 menit | 0 |

Benua diukur ulang karena bot sekarang menimbang kesuburan tanah: 100 laga, tengah 43,2 menit, 1 lewat skor.
Tiga laga delapan pemain di Pegunungan selesai pada menit 63 sampai 69. `UJI-4` tetap, selisih terbesar 10,5%.

Dilihat di Chrome, WebGPU dan `?gl`: keempat peta, menu di layar 844×390, dan laga gurun yang dimulai dari menu
lewat klik biasa.

### Bentuk peta baru yang tidak ada di spesifikasi `[awal]`

| Peta | Bentuk |
|---|---|
| Gurun dan Oasis | Kota awal di oasis berradius 12 petak. Oasis lain punya kolam. Emas dan minyak lebih banyak, kayu lebih jarang |
| Stepa | Nyaris tanpa rintangan. Hewan buruan banyak, hutan jarang |
| Pegunungan | Dua punggung gunung di antara pemain, masing-masing bercelah dua. Bijih logam dan emas ada di gunung |
| Utara Bersalju | Kota awal di lembah hijau berradius 12 petak. Hutan lebat dan danau berikan |

Unit yang melemah karena jauh dari suplai sekarang diberi keterangan di panel.

### Hasil ukur setelah tahap 4

Diukur 26 Desember 2026, dua pemain, peta kecil.

| Laga | Selesai | Lama, nilai tengah | Lewat skor |
|---|---|---|---|
| Benua, zaman 1–10, 400 laga | semua | 45 menit | 10 |
| Kepulauan, 50 laga | semua | 49,7 menit | 5 |
| Sungai Besar, 50 laga | semua | 48,7 menit | 2 |
| Delta dan Bakau, 50 laga | semua | 45,5 menit | 1 |
| Benua, zaman 8–10, 50 laga | semua | 22,8 menit | 0 |

Pesawat lawan pasukan berbiaya sama di zaman 8, 9, dan 10, sisa pasukan dalam persen:

| Lawan | Hasil | Artinya |
|---|---|---|
| Infanteri, kavaleri, pengepung | 100, 100, 100 | Tidak bisa menembak ke atas |
| Unit jarak jauh | −38, −19, −39 | Pesawat kalah tipis |
| Antikavaleri (zaman 9, 10) | −79, −77 | Pesawat kalah telak |
| Kapal | 20, 23, −12 | Seimbang |

`UJI-3` di darat dan duel pantai tidak berubah. `UJI-4` 20 seed: selisih terbesar 10,5% di zaman 2.

Anggaran §14.1, saat laptop sedang sibuk (beban 30): 1.600 unit campuran darat, laut, dan udara 0,6 ms di native
dan 0,8 ms di Wasm. Skenario bergerak 0,7 dan 3,1 ms, tujuh bot 0,03 ms. Kode sebelum udara diukur bergantian di
beban yang sama dan hasilnya sama. Aset inti 923 KB.

Diuji lewat klik biasa di Chrome, WebGPU dan `?gl`, bahasa Indonesia dan Inggris: membangun Pangkalan Udara dan
Sumur Energi, melatih pesawat tempur dan pembom, mengebom pekerja lawan, menerjunkan tiga prajurit, Pusat
Antariksa sampai satelitnya lewat, dan melatih Kapal Induk. Mendaratkan pesawat di Kapal Induk baru diuji lewat test.

### Aturan udara yang tidak ada di spesifikasi `[awal]`

| Hal | Aturan |
|---|---|
| Bahan bakar | Tidak ada. Pesawat terbang bebas dan yang menunggu berputar di tempat |
| Biaya | Setiap pesawat bersenjata butuh 40 Energi |
| Pangkalan Udara | Memperbaiki pesawat dalam 6 petak dan menampung 10 pasukan payung |
| Pasukan payung | Infanteri 1,5 kali biaya, dilatih di Pangkalan Udara, terjun paling jauh 40 petak |
| Kapal Induk | Menampung empat pesawat dan memperbaikinya |
| Satelit | Tiap 90 detik peta terbuka 10 detik |
| Kota | Pesawat bisa merusak kota, tetapi tidak menahan atau merebutnya |
| Ledakan | Bom, meriam, dan roket. Hanya tampilan |

Bot membuat pesawat, tetapi belum memakai pasukan payung, Kapal Induk, dan Pusat Antariksa.

### Yang belum beres di tahap 4

- **Pemain 1 sedikit diuntungkan.** Ia menang 361 dari 650 laga bot (56%). Setelah tahap 6 dan 7 selisihnya hilang:
  164 lawan 176 dari 340 laga.
- **Bot lambat membuka laga zaman akhir.** Kalau laga dimulai dari zaman 8, sekitar 24 dari 34 pekerjanya masih
  diam sampai menit 2. Beres di tahap 7: rata-rata 0,5 pekerja diam di menit 1.

### Hasil ukur setelah tahap 3

Diukur 25 Desember 2026, dua pemain, peta kecil, dari zaman 1 sampai 10.

| Jenis peta | Selesai | Lama, nilai tengah | Lewat skor |
|---|---|---|---|
| Benua, 50 laga | semua | 47,2 menit | 4 |
| Kepulauan, 100 laga | semua | 52,4 menit | 18 |
| Sungai Besar, 50 laga | semua | 51,6 menit | 3 |
| Delta dan Bakau, 50 laga | semua | 48,3 menit | 2 |

Empat pemain di Kepulauan masih hampir selalu sampai menit 75 (7 dari 8 laga), karena kayu dan mineral habis
sesudah menit 60. Itu urusan dagang (tahap 6) dan isi deposit (tahap 7).

Kapal lawan pasukan pantai berbiaya sama: kapal mengalahkan infanteri, antikavaleri, dan kavaleri, unggul tipis
atas unit jarak jauh, dan kalah dari unit pengepung. Hasilnya sama di zaman 3 sampai 10. `UJI-3` di darat tidak
berubah, selisih terbesar 10 poin.

Anggaran §14.1: tick 1.600 unit 0,4 ms di native dan 0,7–1,9 ms di Wasm, tujuh bot 0,02 ms, aset inti 824 KB.

Diuji lewat klik biasa di Chrome, WebGPU dan `?gl`: membangun dermaga, melatih kapal, nelayan mencari ikan sendiri,
12 pekerja naik kapal dan mendarat di pulau lawan, jembatan, dan anjungan.

### Aturan laut yang tidak ada di spesifikasi `[awal]`

| Hal | Aturan |
|---|---|
| Kapal angkut, nelayan, pengintai | Kapal kecil dengan model yang sama di semua zaman. Kapal angkut memuat 12 |
| Dermaga | Butuh perairan minimal 100 petak. Kapal baru muncul 2 petak dari tepinya, paling jauh 10 |
| Naik dan turun kapal | Dari jarak 3 petak. Kapal yang menganggur menjemput ke pantai yang bisa dicapai |
| Muatan | Ikut tenggelam bersama kapalnya |
| Jembatan dan Anjungan | Dibangun dan dikerjakan pekerja dari pantai, paling jauh 6 petak |
| Ikan | 400 per petak, tumbuh 1 tiap 4 detik. Satu kapal nelayan setara dua pekerja |
| Kapal dan kota | Kapal bisa merusak kota pantai, tetapi tidak menahan atau merebutnya |
| Kapal di wilayah musuh | Tidak terkena atrisi |
| Peningkatan kapal | Kapal kecil baru berubah menjadi kapal besar kalau berada di laut dalam |

Bot belum memakai Jembatan dan Anjungan.

### Hasil ukur setelah tahap 2

Diukur 25 Desember 2026. Laga dari zaman 1 sampai 10 kecuali disebut lain.

| Laga | Selesai | Lama, nilai tengah | Lewat skor |
|---|---|---|---|
| 2 pemain, 60 laga | semua | 42,0 menit (25–62) | 0 |
| 2 pemain, zaman 7–10, 20 laga | semua | 30,5 menit | 0 |

Sebelum perbaikan pangan bot, 300 laga dua pemain juga semuanya selesai: 5 lewat skor, nilai tengah 43 menit,
dan pemain 1 menang 156 kali. Empat pemain (8 laga) nilai tengahnya 59 menit.

`UJI-4`, `cargo xtask tempo`, 20 seed. Batas selisih 15%.

| Zaman | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|
| Target §3.1 (menit) | 3 | 7 | 11 | 16 | 21 | 26 | 31 | 36 | 41 |
| Bot ekonomi | 2,7 | 6,7 | 11,6 | 17,4 | 22,4 | 26,9 | 31,1 | 35,5 | 40,1 |

Bot ekonomi menabung 60, 45, 40, dan 30% di zaman 1 sampai 4, lalu 27% seperti catatan §3.2. Dengan 27% sejak
awal, zaman 2 sampai 4 terlambat 25–40%.

`UJI-3` di zaman 3, 5, 6, 7, 8, dan 10: pemenangnya sama dengan §5.3, selisih terbesar 10 poin.

Anggaran §14.1: tick 1.600 unit 0,5–0,6 ms di native dan 0,9–1,5 ms di Wasm, tujuh bot 0,02 ms, aset inti 678 KB.

### Laga bot setelah tahap 1

Diukur 25 Desember 2026 dengan `cargo xtask match`, masih sampai zaman 3, sebelum pajak kota.

| Laga | Selesai | Lama, nilai tengah | Lewat skor |
|---|---|---|---|
| 2 pemain, 240 laga | semua | 32–33 menit | 0 |
| 4 pemain, 8 laga | semua | 44,2 menit | 0 |
| 8 pemain, 6 laga | semua | 64,8 menit | 1 |

Pemain 1 menang 112 kali dan pemain 2 menang 128 kali dari 240 laga.

### Angka `[awal]` baru di M2

| Aturan | Angka |
|---|---|
| Pajak kota (§4.1) | Kekayaan setara setengah pekerja per kota, sejak zaman 2 |
| Jarak antarkota (`EKO-16`) | Minimal 18 petak |
| Atrisi (`EKO-18`) | Mulai 10 detik setelah masuk wilayah musuh |
| Modal mulai di zaman lanjut (`ZMN-5`) | Per zaman yang dilewati: 250 Pangan, 250 Kayu, 150 Mineral, 100 Kekayaan, 50 Pengetahuan, 4 pekerja |
| Kereta (§4.5) | 8 petak per detik, naik 1 detik |
| Gaya bangunan (`ZMN-3`) | Berubah di zaman 4, 7, dan 9 |
| Isi deposit (`EKO-6`) | Logam 1.000, emas 800, minyak 1.000 per petak |

Aturan yang berubah dari M1: Tabib hanya menyembuhkan orang dan mesin diperbaiki Insinyur, Medis dilatih di Rumah
Sakit, dan Energi bisa ditukar di Pasar sejak zaman 7.

### Yang belum beres di tahap 2

- Laga dua pemain lawan bot mencapai zaman 8 sekitar sepertiga dari semua pemain, dan zaman 10 jarang. Pemain yang
  ingin melihat zaman akhir bisa memulai dari zaman lanjut. Disetel lagi di tahap 7.
- Bot belum memakai Rel, Parit, Insinyur, dan mobil suplai.
- Tampilan laga di ponsel masih sempit. Itu bagian `UI-2` di M8.

## M1 Inti RTS

| Kriteria §16 | Status | Bukti, 25 Desember 2026 |
|---|---|---|
| Pertandingan penuh lawan bot bisa dimenangkan | Lolos | Layar menang di Chrome pada menit 28:04, `/?watch&seed=6` |
| Pertandingan penuh lawan bot bisa kalah | Lolos | Layar kalah di Chrome jalur WebGL2 pada menit 22:37, `/?watch&seed=7&gl` |
| `UJI-3` lolos | Lolos | `cargo xtask duel`, sepuluh duel cocok, selisih terbesar 9 poin |
| Teks ada dalam ID dan EN | Lolos | `cargo xtask data`, dan kedua layar akhir di atas dilihat dalam dua bahasa |

Di kedua laga itu pihak pemain dijalankan bot (`?watch`). Belum ada manusia yang memainkan satu laga penuh, jadi rasa bot Mudah belum dinilai.

### Yang belum beres

**`BOT-4`: gaya bot dari data belum terasa.** `bots.ron` berisi pembagian pasukan, tetapi bot melatih apa yang kebetulan terbeli. Dua bot dengan gaya berbeda menghasilkan jumlah tombak yang sama, 14 lawan 14. Tiga percobaan membuat gayanya terasa, tetapi sebagian laga jadi tidak pernah selesai karena kedua bot kehabisan kayu dan mineral:

| Percobaan | Laga dua pemain yang selesai |
|---|---|
| Menabung untuk kelas yang diminta data, dan tidak menunggu bahan yang sudah habis | 197 dari 200 |
| Ditambah membeli bahan yang habis di Pasar berapa pun harganya | 198 dari 200 |
| Hanya menahan bahan yang sedang kurang, bukan seluruh tabungan | 392 dari 400 |
| Versi di `m1/inti-rts`, gaya belum terasa | 400 dari 400 |

Percobaan terakhir disimpan di cabang lokal `m1/bot-4-gaya-dari-data` lengkap dengan test-nya. Pemilik proyek memilih menundanya: cabang itu digabung di M2 bersama `PETA-9`, yang memutuskan pemenang lewat skor setelah 75 menit. Gaya bangsa baru dibutuhkan di M3.

**Laga ramai kadang tidak selesai.** Setelah 75 menit, 1 dari 12 laga empat pemain dan 2 dari 12 laga delapan pemain belum punya pemenang. `PETA-9` di M2 menutup lubang ini.

**Belum terbukti:**

- M1 belum dibuka di Safari, Firefox, Edge, atau ponsel sungguhan. Sentuhan hanya diuji lewat Chrome dengan layar 390×844 dan 844×390.
- Laju gambar M1 baru diukur di Chrome tanpa jendela.
- Kavaleri menembus kerumunan infanteri saat berjalan bersama, catatan dari M0. Belum dibuktikan hilang.

### Laga bot

`cargo xtask match`, seed 1–200 dan 1000–1199 untuk dua pemain.

| Laga | Selesai | Lama, nilai tengah | Menang per posisi |
|---|---|---|---|
| 2 pemain, peta kecil | 400 dari 400 | 28,4 dan 28,7 menit | 191 dan 209, masih dalam batas kebetulan |
| 4 pemain, peta sedang | 11 dari 12 | 44,4 menit | 3, 3, 4, 1 |
| 8 pemain, peta besar | 10 dari 12 | 53,2 menit | Terlalu sedikit untuk dinilai |

Tempo zaman, hanya dicatat karena `UJI-4` baru menjadi syarat di M2: zaman 2 pada menit 3,6 (§3.1 meminta 3) dan zaman 3 pada menit 8,7 (§3.1 meminta 7). Bot Mudah sedikit terlambat.

### Hasil ukur M1

MacBook Apple M4, `cargo xtask bench`, peta 256×256.

| Ukuran | Hasil | Target §14.1 |
|---|---|---|
| Tick 1.600 unit bergerak, native dan Wasm | rata-rata 0,54 dan 1,27 ms | 4 ms |
| Tick 1.600 unit bertempur, native dan Wasm | rata-rata 0,56 dan 0,80 ms | 4 ms |
| Tick tunggal terburuk, Wasm | 8,75 ms | |
| Tujuh bot, per tick | rata-rata 0,011 ms, terburuk 0,10 ms | 1 ms per bot |
| Wasm klien, worker, dan HUD, Brotli | 778, 143, dan 42 KB | 1.536, 512, dan 200 KB |
| Model dan ikon (`art.bin`) | 4.849 KB mentah, 351 KB setelah gzip | 5 MB untuk aset inti |
| Perintah gambar per frame | 8 | 300 |
| Pertempuran 1.600 unit, Chrome tanpa jendela, 1512×860 kerapatan 2× | 59,5 fps di WebGPU dan WebGL2 | 60 fps |

Server produksi harus mengompres `.bin`. Tanpa itu, unduhan pertama sekitar 4,5 MB lebih besar.

### Kode aturan yang sudah punya test

- `EKO-1` sampai `6`, `9`, `14`, `16`, `19`, `22`; `ZMN-1`, `2`, `4`
- `TMP-1`, `2`, `4`, `5`, `9`; `PETA-1` sampai `5`; `BOT-1` sampai `3`
- `TEK-1` sampai `10`, `14`, `18`; `UI-1`, `3`, `4`, `5`; `SENI-1` sampai `4`, `7`, `8`, `9`
- `DATA-2`, `DATA-3`, `UJI-2`, `UJI-3`, `KEP-4`, `KEP-10`

`SENI-6` dijaga oleh generator seni, tanpa test bernama sendiri. `BOT-4` baru punya test di cabang terpisah.

### Pilihan yang dibuat selama M1

Spesifikasi tidak menjawab hal-hal ini, jadi masih boleh diubah.

- **Data:** ada file tambahan `rules.ron`, dan kolom `gather` serta `army` di `bots.ron`.
- **Belum ditawarkan:** Pendobrak, riset Roda, dan Gerobak Suplai. Pelempar Batu ada di data tetapi praktis tidak terpakai, karena Lapangan Tembak baru terbuka di zaman 2.
- **Riset:** di Balai Kota pada zaman 1–2, di Universitas pada zaman 3.
- **Bangunan:** HP dan serangannya ikut pengganda zaman. Satu antrean per bangunan. Bangunan yang dibatalkan sebelum jadi mengembalikan biaya penuh. Tembok belum punya gerbang.
- **Pasar:** Pengetahuan tidak bisa ditukar.
- **Rebut kota:** kota dengan HP 0 menunggu direbut. Hanya infanteri yang bisa merebut, dan tertahan selama pemilik masih punya unit bersenjata di sekitarnya.
- **Tombol:** kisi perintah memakai Q E R T, F G H J, dan Z X C V, karena WASD menggerakkan kamera. Ctrl atau Alt+1–9 menyimpan grup, P jeda, Esc menu, titik memilih yang menganggur, koma memilih semua tentara, spasi ke kejadian terakhir.
- **Jeda:** perintah yang diberikan saat jeda dijalankan ketika permainan dilanjutkan.
- **Layar kecil:** panduan "Langkah pertama" disembunyikan.

### Angka `[awal]` yang perlu disetel

| File | Isi |
|---|---|
| `buildings.ron` | Ukuran, HP, armor, waktu bangun, jarak pandang, serangan, dan jumlah pekerja selain Ladang, Kamp Kayu, dan Tambang |
| `units.ron` | Jarak pandang dan stat pekerja |
| `matrix.ron` | Pengali terhadap pendukung dan pekerja, serta serangan bangunan |
| `terrain.ron` | Isi deposit, medan yang boleh dibangun, dan medan untuk Perkebunan |
| `rules.ron` | Waktu peningkatan unit, laju pulih dan batas harga pasar, radius dan HP rebut kota, tambahan pekerja saat membangun, laju perbaikan, panjang antrean, radius kumpul, laju tumbuh hutan |
| `techs.ron` | Tempat riset |
| `bots.ron` | Semua selain batas perintah dan jeda reaksi |

### Ditunda dengan sengaja

- **M2:** kota kedua, `EKO-7`, `8`, `10` sampai `13`, `15`, `17`, `18`, `20`, `21`, `TMP-7`, atrisi, laut dan Dermaga, Balai Budaya, Jembatan, tujuh jenis peta lain, `PETA-9`. Usul: simpan permainan (`TEK-17`) juga di sini.
- **M3:** bangsa, unit khas, tokoh, landmark, rangka unta dan gajah.
- **M5, M8, M9:** tingkat bot lain, tata letak ponsel, suara.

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
| CI | Lolos | GitHub Actions, 27 Desember 2026, commit `77fdaa3` |

Diperiksa di browser, belum punya test otomatis: `KEP-6`, `TEK-12`, `TEK-13` (selisih warna WebGPU dan WebGL2 0,00 dari 255 di adegan yang sama), dan `TEK-16` (GPU dimatikan lalu pulih di Chrome, Safari, dan Firefox, kedua jalur).

### Hasil ukur M0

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

Angka Chrome yang rendah kemungkinan besar datang dari luar Kala. Saat baterai 17%, adegan berisi satu unit pun terkunci di 29,8 fps, sedangkan tanpa batas monitor lajunya ratusan fps. Dugaannya Penghemat Energi Chrome, tetapi mematikannya lewat opsi baris perintah tidak menghilangkan batas itu, jadi penyebab pastinya belum terbukti. Ukur ulang saat diisi daya sebelum kriteria ini dinyatakan lolos.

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
| 25 Desember 2026 | M1 dimulai sebelum M0 selesai. Sisa M0 hanya bukti dari perangkat |
| 25 Desember 2026 | Format data, `Command`, `Snapshot`, dan replay baru untuk M1 |
| 25 Desember 2026 | Animasi disimpan per tulang, bukan per titik model seperti di `SENI-7`, supaya aset inti tetap di bawah 5 MB |
| 25 Desember 2026 | Pendobrak dan riset Roda belum ditawarkan. Pengintai dan Tabib dilatih di Balai Kota |
| 25 Desember 2026 | Pekerja adalah unit sungguhan yang berjalan dan bisa diserang |
| 25 Desember 2026 | `BOT-4` digabung di M2 bersama `PETA-9`, bukan di M1 |
| 26 Desember 2026 | M3 dimulai sebelum M0 lengkap dan sebelum M2 dinilai |
| 26 Desember 2026 | Delapan bangsa pertama sesuai Lampiran A. Berhenti untuk dinilai setelah Indonesia dan Mongolia |
| 26 Desember 2026 | Kekuatan bot Mudah dibiarkan dulu |
| 26 Desember 2026 | Format M3: file bangsa, bangsa di pengaturan laga, dan perintah baru. Simpanan dari M2 tidak bisa dibuka lagi |
| 26 Desember 2026 | 32 efek dan syarat baru `BGS-19`, sifat unit baru, serta tiga `RuleId`: `MovableCity`, `AutoRoads`, `LakeFarm` |
| 26 Desember 2026 | Efek komputasi dan kepercayaan, program AI tiap bangsa, dan poin Kejayaan landmark pindah ke M4. Musik kit dan suara pindah ke M9 |
| 26 Desember 2026 | Tunisia dan Niger dipakai membuktikan bahwa bangsa tingkat C cukup berupa data |
| 27 Desember 2026 | M3 diterima dengan catatan. Italia, Meksiko, dan Mongolia diseimbangkan lagi di M5 saat bot lebih pandai |
| 27 Desember 2026 | Empat belas angka hasil penyetelan M3 dimasukkan ke `specification.md` |
| 27 Desember 2026 | M4 dikerjakan terus sampai selesai. Semua usul sejarah M3 diterapkan |
| 27 Desember 2026 | Bot Mudah menembakkan senjata strategis hanya sebagai balasan |
| 27 Desember 2026 | Format M4: `ai.ron`, empat bangunan, Tim Siber, perintah baru, dan pilihan Jam Krisis. Simpanan M3 tidak bisa dibuka lagi |
| 27 Desember 2026 | Angka proyek Superinteligensi Selaras (`ZAI-8`) dibiarkan dulu. Diukur lagi di M5 dengan bot yang lebih pandai |
| 27 Desember 2026 | M4 diterima dengan catatan. M5 dikerjakan terus sampai selesai, dan tingkat tiap lawan boleh berbeda |
| 27 Desember 2026 | Uji latihan oleh pemain baru dilewati atas keputusan pemilik. Latihannya tetap dibuat dan diuji otomatis |
| 27 Desember 2026 | Format M5: tingkat dan kecakapan bot, `lessons.ron`, serta tingkat dan tambahan pemasukan tiap pemain. Simpanan M4 tidak bisa dibuka lagi |
