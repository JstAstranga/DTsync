$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$srcExe = Join-Path $root "target\release\dtsync.exe"
$dist = Join-Path $root "dist"
$portable = Join-Path $dist "DTSync-Portable"
$destExe = Join-Path $portable "DTSync.exe"

Write-Host "Copying fresh release binary..."
Copy-Item $srcExe $destExe -Force

$webCache = Join-Path $portable "DTSync.exe.WebView2"
if (Test-Path $webCache) {
    Remove-Item $webCache -Recurse -Force
}

$zip1 = Join-Path $dist "DTSync-Portable-v1.0.zip"
$zip2 = Join-Path $dist "DTSync-V1.0 Portable.zip"

if (Test-Path $zip1) { Remove-Item $zip1 -Force }
if (Test-Path $zip2) { Remove-Item $zip2 -Force }

Write-Host "Compressing ZIP archive..."
Compress-Archive -Path "$portable\*" -DestinationPath $zip1 -CompressionLevel Optimal
Copy-Item $zip1 $zip2 -Force

Write-Host "SUCCESS! Archive created:"
Get-ChildItem -Path $dist -Filter "*.zip" | Select-Object Name, Length, LastWriteTime
