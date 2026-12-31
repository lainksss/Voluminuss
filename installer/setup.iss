#ifndef Version
  #error Build with scripts/package.ps1
#endif
#ifdef SmokeTest
  #define Product "VoluminussSetupTest"
#else
  #define Product "Voluminuss"
#endif

[Setup]
AppId={#Product}
AppName={#Product}
AppVersion={#Version}
VersionInfoVersion={#Version}.0
AppPublisher=lainksss
AppPublisherURL=https://github.com/lainksss/Voluminuss
DefaultDirName={localappdata}\Programs\{#Product}
DisableDirPage=auto
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\voluminuss.exe
OutputDir=..\target\dist
OutputBaseFilename={#Product}-{#Version}-x64-Setup
Compression=lzma2/max
SolidCompression=yes
SetupIconFile=..\assets\Voluminuss.ico
WizardStyle=modern
RestartApplications=no
CloseApplications=no
UsePreviousTasks=no
SetupLogging=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[CustomMessages]
en.Updates=Check GitHub for updates automatically (at most once a day)
fr.Updates=Vérifier les mises à jour sur GitHub (une fois par jour maximum)
en.Startup=Start %1 at sign-in
fr.Startup=Lancer %1 à l’ouverture de session
en.RemovePrefs=Also delete your saved settings, names and hidden applications?
fr.RemovePrefs=Supprimer aussi vos réglages, noms et applications masquées ?
en.Busy=Quit Voluminuss from the notification area and try again.
fr.Busy=Quittez Voluminuss depuis la zone de notification et réessayez.

[Tasks]
Name: "updates"; Description: "{cm:Updates}"; Check: FirstInstall
Name: "startup"; Description: "{cm:Startup,{#Product}}"; Check: OfferStartup

[Registry]
Root: HKCU; Subkey: "Software\{#Product}"; ValueType: dword; ValueName: "NoAutoUpdates"; ValueData: "1"; Tasks: not updates; Check: FirstInstall; Flags: uninsdeletevalue uninsdeletekeyifempty

[Files]
Source: "..\target\release\voluminuss.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#Product}"; Filename: "{app}\voluminuss.exe"

[Run]
Filename: "{app}\voluminuss.exe"; Description: "{cm:LaunchProgram,{#Product}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  Name = '{#Product}';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Product}_is1';

var
  Upgrading: Boolean;

function InitializeSetup: Boolean;
begin
  Upgrading := RegKeyExists(HKCU, UninstallKey);
  Result := True;
end;

function StartupCommand: String;
begin
  Result := ExpandConstant('"{app}\voluminuss.exe" --tray');
end;

function CanManageStartup: Boolean;
var
  Value: String;
begin
  Result := not RegValueExists(HKCU, RunKey, Name) or
    (RegQueryStringValue(HKCU, RunKey, Name, Value) and (Value = StartupCommand));
end;

function FirstInstall: Boolean;
begin
  Result := not Upgrading;
end;

function OfferStartup: Boolean;
begin
  Result := not Upgrading and not RegValueExists(HKCU, RunKey, Name);
end;

function GetWindowThreadProcessId(Window: HWND; var Pid: Cardinal): Cardinal;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(Access: Cardinal; Inherit: Boolean; Pid: Cardinal): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function QueryFullProcessImageName(Process: THandle; Flags: Cardinal; Buffer: String; var Count: Cardinal): Boolean;
  external 'QueryFullProcessImageNameW@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';
function WaitForSingleObject(Handle: THandle; Timeout: Cardinal): Cardinal;
  external 'WaitForSingleObject@kernel32.dll stdcall';

function CloseInstalledMixer: Boolean;
var
  Window: HWND;
  Pid, Count: Cardinal;
  Process: THandle;
  Path: String;
begin
  Result := True;
  Window := FindWindowByClassName('Voluminuss.Mixer');
  if Window = 0 then exit;
  GetWindowThreadProcessId(Window, Pid);
  Process := OpenProcess($101000, False, Pid);
  Result := Process <> 0;
  if not Result then exit;
  try
    Count := 32768;
    SetLength(Path, Count);
    Result := QueryFullProcessImageName(Process, 0, Path, Count);
    if not Result then exit;
    SetLength(Path, Count);
    // Never close a standalone copy from a different directory.
    if CompareText(Path, ExpandConstant('{app}\voluminuss.exe')) <> 0 then exit;
    PostMessage(Window, $8004, 0, 0);
    Result := WaitForSingleObject(Process, 5000) = 0;
  finally
    CloseHandle(Process);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if not CloseInstalledMixer then Result := CustomMessage('Busy');
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step <> ssPostInstall then exit;
  if not OfferStartup then exit;
  if WizardIsTaskSelected('startup') then begin
    if not RegWriteStringValue(HKCU, RunKey, Name, StartupCommand) then
      RaiseException(SysErrorMessage(DLLGetLastError));
  end;
end;

function InitializeUninstall: Boolean;
begin
  Result := CloseInstalledMixer;
  if not Result then SuppressibleMsgBox(CustomMessage('Busy'), mbError, MB_OK, IDOK);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step <> usUninstall then exit;
  if CanManageStartup and RegValueExists(HKCU, RunKey, Name) then
    RegDeleteValue(HKCU, RunKey, Name);
  if (FileExists(ExpandConstant('{localappdata}\{#Product}\panel.txt')) or
      FileExists(ExpandConstant('{localappdata}\{#Product}\panel.tmp'))) and
      (SuppressibleMsgBox(CustomMessage('RemovePrefs'), mbConfirmation,
      MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then begin
    DeleteFile(ExpandConstant('{localappdata}\{#Product}\panel.txt'));
    DeleteFile(ExpandConstant('{localappdata}\{#Product}\panel.tmp'));
    RemoveDir(ExpandConstant('{localappdata}\{#Product}'));
  end;
end;
