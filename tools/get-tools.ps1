# Unduh binari pihak ketiga yang dipakai HPBridge:
#   - Android SDK Platform-Tools (adb.exe)  -> tools\platform-tools
#   - FFmpeg essentials build (ffmpeg.exe)  -> tools\ffmpeg
# Keduanya tidak ikut di-commit ke git (lihat .gitignore).
# Pemakaian:  powershell -ExecutionPolicy Bypass -File tools\get-tools.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$tmp = Join-Path $env:TEMP ("hpb-tools-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force $tmp | Out-Null

function Get-File($url, $dest) {
    Write-Host "Mengunduh $url"
    Invoke-WebRequest -Uri $url -OutFile $dest -UseBasicParsing
}

# --- Android platform-tools ---
$ptDir = Join-Path $root "tools\platform-tools"
New-Item -ItemType Directory -Force $ptDir | Out-Null
if (-not (Test-Path (Join-Path $ptDir "adb.exe"))) {
    $ptZip = Join-Path $tmp "platform-tools.zip"
    Get-File "https://dl.google.com/android/repository/platform-tools-latest-windows.zip" $ptZip
    Expand-Archive -Path $ptZip -DestinationPath $tmp -Force
    $src = Join-Path $tmp "platform-tools"
    Copy-Item (Join-Path $src "adb.exe") $ptDir -Force
    Copy-Item (Join-Path $src "AdbWinApi.dll") $ptDir -Force
    Copy-Item (Join-Path $src "AdbWinUsbApi.dll") $ptDir -Force
    Copy-Item (Join-Path $src "NOTICE.txt") $ptDir -Force
    Copy-Item (Join-Path $src "source.properties") $ptDir -Force
    Write-Host "adb.exe siap di $ptDir"
} else {
    Write-Host "adb.exe sudah ada, dilewati."
}

# --- FFmpeg essentials ---
$ffDir = Join-Path $root "tools\ffmpeg"
New-Item -ItemType Directory -Force $ffDir | Out-Null
if (-not (Test-Path (Join-Path $ffDir "ffmpeg.exe"))) {
    $ffZip = Join-Path $tmp "ffmpeg.zip"
    Get-File "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip" $ffZip
    $extract = Join-Path $tmp "ffmpeg"
    Expand-Archive -Path $ffZip -DestinationPath $extract -Force
    $exe = Get-ChildItem $extract -Recurse -Filter "ffmpeg.exe" | Select-Object -First 1
    if (-not $exe) { throw "ffmpeg.exe tidak ditemukan di dalam arsip." }
    Copy-Item $exe.FullName $ffDir -Force
    Write-Host "ffmpeg.exe siap di $ffDir"
} else {
    Write-Host "ffmpeg.exe sudah ada, dilewati."
}

Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Selesai. Jalankan: cargo run --release"
