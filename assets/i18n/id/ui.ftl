# Teks HUD dan menu. Kunci yang sama wajib ada di en/ui.ftl.
loading = Menyiapkan dunia…
stat-fps = Laju gambar
stat-fps-value = { $value } fps
stat-tick = Waktu tick
stat-tick-value = { $value } ms
stat-units = Unit
stat-gpu = GPU
language-switch = English
language-switch-label = Ganti bahasa ke Inggris
world-label = Peta permainan
gpu-restoring = Memulihkan tampilan…
error-title = Permainan tidak bisa ditampilkan
error-gpu = Browser ini tidak menyediakan WebGPU maupun WebGL2. Perbarui browser, atau aktifkan akselerasi grafis di pengaturannya, lalu muat ulang halaman.
error-start = Ada bagian permainan yang gagal dimuat. Periksa koneksi, lalu muat ulang halaman.

# Menu mulai
menu-tagline = Dari Zaman Batu sampai Zaman AI. Bangun kotamu, lalu rebut kota lawan.
menu-rivals = Lawan
menu-rivals-value = { $count } bot, tingkat Mudah
menu-from = Mulai dari
menu-to = Sampai
menu-kind = Jenis peta
kind-continent = Benua
kind-continent-about = Satu daratan dengan danau dan gunung
kind-islands = Kepulauan
kind-islands-about = Lawan hanya bisa dicapai dengan kapal
kind-great-river = Sungai Besar
kind-great-river-about = Sungai dalam membelah peta, ada penyeberangan
kind-delta = Delta dan Bakau
kind-delta-about = Banyak alur dangkal dan rawa
menu-map = Ukuran peta
map-small = Kecil
map-medium = Sedang
map-large = Besar
map-size = { $size } × { $size } petak
map-room = Muat { $count } pemain
menu-start = Mulai bermain

# Jeda dan akhir
pause-title = Dijeda
pause-hint = Perintah yang kamu beri sekarang dijalankan saat permainan dilanjutkan.
pause-resume = Lanjutkan
pause-resign = Menyerah
pause-leave = Keluar ke menu
pause-text-size = Ukuran teks
end-won = Kemenangan
end-won-about = Semua kota lawan sudah jatuh ke tanganmu.
end-lost = Kekalahan
end-lost-about = Kota terakhirmu sudah jatuh.
end-resigned-about = Kamu menyerah.
end-won-score = Waktu habis dan skormu paling tinggi.
end-lost-score = Waktu habis dan skor lawan lebih tinggi.
end-score = Skor pemain { $player }
end-duration = Lama pertandingan
end-age = Zaman terakhir
end-again = Main lagi
end-watch = Lihat peta

# Bilah atas
bar-income-about = Pemasukan { $value } per menit. Batas niaga { $cap } per menit.
bar-capped = Pemasukan ini sudah menyentuh batas niaga { $cap } per menit, jadi sebagian hasilnya terbuang. Pindahkan pekerja atau naik zaman.
bar-population = Pasukan
bar-population-about = { $count } dari { $cap } tempat pasukan terpakai. Bangun Rumah untuk menambah tempat. Pekerja tidak dihitung.
bar-workers = Pekerja
bar-workers-about = Kamu punya { $count } pekerja.
bar-score = Pemain { $player }, skor { $score }
bar-idle = Menganggur: { $count }
bar-idle-about = Pilih pekerja yang menganggur satu per satu.
bar-army = Semua tentara
bar-army-about = Pilih semua tentaramu.
bar-advancing = Menuju zaman berikutnya: { $percent }%
bar-pause = Jeda
bar-menu = Menu
bar-queue = Antre
bar-queue-about = Perintah berikutnya ditambahkan ke antrean, bukan menggantikan yang sedang berjalan.

# Pilihan
pick-none = Belum ada yang dipilih
pick-none-mouse = Klik unit atau bangunan. Seret untuk memilih beberapa unit sekaligus.
pick-none-touch = Ketuk unit atau bangunan. Tahan lalu seret untuk memilih beberapa unit.
pick-hp = Nyawa
pick-attack = Serangan
pick-armor = Armor
pick-range = Jangkauan
pick-staff = { $count } dari { $cap } pekerja
pick-load = Di dalam: { $count } dari { $cap }
pick-output = { $value } { $item } per menit
pick-building = Sedang dibangun: { $percent }%
pick-enemy = Milik pemain { $player }
pick-several = { $count } unit
pick-rank = Veteran { $rank }
pick-waiting = Menunggu tempat
pick-cancel = Batalkan { $item }
minimap-label = Peta mini. Klik untuk memindahkan pandangan.
group-label = Grup { $number }

