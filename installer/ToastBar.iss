; ToastBar Inno Setup Script
; Requires Inno Setup 6: https://jrsoftware.org/isdl.php

#define MyAppName "ToastBar"
; Allow version to be overridden via /DMyAppVersion=x.y.z on the command line
#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif
#define MyAppPublisher "CrowKing63"
#define MyAppURL "https://github.com/CrowKing63/ToastBar"
#define MyAppExeName "ToastBar.exe"
#define MyAppGUID "{{A3F2B5C1-8D4E-4F2A-9B6C-7E3D1A5F8C2B}"

[Setup]
AppId={#MyAppGUID}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
; Per-user install to %LocalAppData% — no elevation required, which keeps
; silent auto-updates (launched by the app) fully unattended.
DefaultDirName={localappdata}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
; Compression
Compression=lzma2/ultra64
SolidCompression=yes
ArchitecturesInstallIn64BitMode=x64compatible
ArchitecturesAllowed=x64compatible
; Output
OutputDir=..\dist
OutputBaseFilename=ToastBar-{#MyAppVersion}-Setup
; Uninstaller
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
; Privileges
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Registry]
; Remove the auto-start registry entry on uninstall.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "ToastBar"; Flags: uninsdeletevalue

[Files]
Source: "..\publish\installer\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Kill running instance before uninstall
Filename: "taskkill.exe"; Parameters: "/f /im {#MyAppExeName}"; Flags: runhidden; RunOnceId: "KillToastBar"

[Code]
// The app normally exits itself before launching the installer
// (auto-update flow). For manual installs while the app is open,
// terminate it so files are never locked.
procedure InitializeWizard();
var
  ResultCode: Integer;
begin
  Exec('taskkill.exe', '/f /im ToastBar.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

// After a silent auto-update, relaunch the app using the flag file the app
// wrote before starting the installer.
procedure CurStepChanged(CurStep: TSetupStep);
var
  RestartFlag: String;
  ResultCode: Integer;
begin
  if CurStep = ssPostInstall then
  begin
    RestartFlag := ExpandConstant('{tmp}\toastbar-update-restart.flag');
    if FileExists(RestartFlag) then
    begin
      Exec(ExpandConstant('{app}\ToastBar.exe'), '', '', SW_SHOW, ewNoWait, ResultCode);
      DeleteFile(RestartFlag);
    end;
  end;
end;

// Ask whether to remove AppData on uninstall
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  AppDataDir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    AppDataDir := ExpandConstant('{userappdata}\ToastBar');
    if DirExists(AppDataDir) then
    begin
      if MsgBox(
        'Do you want to remove ToastBar''s settings and data?' + #13#10 +
        '(' + AppDataDir + ')' + #13#10 + #13#10 +
        'Select No to keep your settings for a future reinstall.',
        mbConfirmation, MB_YESNO) = IDYES then
      begin
        DelTree(AppDataDir, True, True, True);
      end;
    end;
  end;
end;
