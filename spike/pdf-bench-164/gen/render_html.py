"""Blocks -> HTML for WeasyPrint, Chromium and LibreOffice. The CSS of a layout must render as its
label says; the contact sheets of the pilot check that."""
import html
import re

from model import HEADER, MATH_TAIL, RTL, WATERMARK

FONTS = ("'Noto Sans','Noto Sans Arabic','Noto Sans Hebrew','Noto Sans CJK JP','Noto Sans CJK SC',"
         "'Noto Sans CJK KR','Noto Sans Devanagari','Noto Sans Bengali','Noto Sans Tamil','Noto Sans Thai',"
         "'Noto Sans Lao','Noto Sans Khmer',sans-serif")

LAYOUT_CSS = {
    "dense-small": "body{font-size:7.5pt;line-height:1.1} @page{margin:1cm}",
    "multicolumn-2": "body{column-count:2;column-gap:.7cm}",
    "multicolumn-3plus": "body{column-count:3;column-gap:.5cm;font-size:9pt}",
    "justified-hyphens": "body{text-align:justify;hyphens:auto;column-count:2}",
    "header-footer": "@page{@top-center{content:'" + HEADER + "'} @bottom-center{content:'Page ' counter(page) ' of ' counter(pages)}}",
    "sidebar": ".side{float:right;width:5.5cm;border:1px solid #888;padding:6px;margin:0 0 8px 12px;font-size:9pt}",
    "watermark": ".wm{position:fixed;top:40%;left:15%;font-size:80pt;color:#ccc;transform:rotate(-30deg)}",
    "table-borders": "td{border:1px solid #444;padding:2px 4px} table{border-collapse:collapse}",
    "table-no-borders": "td{padding:2px 10px} table{border-collapse:collapse}",
    "table-across-pages": "td{border:1px solid #444;padding:3px 4px} table{border-collapse:collapse}",
    "tables-side-by-side": ".pair{display:flex;gap:1cm} td{border:1px solid #444;padding:2px}",
    "invoice": "td{border-bottom:1px solid #999;padding:3px 8px} table{border-collapse:collapse;width:100%}",
    "slides": "@page{size:A4 landscape;margin:1.5cm} section{break-after:page;font-size:22pt} h2{font-size:32pt}",
    "form-positioned": ".cell{position:absolute;font-size:10pt}",
    "poster-scattered": "@page{size:A3} .cell{position:absolute;width:6cm;font-size:11pt}",
    "chart-labels": "svg{width:17cm;height:22cm}",
    "line-numbers": ".ln{display:inline-block;width:1.2cm;color:#666} .l{white-space:nowrap;font-size:9.5pt}",
    "drop-caps": "p::first-letter{float:left;font-size:3.2em;line-height:.9;padding-right:4px}",
    "letter-spaced": "body{letter-spacing:.25em} h1{letter-spacing:.6em}",
    "newspaper": "body{column-count:4;column-gap:.4cm;font-size:8.5pt} h2{column-span:none;font-size:11pt;border-top:2px solid #000}",
    "monospace": "body{font-family:'DejaVu Sans Mono',monospace;font-size:9pt} p{white-space:pre-wrap}",
}
MIXED = ["10pt serif", "13pt sans-serif", "9pt monospace", "italic 11pt serif", "bold 11pt sans-serif"]


