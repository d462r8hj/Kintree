# Builds dist-windows\Kintree-<version>-windows-x64.msi (all-users installer of the native WinUI app, Program Files).
# Needs the WiX Toolset 5:  dotnet tool install --global wix --version 5.0.2
#                           wix extension add -g WixToolset.UI.wixext/5.0.2
# usage: powershell -ExecutionPolicy Bypass -File build-msi.ps1 [version]   (version = x.y.z, numeric)
param([string]$Version = "0.2.0", [string]$Wix = "wix")
$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot
$Out = Join-Path $Root "dist-windows"
$Stage = Join-Path $Out "msi-source"

# 1. program: the native WinUI app with the core DLL (windows\build.ps1 -Publish)
& powershell -NoProfile -ExecutionPolicy Bypass -File "$Root\windows\build.ps1" -Publish
if ($LASTEXITCODE -ne 0) { throw "windows\build.ps1 failed ($LASTEXITCODE)" }
$Publish = Join-Path $Root "target\winui-publish\win-x64"

Remove-Item -Recurse -Force $Stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $Stage | Out-Null
Copy-Item "$Publish\*" $Stage -Recurse
Copy-Item "$Root\LICENSE" $Stage

# 2. license text as RTF for the installer's license page
function ConvertTo-Rtf([string]$Text) {
    $sb = New-Object Text.StringBuilder '{\rtf1\ansi\deff0{\fonttbl{\f0 Segoe UI;}}\f0\fs20 '
    foreach ($ch in $Text.ToCharArray()) {
        if ($ch -eq "`n") { [void]$sb.Append('\par ') }
        elseif ($ch -eq "`r") { }
        elseif ($ch -eq '\' -or $ch -eq '{' -or $ch -eq '}') { [void]$sb.Append('\' + $ch) }
        elseif ([int]$ch -gt 127) { [void]$sb.Append('\u' + [int]$ch + '?') }
        else { [void]$sb.Append($ch) }
    }
    [void]$sb.Append('}')
    $sb.ToString()
}
$Rtf = Join-Path $env:TEMP "kintree-license.rtf"
[IO.File]::WriteAllText($Rtf, (ConvertTo-Rtf ([IO.File]::ReadAllText("$Root\LICENSE"))), [Text.Encoding]::ASCII)

# 3. MSI
$Msi = Join-Path $Out "Kintree-$Version-windows-x64.msi"
Remove-Item $Msi -ErrorAction SilentlyContinue
& $Wix build "$Root\installer\Kintree.wxs" -arch x64 -ext WixToolset.UI.wixext -culture en-US `
    -d Version=$Version -d SourceDir=$Stage -d LicenseRtf=$Rtf -o $Msi
if ($LASTEXITCODE -ne 0) { throw "wix build failed ($LASTEXITCODE)" }
Remove-Item -Recurse -Force $Stage
Remove-Item $Rtf

$hash = (Get-FileHash $Msi -Algorithm SHA256).Hash.ToLower()
"$hash  $(Split-Path $Msi -Leaf)" | Set-Content "$Out\SHA256SUMS-$Version-msi.txt" -Encoding ascii
Write-Host "done: $Msi"
