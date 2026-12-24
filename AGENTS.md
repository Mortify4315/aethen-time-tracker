# AGENTS.md: mengubah kode Aethen Time Tracker

Mau **memasang** app-nya? Baca `README.md`. File ini untuk yang mengubah kodenya.

## Repo ini publik
- **Jangan commit** alamat Apps Script (`.../exec`), ID sheet, kode akses, nama klien, atau data orang. Itu juga berlaku untuk log dan artifact Actions, yang bisa dilihat siapa saja. Job `rahasia` di `.github/workflows/build.yml` menolak build kalau alamat atau kode ikut ter-commit.
- **Alamat sheet** ada di `config.json` (`{"url": ".../exec"}`) di folder data app, dan dibaca tiap app dibuka (`sheet::config`). Sumbernya file `Aethen Time Tracker - Config.json` di Drive tim, folder 02 · Workspace › Ops › Aethen Time Tracker - App. `install.sh --config` dan `install.ps1 -Config` menyalinnya; tanpa itu, script mencarinya di Downloads, lalu keluar dengan kode 3 dan pesan `PERLU:` yang menyuruh agent mengambilnya dengan tool Drive apa pun (MCP, connector). Script tidak boleh membuka browser. Kalau URL Code.gs berubah, ganti isi file di Drive (Manage versions, supaya link-nya tetap), lalu tiap orang memasang lagi dengan `--config`.
- **Kode akses** ada di `config.json` yang sama: `"people": {"Nama": "<32 hex>"}`. App menampilkan "Who's tracking?" dengan tombol nama (urut abjad); kodenya tidak pernah dikirim ke jendela (`View.people` cuma nama). Kode yang dipilih disimpan di `state.json` (izin 600). Kalau `people` kosong, app memakai layar tempel kode. Anggota baru: tambahkan ke file config di Drive (Manage versions), lalu orangnya bilang "update" ke agent. Jangan pernah menaruh kode di repo atau di dalam app.
- Data tes memakai nama dan kode contoh: `Ani`, `Budi`, dan 32 huruf `a`.

## Cara kerja
Timer tim di system tray (menu bar di Mac). Menulis ke tab **Log** yang sama dengan extension, lewat `Code.gs` milik extension. Extension tidak ada di repo ini, karena isinya kode akses tim. Extension dan app boleh dipakai bareng: satu orang tetap satu timer. App membaca sheet saat dibuka dan tiap 2 menit; extension tiap sekitar 10 menit. Status "dijeda" cuma terlihat di tempat timer itu dijeda.

## Status (24 Des 2026)
- Linux (KDE Wayland): sudah dipakai sehari-hari. Binary di `~/.local/bin/aethen-time-tracker`, data di `~/.local/share/com.aethenai.timetracker/state.json`.
- Mac dan Windows: dibuat dan dinyalakan di GitHub Actions, belum dites di laptop orang. Deteksi nggak aktif di sana (`idle.rs`) dites di Actions (`membaca_sistem_asli`), belum di laptop orang. Notifikasinya belum punya tombol; jawabannya lewat jendela.
- Nyala saat login lewat `tauri-plugin-autostart` (`State.autostart`, bawaan nyala; path ditulis ulang tiap app nyala). Pengingat "Timer belum jalan" sekali per sesi: 10 menit setelah app dibuka, laptop bangun, atau user kembali dari nggak aktif, kalau belum ada timer (`remind` di `main.rs`). Tes yang menjalankan app harus memakai state dengan `"autostart": false`, supaya tidak menulis entri autostart sungguhan.
- Update otomatis sejak 0.1.4 (`update.rs`): 20 detik setelah nyala lalu tiap 6 jam, app membaca `releases/latest` lewat API GitHub (tanpa token), mengunduh paket OS-nya, mengecek app barunya dengan `--versi`, menunggu jendela tertutup, menukar dirinya (`.baru` → tempatnya, yang lama jadi `.lama` dan dihapus app baru), lalu menyala ulang dengan `--setelah-update`. Linux di dalam service systemd menyala ulang lewat `systemd-run` (unit `aethen-timer-<detik>`), Mac lewat `open -n`. Config dan `state.json` tidak tersentuh. Versi 0.1.3 ke bawah belum punya ini: orangnya perlu sekali bilang "update" ke agent.
- **Jeda dan lanjut otomatis** (`State::check` di `core.rs`, menggantikan pertanyaan "Potong & lanjut", sejak 0.1.6; extension masih memakai aturan lama):
  - Nggak ada gerakan 30 menit (`pauseMin`, bisa 10/15/30/60): timer dijeda, mundur ke gerakan terakhir. Diam sebelum laptop tidur ikut dibuang.
  - Balik: lanjut sendiri setelah aktivitas 75 detik, dihitung sejak balik. Sekali kesenggol tidak dianggap balik; dua aktivitas dalam 5 menit dianggap balik.
  - Tidak lanjut sendiri kalau user yang menjeda. Pergi lebih dari 3 jam atau sudah ganti hari: ditanya "Mau lanjut?".
  - Waktu yang dibuang disimpan di `skipped`. "Hitung semua" mengirimnya sebagai entri baru, karena Code.gs tidak mengubah jam selesai yang sudah terisi.
  - Video atau meeting yang menahan layar nyala dianggap aktif: Wayland mengurusnya sendiri, Mac lewat `PreventUserIdleDisplaySleep`, Windows lewat `ES_DISPLAY_REQUIRED`. App "keep awake" (Caffeine, PowerToys Awake) juga membuat timer tidak pernah dijeda.
