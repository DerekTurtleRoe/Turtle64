; Inno Setup script for Turtle64.
; Build:  iscc /DAppVersion=0.1.0 packaging\windows\turtle64.iss
; Expects target\release\turtle64.exe and turtle64-cli.exe (see release.yml).

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\release"
#endif

#ifdef Nightly
  #define AppName "Turtle64 Nightly"
  #define AppGuid "{{3871779B-560C-4DC4-A5D8-C3D38D20CB0F}"
#elif defined(PreAlpha)
  #define AppName "Turtle64 Pre-alpha"
  #define AppGuid "{{8F5A41D0-3E65-4F39-AF66-D283D5988152}"
#else
  #define AppName "Turtle64"
  #define AppGuid "{{6F0B1B7E-3B8D-4F6C-9A57-7C64D1C2E164}"
#endif
#define AppExe "turtle64.exe"

[Setup]
; Fixed GUID: keep it stable across releases so upgrades replace the old install.
AppId={#AppGuid}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Derek Turtle
AppPublisherURL=https://github.com/derekturtleroe/Turtle64
AppSupportURL=https://github.com/derekturtleroe/Turtle64/issues
AppUpdatesURL=https://github.com/derekturtleroe/Turtle64/releases
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
SetupIconFile=..\..\assets\icons\turtle64.ico
LicenseFile=..\..\LICENSE.md
OutputDir=..\..\dist
OutputBaseFilename=turtle64-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
; Per-user by default: Turtle64 keeps its bootcodes folder beside the exe,
; which must stay writable. Users may still choose an all-users install.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=no
ChangesEnvironment=yes
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "addtopath"; Description: "Add the command-line tool (turtle64-cli) to PATH"; GroupDescription: "Command line:"; Flags: unchecked

[Files]
Source: "{#BinDir}\turtle64.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\turtle64-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  EnvKeyUser = 'Environment';
  EnvKeyMachine = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';

function EnvRoot(): Integer;
begin
  if IsAdminInstallMode then Result := HKEY_LOCAL_MACHINE else Result := HKEY_CURRENT_USER;
end;

function EnvKey(): String;
begin
  if IsAdminInstallMode then Result := EnvKeyMachine else Result := EnvKeyUser;
end;

procedure AddToPath();
var
  Paths: String;
begin
  if not RegQueryStringValue(EnvRoot(), EnvKey(), 'Path', Paths) then Paths := '';
  if Pos(';' + Uppercase(ExpandConstant('{app}')) + ';', ';' + Uppercase(Paths) + ';') > 0 then exit;
  if (Paths <> '') and (Copy(Paths, Length(Paths), 1) <> ';') then Paths := Paths + ';';
  RegWriteExpandStringValue(EnvRoot(), EnvKey(), 'Path', Paths + ExpandConstant('{app}'));
end;

procedure RemoveFromPath();
var
  Paths, App: String;
  P: Integer;
begin
  if not RegQueryStringValue(EnvRoot(), EnvKey(), 'Path', Paths) then exit;
  App := ExpandConstant('{app}');
  P := Pos(';' + Uppercase(App) + ';', ';' + Uppercase(Paths) + ';');
  if P = 0 then exit;
  Delete(Paths, P, Length(App) + 1);
  RegWriteExpandStringValue(EnvRoot(), EnvKey(), 'Path', Paths);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addtopath') then AddToPath();
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then RemoveFromPath();
end;
