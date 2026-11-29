"""Blocks -> PDF with ReportLab (Platypus). DejaVu Sans is embedded as TrueType; Helvetica is one of
the standard 14 fonts and is not embedded."""
import io
from xml.sax.saxutils import escape

from reportlab.lib import colors
from reportlab.lib.pagesizes import A3, A4, landscape
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import cm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import (BaseDocTemplate, Frame, PageBreak, PageTemplate, Paragraph,
                                SimpleDocTemplate, Table, TableStyle)

from model import MATH_TAIL

RL_LAYOUTS = {"1col", "dense-small", "multicolumn-2", "table-borders", "table-no-borders",
              "table-across-pages", "invoice", "slides", "form-positioned", "poster-scattered", "math-super-sub"}
RL_SCRIPTS = {"en", "de", "ru", "el", "vi"}
STD14_SCRIPTS = {"en", "de"}
DEJAVU = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
_registered = False


def font(std14):
    global _registered
    if std14:
        return "Helvetica"
    if not _registered:
        pdfmetrics.registerFont(TTFont("DejaVu", DEJAVU))
        _registered = True
    return "DejaVu"


def render(blks, layout, std14=False):
    f = font(std14)
    size = 7.5 if layout == "dense-small" else 11
    body = ParagraphStyle("b", fontName=f, fontSize=size, leading=size * 1.3, spaceAfter=5)
    head = ParagraphStyle("h", fontName=f, fontSize=16, leading=20, spaceAfter=8)
    buf = io.BytesIO()
    pagesize = landscape(A4) if layout == "slides" else A3 if layout == "poster-scattered" else A4
    if layout in ("form-positioned", "poster-scattered"):
        return _positioned(blks, layout, f, pagesize)
    if layout == "multicolumn-2":
        doc = BaseDocTemplate(buf, pagesize=pagesize, leftMargin=2 * cm, rightMargin=2 * cm, topMargin=2 * cm, bottomMargin=2 * cm)
        w = (doc.width - 0.7 * cm) / 2
        frames = [Frame(doc.leftMargin, doc.bottomMargin, w, doc.height, id="c1"),
                  Frame(doc.leftMargin + w + 0.7 * cm, doc.bottomMargin, w, doc.height, id="c2")]
        doc.addPageTemplates([PageTemplate(frames=frames)])
    else:
        doc = SimpleDocTemplate(buf, pagesize=pagesize, leftMargin=2 * cm, rightMargin=2 * cm, topMargin=2 * cm, bottomMargin=2 * cm)
    story = []
    for kind, v in blks:
        if kind == "h":
            story.append(Paragraph(escape(v), head))
        elif kind == "p":
            story.append(Paragraph(escape(v), body))
        elif kind == "math":
            a, sup, b, sub, c = MATH_TAIL
            story.append(Paragraph(f"{escape(v)} {a}<super>{sup}</super>{b}<sub>{sub}</sub>{c}", body))
        elif kind == "table":
            cell = ParagraphStyle("c", fontName=f, fontSize=9, leading=11)
            t = Table([[Paragraph(escape(c), cell) for c in r] for r in v], repeatRows=0)
            if layout != "table-no-borders":
                t.setStyle(TableStyle([("GRID", (0, 0), (-1, -1), 0.5, colors.grey)]))
            story.append(t)
        elif kind == "slide":
            story += [Paragraph(escape(v[0]), ParagraphStyle("st", fontName=f, fontSize=28, leading=34, spaceAfter=14))]
            story += [Paragraph("• " + escape(x), ParagraphStyle("sb", fontName=f, fontSize=18, leading=24)) for x in v[1]]
            story.append(PageBreak())
    doc.build(story)
    return buf.getvalue()


def _positioned(blks, layout, f, pagesize):
    from reportlab.pdfgen import canvas
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=pagesize)
    w, h = pagesize
    c.setFont(f, 16)
    c.drawString(2 * cm, h - 2 * cm, blks[0][1])
    cells = [v for k, v in blks if k == "cell"]
    for i, v in enumerate(cells):
        if layout == "form-positioned":
            c.setFont(f, 10)
            c.drawString(2 * cm, h - (3.5 + i * 1.4) * cm, v)
        else:
            col, row = i % 3, i // 3
            x, y = (1.5 + col * 9.3) * cm, h - (4 + row * 7) * cm
            t = c.beginText(x, y)
            t.setFont(f, 11)
            words, line = v.split(), ""
            for wd in words:
                if pdfmetrics.stringWidth(line + " " + wd, f, 11) > 8.5 * cm:
                    t.textLine(line)
                    line = wd
                else:
                    line = (line + " " + wd).strip()
            t.textLine(line)
            c.drawText(t)
    c.showPage()
    c.save()
    return buf.getvalue()
