"""Scenario "The runner of the parsers" (spec dev-services, requirement "The jobs that run a parser have a fixed runner")."""

import pathlib
import re
import unittest

CI = pathlib.Path(__file__).resolve().parents[2] / ".github/workflows/ci.yml"
PARSER_JOBS = ("rust", "l1", "corpus", "l2")


def runner_of(job, text):
    """The `runs-on` of the top-level job `job` of the workflow `text`."""
    block = re.search(rf"^  {job}:\n((?:    .*\n|\s*\n)+)", text, re.M)
    if not block:
        return None
    found = re.search(r"^    runs-on:\s*(\S+)", block.group(1), re.M)
    return found.group(1) if found else None


class ParserRunner(unittest.TestCase):
    def test_each_parser_job_has_the_fixed_runner(self):
        text = CI.read_text()
        for job in PARSER_JOBS:
            with self.subTest(job=job):
                self.assertEqual(runner_of(job, text), "ubuntu-26.04")

    def test_no_step_installs_poppler(self):
        """Scenario "No Poppler in CI" (spec dev-services)."""
        self.assertNotIn("poppler-utils", CI.read_text())

    def test_no_step_installs_mupdf(self):
        """TC-193-03: no job installs `mupdf-tools`; the parser jobs build the pinned mutool."""
        text = CI.read_text()
        self.assertNotIn("mupdf-tools", text)
        self.assertEqual(text.count('make "$PWD/.tools/mupdf/bin/mutool"'), len(PARSER_JOBS))

    def test_the_parse_finds_a_runner_that_moves(self):
        text = "jobs:\n  rust:\n    needs: x\n    runs-on: ubuntu-latest\n    steps: []\n"
        self.assertEqual(runner_of("rust", text), "ubuntu-latest")


if __name__ == "__main__":
    unittest.main()
