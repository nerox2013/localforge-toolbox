# Full Windows Release Build Script (Portable .zip + Installer .exe)
# Usage: powershell -ExecutionPolicy Bypass -File .\packaging\build_release.ps1

$ErrorActionPreference = "Stop"
$Version = "1.0.0"
$Target = "x86_64-pc-windows-msvc"

Write-Host "=== 1. Running workspace tests ===" -ForegroundColor Cyan
cargo test --workspace

Write-Host "=== 2. Building Release ($Target) ===" -ForegroundColor Cyan
cargo build --release --target $Target

$BinPath = "target\$Target\release\localforge.exe"
if (-not (Test-Path $BinPath)) {
    throw "Binary not found: $BinPath"
}

Write-Host "=== 3. Assembling Portable build ===" -ForegroundColor Cyan
$PortableDir = "dist\LocalForge-Portable"
New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null
Copy-Item $BinPath "$PortableDir\localforge.exe" -Force
New-Item -ItemType File -Force -Path "$PortableDir\portable.flag" | Out-Null

@"
LOCALFORGE TOOLBOX — PORTABLE EDITION v$Version
===============================================

1. Double-click localforge.exe to launch the GUI, or run it from a terminal for CLI mode.
2. Because portable.flag is present in this folder, all data (localforge.db, config.json,
   exports, logs) is stored locally inside .\data\.
3. Copy this folder anywhere (e.g., USB drive) — nothing is written outside this folder.

CLI examples:
  .\localforge.exe --help
  .\localforge.exe info
  .\localforge.exe demo --seed
"@ | Set-Content -Encoding UTF8 "$PortableDir\README_PORTABLE.txt"

$ZipPath = "dist\LocalForge-Portable-v$Version.zip"
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
Compress-Archive -Path "$PortableDir\*" -DestinationPath $ZipPath

Write-Host "=== 4. Building Windows Installer ===" -ForegroundColor Cyan
$Iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue
if ($Iscc) {
    & $Iscc.Source "packaging\installer.iss"
} elseif (Get-Command makensis.exe -ErrorAction SilentlyContinue) {
    makensis.exe "packaging\installer.nsi"
} else {
    Write-Warning "ISCC.exe (Inno Setup) and makensis.exe not found. Install Inno Setup to compile packaging\installer.iss."
}

Write-Host "=== Done! Artifacts in dist\ ===" -ForegroundColor Green
Get-ChildItem dist\
