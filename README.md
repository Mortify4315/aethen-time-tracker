<p align="center">
  <img src="assets/readme/hero.png" width="100%" alt="Aethen Time Tracker: tiga kartu timer kecil yang menggantung dari ikon tray, dalam tema Grafit, Hijau, dan Putih">
</p>

Klik ikonnya, pilih task, kerja. Jamnya masuk ke Google Sheet tim, sama persis dengan extension Chrome. Dua-duanya boleh dipakai bareng, karena satu orang tetap satu timer.

- **Selalu kelihatan.** Lama kerja tampil langsung di ikon, tanpa buka apa-apa.
- **Tahan internet putus.** Catatan disimpan di laptop dulu, lalu dikirim begitu nyambung lagi.
- **Nggak asal hitung.** Laptop ditinggal tidur? App nanya dulu apakah waktunya mau dihitung.
- **Ringan.** Dibuat dengan Rust dan Tauri, bukan Electron.

## Pasang

Nggak perlu akun GitHub.

1. Unduh **`Aethen Time Tracker - Config.json`** dari Drive tim, folder **02 · Workspace › Ops › Aethen Time Tracker - App**. Biarkan di folder Downloads.
2. Kasih teks ini ke agent lo (Claude Code, Codex, atau yang lain):

   ```text
   Pasang Aethen Time Tracker. Ikuti bagian "Untuk agent" di
   https://github.com/Mortify4315/aethen-time-tracker
   File config dari Drive sudah ada di folder Downloads gue.
   ```

3. Klik ikonnya dan tempel **kode akses** lo. Belum punya atau lupa? Tanya admin tim.

## Yang ada di sini, dan yang di Drive

Repo ini publik, jadi yang rahasia sengaja nggak ditaruh di sini.

