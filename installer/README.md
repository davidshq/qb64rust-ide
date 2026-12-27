# The installer

It builds the IDE's Windows installer and tries it in Windows Sandbox (`docs\studies\01-the-ide.md` §8, step 2). The
designs are those of the OpenSpec changes `installer-trial` and `windows-installer`.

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
the shared `%LOCALAPPDATA%\qb64rust\toolchain`. The user chose B, the one kept, on 2026-12-22 (`docs\DECISIONS.md`).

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
installed; `notices\notices.py` says how.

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

The candidate for 0.1.0 with QB64Rust 0.11.0, built on GitHub on 2026-12-27. The trial of 2026-12-21, which also compared
two ways to carry the toolchain, is in `docs\archived\devnotes-completed.md`.

What goes in:

| Part | Size |
|---|---|
| `qb64rust-ide.exe`, release, C runtime linked in | 36.1 MB |
| The compiler's folder (`qb64rust.exe`, libqb, notices, `MANUAL.md`) | 38.7 MB, from a 10.3 MB zip |
| The help, 536 files of the reference and the guide | 1.7 MB |
| llvm-mingw | 471.6 MB, from a 190.7 MB zip |
| **The installer** | **92.1 MB** |

`ISCC.exe` took 94 to 98 s with `lzma2/max`. The whole run on GitHub took 29 minutes with no build cache and 8 with one.

In Windows Sandbox with no network, on the development machine (8 cores):

| | |
|---|---|
| Install, silent | 66 to 126 s, and 154 s over itself with the IDE open |
| Disk after the first builds | 555 MB, all in the IDE's folder |
| First build of `hello.bas` (libqb's objects built) | 30 to 39 s, and 74 s once |
| Second build | 0.9 s |
| The IDE's window | in 1.9 s |
| Uninstall | 8 to 18 s, and 51 s once |

The four runs passed all their 57 checks. The run `folder` was repeated after `DirExistsWarning=no` was added. What they
do not check by themselves:

- **An uninstall while the IDE is open** leaves the IDE running, and its `qb64rust-ide.exe` and `qb64rust.exe` in the
  folder. Installing again into that folder works.
- **A chapter of the tutorial.** The run shows the contents with the chapters, and opens none.
- **The folder offered when the profile's own name cannot build**, such as `C:\Users\Tom & Ann`. No run has such a user.

**Windows SmartScreen** stops the downloaded installer with "Windows protected your PC". More info shows "Unknown
publisher" and the button Run anyway, which starts it. This was seen in a sandbox with its network on. The file was marked
as a download by hand, so what a browser says while it downloads was not seen. Smart App Control was not tried.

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
