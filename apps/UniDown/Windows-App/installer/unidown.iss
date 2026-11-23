; UniDown installer (Inno Setup 6.6+).
; Build it with installer\build-installer.ps1: that script builds the app,
; draws the artwork and collects the helper programs before compiling this.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppName      "UniDown"
#define AppPublisher "Neowave"
#define AppExe       "unidown.exe"
#define Build        "build"

[Setup]
AppId={{A9173710-FA8D-4358-A929-026480E4D79F}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}

; "All users" -> C:\Program Files\UniDown (needs admin)
; "Only me"   -> %LOCALAPPDATA%\Programs\UniDown (no admin)
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\{#AppName}
DisableDirPage=no
DisableProgramGroupPage=yes
DefaultGroupName={#AppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
; The uninstaller also removes the user's tool copies and settings (see [UninstallDelete]).
UsedUserAreasWarning=no

OutputDir=Output
OutputBaseFilename=UniDown-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
SetupIconFile=..\assets\unidown.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}

WizardStyle=modern dynamic
WizardImageFile={#Build}\wizard-large-100.bmp,{#Build}\wizard-large-150.bmp,{#Build}\wizard-large-200.bmp
WizardSmallImageFile={#Build}\wizard-small-100.bmp,{#Build}\wizard-small-150.bmp,{#Build}\wizard-small-200.bmp
WizardImageBackColor=#0A1F19
; Dark appearance replaces the images with built-in ones unless these are set too.
WizardImageFileDynamicDark={#Build}\wizard-large-100.bmp,{#Build}\wizard-large-150.bmp,{#Build}\wizard-large-200.bmp
WizardSmallImageFileDynamicDark={#Build}\wizard-small-100.bmp,{#Build}\wizard-small-150.bmp,{#Build}\wizard-small-200.bmp
WizardImageBackColorDynamicDark=#0A1F19

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
; yt-dlp, gallery-dl and ffmpeg, so UniDown works straight after installing.
; On first start UniDown copies them to %LOCALAPPDATA%\UniDown\tools, where
; it can keep them up to date without admin rights.
Source: "{#Build}\tools\yt-dlp.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Build}\tools\gallery-dl.exe"; DestDir: "{app}\tools"; Flags: ignoreversion
Source: "{#Build}\tools\ffmpeg.exe"; DestDir: "{app}\tools"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[UninstallDelete]
; The user's copies of the helper programs, and the settings.
; Downloaded videos and images (Downloads\UniDown by default) are kept.
Type: filesandordirs; Name: "{localappdata}\UniDown"
Type: filesandordirs; Name: "{userappdata}\UniDown"
