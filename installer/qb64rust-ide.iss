; The installer of the IDE (OpenSpec change installer-trial, design D1 to D4). installer\build.py compiles it
; with these defines:
;   Stage         the folder of the IDE's files: qb64rust-ide.exe, qb64rust\ and reference\entries\
;   Output        the folder the installer is written to
;   ToolchainDir  the C++ toolchain's unpacked folder, installed as {app}\toolchain (design D3; the user's
;                 choice of 2026-12-22, docs\DECISIONS.md)

#ifndef Stage
  #error Give /DStage=<folder of the IDE's files>
#endif
#ifndef Output
  #error Give /DOutput=<folder for the installer>
#endif
#ifndef ToolchainDir
  #error Give /DToolchainDir=<the unpacked toolchain>
#endif

[Setup]
AppId={{B5049F03-FC81-40A4-B3A2-EC7A24872B90}
AppName=QB64Rust IDE
AppVersion=0.0.1
AppPublisher=QB64Rust
; For this user only, with no administrator prompt: the compiler writes libqb\build in its own folder (design D2).
PrivilegesRequired=lowest
; No space in the folder's name: QB64Rust 0.9.0's compiler cannot build a program when its own path has one
; (installer-trial, found in the sandbox run of 2026-12-21; fixed in QB64Rust after 0.9.0).
DefaultDirName={autopf}\QB64RustIDE
; No folder to choose: a folder with a space breaks every build with QB64Rust 0.9.0 (above).
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Output}
OutputBaseFilename=qb64rust-ide-setup
UninstallDisplayIcon={app}\qb64rust-ide.exe
UninstallDisplayName=QB64Rust IDE
WizardStyle=modern

[InstallDelete]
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

[UninstallDelete]
; Written by the compiler's first build, not by the install, so the uninstaller would otherwise leave it.
Type: filesandordirs; Name: "{app}\qb64rust\libqb\build"
