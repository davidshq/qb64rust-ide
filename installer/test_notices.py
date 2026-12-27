"""Unit tests of installer/notices/notices.py. Run: python -m unittest discover -s installer -p "test_*.py"."""

import json
import tempfile
import unittest
from pathlib import Path

from notices import notices


class NoticesTests(unittest.TestCase):
    """That no library of the IDE is left out, and that the icons' license is there."""

    def test_a_library_that_is_not_named_is_found(self):
        """Each crate of `cargo tree` is looked for with its version, and the IDE itself is not one."""
        tree = "qb64rust-ide v0.1.0 (C:/ide)\nserde v1.0.1\nserde_derive v1.0.1 (proc-macro)\nserde v1.0.1 (*)\n\n"
        libraries = notices.crates(tree)
        self.assertEqual(libraries, {"serde 1.0.1", "serde_derive 1.0.1"})
        text = "MIT License (MIT)\n\n    serde 1.0.1  https://crates.io/crates/serde/1.0.1\n    serde_derive 1.0.0  x\n"
        self.assertEqual(notices.not_named(text, libraries), ["serde_derive 1.0.1"])

    def test_the_icons_have_their_own_license(self):
        """The file is read from the folder of the crate that `cargo metadata` names."""
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "LICENSE-LUCIDE").write_text("ISC License\n", encoding="utf-8")
            package = {"name": "gpui-kit-assets", "version": "1.0.0", "manifest_path": f"{folder}/Cargo.toml"}
            text = notices.icons(json.dumps({"packages": [{"name": "other"}, package]}))
        self.assertIn("The Lucide icons, in gpui-kit-assets 1.0.0", text)
        self.assertTrue(text.endswith("ISC License\n"))


if __name__ == "__main__":
    unittest.main()
