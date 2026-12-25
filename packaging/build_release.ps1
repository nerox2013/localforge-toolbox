# Script de build complet Windows (Portable .zip + Installeur .exe)
# Exécution : powershell -ExecutionPolicy Bypass -File .\packaging\build_release.ps1

$ErrorActionPreference = "Stop"
$Version = "1.0.0"
$Target = "x86_64-pc-windows-msvc"

Write-Host "=== 1. Tests du workspace ===" -ForegroundColor Cyan
cargo test --workspace

Write-Host "=== 2. Compilation Release ($Target) ===" -ForegroundColor Cyan
cargo build --release --target $Target

$BinPath = "target\$Target\release\localforge.exe"
if (-not (Test-Path $BinPath)) {
    throw "Binaire introuvable : $BinPath"
}

Write-Host "=== 3. Assemblage de la version Portable ===" -ForegroundColor Cyan
$PortableDir = "dist\LocalForge-Portable"
New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null
Copy-Item $BinPath "$PortableDir\localforge.exe" -Force
New-Item -ItemType File -Force -Path "$PortableDir\portable.flag" | Out-Null

@"
LOCALFORGE TOOLBOX — VERSION PORTABLE v$Version
==============================================

1. Lancez localforge.exe (double-clic pour la GUI, ou depuis un terminal pour la CLI).
2. Grâce au fichier portable.flag présent dans ce dossier, toutes vos données
   (localforge.db, config.json, exports, logs) sont stockées localement dans .\data\.
3. Vous pouvez copier ce dossier sur une clé USB : zéro trace laissée sur le PC.

Exemples CLI :
  .\localforge.exe --help
  .\localforge.exe info
  .\localforge.exe demo --seed
"@ | Set-Content -Encoding UTF8 "$PortableDir\LISEZMOI_PORTABLE.txt"

$ZipPath = "dist\LocalForge-Portable-v$Version.zip"
if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
Compress-Archive -Path "$PortableDir\*" -DestinationPath $ZipPath

Write-Host "=== 4. Génération de l'Installeur Windows ===" -ForegroundColor Cyan
$Iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue
if ($Iscc) {
    & $Iscc.Source "packaging\installer.iss"
} elseif (Get-Command makensis.exe -ErrorAction SilentlyContinue) {
    makensis.exe "packaging\installer.nsi"
} else {
    Write-Warning "ISCC.exe (Inno Setup) et makensis.exe introuvables. Installez Inno Setup pour compiler packaging\installer.iss."
}

Write-Host "=== Terminé ! Artefacts dans dist\ ===" -ForegroundColor Green
Get-ChildItem dist\
