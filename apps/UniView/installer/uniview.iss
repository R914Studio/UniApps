; UniView installer (Inno Setup 6.6+).
; Build it with installer\build-installer.ps1 - that script builds the app,
; renders the artwork and generates build\assoc-*.iss before compiling this.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppName      "UniView"
#define AppPublisher "Neowave"
#define AppExe       "uniview.exe"
#define AppRegKey    "Software\Neowave\UniView"
#define Art          "build"

[Setup]
AppId={{8F3C2A71-5B4E-4D2A-9C61-2E7B9A4D0F13}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}

; "All users" -> C:\Program Files\UniView (default, needs admin)
; "Only me"   -> %LOCALAPPDATA%\Programs\UniView (no admin)
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
DefaultDirName={autopf}\{#AppName}
DisableDirPage=no
DisableProgramGroupPage=yes
DefaultGroupName={#AppName}

ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
ChangesAssociations=yes
CloseApplications=yes

OutputDir=Output
OutputBaseFilename=UniView-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes

SetupIconFile={#Art}\uniview.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern dynamic
WizardImageFile={#Art}\wizard-large-100.bmp,{#Art}\wizard-large-150.bmp,{#Art}\wizard-large-200.bmp
WizardSmallImageFile={#Art}\wizard-small-100.bmp,{#Art}\wizard-small-150.bmp,{#Art}\wizard-small-200.bmp
WizardImageBackColor=#0A1F19
; Dark appearance replaces the images with built-in ones unless these are set too.
WizardImageFileDynamicDark={#Art}\wizard-large-100.bmp,{#Art}\wizard-large-150.bmp,{#Art}\wizard-large-200.bmp
WizardSmallImageFileDynamicDark={#Art}\wizard-small-100.bmp,{#Art}\wizard-small-150.bmp,{#Art}\wizard-small-200.bmp
WizardImageBackColorDynamicDark=#0A1F19

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WizardSelectTasks=Shortcuts and File Types
SelectTasksDesc=Choose shortcuts and which image types UniView should open.
SelectTasksLabel2=Untick any image type you don't want UniView to open, then click Next.

[CustomMessages]
english.AssocGroup=File types to open with UniView:
english.OpenDefaults=Open Windows "Default apps" to make UniView the default viewer (one click on "Set default")

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
#include "build\assoc-tasks.iss"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; --- The app itself: "Open with" entry, App Paths, and Default Apps registration
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"",0"
Root: HKA; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Neowave"; Flags: uninsdeletekeyifempty
Root: HKA; Subkey: "{#AppRegKey}"; Flags: uninsdeletekey
Root: HKA; Subkey: "{#AppRegKey}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"
Root: HKA; Subkey: "{#AppRegKey}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Fast, fully offline image viewer"
Root: HKA; Subkey: "{#AppRegKey}\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\{#AppExe}"",0"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#AppName}"; ValueData: "{#AppRegKey}\Capabilities"; Flags: uninsdeletevalue

; --- One ProgID per file type, plus "Open with" and Default Apps entries per extension
#include "build\assoc-registry.iss"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent
Filename: "ms-settings:defaultapps?registeredAppMachine={#AppName}"; Description: "{cm:OpenDefaults}"; Flags: shellexec nowait postinstall skipifsilent; Check: ShowDefaults(True)
Filename: "ms-settings:defaultapps?registeredAppUser={#AppName}"; Description: "{cm:OpenDefaults}"; Flags: shellexec nowait postinstall skipifsilent; Check: ShowDefaults(False)

[Code]
// The "Default apps" shortcut is only offered when file types were registered,
// and points at the machine-wide or per-user registration to match the install mode.
function ShowDefaults(ForAdmin: Boolean): Boolean;
begin
  Result := WizardIsTaskSelected('assoc') and (IsAdminInstallMode = ForAdmin);
end;
