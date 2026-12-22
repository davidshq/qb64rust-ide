# Tasks

Standing rules: QB64Rust's `AGENTS.md`. Each group runs `cargo test` and `cargo clippy --all-targets` on what it
touched; the Python files get docstrings (working rule 21) and their unit tests run with `python -m unittest`.
The runs in Windows Sandbox (group 5) are the change's one look at a clean Windows, and come last.

## 1. Tools

- [x] 1.1 Ask the user before installing Inno Setup 7.1.1 on the host (`winget install JRSoftware.InnoSetup.7`,
  design D1); once allowed, install it and verify `ISCC.exe /?` prints version 7.1.1
  - Allowed by the user on 2026-12-21. winget installed it for this user only, with no prompt, into
    `%LOCALAPPDATA%\Programs\Inno Setup 7`. `ISCC.exe /?` prints no version number; `winget list` shows 7.1.1.
- [x] 1.2 Check that Windows Sandbox starts on this machine with a `.wsb` that has networking disabled, a
  read-only and a writable mapped folder, and a logon command that writes one file into the writable one; verify
  the file arrives on the host, and record in `installer\README.md` how long the sandbox took to start

## 2. The IDE finds its own files

- [x] 2.1 In `src\compiler.rs`, look for the compiler in `<IDE folder>\qb64rust\qb64rust.exe` after `QB64RUST` and
  before `PATH`, and for the reference in `<IDE folder>\reference\entries` after `QB64RUST_REFERENCE` (design D4;
  specs `running` "An installed IDE uses its own compiler", `help` "An installed IDE uses its own reference").
  The lookups take the IDE's folder as a parameter, so tests pass a temporary one; verify by unit tests that the
  folder wins over `PATH`, that the variable wins over the folder, and that the reference is read from the
  folder
