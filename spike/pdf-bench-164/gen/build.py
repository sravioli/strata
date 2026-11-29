"""Corpus v2 of #164: the plan, the build and the coverage gate. Runs in the container of
gen/Containerfile.

  python3 build.py plan  SRC OUT [--pilot]   writes OUT/plan.jsonl
  python3 build.py build SRC OUT [--jobs N]  builds each planned file into OUT/files
  python3 build.py gate  OUT                 the coverage gate (exit 1 below the minimum)

Each file gets OUT/files/<id>.pdf, <id>.txt (truth) and <id>.json (manifest row). A file made by a
transform also gets OUT/twins/<id>.pdf and <id>.txt, its base and truth before the transform, as a control."""
import io
import json
import os
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import model
import render_html
import render_rl
import render_tex
import render_typst

MIN = 100
SEED = 164
DIMS = ["producer", "layout", "script", "fonts", "hidden", "geometry", "interactive", "structure",
        "encryption", "size", "damage"]
DEFAULT = dict(fonts="standard", hidden="none", geometry="upright", interactive="none", structure="classic",
               encryption="none", size="normal", damage="none")
SCRIPTS = ["en", "de", "ru", "el", "vi", "ar", "he", "ja", "zh", "ko", "hi", "bn", "ta", "th", "lo", "km",
           "mixed-bidi", "ja-vertical"]
HTML_ALL = set(model.LAYOUTS)
LIBRE_LAYOUTS = {"1col", "dense-small", "table-borders", "table-no-borders", "table-across-pages", "invoice",
                 "mixed-fonts", "monospace", "math-super-sub"}
PRODUCERS = {
    # producer: (layouts, scripts)
    "weasyprint": (HTML_ALL, set(SCRIPTS) - {"ja-vertical"}),
    "chromium": (HTML_ALL, set(SCRIPTS)),
    "libreoffice": (LIBRE_LAYOUTS, set(SCRIPTS) - {"ja-vertical"}),
    "pdftex": (render_tex.TEX_LAYOUTS, render_tex.PDFTEX_SCRIPTS),
    "xetex": (render_tex.TEX_LAYOUTS, render_tex.UNICODE_TEX_SCRIPTS),
    "luatex": (render_tex.TEX_LAYOUTS, render_tex.UNICODE_TEX_SCRIPTS),
    "typst": (render_typst.TYPST_LAYOUTS, render_typst.TYPST_SCRIPTS),
    "reportlab": (render_rl.RL_LAYOUTS, render_rl.RL_SCRIPTS),
}
HTML_PRODUCERS = {"weasyprint", "chromium", "libreoffice"}
# Values that the corpus does not hold, named so that the gate passes them and the report lists them.
NOT_PRODUCED = {
    "interactive": ["xfa"], "encryption": ["certificate"], "structure": ["hybrid-reference"],
    "producer": ["microsoft-office", "google-docs", "macos-quartz", "indesign"],
}
# Transforms of a rendered base: dimension, value, the producers it may use.
TRANSFORMS = [
    ("fonts", "no-tounicode", None), ("hidden", "ocg-off", None),
    ("geometry", "rotate-attr", None), ("geometry", "rotated-matrix", None),
    ("geometry", "mixed-orientation", None), ("geometry", "cropbox-offset", None),
    ("interactive", "annotations", None), ("interactive", "attachment", None), ("interactive", "javascript", None),
    ("structure", "objstm", None), ("structure", "linearized", None), ("structure", "incremental", None),
    ("structure", "pdf20", None), ("structure", "pdfa", None),
    ("encryption", "rc4-40", None), ("encryption", "rc4-128", None), ("encryption", "aes-128", None),
    ("encryption", "aes-256", None),
    ("producer", "ghostscript", None),
]
# Values set before the render: dimension, value, producers.
RENDER_TIME = [
    ("fonts", "soft-hyphen", HTML_PRODUCERS - {"libreoffice"}),
    ("fonts", "ligatures", {"weasyprint", "chromium", "pdftex"}),
    ("hidden", "white-text", HTML_PRODUCERS - {"libreoffice"}),
    ("geometry", "large-page", {"weasyprint", "chromium"}),
    ("structure", "tagged", {"weasyprint", "chromium"}),
]
# Extra files with an expected outcome that is not `text`: copies of bases, not in the quality group.
EXTRA = [("fonts", "outlines", "notext"), ("encryption", "user-password", "reject")]
# Built from text with ReportLab: value, dimension, scripts.
LATIN1 = {"en", "de"}
BUILT = [
    ("fonts", "std14-unembedded", LATIN1), ("fonts", "positioned-spaces", LATIN1),
    ("fonts", "custom-differences", LATIN1), ("fonts", "actualtext", render_rl.RL_SCRIPTS),
    ("fonts", "type3", LATIN1),  # dvips with bitmap fonts
    ("hidden", "ocr-layer", LATIN1), ("hidden", "ocr-real", {"en"}), ("hidden", "fake-bold", render_rl.RL_SCRIPTS),
    ("hidden", "overlap", render_rl.RL_SCRIPTS), ("hidden", "form-xobject", render_rl.RL_SCRIPTS),
    ("hidden", "outside-cropbox", render_rl.RL_SCRIPTS), ("interactive", "acroform", LATIN1),
]
SIZES = {"many-pages-1000": 8, "many-pages-5000": 4, "near-output-limit": 3, "huge-page": 8, "large-images": 8}


