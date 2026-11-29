"""Blocks -> Typst markup. Typst falls back across fonts, shapes complex scripts and sets the
direction from `lang`."""
import re

from model import HEADER, MATH_TAIL

TYPST_LAYOUTS = {"1col", "dense-small", "multicolumn-2", "multicolumn-3plus", "justified-hyphens",
                 "header-footer", "footnotes", "table-borders", "table-no-borders", "table-across-pages",
                 "math-super-sub", "mixed-fonts", "monospace", "slides", "invoice"}
TYPST_SCRIPTS = {"en", "de", "ru", "el", "vi", "ar", "he", "ja", "zh", "ko", "hi", "bn", "ta", "th", "mixed-bidi"}

FONTS = '("Noto Sans", "Noto Sans Arabic", "Noto Sans Hebrew", "Noto Sans CJK JP", "Noto Sans CJK SC", "Noto Sans CJK KR", "Noto Sans Devanagari", "Noto Sans Bengali", "Noto Sans Tamil", "Noto Sans Thai")'


def esc(s):
    return re.sub(r"([\\#*_`$<>@\[\]=/~\-+\"])", r"\\\1", s)


def render(blks, layout, script):
    lang = {"mixed-bidi": "ar"}.get(script, script)
    out = [f'#set text(font: {FONTS}, size: 11pt, lang: "{lang}")',
           f'#set par(justify: {"true" if layout == "justified-hyphens" else "false"})',
           f'#set text(hyphenate: {"true" if layout == "justified-hyphens" else "false"})']
    page = ["margin: 2cm"]
    if layout in ("multicolumn-2", "justified-hyphens"):
        page.append("columns: 2")
    if layout == "multicolumn-3plus":
        page.append("columns: 3")
    if layout == "slides":
        page.append("flipped: true")
    if layout == "header-footer":
        page += [f'header: align(center)[{HEADER}]',
                 'footer: context align(center)[Page #counter(page).display() of #counter(page).final().first()]']
    out.append(f"#set page({', '.join(page)})")
    if layout == "dense-small":
        out.append("#set text(size: 7.5pt)")
    if layout == "monospace":
        out.append('#set text(font: ("DejaVu Sans Mono", "Noto Sans CJK JP"), size: 9pt)')
    styles = ["", "#set text(size: 13pt)", '#set text(font: "DejaVu Sans Mono", size: 9pt)', "#set text(style: \"italic\")", "#set text(weight: \"bold\")"]
    for i, (kind, v) in enumerate(blks):
        if kind == "h":
            out.append(f"#text(size: 16pt, weight: \"bold\")[{esc(v)}]\n")
        elif kind == "p":
            if layout == "mixed-fonts":
                out.append("#[" + styles[i % len(styles)] + "\n" + esc(v) + "]\n")
            else:
                out.append(esc(v) + "\n")
        elif kind == "foot":
            out.append(f"#footnote[{esc(v)}]\n")
        elif kind == "math":
            a, sup, b, sub, c = MATH_TAIL
            out.append(f"{esc(v)} {esc(a)}#super[{sup}]{esc(b)}#sub[{sub}]{esc(c)}\n")
        elif kind == "table":
            stroke = "none" if layout == "table-no-borders" else "0.5pt"
            cells = ", ".join(f"[{esc(c)}]" for r in v for c in r)
            out.append(f"#table(columns: {len(v[0])}, stroke: {stroke}, {cells})\n")
        elif kind == "slide":
            items = "\n".join(f"- {esc(x)}" for x in v[1])
            out.append(f"#pagebreak(weak: true)\n#text(size: 28pt, weight: \"bold\")[{esc(v[0])}]\n\n#text(size: 20pt)[\n{items}\n]\n")
    return "\n".join(out)