- Belum ada: shortcut keyboard.

## Kode sumber
- `src-tauri/src/core.rs`: aturan timer, dipindahkan dari `background.js` extension. Aturan berubah = ubah dua-duanya.
- `sheet.rs`: kirim ke Code.gs dan simpan ke disk. `main.rs`: tray, sinkron, notifikasi. `popup.rs` dan `layer.rs`: jendela dan posisinya di Wayland. `idle.rs`: nggak aktif. `update.rs`: update otomatis.
- `ui/`: tampilan. Desain disetujui 2026-12-21: kartu mini 240 px, satu permukaan tanpa kotak bertumpuk, warna aksen cuma di tombol utama dan kerjaan yang jalan, tanpa maskot atau ilustrasi. Lebar jendela (`W` di `popup.rs`) = kartu + 16 px bayangan tiap sisi.
- Tiga tema: Grafit (bawaan), Hijau, Putih. Dipilih dari klik kanan ikon → Tema, atau klik pita hari ini → Tema. Warnanya di bagian atas `ui/app.css`, daftarnya `THEMES` di `core.rs`.
- Tema seru-seruan "jambu biji": menu klik kanan ikon "Jangan diklik" / "Balik normal", gayanya di `ui/jambu.css`, tersimpan di `state.json`. Tiga tema di atas tidak boleh terpengaruh.
- Hindari `<select>` dan input tanggal di `ui/`: popup-nya merebut fokus, dan jendela menutup sendiri.
- Jendela menutup saat kehilangan fokus, tapi baru setelah tampil dan sempat dapat fokus (`shown`/`armed` di `popup.rs`). Di Windows, WebView2 mengambil lalu melepas fokus selagi jendela masih tersembunyi; sampai 0.1.4 itu dianggap klik di luar, dan jendelanya tertutup sebelum tampil. Di Windows jendela juga dibuat dengan `focused(false)`.
- Ikon tray (sama di semua tema): abu-abu + jam = belum mulai, putih + angka = jalan, putih + garis dua = dijeda. Dibuat `src-tauri/icons/buat.py`.
- Semua PNG di `icons/` harus 8-bit. PNG 16-bit membuat jendela gagal dibuat di Mac ("invalid icon"), walau di Linux tetap jalan.

## Build dan tes
- Paket Fedora: `rust cargo webkit2gtk4.1-devel gtk3-devel librsvg2-devel gtk-layer-shell-devel`
- `cd src-tauri && cargo test --release && cargo build --release`, lalu salin `target/release/aethen-time-tracker` ke `~/.local/bin/`.
- Tes tanpa sheet asli: `node tests/sheet-palsu.mjs` (butuh salinan extension di `../time-tracker-extension/`), lalu jalankan app dengan `XDG_DATA_HOME` lain yang `config.json`-nya berisi `{"url":"http://127.0.0.1:8793/exec","people":{"Ani":"<32 huruf a>"}}`. Kode tesnya 32 huruf `a`. Butuh sesi D-Bus lain (`dbus-run-session`) kalau app asli sedang jalan.

## Rilis
1. Naikkan versi di `src-tauri/Cargo.toml` (lalu `cargo check` supaya `Cargo.lock` ikut), `src-tauri/tauri.conf.json`, dan `src-tauri/mac/Info.plist`.
2. Dorong tag `v*`. `.github/workflows/build.yml` menjalankan tes, membuat file untuk Mac, Windows, dan Fedora, lalu menaruhnya di Releases.
3. **Tag = semua orang ter-update dalam 6 jam**, tanpa ditanya. Jadi tes dulu sebelum tag, dan jangan tag versi setengah jadi. Tag harus sama dengan versi di `Cargo.toml` (app lama menolak paket yang `--versi`-nya beda), nama ketiga paket jangan diubah, dan `--versi` jangan dihapus.
- Tes update: di Mac dan Windows, Actions memasang versi lama palsu (`0.0.1`) di tempat app terpasang, lalu menjalankannya dengan `AETHEN_UPDATE_URL` yang menunjuk ke server tes berisi paket yang baru dibuat. Harus berganti versi, menyala ulang sendiri, dan tanpa sisa `.lama`. Di Linux bisa sama: build dengan versi `0.0.1`, server `python3 -m http.server` yang meniru jalur GitHub (`repos/<repo>/releases/latest` berisi `{"tag_name":"v…"}` dan `<repo>/releases/download/v…/<paket>`), jalankan di `dbus-run-session` dengan `HOME` dan `XDG_DATA_HOME` sementara.
- Mau cek tanpa rilis: `gh workflow run build.yml -f os=mac` (atau `windows`, `fedora`, `semua`). Tes Mac membuka kartu lewat klik ikon dan lewat membuka app dua kali, lalu memeriksa log jendela (`AETHEN_LOG=1`). Tes Windows membuka kartu lewat membuka app dua kali, klik di luar, lalu memeriksa urutan di log: tampil, dapat fokus, baru tertutup. Tangkapan layar Mac tidak memperlihatkan kartunya, karena Actions tidak punya izin Screen Recording; yang dipercaya log-nya. Isinya cuma data contoh; jangan pernah memakai config atau state asli di Actions.
- App Mac cuma ditandatangani ad-hoc, tanpa akun Apple Developer. File yang diunduh lewat browser ditandai macOS dan diblokir; `install.sh` membersihkan tandanya. Unduhan lewat `curl` tidak ditandai.
