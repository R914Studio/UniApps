# Builds the UniTV installer:  installer\Output\UniTV-Setup-<version>.exe
#
#   powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
#
# Steps: release build -> installer artwork -> fetch the latest mpv player ->
# Inno Setup compile. Needs Python (Pillow), 7-Zip and Inno Setup 6.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest is much faster without the progress bar
$root = Split-Path -Parent $PSScriptRoot
$here = $PSScriptRoot
$build = Join-Path $here 'build'
$mpv = Join-Path $build 'mpv'
New-Item -ItemType Directory -Force $build | Out-Null

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "UniTV $version"

# --- 1. Release build
Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'cargo build failed' }
} finally {
    Pop-Location
}

# --- 2. Wizard artwork (from assets\icon.png)
python (Join-Path $here 'make_art.py')
if ($LASTEXITCODE) { throw 'make_art.py failed' }

# --- 3. mpv: the latest official Windows build (shinchiro/mpv-winbuild-cmake,
#     the builds mpv.io links to). The plain x86_64 build runs on every 64-bit PC.
$sevenZip = @(
    (Get-Command 7z.exe -ErrorAction SilentlyContinue).Source,
    "$env:ProgramFiles\7-Zip\7z.exe",
    "${env:ProgramFiles(x86)}\7-Zip\7z.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $sevenZip) { throw '7-Zip (7z.exe) not found. Install it from https://www.7-zip.org' }

Write-Host 'Finding the latest mpv build...'
$release = Invoke-RestMethod 'https://api.github.com/repos/shinchiro/mpv-winbuild-cmake/releases/latest'
$asset = $release.assets | Where-Object { $_.name -match '^mpv-x86_64-\d' -and $_.name -like '*.7z' } | Select-Object -First 1
if (-not $asset) { throw 'No mpv x86_64 build found in the latest release' }
Write-Host "Downloading $($asset.name)..."
$archive = Join-Path $build $asset.name
Invoke-WebRequest $asset.browser_download_url -OutFile $archive
Remove-Item -Recurse -Force $mpv -ErrorAction SilentlyContinue
& $sevenZip x $archive "-o$mpv" -y | Out-Null
if ($LASTEXITCODE) { throw '7-Zip could not unpack mpv' }
Remove-Item -Force $archive
if (-not (Test-Path (Join-Path $mpv 'mpv.exe'))) { throw 'mpv.exe not found in the mpv archive' }
# Only what UniTV needs: the player and its shader compiler.
Get-ChildItem $mpv | Where-Object { $_.Name -notin @('mpv.exe', 'd3dcompiler_43.dll') } | Remove-Item -Recurse -Force
Write-Host "mpv: $((& (Join-Path $mpv 'mpv.exe') --version | Select-Object -First 1))"

# --- 4. Compile the installer
$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found. Install it from https://jrsoftware.org/isdl.php' }

& $iscc "/DAppVersion=$version" (Join-Path $here 'unitv.iss')
if ($LASTEXITCODE) { throw 'Inno Setup failed' }
Write-Host "Done: $(Join-Path $here "Output\UniTV-Setup-$version.exe")"
