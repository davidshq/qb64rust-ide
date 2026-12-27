"""Makes THIRD-PARTY-NOTICES.txt, the licenses of the libraries in the IDE (OpenSpec change windows-installer, D9).

    python installer/notices/notices.py <file>

`cargo about` (version 0.9.3) writes them from about.toml and about.hbs. It is taken from target/tools/bin, else from
PATH. To install it: `cargo install cargo-about --version 0.9.3 --locked --features cli --root target/tools`.
The icons of gpui-kit-assets have a license of their own, which is added. A library of the IDE that the text does not
name stops it.
"""

import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
TARGET = "x86_64-pc-windows-msvc"
# The crate with a license file beside the one of its code, and that file.
ICONS = ("gpui-kit-assets", "LICENSE-LUCIDE")


def cargo(*args: str) -> str:
    """What `cargo <args>` prints in this repo."""
    command = ["cargo", *args]
    return subprocess.run(command, cwd=REPO, stdout=subprocess.PIPE, encoding="utf-8", check=True).stdout


def cargo_about() -> str:
    """The text that `cargo about` writes."""
    own = REPO / "target" / "tools" / "bin" / "cargo-about.exe"
    command = [str(own) if own.is_file() else "cargo-about", "generate"]
    command += ["--fail", "--locked", "--config", str(HERE / "about.toml")]
    # Into a file: under PowerShell, as on GitHub's runner, it refuses to write into a pipe.
    with tempfile.TemporaryDirectory() as folder:
        written = Path(folder) / "notices.txt"
        subprocess.run([*command, "--output-file", str(written), str(HERE / "about.hbs")], cwd=REPO, check=True)
        return written.read_text(encoding="utf-8")


def crates(tree: str) -> set[str]:
    """The names and versions in the output of `cargo tree --prefix none`, without the IDE itself."""
    found = set()
    for line in tree.splitlines():
        words = line.split()
        if len(words) >= 2 and words[0] != "qb64rust-ide":
            found.add(f"{words[0]} {words[1].removeprefix('v')}")
    return found


def not_named(text: str, libraries: set[str]) -> list[str]:
    """The libraries that no line of the notices starts with."""
    named = {" ".join(line.split()[:2]) for line in text.splitlines()}
    return sorted(libraries - named)


def icons(metadata: str) -> str:
    """The section of the icons, from the output of `cargo metadata`."""
    name, file = ICONS
    package = next(p for p in json.loads(metadata)["packages"] if p["name"] == name)
    license_text = (Path(package["manifest_path"]).parent / file).read_text(encoding="utf-8")
    line = "=" * 80
    return f"\n{line}\nThe Lucide icons, in {name} {package['version']}\n{'-' * 80}\n{license_text}"


def make() -> str:
    """The whole text."""
    text = cargo_about() + icons(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET))
    tree = cargo("tree", "--locked", "-e", "normal", "--target", TARGET, "--prefix", "none")
    if missing := not_named(text, crates(tree)):
        raise SystemExit(f"the notices do not name {len(missing)} libraries of the IDE: {', '.join(missing)}")
    return text


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(make(), encoding="utf-8")
