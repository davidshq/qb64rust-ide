# Design

## Context

See proposal.md for why. What the installer has to carry, measured or read on 2026-12-21:

| Part | Size | Where it comes from |
|---|---|---|
| The IDE, `qb64rust-ide.exe` | 28.4 MiB (study §7) | `cargo build --release` in this repo |
| The compiler, libqb, its notices and `MANUAL.md` | 9.96 MB zipped | QB64Rust's release file `qb64rust-win-x64-0.9.0.zip` |
| The reference's pages | not measured | `docs\reference\entries` at QB64Rust's tag `v0.9.0` |
| The C++ toolchain, llvm-mingw `20260922-ucrt-x86_64` | 190 MB zipped, about 460 MB unpacked | GitHub, pinned by name and SHA-256 in QB64Rust's `crates\driver\src\toolchain.rs` |

How the compiler finds a toolchain on Windows (`toolchain::find` in the same file): `--toolchain-root`, then the
variable `QB64RUST_TOOLCHAIN_ROOT`, then a QB64pe folder if one is named, then the installed toolchain under
`QB64RUST_TOOLCHAIN_HOME` or `%LOCALAPPDATA%\qb64rust\toolchain`. `qb64rust toolchain install --from-zip <zip>`
checks a zip against the pinned SHA-256 and unpacks it into that installed place.

How the IDE finds the compiler and the reference today (`src\compiler.rs`): the variables `QB64RUST` and
`QB64RUST_REFERENCE`, then `PATH` for the compiler, then a checkout of QB64Rust beside this repo. An installed
IDE has neither.