# Tombol perintah
menu-economy = Bangunan ekonomi
menu-military = Bangunan militer
menu-industry = Bangunan industri
menu-back = Kembali
menu-more = Berikutnya
menu-focus = Spesialisasi kota
    .about = Satu pilihan untuk kota ini. Bonusnya 15% dan hanya berlaku di wilayah kota ini.
menu-policy = Kebijakan negara
    .about = Satu pilihan untuk seluruh negerimu. Bisa diganti setiap 2 menit.
focus-farming = Kota Tani
    .about = Pangan di wilayah kota ini +15%.
focus-industry = Kota Industri
    .about = Kayu, Mineral, dan Energi di wilayah kota ini +15%.
focus-trade = Kota Niaga
    .about = Kekayaan di wilayah kota ini +15%.
focus-science = Kota Ilmu
    .about = Pengetahuan di wilayah kota ini +15%.
focus-military = Kota Militer
    .about = Unit yang dilatih di wilayah kota ini selesai 15% lebih cepat.
policy-agrarian = Agraria
    .about = Semua Pangan +10%.
policy-trade = Niaga
    .about = Batas niaga +10%.
policy-science = Ilmu
    .about = Biaya semua riset dan naik zaman −10%.
policy-military = Militer
    .about = Biaya semua unit tempur −8%.
policy-industry = Industri
    .about = Biaya bangunan dan kendaraan −10%.
action-build = Bangun { $item }
action-train = Latih { $item }
action-upgrade = Tingkatkan ke { $item }
action-research = Riset { $item }
action-advance = Naik ke { $item }
action-attack-move = Maju sambil menyerang
action-stop = Berhenti
action-demolish = Batalkan pembangunan
action-rally = Titik kumpul
action-unload = Keluarkan pasukan
stance-aggressive = Sikap agresif
stance-defensive = Sikap bertahan
stance-hold-fire = Tahan tembakan
formation-line = Formasi baris
formation-box = Formasi kotak
formation-spread = Formasi menyebar
trade-title = Tukar { $sold } { $sell } menjadi { $bought } { $buy }
time-seconds = { $value } detik
reason-cost = Sumber dayamu belum cukup.
reason-population = Tempat pasukan penuh. Unit ini menunggu sampai ada Rumah baru.
reason-city-limit = Jumlah kotamu sudah mencapai batas zaman ini. Naik zaman untuk membuka kota berikutnya.
reason-focus-pending = Bonusnya mulai berlaku semenit setelah kamu menggantinya.
reason-focus-wait = Mengganti spesialisasi butuh 60 detik. Selama itu kota ini tidak mendapat bonus.
reason-policy-wait = Kebijakan baru bisa diganti lagi setelah waktu ini.

# Petunjuk mode
mode-build = Pilih tempat untuk { $item }. Klik kanan atau Esc untuk batal.
mode-build-touch = Ketuk tempat untuk { $item }.
mode-blocked = Tidak bisa dibangun di sini. Cari tempat kosong di wilayahmu; pondok, kamp, dan tambang harus dekat depositnya. Kota baru boleh di luar wilayah, asal tidak berimpitan dengan kota lain.
mode-attack = Pilih tujuan serangan.
mode-rally = Pilih titik kumpul untuk unit baru.

# Kabar
alert-researched = Riset selesai: { $item }
alert-upgraded = Pasukan meningkat menjadi { $item }
alert-advanced = Kamu memasuki { $item }
alert-rival-advanced = Pemain { $player } memasuki { $item }
alert-defeated = Pemain { $player } kalah
alert-building-lost = Bangunan hancur: { $item }
alert-attacked = Pasukanmu gugur. Klik untuk melihat.
alert-last-call = Waktu hampir habis. Skor tertinggi akan menang.

# Langkah pertama
guide-title = Langkah pertama
guide-gather = Pilih pekerja, lalu klik kanan bangunan tempat mereka bekerja.
guide-gather-touch = Ketuk pekerja, lalu ketuk bangunan tempat mereka bekerja.
guide-build = Bangun Pondok Pemburu dekat hewan dan Kamp Kayu dekat hutan.
guide-train = Pilih Balai Kota untuk melatih pekerja dan naik zaman.
guide-fight = Bangun Barak, latih infanteri, lalu rebut Balai Kota lawan.
guide-close = Mengerti
