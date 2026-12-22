param(
    [switch]$Rebuild,
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$cargoTomlPath = Join-Path $root "Cargo.toml"

if (-not (Test-Path $cargoTomlPath)) {
    throw "Cargo.toml not found at $cargoTomlPath"
}

$cargoContent = Get-Content -Path $cargoTomlPath -Raw -Encoding UTF8
$versionMatch = [regex]::Match($cargoContent, '(?m)^version\s*=\s*"([^"]+)"')
if (-not $versionMatch.Success) {
    throw "Could not parse package version from Cargo.toml"
}
$version = $versionMatch.Groups[1].Value

if ($Rebuild) {
    Write-Host "Building frontend + Rust release binary..."
    Push-Location (Join-Path $root "frontend")
    if (-not $SkipTests) {
        npm test
        if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Frontend tests failed" }
    }
    npm run build
    if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Frontend build failed" }
    Pop-Location

    Push-Location $root
    if (-not $SkipTests) {
        cargo clippy --all-targets -- -D warnings
        if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Cargo clippy failed" }
        cargo test
        if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Cargo tests failed" }
    }
    cargo build --release
    if ($LASTEXITCODE -ne 0) { Pop-Location; throw "Cargo release build failed" }
    Pop-Location
}

$srcExe = Join-Path $root "target\release\dtsync.exe"
if (-not (Test-Path $srcExe)) {
    throw "Missing release binary: $srcExe. Run 'cargo build --release' (or pass -Rebuild)."
}

$toolsSrc = Join-Path $root "tools"
$requiredTools = @(
    "adb.exe",
    "AdbWinApi.dll",
    "AdbWinUsbApi.dll",
    "scrcpy.exe",
    "scrcpy-server",
    "SDL3.dll",
    "avcodec-63.dll",
    "avformat-63.dll",
    "avutil-61.dll",
    "swresample-7.dll",
    "libusb-1.0.dll",
    "LICENSE.txt"
)

foreach ($toolFile in $requiredTools) {
    $p = Join-Path $toolsSrc $toolFile
    if (-not (Test-Path $p)) {
        throw "Missing required runtime tool in tools/: $toolFile"
    }
}

function Write-ToolsManifest {
    param([string]$ToolsDir)
    $resolvedRoot = (Resolve-Path $ToolsDir).Path
    $manifestPath = Join-Path $resolvedRoot "manifest.sha256"
    $files = Get-ChildItem -Path $resolvedRoot -Recurse -File | Where-Object {
        $_.FullName -ne $manifestPath
    } | Sort-Object { $_.FullName.Substring($resolvedRoot.Length + 1).Replace('\', '/') }
    $lines = foreach ($f in $files) {
        $rel = $f.FullName.Substring($resolvedRoot.Length + 1).Replace('\', '/')
        $hashHex = (Get-FileHash -Path $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hashHex *$rel"
    }
    $content = ($lines -join "`n") + "`n"
    [System.IO.File]::WriteAllText($manifestPath, $content, [System.Text.UTF8Encoding]::new($false))
}

$dist = Join-Path $root "dist"
New-Item -ItemType Directory -Path $dist -Force | Out-Null

# Remove legacy/stale artifacts in dist/
$stalePaths = @(
    (Join-Path $dist "KrosmoSync-Portable"),
    (Join-Path $dist "KrosmoSync.exe"),
    (Join-Path $dist "DTSync-V1.0 Portable.zip"),
    (Join-Path $dist "DTSync-Portable-v1.0.zip"),
    (Join-Path $dist "DTSync-Portable-v1.0.1.zip"),
    (Join-Path $dist "DTSync-Portable-v1.0.2.zip"),
    (Join-Path $dist "DTSync-Portable-v1.0.3.zip"),
    (Join-Path $dist "DTSync-Portable-v1.1.0.zip"),
    (Join-Path $dist "DTSync-Portable-v1.2.0.zip"),
    (Join-Path $dist "DTSync-Portable-v0.1.0.zip"),
    (Join-Path $dist "DTSync-Portable-v1.3.0.zip"),
    (Join-Path $dist "DTSync-Portable-v1.4.0.zip")
)
foreach ($stale in $stalePaths) {
    if (Test-Path $stale) {
        Remove-Item $stale -Recurse -Force
    }
}

$readmeText = @"
=====================================================================
                   DTSYNC - MULTI-COMPTES DOFUS TOUCH
=====================================================================
Version : $version (Portable Autonome)
Compatibilite : PC Windows 10 / 11 (64-bit) + Android uniquement
                (Les appareils iOS iPhone / iPad ne sont pas supportes)

1. PREREQUIS :
   - Sur votre appareil Android : activez le "Debogage USB" dans
     Parametres > A propos > appuyez 7 fois sur Numero de version >
     Options pour les developpeurs > Debogage USB.
   - Installez l'application officielle DOFUS Touch depuis le Google
     Play Store sur votre appareil (aucune modification d'APK, aucun
     moteur Java requis).

2. MULTI-COMPTES 100% OFFICIELS (PROFILS NATIFS ANDROID) :
   - Compte 1 : Profil Principal (User 0, Play Store officiel).
   - Compte 2 : Island / Profil Pro (profil professionnel Android).
   - Compte 3 : Clone integre / Dual App constructeur (Xiaomi, OnePlus,
     OPPO, Honor, Samsung) ou Dossier Securise Samsung (User 150).
   - 4+ comptes : branchez un 2e appareil Android (USB ou Wi-Fi) et
     gerez toute votre flotte depuis le meme tableau de bord.
   - Cliquez sur "Guide comptes" dans DTSync pour le tutoriel pas a pas.

3. DEMARRAGE RAPIDE :
   - Gardez le dossier "tools" a cote de "DTSync.exe".
   - Lancez "DTSync.exe".
   - Branchez votre appareil en USB (acceptez l'autorisation a l'ecran)
     ou connectez-le sans fil via "Connecter via Wi-Fi" (QR Code / USB).
   - DTSync detecte automatiquement vos profils Android officiels :
     cliquez sur "Lancer Tous les Comptes".

4. RACCOURCIS CLAVIER & SOURIS :
   - Touche carre (²) / boutons lateraux souris : compte suivant / precedent
   - F1 - F8 : focus direct sur chaque compte pret (personnalisable)
   - Alt + O : eteindre / rallumer l'ecran physique de la tablette

5. CHARTE FAIR-PLAY :
   - 100% materiel Android reel, 100% APK officiel Play Store intact.
   - Zero emulateur, zero bot, zero macro, zero clonage d'APK.
   - 1 clic / 1 touche = 1 action humaine sur une seule fenetre active.
=====================================================================
"@

# Build clean isolated staging directory (never polluted by runtime cache or WebView2 state)
$staging = Join-Path $dist "_staging_portable"
if (Test-Path $staging) {
    Remove-Item $staging -Recurse -Force
}
$stagingTools = Join-Path $staging "tools"
New-Item -ItemType Directory -Path $stagingTools -Force | Out-Null

Copy-Item $srcExe (Join-Path $staging "DTSync.exe") -Force
$iconSrc = Join-Path $root "assets\app.ico"
if (Test-Path $iconSrc) {
    Copy-Item $iconSrc (Join-Path $staging "app.ico") -Force
}
foreach ($toolFile in $requiredTools) {
    Copy-Item (Join-Path $toolsSrc $toolFile) (Join-Path $stagingTools $toolFile) -Force
}
$toolsReadme = Join-Path $toolsSrc "README.md"
if (Test-Path $toolsReadme) {
    Copy-Item $toolsReadme (Join-Path $stagingTools "README.md") -Force
}
Write-ToolsManifest -ToolsDir $stagingTools
$licenseFile = Join-Path $root "LICENSE"
if (Test-Path $licenseFile) {
    Copy-Item $licenseFile (Join-Path $staging "LICENSE") -Force
}
[System.IO.File]::WriteAllText((Join-Path $staging "README_DEMARRAGE.txt"), $readmeText, [System.Text.UTF8Encoding]::new($false))

# Also synchronize clean local runnable folder dist\DTSync-Portable
$portable = Join-Path $dist "DTSync-Portable"
$portableExe = Join-Path $portable "DTSync.exe"
Get-Process -Name "DTSync" -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -eq $portableExe
} | ForEach-Object {
    Write-Host "Stopping running DTSync.exe (PID $($_.Id)) before updating local portable folder..."
    $_ | Stop-Process -Force
    Start-Sleep -Milliseconds 500
}
$portableTools = Join-Path $portable "tools"
New-Item -ItemType Directory -Path $portableTools -Force | Out-Null
Get-Process -Name "adb" -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -eq (Join-Path $portableTools "adb.exe")
} | ForEach-Object {
    Write-Host "Stopping local portable adb.exe daemon (PID $($_.Id))..."
    & $_.Path kill-server 2>$null | Out-Null
    Start-Sleep -Milliseconds 400
    if (-not $_.HasExited) { $_ | Stop-Process -Force -ErrorAction SilentlyContinue }
}
Get-Process -Name "scrcpy" -ErrorAction SilentlyContinue | Where-Object {
    $_.Path -eq (Join-Path $portableTools "scrcpy.exe")
} | ForEach-Object {
    Write-Host "Stopping lingering portable scrcpy.exe (PID $($_.Id))..."
    $_ | Stop-Process -Force -ErrorAction SilentlyContinue
}
foreach ($junk in @("cache", "DTSync.exe.WebView2", "dtsync_emerald.ico", "LANCER_DTSYNC.bat")) {
    $jp = Join-Path $portable $junk
    if (Test-Path $jp) { Remove-Item $jp -Recurse -Force -ErrorAction SilentlyContinue }
}
Copy-Item $srcExe (Join-Path $portable "DTSync.exe") -Force
if (Test-Path $iconSrc) {
    Copy-Item $iconSrc (Join-Path $portable "app.ico") -Force
}
foreach ($toolFile in $requiredTools) {
    $srcTool = Join-Path $toolsSrc $toolFile
    $dstTool = Join-Path $portableTools $toolFile
    $needsCopy = -not (Test-Path $dstTool)
    if (-not $needsCopy) {
        $srcHash = (Get-FileHash -Path $srcTool -Algorithm SHA256).Hash
        $dstHash = (Get-FileHash -Path $dstTool -Algorithm SHA256).Hash
        $needsCopy = ($srcHash -ne $dstHash)
    }
    if ($needsCopy) {
        Copy-Item $srcTool $dstTool -Force
    }
}
foreach ($obsoleteTool in @("jre", "APKEditor.jar", "uber-apk-signer.jar")) {
    $obsoletePath = Join-Path $portableTools $obsoleteTool
    if (Test-Path $obsoletePath) {
        Remove-Item $obsoletePath -Recurse -Force -ErrorAction SilentlyContinue
    }
}
if (Test-Path $toolsReadme) {
    Copy-Item $toolsReadme (Join-Path $portableTools "README.md") -Force
}
Write-ToolsManifest -ToolsDir $portableTools
[System.IO.File]::WriteAllText((Join-Path $portable "README_DEMARRAGE.txt"), $readmeText, [System.Text.UTF8Encoding]::new($false))

$zipPath = Join-Path $dist "DTSync-Portable-v$version.zip"
if (Test-Path $zipPath) { Remove-Item $zipPath -Force }

Write-Host "Compressing clean ZIP archive ($zipPath)..."
Compress-Archive -Path "$staging\*" -DestinationPath $zipPath -CompressionLevel Optimal
Remove-Item $staging -Recurse -Force

# Self-verify ZIP contains zero APKs, zero JAR/JRE/keystore files, zero runtime cache, and zero WebView2 data
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zipReader = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
try {
    $entries = $zipReader.Entries | ForEach-Object { $_.FullName.Replace('\', '/') }
    $forbiddenEntries = $entries | Where-Object {
        $_ -ne 'tools/manifest.sha256' -and $_ -match '(?i)(\.apk$|\.apks$|\.aab$|\.xapk$|\.jar$|(^|/)jre/|clone_keystore|\.WebView2/|cache/|/logs/|\.log$)'
    }
    if ($forbiddenEntries) {
        throw "Packaging safety check FAILED: forbidden files found in ZIP: $($forbiddenEntries -join ', ')"
    }
    if (-not ($entries -contains 'tools/manifest.sha256')) {
        throw "Packaging safety check FAILED: tools/manifest.sha256 missing from ZIP"
    }
    Write-Host "Safety audit PASSED: $($entries.Count) entries, tools/manifest.sha256 verified, 0 APK/JAR/JRE/cache/WebView2 files."
} finally {
    $zipReader.Dispose()
}

$hash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$item = Get-Item $zipPath
$sumsPath = Join-Path $dist "SHA256SUMS.txt"
[System.IO.File]::WriteAllText($sumsPath, "$hash *$($item.Name)`n", [System.Text.UTF8Encoding]::new($false))
Write-Host "SUCCESS! Archive created:"
Write-Host "  File   : $($item.FullName)"
Write-Host "  Size   : $([math]::Round($item.Length / 1MB, 2)) MB ($($item.Length) bytes)"
Write-Host "  SHA256 : $hash"
Write-Host "  Sums   : $sumsPath"
