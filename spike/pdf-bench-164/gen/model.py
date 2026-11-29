"""The text model of one document, and its truth. Each layout makes a list of blocks from source
paragraphs. The renderers turn the blocks into HTML, LaTeX, Typst or ReportLab. The truth comes from
the blocks only, never from a renderer or an engine. Text that depends on the page count (running
headers, page numbers, watermarks) is added after the render, from the page count."""
import itertools
import random
import re
import textwrap
from pathlib import Path

# Scripts with no space between words: F1 on words means nothing for them, so they stay on
# layouts with a defined order (rules.md uses `sim` there).
UNSPACED = {"th", "lo", "km", "ja", "zh", "ja-vertical"}
RTL = {"ar", "he"}

# layout -> ordered. An unordered layout uses F1.
LAYOUTS = {
    "1col": True, "dense-small": True, "multicolumn-2": True, "multicolumn-3plus": True,
    "justified-hyphens": True, "header-footer": False, "footnotes": False, "sidebar": False,
    "watermark": False, "table-borders": True, "table-no-borders": True, "table-across-pages": True,
    "tables-side-by-side": False, "slides": True, "invoice": True, "form-positioned": False,
    "line-numbers": False, "drop-caps": True, "math-super-sub": True, "letter-spaced": True,
    "chart-labels": False, "poster-scattered": False, "newspaper": False, "mixed-fonts": True,
    "monospace": True,
}
UNORDERED_ONLY_SPACED = {k for k, v in LAYOUTS.items() if not v}


class Texts:
    """Source paragraphs for each language, each file read once. `take` gives each document its own
    span; a language with less text than the corpus needs wraps to the start (the report says so)."""

    def __init__(self, src):
        self.paras, self.wrapped = {}, set()
        for p in sorted(Path(src).glob("*.txt")):
            lang = p.stem.split("-")[0]
            text = re.sub(r"^=+\s*(.*?)\s*=+\s*$", "", p.read_text(), flags=re.M)
            ps = [re.sub(r"\s+", " ", x).strip() for x in text.split("\n")]
            self.paras.setdefault(lang, []).extend(x for x in ps if len(x) >= 60)

    def take_at(self, lang, start, chars, keep=None):
        """Paragraphs from index `start` until `chars` characters, and the next index. A language with
        less text than the corpus needs wraps to the start; `wrapped` records it."""
        ps, out, n, i, seen = self.paras[lang], [], 0, start, 0
        while n < chars:
            if i >= len(ps):
                i = 0
                self.wrapped.add(lang)
            p = ps[i]
            i += 1
            seen += 1
            if seen > 4 * len(ps):
                raise ValueError(f"no paragraph of {lang} passes the filter")
            if keep and not keep(p):
                continue
            out.append(p)
            n += len(p)
        return out, i


def mixed_bidi(rtl, en):
    """Arabic paragraphs with English and numbers inside each line."""
    out = []
    for i, (a, e) in enumerate(zip(rtl, en)):
        out.append(f"{a[:200]} {e.split('.')[0][:80]} {1990 + i} {a[200:400]}".strip())
    return out


def lang_of(script):
    return {"mixed-bidi": "ar", "ja-vertical": "ja"}.get(script, script)


def blocks(layout, script, ps, rnd):
    """The blocks of one document, from its source paragraphs `ps`. Block kinds: h, p, table (rows), foot (footnote), side (sidebar),
    cell (positioned text), slide (title, bullets), lines (numbered lines), math (inline super/sub)."""
    title = ps[0][:60].rsplit(" ", 1)[0] if " " in ps[0][:60] else ps[0][:30]
    b = [("h", title)]
    if layout in ("table-borders", "table-no-borders", "table-across-pages", "tables-side-by-side", "invoice"):
        words = " ".join(ps).split() or list("".join(ps))
        it = itertools.cycle(words)
        cols = 4 if layout != "tables-side-by-side" else 3
        rows = {"table-across-pages": 140, "tables-side-by-side": 18, "invoice": 14}.get(layout, 40)
        if layout == "invoice":
            b += [("p", "INVOICE 2026-" + str(rnd.randrange(1000, 9999))), ("p", "Bill to: " + " ".join(words[:4]))]
            tab = [["Item", "Qty", "Price", "Total"]]
            for i in range(rows):
                q, pr = rnd.randrange(1, 20), rnd.randrange(5, 500)
                tab.append([next(it)[:24], str(q), f"{pr}.00", f"{q * pr}.00"])
            b += [("table", tab), ("p", f"Total due: {sum(int(r[3][:-3]) for r in tab[1:])}.00")]
        else:
            tables = 2 if layout == "tables-side-by-side" else 1
            for _ in range(tables):
                b.append(("table", [[next(it)[:20] for _ in range(cols)] for _ in range(rows)]))
        return b
    if layout == "slides":
        for p in ps[:12]:
            sents = [s.strip() for s in re.split(r"(?<=[.!?。])\s*", p) if s.strip()]
            b.append(("slide", (sents[0][:70], [s[:110] for s in sents[1:4]] or [p[:110]])))
        return b
    if layout == "form-positioned":
        labels = " ".join(ps).split()[:24]
        for i in range(0, len(labels) - 1, 2):
            b.append(("cell", f"{labels[i]}: {labels[i + 1]}"))
        return b
    if layout in ("poster-scattered", "chart-labels"):
        for p in ps[:14]:
            b.append(("cell", p[:120]))
        return b
    if layout == "line-numbers":
        lines = []
        for p in ps:
            lines += textwrap.wrap(p, 72) if script not in UNSPACED else [p[i:i + 40] for i in range(0, len(p), 40)]
        b.append(("lines", lines[:160]))
        return b
    for i, p in enumerate(ps):
        if layout == "footnotes" and i % 3 == 2:
            b.append(("foot", p[:300]))
        elif layout == "sidebar" and i == 1:
            b.append(("side", p[:400]))
        elif layout == "math-super-sub" and i % 2 == 1:
            b.append(("math", p[:250]))
        elif layout in ("newspaper",) and i % 4 == 0:
            b.append(("h", p[:50].rsplit(" ", 1)[0] if " " in p[:50] else p[:20]))
            b.append(("p", p))
        else:
            b.append(("p", p))
    return b


MATH_TAIL = ("E = mc", "2", " and H", "2", "O")  # (normal, sup, normal, sub, normal)


def truth(blks):
    """The text that a person sees, in reading order, before the page-count additions."""
    out = []
    for kind, v in blks:
        if kind in ("h", "p", "foot", "side", "cell"):
            out.append(v)
        elif kind == "table":
            out += [" ".join(r) for r in v]
        elif kind == "slide":
            out += [v[0]] + v[1]
        elif kind == "lines":
            out += [f"{i + 1} {l}" for i, l in enumerate(v)]
        elif kind == "math":
            out.append(v + " " + "".join(MATH_TAIL))
    return "\n".join(out)


HEADER, FOOTER, WATERMARK = "STRATA BENCH CONFIDENTIAL", "Page {n} of {total}", "DRAFT"


def page_extras(layout, pages):
    """Truth that depends on the page count."""
    if layout == "header-footer":
        return "\n".join(f"{HEADER}\n" + FOOTER.format(n=n, total=pages) for n in range(1, pages + 1))
    if layout == "watermark":
        return "\n".join([WATERMARK] * pages)
    return ""
