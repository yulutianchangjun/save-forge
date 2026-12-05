# Package the Tauri release into a portable zip next to the installer.
# Usage: powershell -File tools/package_release.ps1 -Version 0.3.0
param(
    [string]$Version = "0.3.0",
    [string]$ReleaseDir = "E:/mhw-build-target/release",
    [string]$ProjectDir = (Split-Path -Parent $PSScriptRoot)
)

$exe = Join-Path $ReleaseDir "mhw-save-forge.exe"
if (-not (Test-Path $exe)) {
    throw "build first: $exe not found"
}

$stage = Join-Path $ReleaseDir "portable"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null

Copy-Item $exe $stage
Copy-Item (Join-Path $ProjectDir "README.md") $stage
Copy-Item (Join-Path $ProjectDir "LICENSE") $stage

$zip = Join-Path $ReleaseDir "SAVE-FORGE_${Version}_portable.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $zip

Write-Host "portable zip: $zip"