def render(blks, layout, script, producer, rnd, extra_css=""):
    e = html.escape
    lang = {"mixed-bidi": "ar", "ja-vertical": "ja"}.get(script, script)
    rtl = lang in RTL
    css = f"body{{font-family:{FONTS};font-size:11pt}} @page{{margin:2cm}} h1{{font-size:16pt}}"
    css += LAYOUT_CSS.get(layout, "")
    # Korean breaks lines at spaces, not inside a word, so the truth holds each word. WeasyPrint has no
    # word-break:keep-all (Pango breaks between Hangul syllables), so each word gets white-space:nowrap.
    w = (lambda s: re.sub(r"(\S+)", r'<span style="white-space:nowrap">\1</span>', e(s))) if script == "ko" else e
    if script == "ja-vertical":
        css += "html{writing-mode:vertical-rl} body{font-size:12pt}"
    if layout == "monospace":
        css += "body{font-family:'DejaVu Sans Mono','Noto Sans Mono','Noto Sans CJK JP',monospace}"
    body = []
    if layout == "watermark":
        body.append(f"<div class=wm>{WATERMARK}</div>")
    feet = []
    for i, (kind, v) in enumerate(blks):
        if kind == "h":
            body.append(f"<h1>{w(v)}</h1>" if i == 0 else f"<h2>{w(v)}</h2>")
        elif kind == "p":
            style = f' style="font:{MIXED[i % len(MIXED)]}"' if layout == "mixed-fonts" else ""
            body.append(f"<p{style}>{w(v)}</p>")
        elif kind == "foot":
            if producer == "weasyprint":
                body.append(f'<p><span style="float:footnote;font-size:8pt">{w(v)}</span></p>')
            else:
                feet.append(v)
        elif kind == "side":
            body.append(f"<div class=side>{w(v)}</div>")
        elif kind == "math":
            a, sup, b, sub, c = MATH_TAIL
            body.append(f"<p>{w(v)} {a}<sup>{sup}</sup>{b}<sub>{sub}</sub>{c}</p>")
        elif kind == "table":
            rows = "".join("<tr>" + "".join(f"<td>{w(c)}</td>" for c in r) + "</tr>" for r in v)
            body.append(f"<table>{rows}</table>")
        elif kind == "slide":
            items = "".join(f"<li>{w(x)}</li>" for x in v[1])
            body.append(f"<section><h2>{w(v[0])}</h2><ul>{items}</ul></section>")
        elif kind == "lines":
            body += [f"<div class=l><span class=ln>{n + 1}</span>{w(l)}</div>" for n, l in enumerate(v)]
        elif kind == "cell":
            if layout == "chart-labels":
                continue
            k = i - 1
            if layout == "form-positioned":
                top, left = 2 + k * 1.6, 2
            else:  # a grid of 3 columns with a little jitter, so that no two cells overlap
                top, left = 2 + (k // 3) * 7 + rnd.uniform(0, 0.8), 1 + (k % 3) * 8.5 + rnd.uniform(0, 0.8)
            body.append(f'<div class=cell style="top:{top:.1f}cm;left:{left:.1f}cm">{w(v)}</div>')
    if layout == "chart-labels":
        cells = [v for k, v in blks if k == "cell"]
        # In an RTL page an SVG text grows to the left of x: the labels are centred on their bar and the
        # notes start at the right margin, so that no text runs out of the SVG and is clipped.
        # WeasyPrint draws SVG text left to right in any page: there "end" puts the right edge at x.
        lx, anchor, nx = (73, ' text-anchor="middle"', 600) if rtl else (60, "", 40)
        nanchor = ' text-anchor="end"' if rtl and producer == "weasyprint" else ""
        bars = "".join(f'<rect x="{60 + i * 38}" y="{500 - 20 * (i % 7 + 1)}" width="26" height="{20 * (i % 7 + 1)}" fill="#68a"/>'
                       f'<text x="{lx + i * 38}" y="{520 + (i % 2) * 14}" font-size="9"{anchor}>{e(c.split()[0] if c.split() else c[:6])}</text>'
                       for i, c in enumerate(cells))
        notes = "".join(f'<text x="{nx}" y="{560 + 16 * i}" font-size="10"{nanchor}>{e(c[:90])}</text>' for i, c in enumerate(cells))
        body.append(f'<svg viewBox="0 0 640 820" xmlns="http://www.w3.org/2000/svg">{bars}{notes}</svg>')
    if layout == "tables-side-by-side":
        tables = [x for x in body if x.startswith("<table>")]
        body = [x for x in body if not x.startswith("<table>")] + [f"<div class=pair>{''.join(tables)}</div>"]
    if feet:
        body.append("<hr>" + "".join(f'<p style="font-size:8pt">{w(f)}</p>' for f in feet))
    d = ' dir="rtl"' if rtl else ""
    return (f'<!doctype html><html lang="{lang}"{d}><head><meta charset="utf-8"><style>{css}{extra_css}</style>'
            f'</head><body>{"".join(body)}</body></html>')


def chart_truth(blks):
    """The SVG of chart-labels shows the first word of each cell, then each cell cut at 90 chars."""
    cells = [v for k, v in blks if k == "cell"]
    first = [(c.split()[0] if c.split() else c[:6]) for c in cells]
    return "\n".join([blks[0][1]] + first + [c[:90] for c in cells])