def compatible(layout, script):
    if script in model.UNSPACED and not model.LAYOUTS[layout]:
        return False
    if script == "ja-vertical" and layout not in ("1col", "dense-small", "multicolumn-2"):
        return False
    return True


NOLATIN = re.compile(r"[A-Za-z]")
CP1252 = set(bytes(range(0x20, 0x7f)).decode() + bytes(range(0xa0, 0x100)).decode("cp1252")
             + bytes(range(0x80, 0xa0)).decode("cp1252", "ignore"))


def keep_of(flag):
    return (lambda p: not NOLATIN.search(p)) if flag == "nolatin" else None


def spans(r):
    """The text spans that a row needs: (lang, chars, keep flag)."""
    if r["kind"] == "size":
        return []
    if r["script"] == "mixed-bidi":
        return [("ar", r["chars"] // 2, None), ("en", r["chars"] // 2, None)]
    flag = "nolatin" if r["producer"] in ("xetex", "luatex") and r["script"] in render_tex.NO_LATIN else None
    return [(model.lang_of(r["script"]), r["chars"], flag)]


def gather(r, texts):
    """The source paragraphs of a row, from the spans that the plan fixed."""
    got = [texts.take_at(lang, start, chars, keep_of(flag))[0] for lang, start, chars, flag in r["spans"]]
    if r["producer"] in ("pdftex", "dvips"):  # T1 sets each cp1252 character; Wikipedia text has others
        got = [["".join(c for c in p if c in CP1252) for p in g] for g in got]
    if r["script"] == "mixed-bidi":
        return model.mixed_bidi(*got)
    return got[0] if got else []


def plan(pilot, texts):
    rnd = random.Random(SEED)
    per = 2 if pilot else MIN + 12  # a margin above the minimum for the files that the gate drops
    rows, lc, sc, pc = [], Counter(), Counter(), Counter()
    layouts, scripts = list(model.LAYOUTS), SCRIPTS
    # 1. Bases: the least-used layout, then script, then producer, until each is at `per`.
    while min(lc[l] for l in layouts) < per or min(sc[s] for s in scripts) < per or \
            min(pc[p] for p in PRODUCERS) < per:
        if pilot and len(rows) >= 120:
            break
        lay = min(layouts, key=lambda l: (lc[l], rnd.random()))
        ok = [s for s in scripts if compatible(lay, s) and any(lay in L and s in S for L, S in PRODUCERS.values())]
        scr = min(ok, key=lambda s: (sc[s], rnd.random()))
        prods = [p for p, (L, S) in PRODUCERS.items() if lay in L and scr in S]
        pro = min(prods, key=lambda p: (pc[p], rnd.random()))
        lc[lay] += 1; sc[scr] += 1; pc[pro] += 1
        rows.append(dict(kind="base", producer=pro, layout=lay, script=scr, **DEFAULT,
                         chars=rnd.randrange(2500, 9000)))
    n_special = 3 if pilot else per
    # 2. Render-time values, spread over producers.
    free = [r for r in rows if r["kind"] == "base"]
    rnd.shuffle(free)
    used = set()

    def pick(n, ok):
        got, by = [], defaultdict(list)
        for i, r in enumerate(free):
            if i not in used and ok(r):
                by[r["producer"]].append(i)
        while len(got) < n and any(by.values()):
            for p in sorted(by):
                if by[p] and len(got) < n:
                    i = by[p].pop()
                    used.add(i); got.append(free[i])
        return got

    for dim, val, prods in RENDER_TIME:
        okl = (lambda r: r["script"] in LATIN1) if val == "ligatures" else (lambda r: True)
        for r in pick(n_special, lambda r: r["producer"] in prods and okl(r) and
                      (val != "large-page" or r["layout"] in ("1col", "multicolumn-2", "multicolumn-3plus"))):
            r[dim] = val
    # 3. Transforms of a rendered base (the base is kept as a twin).
    for dim, val, _ in TRANSFORMS:
        n = 150 if (dim, val) == ("producer", "ghostscript") and not pilot else n_special
        for r in pick(n, lambda r: r["producer"] != "reportlab" or dim != "fonts"):
            r.setdefault("transform", (dim, val))
    # 3b. Controls: plain one-column bases in en and de for each producer, added after the
    # transforms so they stay plain. Each producer should score about 1.0 on them (the truth check).
    for pro, (L, S) in PRODUCERS.items():
        for scr in sorted(LATIN1 & S) if "1col" in L else []:
            for _ in range(1 if pilot else 3):
                rows.append(dict(kind="base", producer=pro, layout="1col", script=scr, **DEFAULT,
                                 chars=rnd.randrange(2500, 9000), control=True))
    # 4. Extra copies with another expected outcome, and damaged copies.
    bases = [r for r in rows if r["kind"] == "base"]
    copies = []  # (copy, base): a copy gets the span of its base after the spans are fixed
    for dim, val, exp in EXTRA:
        for r in rnd.sample(bases, n_special):
            copies.append((dict(r, kind="copy", transform=(dim, val), expected=exp), r))
    import damage as dm
    for d in dm.DAMAGE:
        for r in rnd.sample(bases, n_special):
            copies.append((dict(r, kind="copy", transform=("damage", d), expected="damaged"), r))
    rows += [c for c, _ in copies]
    # 5. Built with ReportLab or dvips.
    for dim, val, scr in BUILT:
        for i in range(n_special):
            s = sorted(scr)[i % len(scr)]
            pro = {"type3": "dvips", "ocr-real": "ocrmypdf"}.get(val, "reportlab")
            lay = {"acroform": "form-positioned"}.get(val, "1col")
            rows.append(dict(kind="built", producer=pro, layout=lay, script=s, **{**DEFAULT, dim: val},
                             chars=rnd.randrange(2500, 7000)))
    # 6. Size.
    for val, n in SIZES.items():
        for _ in range(1 if pilot else n):
            if pilot and val in ("many-pages-5000", "near-output-limit"):
                continue
            rows.append(dict(kind="size", producer="reportlab", layout="dense-small", script="en", **{**DEFAULT, "size": val}))
    # Each base and each built file gets its own span of text, in plan order. A copy keeps the span
    # of its base.
    cursor = defaultdict(int)
    for r in rows:
        if r["kind"] == "copy":
            continue
        r["spans"] = []
        for lang, chars, flag in spans(r):
            start = cursor[lang]
            _, cursor[lang] = texts.take_at(lang, start, chars, keep_of(flag))
            r["spans"].append((lang, start, chars, flag))
    for c, base in copies:
        c["spans"] = base["spans"]
    # WeasyPrint draws SVG text one character at a time, with no bidi: RTL labels would show mirrored.
    # Chromium renders them. This pass draws no random number, so no other row changes.
    for r in rows:
        if r["layout"] == "chart-labels" and r["producer"] == "weasyprint" and model.lang_of(r["script"]) in model.RTL:
            r["producer"] = "chromium"
    for i, r in enumerate(rows):
        r["id"] = f"{i:05d}"
        if "transform" in r:
            d, v = r["transform"]
            if d == "producer":
                r["via"] = r["producer"]  # the producer of the base; ghostscript then rewrites it
            r[d] = v
        r.setdefault("expected", "text")
        r.setdefault("ordered", model.LAYOUTS.get(r["layout"], True) and r["size"] == "normal"
                     and r["hidden"] not in ("overlap",))
    return rows


# ---------- render ----------

def run(cmd, cwd=None, inp=None, timeout=300):
    r = subprocess.run(cmd, cwd=cwd, input=inp, capture_output=True, timeout=timeout)
    if r.returncode:
        raise RuntimeError(f"{cmd[0]}: {r.returncode} {r.stderr.decode(errors='replace')[-400:]}{r.stdout.decode(errors='replace')[-400:]}")
    return r


def soft_hyphens(text):
    return re.sub(r"\w{8,}", lambda m: "­".join(m.group()[i:i + 4] for i in range(0, len(m.group()), 4)), text)


def render(r, blks, rnd):
    p, lay, scr = r["producer"], r["layout"], r["script"]
    extra_css = ""
    if r["fonts"] == "ligatures" and p in HTML_PRODUCERS:
        extra_css += "body{font-family:'Linux Libertine O',serif;font-variant-ligatures:common-ligatures discretionary-ligatures}"
    if r["geometry"] == "large-page":
        extra_css += "@page{size:A0} body{column-count:6;font-size:11pt}"
    if r["fonts"] == "soft-hyphen":
        blks = [(k, soft_hyphens(v) if isinstance(v, str) else v) for k, v in blks]
    if r["hidden"] == "white-text":
        blks = blks[:2] + [("white", "SECRETWHITE " + " ".join(f"hidden{i}" for i in range(30)))] + blks[2:]
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        if p in HTML_PRODUCERS:
            html = render_html.render([b for b in blks if b[0] != "white"], lay, scr, p, rnd, extra_css)
            if r["hidden"] == "white-text":
                white = next(v for k, v in blks if k == "white")
                html = html.replace("</h1>", f'</h1><p style="color:#fff">{white}</p>', 1)
            (d / "in.html").write_text(html)
            if p == "weasyprint":
                import weasyprint
                variant = "pdf/ua-1" if r["structure"] == "tagged" else None
                return weasyprint.HTML(string=html, base_url=str(d)).write_pdf(pdf_variant=variant)
            if p == "chromium":
                flags = ["--export-tagged-pdf"] if r["structure"] == "tagged" else []
                run(["chromium", "--headless", "--no-sandbox", "--disable-gpu", "--no-pdf-header-footer",
                     "--user-data-dir=" + str(d / "prof"), *flags, f"--print-to-pdf={d}/out.pdf", f"file://{d}/in.html"])
                return (d / "out.pdf").read_bytes()
            run(["soffice", "--headless", f"-env:UserInstallation=file://{d}/lo", "--convert-to",
                 "pdf:writer_web_pdf_Export", "--outdir", str(d), str(d / "in.html")])
            return (d / "in.pdf").read_bytes()
        if p in ("pdftex", "xetex", "luatex", "dvips"):
            tex = render_tex.render(blks, lay, scr, p)
            if r["fonts"] == "ligatures" and p == "pdftex":
                tex = tex.replace("\\usepackage[T1]{fontenc}", "").replace("\\usepackage{lmodern}", "") \
                         .replace("\\input{glyphtounicode}", "").replace("\\pdfgentounicode=1", "")
            (d / "in.tex").write_text(tex)
            if p == "dvips":
                for _ in range(2):
                    run(["latex", "-interaction=nonstopmode", "-halt-on-error", "in.tex"], cwd=d)
                # No font map: dvips uses bitmap (PK) fonts, which become Type 3 fonts in the PDF.
                run(["dvips", "-q", "-u", "/dev/null", "-o", "in.ps", "in.dvi"], cwd=d)
                run(["ps2pdf", "in.ps", "in.pdf"], cwd=d)
            else:
                exe = {"pdftex": "pdflatex", "xetex": "xelatex", "luatex": "lualatex"}[p]
                if p != "pdftex":  # fontspec drops a glyph that the font does not have, with no error
                    (d / "in.tex").write_text(tex.replace("\\begin{document}", "\\tracinglostchars=1\\begin{document}", 1))
                for _ in range(2):
                    run([exe, "-interaction=nonstopmode", "-halt-on-error", "in.tex"], cwd=d)
                lost = set(re.findall(r"Missing character: There is no (.)", (d / "in.log").read_text(errors="replace")))
                if lost:
                    raise LostChars(lost, (d / "in.pdf").read_bytes())
            return (d / "in.pdf").read_bytes()
        if p == "typst":
            import typst
            (d / "in.typ").write_text(render_typst.render(blks, lay, scr))
            return typst.compile(str(d / "in.typ"))
        if p == "reportlab":
            return render_rl.render(blks, lay)
    raise ValueError(p)


def build_one(args):
    r, src, out = args
    import special
    import damage as dm
    rnd = random.Random(SEED * 100000 + int(r["id"]))
    texts = TEXTS[0]
    files = Path(out) / "files"
    try:
        twin = None
        if r["kind"] == "size":
            pdf, truth = build_size(r, texts, rnd)
        elif r["kind"] == "built":
            pdf, truth = build_special(r, texts, rnd)
        else:
            base = dict(r, producer=r.get("via", r["producer"]))  # the producer that renders the base
            blks = model.blocks(r["layout"], r["script"], gather(base, texts), rnd)
            if r["fonts"] == "ligatures" and base["producer"] == "pdftex":
                blks = ot1_safe(blks)
            for attempt in range(4):  # the truth holds only what the page shows: lost glyphs leave the text
                try:
                    pdf = render(base, blks, rnd)
                    break
                except LostChars as e:
                    if not e.chars & set(model.truth(blks)):
                        pdf = e.pdf  # lost in a box that TeX only measures (lettrine, multicol): not on the page
                        break
                    if attempt == 3:
                        raise
                    r["lost"] = "".join(sorted(set(r.get("lost", "")) | e.chars))
                    blks = [(k, strip_chars(v, e.chars)) for k, v in blks]
            truth = render_html.chart_truth(blks) if r["layout"] == "chart-labels" else model.truth(blks)
            if r["layout"] == "slides":
                truth = slide_truth(blks)
            truth = add_page_truth(base, blks, pdf, truth)
            if r.get("transform"):
                twin, twin_truth = pdf, truth
                pdf, truth = transform(r, pdf, truth, texts, rnd)
        if r["structure"] == "classic" and r.get("transform", (None,))[0] != "structure":
            r["structure"] = native_structure(pdf)
        (files / f"{r['id']}.pdf").write_bytes(pdf)
        (files / f"{r['id']}.txt").write_text(truth)
        r["pages"] = page_count(twin or pdf)
        (files / f"{r['id']}.json").write_text(json.dumps(r))
        if twin is not None:
            (Path(out) / "twins" / f"{r['id']}.pdf").write_bytes(twin)
            (Path(out) / "twins" / f"{r['id']}.txt").write_text(twin_truth)
        return r["id"], None
    except Exception as e:  # recorded; the gate counts what was built
        return r["id"], f"{type(e).__name__}: {str(e)[:300]}"


def page_count(pdf):
    import pikepdf
    try:
        with pikepdf.open(io.BytesIO(pdf)) as p:
            return len(p.pages)
    except Exception:
        return None


def native_structure(pdf):
    head = pdf[:1500]
    if b"/Linearized" in head:
        return "native-linearized"
    if b"/ObjStm" in pdf:
        return "native-objstm"
    return "classic"


class LostChars(Exception):
    """A TeX render lost these characters: the font has no glyph for them."""

    def __init__(self, chars, pdf):
        super().__init__("".join(sorted(chars)))
        self.chars, self.pdf = chars, pdf


def strip_chars(v, chars):
    if isinstance(v, str):
        return "".join(c for c in v if c not in chars)
    if isinstance(v, (tuple, list)):
        return type(v)(strip_chars(x, chars) for x in v)
    return v


def ot1_safe(v):
    """Text that OT1 Computer Modern sets as written, for pdftex with ligatures (no T1). OT1 has no
    glyph for most accents, sets ' and " as curly quotes and -- as a dash, so the truth keeps only these."""
    if isinstance(v, str):
        return re.sub(r"-{2,}", "-", re.sub(r"[^A-Za-z0-9 .,;:!?()/\n-]", "", v))
    if isinstance(v, tuple):
        return tuple(ot1_safe(x) for x in v)
    if isinstance(v, list):
        return [ot1_safe(x) for x in v]
    return v


def slide_truth(blks):
    out = [blks[0][1]]
    for k, v in blks[1:]:
        out += [v[0]] + ["• " + x for x in v[1]]
    return "\n".join(out)


def add_page_truth(r, blks, pdf, truth):
    extra = model.page_extras(r["layout"], page_count(pdf) or 1)
    if r["layout"] == "footnotes" and r["producer"] in ("weasyprint", "pdftex", "xetex", "luatex", "typst"):
        n = sum(1 for k, _ in blks if k == "foot")
        extra += "\n" + "\n".join(f"{i} {i}" for i in range(1, n + 1))
    return truth + ("\n" + extra if extra.strip() else "")


def transform(r, pdf, truth, texts, rnd):
    import special
    import damage as dm
    dim, val = r["transform"]
    words = " ".join(rnd.sample(texts.paras["en"], 3)).split()
    if dim == "damage":
        base = special.qpdf(pdf, "--object-streams=disable", "--compress-streams=y")
        return dm.DAMAGE[val](base, rnd), truth
    if val == "no-tounicode":
        return special.strip_tounicode(pdf), truth
    if val == "outlines":
        return special.gs(pdf, "-dNoOutputFonts"), ""
    if val == "ocg-off":
        return special.ocg_off(pdf, "OCGHIDDEN " + " ".join(words[:12])), truth
    if val == "rotate-attr":
        return special.rotate_attr(pdf), truth
    if val == "mixed-orientation":
        return special.rotate_attr(pdf, every=2), truth
    if val == "rotated-matrix":
        return special.rotated_matrix(pdf), truth
    if val == "cropbox-offset":
        return special.cropbox_offset(pdf), truth
    if val == "annotations":
        return special.annotations(pdf, ["ANNOTCOMMENT " + " ".join(words[:6]), "ANNOTFREETEXT " + " ".join(words[6:12])]), truth
    if val == "attachment":
        return special.attachment(pdf, "ATTACHED " + " ".join(words[:40])), truth
    if val == "javascript":
        return special.javascript(pdf), truth
    if val == "incremental":
        added = "INCREMENTAL " + " ".join(words[:14])
        return special.incremental(pdf, added), truth + "\n" + added
    if val in special.STRUCTURE:
        return special.STRUCTURE[val](pdf), truth
    if dim == "encryption":
        return special.encrypt(pdf, val), ("" if val == "user-password" else truth)
    if val == "ghostscript":
        return special.gs(pdf), truth
    raise ValueError(val)


def build_special(r, texts, rnd):
    import special
    val = r[[d for d in ("fonts", "hidden", "interactive") if r[d] != DEFAULT[d]][0]]
    text = "\n".join(gather(r, texts))
    if val in ("std14-unembedded", "positioned-spaces", "custom-differences", "ocr-layer", "ocr-real", "acroform",
               "type3"):
        text = text.encode("cp1252", "replace").decode("cp1252").replace("?", "")
    if val == "acroform":  # the field values of ReportLab take Latin-1 only
        text = text.encode("latin-1", "ignore").decode("latin-1")
    if val == "std14-unembedded":
        return special.std14(text), text
    if val == "positioned-spaces":
        return special.positioned_spaces(text), text
    if val == "custom-differences":
        return special.custom_differences(text), text
    if val == "actualtext":
        return special.actualtext(text), text
    if val == "fake-bold":
        return special.fake_bold(text), text
    if val == "overlap":
        stamp = "CONFIDENTIAL COPY"
        return special.overlap(text, stamp), text + "\n" + stamp
    if val == "form-xobject":
        return special.form_xobject(text), text
    if val == "outside-cropbox":
        return special.outside_cropbox(text, "OUTSIDECROP " + " ".join(text.split()[:8])), text
    if val == "acroform":
        words = text.split()
        pairs = [(words[i], " ".join(words[i + 1:i + 4])) for i in range(0, min(len(words) - 4, 64), 4)]
        return special.acroform(pairs), "\n".join(f"{a}: {b}" for a, b in pairs)
    if val == "ocr-layer":
        img = special.raster(special.std14(" "), dpi=80)
        return special.ocr_layer(text, img), text
    if val == "ocr-real":
        return special.ocr_real(special.std14(text))
    if val == "type3":
        blks = [("h", text.split("\n")[0][:50])] + [("p", p) for p in text.split("\n")]
        return render(dict(r, producer="dvips"), blks, rnd), model.truth(blks)
    raise ValueError(val)


def build_size(r, texts, rnd):
    import special
    from reportlab.lib.pagesizes import A0
    pool = texts.paras["en"]
    it = (pool[i % len(pool)] for i in range(10 ** 9))
    lines = (p[j:j + 150] for p in it for j in range(0, len(p), 150))
    v = r["size"]
    if v == "many-pages-1000":
        return special.size_doc(1500, 1000, lines)
    if v == "many-pages-5000":
        return special.size_doc(1500, 5000, lines)
    if v == "near-output-limit":
        return special.size_doc(3800, 12500, lines)
    if v == "huge-page":
        return special.size_doc(10 ** 9, 2, lines, pagesize=A0, fsize=6)
    if v == "large-images":
        from PIL import Image
        img = Image.effect_noise((2480, 3508), 60).convert("L")
        b = io.BytesIO(); img.save(b, "PNG")
        # A noise image of 2480 x 3508 pixels on each of 6 pages, with an OCR layer of 30 lines a page.
        text = "\n".join(next(lines) for _ in range(180))
        return special.ocr_layer(text, b.getvalue()), text
    raise ValueError(v)


TEXTS = [None]


def _init(src):
    TEXTS[0] = model.Texts(src)


def gate(out):
    rows = [json.loads(p.read_text()) for p in (Path(out) / "files").glob("*.json")]
    bad = []
    for d in DIMS:
        c = Counter(r[d] for r in rows)
        for v, n in sorted(c.items()):
            if n < MIN and v not in ("normal",) and not (d == "size"):
                bad.append(f"{d}={v}: {n}")
    print(f"{len(rows)} files")
    for d, vs in NOT_PRODUCED.items():
        print(f"not produced: {d} = {', '.join(vs)}")
    if bad:
        print("below the minimum of", MIN, ":", "; ".join(bad))
        return 1
    print("gate: each value has at least", MIN, "files (size is reported, not gated)")
    return 0


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "plan":
        src, out = sys.argv[2], Path(sys.argv[3])
        out.mkdir(parents=True, exist_ok=True)
        rows = plan("--pilot" in sys.argv, model.Texts(src))
        with open(out / "plan.jsonl", "w") as f:
            for r in rows:
                f.write(json.dumps(r) + "\n")
        print(len(rows), "planned;", Counter(r["kind"] for r in rows))
    elif cmd == "build":
        src, out = sys.argv[2], Path(sys.argv[3])
        jobs = int(sys.argv[sys.argv.index("--jobs") + 1]) if "--jobs" in sys.argv else os.cpu_count()
        (out / "files").mkdir(parents=True, exist_ok=True)
        (out / "twins").mkdir(exist_ok=True)
        rows = [json.loads(l) for l in open(out / "plan.jsonl")]
        done = {p.stem for p in (out / "files").glob("*.json")}
        todo = [r for r in rows if r["id"] not in done]
        errors = []
        # The plan fixed the span of text of each file, so the workers read Texts with no state.
        with ProcessPoolExecutor(jobs, initializer=_init, initargs=(src,)) as pool:
            for i, (rid, err) in enumerate(pool.map(build_one, [(r, src, str(out)) for r in todo], chunksize=4), 1):
                if err:
                    errors.append((rid, err))
                if i % 100 == 0:
                    print(f"{i}/{len(todo)} built, {len(errors)} errors", flush=True)
        with open(out / "errors.jsonl", "a") as f:
            for rid, err in errors:
                f.write(json.dumps(dict(id=rid, error=err)) + "\n")
        print(f"built {len(todo) - len(errors)}, errors {len(errors)}")
    elif cmd == "gate":
        sys.exit(gate(sys.argv[2]))
