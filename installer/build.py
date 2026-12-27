"""Builds the IDE's installer (OpenSpec changes installer-trial, design D5, and windows-installer, D2, D9 and D11).

It gathers the IDE's files into target/installer/stage/, unpacks the C++ toolchain, and runs Inno Setup's
ISCC.exe into target/installer/out/qb64rust-ide-<version>-setup.exe:

    stage/qb64rust-ide.exe        cargo build --release of this repo
    stage/LICENSE.txt             this repo's LICENSE
    stage/THIRD-PARTY-NOTICES.txt the licenses of the libraries in the IDE, made by notices/notices.py
    stage/qb64rust/...            the top folder of QB64Rust's release zip, renamed
    stage/reference/..., stage/guide/...
                                  the help: these folders of QB64Rust's docs at the tag, by git archive
    toolchain-home/<release>/     the toolchain, unpacked by the release's own
                                  `qb64rust toolchain install --from-zip`, installed as {app}/toolchain

installer/qb64rust.json names the QB64Rust release it carries and the SHA-256 of its zip; a zip with another one is
refused. The IDE's version is the one in Cargo.toml.

The release zip and the toolchain zip are taken from --release-zip and --toolchain-zip, else downloaded into
target/installer/downloads/<name>/ (kept for the next run). The toolchain's address is read from QB64Rust's
crates/driver/src/toolchain.rs at the tag, so its pin has one place. Sizes and times go to
target/installer/build.json.

Usage: python installer/build.py [--release-zip <zip>] [--toolchain-zip <zip>] [--iscc <ISCC.exe>]
"""

import argparse
import hashlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import time
import tomllib
import urllib.request
import zipfile
from pathlib import Path

from notices import notices

REPO = Path(__file__).resolve().parents[1]
QB64RUST = REPO.parent / "QB64Rust"
PINNED = json.loads((REPO / "installer" / "qb64rust.json").read_text(encoding="utf-8"))
VERSION = PINNED["version"]
TAG = f"v{VERSION}"
RELEASE_NAME = f"qb64rust-win-x64-{VERSION}.zip"
RELEASE_URL = f"https://github.com/davidshq/QB64Rust/releases/download/{TAG}/{RELEASE_NAME}"
OUT = REPO / "target" / "installer"
SCRIPT = REPO / "installer" / "qb64rust-ide.iss"
DOCS = "docs"
HELP = ("reference", "guide")


def ide_version(cargo_toml: str) -> str:
    """The IDE's version in the text of its Cargo.toml."""
    return tomllib.loads(cargo_toml)["package"]["version"]


def check_sha256(file: Path, pinned: str | None) -> None:
    """Stops unless `file` has the SHA-256 that installer/qb64rust.json pins."""
    with file.open("rb") as f:
        found = hashlib.file_digest(f, "sha256").hexdigest()
    if pinned is None:
        raise SystemExit(f"installer/qb64rust.json pins no sha256 yet; {file.name} has {found}")
    if found != pinned:
        raise SystemExit(f"{file.name} has the SHA-256 {found}, and installer/qb64rust.json pins {pinned}")


def toolchain_url(source: str) -> str:
    """The llvm-mingw zip's address in the text of QB64Rust's toolchain.rs (its `pub const URL`)."""
    found = re.search(r'pub const URL: &str =\s*"([^"]+)"', source)
    if not found:
        raise SystemExit("no `pub const URL` in QB64Rust's toolchain.rs")
    return found.group(1)


def download(url: str, folder: Path) -> Path:
    """The file at `url`, downloaded into a folder of its own under `folder` unless it is already there."""
    name = url.rsplit("/", 1)[1]
    target = folder / Path(name).stem / name
    if target.is_file():
        print(f"using {target.relative_to(REPO)}", flush=True)
        return target
    target.parent.mkdir(parents=True, exist_ok=True)
    print(f"downloading {url}", flush=True)
    partial = target.with_suffix(".part")
    with urllib.request.urlopen(url) as answer, partial.open("wb") as out:
        shutil.copyfileobj(answer, out)
    partial.replace(target)
    return target


def stage_release(release_zip: Path, stage: Path) -> Path:
    """Unpacks the release zip's one top folder into stage/qb64rust/ and returns that folder."""
    target = stage / "qb64rust"
    with zipfile.ZipFile(release_zip) as z:
        tops = {name.split("/", 1)[0] for name in z.namelist()}
        if len(tops) != 1:
            raise SystemExit(f"{release_zip.name} has {len(tops)} top folders, not one: {sorted(tops)}")
        top = tops.pop()
        for info in z.infolist():
            rest = info.filename.split("/", 1)[1] if "/" in info.filename else ""
            if not rest or info.is_dir():
                continue
            dest = target / rest
            dest.parent.mkdir(parents=True, exist_ok=True)
            with z.open(info) as src, dest.open("wb") as out:
                shutil.copyfileobj(src, out)
    print(f"staged {release_zip.name} ({top}/) as qb64rust/", flush=True)
    return target


