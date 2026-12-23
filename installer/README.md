# The installer

The OpenSpec change `installer-trial` built a rough Windows installer to measure its size and its time to
install, and tried it in Windows Sandbox (`docs\studies\01-the-ide.md` §8, step 1 change 2). Step 2 builds the
real installer from it. The design is
`openspec\changes\archive\2026-12-22-installer-trial\design.md`.

## What is here

| File | What it does |
|---|---|
| `qb64rust-ide.iss` | The Inno Setup script |
| `build.py` | Gathers the files into `target\installer\stage\` and runs Inno Setup's `ISCC.exe` |
| `sandbox\run.py` | Starts a Windows Sandbox with its network off, and waits for its results |
| `sandbox\inside.ps1` | Runs inside the sandbox: install, two builds, the IDE's window, uninstall |
| `test_build.py`, `sandbox\test_run.py` | Unit tests of the two Python scripts |

The installer carries the C++ toolchain's files, compressed with the rest, and installs them in the IDE's folder as
`toolchain\`. The IDE gives that folder to the compiler as `QB64RUST_TOOLCHAIN_ROOT`. `build.py` unpacks the
toolchain with QB64Rust's own `qb64rust toolchain install --from-zip`, which checks the zip against QB64Rust's
pinned SHA-256. The trial also built a version A, which carried llvm-mingw's zip and unpacked it at install into
the shared `%LOCALAPPDATA%\qb64rust\toolchain`. The user chose B, the one kept, on 2026-12-22 (`docs\DECISIONS.md`);
"Measured" below compares the two.

It installs for the current user only, with no administrator prompt, into
`%LOCALAPPDATA%\Programs\QB64RustIDE`. The compiler writes libqb's objects into its own folder at the first
build, so it cannot live under `Program Files`. The folder's name has no space because QB64Rust 0.9.0's compiler
fails every build when its own path has one; QB64Rust fixed that after 0.9.0.

The uninstall leaves the IDE's data in `%LOCALAPPDATA%\qb64rust-ide`: unsaved text, the open files, and the versions
of each file. An installer that is run again finds them there. `README.md`, "Settings and data", names what is in it.

## Building it

Inno Setup 7 must be installed (`winget install JRSoftware.InnoSetup.7`, which installs it for the current user).
QB64Rust must be checked out beside this repository, with its tag `v0.9.0`.

```
python installer/build.py
```

It downloads `qb64rust-win-x64-0.9.0.zip` from QB64Rust's release page and the llvm-mingw zip from GitHub into
`target\installer\downloads\`, and keeps them for the next run. `--release-zip` and `--toolchain-zip` give files
already downloaded. The installer is `target\installer\out\qb64rust-ide-setup.exe`, and
`target\installer\build.json` holds its size and the sizes of its parts.

## Trying it in Windows Sandbox

Windows Sandbox must be turned on (the Windows feature `Containers-DisposableClientVM`). No other sandbox may be
open.

```
python installer/sandbox/run.py
```

The sandbox opens a window on the desktop while it runs and closes it at the end, in about three minutes. Each
build inside has a limit of 300 s. The results are in `target\installer\results\install\`: `results.json`,
`screen.png` (the screen with the IDE open), `install.log`, `build1.txt` and `build2.txt`, and `transcript.txt`.
`python installer/sandbox/run.py probe` starts a sandbox that only writes one file, to check that Windows Sandbox
works.

## Licenses of what goes inside

- The IDE: MIT, this repository's `LICENSE`.
- The compiler and libqb: QB64Rust's release zip, with its `LICENSE.txt` and `THIRD-PARTY-NOTICES.txt` inside
  `qb64rust\`.
- The reference's pages: QB64Rust's `docs\reference\entries`, under its `LICENSE` (MIT). Neither that folder nor
  QB64Rust's license check names a separate notice for them; whether one is needed was not checked further.
- llvm-mingw: its own `LICENSE.TXT`, at the top of the toolchain's folder, `toolchain\`.
- Inno Setup builds the installer and is not inside it, apart from its setup and uninstall programs, which its
  license (`license.txt` in Inno Setup's folder) allows for any use. Its authors ask commercial users to buy a
  license.

## Measured

On 2026-12-21, on the development machine (8 cores, Windows 11 Pro 26300):

- **Windows Sandbox works with its network off.** The probe's logon command ran 37 s after the sandbox was
  started, and the sandbox had shut down at 58 s. `ISCC.exe` was compressing version B beside it. Later runs
  reached the logon command in 15 to 25 s.

What goes in (`target\installer\build.json`):

| Part | Size |
|---|---|
| `qb64rust-ide.exe`, release, C runtime linked in | 30.96 MB |
| The compiler's folder (`qb64rust.exe`, libqb, notices, `MANUAL.md`) | 37.8 MB, from a 9.96 MB zip |
| The reference's 417 pages | 1.04 MB |
| llvm-mingw | 190.7 MB zipped, 471.6 MB unpacked |

The installers:

| | A, the zip | B, unpacked |
|---|---|---|
| Installer | **194.7 MB** | **90.7 MB** |
| `ISCC.exe`, `lzma2/max` | 49 s | 174 s |

LZMA2 over the whole unpacked toolchain takes it to well under half of llvm-mingw's own zip, which compresses each
file alone.

In Windows Sandbox, with no network:

| | A (one run) | B (second and third runs) |
|---|---|---|
| Install, silent | 34 s | 69 s and 66 s |
| Install mode | "Administrative install mode: No" | the same |
| Where | `%LOCALAPPDATA%\Programs\QB64RustIDE`, uninstall entry under `HKCU` | the same |
| Disk after the first build | 74.8 MB in the IDE's folder, and 471.6 MB in `%LOCALAPPDATA%\qb64rust\toolchain` | 548.2 MB, all in the IDE's folder |
| First build of `hello.bas` (libqb's objects built) | 31.2 s | 29.4 s and 30.7 s |
| Second build | 1.6 s | 0.9 s and 0.9 s |
| The program | printed "Hello, world!" | the same |
| The IDE from the Start menu | window in 3.1 s, titled "Untitled - QB64Rust IDE", Run enabled, the language server running | window in 2.0 s, the rest the same |
| Uninstall | 3.2 s. The IDE's folder, the Start menu entry and the uninstall entry are gone, and `hello.bas` stays. The shared toolchain stays (471.6 MB) | 4.1 s and 5.2 s. Nothing is left |

**B's first run stalled.** It installed, then its first build printed only "building …" and had not ended when
the run's limit closed the sandbox, 30 minutes later. Its second and third runs, and a build on the host with the
same toolchain given the same way (35.1 s, against 33.1 s for A's way), all passed. The cause is not known. That
run started the compiler with PowerShell's `*>` redirection; the later runs start it with `Start-Process` and a
limit of 300 s per build, which records the processes still running if it is reached. The build on the host the
night before, with the same toolchain, also had gaps of hours between libqb's objects, but the machine may have
slept then.

What the trial found:

- **The IDE needed `VCRUNTIME140.dll`**, which the sandbox does not have: Windows said "The code execution cannot
  proceed because VCRUNTIME140.dll was not found". The IDE now links the C runtime statically
  (`.cargo\config.toml`), as QB64Rust does, and imports only Windows' own DLLs. So the sandbox does stand in for a
  clean Windows here.
- **QB64Rust 0.9.0's compiler fails every build when its own path has a space.** In `QB64Rust IDE` clang reported
  `no such file or directory: 'IDE/qb64rust/libqb/internal/c'`. The installer now uses `QB64RustIDE`, and QB64Rust
  quotes the path since 2026-12-21. 0.9.0 also fails on a program in a folder with a space, which QB64Rust fixed
  on 2026-12-22 (its commit `d608b096`). No release has either fix yet.
- **So with 0.9.0, a user whose Windows profile path has a space, such as `C:\Users\Jane Doe`, cannot build at
  all.** Every folder the IDE uses is under the profile: the install folder in `%LOCALAPPDATA%\Programs`, the
  untitled programs in `%TEMP%`, and Documents. Step 2's installer must carry a QB64Rust release with both fixes.
- **With both fixes, those folders work.** On 2026-12-22 an installer with a compiler built from `d608b096` ran in
  Windows Sandbox. It was installed under a folder `C:\Users\Jane Doe` made for the test, with `%TEMP%` there too.
  A program in `Documents\my game` and one in the temporary folder both built and ran. The sandbox's user was not
  a real account of that name.
- **An install over an older version works.** In the same run, that installer went over version B with 0.9.0, which
  had built a program. The compiler was the new one, the old libqb objects and a file added to `toolchain\` were
  gone, and the next builds passed (44 s, then 0.8 s). The uninstall left nothing but the user's program.
- **The IDE's window draws in the sandbox**, which has no GPU of its own.
- **The window is taller than a small screen.** The sandbox's screen is 1214 by 651 pixels, and the status line
  falls below its bottom edge (`screen.png` of each run). The window's first size should
  fit the screen it opens on.
- **Not checked by the trial:** SmartScreen, since a file copied into the sandbox has no mark of the web; a user
  who is not an administrator, since the sandbox's user is one (the install log's "Administrative install mode:
  No" shows that no elevation was asked for); the IDE's own Run, which is not driven (the builds use the same
  command it runs).

## Checked against the spec `installer`

| Requirement | Result |
|---|---|
| For one user, with no administrator prompt | Passed as far as the sandbox shows: non-administrative install mode, `HKCU`, a folder under the profile. The first build wrote `libqb\build` with no access error |
| With no network | Passed: the sandbox had its network off, and `hello.bas` built and ran |
| A Start menu entry starts the IDE | Passed: "QB64Rust IDE" opened the window with Run enabled |
| An uninstall removes what the install and the builds put there | Passed for B. For A, the shared toolchain stays by design (design D3), and everything else goes |
