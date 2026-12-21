; Glossa's Windows installer, for Inno Setup 6.3 or newer.
;
;   iscc /DMyAppVersion=1.2.3 /DStageDir=<folder> /O<out-dir> packaging\windows\glossa.iss
;
; Optional: /DNumericVersion=1.2.3.9000, the version as four numbers
; (scripts/version-numbers.sh prints it as "windows="; without it a
; pre-release suffix is simply cut off), and /DLicensePage=<file>, the text
; of the licence page (the release joins LICENSE-MIT and LICENSE-APACHE;
; without it the page shows LICENSE-MIT alone).
;
; StageDir is the unpacked release zip: glossa.exe, glossa-cli.exe, the
; documents, examples\modules and sdk\python (Glossa looks for sdk\python
; beside the executable). Everything in it is installed as is.
;
; - Per user by default, into %LOCALAPPDATA%\Programs\Glossa, no admin
;   rights; the first page lets an administrator install for all users.
; - Upgrades in place: a running Glossa from this folder is closed first and,
;   after a silent upgrade, started again in the tray.
; - "Start with Windows" is the same HKCU Run value Glossa's own option
;   writes (glossa-platform/src/autostart.rs), so the two always agree.
; - Uninstalling keeps the settings in %APPDATA%\Glossa unless the user says
;   to delete them. The installer never creates a portable layout.

#ifndef MyAppVersion
  #define MyAppVersion "0.0.0"
#endif
#if Ver < EncodeVer(6, 3, 0)
  #error Inno Setup 6.3 or newer is needed (for x64compatible)
#endif
#ifndef StageDir
  #error Pass /DStageDir=<folder holding glossa.exe and the rest>
#endif
#if !FileExists(StageDir + "\glossa.exe") || !FileExists(StageDir + "\glossa-cli.exe")
  #error Stage both Glossa executables before compiling the installer
#endif
#if !FileExists(StageDir + "\THIRD-PARTY-NOTICES.txt")
  #error Stage the third-party notices for this target
#endif
; The processor the executables in StageDir are built for: x64 (default) or
; arm64. An arm64 installer runs only on ARM Windows; the x64 one installs
; there too, under emulation.
#ifndef Arch
  #define Arch "x64"
#endif
#if Arch == "arm64"
  #define ArchAllowed "arm64"
  #define ArchName "arm64"
#elif Arch == "x64"
  #define ArchAllowed "x64compatible"
  #define ArchName "x86_64"
#else
  #error Arch must be x64 or arm64
#endif

; Never change this: Windows knows the installed program by it.
#define AppGuid "6101466B-422B-46CE-9B38-3DE5D1C61D58"
#define RepoDir AddBackslash(SourcePath) + "..\.."
; The file version takes numbers only. The release passes 1.2.3.3001 for
; 1.2.3-rc.1, so a pre-release and its release differ; on its own this
; script can only cut the suffix off.
#ifndef NumericVersion
  #define NumericVersion Copy(MyAppVersion, 1, Pos("-", MyAppVersion + "-") - 1)
#endif
#ifndef LicensePage
  #define LicensePage RepoDir + "\LICENSE-MIT"
#endif
; The same two lines as in packaging\windows\version_resource.rs.
#define Publisher "Bropines"
#define Copyright "Copyright (c) 2026 bropines and contributors"

