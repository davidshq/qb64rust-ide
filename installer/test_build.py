"""Unit tests of installer/build.py's layout steps. Run: python -m unittest discover -s installer -p "test_*.py"."""

import io
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

import build


class LayoutTests(unittest.TestCase):
    """Where the release zip, the reference and the toolchain's address land."""

    def setUp(self):
        """A temporary stage folder for each test."""
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.stage = self.root / "stage"

    def tearDown(self):
        """Removes the temporary folder."""
        self.tmp.cleanup()

    def test_the_release_zips_top_folder_becomes_qb64rust(self):
        """qb64rust-0.9.0/qb64rust.exe and its libqb land under stage/qb64rust/."""
        release = self.root / "qb64rust-win-x64-0.9.0.zip"
        with zipfile.ZipFile(release, "w") as z:
            z.writestr("qb64rust-0.9.0/", "")
            z.writestr("qb64rust-0.9.0/qb64rust.exe", "exe")
            z.writestr("qb64rust-0.9.0/libqb/libqb.cpp", "cpp")
        folder = build.stage_release(release, self.stage)
        self.assertEqual(folder, self.stage / "qb64rust")
        self.assertEqual((folder / "qb64rust.exe").read_text(), "exe")
        self.assertEqual((folder / "libqb" / "libqb.cpp").read_text(), "cpp")
        self.assertFalse((self.stage / "qb64rust-0.9.0").exists())

    def test_a_release_zip_with_two_top_folders_is_refused(self):
        """A zip that is not one folder is not guessed at."""
        release = self.root / "odd.zip"
        with zipfile.ZipFile(release, "w") as z:
            z.writestr("a/x", "")
            z.writestr("b/y", "")
        with self.assertRaises(SystemExit):
            build.stage_release(release, self.stage)

    def test_the_help_lands_in_reference_and_guide(self):
        """The two folders of a `git archive` tar land beside each other in stage/, and nothing else is taken."""
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w") as tar:
            for name, text in [
                ("docs/reference/entries/print.md", b"# PRINT"),
                ("docs/reference/README.md", b"# Index"),
                ("docs/guide/tutorial/maze.png", b"png"),
                ("docs/other.md", b"no"),
                ("other/guide/x.md", b"no"),
            ]:
                info = tarfile.TarInfo(name)
                info.size = len(text)
                tar.addfile(info, io.BytesIO(text))
        folders = build.stage_help(data.getvalue(), self.stage)
        self.assertEqual(folders, [self.stage / "reference", self.stage / "guide"])
        self.assertEqual((self.stage / "reference" / "entries" / "print.md").read_text(), "# PRINT")
        landed = sorted(p.relative_to(self.stage).as_posix() for p in self.stage.rglob("*") if p.is_file())
        self.assertEqual(
            landed, ["guide/tutorial/maze.png", "reference/README.md", "reference/entries/print.md"]
        )

    def test_a_zip_with_another_hash_is_refused(self):
        """Only the file whose SHA-256 is pinned goes into the installer, and none does while nothing is pinned."""
        release = self.root / "release.zip"
        release.write_bytes(b"abc")
        sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        build.check_sha256(release, sha256)
        for pinned in ("0" * 64, None):
            with self.assertRaises(SystemExit) as stopped:
                build.check_sha256(release, pinned)
            self.assertIn(sha256, str(stopped.exception))

    def test_the_pinned_release_names_its_tag_and_zip(self):
        """The tag, the zip and its address follow from the version in qb64rust.json."""
        self.assertRegex(build.VERSION, r"^\d+\.\d+\.\d+$")
        self.assertEqual(build.TAG, "v" + build.VERSION)
        self.assertTrue(build.RELEASE_URL.endswith(f"/{build.TAG}/qb64rust-win-x64-{build.VERSION}.zip"))

    def test_the_version_is_cargo_tomls(self):
        """The package's version, and not one of a dependency."""
        text = '[dependencies]\nserde = { version = "1" }\n[package]\nname = "x"\nversion = "0.1.0"\n'
        self.assertEqual(build.ide_version(text), "0.1.0")

    def test_the_toolchain_address_is_read_from_qb64rusts_source(self):
        """The `pub const URL` of toolchain.rs, written over two lines as rustfmt does."""
        source = 'pub const RELEASE: &str = "x";\npub const URL: &str =\n    "https://example.org/t.zip";\n'
        self.assertEqual(build.toolchain_url(source), "https://example.org/t.zip")
        with self.assertRaises(SystemExit):
            build.toolchain_url("nothing here")


if __name__ == "__main__":
    unittest.main()
