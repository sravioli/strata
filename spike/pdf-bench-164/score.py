"""The scoring of rules.md. Pure functions, and a self-test: `python3 score.py --selftest`."""
import random
import re
import statistics
import sys
import unicodedata
from collections import Counter, defaultdict

from rapidfuzz.distance import Levenshtein

BIDI = dict.fromkeys(map(ord, "‎‏‪‫‬‭‮⁦⁧⁨⁩"))
CTRL = re.compile(r"[\x00-\x08\x0b-\x1f\x7f-\x9f]")
WS = re.compile(r"\s+")
LETTER = re.compile(r"[^\W\d_]")


def clean(text):
    """`clean` of design 0161, then steps 3 and 4 of rules.md."""
    text = re.sub("­\r?\n", "", text).replace("­", "").translate(BIDI)
    text = CTRL.sub(" ", text)
    return WS.sub(" ", unicodedata.normalize("NFC", text)).strip()


def sim(truth, out):
    a, b = clean(truth), clean(out)
    if not a and not b:
        return 1.0
    return 1 - Levenshtein.distance(a, b) / max(len(a), len(b))


def _words(text):
    return Counter(clean(text).split())


def f1(truth, out):
    t, o = _words(truth), _words(out)
    hit = sum((t & o).values())
    if not t and not o:
        return 1.0
    if hit == 0:
        return 0.0
    p, r = hit / sum(o.values()), hit / sum(t.values())
    return 2 * p * r / (p + r)


def kept(truth, out):
    t = _words(truth)
    return sum((t & _words(out)).values()) / sum(t.values()) if t else 1.0


def letters(text):
    return len(LETTER.findall(text))


def failed(expected, stop, out):
    """True when the run does not give the expected outcome. `stop` is the class of the harness:
    ok, exit, timeout, memory, output, crash, sandbox."""
    if stop in ("timeout", "memory", "output", "crash", "sandbox"):
        return True
    if expected == "text":
        return stop != "ok" or letters(out) == 0
    if expected in ("notext", "reject"):
        return letters(out) > 20
    if expected == "damaged":
        return False
    raise ValueError(expected)


def quality(row, truth, out):
    return sim(truth, out) if row.get("ordered", True) else f1(truth, out)


def aggregate(rows, measure, dims, minimum=100):
    """rows: dicts with the dimension values and `measure`. Returns (score, per-value table, skipped)."""
    per_dim, table, skipped = [], {}, []
    for d in dims:
        groups = defaultdict(list)
        for r in rows:
            if r.get(measure) is not None and d in r:
                groups[r[d]].append(r[measure])
        means = []
        for v, xs in sorted(groups.items(), key=lambda kv: str(kv[0])):
            if len(xs) < minimum:
                skipped.append((d, v, len(xs)))
                continue
            m = statistics.fmean(xs)
            table[(d, v)] = (m, len(xs))
            means.append(m)
        if means:
            per_dim.append(statistics.fmean(means))
    return (statistics.fmean(per_dim) if per_dim else None), table, skipped


def paired_diff_ci(a, b, samples=10_000, seed=164):
    """a, b: 0/1 failure lists of two engines over the same files. 95 % CI of rate(a) - rate(b)."""
    n = len(a)
    rnd = random.Random(seed)
    d = [x - y for x, y in zip(a, b)]
    est = sum(d) / n
    boots = sorted(sum(d[rnd.randrange(n)] for _ in range(n)) / n for _ in range(samples))
    return est, boots[int(0.025 * samples)], boots[int(0.975 * samples) - 1]


def _selftest():
    assert clean("exam­\nple") == "example"
    assert clean("a‏‫b") == "ab"
    assert clean("a\x07b\tc\n\n d") == "a b c d"
    assert clean("é") == "é"
    assert clean("ﬁ") == "ﬁ"  # ligature stays
    assert sim("abc", "abc") == 1.0 and sim("abc", "") == 0.0
    assert f1("a b c", "c b a") == 1.0 and f1("a b", "x") == 0.0
    assert kept("a b c d", "a b") == 0.5
    assert failed("text", "ok", "") and not failed("text", "ok", "word")
    assert failed("notext", "ok", "x" * 21) and not failed("notext", "exit", "")
    assert not failed("damaged", "exit", "") and failed("damaged", "timeout", "")
    rows = [{"layout": "a", "script": "x", "q": 1.0}] * 20 + [{"layout": "b", "script": "x", "q": 0.0}] * 40
    score, table, skipped = aggregate(rows, "q", ["layout", "script"], minimum=20)
    assert table[("layout", "a")] == (1.0, 20) and abs(score - (0.5 + 1 / 3) / 2) < 1e-9 and not skipped
    est, lo, hi = paired_diff_ci([1] * 10 + [0] * 90, [0] * 100)
    assert est == 0.1 and lo < 0.1 < hi
    print("score.py self-test ok")


if __name__ == "__main__" and "--selftest" in sys.argv:
    _selftest()
