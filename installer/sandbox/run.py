"""Tries the IDE's installer in a fresh Windows Sandbox (installer-trial, design D6).

    python installer/sandbox/run.py           install, two builds, the IDE's window, uninstall
    python installer/sandbox/run.py probe     a sandbox that only writes one file, timed

For each run it fills target/installer/sandbox/in/ (mapped read-only to C:\\in: inside.ps1, hello.bas and the
installer) and empties target/installer/results/<run>/ (mapped writable to C:\\out), writes a .wsb with the
network off, starts the sandbox and waits, with a time limit, for C:\\out\\done and for the sandbox to shut down.
It refuses to start beside another sandbox, and never retries. The results are results.json and screen.png.
"""

import csv
import io
import json
import shutil
import subprocess
import sys
import time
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
# Seconds a run may take: the sandbox's start and shutdown, plus the install, two builds and the IDE.
LIMITS = {"probe": 300, "install": 1500}
SETUP = "qb64rust-ide-setup.exe"
HELLO = '$CONSOLE:ONLY\r\nPRINT "Hello, world!"\r\n'
RESULT_KEYS = ("installer_bytes", "install_seconds", "builds", "left_after_uninstall")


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
    """The logon command for `run`: inside.ps1 with -Probe, or with -Install."""
    switch = "-Probe" if run == "probe" else "-Install"
    return f"powershell -NoProfile -ExecutionPolicy Bypass -File C:\\in\\inside.ps1 {switch}"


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
        raise SystemExit(f"no results.json in {folder}: read transcript.txt there")
    # Windows PowerShell 5.1 writes Set-Content as the system's code page, or with a BOM; both read as utf-8-sig
    # here, since the file holds only ASCII apart from paths.
    results = json.loads(path.read_text(encoding="utf-8-sig", errors="replace"))
    missing = [k for k in RESULT_KEYS if k not in results]
    if missing:
        raise SystemExit(f"results.json lacks {missing}")
    return results


def prepare(run: str) -> tuple[Path, Path]:
    """Fills the read-only folder and empties the results folder for `run`; returns the .wsb and the results."""
    inside = OUT / "sandbox" / "in"
    if inside.exists():
        shutil.rmtree(inside)
    inside.mkdir(parents=True)
    shutil.copy2(HERE / "inside.ps1", inside / "inside.ps1")
    (inside / "hello.bas").write_text(HELLO, encoding="ascii", newline="")
    if run != "probe":
        setup = INSTALLERS / SETUP
        if not setup.is_file():
            raise SystemExit(f"no {setup}: run installer/build.py first")
        shutil.copy2(setup, inside / setup.name)
    results = OUT / "results" / run
    if results.exists():
        shutil.rmtree(results)
    results.mkdir(parents=True)
    config = OUT / "sandbox" / f"{run}.wsb"
    config.write_text(wsb(inside_command(run), inside, results), encoding="utf-8")
    return config, results


def run_one(run: str) -> bool:
    """One sandbox for `run`, waited for within its limit. True when it ended with its results."""
    if open_ := running(VM_PROCESSES + (CLIENT,)):
        raise SystemExit(f"a sandbox is already open ({', '.join(open_)}): close it first")
    config, results = prepare(run)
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
    timing = {"logon_seconds": round(first_file, 1) if first_file else None, "total_seconds": round(total, 1)}
    (results / "host.json").write_text(json.dumps(timing, indent=2) + "\n", encoding="utf-8")
    if not ended:
        print(f"{run}: did not end within {limit} s; the sandbox was closed", flush=True)
        return False
    print(f"{run}: ended after {total:.0f} s", flush=True)
    if run != "probe":
        print(json.dumps(read_results(results), indent=2))
    return True


def main(argv: list[str]) -> int:
    """Runs each named run in turn; stops at the first that does not end."""
    runs = argv or ["install"]
    for run in runs:
        if run not in LIMITS:
            raise SystemExit(f"unknown run {run!r}: give probe or install")
    for run in runs:
        if not run_one(run):
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
