"""The checks of a release of the IDE, for .github/workflows/release.yml (OpenSpec change windows-installer, D10).

    python installer/release.py versions [--tag v0.1.0] [--notes-out <file>]
        Cargo.toml and the first heading of CHANGELOG.md name one version, and the tag names it too; writes that
        version's section of the changelog as the release's notes
    python installer/release.py installer <folder>
        the stage and the installer that build.py made are complete, and no file built from this repo holds a path of the
        machine it was built on; writes <folder>/qb64rust-ide-<version>-setup.exe and its .sha256
"""

import argparse
import hashlib
import re
import shutil
import sys
from pathlib import Path

import build

REPO = build.REPO
# What a stage must hold, beside the compiler's own files.
STAGED = (
    "qb64rust-ide.exe",
    "LICENSE.txt",
    "THIRD-PARTY-NOTICES.txt",
    "qb64rust/qb64rust.exe",
    "qb64rust/LICENSE.txt",
    "reference/entries/print.md",
    "guide/README.md",
)
# The built files that could hold a path of the machine: the others are taken from QB64Rust's release and tag.
BUILT = ("qb64rust-ide.exe", "THIRD-PARTY-NOTICES.txt")


def first_section(changelog: str) -> tuple[str, str]:
    """The version and the text of the first section of the changelog."""
    parts = re.split(r"^## ", changelog, maxsplit=2, flags=re.MULTILINE)
    if len(parts) < 2:
        raise SystemExit("CHANGELOG.md has no section")
    heading, _, text = parts[1].partition("\n")
    return heading.split()[0], text.strip() + "\n"


def check_versions(cargo_toml: str, changelog: str, tag: str | None) -> tuple[str, str]:
    """The version that all name, and the release's notes. Stops when two differ."""
    version = build.ide_version(cargo_toml)
    noted, notes = first_section(changelog)
    if noted != version:
        raise SystemExit(f"Cargo.toml has version {version}, and CHANGELOG.md starts with {noted}")
    if tag is not None and tag != f"v{version}":
        raise SystemExit(f"the tag is {tag}, and the version is {version}")
    return version, notes


def private_paths(data: bytes) -> list[str]:
    """The folders of a user's profile named in a file, as in C:\\Users\\<name>, in either kind of text and slash."""
    found = set()
    for text in (data.decode("latin-1"), data.decode("utf-16-le", "ignore"), data[1:].decode("utf-16-le", "ignore")):
        found.update(re.findall(r"[A-Za-z]:[\\/]+Users[\\/]+[A-Za-z0-9._-]+", text))
    # A runner of GitHub has one name for all, which tells nothing about a person.
    return sorted(path for path in found if not re.search(r"[\\/](runneradmin|Public|Default)$", path))


def check_stage(stage: Path) -> None:
    """Stops when a file is missing from the stage, or one built here names a user's folder."""
    if missing := [name for name in STAGED if not (stage / name).is_file()]:
        raise SystemExit(f"the installer's files lack {', '.join(missing)}")
    for name in BUILT:
        if paths := private_paths((stage / name).read_bytes()):
            raise SystemExit(f"{name} holds {', '.join(paths[:3])}")


def write_sha256(installer: Path) -> Path:
    """Writes the installer's SHA-256 beside it, as `sha256sum` does, and returns that file."""
    with installer.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    beside = installer.with_name(installer.name + ".sha256")
    beside.write_bytes(f"{digest}  {installer.name}\n".encode("ascii"))
    return beside


def main() -> int:
    """Runs the check named on the command line."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    checks = parser.add_subparsers(dest="check", required=True)
    versions = checks.add_parser("versions")
    versions.add_argument("--tag")
    versions.add_argument("--notes-out", type=Path)
    installer = checks.add_parser("installer")
    installer.add_argument("folder", type=Path)
    args = parser.parse_args()

    cargo_toml = (REPO / "Cargo.toml").read_text(encoding="utf-8")
    changelog = (REPO / "CHANGELOG.md").read_text(encoding="utf-8")
    if args.check == "versions":
        version, notes = check_versions(cargo_toml, changelog, args.tag)
        if args.notes_out:
            args.notes_out.write_text(notes, encoding="utf-8")
        print(f"version {version}")
        return 0
    check_stage(build.OUT / "stage")
    made = build.OUT / "out" / f"qb64rust-ide-{build.ide_version(cargo_toml)}-setup.exe"
    args.folder.mkdir(parents=True, exist_ok=True)
    copied = Path(shutil.copy2(made, args.folder))
    print(write_sha256(copied).read_text(encoding="ascii"), end="")
    return 0


if __name__ == "__main__":
    sys.exit(main())
