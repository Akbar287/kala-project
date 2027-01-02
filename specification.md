# Kala: spesifikasi game

RTS di browser. Satu pertandingan berlangsung 45–60 menit, dari Zaman Batu sampai Zaman AI, sebagai salah satu dari 195 bangsa. Setiap bangsa punya unit, tokoh, landmark, dan objek yang tidak dimiliki bangsa lain.

"Kala" berarti waktu atau zaman, dan menjadi nama rilisnya (§18). Dua game di Steam juga memakainya ([Kāla](https://store.steampowered.com/app/2445420/Kala/) dan [KALA](https://store.steampowered.com/app/5046190/KALA/)), jadi mereknya dicek sebelum M9.

Versi dokumen 0.1, 25 Desember 2026.

## 0. Cara memakai dokumen ini

Dokumen ini menjelaskan apa yang dibangun. Cara agen bekerja di repo ada di `AGENTS.md`.

- Aturan penting punya kode, misalnya `EKO-3`. Sebut kodenya di nama test dan pesan commit.
- Angka bertanda **[uji]** sudah melewati simulasi atau pengukuran kecil (§14.3). Angka bertanda **[awal]** adalah titik mulai dan wajib dikalibrasi di milestone yang mengerjakannya.
- Setelah sebuah angka masuk ke `assets/data/`, file data itu yang berlaku. Dokumen ini tetap acuan untuk aturan dan perilaku.

| Kalau mengerjakan | Baca |
|---|---|
| Ekonomi, kota, wilayah | §3, §4 |
| Unit dan pertempuran | §3.3, §5 |
| Zaman AI | §6 |
| Bangsa dan kontennya | §7, §13, Lampiran A dan B |
| Peta, mode, bot | §8, §9 |
| HUD, kontrol, bahasa | §10 |
| Model 3D, animasi, audio | §11 |
| Arsitektur, jaringan, performa | §12, §14, §15 |
| Urutan pengerjaan | §16 |

## 1. Visi

### 1.1 Empat pilar

1. **Sepuluh zaman dalam satu duduk.** Pemain memulai dengan pemburu dan pentungan, lalu mengakhiri permainan dengan pusat data dan kawanan drone.
2. **Bangsa terasa berbeda.** Kekuatan, unit, tokoh, landmark, dan objek khas berasal dari sejarah dan geografi bangsa itu.
3. **Zaman AI mengubah cara main.** Pemain mengelola komputasi, energi, dan kepercayaan publik, bukan sekadar mendapat unit yang lebih kuat.
4. **Buka tautan, langsung main.** Tanpa instalasi, di laptop, tablet, dan ponsel.

### 1.2 Apa yang digabungkan

| Sumber ide | Yang diambil | Yang diubah di Kala |
|---|---|---|
| Age of Empires | Awal dari Zaman Batu, pekerja, unit unik, tokoh | Pekerja tidak perlu bolak-balik mengangkut barang |
| Rise of Nations | [Delapan zaman](https://ron.heavengames.com/gameinfo/ages/) dari Kuno sampai Informasi, kota, batas wilayah, atrisi, batas niaga | Energi menggantikan minyak dan terus dipakai sampai Zaman AI |
| Empire Earth (2001) | Bukti bahwa rentang zaman panjang bisa dimainkan: [14 epos sampai Nano Age](https://strategywiki.org/wiki/Empire_Earth/Epochs) | Sepuluh zaman, supaya tiap zaman punya waktu untuk dinikmati |
| Baru | Mekanik Zaman AI, 195 bangsa, bermain di browser | |

Kala hanya mengambil ide mekanik. Nama, gambar, suara, teks, dan tata letak antarmuka game lain tidak boleh dipakai (`BGS-12`).

### 1.3 Di luar lingkup versi 1.0

- Kampanye bercerita dan mode penaklukan dunia.
- Chat teks bebas dan ruang suara.
- Editor peta dan mod buatan pemain.
- Toko, skin, atau item berbayar.
- Layanan LLM di dalam pertandingan. "AI" di Zaman AI adalah mekanik permainan.
- Aplikasi native. PWA cukup untuk memasang game di layar utama.

## 2. Keputusan yang sudah diambil

| Kode | Keputusan | Alasan |
|---|---|---|
| KEP-1 | Rust untuk simulasi, renderer, bot, dan server; versi browser dikompilasi ke WebAssembly | Di browser, Rust dan C++ sama-sama menjadi Wasm lewat LLVM, jadi kecepatannya setara. Di uji awal, Wasm hanya 2–16% lebih lambat dari native. Rust unggul di keamanan memori dan alat bantu |
| KEP-2 | HUD dan menu memakai TypeScript dan DOM, tanpa logika game | Teks multibahasa, aksesibilitas, dan sentuhan sudah ditangani browser |
| KEP-3 | Renderer sendiri di atas `wgpu`, bukan Bevy | Satu binary bisa memilih WebGPU atau WebGL2 saat berjalan. Di Bevy 0.20, fitur `webgpu` [menggantikan `webgl2`](https://github.com/bevyengine/bevy/tree/v0.20.1/examples#webgl2-and-webgpu), jadi perlu dua build |
| KEP-4 | Simulasi bilangan bulat, deterministik, 10 tick per detik | Syarat untuk lockstep, replay, dan uji otomatis |
| KEP-5 | Multiplayer lockstep lewat server relay | Hanya perintah yang dikirim, jadi jumlah unit tidak membebani jaringan |
| KEP-6 | Simulasi berjalan di satu Web Worker tanpa `SharedArrayBuffer` | Bisa di-host di mana saja tanpa header COOP/COEP. Dari pengukuran, satu thread cukup |
| KEP-7 | 3D low-poly, kamera miring khas RTS, aset prosedural dulu | Satu model dasar bisa dipakai lintas bangsa lewat bagian modular. Sprite 2D akan melipatgandakan jumlah gambar |
| KEP-8 | Semua konten bangsa berupa data, bukan kode | 195 bangsa tidak bisa dirawat lewat percabangan `if` |
| KEP-9 | Pemain tunggal dulu, multiplayer di M6 | Determinisme dijaga sejak M0, jadi jalur multiplayer tetap terbuka |
| KEP-10 | Bahasa Indonesia dan Inggris tersedia sejak M1 | Menambah bahasa belakangan jauh lebih mahal |

## 3. Sepuluh zaman

### 3.1 Daftar zaman

Zaman 1 mewakili awal gaya Age of Empires, zaman 2–9 sejajar dengan delapan zaman Rise of Nations, dan zaman 10 baru.

| No | Zaman | Rentang | Hal baru bagi pemain | Mulai di menit [uji] |
|---|---|---|---|---|
| 1 | Batu | sebelum 3000 SM | Berburu, meramu, satu kota, pengintai | 0 |
| 2 | Perunggu | 3000–800 SM | Kereta kuda, waduk, tembok, pasar; Kekayaan | 3 |
| 3 | Klasik | 800 SM–500 M | Kota kedua, atrisi di wilayah lawan, universitas, tentara bayaran; Pengetahuan | 7 |
| 4 | Pertengahan | 500–1400 | Benteng, ksatria, trebuset, rumah sakit | 11 |
| 5 | Mesiu | 1400–1700 | Senapan, meriam, galiung dan pelayaran samudra | 16 |
| 6 | Pencerahan | 1700–1820 | Infanteri berbaris, kapal garis, aliansi formal | 21 |
| 7 | Industri | 1820–1914 | Pabrik, rel, kapal lapis baja; Energi | 26 |
| 8 | Modern | 1914–1970 | Tank, pesawat, parit, senjata strategis | 31 |
| 9 | Informasi | 1970–2020 | Rudal, satelit, siber, pusat data; Komputasi | 36 |
| 10 | AI | 2020 ke depan | Program AI, kawanan otonom, kepercayaan publik | 41 |

### 3.2 Biaya naik zaman [uji]

| Ke zaman | Pangan | Kayu | Mineral | Kekayaan | Pengetahuan | Energi | Total | Riset (detik) |
|---|---|---|---|---|---|---|---|---|
| 2 | 200 | 100 | | | | | 300 | 30 |
| 3 | 400 | 150 | 150 | | | | 700 | 40 |
| 4 | 600 | | | 300 | 400 | | 1.300 | 45 |
| 5 | 1.000 | | | 800 | 800 | | 2.600 | 50 |
| 6 | 1.000 | | | 1.300 | 1.400 | | 3.700 | 55 |
| 7 | 1.000 | | 1.200 | 1.000 | 1.600 | | 4.800 | 60 |
| 8 | | | 1.500 | 1.300 | 2.000 | 1.200 | 6.000 | 60 |
| 9 | | | 1.500 | 1.800 | 2.400 | 1.500 | 7.200 | 60 |
| 10 | | | 1.500 | 2.100 | 2.800 | 2.000 | 8.400 | 60 |

Biaya ini dicari lewat simulasi ekonomi sederhana tanpa perang. Bot yang menabung 27% pemasukannya masuk Zaman AI di menit 41. Bot yang terus menyerang dan hanya menabung 18% sampai di menit 59. Bot yang ngebut dengan 40% sampai di menit 30, tetapi belanja lainnya tinggal separuh.

- `ZMN-1` Naik zaman diriset di Balai Kota. Hanya satu riset zaman berjalan pada satu waktu.
- `ZMN-2` Unit lama tidak berubah sendiri. Peningkatan dibeli per kelas di bangunannya seharga dua unit kelas itu. Unit yang sudah ada ikut naik dalam 20 detik selama berada di wilayah sendiri.
- `ZMN-3` Tampilan kota berubah bertahap dalam 10 detik setelah naik zaman, tanpa jeda permainan.
- `ZMN-4` Tiap lawan yang sudah berada di zaman lebih tinggi memotong biaya naik zaman 5%, maksimal 15%.
- `ZMN-5` Pemain bisa memilih rentang zaman, misalnya Perunggu sampai Mesiu, untuk pertandingan pendek.

### 3.3 Lini unit umum

Setiap bangsa memakai lini ini. Unit unik (§7) menggantikan atau melengkapi satu kotak.

| Zaman | INF infanteri | ACV anti-kavaleri | RNG jarak jauh | CAV kavaleri dan lapis baja |
|---|---|---|---|---|
| 1 | Pemukul | Penombak Kayu | Pelempar Batu | |
| 2 | Prajurit Kapak | Penombak Perunggu | Pemanah | Kereta Kuda |
| 3 | Infanteri Pedang | Falang | Pemanah Komposit | Kavaleri Ringan |
| 4 | Prajurit Zirah | Penombak Panjang | Pemanah Silang | Ksatria Berkuda |
| 5 | Grenadir | Pikeman | Penembak Arkebus | Reiter |
| 6 | Infanteri Bayonet | Infanteri Formasi Kotak | Penembak Musket | Kirasir |
| 7 | Infanteri Senapan | Regu Gatling | Penembak Jitu | Kavaleri Karabin |
| 8 | Infanteri Serbu | Tim Anti-Tank | Regu Senapan Mesin | Tank |
| 9 | Infanteri Mekanis | Tim Rudal | Penembak Presisi | Tank Tempur Utama |
| 10 | Infanteri Eksoskeleton | Amunisi Jelajah | Operator Drone | Tank Otonom |

| Zaman | SGE artileri | NAV laut | AIR udara | SUP pendukung |
|---|---|---|---|---|
| 1 | | Rakit | | Pengintai |
| 2 | Pendobrak | Perahu Dayung | | Tabib |
| 3 | Balista | Galai | | Gerobak Suplai |
| 4 | Trebuset | Kapal Layar Perang | | Insinyur |
| 5 | Meriam | Galiung | | Utusan |
| 6 | Meriam Lapangan | Kapal Garis | | Medis |
| 7 | Howitzer | Kapal Lapis Baja | Balon Pengintai | Kereta Suplai |
| 8 | Artileri Swagerak | Kapal Perusak, Kapal Induk | Pesawat Tempur, Pembom | Truk Suplai |
| 9 | Peluncur Roket | Kapal Siluman, Kapal Selam | Jet, Helikopter, Drone Intai | Tim Siber |
| 10 | Artileri Berpandu AI | Kapal Nirawak | Kawanan Drone | Robot Medis |

### 3.4 Angka per zaman

| Zaman | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
|---|---|---|---|---|---|---|---|---|---|---|
| Hasil per pekerja per menit [uji] | 30 | 33 | 36 | 40 | 45 | 50 | 56 | 62 | 70 | 80 |
| Jumlah pekerja yang wajar [uji] | 14 | 26 | 40 | 54 | 66 | 76 | 84 | 90 | 90 | 90 |
| Batas niaga per sumber daya per menit [awal] | 180 | 350 | 550 | 800 | 1.050 | 1.350 | 1.650 | 1.950 | 2.250 | 2.600 |
| Batas populasi [awal] | 30 | 50 | 75 | 100 | 120 | 140 | 160 | 180 | 200 | 200 |
| Kota maksimum [uji] | 1 | 1 | 2 | 3 | 3 | 4 | 4 | 5 | 5 | 5 |
| Pengganda HP, serangan, dan armor, per seribu [uji] | 1000 | 1180 | 1392 | 1643 | 1939 | 2288 | 2700 | 3185 | 3759 | 4435 |
| Pengganda biaya unit, per seribu [awal] | 1000 | 1120 | 1254 | 1405 | 1574 | 1762 | 1974 | 2211 | 2476 | 2773 |

## 4. Ekonomi dan wilayah

### 4.1 Sumber daya

| Sumber daya | Sejak zaman | Asal | Dipakai terutama untuk |
|---|---|---|---|
| Pangan | 1 | Berburu, ikan, ladang, ternak | Pekerja, infanteri, naik zaman awal |
| Kayu | 1 | Hutan | Bangunan, kapal, unit jarak jauh |
| Mineral | 1 | Batu dan logam; logam tanah jarang sejak zaman 9 | Pertahanan, kavaleri, artileri, pabrik |
| Kekayaan | 2 | Dagang, perkebunan, deposit emas, pajak kota | Unit elit, riset, pasar |
| Pengetahuan | 3 | Universitas | Riset dan naik zaman |
| Energi | 7 | Sumur, air, angin, panas bumi, nuklir, surya, fusi | Kendaraan, pabrik, pusat data |
| Komputasi | 9 | Pusat data | Kapasitas, bukan stok. Terpakai selama program AI atau kawanan drone aktif |

### 4.2 Aturan ekonomi

- `EKO-1` Pekerja yang ditempatkan di lokasi langsung menghasilkan. Animasi mengangkut barang hanya hiasan. Ini menghemat pencarian jalur dan ramah layar sentuh.
- `EKO-2` Harga pekerja 40 + 2 × jumlah pekerja saat ini, dalam Pangan. Waktu latih 12 detik per kota. [uji]
- `EKO-3` Pemasukan per sumber daya dibatasi batas niaga (§3.4). Kelebihannya hilang, jadi pemain terdorong menyebar ekonomi.
- `EKO-4` Populasi tempur: INF, ACV, RNG, SUP bernilai 1; CAV 2; SGE, NAV, AIR 3. Balai Kota menampung 15 populasi dan Rumah menampung 10, sampai batas zaman (§3.4).
- `EKO-5` Modal awal: 1 Balai Kota, 6 pekerja, 1 pengintai, 300 sumber daya (150 Pangan, 100 Kayu, 50 Mineral). [uji untuk totalnya]
- `EKO-6` Deposit kayu, mineral, emas, dan energi terbatas. Hutan yang tidak habis ditebang tumbuh kembali perlahan. Ikan beregenerasi kalau tidak ditangkap berlebihan.
- `EKO-7` Mulai zaman 3, tiap kota memilih satu spesialisasi yang memberi +15% di wilayah kota itu: Tani (Pangan), Industri (Kayu, Mineral, Energi), Niaga (Kekayaan), Ilmu (Pengetahuan), atau Militer (kecepatan latih). Mengganti spesialisasi butuh 60 detik.
- `EKO-8` Mulai zaman 3, pemain memilih satu kebijakan nasional: Agraria (Pangan +10%), Niaga (batas niaga +10%), Ilmu (biaya riset −10%), Militer (biaya unit −8%), atau sejak zaman 7 Industri (biaya bangunan dan kendaraan −10%). Masa tunggu ganti kebijakan 120 detik.
- `EKO-9` Pasar menukar sumber daya dengan biaya 20%. Harga bergeser 2% per 100 unit yang ditukar dan pulih perlahan.
- `EKO-10` Rute dagang menghasilkan kekayaan sebanding jarak. Rute dengan bangsa lain bernilai 25% lebih banyak.
- `EKO-11` Ada 12 jenis barang langka di peta, misalnya mutiara, garam, sutra, dan uranium. Pedagang mengumpulkannya. Tiap jenis memberi satu bonus kecil dan kekayaan.
- `EKO-12` Peta berisi kota netral. Kota itu bisa direbut, atau bergabung sukarela kalau pengaruh pemain mencapai 100. Pengaruh datang dari Balai Budaya, dagang, dan tokoh diplomat.
- `EKO-13` Perjanjian antarpemain: damai, dagang, aliansi. Upeti sumber daya dikenai potongan 20%.
- `EKO-14` Saat bangunan ekonomi direbut atau hancur, penyerang menjarah 15% nilai stok terkait dari pemiliknya.
- `EKO-15` Reruntuhan di peta memberi hadiah sekali pakai bagi yang pertama menjelajahinya.
- `EKO-21` Mulai zaman 3, kubu netral di peta menyewakan tentara bayaran. Bayarannya Kekayaan senilai 1,5 kali biaya unit biasa, dan pasukannya langsung datang.

### 4.3 Kota, wilayah, dan atrisi

- `EKO-16` Tiap kota memancarkan wilayah dengan radius 14 petak, bertambah 1 per zaman. Bangunan hanya bisa didirikan di wilayah sendiri, kecuali dermaga dan kota baru.
- `EKO-17` Kalau dua wilayah bertemu, petak menjadi milik kota dengan pengaruh lebih besar di petak itu. Seri dimenangkan kota yang lebih tua.
- `EKO-18` Mulai zaman 3, unit musuh di wilayahmu kehilangan 0,5% HP maksimum per detik setelah 10 detik. Unit SUP jenis suplai menghentikannya dalam radius 8 petak. [awal]
- `EKO-19` Kota dengan HP 0 bisa direbut infanteri yang bertahan 15 detik di dalam radiusnya. Kota rebutan bergejolak 90 detik dan berproduksi separuh selama itu.
- `EKO-20` Landmark tidak bisa dihancurkan. Saat kotanya direbut, landmark menjadi nonaktif sampai kota itu kembali ke bangsa pemiliknya.

### 4.4 Medan [awal]

| Medan | Kecepatan unit | Ladang | Catatan |
|---|---|---|---|
| Padang rumput | 100% | 100% | Peternakan +10% |
| Tepi sungai (3 petak) | 100% | +10% | Bisa dipasangi pembangkit air sejak zaman 7 |
| Hutan | 70% | tidak bisa | Unit di dalamnya tersembunyi dari jarak lebih dari 5 petak |
| Rawa dan bakau | 60% | −20% | |
| Gurun | 90% | −40% | Atrisi medan 0,25% per detik di luar wilayah sendiri tanpa suplai |
| Salju | 80% | −50% | Atrisi medan 0,25% per detik di luar wilayah sendiri tanpa suplai |
| Oasis | 100% | 100% | Titik subur di gurun, cukup untuk 4 ladang |
| Pegunungan | 60% | tidak bisa | Kaya mineral |
| Perairan dangkal | hanya kapal kecil | tidak bisa | Ikan, terumbu karang |
| Laut dalam | hanya kapal | tidak bisa | Anjungan energi sejak zaman 8 |

### 4.5 Bangunan umum [awal]

Biaya memakai singkatan P (Pangan), K (Kayu), M (Mineral), $ (Kekayaan).

| Bangunan | Zaman | Biaya | Fungsi |
|---|---|---|---|
| Balai Kota | 1 | 400K 200M | Pusat kota, pekerja, naik zaman. Kota pertama gratis |
| Rumah | 1 | 60K | +10 populasi |
| Ladang | 1 | 50K | 5 pekerja Pangan |
| Pondok Pemburu | 1 | 40K | Pangan dari hewan liar |
| Kamp Kayu | 1 | 50K | 8 pekerja Kayu |
| Tambang | 1 | 60K | 8 pekerja; deposit logam memberi Mineral, deposit emas memberi Kekayaan |
| Barak | 1 | 100K | INF dan ACV |
| Dermaga | 1 | 120K | Kapal perang, nelayan, dagang, pengintai, dan angkut |
| Lapangan Tembak | 2 | 120K 40M | RNG |
| Kandang, menjadi Garasi di zaman 8 | 2 | 120K 60M | CAV |
| Peternakan | 2 | 80K | Pangan |
| Waduk | 2 | 80K 60M | Ladang dalam 6 petak +10% |
| Menara dan Tembok | 2 | 100M; 5M per petak | Pertahanan; antiudara sejak zaman 8 |
| Pasar | 2 | 150K | Tukar sumber daya, karavan, pedagang |
| Perkebunan | 2 | 120K | Kekayaan dari hasil kebun |
| Universitas | 3 | 200K 100$ | Pengetahuan dan riset |
| Balai Budaya | 3 | 150K 100$ | Pengaruh ke kota netral, wilayah +2 petak |
| Jembatan | 3 | 20M per petak | Menyeberangi sungai |
| Bengkel Pengepungan, menjadi Pabrik Artileri di zaman 7 | 3 | 200K 150M | SGE |
| Rumah Sakit | 4 | 150K 100$ | Menyembuhkan, melatih medis |
| Benteng | 4 | 500M | Pertahanan, tempat tokoh, wilayah +3 petak |
| Pabrik | 7 | 400M 300$ | Kayu dan Mineral +20%, kendaraan |
| Stasiun dan Rel | 7 | 150M; 4M per petak | Pindah cepat, sambungan tambang |
| Sumur Energi | 7 | 250M | Energi dari deposit |
| Pembangkit | lihat catatan | 300–800M | Air (7), panas bumi dan nuklir (8), angin dan surya (9), fusi (10) |
| Anjungan Lepas Pantai | 8 | 500M | Energi di laut |
| Pangkalan Udara | 8 | 400M 200$ | AIR dan pasukan payung |
| Parit dan Bunker | 8 | 30M per petak; 200M | Perlindungan infanteri |
| Pusat Antariksa | 9 | 800M 600$ | Satelit: membuka kabut perang berkala |
| Pusat Siber | 9 | 400M 400$ | Tim Siber dan tahan siber |
| Pusat Data | 9 | 500M 500$ | 10 komputasi, 20 di zaman 10. Maksimal satu per kota ditambah satu |
| Pabrik Robot | 10 | 600M 500$ | Unit otonom darat dan kawanan drone |
| Lembaga Keselamatan AI | 10 | 300M 500$ | Kepercayaan publik +2 per menit. Maksimal dua |
| Landmark | Lampiran B | 800$ × pengganda biaya zaman | Satu per bangsa, lihat `BGS-7` |

### 4.6 Riset [awal]

`EKO-22` Setiap zaman menawarkan tiga riset umum, satu per kategori. Biaya tiap riset adalah 20% dari total biaya naik ke zaman berikutnya (zaman 10 memakai angka zaman 9), dibayar separuh Pengetahuan dan separuh Kekayaan. Zaman 1 dan 2 memakai Pangan dan Kayu. Waktunya 30–45 detik.

| Zaman | Ekonomi | Militer | Sipil |
|---|---|---|---|
| 1 | Keranjang Anyam: Pangan +10% | Ujung Batu: INF dan ACV +10% serangan | Api Unggun: pandang bangunan +2 petak |
| 2 | Bajak: Ladang +10% | Tempa Perunggu: INF dan ACV +1 armor | Roda: karavan 10% lebih cepat |
| 3 | Irigasi: Ladang +10% | Busur Lapis: RNG +10% serangan | Hukum Tertulis: riset 10% lebih cepat |
| 4 | Kincir Air: Kayu dan Mineral +10% | Zirah Pelat: INF dan CAV +1 armor | Serikat Dagang: biaya pasar −25% |
| 5 | Navigasi Samudra: dagang laut +15% | Mesiu Butiran: RNG dan SGE +10% serangan | Perbankan: pajak kota +10% |
| 6 | Rotasi Tanam: Ladang +15% | Latihan Barisan: unit dilatih 10% lebih cepat | Metode Ilmiah: Pengetahuan +10% |
| 7 | Suku Cadang Seragam: Pabrik +10% | Laras Berulir: RNG dan SGE +1 petak jangkauan | Telegraf: pandang kota +3 petak |
| 8 | Pupuk Sintetis: Ladang +15% | Radio Lapangan: unit dalam formasi +5% serangan | Listrik Kota: bangunan melatih dan meriset 10% lebih cepat |
| 9 | Peti Kemas: dagang +15% | Kendali Presisi: SGE dan AIR +10% serangan | Jaringan Serat: riset 10% lebih cepat |
| 10 | Gudang Otomatis: semua laju kumpul +8% | Perisai Drone: menara dan benteng +100% serangan ke drone | Audit AI: kepercayaan publik +10, sekali |

## 5. Pertempuran

### 5.1 Rumus

`TMP-1` Semua perhitungan memakai bilangan bulat, pembulatan setengah ke atas:

```text
stat(zaman)  = stat_dasar × pengganda[zaman] / 1000
kerusakan    = max(1, serangan × matriks[penyerang][sasaran] / 100 − armor)
```

Pengganda zaman berlaku untuk HP, serangan, dan armor. Jangkauan, kecepatan, dan jeda serang tidak diskala. Bonus armor datar ditambahkan sebelum pengganda.

Bonus dalam kategori yang sama dijumlahkan, lalu antarkategori dikalikan. Total bonus satu stat (`Stat`) dibatasi +60% dan total potongan biaya (`Cost`) dibatasi −40%. Kompensasi pendapatan bangsa berbatas kota (`SGP`, `SMR`, `VAT`) berada di luar plafon ini.

### 5.2 Stat dasar

Lima kelas darat sudah dikalibrasi. NAV, AIR, dan SUP masih angka awal.

| Kelas | Biaya | HP | Serangan | Jeda (tick) | Jangkauan (petak) | Kecepatan (petak/detik) | Armor | Latih (detik) |
|---|---|---|---|---|---|---|---|---|
| INF [uji] | 60P 20M | 110 | 11 | 10 | 0,5 | 1,05 | 2 | 12 |
| ACV [uji] | 50P 30K | 90 | 10 | 10 | 0,8 | 1,05 | 1 | 12 |
| RNG [uji] | 40P 40K | 60 | 9 | 12 | 6 | 1,10 | 0 | 14 |
| CAV [uji] | 90P 50M | 175 | 16 | 10 | 0,5 | 1,90 | 2 | 20 |
| SGE [uji] | 90K 90M | 85 | 44, percikan 0,9 petak | 50 | 10 | 0,65 | 0 | 30 |
| NAV [awal] | 120K 60M | 260 | 20 | 15 | 7 | 1,60 | 3 | 30 |
| AIR [awal] | 100M 100$ | 120 | 30 | 20 | 4 | 4,00 | 1 | 28 |
| SUP [awal] | 60P 40K | 70 | 0 | | | 1,20 | 0 | 15 |

- Jangkauan INF dan ACV naik menjadi 3 petak dan CAV menjadi 5 petak sejak kelas itu memakai senjata api (zaman 5 untuk INF, 7 untuk ACV, 8 untuk CAV). [awal]
- Mulai zaman 8, biaya kendaraan (CAV dan SGE), NAV, dan AIR ditambah 40 Energi.

### 5.3 Matriks pengganda

Baris menyerang kolom, dalam persen.

| | INF | ACV | RNG | CAV | SGE | Bangunan [awal] |
|---|---|---|---|---|---|---|
| **INF** | 100 | 95 | 110 | 75 | 160 | 60 |
| **ACV** | 90 | 100 | 65 | 155 | 185 | 40 |
| **RNG** | 130 | 80 | 100 | 105 | 65 | 20 |
| **CAV** | 75 | 85 | 125 | 100 | 230 | 40 |
| **SGE** | 95 | 95 | 95 | 55 | 100 | 400 |

`TMP-2` Hasil duel yang harus dipertahankan. Dua pasukan berbiaya sama (3.360), zaman sama, tanpa mikro. Angka adalah sisa kekuatan pemenang, rata-rata dari dua arah. [uji] Kalibrasi ini memakai stat zaman 3. Zaman senjata api dikalibrasi ulang di M2 dengan pemenang yang sama.

| Duel | Pemenang | Sisa |
|---|---|---|
| INF lawan ACV | INF | 44% |
| INF lawan RNG | RNG | 35% |
| INF lawan CAV | CAV | 20% |
| INF lawan SGE | INF | 12% |
| ACV lawan RNG | RNG | 50% |
| ACV lawan CAV | ACV | 51% |
| ACV lawan SGE | seimbang | 1% |
| RNG lawan CAV | CAV | 51% |
| RNG lawan SGE | SGE | 85% |
| CAV lawan SGE | CAV | 61% |

Artileri tanpa pengawal kalah dari infanteri dan kavaleri, tetapi pasukan 60% INF dan 40% SGE mengalahkan INF murni dengan sisa 26%. Pasukan yang tertinggal satu zaman butuh sekitar 130% jumlah lawan untuk seimbang, dan dua zaman butuh sekitar 175%. Jadi tombak tidak akan mengalahkan tank, tetapi tertinggal satu zaman belum berarti kalah.

### 5.4 Aturan tempur

- `TMP-3` Yang bisa menyerang udara: AIR, NAV zaman 8 ke atas, Menara zaman 8 ke atas, RNG zaman 8 ke atas (60%), ACV zaman 9 ke atas (150%). [awal]
- `TMP-4` Sikap unit: agresif, bertahan, tahan tembakan. Formasi: baris, kotak, menyebar. Menyebar mengurangi kerusakan percikan.
- `TMP-5` Veteran punya tiga tingkat, setelah menjatuhkan nilai setara 5, 15, dan 30 unit. Tiap tingkat +5% HP dan serangan.
- `TMP-6` Maksimal dua tokoh aktif per pemain. Tokoh yang gugur muncul kembali di Balai Kota setelah 120 detik.
- `TMP-7` Garnisun: hingga 10 infanteri di kota atau 20 di benteng, menambah serangan bangunan 5% per unit.
- `TMP-8` Senjata strategis tersedia sejak zaman 8 untuk 1.500 Mineral dan 1.500 Energi. Radius 5 petak, peringatan 15 detik ke semua pemain, dan menaikkan Jam Krisis (§6.5).
- `TMP-9` Tampilan perang tanpa darah dan tanpa penderitaan warga sipil. Target usia 13 tahun ke atas.
- `TMP-10` Pasukan payung adalah INF yang diterjunkan dari Pangkalan Udara ke titik mana pun dalam radius 40 petak yang terlihat. Biayanya 1,5 kali INF biasa.
- `TMP-11` Milisi gratis memakai stat INF zaman itu dengan 60% HP, tidak memakan populasi, dan bubar setelah 60 detik tanpa lawan.

## 6. Zaman AI

Zaman AI adalah babak akhir, bukan sekadar tingkat ke-10. Semakin banyak yang diotomatisasi, semakin besar hasilnya dan semakin tipis kepercayaan publik.

### 6.1 Komputasi

`ZAI-1` Pusat Data memberi 20 komputasi di zaman 10 dan memakai 60 Energi per menit. Dengan lima kota, pemain bisa punya enam pusat data atau 120 komputasi. Energi yang kurang langsung mematikan pusat data yang paling baru.

### 6.2 Program AI

`ZAI-2` Maksimal tiga program aktif. Mengaktifkan butuh 20 detik, mematikan seketika. [awal]

| Program | Komputasi | Efek |
|---|---|---|
| Logistik | 20 | Semua laju kumpul +12%, pekerja menganggur dialokasikan otomatis |
| Intelijen Prediktif | 20 | Posisi terakhir musuh tetap terlihat 15 detik, plus perkiraan rutenya |
| Riset Otomatis | 30 | Riset 25% lebih cepat |
| Pertahanan Siber | 15 | Tahan siber +40%, menangkal satu serangan tiap 60 detik |
| Serangan Siber | 25 | Melumpuhkan unit otonom musuh dalam radius 6 petak selama 8 detik, jeda 90 detik |
| Komando Kawanan | 30 | Kawanan drone −20% biaya, batas kawanan +4 |

- `ZAI-3` Tiap kawanan drone memakai 5 komputasi selama aktif.
- `ZAI-4` Unit otonom adalah semua unit zaman 10 kecuali Infanteri Eksoskeleton dan Operator Drone. Hanya unit otonom yang bisa dilumpuhkan serangan siber, jadi pasukan lama tetap berguna sebagai cadangan.

### 6.3 Otonomi dan kepercayaan publik

`ZAI-5` Kepercayaan publik bernilai 0–100, mulai dari 70. Pemain memilih tingkat otonomi: [awal]

| Tingkat | Kepercayaan per menit | Efek |
|---|---|---|
| Manual | +1 | Tidak ada |
| Dibantu | −1 | Produksi +5%, efek program AI +10% |
| Otonom | −4 | Produksi +12%, efek program AI +25%, unit otonom mengatur formasi dan mundur sendiri |

- `ZAI-6` Lembaga Keselamatan AI memakai 15 komputasi dan menambah kepercayaan +2 per menit.
- `ZAI-7` Kepercayaan yang jatuh ke 25 memicu satu Insiden, lalu kembali ke 45. Insiden bergilir dengan urutan tetap, bukan acak: pusat data mati 30 detik, 10% kawanan drone lepas kendali 60 detik, peta terbuka bagi lawan 20 detik. Pemain bisa memperkirakannya, jadi terasa adil.

### 6.4 Kemenangan: Superinteligensi Selaras

`ZAI-8` Proyek ini berharga 4.000 Kekayaan, 3.000 Pengetahuan, dan 2.000 Energi, memakai 60 komputasi, dan berjalan 6 menit. Lokasinya diumumkan ke semua pemain. Syarat mulai: kepercayaan minimal 60. Selama proyek berjalan, kepercayaan berkurang 2 per menit lagi. Kalau jatuh di bawah 50, proyek gagal dan memicu Insiden.

Hasil hitungan mulai dari kepercayaan 70:

| Otonomi | Tanpa lembaga | 1 lembaga | 2 lembaga |
|---|---|---|---|
| Manual | berhasil, akhir 64 | berhasil, akhir 76 | berhasil, akhir 88 |
| Dibantu | berhasil, akhir 52 | berhasil, akhir 64 | berhasil, akhir 76 |
| Otonom | gagal di menit 3,4 | gagal di menit 5 | berhasil, akhir 58 |

Proyek menyita separuh komputasi, jadi pemain yang mengejarnya harus mengurangi drone dan bertahan dengan unit lama. Lawan bisa menyerang pusat data, memutus pembangkit, atau melakukan serangan siber.

### 6.5 Jam Krisis

`ZAI-9` Jam Krisis adalah penghitung bersama 0–10. Setiap Insiden menambah 1 dan setiap senjata strategis menambah 2. Di angka 6 muncul faksi netral AI Liar yang menyerang pemain dengan kepercayaan terendah. Di angka 10 pertandingan berakhir tanpa pemenang. Fitur ini bisa dimatikan di pengaturan pertandingan.

## 7. Sistem bangsa

### 7.1 Daftar bangsa

- `BGS-1` Daftar dasar adalah 193 anggota PBB ditambah dua negara pengamat, Vatikan dan Palestina. Totalnya 195. Kunci tiap bangsa adalah kode ISO 3166-1 alpha-3, misalnya `IDN`. Daftar ini patokan teknis, bukan pernyataan politik. Penambahan di luar daftar diputuskan pemilik proyek (§18).
- `BGS-2` Semua bangsa bisa dipilih di lobi, dengan pencarian nama, saringan wilayah, dan saringan gaya main (maritim, kavaleri, bertahan, dagang, ilmu, industri).

### 7.2 Tingkat kelengkapan

Mengerjakan 195 bangsa sekaligus dengan detail penuh tidak realistis. Setiap bangsa naik tingkat secara bertahap. Versi 1.0 mensyaratkan semua bangsa minimal di tingkat C.

| Isi | C, dasar | B, menengah | A, lengkap |
|---|---|---|---|
| Kekuatan utama | 1 | 1 | 1 |
| Bonus tambahan | tidak ada | 1 | 2 |
| Unit unik | 1 | 3 | 5 atau lebih |
| Tokoh | 1 | 2 | 3 atau lebih |
| Bangunan unik | landmark | landmark + 1 | landmark + 2 |
| Objek khas | 1 | 1 | 2 atau lebih |
| Program AI unik | tidak ada | tidak ada | 1 |
| Garis sejarah 10 zaman | memakai kit budaya | ada | ada |
| Audio | musik kit | + sapaan | + suara unit |

`BGS-3` Tingkat menambah variasi, bukan kekuatan. Kekuatan utama sama di semua tingkat, dan bangsa tingkat A tetap harus lolos uji keseimbangan §7.8.

Lampiran B berisi satu set tingkat C yang lengkap untuk semua 195 bangsa. Lampiran A berisi delapan bangsa acuan di tingkat A.

### 7.3 Keunikan

- `BGS-4` Setiap unit unik, tokoh, landmark, dan objek khas dimiliki tepat satu bangsa. Validator data menolak ID atau nama yang muncul di dua bangsa.
- `BGS-5` Kalau sebuah warisan diklaim beberapa bangsa, pilih item lain yang tidak diperebutkan. Kalau tidak bisa, tetapkan satu pemilik, beri bangsa lain item berbeda, dan catat alasannya di kolom `shared_heritage`.

### 7.4 Templat tingkat C

Dengan templat ini, satu baris di Lampiran B sudah cukup untuk membuat file data bangsa. Angka di bagian ini [awal].

`BGS-6` **Unit unik** memakai stat kelas dasarnya di zaman yang tertulis, dengan +12% HP, +12% serangan, dan +10% biaya, ditambah sifat bawaan kelas:

| Kelas | Sifat bawaan |
|---|---|
| INF | Tangguh: kerusakan diterima −10% kalau ada 5 rekan sekelas dalam 3 petak |
| ACV | Barisan rapat: +15% serangan ke CAV |
| RNG | Bidikan: +1 petak jangkauan |
| CAV | Terjangan: serangan pertama +25% |
| SGE | Penggempur: +20% ke bangunan |
| NAV | Serbaguna: bisa mengangkut 10 unit atau berdagang |
| SUP | Penyemangat: unit dalam 6 petak pulih 0,5% HP per detik di luar pertempuran |

`BGS-7` **Landmark** hanya satu per pemain. Efeknya: wilayah kota +3 petak, 20 poin Kejayaan (§8.3), dan kekuatan utama bangsa 25% lebih besar. Kalau kekuatan utamanya berupa aturan khusus (§7.7), gantinya adalah +5% pendapatan kota tempat landmark berdiri.

`BGS-8` **Tokoh** mengikuti perannya:

| Kode | Peran | Efek pasif | Kemampuan aktif |
|---|---|---|---|
| K | Komandan | Unit dalam 8 petak +10% serangan | Kecepatan unit sekitar +20% selama 10 detik, jeda 90 detik |
| J | Penjelajah | Pandang +50%, kecepatan +20% | Membuka area 12 petak selama 10 detik, jeda 60 detik |
| C | Cendekia | Riset 10% lebih cepat saat berada di Universitas | Memotong 30 detik dari riset berjalan, jeda 180 detik |
| P | Pembangun | Bangunan dalam 8 petak dibangun 25% lebih cepat | Memulihkan 25% HP bangunan dalam 6 petak, jeda 120 detik |
| D | Diplomat | Pengaruh +25%, dagang +10% di kota tempatnya berada | Gencatan senjata lokal 8 petak selama 15 detik, jeda 240 detik |

`BGS-9` **Objek khas** muncul di ibu kota dan mengikuti kategorinya:

| Kode | Kategori | Efek |
|---|---|---|
| E | Ekonomi | Kekayaan setara hasil 1 pekerja, sejak zaman 5 |
| P | Pangan | Pangan setara hasil 2 pekerja, sejak zaman 3 |
| M | Militer | Unit unik −8% biaya dan +5% HP |
| I | Ilmu | Pengetahuan setara hasil 1 pekerja, sejak zaman 5 |
| B | Budaya | Wilayah +1 petak, pengaruh +10% |
| T | Teknologi | Riset 10% lebih cepat, dan Energi +5% sejak zaman 7 |

### 7.5 Aturan budaya, sejarah, dan hukum

- `BGS-10` Kekuatan bangsa berasal dari pencapaian, geografi, teknologi, atau lembaga, bukan sifat ras atau etnis. Tidak ada bangsa dengan sifat negatif. Batas struktural (`SGP`, `SMR`, `VAT`, `CRI`) selalu dibayar dengan kompensasi.
- `BGS-11` Tokoh harus sudah wafat minimal 70 tahun, atau tokoh legenda yang diberi label legenda. Tidak ada nabi, sahabat nabi, dewa, atau sosok suci dari agama yang masih dianut. Tidak ada orang yang terutama dikenal karena perbudakan atau genosida.
- `BGS-12` Nama, gambar, suara, teks, dan antarmuka game lain tidak boleh ditiru. Setiap aset mencatat asal dan lisensinya di `assets/ASSETS.md`. Aset dari generator AI hanya boleh dipakai kalau lisensinya mengizinkan penggunaan komersial. Bagian ini bukan nasihat hukum; konsultasikan sebelum rilis komersial.
- `BGS-13` Situs ibadah utama yang masih aktif tidak dijadikan objek permainan. Pengecualian yang disetujui pemilik: Borobudur, sebagai landmark yang tidak bisa diserang, direbut, atau dihancurkan, juga selama dibangun. Tidak ada lambang rezim ekstrem dan tidak ada skenario dari konflik yang masih berlangsung.
- `BGS-14` Konten masyarakat adat ditinjau perwakilan komunitasnya sebelum berstatus `Final`.
- `BGS-15` Setiap item wajib punya minimal dua sumber di kolom `sources` sebelum status `Final`. Lampiran A dan B disusun dari pengetahuan umum dengan pengecekan sebagian, jadi semua itemnya berstatus `Draft` sampai sumbernya diisi.
- `BGS-16` Bendera resmi dipakai mulai zaman 8. Sebelum itu, panji memakai warna pemain dan motif kit budaya.

### 7.6 Kit budaya dan garis sejarah

- `BGS-17` Ada 23 kit budaya, sesuai judul tabel di Lampiran B. Kit menentukan gaya bangunan zaman 2–6, motif panji, dan tema musik. Mulai zaman 7, bangunan memakai gaya global dengan aksen kit.
- `BGS-18` Bangsa tingkat B dan A punya garis sejarah: satu nama untuk tiap zaman, misalnya Sriwijaya dan Majapahit untuk Indonesia di zaman 4. Nama ini tampil saat naik zaman dan di Pustaka (`UI-7`).

### 7.7 Aturan khusus

`BGS-19` Sebagian besar kekuatan di Lampiran B cukup memakai efek data (§13.3). Tiga puluh aturan berikut butuh kode sendiri. Satu aturan menjadi satu modul dengan test-nya sendiri. Jangan menambah aturan baru tanpa persetujuan pemilik proyek. Angka [awal].

| RuleId | Bangsa | Detail |
|---|---|---|
| `SeaToll` | MYS | Kapal dagang asing di perairannya membayar 10% nilai muatan satu perjalanan, sekali per perjalanan. Sekutu bebas tol, dan yang kekurangan Kekayaan membayar seadanya |
| `BuildOnWater` | BRN | Rumah dan Dermaga di perairan dangkal, maksimal 4 petak dari daratan. Pekerjanya membangun dari pantai |
| `Tunnels` | VNM | Antara Barak, Benteng, dan Bunker; 5 unit per 10 detik; jarak maksimal 40 petak |
| `FreeFirstTech` | CHN | Riset pertama selain naik zaman gratis, waktunya tetap |
| `MovableCity` | MNG | Bongkar 20 detik, pasang 20 detik, minimal 15 petak dari kota lain |
| `AtollCity` | MDV | Balai Kota di air dangkal yang terjangkau dari pantai. Begitu selesai, pulaunya timbul sampai 2 petak di sekelilingnya. Ladang boleh di air dangkal dan menjadi tambak |
| `BaseLease` | DJI | Sekutu boleh menaruh 10 pasukan darat di tiap Dermaganya. Mereka keluar begitu aliansinya berakhir |
| `DoubleGood` | MDG | Berlaku untuk semua objek khas miliknya |
| `SharedGoods` | COM | Efek separuh, maksimal dari dua sekutu, hanya objek khas yang terasa di seluruh negeri |
| `NeutralFlag` | SYC | Kapal dagangnya tidak bisa diserang di luar wilayah musuhnya. Hilang 60 detik kalau kapal perangnya menyerang lebih dulu |
| `DualSpecialization` | MUS | Kedua spesialisasi bernilai penuh |
| `AutoRoads` | ITA | Jalan muncul 30 detik setelah kota berdiri; musuh tidak mendapat bonus |
| `Guardians` | AND | Semua pemasukan Kekayaan pemain yang berperang dengannya −20%, selama perang dan 60 detik sesudahnya |
| `TradePost` | PRT, CAN | Bangunan Pos Dagang di tanah yang belum dimiliki siapa pun, +15 Kekayaan per menit, maksimal 5. Berhenti membayar kalau tanahnya masuk wilayah pemain lain. PRT hanya sampai 3 petak dari air |
| `Polder` | NLD | 30 Mineral per petak dangkal yang menempel daratan atau polder lain, maksimal 60 petak. Petaknya menjadi padang rumput |
| `WarNotice` | CHE | Mulai laga dalam damai dengan semua orang. Perang diumumkan 90 detik sebelumnya, hitung mundurnya terlihat kedua pihak dan berlaku dua arah, juga di laga tim |
| `SafeReturn` | LIE | Regu minimal 8 prajurit yang bertempur di luar wilayahnya lalu pulang tanpa korban membawa 1 infanteri, jeda 80 detik |
| `SovereignFund` | NOR | 10% hasil Energi disimpan; tiap menit memberi Kekayaan 3% dari isinya |
| `WagonFort` | CZE | Formasi dari minimal 6 alat kepung atau kendaraan; infanteri dan pemanah di dalamnya menerima kerusakan −30%; tidak bisa bergerak sampai formasinya diganti |
| `ScorchedEarth` | ROU | Bangunan ekonomi yang dihancurkan musuh melukai pasukan musuh dalam 2 petak, 60 kerusakan × pengganda zaman |
| `MountainLevy` | MNE | Pekerja memakai stat INF selama paling jauh 2 petak dari pegunungan di wilayah sendiri, dan kembali bekerja setelah mengusir penyerang |
| `LakeFarm` | MEX | Ladang di perairan dangkal air tawar |
| `Portage` | NIC | Kapal yang bisa masuk air dangkal diseret melintasi maksimal 8 petak daratan dengan kecepatan 30%. Tidak lewat hutan dan pegunungan |
| `NoStandingArmy` | CRI | Barak terkunci sampai zaman 4; 4 milisi gratis per kota saat diserang, jeda 2 menit |
| `Canal` | PAN | 40 Mineral per petak, maksimal 20 petak, bersambung ke perairan atau ke kanal lain. Semua kapal bisa lewat dan pasukan darat tetap bisa menyeberang. Kanal yang hancur tertimbun lagi. Tol sama dengan `SeaToll`, dalam 2 petak dari kanalnya |
| `BorrowedBuilding` | SUR | Dipilih sekali di ibu kota sejak zaman 4 dari tiga bangunan, bukan landmark. Berlaku untuk yang didirikan sesudahnya |
| `TerraceFarm` | PER | Ladang di pegunungan dengan hasil penuh |
| `RiverChain` | PRY | Benteng paling jauh 3 petak dari air menutup bagian tersempitnya dengan rantai, maksimal 12 petak, sampai bentengnya jatuh. Hanya kapal pemain yang berperang dengannya yang tertahan |
| `LocalBonus` | PNG | Satu dari tiga bonus +5% di wilayah kota itu: Pangan; Kayu, Mineral, dan Energi; atau Kekayaan dan Pengetahuan. Dipilih sekali untuk seterusnya |
| `DigitalNation` | TUV | Pengetahuan dan komputasi kota yang direbut atau hancur tetap masuk 5 menit, seolah tempat kerjanya penuh. Berlaku sekali per kota |

### 7.8 Keseimbangan

- `BGS-20` Tingkat kemenangan tiap bangsa harus 45–55% dalam laga bot melawan campuran bangsa lain di tiga jenis peta. Bangsa di luar rentang itu disetel lewat angka, bukan aturan baru. Diukur 400 laga per bangsa di peta yang tidak dipakai menyetel, dan yang di luar rentang diulang 1.200 laga di peta baru. Seratus laga terlalu sedikit: sekitar 53 dari 195 bangsa yang sebenarnya seimbang akan tampak gagal karena kebetulan.
- `BGS-21` Uji penuh berarti sekitar 39.000 laga, kira-kira 25 jam-CPU di laptop pengembang. Alur `ukur.yml` membaginya ke 19 mesin GitHub. Jalankan penuh sebelum rilis. Di PR biasa, uji hanya bangsa yang berubah.

## 8. Peta, mode, dan kemenangan

### 8.1 Peta

- `PETA-1` Ukuran: kecil 128×128 petak (2 pemain), sedang 192×192 (4), besar 256×256 (8).
- `PETA-2` Jenis untuk 1.0: Kepulauan, Benua, Sungai Besar, Gurun dan Oasis, Stepa, Pegunungan, Delta dan Bakau, Utara Bersalju.
- `PETA-3` Generator memakai seed dan bilangan bulat. Seed yang sama selalu menghasilkan peta yang sama di semua perangkat.
- `PETA-4` Nilai sumber daya dalam 25 petak dari titik awal tiap pemain tidak boleh berbeda lebih dari 5%.

### 8.2 Mode

| Mode | Milestone | Isi |
|---|---|---|
| Lawan bot | M1 | 1–7 bot, bisa dijeda dan memberi perintah saat jeda |
| Rentang zaman | M2 | Memilih zaman awal dan akhir |
| Latihan | M5 | Empat pelajaran pendek: ekonomi, wilayah, tempur, Zaman AI |
| Multiplayer | M6 | 2–8 pemain, tim atau bebas, lewat tautan undangan |

Di laga tim, rekan bersekutu sejak awal, berbagi pandangan, dan menang bersama, juga yang kotanya sudah jatuh. Perjanjiannya tidak bisa berubah sampai laga selesai, upeti hanya untuk rekan, dan skor `PETA-9` dijumlahkan per tim [awal].

### 8.3 Kemenangan

| Kode | Cara | Syarat [awal] |
|---|---|---|
| `PETA-5` | Penaklukan | Semua lawan kehilangan seluruh kota |
| `PETA-6` | Wilayah | Menguasai 65% daratan selama 5 menit |
| `PETA-7` | Kejayaan | Mencapai 60 poin (peta kecil), 80 (sedang), atau 100 (besar) dan bertahan 5 menit. Landmark sendiri 20, landmark lawan yang kotanya dikuasai 15, kota netral yang bergabung 5, tiap jenis barang langka 3 |
| `PETA-8` | Superinteligensi Selaras | Proyek §6.4 selesai |
| `PETA-9` | Skor | Setelah 75 menit, skor tertinggi menang |

## 9. Lawan komputer

- `BOT-1` Bot memberi perintah yang sama dengan pemain dan hanya tahu apa yang terlihat olehnya.
- `BOT-2` Bot terdiri dari tiga perencana: ekonomi (urutan bangun dan skor manfaat), militer (peta pengaruh, memilih kelas dari matriks §5.3 berdasarkan pasukan lawan yang terlihat), dan diplomasi.
- `BOT-3` Keputusan bot deterministik dan dibagi ke beberapa tick. Bebannya dibatasi jumlah langkah tetap per tick, bukan waktu, karena bot berjalan di setiap perangkat. Targetnya di bawah 1 milidetik per bot per tick.
- `BOT-4` Gaya main dibaca dari data bangsa. Tidak ada kode bot khusus untuk satu bangsa.

| Tingkat | Perintah per menit | Jeda reaksi | Catatan |
|---|---|---|---|
| Santai | 20 | 3 detik | Tidak menyerang sebelum zaman 3 |
| Mudah | 40 | 2 detik | |
| Sedang | 80 | 1 detik | |
| Sulit | 150 | 0,5 detik | |
| Sangat Sulit | 250 | 0,3 detik | Pemasukan +15%, ditulis jelas di layar pemilihan |

## 10. Antarmuka dan kontrol

- `UI-1` Bilah atas menampilkan sumber daya, pemasukan, batas niaga, populasi, dan zaman. Peta mini di kiri bawah, info pilihan di tengah, tombol perintah 4×3 di kanan bawah.
- `UI-2` Di ponsel, tata letak mendatar dengan panel yang bisa ditarik. Target sentuh minimal 44 piksel. Tersedia tombol "pilih semua tentara di layar" dan "pekerja menganggur".
- `UI-3` Kontrol:

| Tindakan | Mouse dan keyboard | Sentuh |
|---|---|---|
| Pilih | Klik | Ketuk |
| Pilih area | Seret | Tahan lalu seret |
| Perintah cerdas | Klik kanan | Ketuk tujuan saat unit terpilih |
| Geser kamera | WASD, tepi layar, tombol tengah | Seret satu jari |
| Zoom | Roda | Cubit |
| Grup | Ctrl+1 sampai 9 | Tombol grup |
| Antrekan perintah | Shift | Tombol antre |

- `UI-4` Aksesibilitas: kontras WCAG AA, 12 warna pemain yang aman untuk buta warna dan dibedakan juga oleh pola panji, ukuran teks 80–150%, opsi kurangi gerakan, tombol bisa dipetakan ulang, takarir untuk suara.
- `UI-5` Semua teks ada di `assets/i18n/<bahasa>/*.ftl`. Tidak ada teks langsung di kode.
- `UI-6` Nama item khas memakai nama aslinya, disertai terjemahan dan cara baca di tooltip.
- `UI-7` **Pustaka** menampilkan setiap item khas dengan penjelasan sejarah 2–3 kalimat dan sumbernya. Ini membuat 195 bangsa sekaligus bernilai edukasi.
- `UI-8` Komunikasi antarpemain hanya ping di peta dan pesan siap pakai. Tanpa chat bebas, game lebih aman untuk remaja dan beban moderasinya kecil.

## 11. Seni dan audio

- `SENI-1` Gaya low-poly dengan warna per simpul dan bayangan sederhana. Prioritasnya mudah dibaca: tiap kelas unit harus dikenali dari siluetnya di zoom bawaan (tinggi unit sekitar 40 piksel).
- `SENI-2` Minimal 15% permukaan unit memakai warna pemain.
- `SENI-3` Semua aset dibuat generator `kala_artgen` dari resep RON saat build. Tidak ada model buatan tangan yang wajib sampai M7. Model buatan seniman boleh menggantikan hasil generator kapan saja tanpa mengubah kode.
- `SENI-4` Karakter memakai satu rangka manusia 24 tulang dengan lapisan yang bisa ditukar: kepala, badan, kaki, tangan kanan, tangan kiri, punggung. Rangka lain: kuda, unta, gajah, tiga ukuran kapal, kendaraan roda, dan kendaraan rantai.
- `SENI-5` Setiap unit unik punya minimal satu bagian siluet yang tidak dipakai unit lain. Setiap landmark punya model sendiri.
- `SENI-6` Bangunan adalah kombinasi bentuk dasar (satu per bangunan di §4.5) dan resep gaya (23 kit). Resep mengatur atap, dinding, ornamen, dan warna.
- `SENI-7` Delapan klip animasi per rangka, dipanggang ke tekstur (vertex animation texture) pada 12 fps, supaya ribuan unit digambar dengan instancing.
- `SENI-8` Tiga tingkat detail: maksimal 900 segitiga, maksimal 300 segitiga, dan gambar datar.
- `SENI-9` Ikon dan potret dirender otomatis dari model, jadi gayanya selalu seragam.
- `SENI-10` Audio: satu tema musik per kit budaya yang bertambah lapisan tiap zaman, efek suara umum, dan sapaan bangsa. Sapaan hanya direkam penutur asli; sebelum itu pakai efek tanpa kata. Maksimal 64 suara bersamaan.

Perkiraan beban tingkat C untuk 195 bangsa: 1 landmark, sekitar 3 bagian unit, 2 bagian tokoh, dan 1 objek per bangsa. Totalnya sekitar 1.365 aset kecil. Inilah alasan generator prosedural dan produksi bertahap menjadi syarat.

## 12. Arsitektur teknis

### 12.1 Gambaran

```text
Browser
├─ Main thread
│  ├─ web/ (TypeScript)        HUD, menu, input, audio
│  └─ kala_client (Wasm)       kamera, pemilihan unit, renderer wgpu
└─ Web Worker
   └─ kala_worker (Wasm)       kala_sim + kala_bot, 10 tick per detik

Main  → Worker   Command (biner kecil)
Worker → Main    Snapshot (ArrayBuffer yang dipindahkan, bukan disalin)
Worker ↔ kala_server           giliran lockstep, hanya saat multiplayer
```

Layar digambar pada kecepatan monitor dengan interpolasi antara dua snapshot terakhir. Simulasi tetap 10 tick per detik di semua perangkat.

### 12.2 Pembagian crate

| Crate | Isi | Tidak boleh bergantung pada |
|---|---|---|
| `kala_data` | Tipe data, pemuat, validator | sim, render |
| `kala_sim` | Simulasi deterministik | render, client, web, waktu sistem |
| `kala_bot` | Bot; membaca keadaan yang terlihat, menghasilkan `Command` | render, client |
| `kala_net` | Protokol: perintah, giliran, hash | sim |
| `kala_render` | Renderer wgpu; hanya mengenal `Snapshot` | sim |
| `kala_client` | Titik masuk Wasm di main thread | sim |
| `kala_worker` | Titik masuk Wasm di worker | render |
| `kala_server` | Lobi dan relay (axum, tokio) | sim |
| `kala_artgen` | Generator model, tekstur, ikon; dijalankan saat build | sim |
| `xtask` | Perintah pengembang | |

Folder lain: `web/` (TypeScript, Vite), `assets/data/`, `assets/art/`, `assets/i18n/`, `tests/replays/`.

### 12.3 Determinisme

Dua perangkat dengan seed dan perintah yang sama harus menghasilkan keadaan yang sama persis. Ini syarat multiplayer, replay, dan uji otomatis.

- `TEK-1` `kala_sim` dan `kala_bot` hanya memakai bilangan bulat. Posisi memakai `i32` dengan 1 petak = 1024. Perkalian memakai `i64`. Persentase memakai bilangan bulat.
- `TEK-2` Tidak ada `HashMap`, `HashSet`, waktu sistem, atau sumber acak dari luar. Acak hanya dari PCG32 yang disimpan di keadaan simulasi.
- `TEK-3` `usize` tidak boleh masuk ke hash, snapshot, atau file simpanan, karena lebarnya berbeda antara native dan Wasm.
- `TEK-4` Iterasi selalu berurutan menurut indeks. Seri diputuskan oleh ID entitas terkecil.
- `TEK-5` Perintah diterapkan terurut menurut tick, pemain, lalu nomor urut. Perintah yang tidak sah diabaikan dengan cara yang sama di semua perangkat.

Aturan ini ditegakkan Clippy. Konfigurasinya sudah diuji dan menolak pelanggaran:

```toml
# crates/kala_sim/Cargo.toml, sama untuk kala_bot
[lints.clippy]
float_arithmetic = "deny"
disallowed_types = "deny"
disallowed_methods = "deny"

# crates/kala_sim/clippy.toml, sama untuk kala_bot
disallowed-types = [
  { path = "std::collections::HashMap", reason = "urutan iterasi tidak deterministik" },
  { path = "std::collections::HashSet", reason = "urutan iterasi tidak deterministik" },
  { path = "f32", reason = "simulasi hanya bilangan bulat" },
  { path = "f64", reason = "simulasi hanya bilangan bulat" },
]
disallowed-methods = [
  { path = "std::time::Instant::now", reason = "waktu sistem merusak determinisme" },
  { path = "std::time::SystemTime::now", reason = "waktu sistem merusak determinisme" },
]
```

### 12.4 Urutan satu tick

1. Terapkan perintah untuk tick ini.
2. Ekonomi, sekali tiap 10 tick.
3. Produksi, pembangunan, dan riset.
4. Kabut perang, bergilir per pemain.
5. Cari target, seperempat unit per tick.
6. Serangan, proyektil, dan kerusakan.
7. Gerak: flow field, lalu saling menghindar.
8. Unit gugur, perebutan kota, pengaruh wilayah.
9. Zaman AI: program, kepercayaan, Insiden, Jam Krisis.
10. Periksa kemenangan.
11. Buat snapshot. Hitung hash keadaan tiap 10 tick.

`TEK-6` Keadaan disimpan sebagai tabel kolom (`Vec` per atribut) dengan ID bergenerasi, bukan ECS generik. Jenis entitas RTS sedikit dan stabil, sedangkan urutan iterasi harus eksplisit.

### 12.5 Pencarian jalur

- `TEK-7` Satu kelompok dengan satu tujuan memakai satu flow field bersama. Biaya langkah 10 lurus dan 14 diagonal.
- `TEK-8` Tujuan jauh memakai graf portal antarsektor 16×16 petak dulu, lalu flow field hanya di sektor yang dilewati.
- `TEK-9` Cache menyimpan 64 flow field terakhir. Bangunan baru hanya membatalkan sektor yang tersentuh.
- `TEK-10` Unit saling menghindar lewat kisi 2×2 petak, maksimal 8 tetangga per unit.

### 12.6 Renderer

- `TEK-11` Batas dasar adalah `wgpu::Limits::downlevel_webgl2_defaults()`. Semua fitur wajib harus jalan di WebGL2. Compute shader hanya boleh untuk percepatan opsional di WebGPU.
- `TEK-12` Backend dipilih saat berjalan dengan `wgpu::util::new_instance_with_webgpu_detection`. Parameter `?gl` di URL memaksa WebGL2 untuk pengujian.
- `TEK-13` Samakan ruang warna di kedua backend. Format kanvas bawaan berbeda: di uji awal WebGL2 mendapat sRGB dan WebGPU tidak, sehingga adegan yang sama terlihat lebih gelap di WebGPU.
- `TEK-14` Semua unit, bangunan, dan pohon digambar dengan instancing. Target maksimal 300 draw call per frame.
- `TEK-15` Tiga tingkat mutu: Tinggi (bayangan, air, partikel penuh), Sedang, dan Rendah (tanpa bayangan, resolusi 75%). Mutu turun otomatis kalau frame lebih lambat dari target selama 5 detik.
- `TEK-16` Kehilangan perangkat GPU harus ditangani dengan membuat ulang sumber daya, tanpa menghentikan simulasi.

### 12.7 Jaringan

- `NET-1` Perintah dijadwalkan 2–6 tick ke depan, menyesuaikan jeda pemain paling lambat. Umpan balik suara dan penanda muncul seketika.
- `NET-2` Server hanya mengumpulkan, memberi cap pemain, mengurutkan, dan menyebarkan perintah. Server tidak menjalankan simulasi. Batasnya 30 perintah per detik per pemain.
- `NET-3` Pemain hanya bisa bermain bersama kalau versi binary dan hash data sama.
- `NET-4` Hash keadaan dibandingkan tiap 10 tick. Kalau berbeda, pertandingan dijeda dan kedua sisi menyimpan laporan untuk dibandingkan.
- `NET-5` Pemain yang terputus menerima salinan keadaan dari pemain lain dan log perintah sesudahnya, lalu hash-nya dicek.
- `NET-6` Koneksi memakai WebSocket. WebTransport boleh ditambahkan nanti sebagai pilihan.
- `NET-7` Dalam lockstep, setiap klien memegang seluruh keadaan, jadi kecurangan membuka peta tidak bisa dicegah penuh. Karena itu versi 1.0 tidak punya peringkat kompetitif.

Aturan laga bersama `[awal]`, angkanya di `assets/data/online.ron`:

| Hal | Aturan |
|---|---|
| Masuk | Hanya lewat tautan undangan. Tidak ada akun dan tidak ada daftar ruang. Nama 2–16 huruf dan disaring |
| Kursi kosong | Bisa diisi bot. Tingkat, bangsa, dan timnya dipilih pembuat ruang |
| Putus | Laga berhenti paling lama 60 detik, dengan jatah 3 menit per orang sepanjang laga. Lebih dari separuh pemain yang tersisa bisa memilih lanjut |
| Bot pengganti | Tingkat Sedang, tanpa tambahan pemasukan. Pemiliknya mengambil alih begitu kembali |
| Jeda | 3 kali per pemain. Siapa pun boleh melanjutkan, dan pindah tab tidak menjeda laga |
| Komputer lambat | Yang lain menunggu kalau ada yang tertinggal lebih dari 3 detik, dan bisa memilih lanjut seperti di atas |
| Ruang tunggu | Kursi disimpan 60 detik setelah halamannya tertutup. Ruang yang semua halamannya tertutup bertahan 10 menit |
| Tim | Sampai 4 tim, dan sekutunya terkunci. Rekan satu tim mengepung kota bersama. Yang kotanya jatuh tetap menang kalau timnya menang |
| Hash berbeda | Setelah laporannya disimpan, yang berbeda menyalin keadaan dari kelompok terbanyak, atau dari pembuat ruang kalau seri |
| Ping dan pesan | Sembilan pesan siap pakai dan ping di peta, ke tim atau semua. Tanpa chat bebas (`UI-8`) |
| Rekaman | Sepuluh laga terakhir disimpan di browser sebagai daftar perintah, dan hanya terbuka di versi permainan yang sama (`TEK-18`). Laga bersama tidak bisa disimpan untuk dilanjutkan |

Bacaan latar: [1500 Archers on a 28.8](https://www.gamedeveloper.com/programming/1500-archers-on-a-28-8-network-programming-in-age-of-empires-and-beyond), tulisan pembuat Age of Empires tentang lockstep.

### 12.8 Penyimpanan, pemuatan, dan hosting

- `TEK-17` Simpanan memakai `postcard` dengan nomor versi di kepala file, disimpan di OPFS dan bisa diunduh. Simpan otomatis tiap 2 menit.
- `TEK-18` Replay berisi seed, pengaturan, dan log perintah.
- `TEK-19` Aset dibagi per bangsa. Pertandingan hanya memuat paket bangsa yang ikut bermain, jadi 195 bangsa tidak memperlambat pembukaan.
- `TEK-20` Hosting cukup statis dengan CDN dan kompresi Brotli. Nama file memakai hash isi. Service worker menyimpan aset agar pemain tunggal bisa bermain luring.
- `TEK-21` Tidak ada rahasia di klien. Server memakai TLS, membatasi laju, dan menyaring nama pemain.

## 13. Format data

Data ditulis dalam RON, divalidasi saat build, lalu dikemas ke biner `postcard`. Runtime tidak membaca RON.

### 13.1 Contoh file bangsa

`assets/data/nations/IDN.ron`. Contoh ini sudah diuji dengan `ron` 0.12.3. Tokoh legenda memakai `died: None`.

```ron
(
    code: "IDN",
    kit: "nusantara",
    level: C,
    styles: [Maritime, Trade],
    bonuses: [
        (effect: TradeIncome(route: Sea, pct: 35), when: Always),
        (effect: CommerceCap(res: All, pct: 2), when: PerIslandCity(max: 6)),
    ],
    units: [
        (
            id: "idn_jong", class: Nav, ages: (4, 5),
            rig: "ship_large", parts: ["hull_jong", "sail_tanja"],
            status: Draft, sources: [],
        ),
    ],
    heroes: [
        (id: "idn_gajah_mada", role: Commander, age: 4, died: Some(1364), status: Draft, sources: []),
    ],
    landmark: (id: "idn_borobudur", age: 4, recipe: "stepped_stupa", status: Draft, sources: []),
    goods: [
        (id: "idn_rempah", category: Economy, age: 2, status: Draft, sources: []),
    ],
    shared_heritage: None,
)
```

Nama tampilan ada di `assets/i18n/id/nations.ftl`, misalnya `idn_jong = Jong Jawa`.

Data umum ada di `assets/data/`: `ages.ron` (§3), `units.ron` dan `matrix.ron` (§5), `buildings.ron` (§4.5), `techs.ron` (§4.6), `terrain.ron` (§4.4), `programs.ron` (§6.2), dan `rare_goods.ron` (`EKO-11`).

### 13.2 Aturan data

- `DATA-1` ID item diawali kode bangsa dengan huruf kecil: `idn_jong`.
- `DATA-2` Semua angka bilangan bulat.
- `DATA-3` Validator menolak ID ganda, nama ganda, zaman di luar 1–10, efek tak dikenal, tokoh yang wafat kurang dari 70 tahun lalu, dan teks yang belum ada di bahasa Indonesia atau Inggris.
- `DATA-4` Item berstatus `Final` tanpa minimal dua sumber ditolak.
- `DATA-5` Efek di luar daftar §13.3 hanya boleh ditambahkan kalau minimal dua bangsa memakainya.

### 13.3 Kosakata efek

Semua kekuatan di Lampiran B diturunkan ke efek ini atau ke satu `RuleId` di §7.7.

| Kelompok | Efek |
|---|---|
| Ekonomi | `Gather`, `TradeIncome`, `CommerceCap`, `MarketRate`, `MarketFee`, `Sell`, `FlatIncome`, `Interest`, `LootProtect`, `DepositLife`, `ExploreReward` |
| Populasi dan kota | `PopCap`, `HousePop`, `CityLimit`, `Border`, `Influence`, `InfluenceImmune`, `CaptureTime`, `Unrest` |
| Biaya dan waktu | `Cost`, `Time`, `Unlock`, `Grant` |
| Stat militer | `Stat` (HP, serangan, armor, jangkauan, kecepatan, pandang, laju serang, muatan), `FirstStrike`, `DamageTaken`, `Poison`, `Veterancy`, `Heal`, `Garrison`, `Plunder` |
| Medan dan suplai | `Attrition`, `AttritionImmune`, `TerrainImmune`, `Supply`, `Stealth`, `Reveal` |
| Zaman AI | `Compute`, `EnergyUse`, `CyberResist`, `Trust` |
| Kode khusus | `Rule(RuleId)` |

Syarat (`when`): `Always`, `AgeRange(a, b)`, `Terrain(...)`, `Near(bangunan, petak)`, `OwnTerritory`, `OutOfCombat`, `AfterCityLost(detik)`, `JustLanded(detik)`, `OnAgeUp(detik)`, `LastCity`, dan pengali `Per...` dengan `max` (kota pulau, kota sungai, landmark, perjanjian, mitra, aliansi, rute, tambang emas, hutan utuh, peternakan, perkebunan, zaman).

## 14. Performa dan kompatibilitas

### 14.1 Anggaran

| Ukuran | Target | Batas gagal di CI |
|---|---|---|
| Laju gambar, laptop dengan GPU terintegrasi, 1.600 unit | 60 fps | |
| Laju gambar, ponsel kelas menengah, 800 unit | 30 fps | |
| Satu tick, 1.600 unit, peta 256×256, native di CI | rata-rata 4 ms | rata-rata 8 ms |
| Satu tick di ponsel kelas menengah | rata-rata 20 ms | |
| Wasm klien, Brotli | 1,5 MB | 2,5 MB |
| Wasm worker, Brotli | 0,5 MB | 1 MB |
| HUD (JS dan CSS), Brotli | 200 KB | 350 KB |
| Aset inti sebelum menu | 5 MB | 8 MB |
| Paket satu bangsa, dengan teks dan kitnya | 1 MB | 1,5 MB |
| Memori, desktop / ponsel | 800 MB / 400 MB | |

### 14.2 Dukungan browser

WebGPU sudah aktif secara bawaan di sebagian besar browser utama, tetapi belum di semua. Data per Oktober 2026 dari [status implementasi gpuweb](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status):

| Browser | WebGPU aktif | Kala memakai |
|---|---|---|
| Chrome, Edge di Windows x86/x64, macOS, ChromeOS | sejak 113 | WebGPU |
| Chrome di Android 12 ke atas | sejak 121 untuk GPU ARM, Qualcomm, Intel | WebGPU, atau WebGL2 di GPU lain |
| Chrome di Linux | sebagian, tergantung GPU | WebGPU atau WebGL2 |
| Safari di macOS, iOS, iPadOS | sejak 26 | WebGPU; WebGL2 di versi lama |
| Firefox di Windows dan Mac Apple Silicon | sejak 141 dan 145–147 | WebGPU |
| Firefox di Linux dan Android | belum di versi stabil | WebGL2 |

`TEK-22` WebGL2 adalah jalur wajib, bukan bonus. Setiap fitur visual diuji di kedua jalur.

### 14.3 Hasil uji awal

Diukur 25 Desember 2026 di mesin cloud dua inti tanpa GPU. Simulasi uji berisi gerak flow field, saling menghindar, pencarian target, dan serangan. Ekonomi, kabut perang, dan bot belum termasuk.

| Uji | Hasil |
|---|---|
| Determinisme | Hash setelah 3.000 tick identik antara native x86-64 dan Wasm (V8), untuk 800, 1.600, 3.200, dan 6.400 unit |
| Waktu per tick di Wasm, peta 256×256 | 1.600 unit: rata-rata 1,2 ms, terburuk 4,4 ms. 6.400 unit: rata-rata 4,1 ms, terburuk 8,2 ms |
| Selisih Wasm dengan native | 2–16% lebih lambat |
| Renderer | Satu binary `wgpu` 31 menggambar 2.500 objek lewat WebGPU dan lewat WebGL2 di Chrome 159 |
| Ukuran renderer minimal | 2,8 MB, atau 0,73 MB setelah Brotli |
| Ekonomi dan duel unit | Angka [uji] di §3, §4, §5 |

Yang belum diukur: laju gambar di GPU sungguhan, ponsel, Safari, dan Firefox. Itu bagian dari M0.

## 15. Pengujian

| Kode | Uji | Kapan |
|---|---|---|
| `UJI-1` | Unit test tiap aturan berkode, nama test memuat kodenya | Setiap PR |
| `UJI-2` | Determinisme: replay emas dijalankan di native dan Wasm, hash harus sama | Setiap PR |
| `UJI-3` | Duel unit §5.3 dalam selisih 10 poin | Setiap PR yang menyentuh data unit |
| `UJI-4` | Tempo zaman §3.2 dengan bot ekonomi, selisih maksimal 15% | Setiap PR yang menyentuh ekonomi |
| `UJI-5` | Validasi data: keunikan, sumber, terjemahan | Setiap PR |
| `UJI-6` | Anggaran performa dan ukuran §14.1 | Setiap PR |
| `UJI-7` | Tangkapan layar otomatis di WebGPU dan WebGL2 | Setiap PR yang menyentuh render |
| `UJI-8` | Keseimbangan `BGS-20` | Bangsa yang berubah di PR, semua sebelum rilis |
| `UJI-9` | Multiplayer 8 klien bot dengan jeda tinggi dan koneksi yang sesekali putus, 30 menit tanpa beda hash | Setiap malam sejak M6 |

`UJI-10` Replay emas hanya boleh diperbarui kalau perubahan perilaku memang disengaja. Alasannya ditulis di pesan commit.

## 16. Roadmap

Kerjakan berurutan. Sebuah milestone selesai kalau semua kriterianya lolos.

| Milestone | Isi | Kriteria selesai |
|---|---|---|
| **M0 Fondasi** | Workspace, `xtask`, CI, worker simulasi, renderer instancing, HUD sederhana | 1.000 unit bergerak di Chrome, Edge, Safari, dan Firefox. `UJI-2` lolos. Laju gambar dicatat di minimal satu laptop, satu ponsel Android, dan satu iPhone |
| **M1 Inti RTS** | Medan, pilih dan perintah, ekonomi, bangunan, tempur darat, zaman 1–3, bot Mudah, satu bangsa umum | Pertandingan penuh lawan bot bisa dimenangkan dan kalah. `UJI-3` lolos. Teks tersedia dalam ID dan EN |
| **M2 Sepuluh zaman** | Zaman 4–10 tanpa mekanik AI, kota, wilayah, atrisi, laut, udara, rentang zaman | `UJI-4` lolos untuk sepuluh zaman. Kalibrasi NAV, AIR, dan senjata api selesai |
| **M3 Bangsa** | Sistem data bangsa, efek, Indonesia dan Mongolia tingkat A, lalu enam bangsa acuan lain. Program AI unik menyusul di M4 | Menambah bangsa tingkat C tidak menyentuh kode Rust. `UJI-5` dan `UJI-8` lolos untuk delapan bangsa |
| **M4 Zaman AI** | Komputasi, program, kepercayaan, siber, drone, Jam Krisis, semua cara menang | Tabel hasil §6.4 menjadi test. Tiap cara menang pernah terjadi dalam laga bot |
| **M5 Bot dan latihan** | Lima tingkat bot, empat pelajaran | Tiap tingkat menang minimal 70% lawan tingkat di bawahnya. Pemain baru menyelesaikan latihan tanpa bantuan |
| **M6 Multiplayer** | Server relay, lobi, sambung ulang, replay | `UJI-9` lolos tujuh malam berturut-turut |
| **M7 195 bangsa** | Semua bangsa tingkat C, per kelompok kit budaya; 24 bangsa tingkat B | `UJI-5` dan `UJI-8` lolos untuk 195 bangsa. Semua item punya dua sumber |
| **M8 Semua perangkat** | Tata letak ponsel, sentuh, aksesibilitas, PWA, bahasa tambahan | Satu pertandingan penuh bisa dimainkan di ponsel. Anggaran §14.1 terpenuhi |
| **M9 Rilis 1.0** | Audio, penyetelan, uji pemain, pemeriksaan hukum dan budaya | Tidak ada bug penghenti permainan dalam 100 laga pemain. Pemeriksaan `BGS-10` sampai `BGS-15` selesai |

Jangan mulai M7 sebelum M3 selesai. Mengisi 195 bangsa di atas format data yang masih berubah berarti mengerjakannya dua kali.

## 17. Risiko

| Risiko | Dampak | Penanganan |
|---|---|---|
| Cakupan 195 bangsa menenggelamkan proyek | Game tidak pernah bisa dimainkan | Tingkat C/B/A, templat §7.4, M7 setelah inti matang |
| Fakta sejarah atau budaya keliru | Menyinggung pemain, reputasi rusak | `BGS-10` sampai `BGS-15`, sumber wajib, Pustaka terbuka untuk koreksi |
| Beda hash antarperangkat | Multiplayer rusak | Aturan §12.3, `UJI-2` sejak M0 |
| Ponsel lambat atau kehabisan memori | Janji "semua platform" gagal | Ukur di M0, mutu otomatis, batas unit lebih kecil di ponsel |
| Zaman akhir membosankan atau terlalu rumit | Pemain berhenti sebelum Zaman AI | Rentang zaman, catch-up `ZMN-4`, otomasi bertambah tiap zaman |
| Terlalu mirip game lain | Masalah merek atau hak cipta | `BGS-12`, nama dan aset sendiri, cek hukum sebelum rilis |
| Agen AI menulis kode dengan API lama | Build gagal, waktu terbuang | Versi dikunci, aturan baca sumber crate di `AGENTS.md` |

## 18. Keputusan yang masih terbuka

Pekerjaan tetap jalan dengan pilihan bawaan sampai pemilik proyek memutuskan lain.

| Pertanyaan | Pilihan bawaan | Paling lambat diputuskan |
|---|---|---|
| Nama rilis game | Diputuskan 28 Desember 2026: Kala, di `kala.seni.asia`. Merek dagangnya masih perlu dicek | Pemeriksaan merek sebelum M9 |
| Model bisnis | Gratis, tanpa iklan dan tanpa keuntungan berbayar | Sebelum M8 |
| Bangsa di luar daftar PBB, misalnya Taiwan, Kosovo, atau bangsa tanpa negara | Diputuskan 1 Januari 2027: belum dimasukkan, sistemnya sudah mendukung | Selesai |
| Delapan bangsa pertama | Lampiran A | Sebelum M3 |
| Lisensi kode | Diputuskan 28 Desember 2026: repo publik, semua hak dilindungi (`LICENSE`) | Selesai |
| Usia target | 13 tahun ke atas | Sebelum M9 |

## Lampiran A. Delapan bangsa acuan, tingkat A

Dikerjakan di M3, dimulai dari Indonesia dan Mongolia karena gaya mainnya paling berlawanan: laut dan darat. Kekuatan utama tiap bangsa ada di Lampiran B. Unit bertanda "fiksi" adalah rekaan untuk zaman 10. Semua item berstatus `Draft` (`BGS-15`).

### A.1 Indonesia (`IDN`): maritim, dagang

- **Garis sejarah:** 1 Pelukis gua Maros; 2 Pelaut Austronesia; 3 Kutai dan Tarumanagara; 4 Sriwijaya, Mataram Kuno, Majapahit; 5 Demak, Aceh, Gowa, Ternate; 6 Yogyakarta dan Surakarta; 7 Perang Jawa sampai Kebangkitan Nasional; 8 Republik Indonesia; 9–10 Indonesia.
- **Bonus:** bangunan yang dikerjakan 5 pekerja atau lebih selesai 25% lebih cepat (gotong royong); unit yang bertempur di pulau kotanya sendiri +5% HP.
- **Tokoh:** Gajah Mada (K4), Laksamana Malahayati (J5, menurut tradisi Aceh), Pangeran Diponegoro (K7), Kartini (C7).
- **Bangunan:** Borobudur (landmark, tidak bisa diserang, direbut, atau dihancurkan, juga selama dibangun); Subak menggantikan Waduk, radius 8 petak dan +25%; Galangan Pinisi menggantikan Dermaga sejak zaman 7, kapal dagang 20% lebih cepat dibangun.
- **Objek:** Rempah Maluku (E), Gamelan (B), Keris (M).
- **Program AI, Jaringan Nusantara:** pusat data di pulau berbeda saling mencadangkan. Kehilangan satu tidak mematikan program selama 60 detik.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Kapal Borobudur | NAV 4 | Kapal bercadik yang cepat, pandang +3 petak |
| Jong Jawa | NAV 4–5 | Mengangkut 20 unit sambil tetap berdagang |
| Bhayangkara | INF 4 | +20% HP dalam 8 petak dari Balai Kota atau tokoh |
| Inong Balee (menurut tradisi Aceh) | RNG 5 | Bisa menembak dari atas kapal angkut |
| Laskar Bambu Runcing | ACV 8 | −40% biaya, dilatih 2× lebih cepat, tidak butuh suplai |
| Kawanan Elang Jawa (fiksi) | AIR 10 | Mengisi daya di dermaga mana pun |

### A.2 Mongolia (`MNG`): kavaleri, bergerak

- **Garis sejarah:** 1 Pemburu Gobi; 2 Budaya batu rusa; 3 Xiongnu; 4 Kekaisaran Mongol; 5 Yuan Utara; 6 Khalkha; 7 Khalkha hingga Bogd Khanat; 8 Republik Rakyat Mongolia; 9–10 Mongolia.
- **Bonus:** Peternakan bisa dibongkar dan ikut pindah; kavaleri pulih 10% HP setelah merebut kota.
- **Tokoh:** Chinggis Khan (K4, teksnya menyebut korban perangnya), Subutai (K4), Mandukhai Khatun (K5).
- **Bangunan:** Karakorum (landmark); Kota Ger menggantikan Balai Kota dan memakai `MovableCity`; Stasiun Yam menggantikan Menara, memberi suplai dalam 12 petak.
- **Objek:** Ger (M), Morin khuur (B).
- **Program AI, Komando Bergerak:** pusat data ikut pindah bersama kota. Komputasinya turun separuh selama perjalanan.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Pemanah Xiongnu | CAV 3 | Pemanah berkuda, jangkauan 4 petak, −15% biaya |
| Keshig | CAV 4 | Kavaleri dalam 6 petak +10% serangan, −15% biaya |
| Pemanah Mundur-Serang | CAV 4–5 | Menembak sambil mundur, −15% biaya |
| Kurir Yam | SUP 4–6 | Suplai bergerak, 2,5 petak per detik |
| Kawanan Stepa (fiksi) | AIR 10 | Diluncurkan dari kendaraan yang sedang bergerak |

### A.3 Jepang (`JPN`): infanteri elit, teknologi

- **Garis sejarah:** 1 Jomon; 2 Jomon Akhir; 3 Yayoi dan Kofun; 4 Heian dan Kamakura; 5 Sengoku; 6 Edo; 7 Meiji; 8 Taisho dan Showa; 9 Heisei; 10 Reiwa.
- **Bonus:** tiap Tambang menambah 3% serangan INF, maksimal 9%; kapal nelayan +10% Pangan.
- **Tokoh:** Tokugawa Ieyasu (K5), Tomoe Gozen (K4), Tanaka Hisashige (P7).
- **Bangunan:** Kastel Himeji (landmark); Tatara menggantikan Tambang di tepi hutan, Mineral +10%; Dojo menggantikan Barak di zaman 6, veteran 25% lebih cepat.
- **Objek:** Boneka karakuri (T), Katana tamahagane (M).
- **Program AI, Kaizen:** tiap menit tanpa Insiden, produksi +1%, maksimal 15%.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Samurai | INF 4–5 | +20% serangan kalau ada Ashigaru Teppo dalam 6 petak |
| Ashigaru Teppo | RNG 5 | Tembakan bergilir: jeda serang −15% dalam formasi baris |
| Shinobi | SUP 5 | Tak terlihat, bisa membaca antrean dan pandangan satu bangunan lawan 20 detik |
| Atakebune | NAV 5 | Kapal benteng: +40% HP, lambat |
| Karakuri Otonom (fiksi) | INF 10 | Robot yang tidak mengurangi kepercayaan publik |

### A.4 Mesir (`EGY`): sungai, pembangun, kavaleri

- **Garis sejarah:** 1 Nabta Playa; 2 Kerajaan Lama hingga Kerajaan Baru; 3 Ptolemaik; 4 Fatimiyah dan Mamluk; 5 Mamluk Akhir dan Utsmaniyah; 6 Mesir Utsmaniyah; 7 Mesir Muhammad Ali dan Khedivat; 8 Kerajaan dan Republik Mesir; 9–10 Mesir.
- **Bonus:** pekerja yang membangun landmark dihitung 1,5 kali; kapal sungai 10% lebih cepat.
- **Tokoh:** Imhotep (P2), Hatshepsut (D2), Shajar al-Durr (K4).
- **Bangunan:** Piramida Giza (landmark); Nilometer menggantikan Waduk, ladang tepi sungai panen ganda tiap 5 menit; Perpustakaan Aleksandria menggantikan Universitas pertama di zaman 3, Pengetahuan +10%.
- **Objek:** Papirus (I), Batu Rosetta (I).
- **Program AI, Prakiraan Nil:** harga pasar 60 detik ke depan terlihat, ladang +10%.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Kereta Perang Kerajaan Baru | CAV 2 | Menembak sambil bergerak, jangkauan 4 petak, −15% biaya |
| Kapal Nil | NAV 2–3 | Landmark di tepi sungai dibangun 10% lebih cepat |
| Mamluk | CAV 4–5 | +25% serangan ke CAV, −15% biaya |
| Infanteri Nizam | RNG 7 | Dilatih 20% lebih cepat |
| Elang Nil (fiksi) | AIR 10 | Mengintai sepanjang sungai tanpa memakai komputasi |

### A.5 Italia (`ITA`): jalan, teknik

- **Garis sejarah:** 1 Permukiman Alpen; 2 Nuraghe; 3 Romawi; 4 Venesia dan Genoa; 5 Firenze dan Milan; 6 Napoli dan Piemonte; 7 Risorgimento; 8 Kerajaan dan Republik Italia; 9–10 Italia.
- **Bonus:** bangunan pertama dari tiap jenis −2% biaya; Universitas +2% Pengetahuan.
- **Tokoh:** Marcus Agrippa (K3), Leonardo da Vinci (C5), Giuseppe Garibaldi (K7).
- **Bangunan:** Koloseum (landmark); Akuaduk menggantikan Waduk, radius 12 petak kalau tersambung gunung atau sungai; Arsenale menggantikan Dermaga di zaman 4–6, kapal sejenis yang dilatih berturut-turut 25% lebih cepat.
- **Objek:** Beton Romawi (T3), Kaca Murano (E).
- **Program AI, Bengkel Renaisans:** tiap tiga riset selesai memberi satu unit otonom gratis.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Legiun Romawi | INF 3 | Bisa mendirikan kamp |
| Balestrieri Genoa | RNG 4 | Menembak 20% lebih cepat setelah diam 2 detik |
| Lance Condotta | CAV 5 | Disewa seharga 240 Kekayaan dan langsung datang |
| Galeas Venesia | NAV 5 | +30% serangan, lambat |
| Bersaglieri | INF 7 | 20% lebih cepat |
| Automa Leonardo (fiksi) | INF 10 | Bisa memperbaiki bangunan |

### A.6 Meksiko (`MEX`): pangan, infanteri

- **Garis sejarah:** 1 Petani jagung Tehuacán; 2 Olmek; 3 Teotihuacan dan Zapotek; 4 Toltek dan Mixtek; 5 Mexica; 6 Spanyol Baru hingga kemerdekaan; 7 Republik; 8 Revolusi Meksiko; 9–10 Meksiko.
- **Bonus:** Rumah −15% biaya; INF +10% HP.
- **Tokoh:** Nezahualcoyotl (P5), Sor Juana Inés de la Cruz (C6), Benito Juárez (D7).
- **Bangunan:** Piramida Matahari Teotihuacan (landmark); Chinampa menggantikan Ladang dan memakai `LakeFarm`; Lapangan Bola Karet menggantikan Balai Budaya, pengaruh +20%.
- **Objek:** Obsidian Pachuca (M), Jagung milpa (P).
- **Program AI, Milpa Cerdas:** tiap Ladang juga memberi Kekayaan setara 20% Pangannya.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Pelempar Atlatl | RNG 2–4 | Mengabaikan 2 armor |
| Ocelotl | INF 5 | Kerusakan dari RNG −25% |
| Quimichin | SUP 5 | Mata-mata yang bisa bertempur |
| Pengumban Insurgen | RNG 6 | Bisa dilatih dari Ladang |
| Soldadera | RNG 8 | Memulihkan rekan di sekitarnya |
| Kawanan Kolibri (fiksi) | AIR 10 | Kecil, baru terlihat dari jarak 4 petak |

### A.7 Mali (`MLI`): dagang, ilmu

- **Garis sejarah:** 1 Penggembala Sahara Hijau; 2 Permukiman Delta Niger; 3 Djenné-Djenno; 4 Kekaisaran Mali; 5 Songhai; 6 Bamana Ségou; 7 Kénédougou; 8 Republik Mali; 9–10 Mali.
- **Bonus:** karavan 10% lebih cepat; tiap Universitas +2% Kekayaan, maksimal 6%.
- **Tokoh:** Sundiata Keita (K4), Mansa Musa (D4), Askia Muhammad (P5).
- **Bangunan:** Perpustakaan Timbuktu (landmark); Tata Banco menggantikan Tembok, pulih 1% HP per detik; Pasar Djenné menggantikan Pasar, biaya tukar 15%.
- **Objek:** Lempeng garam Taoudenni (E), Manuskrip Timbuktu (I).
- **Program AI, Perpustakaan Hidup:** riset yang sudah dimiliki lawan mana pun −15% biaya.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Kavaleri Manden | CAV 4 | Kavaleri berat yang dibayar dengan Kekayaan |
| Prajurit Manden | INF 4 | +10% serangan di dekat tokoh |
| Armada Sorko | NAV 5 | Kapal sungai yang membawa suplai |
| Penjaga Tata | RNG 7 | +20% serangan dari atas tembok |
| Kawanan Harmattan (fiksi) | AIR 10 | Badai debu: pandang musuh −30% |

### A.8 Amerika Serikat (`USA`): industri, imigrasi, riset

- **Garis sejarah:** 1 Clovis; 2 Poverty Point; 3 Hopewell; 4 Cahokia; 5 Negeri Powhatan dan koloni pesisir timur; 6 Revolusi dan republik awal; 7 Perang Saudara dan industrialisasi; 8 Perang dunia hingga Apollo; 9 Silicon Valley; 10 Amerika Serikat. Zaman 1–4 menampilkan masyarakat adat dan tunduk pada `BGS-14`.
- **Bonus:** Rel −20% biaya; Pabrik memproduksi kendaraan 5% lebih cepat.
- **Tokoh:** Harriet Tubman (J7), Abraham Lincoln (D7), Thomas Edison (C7).
- **Bangunan:** Patung Liberty (landmark); Jalur Perakitan menggantikan Pabrik, dua kendaraan sekaligus; Kampus Riset menggantikan Universitas sejak zaman 9, komputasi +5.
- **Objek:** Transistor (T8), Rel Lintas Benua (E7).
- **Program AI, Modal Ventura:** menyewa 20 komputasi selama 2 menit seharga 1.000 Kekayaan.

| Unit | Kelas, zaman | Kekhasan |
|---|---|---|
| Milisi Siaga | RNG 6 | Selesai dilatih dengan satu tingkat veteran |
| Kapal Monitor | NAV 7 | Armor +3, lambat |
| Pekerja Pabrik Perang | SUP 8 | Di dalam Pabrik, produksi kendaraan +10% |
| Tank M4 | CAV 8 | −15% biaya |
| Agen Lapangan Otonom (fiksi) | SUP 10 | Memperbaiki dan mengumpulkan tanpa perintah |

## Lampiran B. Roster 195 bangsa, tingkat C

Satu baris adalah satu bangsa yang siap diubah menjadi file data. Efek unit, tokoh, landmark, dan objek mengikuti templat §7.4. Semua isi berstatus `Draft`: periksa dua sumber sebelum membuat aset final.

**Cara membaca notasi**

- Unit: `Nama (KELAS zaman)`. `Jong Jawa (NAV 4–5)` adalah unit laut di zaman 4 sampai 5.
- Tokoh: `Nama (peran zaman)`. K komandan, J penjelajah, C cendekia, P pembangun, D diplomat.
- Landmark: `Nama (zaman paling awal)`.
- Objek khas: `Nama (kategori zaman)`. E ekonomi, P pangan, M militer, I ilmu, B budaya, T teknologi. Tanpa angka berarti sejak zaman 2.

**Istilah di kolom kekuatan**

| Istilah | Arti |
|---|---|
| di sekitar, di dekat | dalam 8 petak |
| semua pendapatan | semua sumber daya stok, tidak termasuk komputasi |
| pertahanan | HP dan serangan bangunan |
| bangunan sipil | semua selain Barak, Lapangan Tembak, Kandang, Bengkel, Menara, Tembok, Benteng, Parit, Bunker, dan Pangkalan Udara |
| kendaraan | CAV dan SGE zaman 8 ke atas, serta truk suplai |
| kapal kecil | kapal nelayan, dagang, pengintai, dan NAV zaman 1–4 |
| unit otonom | lihat `ZAI-4` |
| milisi | lihat `TMP-11` |
| hutan utuh | kelompok minimal 25 petak hutan yang tidak ditebang selama 60 detik |
| serangan pertama | serangan pertama setelah 10 detik di luar pertempuran |

### B.1 Asia Tenggara Kepulauan (`nusantara`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| IDN | Indonesia | Kapal dagang +35% kekayaan; tiap pulau berkota +2% batas niaga (maks 12%) | Jong Jawa (NAV 4–5) | Gajah Mada (K4) | Borobudur (4) | Rempah Maluku (E) |
| MYS | Malaysia | Kapal dagang asing yang lewat di perairanmu membayar tol 10% dari nilai muatannya, kecuali milik sekutu | Hulubalang Melaka (INF 5) | Tun Perak (D5) | Istana Kesultanan Melaka (5) | Timah Kinta (E) |
| SGP | Singapura | Hanya boleh punya 2 kota. Sebagai gantinya, semua hasil naik 5% mulai Zaman 5, lalu 15% mulai Zaman 7 dan 30% mulai Zaman 9, dan Komputasi naik 20% | Dalforce (RNG 8) | Lim Bo Seng (J8) | Benteng Canning (7) | Tongkang Sungai Singapura (E) |
| BRN | Brunei Darussalam | Rumah dan Dermaga bisa dibangun di perairan dangkal. Sumur Energi menghasilkan 10% lebih banyak | Perahu Lela (NAV 5) | Nakhoda Ragam (J5) | Kampong Ayer (5) | Kapur Barus Borneo (E) |
| PHL | Filipina | Kapal perang 15% lebih murah. Pasukan di hutan tidak terlihat sampai menyerang atau didekati | Karakoa (NAV 4–5) | Lapulapu (K5) | Terasering Ifugao (5) | Jeepney (B8) |
| TLS | Timor-Leste | Bangunan di pegunungan punya HP 20% lebih besar. Kayu laku 25% lebih mahal di Pasar | Asuwain (INF 5–6) | Dom Boaventura (K7) | Benteng Batu Macapainara (5) | Cendana Timor (E) |

### B.2 Asia Tenggara Daratan (`mekong`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| THA | Thailand | Tiap perjanjian damai menambah semua hasil 3%, sampai 15% | Gajah Perang Ayutthaya (CAV 5) | Naresuan (K5) | Benteng Pom Phet (5) | Tuk-tuk (E8) |
| VNM | Vietnam | Infanteri bisa berpindah lewat terowongan antara Barak, Benteng, dan Bunker | Penembak Nỏ Cổ Loa (RNG 3) | Nguyễn Trãi (C5) | Kota Kekaisaran Huế (6) | Genderang Đông Sơn (B) |
| KHM | Kamboja | Ladang di dekat Waduk menghasilkan 25% lebih banyak Pangan | Gajah Busur Ganda (SGE 4) | Jayavarman VII (P4) | Teras Gajah Angkor Thom (4) | Baray (P) |
| LAO | Laos | Unit khas 25% lebih murah. Kavaleri tidak melambat di hutan | Gajah Lan Xang (CAV 4–5) | Fa Ngum (K4) | Dataran Guci (3) | Khaen (B) |
| MMR | Myanmar | Tiap Landmark dan Balai Budaya menambah Kekayaan 4%, sampai 20% | Pasukan Ahmudan (INF 5–6) | Shin Sawbu (D5) | Jembatan U Bein (7) | Pernis Bagan (E) |

### B.3 Asia Timur (`east_asia`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| CHN | Tiongkok | Riset pertama di tiap zaman gratis | Penombak Api Song (RNG 4) | Zheng He (J5) | Tembok Besar (3) | Porselen Jingdezhen (E) |
| JPN | Jepang | Riset Militer −20% biaya; unit otonom −15% biaya | Samurai (INF 4–5) | Tokugawa Ieyasu (K5) | Kastel Himeji (5) | Boneka karakuri (T) |
| KOR | Korea Selatan | Mesin kepung 15% lebih murah. Semua riset 10% lebih cepat | Hwacha (SGE 5) | Yi Sun-sin (K5) | Istana Gyeongbokgung (4) | Tempayan Onggi (P) |
| PRK | Korea Utara | Menara dan Benteng punya HP 25% lebih besar | Gaemamusa (CAV 3–4) | Eulji Mundeok (K4) | Makam Goguryeo (3) | Ginseng Kaesong (P) |

### B.4 Stepa dan Asia Tengah (`steppe`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| MNG | Mongolia | Kota bisa dibongkar dan dipindah; kavaleri dilatih 30% lebih cepat | Keshig (CAV 4) | Chinggis Khan (K4) | Karakorum (4) | Ger (M) |
| KAZ | Kazakhstan | Pusat Antariksa terbuka sejak Zaman 8 dan 30% lebih murah | Batyr (CAV 5–6) | Ablai Khan (K6) | Kosmodrom Baikonur (8) | Apel Almaty (P) |
| KGZ | Kirgizstan | Pasukan tidak melambat di pegunungan dan melihat 1 petak lebih jauh | Berkutchi (SUP 4–7) | Kurmanjan Datka (D7) | Menara Burana (4) | Ak-kalpak (B) |
| UZB | Uzbekistan | Karavan darat membawa 25% lebih banyak Kekayaan | Qauchin Timuriyah (CAV 4–5) | Ulugh Beg (C5) | Registan Samarkand (5) | Kain Atlas (E) |
| TKM | Turkmenistan | Kavaleri 12% lebih cepat. Sumur Energi menghasilkan 15% lebih banyak | Penunggang Akhal-Teke (CAV 3–7) | Sultan Sanjar (K4) | Kyz Kala Besar Merv (4) | Karpet Turkmen (E) |
| TJK | Tajikistan | Tambang di dekat pegunungan menghasilkan 20% lebih banyak Mineral | Chakar Sogdiana (INF 4) | Ismail Samani (K4) | Penjikent Kuno (4) | Spinel Kuh-i-Lal (E) |

### B.5 Asia Selatan (`south_asia`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| IND | India | Pekerja 10% lebih murah. Riset Zaman 9 dan 10 20% lebih cepat | Bargir Maratha (CAV 5–6) | Rani Lakshmibai (K7) | Jantar Mantar Jaipur (6) | Kain Kaliko (E) |
| PAK | Pakistan | Ladang di tepi sungai menghasilkan 20% lebih banyak Pangan | Khyber Rifles (RNG 7–8) | Muhammad Iqbal (C8) | Mohenjo-daro (2) | Truk Hias (B8) |
| BGD | Bangladesh | Tiap kota di tepi sungai menambah batas populasi 8, sampai 40. Perkebunan menghasilkan 10% lebih banyak Kekayaan | Lathial (INF 5–6) | Isa Khan (K5) | Reruntuhan Paharpur (4) | Muslin Dhaka (E) |
| LKA | Sri Lanka | Waduk menjangkau ladang dua kali lebih jauh | Pendekar Angampora (INF 3–5) | Parakramabahu I (P4) | Sigiriya (3) | Kayu Manis Ceylon (E) |
| NPL | Nepal | Serangan infanteri di pegunungan 15% lebih kuat | Gorkhali (INF 6) | Araniko (P4) | Istana 55 Jendela (6) | Kertas Lokta (I) |
| BTN | Bhutan | Kota kebal terhadap pengaruh musuh. Di Zaman 10, kepercayaan publik mulai 10 poin lebih tinggi | Pemanah Pazap (RNG 5–7) | Jigme Namgyal (K7) | Dzong Drukgyal (5) | Kain Kishuthara (B) |
| MDV | Maladewa | Kota bisa didirikan di air dangkal dan menimbulkan pulaunya sendiri. Dermaga menghasilkan 15% lebih banyak Pangan | Odi Kalhuoffummi (NAV 5) | Muhammad Thakurufaanu (K5) | Hawitta Fuvahmulah (4) | Cangkang Kauri (E) |

### B.6 Persia dan Kaukasus (`persia_caucasus`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| IRN | Iran | Suplai menjangkau 50% lebih jauh. Karavan 15% lebih cepat | Sparabara (INF 3) | Cyrus Agung (K3) | Persepolis (3) | Qanat (P) |
| AFG | Afganistan | Atrisi pasukan musuh di pegunungan wilayahmu 50% lebih besar | Shutarnal Durrani (SGE 6) | Ahmad Shah Durrani (K6) | Menara Jam (4) | Lapis Lazuli Badakhshan (E) |
| ARM | Armenia | Bangunan punya HP 10% lebih besar dan pulih sendiri kalau tidak sedang diserang | Ayrudzi (CAV 3) | Tigranes Agung (K3) | Kuil Garni (3) | Duduk Armenia (B) |
| AZE | Azerbaijan | Sumur Energi pertama gratis. Sumur Energi menghasilkan 20% lebih banyak | Penunggang Shirvanshah (CAV 4–5) | Zeynalabdin Taghiyev (P7) | Menara Gadis Baku (4) | Gelas Armudu (B) |
| GEO | Georgia | Perkebunan menghasilkan 15% lebih banyak Kekayaan. Pasukan di sekitar Balai Kota pulih 10% lebih cepat | Khevsur (INF 4–7) | Erekle II (K6) | Menara Svan (4) | Qvevri (E) |

### B.7 Anatolia, Levant, dan Arab (`levant_arabia`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| TUR | Turki | Kota yang direbut langsung bekerja penuh | Yeniçeri (RNG 5) | Mimar Sinan (P5) | Göbekli Tepe (1) | Keramik Iznik (E) |
| SYR | Suriah | Biaya menukar barang di Pasar 50% lebih rendah | Katafrak Palmyra (CAV 3) | Ratu Zenobia (K3) | Benteng Aleppo (4) | Baja Damaskus (M) |
| LBN | Lebanon | Tiap Dermaga baru mendapat satu kapal dagang gratis | Bireme Fenisia (NAV 2–3) | Hiram dari Tirus (D2) | Baalbek (3) | Kayu Aras (E) |
| JOR | Yordania | Waduk 40% lebih murah. Di gurun, kota menghasilkan 15% lebih banyak Kekayaan | Pengawal Karavan Nabatea (CAV 3) | Aretas IV (D3) | Petra (3) | Mosaik Madaba (B) |
| PSE | Palestina | Perkebunan menghasilkan 15% lebih banyak Kekayaan dan HP-nya 50% lebih besar | Penjaga Tembok Yerikho (INF 1–2) | Zahir al-Umar (P6) | Istana Hisham (4) | Sabun Zaitun Nablus (E) |
| ISR | Israel | Ladang di gurun menghasilkan sebanyak ladang di tanah subur. Riset militer 10% lebih cepat | Pengumban Yudea (RNG 2–3) | Eliezer Ben-Yehuda (C7) | Masada (3) | Irigasi Tetes (P8) |
| IRQ | Irak | Universitas bisa dibangun sejak Zaman 2, satu zaman lebih awal | Kereta Perang Asyur (CAV 2–3) | Hammurabi (C2) | Ziggurat Ur (2) | Lempung Aksara Paku (I) |
| KWT | Kuwait | Energi laku 25% lebih mahal di Pasar. Kapal dagang punya HP 10% lebih besar | Boum Kuwait (NAV 7–8) | Isa al-Qitami (J8) | Benteng Merah Jahra (7) | Tenun Sadu (B) |
| SAU | Arab Saudi | Pasukan tidak terkena atrisi di gurun. Sumur Energi menghasilkan 25% lebih banyak | Penunggang Unta Najd (CAV 4–7) | Imru' al-Qais (C4) | At-Turaif Diriyah (6) | Kurma Al-Ahsa (P) |
| BHR | Bahrain | Nilai tukar di Pasar 15% lebih baik | Pelaut Dilmun (NAV 2) | Tarafa ibn al-Abd (C4) | Qal'at al-Bahrain (2) | Mutiara Bahrain (E) |
| QAT | Qatar | Batas niaga Energi dua kali lipat, dan Energi yang tersimpan tidak bisa dijarah | Pasukan Al Wajbah (CAV 7) | Jassim bin Mohammed (K7) | Kota Al Zubarah (6) | Falkon Saker (M) |
| ARE | Uni Emirat Arab | Bangunan sipil selesai 20% lebih cepat | Kapal Qawasim (NAV 6) | Ahmad ibn Majid (J5) | Benteng Al Jahili (7) | Menara Angin Barjeel (T) |
| OMN | Oman | Kapal 12% lebih cepat dan melihat 2 petak lebih jauh | Baghlah Bersenjata (NAV 5–6) | Ahmad bin Na’aman (D7) | Benteng Bahla (4) | Kemenyan Dhofar (E) |
| YEM | Yaman | Tiap Rumah menampung 3 penduduk lebih banyak dan HP-nya 30% lebih besar | Prajurit Himyar (INF 3) | Al-Hamdani (C4) | Shibam (5) | Kopi Mokha (E) |

### B.8 Afrika Utara dan Sahara (`north_africa`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| EGY | Mesir | Landmark −25% biaya; ladang tepi sungai +10% pangan | Mamluk (CAV 4–5) | Hatshepsut (D2) | Piramida Giza (2) | Papirus (I) |
| LBY | Libya | Ladang di oasis menghasilkan 30% lebih banyak Pangan. Pasukan 15% lebih cepat di gurun | Kereta Garamantes (CAV 3) | Omar al-Mukhtar (K8) | Leptis Magna (3) | Silphium (E) |
| TUN | Tunisia | Tentara bayaran −25% biaya | Gajah Perang Kartago (CAV 3) | Hannibal Barca (K3) | Cothon Kartago (3) | Topi Chechia (E) |
| DZA | Aljazair | Kavaleri 10% lebih murah dan melihat 2 petak lebih jauh | Kavaleri Numidia (CAV 3) | Emir Abdelkader (K7) | Kasbah Aljir (5) | Kurma Deglet Nour (P) |
| MAR | Maroko | Garnisun di kota dan Benteng 30% lebih kuat | Penunggang Tbourida (CAV 5–7) | Ibn Battuta (J4) | Ait Benhaddou (5) | Kulit Samak Fez (E) |
| MRT | Mauritania | Tambang yang tersambung rel menghasilkan 20% lebih banyak Mineral | Pejuang Murabitun (CAV 4) | Abu Bakr ibn Umar (K4) | Kota Batu Ouadane (4) | Kereta Bijih Besi (E8) |
| SDN | Sudan | Pasukan jarak jauh menembak 1 petak lebih jauh sampai Zaman 5 | Pemanah Ta-Seti (RNG 2–3) | Amanirenas (K3) | Piramida Meroë (3) | Gom Arab (E) |

### B.9 Afrika Barat (`west_africa`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| MLI | Mali | Tambang emas +10% kekayaan; universitas −10% biaya | Prajurit Manden (INF 4) | Mansa Musa (D4) | Perpustakaan Timbuktu (5) | Lempeng garam Taoudenni (E) |
| SEN | Senegal | Kapal nelayan membawa 25% lebih banyak Pangan | Ceddo (INF 5–6) | Ndaté Yalla Mbodj (K7) | Gundukan Kerang Saloum (3) | Pirogue Lebou (P) |
| GMB | Gambia | Kapal di dekat sungai 20% lebih cepat dan HP-nya 10% lebih besar | Pendayung Perang Niumi (NAV 5–6) | Kelefa Sanneh (K7) | Lingkaran Batu Wassu (4) | Kora (B) |
| GNB | Guinea-Bissau | Pasukan di rawa tidak terlihat sampai menyerang atau didekati | Nyancho Kaabu (CAV 5–6) | Okinka Pampa (D8) | Benteng Kansala (6) | Kacang Mete (P) |
| GIN | Guinea | Hasil Mineral naik 10%. Pasukan jarak jauh 10% lebih murah | Penembak Wassoulou (RNG 7) | Samori Touré (K7) | Timbo (6) | Djembe (B) |
| SLE | Sierra Leone | Universitas pertama gratis. Hasil Pengetahuan naik 5% | Prajurit Temne (INF 6–7) | Bai Bureh (K7) | Fourah Bay College (7) | Patung Nomoli (B) |
| LBR | Liberia | Hasil Kayu naik 10%. Kendaraan 10% lebih murah | Pelaut Kru (NAV 6–7) | Joseph Jenkins Roberts (D7) | Pulau Providence (7) | Aksara Vai (I7) |
| CIV | Pantai Gading | Perkebunan menghasilkan 20% lebih banyak Kekayaan | Kavaleri Kong (CAV 6) | Abla Pokou (D6) | Kota Kong (6) | Kakao (E) |
| GHA | Ghana | Tiap Tambang emas menambah batas populasi 2, sampai 12 | Prajurit Asante (RNG 6–7) | Yaa Asantewaa (K7) | Istana Manhyia (8) | Kain Kente (B) |
| BFA | Burkina Faso | Kavaleri punya HP 10% lebih besar. Rumah 25% lebih murah | Kavaleri Mossi (CAV 4–6) | Yennenga (K4) | Reruntuhan Loropéni (4) | Faso Dan Fani (E) |
| NER | Niger | Karavan kebal penjarahan; pembangkit nuklir −25% biaya | Imajeghen Tuareg (CAV 5–7) | Sarraounia Mangou (D7) | Istana Sultan Agadez (5) | Perhiasan Perak Agadez (E) |
| NGA | Nigeria | Batas populasi 10% lebih tinggi | Yan Lifida (CAV 5–6) | Ratu Amina (K5) | Tembok Benin (4) | Perunggu Benin (B) |
| BEN | Benin | Unit khas dilatih 25% lebih cepat dan menjadi veteran 25% lebih cepat | Agojie (INF 6–7) | Béhanzin (K7) | Istana Abomey (5) | Kain Aplikasi Abomey (B) |
| TGO | Togo | Tiap mitra dagang menambah Kekayaan 3%, sampai 15% | Kavaleri Anufo (CAV 6) | Mlapa III (D7) | Menara Takienta (5) | Kain Wax Lomé (E8) |
| CPV | Tanjung Verde | Dermaga 40% lebih murah dan memperbaiki kapal dua kali lebih cepat | Pejuang Badiu (INF 5–6) | Eugénio Tavares (C7) | Benteng São Filipe (5) | Pano di Terra (E) |

### B.10 Afrika Timur dan Tanduk Afrika (`east_africa`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| ETH | Ethiopia | Bangunan di kota terakhirmu punya HP dan serangan 50% lebih besar. Pasukan tidak terkena atrisi di pegunungan | Chewa (INF 4–6) | Taytu Betul (K7) | Obelisk Aksum (3) | Teff (P) |
| ERI | Eritrea | Menara dan Benteng di dekat air menembak 2 petak lebih jauh | Pengawal Bahr Negash (INF 5) | Bahta Hagos (K7) | Asmara Modernis (8) | Sepeda Balap Asmara (B8) |
| DJI | Djibouti | Tiap sekutu membayar 40 Kekayaan per menit dan boleh menaruh pasukannya di Dermagamu | Prajurit Afar (INF 4–7) | Houmed Loïta (D7) | Rel Djibouti–Addis (7) | Garam Danau Assal (E) |
| SOM | Somalia | Kapal dagang dan kapal nelayan 20% lebih murah dan 10% lebih cepat | Beden (NAV 4–6) | Ahmad Gurey (K5) | Kota Batu Gondershe (4) | Getah Mur (E) |
| KEN | Kenya | Sejak Zaman 9, menukar barang di Pasar tidak dipungut biaya | Moran Maasai (INF 5–7) | Mekatilili wa Menza (K7) | Thimlich Ohinga (5) | Kain Shuka (M) |
| UGA | Uganda | Kapal angkut memuat dua kali lebih banyak dan 10% lebih cepat | Armada Kano Buganda (NAV 6–7) | Kabalega (K7) | Bigo bya Mugenyi (4) | Kain Kulit Kayu (E) |
| RWA | Rwanda | Sejak Zaman 9, pasukanmu selalu tersuplai di mana pun | Intore (INF 5–7) | Ndabaga (K6) | Istana Raja Nyanza (7) | Keranjang Agaseke (E) |
| BDI | Burundi | Pasukan di sekitar Balai Kota menyerang 15% lebih cepat | Penabuh Kerajaan (SUP 5–7) | Mwezi IV Gisabo (K7) | Suaka Genderang Gishora (7) | Inanga (B) |
| TZA | Tanzania | Tiap kawasan hutan utuh di wilayahmu memberi 12 Kekayaan per menit, sampai 60 | Prajurit Hehe (INF 7) | Mkwawa (K7) | Kilwa Kisiwani (4) | Tanzanit (E8) |
| SSD | Sudan Selatan | Peternakan menghasilkan 25% lebih banyak Pangan | Penggembala Tombak Dinka (ACV 5–7) | Ratu Abudok (D5) | Fashoda (5) | Sapi Tanduk Panjang (P) |

### B.11 Afrika Tengah (`central_africa`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| TCD | Chad | Armor kavaleri bertambah 2. Dermaga menghasilkan 10% lebih banyak Pangan | Kavaleri Kanem (CAV 4) | Dunama Dabbalemi (K4) | Reruntuhan Ouara (5) | Spirulina Dihé (P) |
| CMR | Kamerun | Riset sipil 15% lebih murah | Prajurit Bamum (INF 6–7) | Sultan Njoya (C8) | Istana Foumban (8) | Kain Ndop (B) |
| CAF | Republik Afrika Tengah | Kota yang diserang memanggil 3 milisi gratis, paling sering tiap 3 menit | Pejuang Kongo-Wara (INF 8) | Karnou (D8) | Megalit Bouar (2) | Seni Sayap Kupu-Kupu (B) |
| COG | Republik Kongo | Rute dagang laut dari dermaga di dekat sungai menghasilkan 15% lebih banyak Kekayaan | Prajurit Loango (INF 5–6) | Makoko Iloo I (D7) | Istana Raja Mbé (7) | Setelan Sapeur (B8) |
| COD | Republik Demokratik Kongo | Bangunan Zaman 9 dan 10 memakai 25% lebih sedikit Mineral | Prajurit Luba (INF 5–6) | Shyaam aMbul aNgoong (P5) | Nsheng (5) | Kain Kuba (B9) |
| GAB | Gabon | Hasil Kayu naik 15% mulai Zaman 5 | Prajurit Fang (INF 6–7) | Wongo (K8) | Petroglif Lopé-Okanda (3) | Kayu Okoumé (E) |
| GNQ | Guinea Khatulistiwa | Anjungan Lepas Pantai 30% lebih murah | Prajurit Bubi (ACV 6–7) | Malabo Löpèlo (D8) | Riaba (6) | Lonceng Kayu Elëbó (B) |
| STP | Sao Tome dan Principe | Tiap naik zaman, seluruh peta terlihat selama 10 detik | Pejuang Angolar (INF 5–6) | Rei Amador (K5) | Roça Sundy (8) | Teater Tchiloli (B) |
| AGO | Angola | Di wilayah sendiri, pasukan yang tidak bertempur pulih 0,5% HP per detik | Prajurit Ndongo (INF 5) | Ratu Nzinga (K5) | Mbanza Kongo (5) | Gambar Pasir Sona (I) |

### B.12 Afrika bagian selatan (`southern_africa`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| ZMB | Zambia | Pembangkit Air menghasilkan 30% lebih banyak Energi | Tongkang Nalikwanda (NAV 6–8) | Lewanika (D7) | Situs Kalambo (1) | Tembaga Copperbelt (E) |
| MWI | Malawi | Ikan di perairan dangkal tidak pernah habis | Prajurit Maravi (INF 5) | John Chilembwe (K8) | Seni Batu Chongoni (1) | Ikan Chambo (P) |
| MOZ | Mozambik | Tiap rute laut yang aktif menambah Kekayaan 3%, sampai 15% | Prajurit Gaza-Nguni (INF 7) | Ngungunyane (K7) | Pulau Mozambik (5) | Timbila (B) |
| ZWE | Zimbabwe | Tembok 40% lebih murah dan HP-nya 15% lebih besar | Prajurit Rozvi (INF 5) | Changamire Dombo (K5) | Zimbabwe Raya (4) | Mbira (B) |
| BWA | Botswana | Barang langka memberi 30% lebih banyak Kekayaan | Resimen Mophato (INF 6–7) | Khama III (D7) | Palapye Lama (7) | Berlian Jwaneng (E9) |
| NAM | Namibia | Di gurun, pasukan pulih perlahan dan tidak terkena atrisi | Penunggang Witbooi (CAV 7) | Hendrik Witbooi (K7) | Twyfelfontein (1) | Welwitschia (P) |
| ZAF | Afrika Selatan | Tambang bertahan 50% lebih lama sebelum habis | Amabutho Zulu (INF 6–7) | Shaka (K6) | Mapungubwe (4) | Emas Witwatersrand (E7) |
| LSO | Lesotho | Garnisun di kota pegunungan tetap pulih walau kotanya sedang diserang | Penunggang Basotho (CAV 7) | Moshoeshoe I (D7) | Thaba Bosiu (7) | Selimut Basotho (M7) |
| SWZ | Eswatini | Tambang pertama gratis. Hasil Mineral naik 25% sampai Zaman 3 | Emabutfo (INF 6–7) | Labotsibeni Mdluli (D7) | Tambang Ngwenya (1) | Kain Emahiya (B) |

### B.13 Samudra Hindia (`indian_ocean`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| MDG | Madagaskar | Semua objek khas memberi efek dua kali lipat | Menalamba (INF 7) | Andrianampoinimerina (K6) | Rova Antananarivo (7) | Vanila Sava (E) |
| COM | Komoro | Separuh efek objek khas sekutu juga berlaku untukmu | Perahu Ngalawa (NAV 5–7) | Djoumbé Fatima (D7) | Benteng Mutsamudu (6) | Ylang-Ylang (E) |
| SYC | Seychelles | Kapal dagang tidak bisa diserang di luar wilayah musuh, selama kapal perangmu tidak menyerang lebih dulu | Goélette Mahé (NAV 6–7) | Lazare Picault (J6) | Menara Jam Victoria (7) | Coco de Mer (E) |
| MUS | Mauritius | Ibu kota boleh punya dua spesialisasi sekaligus | Fregat Grand Port (NAV 6) | Lislet Geoffroy (C6) | Menara Martello (7) | Perangko Post Office (E7) |

### B.14 Mediterania (`mediterranean`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| ITA | Italia | Jalan otomatis antarkota: unit 10% lebih cepat di jalan | Legiun Romawi (INF 3) | Leonardo da Vinci (C5) | Koloseum (3) | Beton Romawi (T3) |
| SMR | San Marino | Hanya boleh punya satu kota. Sebagai gantinya, semua hasil naik 5% mulai Zaman 5, lalu 15% mulai Zaman 7 dan 30% mulai Zaman 9, dan kotanya dua kali lebih lama direbut | Korps Busur Silang (RNG 4–5) | Antonio Onofri (D6) | Tiga Menara Titano (4) | Statuta 1600 (I5) |
| VAT | Vatikan | Hanya boleh punya satu kota. Sebagai gantinya, semua hasil naik 5% mulai Zaman 5, lalu 15% mulai Zaman 7 dan 30% mulai Zaman 9, dan pengaruhnya dua kali lipat | Garda Swiss (INF 5) | Kaspar Röist (K5) | Perpustakaan Apostolik (5) | Radio Vatikan (B8) |
| GRC | Yunani | Hasil Pengetahuan naik 15%. Armor antikavaleri bertambah 1 | Hoplite Athena (ACV 3) | Perikles (D3) | Parthenon (3) | Mekanisme Antikythera (I3) |
| CYP | Siprus | Mulai dengan tambahan 300 Mineral. Unit Zaman 2 dan 3 10% lebih murah | Kapal Kyrenia (NAV 3) | Zeno dari Kition (C3) | Khirokitia (1) | Ingot Tembaga (E) |
| MLT | Malta | Benteng di dekat air punya HP 30% lebih besar. Rumah Sakit menyembuhkan dua kali lebih cepat | Dejma (INF 5) | Jean de Valette (K5) | Kuil Ġgantija (1) | Perahu Luzzu (P) |
| ESP | Spanyol | Hadiah menjelajahi peta dua kali lipat | Tercio (ACV 5) | El Cid (K4) | Alhambra (4) | Real de a Ocho (E5) |
| AND | Andorra | Pemain yang berperang denganmu kehilangan 20% pemasukan Kekayaan selama perang | Sometent (INF 4–7) | Guillem d'Areny-Plandolit (D7) | Casa de la Vall (5) | Besi Tempa Rossell (M7) |
| PRT | Portugal | Kapal pengintai melihat 40% lebih jauh. Pos Dagang bisa dibangun di pantai yang belum dimiliki siapa pun | Caravela Redonda (NAV 5) | Pedro Nunes (C5) | Menara Belém (5) | Ubin Azulejo (B5) |
| MCO | Monako | Karavan dan kapal dagang asing yang singgah memberimu 30% lebih banyak Kekayaan | Carabinier Monako (RNG 7–9) | François Grimaldi (J4) | Museum Oseanografi (7) | Kapal Riset Princesse Alice (I7) |

### B.15 Eropa Barat dan Tengah (`western_europe`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| FRA | Prancis | Benteng punya HP 20% lebih besar dan 15% lebih murah | Garda Tua (RNG 6) | Vauban (P5) | Menara Eiffel (7) | Meter Standar (I6) |
| GBR | Britania Raya | Pabrik terbuka sejak Zaman 6. Kapal perang dilatih 15% lebih cepat | Pemanah Cheshire (RNG 4–5) | Ada Lovelace (C7) | Stonehenge (2) | Mesin Uap Watt (T6) |
| IRL | Irlandia | Peternakan menghasilkan 15% lebih banyak Pangan. Pusat Data 15% lebih murah | Gallowglass (INF 4–5) | Gráinne Ní Mháille (J5) | Newgrange (1) | Harpa Gaelik (B) |
| NLD | Belanda | Perairan dangkal bisa dikeringkan menjadi daratan dengan Polder | Geuzen Laut (NAV 5) | Jan Leeghwater (P5) | Kincir Angin Kinderdijk (6) | Tulip (E5) |
| BEL | Belgia | Tiap kota lain dalam jarak 30 petak menambah Kekayaan 4%, sampai 20% | Milisi Goedendag (ACV 4) | Gerardus Mercator (C5) | Menara Lonceng Brugge (4) | Saksofon (B7) |
| LUX | Luksemburg | Kekayaan yang tersimpan berbunga 2% per menit, paling banyak 60 | Penjaga Kasemat (RNG 5–6) | Jean si Buta (K4) | Kasemat Bock (6) | Baja Minett (M7) |
| DEU | Jerman | Kendaraan punya HP 8% lebih besar. Riset Zaman 7 dan 8 20% lebih murah | Landsknecht (ACV 5) | Gottfried Leibniz (C5) | Gerbang Brandenburg (6) | Mesin cetak Gutenberg (I5) |
| AUT | Austria | Tiap aliansi menambah semua hasil 5%, sampai 10% | Kaiserjäger (RNG 7) | Maria Theresia (D6) | Istana Schönbrunn (6) | Partitur Wina (B6) |
| CHE | Swiss | Perang denganmu harus diumumkan 90 detik sebelumnya. Kamu pun harus mengumumkannya lebih dulu | Reisläufer (ACV 4–5) | Guillaume-Henri Dufour (K7) | Terowongan Gotthard (7) | Jam mekanik (T5) |
| LIE | Liechtenstein | Regu berisi minimal 8 prajurit yang pulang bertempur tanpa korban membawa satu infanteri gratis | Kontingen Delapan Puluh (RNG 7) | Johann I Josef (K6) | Kastel Vaduz (4) | Gigi porselen (E8) |

### B.16 Nordik dan Baltik (`nordic_baltic`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| SWE | Swedia | Serangan pertama infanteri 25% lebih kuat | Karoliner (INF 5–6) | Gustav II Adolf (K5) | Ales Stenar (4) | Dinamit Nobel (M7) |
| NOR | Norwegia | 10% hasil Energi masuk dana abadi. Tiap menit dana itu memberi Kekayaan 3% dari isinya | Kapal Panjang (NAV 4) | Roald Amundsen (J7) | Bryggen Bergen (4) | Ikan kering Lofoten (P4) |
| DNK | Denmark | Ladang Angin terbuka sejak Zaman 7 dan menghasilkan 25% lebih banyak Energi | Huskarl (INF 4) | Harald Blåtand (D4) | Benteng Cincin Trelleborg (4) | Turbin angin (T9) |
| FIN | Finlandia | Pasukan tidak terkena atrisi di salju, dan tidak terlihat di hutan bersalju sampai menyerang atau didekati | Pasukan Ski Sissi (RNG 8) | Elias Lönnrot (C7) | Suomenlinna (6) | Sauna (M) |
| ISL | Islandia | Pembangkit Panas Bumi pertama gratis. Pusat Data memakai 30% lebih sedikit Energi | Knarr (NAV 4) | Leif Erikson (J4) | Althing Þingvellir (4) | Panas bumi (T8) |
| EST | Estonia | Serangan siber 30% kurang berpengaruh padamu. Sejak Zaman 9, bangunan sipil 20% lebih murah | Pelaut Ösel (NAV 4) | Lembitu (K4) | Tembok Kota Tallinn (4) | e-Residency (T9) |
| LVA | Latvia | Pasukan jarak jauh di Parit menyerang 15% lebih kuat | Penembak Latvia (RNG 8) | Namejs (K4) | Rumah Kepala Hitam (4) | Lemari Dainas (B7) |
| LTU | Lituania | Wilayah tiap kota menjangkau 15% lebih jauh | Leičiai (CAV 4) | Vytautas Agung (K5) | Kastel Trakai (5) | Ambar Baltik (E) |

### B.17 Eropa Timur (`eastern_europe`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| RUS | Rusia | Atrisi pasukan musuh di salju wilayahmu 60% lebih besar | Streltsy (RNG 5) | Peter Agung (P6) | Istana Musim Dingin (6) | Sputnik (T8) |
| UKR | Ukraina | Ladang di padang rumput menghasilkan 25% lebih banyak Pangan | Cossack Zaporizhia (CAV 5) | Taras Shevchenko (C7) | Gerbang Emas Kyiv (4) | Gandum chernozem (P) |
| BLR | Belarus | Rawa tidak memperlambat pasukanmu. Musuh di rawa wilayahmu 20% lebih lambat | Druzhina Polotsk (INF 4) | Francysk Skaryna (C5) | Kastel Mir (5) | Anyaman jerami (B) |
| POL | Polandia | Serangan pertama kavaleri di padang rumput 30% lebih kuat | Hussar Bersayap (CAV 5) | Nicolaus Copernicus (C5) | Tambang Garam Wieliczka (4) | Bomba kriptologi (T8) |
| CZE | Ceko | Minimal 6 mesin kepung atau kendaraan bisa membentuk benteng gerobak yang melindungi pasukan di dalamnya | Kereta Perang Hussite (SGE 5) | Jan Žižka (K5) | Jam Astronomi Praha (5) | Naskah R.U.R. (T8) |
| SVK | Slowakia | Pasukan payung dari Pangkalan Udara 30% lebih murah | Zbojník (INF 5–6) | Juraj Jánošík (J6) | Kastel Spiš (4) | Parasut Banič (M8) |
| HUN | Hungaria | Pasukan Zaman 4 sampai 6 dilatih 15% lebih cepat | Pasukan Hitam (INF 5) | Matthias Corvinus (D5) | Kastel Buda (5) | Paprika Szeged (P6) |
| ROU | Rumania | Bangunan ekonomimu yang dihancurkan musuh melukai pasukan musuh di sekitarnya | Prajurit Falx Dacia (INF 3) | Decebalus (K3) | Kastel Corvin (5) | Pena tinta Poenaru (I7) |
| MDA | Moldova | 60% barang yang tersimpan aman dari jarahan | Călăraș (CAV 5–6) | Stefan Agung (K5) | Benteng Soroca (5) | Gudang Mileștii Mici (E8) |

### B.18 Balkan (`balkan`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| BGR | Bulgaria | Perkebunan 30% lebih murah dan menghasilkan 10% lebih banyak Kekayaan | Bagatur (CAV 4) | Simeon Agung (K4) | Benteng Tsarevets (4) | Minyak mawar (E6) |
| SRB | Serbia | Serangan pasukan di sekitar Balai Kota sendiri 12% lebih kuat | Hajduk (RNG 5–6) | Mihajlo Pupin (C7) | Benteng Golubac (4) | Rasberi Arilje (P8) |
| HRV | Kroasia | Tembok di dekat air 30% lebih murah. Serangan kapal kecil 10% lebih kuat | Uskok Senj (NAV 5) | Faust Vrančić (C5) | Tembok Dubrovnik (4) | Dasi cravat (E5) |
| SVN | Slovenia | Mesin kepung menembak 1 petak lebih jauh | Ksatria Celje (CAV 4–5) | Jurij Vega (C6) | Kastel Predjama (5) | Kuda Lipizzan (M5) |
| BIH | Bosnia dan Herzegovina | Jembatan 40% lebih murah dan HP-nya 60% lebih besar | Kapetan Perbatasan (CAV 5–6) | Husein Gradaščević (K7) | Jembatan Tua Mostar (5) | Stećak (B) |
| MNE | Montenegro | Di dekat pegunungan wilayahmu, pekerja bertempur sekuat infanteri | Perjanik (INF 6–7) | Marko Miljanov (K7) | Tembok Kotor (5) | Topi kapa (B) |
| MKD | Makedonia Utara | Menara dan pengintai melihat 25% lebih jauh | Komita Ilinden (RNG 7) | Nikola Karev (D7) | Observatorium Kokino (2) | Mutiara Ohrid (E8) |
| ALB | Albania | Bunker 40% lebih murah | Stradiot (CAV 5) | Skanderbeg (K5) | Kastel Krujë (5) | Bunker jamur (M9) |

### B.19 Mesoamerika (`mesoamerica`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| MEX | Meksiko | Ladang bisa dibangun di atas danau; ladang danau +15% pangan | Ocelotl (INF 5) | Nezahualcoyotl (P5) | Piramida Matahari Teotihuacan (3) | Obsidian Pachuca (M) |
| GTM | Guatemala | Tiap Landmark dan Balai Budaya menambah Pengetahuan 5%, sampai 20% | Prajurit K'iche' (INF 5) | Tecun Uman (K5) | Tikal (4) | Bulu quetzal (E) |
| BLZ | Belize | Kapal musuh di perairan dangkal wilayahmu terkena atrisi | Perahu Baymen (NAV 6) | Thomas Vincent Ramos (D8) | Caracol (4) | Kayu logwood (E5) |
| HND | Honduras | Tiap kota netral yang bergabung membawa 3 prajurit gratis | Pejuang Lenca (INF 5) | Lempira (K5) | Copán (4) | Tembikar Lenca (B) |
| SLV | El Salvador | Ladang di dekat pegunungan menghasilkan 20% lebih banyak Pangan | Prajurit Pipil (INF 5) | Anastasio Aquino (K7) | Joya de Cerén (4) | Indigo añil (E) |
| NIC | Nikaragua | Kapal kecil bisa diseret melewati daratan sempit sampai 8 petak | Pejuang Miskito (NAV 5–6) | Rubén Darío (C7) | Petroglif Ometepe (3) | Hamaka Masaya (E) |
| CRI | Kosta Rika | Barak terkunci sampai Zaman 4. Sebagai gantinya, Pengetahuan naik 20% dan kota yang diserang mendapat 4 milisi gratis | Relawan 1856 (RNG 7) | Juan Santamaría (K7) | Bola Batu Diquís (4) | Gerobak carreta (E7) |
| PAN | Panama | Bisa menggali Kanal antarperairan. Kapal dagang asing yang melewatinya membayar tol 10% dari nilai muatannya | Cimarrón Bayano (INF 5) | Urracá (K5) | Terusan Panama (8) | Mola Guna (B7) |

### B.20 Karibia (`caribbean`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| CUB | Kuba | Medis 25% lebih murah dan menyembuhkan 30% lebih cepat | Mambí (CAV 7) | José Martí (C7) | Benteng El Morro (5) | Mobil klasik almendrón (B8) |
| DOM | Republik Dominika | Benteng pertama gratis | Pejuang Trinitaria (RNG 7) | Enriquillo (K5) | Benteng Ozama (5) | Larimar (E) |
| HTI | Haiti | Setelah kehilangan kota, serangan semua pasukan naik 20% selama 2 menit | Armée Indigène (RNG 6) | Toussaint Louverture (K6) | Citadelle Laferrière (6) | Ukiran drum besi (B8) |
| JAM | Jamaika | Serangan pertama dari dalam hutan 40% lebih kuat | Maroon Windward (INF 6) | Nanny dari Maroon (K6) | Port Royal (5) | Sound system (B8) |
| BHS | Bahama | Kapal perang menjarah dua kali lebih banyak dari kapal dagang | Sloop Bahama (NAV 6) | Pompey dari Exuma (D7) | Fort Charlotte (6) | Kostum Junkanoo (B) |
| BRB | Barbados | Sejak Zaman 7, tiap Perkebunan juga memberi 8 Energi per menit | Barbados Landship (SUP 7–8) | Bussa (K6) | Kincir Morgan Lewis (6) | Gula muscovado (E) |
| TTO | Trinidad dan Tobago | Kendaraan 12% lebih cepat. Anjungan Lepas Pantai menghasilkan 15% lebih banyak Energi | Petarung Kalinda (INF 6–7) | Hyarima (K5) | Danau Aspal La Brea (7) | Steelpan (B8) |
| ATG | Antigua dan Barbuda | Dermaga memperbaiki kapal dua kali lebih cepat, dan HP kapal 5% lebih besar | Garnisun Shirley Heights (RNG 6) | Prince Klaas (K6) | Nelson's Dockyard (6) | Nanas hitam Antigua (P) |
| DMA | Dominika | Sejak Zaman 7, tiap kota di tepi sungai memberi 60 Energi per menit | Perahu Perang Kalinago (NAV 4–6) | Jacko (K6) | Benteng Shirley (6) | Anyaman larouma (E) |
| GRD | Grenada | Kapal Zaman 4 sampai 7 memakai 25% lebih sedikit Kayu | Pejuang Belvidere (RNG 6) | Julien Fédon (K6) | Fort Frederick (6) | Perahu Carriacou (E7) |
| KNA | Saint Kitts dan Nevis | Benteng di dekat pegunungan menembak 2 petak lebih jauh | Artileri Brimstone (SGE 6) | Tegremante (K5) | Benteng Brimstone Hill (6) | Kereta gula (E8) |
| LCA | Saint Lucia | Pasukan di sekitar Balai Kota pulih 50% lebih cepat | Pejuang Brigand (RNG 6) | Flore Bois Gaillard (K6) | Pigeon Island (6) | Mandi belerang Soufrière (M) |
| VCT | Saint Vincent dan Grenadine | Tiap naik zaman, hasil Ladang bertambah 2% untuk seterusnya | Garifuna (INF 6) | Joseph Chatoyer (K6) | Kebun Raya Kingstown (6) | Tepung arrowroot (P) |

### B.21 Andes dan Amerika Selatan (`andes_southcone`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| COL | Kolombia | Barang langka memberi Kekayaan dua kali lipat | Güecha (INF 5) | Policarpa Salavarrieta (J6) | Ciudad Perdida (4) | Zamrud Muzo (E) |
| VEN | Venezuela | Deposit minyak bertahan dua kali lebih lama | Llanero (CAV 6) | Simón Bolívar (K6) | Kota Tanah Liat Coro (5) | Minyak Maracaibo (T8) |
| GUY | Guyana | Sampai Zaman 5, sasaran pasukan jarak jauh terkena racun dan kehilangan 6% HP dalam 6 detik | Pejuang Berbice (INF 6) | Kofi dari Berbice (K6) | Umana Yana (9) | Curare Makushi (M) |
| SUR | Suriname | Sejak Zaman 4, boleh memilih satu bangunan khas dari budaya lain | Gerilyawan Saamaka (INF 6) | Boni (K6) | Kota Kayu Paramaribo (6) | Kain pangi (B) |
| ECU | Ekuador | Tiap kawasan hutan utuh di wilayahmu memberi 8 Pengetahuan per menit, sampai 40 | Prajurit Cañari (ACV 5) | Manuela Sáenz (J7) | Ingapirca (5) | Topi toquilla (E) |
| PER | Peru | Ladang bisa dibangun di pegunungan dengan hasil penuh | Chasqui (SUP 5) | Pachacuti (P5) | Machu Picchu (5) | Quipu (I) |
| BOL | Bolivia | Kendaraan dan unit otonom memakai 20% lebih sedikit Energi | Colorados (RNG 7) | Juana Azurduy (K6) | Tiwanaku (4) | Litium Uyuni (T9) |
| CHL | Chile | Kapal nelayan membawa 20% lebih banyak Pangan. Dermaga 20% lebih murah | Weichafe Mapuche (ACV 5–7) | Lautaro (K5) | Moai Rapa Nui (4) | Teleskop Atacama (I9) |
| ARG | Argentina | Tiap Peternakan juga memberi 8 Kekayaan per menit | Gaucho (CAV 6–7) | José de San Martín (K6) | Cueva de las Manos (1) | Boleadoras (M) |
| URY | Uruguay | Pasukan bertahan 60 detik lebih lama tanpa suplai | Blandengue (CAV 6) | José Artigas (K6) | Pabrik Fray Bentos (7) | Tambor candombe (B) |
| PRY | Paraguay | Benteng di tepi sungai menutup jalur kapal musuh dengan rantai | Milisi Mbororé (RNG 5) | José Félix Estigarribia (K8) | Reruntuhan Trinidad (6) | Tereré (P) |
| BRA | Brasil | Hutan tidak memperlambat pasukan dan tumbuh kembali dua kali lebih cepat | Capoeirista (INF 6) | Alberto Santos-Dumont (C7) | Teatro Amazonas (7) | Karet Amazon (E7) |

### B.22 Amerika Utara (`north_america`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| USA | Amerika Serikat | Sejak zaman 4, tiap naik zaman mendapat 1 pekerja gratis; riset zaman 10 −15% biaya | Milisi Siaga (RNG 6) | Harriet Tubman (J7) | Patung Liberty (7) | Transistor (T8) |
| CAN | Kanada | Pos Dagang bisa dibangun di tanah yang belum dimiliki siapa pun. Tiap pos memberi 15 Kekayaan per menit, paling banyak 5 pos | Voyageur (NAV 5–7) | Frederick Banting (C8) | Citadelle Québec (7) | Sirup mapel (P) |

### B.23 Oseania (`oceania`)

| Kode | Bangsa | Kekuatan utama | Unit unik | Tokoh | Landmark | Objek khas |
|---|---|---|---|---|---|---|
| AUS | Australia | Tambang di gurun menghasilkan 25% lebih banyak Mineral | Light Horse (CAV 7–8) | John Monash (K8) | Budj Bim (1) | Wol merino (E6) |
| NZL | Selandia Baru | Benteng menerima 35% lebih sedikit kerusakan dari mesin kepung | Toa Māori (INF 5–7) | Ernest Rutherford (C8) | Pā Ruapekapeka (7) | Perahu jet (T8) |
| PNG | Papua Nugini | Tiap kota memilih satu bonus tambahan 5%: Pangan, bahan baku, atau niaga dan ilmu | Prajurit Huli (RNG 5–7) | Boe Vagi (D7) | Kebun Purba Kuk (1) | Kapal lakatoi (E) |
| FJI | Fiji | Pasukan yang baru mendarat menyerang 20% lebih kuat selama 20 detik | Bati (INF 5–7) | Ratu Seru Cakobau (D7) | Levuka (7) | Kapal drua (M) |
| SLB | Kepulauan Solomon | Kapal perang sampai Zaman 6 tidak terlihat sebelum berjarak 3 petak | Tomoko (NAV 5–7) | Monilaws Soga (D7) | Benteng Nusa Roviana (5) | Uang bulu tevau (E) |
| VUT | Vanuatu | Membangun ulang bangunan yang hancur 40% lebih murah dan lebih cepat | Pejuang Malakula (INF 4–6) | Roi Mata (D5) | Domain Roi Mata (5) | Gading babi lingkar (E) |
| WSM | Samoa | Kebijakan nasional bisa diganti tanpa menunggu | Pendekar Nifo'oti (INF 5–7) | Salamasina (D5) | Gundukan Pulemelei (4) | Tikar 'ie sāmoa (B) |
| TON | Tonga | Tiap pulau yang kamu rebut atau dimiliki sekutu memberi 20 Kekayaan per menit, sampai 100 | Kalia (NAV 5–6) | George Tupou I (D7) | Ha'amonga 'a Maui (4) | Kain ngatu (B) |
| KIR | Kiribati | Semua hasil naik 10% selama 60 detik pertama tiap zaman | Prajurit Te Otanga (ACV 5–7) | Tem Binoka (D7) | Maneaba (5) | Pedang gigi hiu (M) |
| MHL | Kepulauan Marshall | Semua pulau terlihat sejak awal. Kapal 15% lebih cepat di laut dalam | Walap (NAV 3–6) | Kabua Agung (D7) | Kampung Laura (3) | Peta tongkat (I) |
| FSM | Federasi Mikronesia | Kekayaan yang tersimpan tidak bisa dijarah | Perahu Waa (NAV 3–6) | Isokelekel (K5) | Nan Madol (4) | Uang batu Rai (E) |
| PLW | Palau | Ikan di wilayahmu pulih dua kali lebih cepat | Kabekl (NAV 5–6) | Pangeran Lee Boo (J6) | Monolit Badrulchau (3) | Manik udoud (E) |
| NRU | Nauru | Hasil Mineral naik 40% sampai Zaman 5 | Pemburu Fregat (SUP 3–6) | Timothy Detudamo (D8) | Kantilever Fosfat (8) | Fosfat (P7) |
| TUV | Tuvalu | Kota yang jatuh tetap memberi Pengetahuan dan Komputasi selama 5 menit | Kano Paopao (NAV 3–6) | Telematua (J4) | Lubang Bor Funafuti (7) | Domain .tv (T9) |

### B.24 Isi tambahan bangsa tingkat menengah

Tingkat menengah menambah variasi, bukan kekuatan (`BGS-3`). Tiap bangsa di tabel ini mendapat satu bonus, dua unit, satu tokoh, satu bangunan pengganti, dan garis sejarah untuk sepuluh zaman.

| Kode | Bonus tambahan | Unit | Tokoh | Bangunan | Garis sejarah, zaman 1 sampai 10 |
|---|---|---|---|---|---|
| MYS | Perkebunan menghasilkan 6% lebih banyak Kekayaan | Lancaran Melaka (NAV 5); Askar Melayu (RNG 8) | Yap Ah Loy (P7) | Pasar Malam (pengganti Pasar) | Pemburu Lenggong · Pembuat Gerabah Gua Cha · Lembah Bujang · Kedah Tua dan Langkasuka · Kesultanan Melaka · Kesultanan Johor-Riau · Negeri-Negeri Melayu · Kemerdekaan Malaya · Malaysia · Malaysia |
| PHL | Bayanihan: Rumah dan Ladang dibangun 20% lebih cepat | Maharlika (INF 4–5); Katipunero (INF 7) | José Rizal (C7) | Bahay na Bato (pengganti Rumah) | Manusia Gua Tabon · Pelaut Austronesia · Pembuat Guci Kalanay · Tondo dan Butuan · Barangay, Sulu, dan Awal Spanyol · Masa Galeon Manila · Revolusi Filipina · Persemakmuran dan Kemerdekaan · Filipina · Filipina |
| VNM | Menara, Tembok, Parit, dan Bunker dibangun 20% lebih cepat | Mông Đồng (NAV 4); Gajah Perang Tây Sơn (CAV 6) | Nguyễn Huệ (K6) | Đê Sungai Merah (pengganti Waduk) | Budaya Hòa Bình · Phùng Nguyên dan Đồng Đậu · Đông Sơn, Âu Lạc, Kekuasaan Tiongkok · Đại Việt Masa Lý dan Trần · Dinasti Lê · Lê Akhir, Tây Sơn, dan Nguyễn · Nguyễn dan Penjajahan Prancis · Perjuangan Kemerdekaan · Penyatuan dan Đổi Mới · Vietnam |
| CHN | Tembok dan Menara 15% lebih murah | Kereta Perang Shang (CAV 2); Lóuchuán (NAV 3–4) | Shen Kuo (C4) | Aula Ujian Kekaisaran (pengganti Universitas) | Kebudayaan Yangshao · Shang dan Zhou Awal · Zhou, Qin, dan Han · Tang, Song, dan Yuan · Dinasti Ming · Dinasti Qing · Qing Akhir · Republik dan Republik Rakyat · Reformasi dan Keterbukaan · Tiongkok |
| KOR | Kapal punya HP 5% lebih besar | Geobukseon (NAV 5); Pemanah Pyeonjeon (RNG 4–5) | Ratu Seondeok (P4) | Cheomseongdae (pengganti Universitas) | Budaya Jeulmun · Mumun dan Gojoseon · Gojoseon dan Tiga Kerajaan · Tiga Kerajaan, Silla, dan Goryeo · Joseon Awal · Joseon Akhir · Joseon dan Kekaisaran Korea · Masa Jepang dan Republik Korea · Republik Korea · Korea Selatan |
| IND | Pengaruh kotamu 8% lebih besar | Gajah Perang Maurya (CAV 3); Pasukan Roket Mysore (SGE 6) | Aryabhata (C4) | Karkhana (pengganti Pasar) | Pelukis Gua Bhimbetka · Harappa di Dholavira · Kekaisaran Maurya · Gupta dan Chola · Vijayanagara dan Mughal · Maratha dan Mysore · Kebangkitan Nasional · Kemerdekaan India · India · India |
| IRN | Unit dagang 15% lebih murah | Aswaran Sasania (CAV 3–4); Jazayerchi (RNG 6) | Omar Khayyam (C4) | Karvansara (pengganti Pasar) | Ganj Dareh · Elam · Akhemeniyah, Parthia, dan Sasania · Buwaihiyah dan Seljuk · Safawi · Afshar dan Zand · Qajar · Iran Abad ke-20 · Iran · Iran |
| TUR | Mesin kepung dibuat 10% lebih cepat | Kereta Perang Het (CAV 2); Akıncı (CAV 4–5) | Piri Reis (J5) | Tophane (pengganti Bengkel Pengepungan) | Pembangun Göbekli Tepe · Kerajaan Het · Frigia dan Lidia · Kesultanan Seljuk Rum · Kesultanan Utsmaniyah · Masa Tulip Utsmaniyah · Pembaruan Utsmaniyah · Republik Turki · Turki · Türkiye |
| ETH | Perkebunan menghasilkan 8% lebih banyak Kekayaan | Penunggang Oromo (CAV 6–7); Penembak Adwa (RNG 7) | Mentewab (D6) | Fasil Ghebbi (pengganti Benteng) | Manusia awal Omo Kibish · Penggembala Dataran Tinggi · D’mt dan Aksum · Zagwe · Dinasti Solomon · Gondar · Kekaisaran Menelik II · Kekaisaran Etiopia · Etiopia · Etiopia |
| AGO | Infanteri dilatih 6% lebih cepat | Pemanah Mbanza Kongo (RNG 4–5); Penunggang Kwanyama (CAV 7) | Ekuikui II (D7) | Ombala Bailundo (pengganti Balai Budaya) | Pemburu Zaman Batu · Pemburu-Peramu San · Petani Bantu Awal · Pandai Besi dan Awal Kongo · Kongo, Ndongo, dan Matamba · Matamba dan Lunda · Bailundo dan Kwanyama · Angola Masa Portugis · Angola Merdeka · Angola |
| ZAF | Tambang menghasilkan 5% lebih banyak Mineral | Pejuang Khoikhoi (INF 5); Marmon-Herrington (CAV 8) | Sol Plaatje (D7) | Teras Bokoni (pengganti Peternakan) | Gua Blombos · Pelukis San Drakensberg · Petani Lydenburg · Mapungubwe · Bokoni · Kerajaan Zulu · Demam Emas Witwatersrand · Perjuangan Melawan Apartheid · Menuju Bangsa Pelangi · Afrika Selatan |
| MDG | Ladang menghasilkan 4% lebih banyak Pangan | Lakana Vezo (NAV 4–6); Foloalindahy (RNG 7) | Ranavalona III (D7) | Vavahady (pengganti Tembok) | Pemburu Purba · Pengumpul Lakaton’i Anja · Pelaut Austronesia · Bandar Mahilaka · Kerajaan Sakalava · Kerajaan Imerina · Kerajaan Madagaskar · Kemerdekaan Madagaskar · Madagaskar · Madagaskar |
| GRC | Kapal bergerak 6% lebih cepat | Trieres (NAV 3); Evzones (RNG 7) | Laskarina Bouboulina (K7) | Teater Epidauros (pengganti Balai Budaya) | Gua Franchthi · Minoa dan Mykenai · Yunani Klasik dan Helenistik · Bizantium · Kreta Venesia · Pencerahan Yunani · Kerajaan Yunani · Yunani Abad ke-20 · Yunani · Yunani |
| ESP | Kapal melihat 2 petak lebih jauh | Jinete (CAV 4–5); Guerrillero (RNG 6) | Juan Sebastián Elcano (J5) | Acequia (pengganti Waduk) | Pelukis Gua Altamira · Los Millares dan El Argar · Iberia dan Hispania · Al-Andalus, Kastila, dan Aragon · Monarki Habsburg · Monarki Bourbon · Spanyol Abad ke-19 · Dari Republik ke Demokrasi · Spanyol · Spanyol |
| FRA | Ladang menghasilkan 5% lebih banyak Pangan | Gendarme d'Ordonnance (CAV 5); Poilu (RNG 8) | Émilie du Châtelet (C6) | Grand Magasin (pengganti Pasar) | Pelukis Gua Lascaux · Zaman Perunggu Atlantik · Galia · Karoling dan Kapetia · Valois dan Bourbon · Pencerahan dan Revolusi · Kekaisaran Kedua dan Republik Ketiga · Dua Perang Dunia dan Republik Kelima · Prancis · Prancis |
| GBR | Kapal dagang menghasilkan 8% lebih banyak Kekayaan | Esseda Briton (CAV 3); Tank Mark I (SGE 8) | Boudica (K3) | Galangan Chatham (pengganti Dermaga) | Star Carr · Pembangun Stonehenge · Briton dan Britannia Romawi · Anglo-Saxon, Pikt, dan Norman · Tudor dan Stewart · Masa Georgia · Masa Victoria · Dua Perang Dunia · Britania Raya · Britania Raya |

## Lampiran C. Versi yang dipakai

Kunci versi ini di M0. Kolom "Diuji" berarti sudah di-build atau dijalankan bersama pada 25 Desember 2026.

| Alat atau crate | Versi | Diuji |
|---|---|---|
| Rust (edisi 2024, target `wasm32-unknown-unknown`) | 1.100.1 | ya |
| wgpu, fitur `std`, `wgsl`, `webgpu`, `webgl` | 31.0.1 | ya |
| wasm-bindgen dan wasm-bindgen-cli, harus sama persis | 0.2.131 | ya |
| binaryen (`wasm-opt`) | 134 | ya |
| serde, ron, postcard | 1.0.230, 0.12.3, 1.2.0 | ya |
| xxhash-rust, fitur `xxh3` | 0.8.21 | ya |
| ts-rs | 12.0.1 | ya |
| axum, tokio (server) | 0.8.9, 1.55.0 | ya |
| serde_json, getrandom (server) | 1.0.157, 0.4.4 | ya |
| tungstenite (alat uji server) | 0.29.0 | ya |
| proptest | 1.12.0 | belum |
| TypeScript, Vite | 7.1.2, 8.4.6 | belum |

Dua jebakan yang ditemukan saat menguji:

- `wasm-opt --all-features` menghasilkan file yang ditolak Chrome 159. Aktifkan fitur satu per satu; daftarnya ada di `AGENTS.md`.
- Format kanvas bawaan WebGPU dan WebGL2 berbeda ruang warnanya. Lihat `TEK-13`.

