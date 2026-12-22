# Proposal

## Why

Step 2 of `docs\studies\01-the-ide.md` §8 is one Windows installer with the IDE, `qb64rust`, its C++ toolchain
and the reference inside. The panel's desktop engineer asked for a rough one at the start of step 1 (study
§10): the toolchain is a 190 MB download that unpacks to about 460 MB, so the installer's size and its time to
install are the first things a person meets, and nobody has measured them. Study §12 lists "the installer's
size, and which tool builds it" as not checked, and QB64Rust's `docs\studies\73-ide.md` asks whether an
installer can take the compiler from QB64Rust's release files as they are.

One more fact shapes the installer before any measurement: the compiler builds libqb's objects inside its own
`libqb\build` folder at the first build, so it cannot live under `Program Files` (QB64Rust's `docs\MANUAL.md`,
"Setting it up"). The installer must install for one user, into a folder that user can write to.

## What Changes

- **A rough installer, built with Inno Setup 7**, from a script in a new `installer\` folder. It installs for
  the current user only, with no administrator prompt, into the user's own Program Files folder. It holds the
  IDE, QB64Rust 0.9.0's compiler and libqb taken unchanged from the release zip `qb64rust-win-x64-0.9.0.zip`,
  the reference's pages from QB64Rust's tag `v0.9.0`, and the C++ toolchain. It adds a Start menu entry. It
  installs with no network.
- **Two versions of it, which differ only in how the toolchain is carried** (design D3):
  - **A, the zip:** the toolchain's own zip goes inside, and the installer's last step runs
    `qb64rust toolchain install --from-zip`, which checks it and unpacks it where the compiler always looks.
  - **B, unpacked:** the toolchain's files go inside, compressed by Inno Setup, and are installed in the IDE's
    folder. The IDE tells the compiler where they are.
- **The installed IDE finds its own compiler, toolchain and reference** in its folder, before it looks at
  `PATH` or a checkout of QB64Rust beside it.
- **A script that tries each version in Windows Sandbox**, which starts clean each time, with its network off.
  It measures the installer's size, the time to install, the disk used, the first and the second build of a
  program, and what an uninstall leaves behind, and takes a picture of the IDE's window.
- **The results are written into the study** (§7, §8 step 2, §12) and into QB64Rust's `docs\studies\73-ide.md`.
  Which version step 2 builds on, or whether it starts again, is put to the user with the numbers.
- No `.bas` file association, no check for a new version, no health check and no signing. Those are step 2's.

## Capabilities

### New Capabilities

- `installer`: what installing the IDE on Windows does: for one user and with no administrator prompt, with
  no network, what goes where, the Start menu entry, and what an uninstall removes.

### Modified Capabilities

- `running`: the compiler is looked for in the IDE's own folder first, and a toolchain in that folder is given to
  the compiler.
- `help`: the reference's pages are looked for in the IDE's own folder first.

## Impact

- New: `installer\qb64rust-ide.iss` (the Inno Setup script), `installer\build.py` (gathers the files and builds
  both versions), `installer\sandbox\` (the Windows Sandbox configuration and the script that runs inside it),
  and `installer\README.md`.
- `.cargo\config.toml`: the IDE links the C runtime statically, since a clean Windows has no `VCRUNTIME140.dll`
  (found in the first sandbox run).
- `src\compiler.rs`: the lookups of the compiler and the reference gain the IDE's own folder; the build sets
  `QB64RUST_TOOLCHAIN_ROOT` when a toolchain lies in that folder. Unit tests for both.
- A tool on the host: Inno Setup 7.1.1 (`winget install JRSoftware.InnoSetup.7`), installed only with the
  user's yes. Its license allows any use; its authors ask commercial users to buy a license (jrsoftware.org).
- Nothing changes in QB64Rust's code. Its `docs\studies\73-ide.md` gets the answer to its release-files row.
- `README.md` gets a short "Installer" section.