| Apa | Tempatnya |
|---|---|
| Kode app, panduan, dan file siap pasang | Repo ini dan [Releases](https://github.com/Mortify4315/aethen-time-tracker/releases/latest) |
| Alamat sheet tim | File config di Drive tim |
| Kode akses tiap orang | Laptop masing-masing, ditempel sendiri di app |

Isi file config dan kode akses jangan pernah ditaruh di repo ini, di issue, atau di chat dengan agent.

## Pakai

| Ikon | Artinya |
|:---:|---|
| <img src="assets/readme/ikon-mati.png" width="36" alt="Jam abu-abu"> | Belum ada timer |
| <img src="assets/readme/ikon-jalan.png" width="36" alt="Angka 1:24"> | Jalan, sudah 1 jam 24 menit |
| <img src="assets/readme/ikon-jeda.png" width="36" alt="Garis dua"> | Dijeda |
| <img src="assets/readme/ikon-tanya.png" width="36" alt="Tanda tanya merah"> | Ada waktu nggak aktif yang perlu lo jawab |

- **Klik kiri** membuka timer. **Klik kanan** membuka menu: jeda, stop, dan ganti tema.
- **Klik pita hari ini** untuk melihat rincian, menambah jam manual, atau membetulkan timer yang lupa di-stop.

## Untuk agent

Aturan untuk semua OS:

1. **Repo ini publik.** Alamat sheet dan kode akses sengaja tidak ada di sini. Jangan mencarinya di internet, jangan menebak, dan jangan memasukkannya ke repo atau issue.
2. **File config** diunduh user dari Drive tim, namanya `Aethen Time Tracker - Config.json` (bisa berakhiran ` (1)`). Cari di folder Downloads. Kalau tidak ada, minta user mengunduhnya dari Drive tim, folder **02 · Workspace › Ops › Aethen Time Tracker - App**. Berikan path-nya ke script, tanpa menampilkan isinya.
3. **Kode akses** jangan diminta di chat, dan jangan membaca atau menampilkan isi `state.json`. User menempelnya sendiri di jendela app.
4. **App diunduh dari Releases** repo ini, tanpa akun. Script aman dijalankan ulang. **Update** = langkah yang sama tanpa `--config`, karena config dan data timer tetap tersimpan.
5. Berhasil kalau baris terakhirnya diawali `OK:`. Setelah itu, minta user mengklik ikonnya dan menempel kode akses. File config di Downloads boleh dihapus.

### Mac

Apple Silicon dan Intel, macOS 11 ke atas.

```sh
rilis=https://github.com/Mortify4315/aethen-time-tracker/releases/latest/download
cd "$(mktemp -d)"
curl -fsSLO "$rilis/aethen-time-tracker-mac.zip"
unzip -q aethen-time-tracker-mac.zip
sh "Aethen Time Tracker/install.sh" \
  --config "$HOME/Downloads/Aethen Time Tracker - Config.json"
```

Ikonnya muncul di menu bar, kanan atas. App ini memang tidak tampil di Dock.

<details>
<summary>Lokasi file, cek, dan hapus</summary>

- App: `~/Applications/Aethen Time Tracker.app`
- Config dan data: `~/Library/Application Support/com.aethenai.timetracker/`

```sh
# Cek
pgrep -fl 'MacOS/aethen-time-tracker'

# Hapus app, config dan data tetap ada
pkill -f 'MacOS/aethen-time-tracker'; rm -rf ~/Applications/"Aethen Time Tracker.app"
```

</details>

### Windows

Windows 10 dan 11, 64-bit. Jalankan di PowerShell biasa, bukan sebagai Administrator.

```powershell
$rilis = 'https://github.com/Mortify4315/aethen-time-tracker/releases/latest/download'
$tmp = New-Item -ItemType Directory (Join-Path $env:TEMP "aethen-tt-$(Get-Random)")
curl.exe -fsSLo "$tmp\app.zip" "$rilis/aethen-time-tracker-windows.zip"
Expand-Archive "$tmp\app.zip" $tmp
powershell -ExecutionPolicy Bypass -File "$tmp\Aethen Time Tracker\install.ps1" `
  -Config "$HOME\Downloads\Aethen Time Tracker - Config.json"
```

Windows biasanya menyembunyikan ikon baru di balik panah `^` dekat jam. Minta user menyeretnya ke taskbar supaya angkanya selalu kelihatan.

<details>
<summary>Lokasi file, cek, dan hapus</summary>

- App: `%LOCALAPPDATA%\Programs\Aethen Time Tracker\`
- Config dan data: `%APPDATA%\com.aethenai.timetracker\`

```powershell
# Cek
Get-Process aethen-time-tracker

# Hapus app, config dan data tetap ada
Stop-Process -Name aethen-time-tracker
Remove-Item -Recurse "$env:LOCALAPPDATA\Programs\Aethen Time Tracker"
Remove-Item "$([Environment]::GetFolderPath('Programs'))\Aethen Time Tracker.lnk"
```

</details>

### Linux (Fedora)

Fedora 44, x86_64. Paling pas di KDE Plasma; GNOME butuh extension AppIndicator supaya ikon tray muncul.

```sh
rilis=https://github.com/Mortify4315/aethen-time-tracker/releases/latest/download
cd "$(mktemp -d)"
curl -fsSL "$rilis/aethen-time-tracker-fedora.tar.gz" | tar -xz
sh "Aethen Time Tracker/install.sh" \
  --config "$HOME/Downloads/Aethen Time Tracker - Config.json"
```

Script memasang `webkit2gtk4.1`, `gtk3`, dan `gtk-layer-shell` lewat `sudo dnf` kalau belum ada. Kalau agent tidak bisa memakai sudo, minta user memasang paketnya dulu.

<details>
<summary>Lokasi file, cek, dan hapus</summary>

- App: `~/.local/bin/aethen-time-tracker`
- Config dan data: `~/.local/share/com.aethenai.timetracker/`

```sh
# Cek
systemctl --user status aethen-timer

# Hapus app, config dan data tetap ada
systemctl --user stop aethen-timer
rm ~/.local/bin/aethen-time-tracker ~/.local/share/applications/com.aethenai.timetracker.desktop \
   ~/.local/share/icons/hicolor/128x128/apps/com.aethenai.timetracker.png
```

</details>

## Yang belum ada

- **Nyala otomatis saat login.** Setelah restart, buka sendiri dari menu aplikasi.
- **Deteksi "nggak aktif" di Mac dan Windows.** Di sana baru laptop yang tidur yang ketahuan.
- **Update otomatis.** Minta agent menjalankan langkah pasang lagi, tanpa `--config`.

Mau mengubah kodenya? Mulai dari `AGENTS.md` di repo.
