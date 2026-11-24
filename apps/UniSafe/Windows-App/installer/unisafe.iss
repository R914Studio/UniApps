; UniSafe installer (Inno Setup 6.6+).
; Build it with installer\build-installer.ps1: that script builds the app,
; draws the artwork and fetches the WinFsp driver installer before compiling this.
;
; The installer:
;   - installs UniSafe for all users (admin: the WinFsp driver needs it),
;   - installs the WinFsp driver if it's missing (for the safe's drive letter),
;   - runs UniSafe's setup at the end: create the safe (location, the size of
;     each section, the three passwords) or use an existing safe file,
;   - on uninstall asks whether to delete the safe permanently (default No).

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#define AppName      "UniSafe"
#define AppPublisher "Neowave"
#define AppExe       "unisafe.exe"
#define Build        "build"

[Setup]
AppId={{9C606C90-7452-4C7C-B111-F2C5EAE3C832}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}

PrivilegesRequired=admin
DefaultDirName={autopf}\{#AppName}
DisableDirPage=no
DisableProgramGroupPage=yes
DefaultGroupName={#AppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
UsedUserAreasWarning=no

OutputDir=Output
OutputBaseFilename=UniSafe-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
SetupIconFile=..\assets\unisafe.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}

WizardStyle=modern dynamic
WizardImageFile={#Build}\wizard-large-100.bmp,{#Build}\wizard-large-150.bmp,{#Build}\wizard-large-200.bmp
WizardSmallImageFile={#Build}\wizard-small-100.bmp,{#Build}\wizard-small-150.bmp,{#Build}\wizard-small-200.bmp
WizardImageBackColor=#06120E
WizardImageFileDynamicDark={#Build}\wizard-large-100.bmp,{#Build}\wizard-large-150.bmp,{#Build}\wizard-large-200.bmp
WizardSmallImageFileDynamicDark={#Build}\wizard-small-100.bmp,{#Build}\wizard-small-150.bmp,{#Build}\wizard-small-200.bmp
WizardImageBackColorDynamicDark=#06120E

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
english.InstallingDriver=Installing the WinFsp driver (for the safe's drive letter)…
english.SettingUp=Setting up your safe…
english.DeleteSafe=Also permanently delete your safe?%n%nEvery file in both sections will be destroyed and can't be recovered.%n%nChoose No to keep the safe, so you can open it again if you reinstall UniSafe.
english.SafeNotFound=The safe file wasn't found (it may be on a drive that isn't connected), so it was not deleted. UniSafe's settings were removed.
english.SafeNotDeleted=The safe file couldn't be deleted. Close any program that might be using it and delete it yourself.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Build}\winfsp.msi"; DestDir: "{tmp}"; Flags: deleteafterinstall; Check: not WinFspInstalled

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "msiexec.exe"; Parameters: "/i ""{tmp}\winfsp.msi"" /qn /norestart"; StatusMsg: "{cm:InstallingDriver}"; Flags: waituntilterminated; Check: not WinFspInstalled
; Setup runs as the person installing (not as the admin account), so the
; safe's settings are stored for them. It does nothing if a safe is already set up.
Filename: "{app}\{#AppExe}"; Parameters: "--setup"; StatusMsg: "{cm:SettingUp}"; Flags: runasoriginaluser waituntilterminated

[Code]
function WinFspInstalled: Boolean;
begin
  Result := RegValueExists(HKLM32, 'SOFTWARE\WinFsp', 'InstallDir');
end;

// Before UniSafe's files are removed: ask whether to destroy the safe too.
// "No" is the default. WinFsp stays installed (other programs may use it).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Code: Integer;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  if UninstallSilent then
    Exit;
  if MsgBox(CustomMessage('DeleteSafe'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then
    Exit;
  if Exec(ExpandConstant('{app}\{#AppExe}'), '--destroy-safe', '', SW_HIDE, ewWaitUntilTerminated, Code) then
  begin
    if Code = 2 then
      MsgBox(CustomMessage('SafeNotFound'), mbInformation, MB_OK)
    else if Code <> 0 then
      MsgBox(CustomMessage('SafeNotDeleted'), mbError, MB_OK);
  end;
end;
