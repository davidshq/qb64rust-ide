# Design

## Context

See proposal.md for why. The trial (`openspec\changes\archive\2026-12-22-installer-trial\design.md`) left a working Inno
Setup script, `installer\build.py`, and a runner for Windows Sandbox. Its decisions stand: Inno Setup 7, one user, the
toolchain unpacked in the IDE's folder (user, 2026-12-22). `installer\README.md` holds its numbers.

What shapes this change:

- **`build.py` is fixed to QB64Rust `v0.9.0`** and does not check the release zip's SHA-256. The toolchain's zip is
  checked by QB64Rust's own `toolchain install --from-zip`.
- **The script's version is `0.0.1`, written by hand**, beside the one in `Cargo.toml`.
- **`DisableDirPage=yes`** was needed only for 0.9.0, which failed with a space in its own path. 0.10.0 fixed that.
- **Some characters in the path of the compiler or of the toolchain still fail every build** (QB64Rust's
  `docs\todo\STATUS.md`, known bugs, and `installer\README.md`, "Folders that cannot build"). Both are in the IDE's
  folder, so this decides which folders the installer may take. A program's own folder may have any name.
- **`src\main.rs` ignores its arguments**, so Windows cannot hand the IDE a file.
- **Every running IDE holds a lock on a folder `sessions\<n>`** (`src\session.rs`), which the system frees when it ends.
- **The window's first size already fits a small screen** (spec `window-layout`), so nothing is left to do for it.

## Goals / Non-Goals

**Goals:**
- One place that names the QB64Rust version, read by the installer and by the IDE.
- A release that is built by a script from a tag, so that the next one costs a version number and a changelog.
- Every requirement about an installed IDE checked in Windows Sandbox, by the installer that would be published.

**Non-Goals:**
- Fixing the toolchain's path in QB64Rust. When it is fixed there, D3's check is removed.
- A workflow that tests each push. The release workflow runs the tests; one for pushes is a change of its own.
- Moving the user's other settings, such as QB64pe's, into the IDE.

## Decisions

**D1. The installer is built only when QB64Rust 0.11.0 is released with what the IDE uses.** The IDE rests on answers that
no release has yet: `textDocument/semanticTokens/full`, `textDocument/selectionRange`, and the origin of each word in hover
and completion. They are on QB64Rust's branch `fixing-things`, which becomes 0.11.0, since its commit `cf7a748f` of
2026-12-26. So task 1.1 checks the tag before the candidate is built, and stops there when one is missing. What needs no
release (groups 3 to 6) is built before it. *Alternative:* build a compiler from a commit, as
the trial did once. Not taken: a published installer must carry a published compiler.

**D2. `installer\qb64rust.json` pins QB64Rust.** It holds the version and the SHA-256 of `qb64rust-win-x64-<version>.zip`.
`build.py` reads both, and refuses a zip with another hash. The IDE compiles the version in with `include_str!`, as the
version it is made for (spec `health-check`, "An older compiler is named"). GitHub shows a digest for each release file, so
the hash can be compared with that when the file is written. *Alternative:* the version alone. Not taken: the zip goes into
an installer that other people run.

