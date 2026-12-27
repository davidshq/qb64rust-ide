"""Tries the IDE's installer in fresh Windows Sandboxes (OpenSpec change windows-installer, design D12).

    python installer/sandbox/run.py [--setup <installer>] [--earlier <installer>] [<run> ...]

The runs, one sandbox for each; with none named, install:

    install   install, two builds, the IDE with F5 and the tutorial, uninstall, a user who is no administrator
    upgrade   over an earlier version, over itself with unsaved text, and after an uninstall, with the IDE open
    folder    the folders that are refused, and one with a space
    files     .bas files opened from Windows
    probe     a sandbox that only writes one file, timed

--setup is the installer to try, such as the release workflow's; else the one installer/build.py made. --earlier is the
older one that upgrade starts from; else the trial's, kept in target/installer/previous/.

For each run it fills target/installer/sandbox/in/ (mapped read-only to C:\\in: the two scripts, hello.bas and the
installers) and empties target/installer/results/<run>/ (mapped writable to C:\\out), writes a .wsb with the
network off, starts the sandbox and waits, with a time limit, for C:\\out\\done and for the sandbox to shut down.
It refuses to start beside another sandbox, and never retries. The results are results.json, logs and pictures. It ends
with 1 when a sandbox did not end or a check in it failed.
"""

