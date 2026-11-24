; UniTV installer (Inno Setup 6.6+).
; Build it with installer\build-installer.ps1: that script builds the app,
; draws the artwork and fetches the mpv player before compiling this.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppName      "UniTV"
#define AppPublisher "Neowave"
#define AppExe       "unitv.exe"
#define Build        "build"

[Setup]
AppId={{621F31FA-AB74-4263-B8EF-6A791ECACE1F}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}

; "All users" -> C:\Program Files\UniTV (needs admin)
; "Only me"   -> %LOCALAPPDATA%\Programs\UniTV (no admin)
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
; The uninstaller may remove the user's settings (it asks first, see [Code]).
UsedUserAreasWarning=no

OutputDir=Output
OutputBaseFilename=UniTV-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
SetupIconFile=..\assets\unitv.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}

WizardStyle=modern dynamic
WizardImageFile={#Build}\wizard-large-100.bmp,{#Build}\wizard-large-150.bmp,{#Build}\wizard-large-200.bmp
WizardSmallImageFile={#Build}\wizard-small-100.bmp,{#Build}\wizard-small-150.bmp,{#Build}\wizard-small-200.bmp
WizardImageBackColor=#06120E
; Dark appearance replaces the images with built-in ones unless these are set too.
WizardImageFileDynamicDark={#Build}\wizard-large-100.bmp,{#Build}\wizard-large-150.bmp,{#Build}\wizard-large-200.bmp
WizardSmallImageFileDynamicDark={#Build}\wizard-small-100.bmp,{#Build}\wizard-small-150.bmp,{#Build}\wizard-small-200.bmp
WizardImageBackColorDynamicDark=#06120E

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
english.RemoveSettings=Also remove your UniTV settings?%n%nThis deletes your saved IPTV login, favourites, Quick Access channels and watch history. Keep them if you might install UniTV again.%n%nRemove them?

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
; The mpv video player. UniTV looks for it in the "mpv" folder next to unitv.exe.
Source: "{#Build}\mpv\*"; DestDir: "{app}\mpv"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Code]
// After uninstalling, ask whether to delete the user's settings
// (%APPDATA%\UNITV: config.json with the login, library.json with
// favourites and watch history). "No" is the default, so nothing is lost
// by accident. Silent uninstalls keep the settings.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Dir: String;
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;
  Dir := ExpandConstant('{userappdata}\UNITV');
  if UninstallSilent or not DirExists(Dir) then
    Exit;
  if MsgBox(CustomMessage('RemoveSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    DelTree(Dir, True, True, True);
end;