- [x] 2.2 When `<IDE folder>\toolchain` exists, `QB64RUST_TOOLCHAIN_ROOT` is not set and the compiler is the IDE's
  own, start the compiler with that variable naming the folder (spec `running`, "A toolchain in the IDE's folder
  is given to the compiler");
  verify by a unit test of the build's command that the variable is set in that case and left alone when the
  user set it
  - The toolchain is found once at the start, into `Setup::toolchain`, and the build sets the variable from it.
    With the variable set by the user, no `toolchain` is chosen, so the build's command does not touch it.
- [x] 2.3 Update `README.md`'s "Running it" with the IDE's own folder as the second place looked in; verify the
  order written there matches the code of 2.1 and 2.2

## 3. The installer script and its builder

- [x] 3.1 Write `installer\qb64rust-ide.iss` (design D1, D2, D3): `PrivilegesRequired=lowest`,
  `DefaultDirName={autopf}\QB64RustIDE`, `lzma2/max` with `SolidCompression=yes`, the layout of D4, the Start
  menu entry "QB64Rust IDE", `[UninstallDelete]` of `{app}\qb64rust\libqb\build`, and one preprocessor switch
  for version A or B. Version A's `[Run]` step runs `qb64rust toolchain install --from-zip` and then deletes
  the zip; verify `ISCC.exe` compiles the script for both versions against a folder of stand-in files
- [x] 3.2 Write `installer\build.py` (design D5): takes or downloads `qb64rust-win-x64-0.9.0.zip` and the pinned
  llvm-mingw zip, takes the reference with `git archive v0.9.0 docs/reference/entries` from `..\QB64Rust`,
  builds the IDE with `cargo build --release`, prepares B's toolchain with the release's own
  `qb64rust toolchain install --from-zip` into a scratch `QB64RUST_TOOLCHAIN_HOME`, and runs `ISCC.exe` for A
  and B into `target\installer\`. It prints each installer's size and the time `ISCC.exe` took. Verify by unit
  tests of its layout step (the release zip's top folder becomes `qb64rust\`, the reference lands in
  `reference\entries`), then by one real run that writes both installers
  - `installer\test_build.py`, 4 tests. Two real runs wrote both installers; their numbers are in
    `installer\README.md`, "Measured".
- [x] 3.3 List the imports of the release `qb64rust-ide.exe` with the toolchain's `llvm-objdump -p` (design,
  Risks), and record in `installer\README.md` any DLL that is not part of Windows; verify the list is written
  - It imported `VCRUNTIME140.dll`, and the first sandbox run showed the IDE failing to start for it. The IDE now
    links the C runtime statically, as QB64Rust does (`.cargo\config.toml`), and imports only Windows' own DLLs.
    Added to the change's scope: the proposal's Impact did not name that file.
- [x] 3.4 Write `installer\README.md`: what the trial is, how to build both versions, how to run the sandbox
  check, and the licenses of what goes inside (the IDE's MIT, the release zip's `THIRD-PARTY-NOTICES.txt`,
  llvm-mingw's own, Inno Setup's); verify each command in it runs as written
  - `build.py`, `sandbox\run.py probe`, `run.py A B` and `run.py B` were each run as written. Whether the
    reference's pages need a notice of their own was not checked further (the README says so).

## 4. The run in Windows Sandbox

- [x] 4.1 Write `installer\sandbox\run.py` and `installer\sandbox\inside.ps1` (design D6): one fresh sandbox
  per version with networking disabled; inside, the silent install timed, the folder sizes, two timed builds of
  `hello.bas` with the installed compiler (with `QB64RUST_TOOLCHAIN_ROOT` set for B, as the IDE sets it), the IDE
  started from its Start menu shortcut and a picture of the screen, the silent uninstall, and the list of what
  is left; results as `target\installer\results\<version>.json` and `<version>.png`. The script on the host
  waits for the sandbox to end, with a time limit, and never retries without a limit. Verify by unit tests of
  the `.wsb` it writes (network off, the two mapped folders, the logon command) and of the reading of the
  results file
  - `installer\sandbox\test_run.py`, 5 tests. The results are in `target\installer\results\<version>\`, as
    `results.json` and `screen.png` in that folder, beside the install log and the two builds' output. The
    program built is a `$CONSOLE:ONLY` hello, so that its output can be read; the IDE's own Run is not driven.

## 5. The trial

- [x] 5.1 Say how long the run will take (two sandboxes, each about its start time from 1.2 plus the install and
  two builds), then run `installer\sandbox\run.py` for A and for B; verify both results files and pictures
  exist, and look at each picture: the window drawn, the status line, Run enabled
  - Five runs. A's first found `VCRUNTIME140.dll` missing and the space in the folder's name; after the fixes A
    passed once (119 s) and B passed twice (150 s, 158 s). B's first run stalled in its first build, cause not
    known (`installer\README.md`). Both pictures show the window and Run enabled; the status line falls below the
    sandbox's 1214 by 651 screen.
- [x] 5.2 Check the spec `installer` against the results: no administrator prompt, the first build writes
  `libqb\build` without an access error, the program builds with no network, the Start menu entry opens the
  IDE, and the uninstall leaves no IDE folder or Start menu entry; record any scenario that failed, and why, in
  `installer\README.md`
  - All four requirements passed (`installer\README.md`, "Checked against the spec"). Not checked: a user who is
    not an administrator, since the sandbox's user is one.
- [x] 5.3 Write the results into `docs\studies\01-the-ide.md`: §7 the installers' sizes, install times, disk
  used and build times; §8's step 2 row the tool; §12 without "the installer's size, and which tool builds it",
  with anything the trial found that is still not checked (SmartScreen on a downloaded copy); verify the
  numbers match the results files
- [x] 5.4 Answer the row "A release the installer can take the compiler and the C++ toolchain from" in QB64Rust's
  `docs\studies\73-ide.md` with what the trial found; verify the row names the release file and the version used
- [x] 5.5 Put to the user, with the panel's view, which version step 2 builds on (design D7), or whether it
  starts again; record the answer in `docs\DECISIONS.md`, then remove the other version's switch, and B's
  toolchain requirement from the spec `running` if A is chosen; verify `cargo test` and `ISCC.exe` for the
  kept version still pass
  - The user chose B on 2026-12-22. A's switch is gone from the script, `build.py` and the sandbox runner, which
    now builds one `qb64rust-ide-setup.exe` and runs `install` or `probe`; the specs stay as they are. `ISCC.exe`
    compiles the kept script; the Python tests pass; `cargo test` passed (60) with the Rust code as it stands.
    The full build and a sandbox run of the renamed installer were not repeated: the script's content for B did
    not change.

## Workflow follow-up

- Archive the change once the user has answered 5.5 and the files are committed.