def stage_help(tar_bytes: bytes, stage: Path) -> list[Path]:
    """Unpacks the help from a `git archive` tar into stage/reference/ and stage/guide/, and returns the two folders.
    They stay beside each other, as in QB64Rust's docs, because their pages link to each other."""
    with tarfile.open(fileobj=io.BytesIO(tar_bytes)) as tar:
        for member in tar.getmembers():
            name = member.name.removeprefix(DOCS + "/")
            if not member.isfile() or name == member.name or name.split("/", 1)[0] not in HELP:
                continue
            dest = stage / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            source = tar.extractfile(member)
            assert source is not None
            dest.write_bytes(source.read())
    return [stage / name for name in HELP]


def folder_bytes(folder: Path) -> int:
    """The total size of the files under `folder`."""
    return sum(p.stat().st_size for p in folder.rglob("*") if p.is_file())


def find_iscc(given: str | None) -> Path:
    """ISCC.exe: the one given, else Inno Setup 7's in the user's or the machine's Program Files."""
    places = [Path(given)] if given else []
    local = os.environ.get("LOCALAPPDATA")
    if local:
        places.append(Path(local) / "Programs" / "Inno Setup 7" / "ISCC.exe")
    places.append(Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "Inno Setup 7" / "ISCC.exe")
    for place in places:
        if place.is_file():
            return place
    raise SystemExit("no ISCC.exe: install Inno Setup 7, or give --iscc")


def unpack_toolchain(compiler: Path, toolchain_zip: Path, home: Path) -> Path:
    """The installer's toolchain: the release's own `toolchain install --from-zip` into a fresh `home`, which checks
    the zip against QB64Rust's pin. Returns the one folder it unpacked."""
    if home.exists():
        shutil.rmtree(home)
    home.mkdir(parents=True)
    env = dict(os.environ, QB64RUST_TOOLCHAIN_HOME=str(home))
    subprocess.run([str(compiler), "toolchain", "install", "--from-zip", str(toolchain_zip)], env=env, check=True)
    folders = [p for p in home.iterdir() if p.is_dir()]
    if len(folders) != 1:
        raise SystemExit(f"expected one toolchain folder in {home}, found {[p.name for p in folders]}")
    return folders[0]


def compile_installer(iscc: Path, defines: dict[str, Path | str]) -> tuple[Path, float]:
    """Runs ISCC.exe with `defines`, and returns the installer and the seconds it took."""
    args = [str(iscc), "/Q", *(f"/D{name}={path}" for name, path in defines.items())]
    started = time.monotonic()
    subprocess.run([*args, str(SCRIPT)], check=True)
    seconds = time.monotonic() - started
    installer = Path(defines["Output"]) / f"qb64rust-ide-{defines['Version']}-setup.exe"
    print(f"{installer.name}: {installer.stat().st_size:,} bytes, ISCC.exe took {seconds:.0f} s", flush=True)
    return installer, seconds


def main() -> int:
    """Builds the installer and writes target/installer/build.json."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--release-zip", type=Path)
    parser.add_argument("--toolchain-zip", type=Path)
    parser.add_argument("--iscc")
    args = parser.parse_args()
    iscc = find_iscc(args.iscc)
    version = ide_version((REPO / "Cargo.toml").read_text(encoding="utf-8"))

    downloads = OUT / "downloads"
    release_zip = args.release_zip or download(RELEASE_URL, downloads)
    check_sha256(release_zip, PINNED["sha256"])
    source = subprocess.run(
        ["git", "-C", str(QB64RUST), "show", f"{TAG}:crates/driver/src/toolchain.rs"],
        capture_output=True, text=True, check=True,
    ).stdout
    toolchain_zip = args.toolchain_zip or download(toolchain_url(source), downloads)

    subprocess.run(["cargo", "build", "--release"], cwd=REPO, check=True)

    stage = OUT / "stage"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    shutil.copy2(REPO / "target" / "release" / "qb64rust-ide.exe", stage / "qb64rust-ide.exe")
    shutil.copy2(REPO / "LICENSE", stage / "LICENSE.txt")
    (stage / "THIRD-PARTY-NOTICES.txt").write_text(notices.make(), encoding="utf-8")
    compiler_folder = stage_release(release_zip, stage)
    tar = subprocess.run(
        ["git", "-C", str(QB64RUST), "archive", "--format=tar", TAG, *(f"{DOCS}/{name}" for name in HELP)],
        capture_output=True, check=True,
    ).stdout
    help_folders = stage_help(tar, stage)

    toolchain = unpack_toolchain(compiler_folder / "qb64rust.exe", toolchain_zip, OUT / "toolchain-home")
    if (compiler_folder / "libqb" / "build").exists():
        raise SystemExit("the toolchain's install wrote libqb/build into the stage")

    out = OUT / "out"
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    installer, seconds = compile_installer(iscc, {"Version": version, "Stage": stage, "Output": out, "ToolchainDir": toolchain})

    record = {
        "version": version,
        "qb64rust": TAG,
        "ide_exe_bytes": (stage / "qb64rust-ide.exe").stat().st_size,
        "compiler_folder_bytes": folder_bytes(compiler_folder),
        "help_bytes": sum(folder_bytes(folder) for folder in help_folders),
        "help_files": sum(1 for folder in help_folders for p in folder.rglob("*") if p.is_file()),
        "toolchain_zip_bytes": toolchain_zip.stat().st_size,
        "toolchain_unpacked_bytes": folder_bytes(toolchain),
        "installer_bytes": installer.stat().st_size,
        "iscc_seconds": round(seconds, 1),
    }
    (OUT / "build.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(record, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
