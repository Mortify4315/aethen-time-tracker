<p align="center">
  <img src="assets/readme/hero.png" width="100%" alt="Aethen Time Tracker: tiga kartu timer kecil yang menggantung dari ikon tray, dalam tema Grafit, Hijau, dan Putih">
</p>

Klik ikonnya, pilih task, kerja. Jamnya masuk ke Google Sheet tim, sama persis dengan extension Chrome. Dua-duanya boleh dipakai bareng, karena satu orang tetap satu timer.

- **Selalu kelihatan.** Lama kerja tampil langsung di ikon, tanpa buka apa-apa.
- **Tahan internet putus.** Catatan disimpan di laptop dulu, lalu dikirim begitu nyambung lagi.
- **Nggak asal hitung.** Laptop ditinggal tidur? App nanya dulu apakah waktunya mau dihitung.
- **Ringan.** Dibuat dengan Rust dan Tauri, bukan Electron.

## Pasang

Kasih link repo ini ke agent lo (Claude Code, Codex, atau yang lain), lalu bilang **pasang**. Nggak perlu akun GitHub.

Agent mengambil sendiri file config dari Drive tim. Setelah selesai, klik ikon jamnya dan pilih nama lo.

## Yang ada di sini, dan yang di Drive

Repo ini publik, jadi yang rahasia sengaja nggak ditaruh di sini.

