# Builds the UniSafe installer:  installer\Output\UniSafe-Setup-<version>.exe
#
#   powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
#
# Steps: release build -> wizard artwork -> fetch the official WinFsp driver
# installer (checking its signature) -> Inno Setup compile.
# Needs Python (Pillow) and Inno Setup 6.

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$root = Split-Path -Parent $PSScriptRoot
$here = $PSScriptRoot
$build = Join-Path $here 'build'
New-Item -ItemType Directory -Force $build | Out-Null

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
Write-Host "UniSafe $version"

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

# --- 3. WinFsp: the latest official release, signature checked
$msi = Join-Path $build 'winfsp.msi'
Write-Host 'Downloading WinFsp...'
$release = Invoke-RestMethod 'https://api.github.com/repos/winfsp/winfsp/releases/latest'
$asset = $release.assets | Where-Object { $_.name -like 'winfsp-*.msi' } | Select-Object -First 1
if (-not $asset) { throw 'No WinFsp installer found in the latest release' }
Invoke-WebRequest $asset.browser_download_url -OutFile $msi
$sig = Get-AuthenticodeSignature $msi
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch 'NAVIMATICS') {
    throw "WinFsp installer signature is not valid ($($sig.Status))"
}
Write-Host "WinFsp: $($asset.name), signed by Navimatics"

# --- 4. Compile the installer
$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found. Install it from https://jrsoftware.org/isdl.php' }

& $iscc "/DAppVersion=$version" (Join-Path $here 'unisafe.iss')
if ($LASTEXITCODE) { throw 'Inno Setup failed' }
Write-Host "Done: $(Join-Path $here "Output\UniSafe-Setup-$version.exe")"
