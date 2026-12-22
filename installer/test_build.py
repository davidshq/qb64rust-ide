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

    def test_the_reference_lands_in_reference_entries(self):
        """The pages of a `git archive` tar land in stage/reference/entries/, and nothing else is taken."""
        data = io.BytesIO()
        with tarfile.open(fileobj=data, mode="w") as tar:
            for name, text in [
                ("docs/reference/entries/print.md", b"# PRINT"),
                ("docs/reference/entries/sub/x.md", b"# X"),
                ("docs/other.md", b"no"),
            ]:
                info = tarfile.TarInfo(name)
                info.size = len(text)
                tar.addfile(info, io.BytesIO(text))
        pages = build.stage_reference(data.getvalue(), self.stage)
        self.assertEqual(pages, self.stage / "reference" / "entries")
        self.assertEqual((pages / "print.md").read_text(), "# PRINT")
        self.assertTrue((pages / "sub" / "x.md").is_file())
        self.assertFalse((self.stage / "reference" / "other.md").exists())

    def test_the_toolchain_address_is_read_from_qb64rusts_source(self):
        """The `pub const URL` of toolchain.rs, written over two lines as rustfmt does."""
        source = 'pub const RELEASE: &str = "x";\npub const URL: &str =\n    "https://example.org/t.zip";\n'
        self.assertEqual(build.toolchain_url(source), "https://example.org/t.zip")
        with self.assertRaises(SystemExit):
            build.toolchain_url("nothing here")


if __name__ == "__main__":
    unittest.main()
