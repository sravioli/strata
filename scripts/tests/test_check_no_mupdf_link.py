"""Tests of scripts/check-no-mupdf-link.py (spec pdf-parser, requirement "No crate of Strata links MuPDF")."""

import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/check-no-mupdf-link.py"


def lock(*names):
    return 'version = 4\n\n' + "".join(f'[[package]]\nname = "{n}"\nversion = "1.0.0"\n\n' for n in names)


class CheckNoMupdfLink(unittest.TestCase):
    def run_check(self, text):
        with tempfile.NamedTemporaryFile("w", suffix=".lock", delete=False) as f:
            f.write(text)
        try:
            return subprocess.run([sys.executable, str(SCRIPT), f.name], capture_output=True, text=True)
        finally:
            pathlib.Path(f.name).unlink()

    def test_tc_161_09_a_crate_that_links_mupdf(self):
        """TC-161-09: a Cargo.lock with a crate that links MuPDF fails the check."""
        for name in ("mupdf", "mupdf-sys", "fitz"):
            with self.subTest(name=name):
                result = self.run_check(lock("serde", name))
                self.assertEqual(result.returncode, 1)
                self.assertIn(name, result.stderr)

    def test_crates_with_a_similar_name_pass(self):
        self.assertEqual(self.run_check(lock("pdfium-render", "fitzgerald", "my-mupdf")).returncode, 0)

    def test_the_cargo_lock_of_the_repository(self):
        result = subprocess.run([sys.executable, str(SCRIPT), str(ROOT / "Cargo.lock")], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)


if __name__ == "__main__":
    unittest.main()