import argparse
import csv
import io
import json
import shutil
import subprocess
import sys
import time
import tomllib
from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
OUT = REPO / "target" / "installer"
INSTALLERS = OUT / "out"
SANDBOX = Path(r"C:\Windows\System32\WindowsSandbox.exe")
# The host's processes of an open sandbox: the virtual machine's, which end when it shuts down, and the client's
# window, which stays until it is closed (measured by QB64Rust's tools/sandbox/run.py).
VM_PROCESSES = ("WindowsSandboxServer.exe", "vmmemWindowsSandbox")
CLIENT = "WindowsSandboxRemoteSession.exe"
# Seconds a run may take: the sandbox's start and shutdown, plus its installs, builds and checks.
LIMITS = {"probe": 300, "install": 1800, "upgrade": 2400, "folder": 1800, "files": 1500}
VERSION = tomllib.loads((REPO / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
SETUP = INSTALLERS / f"qb64rust-ide-{VERSION}-setup.exe"
# The trial's installer, with QB64Rust 0.9.0. It is not in INSTALLERS, which each build empties.
EARLIER = OUT / "previous" / "qb64rust-ide-setup-0.9.0.exe"
HELLO = '$CONSOLE:ONLY\r\nPRINT "Hello, world!"\r\n'
RESULT_KEYS = ("run", "checks", "errors")


def wsb(inside_command: str, read_only: Path, writable: Path) -> str:
    """The sandbox's configuration: no network or shared devices, `read_only` mapped to C:\\in, `writable` to
    C:\\out, and `inside_command` run at logon."""
    return f"""<Configuration>
  <Networking>Disable</Networking>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <PrinterRedirection>Disable</PrinterRedirection>
  <AudioInput>Disable</AudioInput>
  <VideoInput>Disable</VideoInput>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>{escape(str(read_only))}</HostFolder>
      <SandboxFolder>C:\\in</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
    <MappedFolder>
      <HostFolder>{escape(str(writable))}</HostFolder>
      <SandboxFolder>C:\\out</SandboxFolder>
      <ReadOnly>false</ReadOnly>
    </MappedFolder>
  </MappedFolders>
  <LogonCommand>
    <Command>{escape(inside_command)}</Command>
  </LogonCommand>
</Configuration>
"""


def inside_command(run: str) -> str:
    """The logon command for `run`: inside.ps1 with the run's name and the version the installer must show."""
    return f"powershell -NoProfile -ExecutionPolicy Bypass -File C:\\in\\inside.ps1 -Run {run} -Version {VERSION}"


def running(which: tuple[str, ...]) -> list[str]:
    """The processes of `which` running on the host."""
    listing = subprocess.run(
        ["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace", check=False
    ).stdout
    names = {row[0].lower() for row in csv.reader(io.StringIO(listing)) if row}
    return [p for p in which if p.lower() in names]


def read_results(folder: Path) -> dict:
    """The results.json a run wrote into `folder`, checked for the keys a report needs."""
    path = folder / "results.json"
    if not path.is_file():
        raise ValueError(f"no results.json in {folder}: read transcript.txt there")
    # Windows PowerShell 5.1 writes UTF-8 with a BOM.
    results = json.loads(path.read_text(encoding="utf-8-sig", errors="replace"))
    missing = [k for k in RESULT_KEYS if k not in results]
    if missing:
        raise ValueError(f"results.json lacks {missing}")
    return results


def report(run: str, folder: Path) -> bool:
    """Prints the results `run` wrote into `folder`. True when they are there and no check failed."""
    try:
        found = read_results(folder)
    except ValueError as error:
        print(f"{run}: {error}", flush=True)
        return False
    print(json.dumps(found, indent=2))
    print(f"{run}: {len(found['checks'])} checks, {len(found['errors'])} errors", flush=True)
    return not found["errors"]


def installers(run: str, setup: Path, earlier: Path) -> dict[str, Path]:
    """The installers `run` needs, by their names in C:\\in. Stops when one is missing."""
    needed = {"probe": {}, "upgrade": {"setup.exe": setup, "earlier.exe": earlier}}.get(run, {"setup.exe": setup})
    for file in needed.values():
        if not file.is_file():
            raise SystemExit(f"no {file}: build it with installer/build.py, or name one with --setup or --earlier")
    return needed


def prepare(run: str, needed: dict[str, Path]) -> tuple[Path, Path]:
    """Fills the read-only folder and empties the results folder for `run`; returns the .wsb and the results."""
    inside = OUT / "sandbox" / "in"
    if inside.exists():
        shutil.rmtree(inside)
    inside.mkdir(parents=True)
    for script in ("inside.ps1", "window.ps1"):
        shutil.copy2(HERE / script, inside / script)
    (inside / "hello.bas").write_text(HELLO, encoding="ascii", newline="")
    for name, file in needed.items():
        shutil.copy2(file, inside / name)
    results = OUT / "results" / run
    if results.exists():
        shutil.rmtree(results)
    results.mkdir(parents=True)
    config = OUT / "sandbox" / f"{run}.wsb"
    config.write_text(wsb(inside_command(run), inside, results), encoding="utf-8")
    return config, results


def run_one(run: str, needed: dict[str, Path]) -> bool:
    """One sandbox for `run`, waited for within its limit. True when it ended and no check in it failed."""
    if open_ := running(VM_PROCESSES + (CLIENT,)):
        raise SystemExit(f"a sandbox is already open ({', '.join(open_)}): close it first")
    config, results = prepare(run, needed)
    limit = LIMITS[run]
    print(f"{run}: starting Windows Sandbox, up to {limit} s", flush=True)
    started = time.monotonic()
    subprocess.run([str(SANDBOX), str(config)], check=False)
    first_file = None
    marker = results / ("probe.txt" if run == "probe" else "transcript.txt")
    ended = False
    while time.monotonic() - started < limit:
        if first_file is None and marker.exists():
            first_file = time.monotonic() - started
            print(f"{run}: the logon command ran after {first_file:.0f} s", flush=True)
        if (results / "done").exists() and not running(VM_PROCESSES):
            ended = True
            break
        time.sleep(1)
    total = time.monotonic() - started
    # The client's window stays open after the sandbox shuts down; it is this run's, since none was open before.
    for p in running((CLIENT,) if ended else VM_PROCESSES + (CLIENT,)):
        subprocess.run(["taskkill", "/f", "/im", p], capture_output=True, check=False)
    # A closed sandbox takes some seconds to go, and the next run refuses to start beside it.
    closing = time.monotonic()
    while running(VM_PROCESSES + (CLIENT,)) and time.monotonic() - closing < 60:
        time.sleep(1)
    timing = {"logon_seconds": round(first_file, 1) if first_file else None, "total_seconds": round(total, 1)}
    (results / "host.json").write_text(json.dumps(timing, indent=2) + "\n", encoding="utf-8")
    if ended:
        print(f"{run}: ended after {total:.0f} s", flush=True)
    else:
        print(f"{run}: did not end within {limit} s; the sandbox was closed", flush=True)
    # The results are written after each check, so a run that did not end has those it came to.
    return (run == "probe" or report(run, results)) and ended


def main(argv: list[str]) -> int:
    """Runs each named run in turn, and all of them even when one fails, since each has a sandbox of its own."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("runs", nargs="*", metavar="run", help=", ".join(LIMITS))
    parser.add_argument("--setup", type=Path, default=SETUP)
    parser.add_argument("--earlier", type=Path, default=EARLIER)
    args = parser.parse_args(argv)
    runs = args.runs or ["install"]
    if unknown := [run for run in runs if run not in LIMITS]:
        raise SystemExit(f"unknown run {unknown[0]!r}: give {', '.join(LIMITS)}")
    # Looked for first, so that a missing one does not end a series of long runs halfway.
    needed = {run: installers(run, args.setup, args.earlier) for run in runs}
    ended_well = [run_one(run, needed[run]) for run in runs]
    return 0 if all(ended_well) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
