; The installer of the IDE (OpenSpec changes installer-trial, design D1 to D4, and windows-installer, D3 to D5).
; installer\build.py compiles it with these defines:
;   Version       the IDE's version, from Cargo.toml
;   Stage         the folder of the IDE's files: qb64rust-ide.exe, qb64rust\, reference\, guide\ and the licenses
;   Output        the folder the installer is written to
;   ToolchainDir  the C++ toolchain's unpacked folder, installed as {app}\toolchain (design D3; the user's
;                 choice of 2026-12-22, docs\DECISIONS.md)

#ifndef Version
  #error Give /DVersion=<the IDE's version>
#endif
#ifndef Stage
  #error Give /DStage=<folder of the IDE's files>
#endif
#ifndef Output
  #error Give /DOutput=<folder for the installer>
#endif
#ifndef ToolchainDir
  #error Give /DToolchainDir=<the unpacked toolchain>
#endif

; The characters that make builds fail when the path of the compiler or of the C++ toolchain has them, beside those that
; are not ASCII (README.md, "Folders that cannot build"). The IDE's health check has the same list (UNBUILDABLE in
; src\health.rs), and a test there compares them.
#define Unbuildable "$&;#='"
; The type of a .bas file that the IDE opens.
#define BasType "QB64RustIDE.bas"

