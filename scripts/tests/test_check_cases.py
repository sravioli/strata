"""Test of scripts/check-cases.py (spec proof-verification, requirement "Fresh case file")."""

import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

REPO = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = REPO / "scripts/check-cases.py"
CASES = REPO / "lean/cases/document.json"


@unittest.skipUnless(shutil.which("lake") or os.environ.get("REQUIRE_PROOF_TOOLS"), "needs the Lean toolchain (lake)")
class CheckCases(unittest.TestCase):
    def run_check(self, cases):
        return subprocess.run([sys.executable, str(SCRIPT), "--root", str(REPO), "--cases", str(cases)],
                              capture_output=True, text=True)

    def test_current_case_file_passes(self):
        out = self.run_check(CASES)
        self.assertEqual(out.returncode, 0, out.stderr)

    def test_tc_78_02_changed_case_file_fails(self):
        """TC-78-02: a case file that differs from the output of the model fails, and names the file."""
        with tempfile.TemporaryDirectory() as tmp:
            changed = pathlib.Path(tmp) / "document.json"
            changed.write_text(CASES.read_text().replace('"Ready"', '"Uploaded"', 1))
            out = self.run_check(changed)
        self.assertEqual(out.returncode, 1)
        self.assertIn(str(changed), out.stderr)


if __name__ == "__main__":
    unittest.main()
