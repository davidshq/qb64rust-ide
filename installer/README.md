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
| `qb64rust.json` | The QB64Rust release it carries, and the SHA-256 of its zip. The IDE reads the version too: it is the one it is made for |
| `notices\` | Makes `THIRD-PARTY-NOTICES.txt`, the licenses of the libraries in the IDE, with `cargo about` |
| `release.py` | The checks of a release, for `.github\workflows\release.yml` |
| `sandbox\run.py` | Starts a Windows Sandbox with its network off, and waits for its results |
| `sandbox\inside.ps1` | Runs inside the sandbox: the runs `install`, `upgrade`, `folder` and `files` |
| `sandbox\window.ps1` | Its keys, clicks and pictures |
| `test_build.py`, `test_notices.py`, `test_release.py`, `sandbox\test_run.py` | Unit tests of the Python scripts |

The installer carries the C++ toolchain's files, compressed with the rest, and installs them in the IDE's folder as
`toolchain\`. The IDE gives that folder to the compiler as `QB64RUST_TOOLCHAIN_ROOT`. `build.py` unpacks the
toolchain with QB64Rust's own `qb64rust toolchain install --from-zip`, which checks the zip against QB64Rust's
pinned SHA-256. The trial also built a version A, which carried llvm-mingw's zip and unpacked it at install into
the shared `%LOCALAPPDATA%\qb64rust\toolchain`. The user chose B, the one kept, on 2026-12-22 (`docs\DECISIONS.md`);
"Measured" below compares the two.

It installs for the current user only, with no administrator prompt, into
`%LOCALAPPDATA%\Programs\QB64RustIDE`. The compiler writes libqb's objects into its own folder at the first
build, so it cannot live under `Program Files`. The user may choose another folder. One in which programs cannot be built
is refused ("Folders that cannot build" below), and when the profile's own name is the reason, `C:\QB64RustIDE` is
offered. A folder with other files in it is refused too.

The IDE is added to "Open with" for `.bas` files. A box, not ticked at first, makes it the program that opens them; the
uninstall puts back what did before.

The uninstall leaves the IDE's data in `%LOCALAPPDATA%\qb64rust-ide`: unsaved text, the open files, and the versions
of each file. An installer that is run again finds them there. `README.md`, "Settings and data", names what is in it.

## Building it

Inno Setup 7 must be installed (`winget install JRSoftware.InnoSetup.7`, which installs it for the current user).
QB64Rust must be checked out beside this repository, with the tag of the version in `qb64rust.json`. `cargo about` must be
installed; `notices\notices.py` says how. Until QB64Rust 0.11.0 is released, `qb64rust.json` has no SHA-256 and `build.py`
stops there.

```
python installer/build.py
```

It downloads `qb64rust-win-x64-<version>.zip` from QB64Rust's release page and the llvm-mingw zip from GitHub into
`target\installer\downloads\`, and keeps them for the next run. `--release-zip` and `--toolchain-zip` give files
already downloaded. The installer is `target\installer\out\qb64rust-ide-<version>-setup.exe`, and
`target\installer\build.json` holds its size and the sizes of its parts.

## Trying it in Windows Sandbox

Windows Sandbox must be turned on (the Windows feature `Containers-DisposableClientVM`). No other sandbox may be
open.

```
python installer/sandbox/run.py --setup <installer> install upgrade folder files
```

| Run | What it tries |
|---|---|
| `install` | Install, two builds, `--check`, F5 and the tutorial in the IDE, uninstall. Then install and `--check` as a user who is not an administrator |
| `upgrade` | An install over the trial's 0.9.0, over itself with unsaved text, and again after an uninstall, each with the IDE open |
| `folder` | Refused: a path with `&`, and a folder with other files, silently and on the page. Taken: a folder with a space |
| `files` | The box for `.bas` files, files opened with the IDE closed and open, three at once, and the uninstall |
| `probe` | Only writes one file, to check that Windows Sandbox works |

With no `--setup` it takes the installer that `build.py` made. `upgrade` starts from `--earlier`, else from the trial's
installer in `target\installer\previous\`. Each run has a sandbox of its own, which opens a window on the desktop and closes
it at the end. Do not click or type in that window: the run sends keys to the IDE. Each build inside has a limit of 300 s.

The results are in `target\installer\results\<run>\`: `results.json` with each check by its name and the errors, the logs,
`transcript.txt`, and pictures. `run.py` ends with 1 when a check failed. Three things only a person can judge, in the
pictures: the tutorial (`tutorial.png`), the installer's message about a folder (`folder-refused.png`), and whether Windows
asked which program opens a `.bas` file (`first-double-click.png`).

## Licenses of what goes inside

- The IDE: MIT, this repository's `LICENSE`, installed as `LICENSE.txt`. The libraries in it are named with their licenses
  and sources in `THIRD-PARTY-NOTICES.txt`.
- The compiler and libqb: QB64Rust's release zip, with its `LICENSE.txt` and `THIRD-PARTY-NOTICES.txt` inside
  `qb64rust\`.
- The help: QB64Rust's `docs\reference` and `docs\guide`, under its `LICENSE` (MIT). Neither folder nor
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

## Folders that cannot build

Measured on 2026-12-26 with a build of QB64Rust 0.11.0 from before its release (`cf7a748f`). A folder link stood in for the
IDE's folder, with `qb64rust\` and `toolchain\` in it, and `hello.bas` was built once for each character in its name.

| In the folder's name | Result | The path that fails |
|---|---|---|
| `$` | fails | the compiler's and the toolchain's |
| `&` `;` `=` | fails | the toolchain's |
| `#` | fails | the compiler's |
| `é`, which the Windows code page has | fails | the compiler's: clang does not find `common.h` in libqb's folder |
| `日`, which it does not have | fails | the compiler's; the toolchain's too, measured 2026-12-22 (QB64Rust's `STATUS.md`) |
| `'` with a space, as in `Jim O'Brien` | fails | not taken apart |
| `'` without a space | works | |
| a space, and each of `%` `!` `^` `(` `)` `,` `+` `@` `~` `` ` `` `[` `]` `{` `}` `-` `_` `.`, alone and with a space | works | |

All those that work, together in one name, also passed a build from nothing in a real folder, where libqb was compiled too
(24 s). So the installer refuses `$`, `&`, `;`, `#`, `=`, `'` and every character that is not ASCII.

## Checked against the spec `installer`

| Requirement | Result |
|---|---|
| For one user, with no administrator prompt | Passed as far as the sandbox shows: non-administrative install mode, `HKCU`, a folder under the profile. The first build wrote `libqb\build` with no access error |
| With no network | Passed: the sandbox had its network off, and `hello.bas` built and ran |
| A Start menu entry starts the IDE | Passed: "QB64Rust IDE" opened the window with Run enabled |
| An uninstall removes what the install and the builds put there | Passed for B. For A, the shared toolchain stays by design (design D3), and everything else goes |
