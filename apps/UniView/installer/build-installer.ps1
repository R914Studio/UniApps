# Builds the UniView installer:  installer\Output\UniView-Setup-<version>.exe
#
#   powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
#
# Steps: release build -> installer artwork -> file-type tables -> Inno Setup compile.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$here = $PSScriptRoot
$build = Join-Path $here 'build'
New-Item -ItemType Directory -Force $build | Out-Null

# --- File types offered in the installer. One row = one checkbox.
#     Name (task id), description, ProgID friendly name, extensions, checked by default
$types = @(
    @{ Id = 'jpeg'; Label = 'JPEG';           Desc = 'JPEG image';           Ext = 'jpg jpeg jpe jfif'; On = $true },
    @{ Id = 'png';  Label = 'PNG / APNG';     Desc = 'PNG image';            Ext = 'png apng';          On = $true },
    @{ Id = 'gif';  Label = 'GIF';            Desc = 'GIF image';            Ext = 'gif';               On = $true },
    @{ Id = 'webp'; Label = 'WebP';           Desc = 'WebP image';           Ext = 'webp';              On = $true },
    @{ Id = 'bmp';  Label = 'Bitmap';         Desc = 'Bitmap image';         Ext = 'bmp dib';           On = $true },
    @{ Id = 'tiff'; Label = 'TIFF';           Desc = 'TIFF image';           Ext = 'tif tiff';          On = $true },
    @{ Id = 'svg';  Label = 'SVG';            Desc = 'SVG vector image';     Ext = 'svg svgz';          On = $true },
    @{ Id = 'ico';  Label = 'Icon / cursor';  Desc = 'Icon';                 Ext = 'ico cur';           On = $true },
    @{ Id = 'tga';  Label = 'Targa';          Desc = 'Targa image';          Ext = 'tga';               On = $true },
    @{ Id = 'pnm';  Label = 'Netpbm';         Desc = 'Netpbm image';         Ext = 'pnm pbm pgm ppm pam'; On = $true },
    @{ Id = 'qoi';  Label = 'QOI';            Desc = 'QOI image';            Ext = 'qoi';               On = $true },
    @{ Id = 'dds';  Label = 'DirectDraw Surface'; Desc = 'DDS texture';      Ext = 'dds';               On = $true },
    @{ Id = 'hdr';  Label = 'Radiance HDR';   Desc = 'HDR image';            Ext = 'hdr';               On = $true },
    @{ Id = 'exr';  Label = 'OpenEXR';        Desc = 'OpenEXR image';        Ext = 'exr';               On = $true },
    @{ Id = 'ff';   Label = 'Farbfeld';       Desc = 'Farbfeld image';       Ext = 'ff';                On = $true }
)

# --- 1. Release build
Push-Location $root
try {
    cargo build --release
    if ($LASTEXITCODE) { throw 'cargo build failed' }

    # --- 2. Artwork (icon + wizard images), rendered from the logo SVGs
    cargo run --release --example installer_art -- $build
    if ($LASTEXITCODE) { throw 'installer art generation failed' }

    $version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' |
        Select-Object -First 1).Matches[0].Groups[1].Value
} finally { Pop-Location }

# --- 3. Generate the task list and registry entries from the table above
$tasks = @(
    'Name: "assoc"; Description: "Register UniView for these image types (shows it under ""Open with"")"; GroupDescription: "{cm:AssocGroup}"'
)
$reg = @()
foreach ($t in $types) {
    $exts = $t.Ext -split ' '
    $shown = ($exts | ForEach-Object { ".$_" }) -join '  '
    $flags = if ($t.On) { '' } else { '; Flags: unchecked' }
    $tasks += "Name: ""assoc\$($t.Id)""; Description: ""$($t.Label)   ($shown)""; GroupDescription: ""{cm:AssocGroup}""$flags"

    $task = "Tasks: assoc\$($t.Id)"
    $prog = "UniView.$($t.Id)"
    $reg += "Root: HKA; Subkey: ""Software\Classes\$prog""; ValueType: string; ValueName: """"; ValueData: ""$($t.Desc)""; Flags: uninsdeletekey; $task"
    $reg += "Root: HKA; Subkey: ""Software\Classes\$prog\DefaultIcon""; ValueType: string; ValueName: """"; ValueData: """"""{app}\{#AppExe}"""",0""; $task"
    $reg += "Root: HKA; Subkey: ""Software\Classes\$prog\shell\open\command""; ValueType: string; ValueName: """"; ValueData: """"""{app}\{#AppExe}"""" """"%1""""""; $task"
    foreach ($e in $exts) {
        $reg += "Root: HKA; Subkey: ""Software\Classes\.$e\OpenWithProgids""; ValueType: string; ValueName: ""$prog""; ValueData: """"; Flags: uninsdeletevalue; $task"
        $reg += "Root: HKA; Subkey: ""Software\Classes\Applications\{#AppExe}\SupportedTypes""; ValueType: string; ValueName: "".$e""; ValueData: """"; $task"
        $reg += "Root: HKA; Subkey: ""{#AppRegKey}\Capabilities\FileAssociations""; ValueType: string; ValueName: "".$e""; ValueData: ""$prog""; $task"
    }
}
Set-Content -Path (Join-Path $build 'assoc-tasks.iss') -Value $tasks -Encoding ascii
Set-Content -Path (Join-Path $build 'assoc-registry.iss') -Value $reg -Encoding ascii

# --- 4. Compile
$iscc = @(
    (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source,
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found. Install it from https://jrsoftware.org/isdl.php' }

& $iscc "/DAppVersion=$version" (Join-Path $here 'uniview.iss')
if ($LASTEXITCODE) { throw 'Inno Setup compile failed' }

Get-Item (Join-Path $here "Output\UniView-Setup-$version.exe")
