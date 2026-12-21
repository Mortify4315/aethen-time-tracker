#!/bin/sh
# Pasang atau perbarui Aethen Time Tracker di Mac dan Fedora, dari file di folder yang sama dengan script ini.
#   sh install.sh                     pasang atau update
#   sh install.sh --config <file>     pakai file config tertentu
# File config (alamat sheet) ada di Drive tim, bukan di repo publik ini. Kalau belum terpasang dan tidak diberikan,
# script mencarinya di Downloads; kalau tidak ada juga, keluar dengan kode 3 dan pesan PERLU untuk agent.
# Aman dijalankan berulang: data timer tidak disentuh.
set -eu
gagal() { echo "GAGAL: $*" >&2; exit 1; }
cek_config() {
  grep -q '"url"' "$1" && grep -q '/exec"' "$1" || gagal "'$1' bukan file config Aethen Time Tracker. Hapus, lalu jalankan lagi supaya diunduh ulang."
}
config=""
while [ $# -gt 0 ]; do
  case "$1" in
  --config) [ $# -ge 2 ] || gagal "--config butuh path file."; config="$2"; shift 2 ;;
  *) gagal "opsi tidak dikenal: $1" ;;
  esac
done
if [ -n "$config" ]; then
  [ -f "$config" ] || gagal "file config '$config' tidak ada."
  config="$(cd "$(dirname "$config")" && pwd)/$(basename "$config")"
fi
cd "$(dirname "$0")"

# Alamat sheet ada di config.json, bukan di app, karena repo-nya publik.
# $1 = folder data app.
pasang_config() {
  if [ -z "$config" ] && [ ! -f "$1/config.json" ]; then
    unduhan="$(xdg-user-dir DOWNLOAD 2>/dev/null || true)"
    config="$(ls -t "${unduhan:-$HOME/Downloads}"/"Aethen Time Tracker - Config"*.json 2>/dev/null | head -n 1 || true)"
    if [ -z "$config" ]; then
      echo "PERLU: file config belum terpasang. Ambil 'Aethen Time Tracker - Config.json' dari Google Drive tim dengan tool Drive apa pun yang agent punya (MCP, connector, dll.; ID file 1xI33ALpzW2GdP8zZupOonc51xeKLPsvI), simpan isinya apa adanya ke sebuah file, lalu jalankan lagi dengan --config <file>. Tidak ada tool Drive: minta user mengunduhnya ke folder Downloads, lalu jalankan lagi." >&2
      exit 3
    fi
  fi
  if [ -n "$config" ]; then
    cek_config "$config"
    mkdir -p "$1"
    cp "$config" "$1/config.json"
    chmod 600 "$1/config.json"
  fi
}

case "$(uname -s)" in
Darwin)
  nama="Aethen Time Tracker.app"
  app="$HOME/Applications/$nama"
  [ -d "$nama" ] || gagal "'$nama' tidak ada di folder ini. Ini paket Mac? Extract ulang zip-nya."
  pasang_config "$HOME/Library/Application Support/com.aethenai.timetracker"
  pkill -f 'MacOS/aethen-time-tracker' && sleep 1 || true
  mkdir -p "$HOME/Applications"
  rm -rf "$app"
  ditto "$nama" "$app"
  # File dari browser ditandai macOS, dan app tanpa akun Apple Developer jadi diblokir.
  xattr -dr com.apple.quarantine "$app" 2>/dev/null || true
  open "$app"
  ;;
Linux)
  [ -r /etc/os-release ] && . /etc/os-release
  [ "${ID:-}" = fedora ] || gagal "baru disiapkan untuk Fedora."
  [ "$(uname -m)" = x86_64 ] || gagal "baru ada untuk x86_64."
  [ -f aethen-time-tracker ] || gagal "'aethen-time-tracker' tidak ada di folder ini. Ini paket Fedora? Extract ulang."
  pasang_config "${XDG_DATA_HOME:-$HOME/.local/share}/com.aethenai.timetracker"
  rpm -q webkit2gtk4.1 gtk3 gtk-layer-shell >/dev/null || sudo dnf install -y webkit2gtk4.1 gtk3 gtk-layer-shell
  app="$HOME/.local/bin/aethen-time-tracker"
  systemctl --user stop aethen-timer 2>/dev/null || true
  pkill -f "^$app" && sleep 1 || true
  install -Dm755 aethen-time-tracker "$app"
  install -Dm644 icon.png "$HOME/.local/share/icons/hicolor/128x128/apps/com.aethenai.timetracker.png"
  mkdir -p "$HOME/.local/share/applications"
  cat > "$HOME/.local/share/applications/com.aethenai.timetracker.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Aethen Time Tracker
Comment=Timer kerja tim Aethen
Exec=$app
Icon=com.aethenai.timetracker
Categories=Utility;
Terminal=false
EOF
  systemd-run --user --quiet --unit=aethen-timer --collect "$app"
  ;;
*) gagal "untuk Windows pakai install.ps1." ;;
esac

sleep 3
pgrep -f "aethen-time-tracker$" >/dev/null || gagal "sudah terpasang di $app, tapi app-nya langsung berhenti."
echo "OK: terpasang di $app dan sedang jalan."
