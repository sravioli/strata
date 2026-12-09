"""Tests of scripts/install-mupdf.sh (spec dev-services, requirement "The setup builds the pinned mutool")."""

import hashlib
import io
import os
import pathlib
import shutil
import subprocess
import tarfile
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "install-mupdf.sh"
# A fake source: its Makefile writes a dummy mutool, so no real build of MuPDF runs.
MAKEFILE = "build/release/mutool:\n\tmkdir -p build/release\n\tprintf '#!/bin/sh\\necho mutool version 1.28.7\\n' > $@\n"


class InstallMupdf(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp())
        self.archive = self.dir / "mupdf.tar.gz"
        with tarfile.open(self.archive, "w:gz") as tar:
            data = MAKEFILE.encode()
            info = tarfile.TarInfo("mupdf-1.28.7-source/Makefile")
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
        self.dest = self.dir / "dest"

    def tearDown(self):
        shutil.rmtree(self.dir)

    def install(self, sha256):
        pins = self.dir / "tools.env"
        pins.write_text(f"MUPDF_VERSION=1.28.7\nMUPDF_URL=file:///nonexistent\nMUPDF_SHA256={sha256}\n")
        env = {"PATH": os.environ["PATH"], "HOME": str(self.dir), "TOOLS_ENV": str(pins), "MUPDF_ARCHIVE": str(self.archive)}
        return subprocess.run([str(SCRIPT), str(self.dest)], env=env, capture_output=True, text=True)

    def test_a_wrong_archive_hash_stops_the_install(self):
        """TC-193-01: an archive whose SHA-256 is not the pin exits with 1 and installs nothing."""
        result = self.install("0" * 64)
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("not the pinned", result.stderr)
        self.assertFalse(self.dest.exists())

    def test_the_pinned_mutool_prints_its_version(self):
        """TC-193-02: the pinned archive installs a mutool that prints version 1.28.7."""
        result = self.install(hashlib.sha256(self.archive.read_bytes()).hexdigest())
        self.assertEqual(result.returncode, 0, result.stderr)
        out = subprocess.run([str(self.dest / "mupdf/bin/mutool"), "-v"], capture_output=True, text=True).stdout
        self.assertIn("1.28.7", out)


if __name__ == "__main__":
    unittest.main()