QB64Rust already starts Windows Sandbox from a script: `tools\sandbox\run.py` writes a `.wsb` with a mapped
folder and a logon command, and waits for the sandbox's processes to end. Windows Sandbox's network worked for
a download on 2026-12-01 (QB64Rust's `docs\rules\testing.md`).

## Goals / Non-Goals

**Goals:**
- Numbers for step 2: the installer's size, the time to install, the disk used, and the first build's time, for
  each way of carrying the toolchain.
- The problems a clean Windows shows that this machine hides: a missing runtime library, the window failing to
  draw, a path that only exists here.
- An installer script good enough that step 2 can start from it, or a clear reason to start again.

**Non-Goals:**
- The `.bas` file association, the health check, a check for a new version, a release on GitHub (step 2).
- Signing. Windows SmartScreen's warning cannot be seen in this trial: a file copied into the sandbox through a
  mapped folder has no mark of the web. Step 2 tries a downloaded copy.
- Tests of the installer in `cargo test`. The trial's check is the run in Windows Sandbox.
- An installer for Linux or macOS (step 8).

## Decisions

**D1. Inno Setup 7 builds the installer.** Inno Setup is a script compiler, `ISCC.exe`, that writes one
`setup.exe`. Its documentation, read on 2026-12-21 (jrsoftware.org, "[Setup]: PrivilegesRequired",
"Constants", "[Setup]: Compression"), gives what this needs: `PrivilegesRequired=lowest` runs with no
administrator prompt, `{autopf}` then means the user's own Program Files folder, and `lzma2` with
`SolidCompression=yes` compresses all files as one stream. Version 7.1.1 is the current release (2026-10-28) and
is on winget as `JRSoftware.InnoSetup.7`. Its license allows any use; its authors ask commercial users to pay.
*Alternatives:*
- WiX, which builds an MSI. Not taken for the trial: an MSI installs for one user less naturally, and its
  XML is longer for the same result.
- Velopack, which installs into `%LocalAppData%\{packId}` and updates the app itself. Not taken now: its
  documentation says the app's folder "will be fully replaced while doing updates", which would delete libqb's
  built objects at each update, and the update check is step 2's question. Looked at again then.
- NSIS. Not taken: it does the same as Inno Setup, in a lower-level script language.

**D2. It installs for one user, into `{autopf}\QB64RustIDE`.** The compiler writes `libqb\build` in its own
folder at the first build, so the folder must be the user's (proposal, Why). With `PrivilegesRequired=lowest`
this is the user's own Program Files folder, `%LOCALAPPDATA%\Programs` (seen in the sandbox on 2026-12-21). The
folder's name has no space: in the first sandbox run, `QB64Rust IDE`, QB64Rust 0.9.0's compiler failed every
build, because it wrote its own path unquoted into the program's makefile. That is fixed in QB64Rust after 0.9.0
(the user chose on 2026-12-21 to fix it there and keep the trial on 0.9.0 without the space). The Start menu entry goes in the user's own Start menu. `[UninstallDelete]` removes
`{app}\qb64rust\libqb\build`, which the install did not write and so would otherwise stay.

**D3. Two versions, built from one script with one switch, differing only in the toolchain.**

| | A, the zip | B, unpacked |
|---|---|---|
| Inside the installer | The llvm-mingw zip, as GitHub serves it | Its files, compressed with the rest |
| At install | The last step runs `qb64rust toolchain install --from-zip` on the zip, then deletes the zip | Inno Setup writes the files to `{app}\toolchain` |
| Where it ends up | `%LOCALAPPDATA%\qb64rust\toolchain`, shared with the compiler download and the VS Code extension | The IDE's folder, removed by an uninstall |
| What the IDE does | Nothing: the compiler finds it | Sets `QB64RUST_TOOLCHAIN_ROOT` for the compiler (D4) |

A reuses QB64Rust's own checksum and place, so the installer holds no second copy of the pin. B may be smaller,
since LZMA2 over the whole folder usually beats the zip's per-file compression, and its install may be faster.
Neither is assumed: the trial measures both. **Chosen: B** (user, 2026-12-22): 90.7 MB against 194.7 MB, an
install of about 67 s against 34 s, and nothing left after an uninstall. A's switch is removed from the script,
the builder and the sandbox runner. *Alternative:* B's files written into
`%LOCALAPPDATA%\qb64rust\toolchain\llvm-mingw-…` by the installer. Not taken: the installer would then have to
know the pinned folder's name and the compiler's `install.lock`, a second copy of QB64Rust's knowledge
(study §4, rule 8).

**D4. The IDE looks in its own folder first.** The order is in the specs `running` and `help`: the variable,
then the IDE's folder (`qb64rust\qb64rust.exe`, `reference\entries`, `toolchain`), then the existing places.
The folder is that of `std::env::current_exe()`. The toolchain is given as `QB64RUST_TOOLCHAIN_ROOT` on the
compiler's process, not as `--toolchain-root`, so that every command the IDE starts gets it from one place: the
build today, `qb64rust dap` in step 3. It goes only to the IDE's own compiler: another one, such as a
developer's build named by `QB64RUST`, may pin another llvm-mingw and finds its own. The installed layout is:

```
QB64RustIDE\
  qb64rust-ide.exe
  qb64rust\            the release zip's top folder, renamed: qb64rust.exe, libqb\, MANUAL.md, notices
  reference\entries\   the reference's pages
  toolchain\           version B only
```

**D5. `installer\build.py` gathers the files; nothing is copied into this repo.** It takes the release zip and
the toolchain zip from paths given to it or downloads them (the host's downloads work), takes the reference with
`git archive v0.9.0 docs/reference/entries` from `..\QB64Rust`, builds the IDE with `cargo build --release`, and
runs `ISCC.exe` twice. For B it checks and unpacks the toolchain with the release's own
`qb64rust toolchain install --from-zip` into a scratch `QB64RUST_TOOLCHAIN_HOME`, so the checksum is QB64Rust's.
Everything it makes goes under `target\installer\`, which git ignores.

**D6. The trial runs in Windows Sandbox, with its network off.** `installer\sandbox\run.py` writes a `.wsb`
with networking disabled, the installers mapped read-only and a results folder mapped writable, and a logon
command that runs `inside.ps1`. Inside, for each version in a fresh sandbox:

1. Install silently (`/VERYSILENT /SUPPRESSMSGBOXES`), timed.
2. Measure the IDE's folder, and `%LOCALAPPDATA%\qb64rust` for A.
3. Build `hello.bas` twice with the installed compiler, the way the IDE's Run does, timed. The first build makes
   libqb's objects.
4. Start the IDE from its Start menu shortcut, wait for its window, and save a picture of the screen.
5. Uninstall silently, and list what is left in the IDE's folder, the Start menu and `%LOCALAPPDATA%\qb64rust`.

The results are a JSON file and the picture per version. Run Ctrl+F5 inside the IDE itself is not automated:
gpui-kit's driver is only in a debug build with the `driver` feature, not in the installed one. Step 3 of the
list runs the same command the IDE runs; the picture shows that the window draws and that Run is enabled.
*Alternative:* QB64Rust's `tools\sandbox\run.py` itself. Not taken: it is built around its test family and its
programs; the trial borrows its approach, not its code, and lives in this repo.

**D7. The results go into the study, and the choice to the user.** Study §7 gets the numbers, §8's step 2 row
the tool and the chosen layout, §12 loses "the installer's size, and which tool builds it". QB64Rust's
`docs\studies\73-ide.md` row "A release the installer can take the compiler and the C++ toolchain from" gets
its answer. Which version step 2 keeps is put to the user with the panel's view; the losing version's switch is
removed then, and with it the parts of the specs it needs (B's toolchain requirement, if A wins).

## Risks / Trade-offs

- [The IDE's window may not draw in Windows Sandbox, which has no GPU of its own] → that is a finding, not a
  failure of the trial. The picture shows it. gpui draws with Direct3D 11, which Windows can run in software
  (WARP); whether gpui accepts that is not known.
- [A runtime library the IDE or the compiler needs is missing on a clean Windows] → also a finding. The
  release zip's compiler is linked as QB64Rust's release builds it; the IDE's own build is checked with its
  imports listed (`llvm-objdump -p` from the toolchain) before the sandbox run.
- [`ISCC.exe` with `lzma2/max` over 460 MB may take minutes and much memory] → `build.py` reports the time.
  `lzma2/ultra64` is tried only if `max` leaves the size in question.
- [Inno Setup on the host is a new tool on the user's machine] → installed only with the user's yes (task 1.1).
- [Version A's toolchain stays after an uninstall] → by design, since the compiler download and the VS Code
  extension share it. The trial records it; step 2 decides.
- [The trial's code may be thrown away] → it is kept small: one script, one builder, one sandbox runner, and
  the IDE's lookups, which step 2 needs either way.