[Setup]
AppId={{{#AppGuid}}
AppName=Glossa
AppVersion={#MyAppVersion}
AppVerName=Glossa {#MyAppVersion}
AppPublisher={#Publisher}
AppCopyright={#Copyright}
AppPublisherURL=https://github.com/bropines/glossa
AppSupportURL=https://github.com/bropines/glossa/issues
AppUpdatesURL=https://github.com/bropines/glossa/releases
VersionInfoVersion={#NumericVersion}
VersionInfoTextVersion={#MyAppVersion}
VersionInfoProductVersion={#NumericVersion}
VersionInfoProductTextVersion={#MyAppVersion}
VersionInfoProductName=Glossa
VersionInfoDescription=Glossa installer
VersionInfoCompany={#Publisher}
VersionInfoCopyright={#Copyright}
; MIT OR Apache-2.0: shown for reading, with nothing to accept beyond the
; usual radio button. A silent install skips the page.
LicenseFile={#LicensePage}
DefaultDirName={autopf}\Glossa
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
; The Run value lives under HKCU even in an all-users install, as Glossa's
; own option keeps it.
UsedUserAreasWarning=no
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
MinVersion=10.0
OutputBaseFilename=glossa-{#MyAppVersion}-{#ArchName}-windows-setup
SetupIconFile={#RepoDir}\assets\icons\glossa.ico
UninstallDisplayIcon={app}\glossa.exe
UninstallDisplayName=Glossa
#if Ver >= EncodeVer(6, 7, 0)
WizardStyle=modern dynamic windows11 hidebevels
WizardBackColor=#F6F9FE
WizardBackColorDynamicDark=#18212F
WizardSmallImageFile={#RepoDir}\assets\icons\glossa.png
WizardSmallImageFileDynamicDark={#RepoDir}\assets\icons\glossa.png
WizardImageFile={#RepoDir}\assets\icons\glossa.png
WizardImageFileDynamicDark={#RepoDir}\assets\icons\glossa.png
#else
WizardStyle=modern
#endif
WizardSizePercent=110
Compression=lzma2/max
SolidCompression=yes
; Glossa lives in the tray and keeps its executable open. The Restart
; Manager asks it to close and, if that does not work, ends it.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[LangOptions]
DialogFontName=Segoe UI
DialogFontSize=10

[Messages]
en.WizardLicense=Glossa {#MyAppVersion}
ru.WizardLicense=Glossa {#MyAppVersion}
en.LicenseLabel=Translate selected text and text on your screen.
ru.LicenseLabel=Перевод выделенного текста и текста на экране.
en.LicenseLabel3=Glossa is open source. You may use it under the MIT or Apache 2.0 licence.
ru.LicenseLabel3=Glossa распространяется по лицензии MIT или Apache 2.0 на ваш выбор.
en.WizardSelectTasks=Shortcuts and startup
ru.WizardSelectTasks=Ярлыки и запуск
en.SelectTasksDesc=How would you like to open Glossa?
ru.SelectTasksDesc=Как вам удобнее запускать Glossa?
en.SelectTasksLabel2=Glossa will appear in the Start menu. At sign-in it starts quietly in the system tray.
ru.SelectTasksLabel2=Glossa появится в меню «Пуск». При автозапуске программа откроется в трее.
en.FinishedHeadingLabel=Glossa is ready
ru.FinishedHeadingLabel=Glossa готова к работе
en.FinishedLabel=Select text in any app and press your translation hotkey. You can change hotkeys from the Glossa tray menu under Options.
ru.FinishedLabel=Выделите текст в приложении и нажмите клавиши перевода. Изменить сочетания можно в настройках Glossa через меню в трее.

[CustomMessages]
en.UpgradeSummary=Glossa will update in place. Your settings, history and installed modules will stay with you.
ru.UpgradeSummary=Glossa обновится в текущей папке. Настройки, история и установленные модули сохранятся.
en.StartupGroup=Startup:
ru.StartupGroup=Автозапуск:
en.AutostartTask=Start Glossa when I sign in to Windows
ru.AutostartTask=Запускать Glossa при входе в Windows
en.LoginTask=Allow administrator startup for this account (enable in Options after installation)
ru.LoginTask=Разрешить запуск от администратора для этой учётной записи (включается в настройках Glossa)
en.DeleteUserData=Also delete your Glossa settings, history and installed modules?%n%n%1%n%nChoose No to keep them for a later installation.
ru.DeleteUserData=Удалить также настройки, историю и установленные модули Glossa?%n%n%1%n%nВыберите «Нет», чтобы сохранить их для следующей установки.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "autostart"; Description: "{cm:AutostartTask}"; GroupDescription: "{cm:StartupGroup}"; Flags: unchecked
Name: "adminlogin"; Description: "{cm:LoginTask}"; GroupDescription: "{cm:StartupGroup}"; Flags: unchecked; Check: IsAdminInstallMode

[InstallDelete]
; Examples and the SDK are replaced as a whole, so files dropped from a
; release do not linger.
Type: filesandordirs; Name: "{app}\examples"
Type: filesandordirs; Name: "{app}\sdk"

[Files]
; A portable marker or data folder would move the settings beside the
; executable; keep them out even if the staging folder has one.
Source: "{#StageDir}\*"; DestDir: "{app}"; Excludes: "\portable,\portable.*,\data"; \
  Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Glossa"; Filename: "{app}\glossa.exe"
Name: "{autodesktop}\Glossa"; Filename: "{app}\glossa.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\glossa.exe"; Description: "{cm:LaunchProgram,Glossa}"; \
  Flags: nowait postinstall skipifsilent runasoriginaluser
; A silent upgrade (winget, Scoop's updater) brings back a Glossa it closed.
Filename: "{app}\glossa.exe"; Parameters: "--hidden"; \
  Flags: nowait runasoriginaluser; Check: RestartAfterSilentUpgrade

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  ApprovedKey = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
  RunValue = 'Glossa';
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#AppGuid}}_is1';

var
  IsUpgrade: Boolean;
  PreviousDir: String;
  WasRunning: Boolean;
  TasksPreset: Boolean;

function ExeIn(Dir: String): String;
begin
  Result := AddBackslash(Dir) + 'glossa.exe';
end;

{ Whether the Run value starts the glossa.exe in Dir. }
function AutostartPointsTo(Dir: String): Boolean;
var
  Command: String;
begin
  Result := RegQueryStringValue(HKCU, RunKey, RunValue, Command) and
    (Pos(Lowercase(ExeIn(Dir)), Lowercase(Command)) > 0);
end;

function PsQuote(S: String): String;
begin
  Result := S;
  StringChangeEx(Result, '''', '''''', True);
  Result := '''' + Result + '''';
end;

{ Runs PowerShell over the Glossa processes started from Exe, and only
  those: a portable copy elsewhere is left alone. Stops them when Stop is
  set; otherwise returns whether there are any. }
function GlossaProcesses(Exe: String; Stop: Boolean): Boolean;
var
  Script: String;
  Code: Integer;
begin
  Script := '$p = Get-Process -Name glossa -ErrorAction SilentlyContinue | ' +
    'Where-Object { $_.Path -eq ' + PsQuote(Exe) + ' }; ';
  if Stop then
    Script := Script + 'if ($p) { $p | Stop-Process -Force; Start-Sleep -Milliseconds 500 }; exit 0'
  else
    Script := Script + 'if ($p) { exit 1 } else { exit 0 }';
  Result := Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "' + Script + '"',
    '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 1);
end;

function InitializeSetup(): Boolean;
begin
  { A per-user copy and an all-users copy have independent uninstallers. }
  IsUpgrade := RegQueryStringValue(HKA, UninstallKey, 'Inno Setup: App Path', PreviousDir);
  WasRunning := IsUpgrade and GlossaProcesses(ExeIn(PreviousDir), False);
  Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  { The Restart Manager asks first and only in a visible install; a silent
    one closes a running Glossa from the target folder here. }
  if WizardSilent then
    GlossaProcesses(ExeIn(ExpandConstant('{app}')), True);
  Result := '';
end;

procedure InitializeWizard;
var
  Side: Integer;
begin
#if Ver >= EncodeVer(6, 7, 0)
  with WizardForm.WizardSmallBitmapImage do
  begin
    Side := Height * 2 div 3;
    Left := Left - ScaleX(8);
    Top := Top + (Height - Side) div 2;
    Width := Side;
    Height := Side;
  end;
  { Centre the square logo in the space reserved for the tall illustration. }
  with WizardForm.WizardBitmapImage2 do
  begin
    Side := Width * 2 div 3;
    Left := Left + (Width - Side) div 2;
    Top := Top + (Height - Side) div 2;
    Width := Side;
    Height := Side;
  end;
#endif
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpReady) and IsUpgrade then
    WizardForm.ReadyLabel.Caption := CustomMessage('UpgradeSummary');
  { On an upgrade the autostart box shows what is in force now, which the
    user may have changed in Glossa's options since the last install. }
  if (CurPageID = wpSelectTasks) and IsUpgrade and not TasksPreset then
  begin
    TasksPreset := True;
    if AutostartPointsTo(PreviousDir) then
      WizardSelectTasks('autostart')
    else
      WizardSelectTasks('!autostart');
  end;
end;

{ Only the all-users installation can authorise an interactive sign-in task.
  Never retain credentials or execute a user-supplied path or command line. }
procedure ConfigureLoginTask(Enable: Boolean);
var
  Scheduler, Folder, Network: Variant;
  Cmd: String;
  Code, I: Integer;
  Output: TExecOutput;
  Account, TaskName, FileName, Existing: String;
begin
  if not IsAdminInstallMode then exit;
  FileName := ExeIn(ExpandConstant('{app}'));
  if CompareText(FileName, ExpandConstant('{commonpf64}\Glossa\glossa.exe')) <> 0 then
  begin
    if Enable then RaiseException('Administrator startup requires Program Files\Glossa.');
    exit;
  end;
  if not Enable then
    if not RegQueryStringValue(HKCU, 'Software\Glossa', 'LoginTaskExe', Existing) or
       (CompareText(Existing, FileName) <> 0) then exit;
  Network := CreateOleObject('WScript.Network');
  Account := Network.UserDomain + '\' + Network.UserName;
  TaskName := 'Glossa sign-in - ' + Network.UserDomain + '-' + Network.UserName;
  Log('Opening Task Scheduler for ' + Account);
  Scheduler := CreateOleObject('Schedule.Service');
  Scheduler.Connect();
  Folder := Scheduler.GetFolder('\');
  if not Enable then
  begin
    RegDeleteValue(HKCU, 'Software\Glossa', 'LoginTaskExe');
    try
      Folder.DeleteTask(TaskName, 0);
    except
      Log('Could not remove the Glossa login task: ' + GetExceptionMessage);
    end;
    exit;
  end;
  { Use the Windows ScheduledTasks cmdlets. The script and action are
    fixed by Setup. Only the installed executable can be started. }
  Cmd := '$ErrorActionPreference = ''Stop''; ' +
    '$name = ' + PsQuote(TaskName) + '; ' +
    '$user = [Security.Principal.WindowsIdentity]::GetCurrent().Name; ' +
    '$action = New-ScheduledTaskAction -Execute ' + PsQuote(FileName) +
    ' -WorkingDirectory ' + PsQuote(ExpandConstant('{app}')) + ' -Argument ''--scheduled-login''; ' +
    '$trigger = New-ScheduledTaskTrigger -AtLogOn -User $user; ' +
    '$principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest; ' +
    '$settings = New-ScheduledTaskSettingsSet -DisallowDemandStart -AllowStartIfOnBatteries ' +
    '-DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero); ' +
    '$task = Register-ScheduledTask -TaskName $name -Action $action -Trigger $trigger ' +
    '-Principal $principal -Settings $settings -Description ''Glossa translator at sign-in. Controlled by Glossa Options.'' -Force; ' +
    'if (!$task -or $task.State -eq ''Disabled'') { exit 1 }; Write-Output $task.TaskName';
  Log('Registering ' + TaskName);
  if not ExecAndCaptureOutput(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -NonInteractive -Command "' + Cmd + '"', ExpandConstant('{sys}'), SW_HIDE, ewWaitUntilTerminated, Code, Output) then
    RaiseException('Could not start Windows ScheduledTasks: ' + SysErrorMessage(Code));
  for I := 0 to GetArrayLength(Output.StdOut) - 1 do Log(Output.StdOut[I]);
  for I := 0 to GetArrayLength(Output.StdErr) - 1 do Log(Output.StdErr[I]);
  if Code <> 0 then RaiseException('Windows could not register Glossa at sign-in. See the installation log.');
  if not RegWriteStringValue(HKCU, 'Software\Glossa', 'LoginTaskExe', FileName) then
    RaiseException('Could not record approval for Glossa sign-in.');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  WasOn, Want: Boolean;
begin
  if CurStep <> ssPostInstall then
    exit;
  WasOn := AutostartPointsTo(ExpandConstant('{app}')) or (IsUpgrade and AutostartPointsTo(PreviousDir));
  { A silent upgrade has no tasks page: keep what is in force. }
  if WizardSilent and IsUpgrade then
    Want := WasOn
  else
    Want := WizardIsTaskSelected('autostart');
  if Want then
  begin
    RegWriteStringValue(HKCU, RunKey, RunValue, '"' + ExeIn(ExpandConstant('{app}')) + '" --hidden');
    { Turned on here, so clear a "disabled" left by Task Manager, as
      Glossa's own option does. }
    if not WasOn then
      RegDeleteValue(HKCU, ApprovedKey, RunValue);
  end
  else if WasOn then
    RegDeleteValue(HKCU, RunKey, RunValue);
  if WizardIsTaskSelected('adminlogin') then
    ConfigureLoginTask(True)
  else if not WizardSilent then
    ConfigureLoginTask(False);
end;

function RestartAfterSilentUpgrade(): Boolean;
begin
  Result := WizardSilent and WasRunning;
end;

function InitializeUninstall(): Boolean;
begin
  { Close this folder's Glossa so its files can go; always go on. }
  GlossaProcesses(ExpandConstant('{app}\glossa.exe'), True);
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir, CacheDir: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    ConfigureLoginTask(False);
    if AutostartPointsTo(ExpandConstant('{app}')) then
    begin
      RegDeleteValue(HKCU, RunKey, RunValue);
      RegDeleteValue(HKCU, ApprovedKey, RunValue);
    end;
  end
  else if CurUninstallStep = usPostUninstall then
  begin
    { Where glossa-core/src/paths.rs keeps an installed Glossa's files:
      settings, history and modules, and the cache with the log. }
    DataDir := ExpandConstant('{userappdata}\Glossa');
    CacheDir := ExpandConstant('{localappdata}\Glossa');
    if not UninstallSilent and (DirExists(DataDir) or DirExists(CacheDir)) then
      if MsgBox(FmtMessage(CustomMessage('DeleteUserData'), [DataDir]),
          mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        DelTree(DataDir, True, True, True);
        DelTree(CacheDir, True, True, True);
      end;
  end;
end;