**D3. The installer asks for the folder, and checks its path.** `DisableDirPage=auto` shows the page at a first install and
hides it when an earlier one is found (Inno Setup's documentation, "[Setup]: DisableDirPage"). The offered folder stays
`{autopf}\QB64RustIDE`. A function in `[Code]` finds the first character of a path that the toolchain cannot take. It is
called from `NextButtonClick` on that page, and from `PrepareToInstall`, which also runs in a silent install. When the
offered folder itself fails, because the profile's name does, `{sd}\QB64RustIDE` is offered.
- The characters are `$`, `&`, `;`, `#`, `=`, `'` and every one that is not ASCII, as task 2.1 measured. An apostrophe fails
  only beside a space, and is refused always, so that the rule stays one list.
- The IDE needs the same list for the health check. It is in both places, with a test that reads the script and compares
  them.
- A folder that holds anything is refused too, unless it is the earlier install's (`PrevAppDir`) or holds
  `qb64rust-ide.exe`. The install deletes `reference`, `guide` and `toolchain` in its folder first, which in `D:\Projects`
  could be the user's own. The program counts because an uninstall while the IDE runs may leave it with no record of the
  install, and the next install would then refuse the folder it offers.
- *Alternative:* keep the page hidden. Not taken: a person whose profile is `Tom & Ann` could then not build anything, and
  would have no way out.

**D4. The Restart Manager closes a running IDE.** `CloseApplications=yes` is Inno Setup's default: it finds programs that
use files to be replaced, asks, and closes them; a silent install closes them without asking. `force` is not used, since it
can lose work. `RestartApplications=no`, because a restart needs the IDE to register for it. The IDE writes unsaved text
within one to five seconds of typing (spec `session`), and gpui handles both a window's close message and the end of a
session (`gpui_platform_windows` 0.3.0, `events.rs` and `platform.rs`). The language server is a second process with no
window that holds `qb64rust.exe`. Whether it has ended by the time the files are replaced is not known: task 2.3 tries it.
If it has not, the script waits for it in `PrepareToInstall`.

**D5. `.bas` files.** Everything is written under `HKCU\Software\Classes`, which holds one user's file types.
- Always: a type `QB64RustIDE.bas` with its name, icon and command `"{app}\qb64rust-ide.exe" "%1"`, and its name as a value
  under `.bas\OpenWithProgids`, which Microsoft's documentation prefers for "Open with".
- With the box ticked: the default value of `.bas` becomes that type. The value it replaces is kept under the type's own
  key. The uninstall puts it back, and only when `.bas` still names the IDE.
- `ChangesAssociations=yes`, so that Explorer reads the change at once.
- A choice made in Windows ("Always use this app") is stored elsewhere and wins. The installer does not touch it.
- The box is off by default. This is Claude's recommendation of 2026-12-26: many who try the IDE have QB64pe or VS Code
  for these files.
- `.bi` and `.bm` files are not registered: they are parts of a program and rarely opened alone.
- *Not checked:* whether today's Windows 11 opens the file at the first double click or first asks which program to use.
  Task 3.3 looks.

**D6. A second IDE hands its files to the first through a folder.** `main` reads its arguments before it opens a window.
With files and another IDE running, it writes their full paths to a new file in `<data>\open\`, under a temporary name first
and then renamed, so that it is never read half written. A running IDE looks in that folder four times a second. It claims
a request by making a file `.mine` beside it, opens the files as Open does, and brings its window to the front.
- The second IDE waits up to three seconds for the request to be claimed. If it is not, the second takes it back the same way
  and opens its own window. The system lets only one of the two make the file, so a program is never opened by both.
  Renaming the request does not do this: on Windows both renames can succeed, since the second one follows the file to its
  new name (a test with two claimants on 2026-12-26 opened one request twice).
- Whether another IDE runs is read from the session locks, without taking one. With several running, whichever claims the
  request first has it.
- Windows lets a program take the foreground only under conditions; the process the user has just started has the right,
  and passes it on with `AllowSetForegroundWindow(ASFW_ANY)` before it writes the request (Microsoft's documentation of
  that function). The call comes from `windows-sys`, which the IDE's dependencies already build.
- Explorer starts one process for each selected file. Each writes a request of its own. With no IDE running yet, several
  would each see none and open a window. So a starting IDE first takes a lock `<data>\open\starting`, and holds it until its
  session lock is taken.
- *Alternatives:* a named pipe, which needs no polling but more code for one system only, while the folder works on Linux and
  macOS too. Not handing over at all, so that each double click opens a window: not taken, since rule 1 of study 01 §4 is
  one window.

**D7. The health check is one module with no window, `src\health.rs`.** It takes the `Setup` and gives a list of parts, each
with a state, details and advice. The window turns it into a page of the Help tab, as About is; `--check <file>` writes it as
text. The parts, in order:

| Part | How it is checked |
|---|---|
| Compiler | `qb64rust --version` runs; its version against D2's |
| Toolchain | `qb64rust toolchain path`, with the variable the IDE's builds get |
| Language server | started, answers `initialize`; which of the capabilities the IDE uses are missing |
| Help | the reference's contents, a word's page and the tutorial's first chapter can be read |
| A small build | `$CONSOLE:ONLY`, a `PRINT` and `SYSTEM`, built and run in a temporary folder, its output compared. When it fails and a path has one of D3's characters, that is named as the reason |

The first four take moments and are shown at once. The build can take about 30 seconds, when it is the first
(`installer\README.md`), and its row is filled in later. The study's list had the first four. The build is added because it
alone shows that a virus scanner or a missing right does not stop the programs.
- The characters explain a failed build and are no failure by themselves: some fail only in the compiler's path and others
  only in the toolchain's, and a compiler named by `QB64RUST` may have the two apart.
- What an older compiler cannot do is read from the server's capabilities, not from a table of versions.
- *Alternative:* a check at every start. Not taken: a start with no compiler already says so in the status line.

**D8. The new version comes from the address that GitHub's "latest release" page leads to.** The IDE runs Windows' own
`curl.exe` from the system folder, as QB64Rust's toolchain download does, for
`https://github.com/davidshq/qb64rust-ide/releases/latest`, and reads where it redirects. Tried on 2026-12-26: QB64Rust's
leads to `/releases/tag/v0.10.0`, and this repo's, with no release, to `/releases`, which counts as none. The time limit is
15 seconds. Versions are compared as three numbers, so that 0.10.0 is newer than 0.9.0. The request's `User-Agent` is
`qb64rust-ide`, with no version.
- *Alternatives:* GitHub's API, which limits requests per address and gives nothing more that is needed. An HTTP library in
  the IDE: not taken for one request.
- **Only when chosen.** A check at the start would tell more people about a release, but it sends a request that nobody
  asked for. It can be added later as a setting.

**D9. The licenses of the libraries come from `cargo about`.** The IDE's executable is built from several hundred crates
(574 in `cargo metadata` for Windows, those of builds and tests among them). Their licenses are MIT, Apache-2.0, BSD and
similar. One in the executable is MPL-2.0, `option-ext`, for which the notice must also say where its source is (`dwrote`,
the other, is only in the tests). None is under
the GPL alone. `installer\notices\about.toml` lists the licenses accepted, so that a new one stops the build, and the
template writes `THIRD-PARTY-NOTICES.txt`. `gpui-kit-assets` has the Lucide icons under a license file of its own,
`LICENSE-LUCIDE`, which is added by name. The version of `cargo-about` is pinned in the workflow. The text is made at each
build and not committed.

**D10. A tag builds the release on GitHub.** `.github\workflows\release.yml` follows QB64Rust's `release-vsix.yml`:

1. On a tag `v<version>`: the tag, `Cargo.toml` and the first heading of `CHANGELOG.md` must name one version.
2. Check out this repo and, beside it, QB64Rust at the tag of D2.
3. `cargo test`, the tests of the Python scripts, and `python installer/build.py`.
4. Check the result: the executable's version, no path of a developer's machine in it, the notices there.
5. Keep `qb64rust-ide-<version>-setup.exe` and its `.sha256` as the run's files. On a tag only, publish them as a release.

Started by hand it stops before publishing, which gives a candidate to try. The runner's image has Inno Setup 6.7.1 (the
image of 2026-12-13), so the workflow installs 7.1.1 from its GitHub release, checked against a pinned SHA-256. The
screenshot tests need a graphics device. If the runner has none that works, they are left out there and run on the
development machine before the tag. *Alternative:* build on the development machine and upload. Not taken: the executable
would hold local paths, and the next release would rest on one machine's state.

