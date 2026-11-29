"""Tests of scripts/install-parsers.sh: the four parsers install only when each SHA-256 is its pin."""

import hashlib
import io
import pathlib
import shutil
import subprocess
import tarfile
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "install-parsers.sh"


def tgz(path, files):
    with tarfile.open(path, "w:gz") as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))


class InstallParsers(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp())
        files = {
            "JRE": self.dir / "jre.tar.gz",
            "JDK": self.dir / "jdk.tar.gz",
            "PDFBOX": self.dir / "pdfbox-app-3.0.8.jar",
            "PDFIUM": self.dir / "pdfium-linux-x64.tgz",
        }
        tgz(files["JRE"], {"jdk-21-jre/bin/java": b"jre"})
        tgz(files["JDK"], {"jdk-21/bin/javac": b"jdk"})
        files["PDFBOX"].write_bytes(b"jar")
        tgz(files["PDFIUM"], {"lib/libpdfium.so": b"so", "LICENSE": b"bsd"})
        self.files = files
        self.dest = self.dir / "tools"

    def tearDown(self):
        shutil.rmtree(self.dir)

    def run_script(self, wrong=None):
        lines = []
        for name, path in self.files.items():
            sha = "0" * 64 if name == wrong else hashlib.sha256(path.read_bytes()).hexdigest()
            lines += [f"{name}_URL=file://{path}", f"{name}_SHA256={sha}"]
        pins = self.dir / "tools.env"
        pins.write_text("\n".join(lines) + "\n")
        return subprocess.run(
            ["bash", str(SCRIPT), str(self.dest)],
            env={"PATH": "/usr/bin:/bin", "TOOLS_ENV": str(pins)},
            capture_output=True,
            text=True,
        )

    def test_the_pins_install_the_four(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.dest / "jre/bin/java").read_bytes(), b"jre")
        self.assertEqual((self.dest / "jdk/bin/javac").read_bytes(), b"jdk")
        self.assertEqual((self.dest / "pdfbox/pdfbox-app.jar").read_bytes(), b"jar")
        self.assertEqual((self.dest / "pdfium/libpdfium.so").read_bytes(), b"so")
        self.assertTrue((self.dest / "pdfium/LICENSE").is_file())

    def test_a_wrong_hash_stops_and_installs_nothing(self):
        for name in self.files:
            with self.subTest(name=name):
                result = self.run_script(wrong=name)
                self.assertEqual(result.returncode, 1)
                self.assertIn("is not the pinned", result.stderr)
                self.assertFalse(self.dest.exists())

    def test_a_reinstall_replaces_the_old_files(self):
        self.assertEqual(self.run_script().returncode, 0)
        (self.dest / "jre/old").write_text("old")
        self.assertEqual(self.run_script().returncode, 0)
        self.assertFalse((self.dest / "jre/old").exists())


if __name__ == "__main__":
    unittest.main()
