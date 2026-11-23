# Builds the UniDown installer:  installer\Output\UniDown-Setup-<version>.exe
#
#   powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
#
# Steps: release build -> installer artwork -> fetch the latest helper programs
# (yt-dlp, gallery-dl, ffmpeg) -> Inno Setup compile.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest is much faster without the progress bar
$root = Split-Path -Parent $PSScriptRoot
$here = $PSScriptRoot
$build = Join-Path $here 'build'
$tools = Join-Path $build 'tools'
New-Item -ItemType Directory -Force $tools | Out-Null

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "UniDown $version"

# --- 1. Release build
Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'cargo build failed' }
} finally {
    Pop-Location
}

# --- 2. Artwork (app icon/logo, then the wizard images)
python (Join-Path $root 'assets\make_assets.py')
if ($LASTEXITCODE) { throw 'make_assets.py failed' }
python (Join-Path $here 'make_art.py')
if ($LASTEXITCODE) { throw 'make_art.py failed' }

# --- 3. Helper programs, fresh from their official releases
Write-Host 'Downloading yt-dlp...'
Invoke-WebRequest 'https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe' -OutFile (Join-Path $tools 'yt-dlp.exe')
Write-Host 'Downloading gallery-dl...'
Invoke-WebRequest 'https://github.com/gdl-org/builds/releases/latest/download/gallery-dl_windows.exe' -OutFile (Join-Path $tools 'gallery-dl.exe')
Write-Host 'Downloading ffmpeg (imageio-ffmpeg package)...'
$index = Invoke-RestMethod 'https://pypi.org/pypi/imageio-ffmpeg/json'
$wheel = $index.urls | Where-Object { $_.filename -like '*win_amd64.whl' } | Select-Object -First 1
if (-not $wheel) { throw 'No Windows ffmpeg build found on PyPI' }
$zip = Join-Path $build 'ffmpeg-wheel.zip'
$unpacked = Join-Path $build 'ffmpeg-wheel'
Invoke-WebRequest $wheel.url -OutFile $zip
Remove-Item -Recurse -Force $unpacked -ErrorAction SilentlyContinue
Expand-Archive $zip $unpacked
$exe = Get-ChildItem -Recurse $unpacked -Filter 'ffmpeg*.exe' | Select-Object -First 1
if (-not $exe) { throw 'ffmpeg.exe not found in the package' }
Copy-Item $exe.FullName (Join-Path $tools 'ffmpeg.exe') -Force
Remove-Item -Recurse -Force $unpacked, $zip

# --- 4. Compile the installer
$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found. Install it from https://jrsoftware.org/isdl.php' }

& $iscc "/DAppVersion=$version" (Join-Path $here 'unidown.iss')
if ($LASTEXITCODE) { throw 'Inno Setup failed' }
Write-Host "Done: $(Join-Path $here "Output\UniDown-Setup-$version.exe")"
