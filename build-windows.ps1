# Builds dist-windows\Kintree-<version>-windows-x64.zip and its SHA-256 checksum.
# usage: powershell -ExecutionPolicy Bypass -File build-windows.ps1 [version]
param([string]$Version = "0.1.0")
$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot
$Out = Join-Path $Root "dist-windows"
$Stage = Join-Path $Out "Kintree-$Version"
$Zip = Join-Path $Out "Kintree-$Version-windows-x64.zip"

Push-Location $Root
$env:RUSTFLAGS = "-C target-feature=+crt-static"   # runs without the VC++ runtime installed
cargo build --release
$code = $LASTEXITCODE
$env:RUSTFLAGS = $null
Pop-Location
if ($code -ne 0) { throw "cargo build failed ($code)" }

Remove-Item -Recurse -Force $Stage, $Zip -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $Stage | Out-Null
Copy-Item "$Root\target\release\kintree.exe" "$Stage\Kintree.exe"
Copy-Item "$Root\LICENSE", "$Root\assets\Inter-LICENSE.txt" $Stage
Compress-Archive $Stage $Zip
Remove-Item -Recurse -Force $Stage

$hash = (Get-FileHash $Zip -Algorithm SHA256).Hash.ToLower()
"$hash  $(Split-Path $Zip -Leaf)" | Set-Content "$Out\SHA256SUMS-$Version-windows.txt" -Encoding ascii
Write-Host "done: $Zip"