| Apa | Tempatnya |
|---|---|
| Kode app, panduan, dan file siap pasang | Repo ini dan [Releases](https://github.com/Mortify4315/aethen-time-tracker/releases/latest) |
| Alamat sheet dan kode akses tim | File config di Drive tim. Di app cukup pilih nama. |

Isi file config jangan pernah ditaruh di repo ini, di issue, atau di chat.

## Pakai

| Ikon | Artinya |
|:---:|---|
| <img src="assets/readme/ikon-mati.png" width="36" alt="Jam abu-abu"> | Belum ada timer |
| <img src="assets/readme/ikon-jalan.png" width="36" alt="Angka 1:24"> | Jalan, sudah 1 jam 24 menit |
| <img src="assets/readme/ikon-jeda.png" width="36" alt="Garis dua"> | Dijeda |
| <img src="assets/readme/ikon-tanya.png" width="36" alt="Tanda tanya merah"> | Ada waktu nggak aktif yang perlu lo jawab |

- **Klik kiri** membuka timer. **Klik kanan** membuka menu: jeda, stop, dan ganti tema.
- **Klik pita hari ini** untuk melihat rincian, menambah jam manual, atau membetulkan timer yang lupa di-stop.
- **Nyala sendiri saat login**, diam di tray tanpa memulai timer. Kalau laptop sudah dipakai 10 menit tapi belum ada timer, muncul pengingat. Autostart bisa dimatikan di rincian: **Buka saat login**.
- **Update sendiri.** Versi baru terpasang otomatis saat jendela timer tertutup, dan timer yang jalan tetap jalan. Versinya ada di menu klik kanan.

## Untuk agent

User cukup bilang "pasang" atau "update". Kerjakan semuanya sendiri sampai app jalan.

1. **Pakai file dari Releases.** Jangan build dari source dan jangan clone repo. Perintahnya ada di bawah, per OS, tanpa akun GitHub.
2. **Ambil file config dari Google Drive tim** dengan tool Drive apa pun yang lo punya (MCP, connector, atau yang lain). Filenya `Aethen Time Tracker - Config.json`, ID `1xI33ALpzW2GdP8zZupOonc51xeKLPsvI`, di folder 02 · Workspace › Ops › Aethen Time Tracker - App. Simpan isinya apa adanya ke file sementara, lalu isi path lengkapnya di perintah di bawah. Jangan tampilkan isinya, karena berisi alamat sheet dan kode akses tim.
   - Tidak punya tool Drive, atau aksesnya ditolak? Minta user mengunduh file itu ke folder Downloads dengan Gmail yang terdaftar di tim, lalu kosongkan path config. Script menemukannya sendiri.
   - **Update:** tetap ambil yang terbaru, karena daftar nama bisa bertambah. Kalau tidak bisa, kosongkan path config; config lama tetap dipakai.
3. **Jalankan perintah untuk OS user.** `OK:` berarti selesai. `PERLU:` berarti config belum ada: ikuti pesannya, lalu ulangi. `GAGAL:` berarti ada masalah: baca pesannya.
4. **Sampaikan ke user:** klik ikon jam di tray (menu bar di Mac), lalu pilih nama. Nama belum ada di daftar? Admin tim perlu menambahkannya ke file config di Drive, lalu user bilang "update". Hapus file config sementara tadi.
5. **Repo ini publik.** Isi file config jangan pernah masuk ke repo, issue, atau chat, dan jangan membaca `state.json`.

### Mac

Apple Silicon dan Intel, macOS 11 ke atas.

```sh
config="/path/lengkap/ke/config.json"   # dari langkah 2; update: config=""
rilis=https://github.com/Mortify4315/aethen-time-tracker/releases/latest/download
cd "$(mktemp -d)"
curl -fsSLO "$rilis/aethen-time-tracker-mac.zip"
unzip -q aethen-time-tracker-mac.zip
sh "Aethen Time Tracker/install.sh" --config "$config"
```

Ikonnya muncul di menu bar, kanan atas. App ini memang tidak tampil di Dock.

<details>
<summary>Lokasi file, cek, dan hapus</summary>

- App: `~/Applications/Aethen Time Tracker.app`
- Config dan data: `~/Library/Application Support/com.aethenai.timetracker/`

```sh
# Cek
pgrep -fl 'MacOS/aethen-time-tracker'

# Hapus app (matikan dulu "Buka saat login" di app). Config dan data tetap ada.
pkill -f 'MacOS/aethen-time-tracker'; rm -rf ~/Applications/"Aethen Time Tracker.app"
```

</details>

### Windows

Windows 10 dan 11, 64-bit. Jalankan di PowerShell biasa, bukan sebagai Administrator.

```powershell
$config = 'C:\path\lengkap\ke\config.json'   # dari langkah 2; update: $config = ''
$rilis = 'https://github.com/Mortify4315/aethen-time-tracker/releases/latest/download'
$tmp = New-Item -ItemType Directory (Join-Path $env:TEMP "aethen-tt-$(Get-Random)")
curl.exe -fsSLo "$tmp\app.zip" "$rilis/aethen-time-tracker-windows.zip"
Expand-Archive "$tmp\app.zip" $tmp
powershell -ExecutionPolicy Bypass -File "$tmp\Aethen Time Tracker\install.ps1" -Config $config
```

Windows biasanya menyembunyikan ikon baru di balik panah `^` dekat jam. Minta user menyeretnya ke taskbar supaya angkanya selalu kelihatan.

<details>
<summary>Lokasi file, cek, dan hapus</summary>

- App: `%LOCALAPPDATA%\Programs\Aethen Time Tracker\`
- Config dan data: `%APPDATA%\com.aethenai.timetracker\`

```powershell
# Cek
Get-Process aethen-time-tracker

# Hapus app (matikan dulu "Buka saat login" di app). Config dan data tetap ada.
Stop-Process -Name aethen-time-tracker
Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\Aethen Time Tracker"
Remove-Item "$([Environment]::GetFolderPath('Programs'))\Aethen Time Tracker.lnk"
```

</details>

### Linux (Fedora)

Fedora 44, x86_64. Paling pas di KDE Plasma; GNOME butuh extension AppIndicator supaya ikon tray muncul.

```sh
config="/path/lengkap/ke/config.json"   # dari langkah 2; update: config=""
rilis=https://github.com/Mortify4315/aethen-time-tracker/releases/latest/download
cd "$(mktemp -d)"
curl -fsSL "$rilis/aethen-time-tracker-fedora.tar.gz" | tar -xz
sh "Aethen Time Tracker/install.sh" --config "$config"
```

Script memasang `webkit2gtk4.1`, `gtk3`, dan `gtk-layer-shell` lewat `sudo dnf` kalau belum ada. Kalau agent tidak bisa memakai sudo, minta user memasang paketnya dulu.

<details>
<summary>Lokasi file, cek, dan hapus</summary>

- App: `~/.local/bin/aethen-time-tracker`
- Config dan data: `~/.local/share/com.aethenai.timetracker/`

```sh
# Cek
systemctl --user status aethen-timer

# Hapus app (matikan dulu "Buka saat login" di app). Config dan data tetap ada.
systemctl --user stop aethen-timer
rm ~/.local/bin/aethen-time-tracker ~/.local/share/applications/com.aethenai.timetracker.desktop \
   ~/.local/share/icons/hicolor/128x128/apps/com.aethenai.timetracker.png
```

</details>

## Yang belum ada

- **Deteksi "nggak aktif" di Mac dan Windows.** Di sana baru laptop yang tidur yang ketahuan.

Mau mengubah kodenya? Mulai dari `AGENTS.md` di repo.
