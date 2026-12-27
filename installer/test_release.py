"""Unit tests of installer/release.py. Run: python -m unittest discover -s installer -p "test_*.py"."""

import tempfile
import unittest
from pathlib import Path

import build
import release

CARGO = '[package]\nname = "qb64rust-ide"\nversion = "0.2.0"\n'
CHANGELOG = "# Changelog\n\nWhat changed.\n\n## 0.2.0\n\n- New.\n\n## 0.1.0\n\n- First.\n"


class ReleaseTests(unittest.TestCase):
    """What stops a release."""

    def test_one_version_gives_its_section_as_notes(self):
        """The notes are the first section, without its heading and without the next one."""
        self.assertEqual(release.check_versions(CARGO, CHANGELOG, "v0.2.0"), ("0.2.0", "- New.\n"))
        self.assertEqual(release.check_versions(CARGO, CHANGELOG, None)[0], "0.2.0")

    def test_versions_that_differ_stop_it(self):
        """A tag, or a changelog, of another version."""
        for changelog, tag in [(CHANGELOG, "v0.1.0"), (CHANGELOG, "0.2.0"), ("# Changelog\n\n## 0.1.0\n", None)]:
            with self.assertRaises(SystemExit):
                release.check_versions(CARGO, changelog, tag)
        with self.assertRaises(SystemExit):
            release.first_section("# Changelog\n")

    def test_the_repos_own_versions_agree(self):
        """Cargo.toml and CHANGELOG.md as they are now."""
        texts = [(build.REPO / name).read_text(encoding="utf-8") for name in ("Cargo.toml", "CHANGELOG.md")]
        release.check_versions(*texts, None)

    def test_a_users_folder_is_found(self):
        """In plain text and in Windows' own, with either slash; not the folder of GitHub's runner."""
        path = "C:\\Users\\someone\\code"
        for data in (path.encode(), b"\x00" + path.encode("utf-16-le"), b"x" + path.replace("\\", "/").encode()):
            self.assertEqual(len(release.private_paths(data)), 1, data)
        self.assertEqual(release.private_paths(rb"C:\Users\runneradmin\.cargo and D:\a\ide"), [])

    def test_a_stage_that_lacks_a_file_is_refused(self):
        """Each file that must be there, and a path in a built one."""
        with tempfile.TemporaryDirectory() as folder:
            stage = Path(folder)
            for name in release.STAGED:
                (stage / name).parent.mkdir(parents=True, exist_ok=True)
                (stage / name).write_bytes(b"x")
            release.check_stage(stage)
            (stage / "qb64rust-ide.exe").write_bytes(rb"C:\Users\someone\.cargo\x.rs")
            with self.assertRaises(SystemExit):
                release.check_stage(stage)
            (stage / "qb64rust-ide.exe").unlink()
            with self.assertRaises(SystemExit) as stopped:
                release.check_stage(stage)
            self.assertIn("qb64rust-ide.exe", str(stopped.exception))

    def test_the_sha256_is_written_beside(self):
        """One line, the hash and the name."""
        with tempfile.TemporaryDirectory() as folder:
            installer = Path(folder) / "setup.exe"
            installer.write_bytes(b"abc")
            text = release.write_sha256(installer).read_text(encoding="ascii")
        self.assertEqual(text, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  setup.exe\n")


if __name__ == "__main__":
    unittest.main()
