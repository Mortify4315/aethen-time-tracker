# Pasang atau perbarui Aethen Time Tracker di Windows, dari file di folder yang sama dengan script ini.
#   install.ps1                  pasang atau update
#   install.ps1 -Config <file>   pakai file config tertentu
# File config (alamat sheet) ada di Drive tim, bukan di repo publik ini. Kalau belum terpasang dan tidak diberikan,
# script mencarinya di Downloads; kalau tidak ada juga, keluar dengan kode 3 dan pesan PERLU untuk agent.
# Aman dijalankan berulang: data timer tidak disentuh.
param([string]$Config)
$ErrorActionPreference = 'Stop'
$asal = Join-Path $PSScriptRoot 'aethen-time-tracker.exe'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Aethen Time Tracker'
$exe = Join-Path $dir 'aethen-time-tracker.exe'
if (-not (Test-Path $asal)) { throw "aethen-time-tracker.exe tidak ada di folder ini. Ini paket Windows? Extract ulang zip-nya." }

# Alamat sheet ada di config.json, bukan di app, karena repo-nya publik.
$data = Join-Path $env:APPDATA 'com.aethenai.timetracker'
if (-not $Config -and -not (Test-Path (Join-Path $data 'config.json'))) {
  $dl = (New-Object -ComObject Shell.Application).Namespace('shell:Downloads').Self.Path
  if (-not $dl) { $dl = Join-Path $HOME 'Downloads' }
  $f = Get-ChildItem -LiteralPath $dl -Filter 'Aethen Time Tracker - Config*.json' -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  if ($f) { $Config = $f.FullName } else {
    Write-Output "PERLU: file config belum terpasang. Ambil 'Aethen Time Tracker - Config.json' dari Google Drive tim dengan tool Drive apa pun yang agent punya (MCP, connector, dll.; ID file 1xI33ALpzW2GdP8zZupOonc51xeKLPsvI), simpan isinya apa adanya ke sebuah file, lalu jalankan lagi dengan -Config <file>. Tidak ada tool Drive: minta user mengunduhnya ke folder Downloads, lalu jalankan lagi."
    exit 3
  }
}
if ($Config) {
  if (-not (Test-Path -LiteralPath $Config -PathType Leaf)) { throw "File config '$Config' tidak ada." }
  $isi = Get-Content -Raw -LiteralPath $Config
  if ($isi -notmatch '"url"' -or $isi -notmatch '/exec"') { throw "'$Config' bukan file config Aethen Time Tracker. Hapus, lalu jalankan lagi supaya diunduh ulang." }
  New-Item -ItemType Directory -Force $data | Out-Null
  Copy-Item -Force -LiteralPath $Config (Join-Path $data 'config.json')
}

# Windows 11 sudah punya WebView2; sebagian Windows 10 belum.
$wv = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
if (-not (@("HKLM:\SOFTWARE\WOW6432Node\$wv", "HKLM:\SOFTWARE\$wv", "HKCU:\Software\$wv") | Where-Object { Test-Path $_ })) {
  winget install --id Microsoft.EdgeWebView2Runtime -e --accept-source-agreements --accept-package-agreements
}

Get-Process aethen-time-tracker -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item -Force $asal $exe
Unblock-File $exe  # tanda "dari internet" dari browser membuat SmartScreen memblokirnya

$lnk = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'Aethen Time Tracker.lnk'))
$lnk.TargetPath = $exe
$lnk.Save()

Start-Process $exe
Start-Sleep 3
if (-not (Get-Process aethen-time-tracker -ErrorAction SilentlyContinue)) { throw "Sudah terpasang di $exe, tapi app-nya langsung berhenti." }
Write-Output "OK: terpasang di $exe dan sedang jalan."