**D11. The version has one place, `Cargo.toml`.** `build.py` reads it and gives it to the script and the file's name. The
first release is 0.1.0, unless the user names another when the candidate is ready.

**D12. Windows Sandbox checks the candidate, not a local build.** `inside.ps1` grows into these runs, each in a fresh
sandbox:

| Run | What it shows |
|---|---|
| `install` | As in the trial, then `--check`; the IDE started, F5 pressed, the tutorial opened, with a picture of each |
| `upgrade` | The trial's 0.9.0 installer, a build, the IDE left open, then the candidate over it. The candidate over itself, with unsaved text in the open IDE, since the trial's kept none. Then an uninstall with the IDE open: what it leaves, and that the candidate installs again into the same folder |
| `folder` | A folder with a space; silent installs into one with `&` and into one with a `guide` of its own, which must fail and change nothing |
| `files` | The box ticked: a double click's command with the IDE closed, open, and three files at once; the uninstall |

Keys and clicks are sent with Windows' `SendInput`, since gpui-kit's driver is only in debug builds. A user who is not an
administrator is tried with an account made inside the sandbox.

## Risks / Trade-offs

- [0.11.0 is released without the server's answers] → task 1.1 finds it before a candidate is built.
- [Windows SmartScreen warns about the installer, since it is not signed] → the README and the release's notes say what
  appears and how to go on, and give the SHA-256. Microsoft's documentation says that a certificate alone does not end the
  warning either: a file earns its reputation. The user decides on signing later.
- [Smart App Control, on some Windows 11 machines, blocks unsigned programs, perhaps also those the user builds] → named in
  the README. It was not tried.
- [One of three trial runs hung in its first build, cause unknown] → the sandbox's runs keep their limit of 300 seconds and
  list what still runs. If it happens again, it is looked into before the release.
- [The IDE looks into a folder four times a second] → one listing of a folder that is nearly always empty. One look takes
  0.14 ms, so 0.55 ms in each second (measured 2026-12-26).
- [The build on GitHub takes long: gpui, the tests' wgpu and `lzma2/max`] → it runs only for a candidate and a tag. The
  build of the crates is cached.

## Migration Plan

1. QB64Rust 0.11.0 is released. The tasks are applied on a branch.
2. The workflow is run by hand; the candidate goes through D12's runs, and the user tries it.
3. The user agrees to the version and the tag. The tag publishes.
4. A fault found later is fixed in a new version. The release is marked as a prerelease meanwhile, which takes it out of
   GitHub's "latest" and so out of D8's answer.
