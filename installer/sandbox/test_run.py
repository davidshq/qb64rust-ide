"""Unit tests of installer/sandbox/run.py. Run: python -m unittest discover -s installer/sandbox -p "test_*.py"."""

import json
import tempfile
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

import run


class WsbTests(unittest.TestCase):
    """The sandbox's configuration."""

    def setUp(self):
        """Parses the configuration of an install run into an element tree."""
        text = run.wsb(run.inside_command("install"), Path(r"C:\x\in & out"), Path(r"C:\x\results"))
        self.root = ET.fromstring(text)

    def test_the_network_is_off(self):
        """The sandbox has no network, so the install is shown to need none."""
        self.assertEqual(self.root.findtext("Networking"), "Disable")

    def test_one_folder_read_only_and_one_writable(self):
        """C:\\in is read-only and C:\\out writable, and a host path with & survives the escaping."""
        folders = {
            f.findtext("SandboxFolder"): (f.findtext("HostFolder"), f.findtext("ReadOnly"))
            for f in self.root.iter("MappedFolder")
        }
        self.assertEqual(folders[r"C:\in"], (r"C:\x\in & out", "true"))
        self.assertEqual(folders[r"C:\out"], (r"C:\x\results", "false"))

    def test_the_logon_command_runs_inside(self):
        """The logon command runs inside.ps1 to install, or as the probe."""
        command = self.root.findtext("LogonCommand/Command")
        self.assertIn(r"-File C:\in\inside.ps1 -Install", command)
        self.assertTrue(run.inside_command("probe").endswith("-Probe"))


class ResultsTests(unittest.TestCase):
    """The reading of results.json."""

    def test_results_with_a_bom_are_read(self):
        """Windows PowerShell may write a BOM; the keys a report needs are checked."""
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            data = {k: 1 for k in run.RESULT_KEYS}
            (folder / "results.json").write_bytes(b"\xef\xbb\xbf" + json.dumps(data).encode())
            self.assertEqual(run.read_results(folder)["installer_bytes"], 1)

    def test_missing_results_or_keys_are_refused(self):
        """No file, or a file without the keys, ends the run with a message."""
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            with self.assertRaises(SystemExit):
                run.read_results(folder)
            (folder / "results.json").write_text('{"install_seconds": 1}')
            with self.assertRaises(SystemExit):
                run.read_results(folder)


if __name__ == "__main__":
    unittest.main()
