"""The smallest relaxations that probe.py found (2026-11-29). Each one is a finding: the engine needs
it in production too. See deviations.md."""
import jail

RELAXED = {
    "pdfbox": jail.Limits(pids=16),  # the JVM starts threads; heap and GC set in jail.py
    "pdfjs": jail.Limits(pids=16),   # pids 2: a hang to the wall limit. pids 8: SIGSEGV on real files
}
