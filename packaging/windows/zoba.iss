;
;  Zoba
;  zoba.iss
;
;  Created by Ngonidzashe Mangudya on 25/12/2026.
;  Copyright (c) 2026 Codecraft Solutions.
;
; Zoba's installer for Windows, made with Inno Setup 6. tools/bundle-windows.ps1
; runs it:
;
;   ISCC.exe /DAppVersion=0.2.0 /DProcessor=<x64 or arm64>
;            /DSource=<folder with the programs> /DOutput=<folder>
;            /DOutputName=<name without .exe> zoba.iss
;
; It is for the current user only, in %LOCALAPPDATA%\Programs\Zoba, so nobody
; has to be an administrator. Designs are in the user's documents and never
; touched. What Zoba remembers about them is in %LOCALAPPDATA%\Zoba, and stays
; unless the person who takes Zoba off says otherwise.

#ifndef AppVersion
  #error Say which version it is: /DAppVersion=0.2.0
#endif
#ifndef Processor
  #error Say what the programs run on: /DProcessor=x64 or /DProcessor=arm64
#endif
; What is for x64 also runs on ARM, only slower.
#if Processor == "x64"
  #define Allowed "x64compatible"
#elif Processor == "arm64"
  #define Allowed "arm64"
#else
  #error Zoba is made for x64 and arm64
#endif
#ifndef Source
  #error Say where the programs are: /DSource=...
#endif
#ifndef Output
  #define Output "..\..\dist"
#endif
#ifndef OutputName
  #define OutputName "Zoba-" + AppVersion + "-windows-" + Processor + "-setup"
#endif
; Windows only knows numbers, so 0.2.0-dev.1a2b3c4 is 0.2.0 to it.
#define Dash Pos("-", AppVersion)
#if Dash > 0
  #define Numbers Copy(AppVersion, 1, Dash - 1)
#else
  #define Numbers AppVersion
#endif

[Setup]
; Never change this: Windows knows by it that a newer Zoba takes the place of
; the one that is there.
AppId={{9C0E7B5D-4B0B-4A53-9B7A-2E1D6C6A7F41}
AppName=Zoba
AppVersion={#AppVersion}
AppVerName=Zoba {#AppVersion}
AppPublisher=Codecraft Solutions
AppPublisherURL=https://zoba.dev
AppSupportURL=https://github.com/iamngoni/zoba/issues
AppUpdatesURL=https://github.com/iamngoni/zoba/releases
VersionInfoVersion={#Numbers}
DefaultDirName={userpf}\Zoba
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#Allowed}
ArchitecturesInstallIn64BitMode={#Allowed}
MinVersion=10.0.17763
SetupIconFile={#SourcePath}\..\..\assets\icon\Zoba.ico
UninstallDisplayIcon={app}\zoba-app.exe
UninstallDisplayName=Zoba
OutputDir={#Output}
OutputBaseFilename={#OutputName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
; The window is asked to close and saves everything. What agents have started has
; no window to ask, and is ended.
CloseApplications=force
RestartApplications=no
ChangesAssociations=yes
ChangesEnvironment=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{userprograms}\Zoba"; Filename: "{app}\zoba-app.exe"; WorkingDir: "{userdocs}"
Name: "{userdesktop}\Zoba"; Filename: "{app}\zoba-app.exe"; WorkingDir: "{userdocs}"; Tasks: desktopicon

[Registry]
; Zoba opens its own designs, and offers to open Pen's.
Root: HKCU; Subkey: "Software\Classes\Zoba.Design"; ValueType: string; ValueData: "Zoba Design"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Zoba.Design\DefaultIcon"; ValueType: string; ValueData: "{app}\zoba-app.exe,0"
Root: HKCU; Subkey: "Software\Classes\Zoba.Design\shell\open\command"; ValueType: string; ValueData: """{app}\zoba-app.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.zob"; ValueType: string; ValueData: "Zoba.Design"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\.zob"; ValueType: string; ValueName: "PerceivedType"; ValueData: "document"; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\.zob\OpenWithProgids"; ValueType: string; ValueName: "Zoba.Design"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "Software\Classes\Applications\zoba-app.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Zoba"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\zoba-app.exe\shell\open\command"; ValueType: string; ValueData: """{app}\zoba-app.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\zoba-app.exe\SupportedTypes"; ValueType: string; ValueName: ".zob"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\zoba-app.exe\SupportedTypes"; ValueType: string; ValueName: ".pen"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\.pen\OpenWithProgids"; ValueType: string; ValueName: "Applications\zoba-app.exe"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty

[Run]
Filename: "{app}\zoba-app.exe"; Description: "{cm:LaunchProgram,Zoba}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; A Zoba that updates itself gives the old programs these names, and throws them
; away once nobody uses them.
Type: files; Name: "{app}\*.old"

[Code]
const
  Settings = 'Environment';

{ The user's folders with programs, one after the other. }
function Folders(): String;
begin
  if not RegQueryStringValue(HKCU, Settings, 'Path', Result) then
    Result := '';
end;

{ The same without ours, however often it is there. Everything else stays as it
  was, to the letter. }
function Without(All, Own: String): String;
var
  At: Integer;
  One: String;
begin
  Result := '';
  while All <> '' do
  begin
    At := Pos(';', All);
    if At = 0 then
      At := Length(All) + 1;
    One := Copy(All, 1, At - 1);
    Delete(All, 1, At);
    if (One <> '') and (CompareText(RemoveBackslashUnlessRoot(One), Own) <> 0) then
    begin
      if Result <> '' then
        Result := Result + ';';
      Result := Result + One;
    end;
  end;
end;

procedure SetFolders(All: String);
begin
  if All = '' then
    RegDeleteValue(HKCU, Settings, 'Path')
  else
    { Other folders may be named after variables. }
    RegWriteExpandStringValue(HKCU, Settings, 'Path', All);
end;

procedure CurStepChanged(Step: TSetupStep);
var
  All: String;
begin
  if Step <> ssPostInstall then
    Exit;
  All := Without(Folders(), ExpandConstant('{app}'));
  if All <> '' then
    All := All + ';';
  SetFolders(All + ExpandConstant('{app}'));
end;

{ Asks Zoba's window to close, and ends what is still there after that. Only what
  runs from this folder. }
procedure CloseZoba();
var
  Code: Integer;
  Find: String;
begin
  Find := '$own = { Get-Process zoba, zoba-app -ErrorAction SilentlyContinue | ' +
          'Where-Object { $_.Path -like ''' + ExpandConstant('{app}') + '\*'' } }; ' +
          '& $own | ForEach-Object { [void]$_.CloseMainWindow() }; ' +
          'for ($at = 0; $at -lt 40 -and (& $own | Where-Object MainWindowHandle -ne 0); $at++) ' +
          '{ Start-Sleep -Milliseconds 250 }; & $own | Stop-Process -Force';
  Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
       '-NoProfile -ExecutionPolicy Bypass -Command "' + Find + '"',
       '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data: String;
begin
  if Step = usUninstall then
  begin
    CloseZoba();
    SetFolders(Without(Folders(), ExpandConstant('{app}')));
  end;
  if Step <> usPostUninstall then
    Exit;
  Data := ExpandConstant('{localappdata}\Zoba');
  { Kept unless somebody says otherwise. A silent uninstall never asks. }
  if UninstallSilent or not DirExists(Data) then
    Exit;
  if MsgBox('Also delete what Zoba remembers: its settings, and earlier versions of your designs?' + #13#10 +
            '' + #13#10 + Data + #13#10 +
            '' + #13#10 + 'The designs themselves stay where they are.',
            mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    DelTree(Data, True, True, True);
end;