[Setup]
AppId={{B5049F03-FC81-40A4-B3A2-EC7A24872B90}
AppName=QB64Rust IDE
AppVersion={#Version}
VersionInfoVersion={#Version}
AppPublisher=QB64Rust
; For this user only, with no administrator prompt: the compiler writes libqb\build in its own folder (design D2).
PrivilegesRequired=lowest
DefaultDirName={code:OfferedFolder}
; The page for the folder is shown at a first install. A later one goes over the earlier one.
DisableDirPage=auto
; Setup's own question whether to install into a folder that exists would come before Refused in [Code] says no.
DirExistsWarning=no
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Output}
OutputBaseFilename=qb64rust-ide-{#Version}-setup
; A running IDE is closed before its files are replaced. It keeps unsaved text by itself, so the next start has it.
CloseApplications=yes
RestartApplications=no
; Explorer reads what opens .bas files again.
ChangesAssociations=yes
UninstallDisplayIcon={app}\qb64rust-ide.exe
UninstallDisplayName=QB64Rust IDE
WizardStyle=modern

[Tasks]
Name: openbas; Description: "Open .bas files with QB64Rust IDE"; Flags: unchecked

[InstallDelete]
; The folder is new, empty or the IDE's own (Refused in [Code]), so nothing here is the user's.
; The help is replaced whole, so that no page of an older one stays.
Type: filesandordirs; Name: "{app}\reference"
Type: filesandordirs; Name: "{app}\guide"
; An install over an older one replaces the toolchain whole, so files a newer llvm-mingw dropped do not stay mixed
; with it.
Type: filesandordirs; Name: "{app}\toolchain"
; It also removes the compiler's libqb objects. make rebuilds an object only when a source is newer, and the new
; release's files carry the date the installer was built, which can be older than objects an earlier version built.
Type: filesandordirs; Name: "{app}\qb64rust\libqb\build"

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion
; The IDE gives this folder to the compiler as QB64RUST_TOOLCHAIN_ROOT.
Source: "{#ToolchainDir}\*"; DestDir: "{app}\toolchain"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{autoprograms}\QB64Rust IDE"; Filename: "{app}\qb64rust-ide.exe"

[Registry]
; The IDE under "Open with" of a .bas file. The box of [Tasks] is handled in [Code], since it replaces a value that the
; uninstall has to put back.
Root: HKCU; Subkey: "Software\Classes\{#BasType}"; ValueType: string; ValueData: "BASIC program"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\{#BasType}\DefaultIcon"; ValueType: string; ValueData: "{app}\qb64rust-ide.exe,0"
Root: HKCU; Subkey: "Software\Classes\{#BasType}\shell\open"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "QB64Rust IDE"
Root: HKCU; Subkey: "Software\Classes\{#BasType}\shell\open\command"; ValueType: string; ValueData: """{app}\qb64rust-ide.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\.bas\OpenWithProgids"; ValueType: string; ValueName: "{#BasType}"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty

[UninstallDelete]
; Written by the compiler's first build, not by the install, so the uninstaller would otherwise leave it.
Type: filesandordirs; Name: "{app}\qb64rust\libqb\build"

[Code]
const
  BasKey = 'Software\Classes\.bas';
  TypeKey = 'Software\Classes\{#BasType}';
  { What opened .bas files before the box was ticked, kept under the IDE's own type. }
  Before = 'OpenedBefore';

{ The first character of a path that programs cannot be built in, or '' when there is none. }
function UnbuildableIn(const Path: String): String;
var
  I: Integer;
  C: String;
begin
  Result := '';
  for I := 1 to Length(Path) do begin
    C := Copy(Path, I, 1);
    if (Pos(C, '{#StringChange(Unbuildable, "'", "''")}') > 0) or (Ord(Path[I]) > 127) then begin
      Result := C;
      Exit;
    end;
  end;
end;

{ The folder offered: under the user's profile, unless its name has such a character. }
function OfferedFolder(Param: String): String;
begin
  Result := ExpandConstant('{autopf}\QB64RustIDE');
  if UnbuildableIn(Result) <> '' then
    Result := ExpandConstant('{sd}\QB64RustIDE');
end;

{ Whether a folder has a file or a folder in it. }
function HoldsSomething(const Folder: String): Boolean;
var
  Found: TFindRec;
begin
  Result := False;
  if FindFirst(AddBackslash(Folder) + '*', Found) then
    try
      repeat
        Result := (Found.Name <> '.') and (Found.Name <> '..');
      until Result or not FindNext(Found);
    finally
      FindClose(Found);
    end;
end;

{ Whether a folder is the IDE's own: the one of the earlier install, which Setup reads from the registry, or one that
  holds the IDE's program, which an uninstall may leave when the IDE is running. }
function IsOwnFolder(const Folder: String): Boolean;
begin
  Result := FileExists(AddBackslash(Folder) + 'qb64rust-ide.exe') or ((WizardForm.PrevAppDir <> '') and
    SameText(RemoveBackslashUnlessRoot(Folder), RemoveBackslashUnlessRoot(WizardForm.PrevAppDir)));
end;

{ Why the IDE cannot be installed into the chosen folder, or '' when it can. Files of others in it could be replaced now
  and deleted by the next install, so it must be empty unless it is the IDE's own. }
function Refused(): String;
var
  C: String;
begin
  Result := '';
  if HoldsSomething(WizardDirValue) and not IsOwnFolder(WizardDirValue) then
    Result := 'The folder ' + WizardDirValue + ' is not empty. The IDE needs a folder of its own.' + #13#10#13#10 +
      'Choose a new or an empty folder, for example ' + AddBackslash(WizardDirValue) + 'QB64RustIDE, or empty this one.';
  C := UnbuildableIn(WizardDirValue);
  if C <> '' then
    Result := 'Programs cannot be built in a folder with "' + C + '" in its path.' + #13#10#13#10 +
      'Choose another folder, for example ' + ExpandConstant('{sd}\QB64RustIDE') + '.';
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Why: String;
begin
  Result := True;
  { A silent install is refused in PrepareToInstall, which ends it with an error code. }
  if (CurPageID = wpSelectDir) and not WizardSilent then begin
    Why := Refused();
    if Why <> '' then begin
      MsgBox(Why, mbError, MB_OK);
      Result := False;
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := Refused();
end;

{ Puts back what opened .bas files before the box was ticked, unless something else opens them by now. }
procedure GiveBasBack();
var
  Now, Old: String;
begin
  if not RegQueryStringValue(HKCU, BasKey, '', Now) or (Now <> '{#BasType}') then
    Exit;
  if RegQueryStringValue(HKCU, TypeKey, Before, Old) and (Old <> '') then
    RegWriteStringValue(HKCU, BasKey, '', Old)
  else
    RegDeleteValue(HKCU, BasKey, '');
end;

{ Makes the IDE the program that opens .bas files, and keeps what did before. }
procedure TakeBas();
var
  Now: String;
begin
  if not RegQueryStringValue(HKCU, BasKey, '', Now) then
    Now := '';
  if Now <> '{#BasType}' then begin
    RegWriteStringValue(HKCU, TypeKey, Before, Now);
    RegWriteStringValue(HKCU, BasKey, '', '{#BasType}');
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then begin
    if WizardIsTaskSelected('openbas') then
      TakeBas()
    else
      { The box was ticked at an earlier install and is not now. }
      GiveBasBack();
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  { Before the uninstall removes the IDE's own type, which holds what was there before. }
  if CurUninstallStep = usUninstall then
    GiveBasBack();
  if CurUninstallStep = usPostUninstall then
    RegDeleteKeyIfEmpty(HKCU, BasKey);
end;
