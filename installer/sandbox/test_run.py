"""Unit tests of installer/sandbox/run.py. Run: python -m unittest discover -s installer/sandbox -p "test_*.py"."""

import contextlib
import io
import json
import re
import subprocess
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
        """The logon command gives inside.ps1 the run and the version."""
        command = self.root.findtext("LogonCommand/Command")
        self.assertIn(rf"-File C:\in\inside.ps1 -Run install -Version {run.VERSION}", command)


class RunTests(unittest.TestCase):
    """The runs and what they need."""

    def test_each_run_has_its_part_in_the_script(self):
        """inside.ps1 has a branch for each run that has a limit; the probe is handled before them."""
        script = (run.HERE / "inside.ps1").read_text(encoding="utf-8")
        branches = re.findall(r"^        '(\w+)' \{ Invoke-", script, re.MULTILINE)
        self.assertEqual({*branches, "probe"}, set(run.LIMITS))

    def test_the_scripts_parse(self):
        """Windows PowerShell reads both scripts with no syntax error."""
        for name in ("inside.ps1", "window.ps1"):
            check = (
                "$e = $null; $null = [Management.Automation.Language.Parser]::ParseFile("
                f"'{run.HERE / name}', [ref]$null, [ref]$e); $e | ForEach-Object {{ $_.ToString() }}; exit $e.Count"
            )
            ended = subprocess.run(
                ["powershell", "-NoProfile", "-Command", check], capture_output=True, text=True, check=False
            )
            self.assertEqual((ended.returncode, ended.stdout), (0, ""), name)

    def test_only_upgrade_needs_an_earlier_installer(self):
        """Each run names its installers, and a missing one or an unknown run stops before a sandbox starts."""
        with tempfile.TemporaryDirectory() as tmp:
            setup, earlier = Path(tmp) / "new.exe", Path(tmp) / "old.exe"
            setup.touch()
            self.assertEqual(run.installers("probe", earlier, earlier), {})
            self.assertEqual(run.installers("files", setup, earlier), {"setup.exe": setup})
            with self.assertRaises(SystemExit):
                run.installers("upgrade", setup, earlier)
            earlier.touch()
            self.assertEqual(run.installers("upgrade", setup, earlier), {"setup.exe": setup, "earlier.exe": earlier})
        with self.assertRaises(SystemExit):
            run.main(["instal"])


class ResultsTests(unittest.TestCase):
    """The reading of results.json."""

    def test_results_with_a_bom_are_read(self):
        """Windows PowerShell may write a BOM; the keys a report needs are checked."""
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            data = {k: 1 for k in run.RESULT_KEYS}
            (folder / "results.json").write_bytes(b"\xef\xbb\xbf" + json.dumps(data).encode())
            self.assertEqual(run.read_results(folder)["checks"], 1)

    def test_missing_results_or_keys_are_refused(self):
        """No file, or a file without the keys, is an error."""
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            with self.assertRaises(ValueError):
                run.read_results(folder)
            (folder / "results.json").write_text('{"run": "install"}')
            with self.assertRaises(ValueError):
                run.read_results(folder)

    def test_a_run_passes_only_with_results_and_no_errors(self):
        """Missing or damaged results fail their run and do not end the series."""
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()):
            folder = Path(tmp)
            self.assertFalse(run.report("files", folder))
            for text, passes in (
                ("{", False),
                ('{"run": "files", "checks": {"a": true}, "errors": []}', True),
                ('{"run": "files", "checks": {"a": false}, "errors": ["not so: a"]}', False),
            ):
                (folder / "results.json").write_text(text)
                self.assertEqual(run.report("files", folder), passes, text)


if __name__ == "__main__":
    unittest.main()
