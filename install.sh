#!/bin/sh
# Pasang atau perbarui Aethen Time Tracker di Mac dan Fedora, dari file di folder yang sama dengan script ini.
#   sh install.sh --config "<file config dari Drive tim>"   pasang pertama
#   sh install.sh                                           update, config lama tetap dipakai
# Aman dijalankan berulang: data timer tidak disentuh.
set -eu
gagal() { echo "GAGAL: $*" >&2; exit 1; }
config=""
while [ $# -gt 0 ]; do
  case "$1" in
  --config) [ $# -ge 2 ] || gagal "--config butuh path file."; config="$2"; shift 2 ;;
  *) gagal "opsi tidak dikenal: $1" ;;
  esac
done
if [ -n "$config" ]; then
  [ -f "$config" ] || gagal "file config '$config' tidak ada."
  grep -q '"url"' "$config" && grep -q '/exec"' "$config" || gagal "'$config' bukan file config Aethen Time Tracker. Unduh ulang dari Drive tim."
  config="$(cd "$(dirname "$config")" && pwd)/$(basename "$config")"
fi
cd "$(dirname "$0")"

# Alamat sheet ada di config.json, bukan di app, karena repo-nya publik.
pasang_config() {
  if [ -n "$config" ]; then
    mkdir -p "$1"
    cp "$config" "$1/config.json"
    chmod 600 "$1/config.json"
  fi
  [ -f "$1/config.json" ] || gagal "file config belum ada. Unduh 'Aethen Time Tracker - Config.json' dari Drive tim (02 · Workspace › Ops › Aethen Time Tracker - App), lalu jalankan lagi dengan --config <file>."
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
