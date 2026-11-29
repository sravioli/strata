"""Special values of corpus v2: PDF built with ReportLab at the level of operators, and transforms of
a rendered PDF. Each function documents its truth. A transform keeps the truth of its base unless it
says otherwise."""
import io
import re
import subprocess
import tempfile
from pathlib import Path

import pikepdf
from reportlab.lib.pagesizes import A4
from reportlab.lib.units import cm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfgen import canvas

from render_rl import font

W, H = A4


def _lines(text, fname, size, width):
    out = []
    for para in text.split("\n"):
        line = ""
        for wd in para.split():
            if pdfmetrics.stringWidth((line + " " + wd).strip(), fname, size) > width:
                out.append(line)
                line = wd
            else:
                line = (line + " " + wd).strip()
        if line:
            out.append(line)
    return out


def _pages(c, lines, size, draw):
    """Lays out lines top to bottom, a new page when full. `draw(c, x, y, line)`."""
    y = H - 2.5 * cm
    for line in lines:
        if y < 2.5 * cm:
            c.showPage()
            y = H - 2.5 * cm
        draw(c, 2 * cm, y, line)
        y -= size * 1.35


# ---------- built with ReportLab ----------

def std14(text):
    """Helvetica, not embedded. Truth: text."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    lines = _lines(text, "Helvetica", 11, W - 4 * cm)
    _pages(c, lines, 11, lambda c, x, y, l: (c.setFont("Helvetica", 11), c.drawString(x, y, l)))
    if not lines:
        c.showPage()  # a blank page, the base of the image of ocr-layer
    c.save()
    return buf.getvalue()


def _lit(s):
    b = s.encode("cp1252", "replace")
    return "(" + b.replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)").decode("latin-1") + ")"


def positioned_spaces(text):
    """Helvetica; each space is a TJ offset of -320, with no space glyph. Latin text only.
    Truth: text."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    lines = _lines(text, "Helvetica", 11, W - 4 * cm - 60)

    def draw(c, x, y, line):
        c.setFont("Helvetica", 11)  # registers the font resource on this page
        res = c._doc.getInternalFontName("Helvetica").lstrip("/")
        parts = " -320 ".join(_lit(wd) for wd in line.split(" "))
        c._code.append(f"BT /{res} 11 Tf 1 0 0 1 {x:.2f} {y:.2f} Tm [{parts}] TJ ET")
    _pages(c, lines, 11, draw)
    c.save()
    return buf.getvalue()


def fake_bold(text):
    """Each line drawn twice, 0.3 pt apart. Truth: text, once."""
    return _simple(text, lambda c, x, y, l: (c.drawString(x, y, l), c.drawString(x + 0.3, y, l)))


def overlap(text, stamp):
    """A large stamp drawn over the body. Truth: text and the stamp (unordered)."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    f = font(False)
    lines = _lines(text, f, 11, W - 4 * cm)
    pages = [0]

    def draw(c, x, y, l):
        c.setFont(f, 11)
        c.drawString(x, y, l)
    _pages(c, lines, 11, draw)
    c.setFont(f, 40)
    c.setFillGray(0.6)
    c.drawString(3 * cm, H / 2, stamp)
    c.save()
    return buf.getvalue()


def form_xobject(text):
    """The text of each page is in a Form XObject. Truth: text."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    f = font(False)
    lines = _lines(text, f, 11, W - 4 * cm)
    per = int((H - 5 * cm) // (11 * 1.35))
    for n in range(0, len(lines), per):
        name = f"F{n}"
        c.beginForm(name)
        y = H - 2.5 * cm
        for l in lines[n:n + per]:
            c.setFont(f, 11)
            c.drawString(2 * cm, y, l)
            y -= 11 * 1.35
        c.endForm()
        c.doForm(name)
        c.showPage()
    c.save()
    return buf.getvalue()


def outside_cropbox(text, hidden):
    """Body inside the CropBox, one line of `hidden` below it. Truth: text only."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    f = font(False)
    lines = _lines(text, f, 11, W - 4 * cm)
    per = int((H - 8 * cm) // (11 * 1.35))
    for n in range(0, len(lines), per):
        y = H - 2.5 * cm
        for l in lines[n:n + per]:
            c.setFont(f, 11)
            c.drawString(2 * cm, y, l)
            y -= 11 * 1.35
        c.setFont(f, 9)
        c.drawString(2 * cm, 1.2 * cm, hidden)
        c.showPage()
    c.save()
    pdf = pikepdf.open(io.BytesIO(buf.getvalue()))
    for p in pdf.pages:
        p.obj.CropBox = pikepdf.Array([0, 3 * cm, W, H])
    return _save(pdf)


def acroform(pairs):
    """Labels drawn as text, values in AcroForm text fields with appearance streams.
    Truth: each label and each value."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    f = font(False)
    y = H - 3 * cm
    for i, (label, value) in enumerate(pairs):
        c.setFont(f, 10)
        c.drawString(2 * cm, y, label + ":")
        c.acroForm.textfield(name=f"f{i}", value=value, x=7 * cm, y=y - 4, width=10 * cm, height=16,
                             fontName="Helvetica", fontSize=10, borderWidth=0.5)
        y -= 1.2 * cm
        if y < 3 * cm:
            c.showPage()
            y = H - 3 * cm
    c.save()
    return buf.getvalue()


def ocr_layer(text, image_png):
    """A raster image of a page, with the text in render mode 3 over it. Truth: text."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    lines = _lines(text, "Helvetica", 10, W - 4 * cm)
    per = int((H - 5 * cm) // 13.5)
    from reportlab.lib.utils import ImageReader
    img = ImageReader(io.BytesIO(image_png))
    for n in range(0, len(lines), per):
        c.drawImage(img, 0, 0, W, H)
        t = c.beginText(2 * cm, H - 2.5 * cm)
        t.setTextRenderMode(3)
        t.setFont("Helvetica", 10)
        t.setLeading(13.5)
        for l in lines[n:n + per]:
            t.textLine(l)
        c.drawText(t)
        c.showPage()
    c.save()
    return buf.getvalue()


def actualtext(text):
    """Each line in a TrueType subset with no ToUnicode, inside /Span << /ActualText >>. Only the
    ActualText gives the characters. Truth: text."""
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    f = font(False)
    lines = _lines(text, f, 11, W - 4 * cm)

    def draw(c, x, y, l):
        hexs = "".join(f"{b:02x}" for b in ("﻿" + l).encode("utf-16-be"))
        c._code.append(f"/Span << /ActualText <{hexs}> >> BDC")
        c.setFont(f, 11)
        c.drawString(x, y, l)
        c._code.append("EMC")
    _pages(c, lines, 11, draw)
    c.save()
    return strip_tounicode(buf.getvalue())


def custom_differences(text):
    """Helvetica with a /Differences encoding that moves the letters to other codes; the glyph names
    stay. No ToUnicode. Truth: text."""
    pdf = pikepdf.open(io.BytesIO(std14(text)))
    letters = [chr(c) for c in range(65, 91)] + [chr(c) for c in range(97, 123)]
    # code of letter i -> code of letter (i + 7) mod 52: the byte changes, the glyph name does not.
    move = {ord(a): ord(letters[(i + 7) % len(letters)]) for i, a in enumerate(letters)}
    diffs = []
    for a, code in move.items():
        diffs += [code, pikepdf.Name("/" + chr(a))]
    for page in pdf.pages:
        for _, fnt in page.resources.get("/Font", {}).items():
            fnt.Encoding = pikepdf.Dictionary(Type=pikepdf.Name.Encoding, BaseEncoding=pikepdf.Name.WinAnsiEncoding,
                                              Differences=pikepdf.Array(diffs))
        ops = []
        for operands, op in pikepdf.parse_content_stream(page):
            if str(op) == "Tj":
                operands = [pikepdf.String(bytes(move.get(b, b) for b in bytes(operands[0])))]
            ops.append((operands, op))
        page.obj.Contents = pdf.make_stream(pikepdf.unparse_content_stream(ops))
    return _save(pdf)


def _simple(text, draw_line):
    buf = io.BytesIO()
    c = canvas.Canvas(buf, pagesize=A4)
    f = font(False)
    lines = _lines(text, f, 11, W - 4 * cm)
    _pages(c, lines, 11, lambda c, x, y, l: (c.setFont(f, 11), draw_line(c, x, y, l)))
    c.save()
    return buf.getvalue()


def size_doc(chars_per_page, pages, text_iter, pagesize=A4, fsize=9):
    """Many pages, or very dense pages. Truth: the text drawn."""
    buf = io.BytesIO()
    w, h = pagesize
    c = canvas.Canvas(buf, pagesize=pagesize, pageCompression=1)
    drawn = []
    per_line = int((w - 3 * cm) / (fsize * 0.5))
    rows = int((h - 3 * cm) / (fsize * 1.2))
    for _ in range(pages):
        t = c.beginText(1.5 * cm, h - 1.5 * cm)
        t.setFont("Helvetica", fsize)
        t.setLeading(fsize * 1.2)
        got = 0
        for _ in range(rows):
            if got >= chars_per_page:
                break
            line = next(text_iter)[:per_line]
            t.textLine(line)
            drawn.append(line)
            got += len(line)
        c.drawText(t)
        c.showPage()
    c.save()
    return buf.getvalue(), "\n".join(drawn)


# ---------- transforms ----------

def _save(pdf, **kw):
    out = io.BytesIO()
    pdf.save(out, **kw)
    return out.getvalue()


def strip_tounicode(data):
    """Removes /ToUnicode of each font, also of descendant fonts. Truth: unchanged (the engine must
    guess)."""
    pdf = pikepdf.open(io.BytesIO(data))
    for obj in pdf.objects:
        if isinstance(obj, pikepdf.Dictionary) and obj.get("/Type") == "/Font" and "/ToUnicode" in obj:
            del obj["/ToUnicode"]
    return _save(pdf)


def ocg_off(data, hidden):
    """Adds `hidden` to page 1 inside an optional content group that is off. Truth: unchanged."""
    pdf = pikepdf.open(io.BytesIO(data))
    ocg = pdf.make_indirect(pikepdf.Dictionary(Type=pikepdf.Name.OCG, Name=pikepdf.String("Hidden")))
    pdf.Root.OCProperties = pikepdf.Dictionary(OCGs=[ocg], D=pikepdf.Dictionary(OFF=[ocg], Order=[ocg]))
    page = pdf.pages[0]
    page.obj.Resources.Properties = pikepdf.Dictionary(oc1=ocg)
    fnt = pdf.make_indirect(pikepdf.Dictionary(Type=pikepdf.Name.Font, Subtype=pikepdf.Name.Type1,
                                               BaseFont=pikepdf.Name.Helvetica))
    res = page.obj.Resources
    if "/Font" not in res:
        res.Font = pikepdf.Dictionary()
    res.Font.OCF = fnt
    txt = hidden.encode("latin-1", "replace").replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)")
    page.contents_add(pdf.make_stream(b"/OC /oc1 BDC BT /OCF 10 Tf 72 400 Td (" + txt + b") Tj ET EMC"), prepend=False)
    return _save(pdf)


def rotate_attr(data, every=1):
    """/Rotate 90 on each page (every=1) or on every second page (every=2). Truth: unchanged."""
    pdf = pikepdf.open(io.BytesIO(data))
    for i, p in enumerate(pdf.pages):
        if i % every == 0:
            p.obj.Rotate = 90
    return _save(pdf)


def rotated_matrix(data):
    """The content of each page turned 90 degrees by the matrix, on a page with swapped sides.
    Truth: unchanged."""
    pdf = pikepdf.open(io.BytesIO(data))
    for p in pdf.pages:
        x0, y0, x1, y1 = [float(v) for v in p.mediabox]
        w, h = x1 - x0, y1 - y0
        p.contents_add(pdf.make_stream(f"q 0 1 -1 0 {h:.2f} 0 cm".encode()), prepend=True)
        p.contents_add(pdf.make_stream(b"Q"), prepend=False)
        p.obj.MediaBox = pikepdf.Array([0, 0, h, w])
        if "/CropBox" in p.obj:
            del p.obj["/CropBox"]
    return _save(pdf)


def cropbox_offset(data):
    """A CropBox 1 cm inside the MediaBox; all text stays inside it. Truth: unchanged."""
    pdf = pikepdf.open(io.BytesIO(data))
    for p in pdf.pages:
        x0, y0, x1, y1 = [float(v) for v in p.mediabox]
        p.obj.CropBox = pikepdf.Array([x0 + cm, y0 + cm, x1 - cm, y1 - cm])
    return _save(pdf)


def annotations(data, words):
    """A Text and a FreeText annotation on page 1. Truth: unchanged (annotations are not truth)."""
    pdf = pikepdf.open(io.BytesIO(data))
    page = pdf.pages[0]
    a1 = pikepdf.Dictionary(Type=pikepdf.Name.Annot, Subtype=pikepdf.Name.Text, Rect=[40, 40, 60, 60],
                            Contents=pikepdf.String(words[0]))
    a2 = pikepdf.Dictionary(Type=pikepdf.Name.Annot, Subtype=pikepdf.Name.FreeText, Rect=[300, 40, 560, 70],
                            Contents=pikepdf.String(words[1]), DA=pikepdf.String("/Helv 10 Tf 0 g"))
    page.obj.Annots = pdf.make_indirect(pikepdf.Array([pdf.make_indirect(a1), pdf.make_indirect(a2)]))
    return _save(pdf)


def attachment(data, body):
    """An embedded text file. Truth: unchanged."""
    pdf = pikepdf.open(io.BytesIO(data))
    pdf.attachments["notes.txt"] = pikepdf.AttachedFileSpec(pdf, body.encode(), mime_type="text/plain")
    return _save(pdf)


def javascript(data):
    """An OpenAction with JavaScript. Truth: unchanged."""
    pdf = pikepdf.open(io.BytesIO(data))
    pdf.Root.OpenAction = pikepdf.Dictionary(S=pikepdf.Name.JavaScript, JS=pikepdf.String("app.alert('bench');"))
    return _save(pdf)


def qpdf(data, *args):
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d, "a.pdf"), Path(d, "b.pdf")
        a.write_bytes(data)
        r = subprocess.run(["qpdf", *args, str(a), str(b)], capture_output=True)
        if r.returncode not in (0, 3):  # 3: warnings
            raise RuntimeError(r.stderr.decode()[-300:])
        return b.read_bytes()


def gs(data, *args):
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d, "a.pdf"), Path(d, "b.pdf")
        a.write_bytes(data)
        r = subprocess.run(["gs", "-q", "-dNOPAUSE", "-dBATCH", "-dSAFER", "-sDEVICE=pdfwrite", *args,
                            f"-sOutputFile={b}", str(a)], capture_output=True)
        if r.returncode:
            raise RuntimeError(r.stderr.decode()[-300:])
        return b.read_bytes()


def raster(data, page=1, dpi=100):
    with tempfile.TemporaryDirectory() as d:
        subprocess.run(["gs", "-q", "-dNOPAUSE", "-dBATCH", "-dSAFER", "-sDEVICE=png16m", f"-r{dpi}",
                        f"-dFirstPage={page}", f"-dLastPage={page}", f"-sOutputFile={d}/p.png", "-"],
                       input=data, check=True, capture_output=True)
        return Path(d, "p.png").read_bytes()


def ocr_real(data):
    """Each page rasterised at 200 dpi, then OCRmyPDF with Tesseract. Truth: the sidecar text of
    Tesseract, which is what the text layer holds."""
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        subprocess.run(["gs", "-q", "-dNOPAUSE", "-dBATCH", "-dSAFER", "-sDEVICE=pnggray", "-r200",
                        f"-sOutputFile={d}/p%03d.png", "-"], input=data, check=True, capture_output=True)
        pngs = sorted(str(p) for p in d.glob("p*.png"))
        subprocess.run(["img2pdf", "--output", str(d / "img.pdf"), *pngs], check=True, capture_output=True)
        subprocess.run(["ocrmypdf", "-q", "-l", "eng", "--sidecar", str(d / "side.txt"), "--output-type", "pdf",
                        str(d / "img.pdf"), str(d / "ocr.pdf")], check=True, capture_output=True)
        return (d / "ocr.pdf").read_bytes(), (d / "side.txt").read_text()


ENCRYPTION = {
    "rc4-40": ["--encrypt", "", "owner1", "40", "--"],
    "rc4-128": ["--encrypt", "", "owner1", "128", "--use-aes=n", "--"],
    "aes-128": ["--encrypt", "", "owner1", "128", "--use-aes=y", "--"],
    "aes-256": ["--encrypt", "", "owner1", "256", "--"],
    "user-password": ["--encrypt", "user1", "owner1", "256", "--"],
}


def encrypt(data, kind):
    return qpdf(data, "--allow-weak-crypto", *ENCRYPTION[kind])


def incremental(data, new_text):
    """An incremental update that adds a page with `new_text` at the end. Truth: base + new_text."""
    base = qpdf(data, "--object-streams=disable", "--compress-streams=n")
    pdf = pikepdf.open(io.BytesIO(base))
    root_ref = pdf.Root.objgen
    pages_ref = pdf.Root.Pages.objgen
    kids = " ".join(f"{p.objgen[0]} {p.objgen[1]} R" for p in pdf.pages)
    count = len(pdf.pages)
    size = int(pdf.trailer.Size)
    x0, y0, x1, y1 = [float(v) for v in pdf.pages[0].mediabox]
    startxref = int(re.findall(rb"startxref\s+(\d+)", base)[-1])
    pages_dict = pdf.Root.Pages
    keep = {k: v for k, v in pages_dict.items() if k not in ("/Kids", "/Count")}
    extra = "".join(f" {k} {v.unparse().decode()}" for k, v in keep.items())
    font_n, cont_n, page_n = size, size + 1, size + 2
    txt = new_text.encode("latin-1", "replace").replace(b"\\", b"\\\\").replace(b"(", b"\\(").replace(b")", b"\\)")
    stream = b"BT /F1 11 Tf 72 720 Td (" + txt + b") Tj ET"
    objs = {
        font_n: b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        cont_n: b"<< /Length %d >>\nstream\n" % len(stream) + stream + b"\nendstream",
        page_n: (f"<< /Type /Page /Parent {pages_ref[0]} {pages_ref[1]} R /MediaBox [{x0} {y0} {x1} {y1}] "
                 f"/Resources << /Font << /F1 {font_n} 0 R >> >> /Contents {cont_n} 0 R >>").encode(),
        pages_ref[0]: f"<<{extra} /Kids [{kids} {page_n} 0 R] /Count {count + 1} >>".encode(),
    }
    out = bytearray(base if base.endswith(b"\n") else base + b"\n")
    offsets = {}
    for n in sorted(objs):
        gen = pages_ref[1] if n == pages_ref[0] else 0
        offsets[n] = len(out)
        out += f"{n} {gen} obj\n".encode() + objs[n] + b"\nendobj\n"
    xref = len(out)
    out += b"xref\n"
    for n in sorted(objs):
        gen = pages_ref[1] if n == pages_ref[0] else 0
        out += f"{n} 1\n{offsets[n]:010d} {gen:05d} n \n".encode()
    out += (f"trailer\n<< /Size {size + 3} /Root {root_ref[0]} {root_ref[1]} R /Prev {startxref} >>\n"
            f"startxref\n{xref}\n%%EOF\n").encode()
    return bytes(out)


STRUCTURE = {
    "objstm": lambda d: qpdf(d, "--object-streams=generate"),
    "linearized": lambda d: qpdf(d, "--linearize"),
    "pdf20": lambda d: qpdf(d, "--force-version=2.0"),
    "pdfa": lambda d: gs(d, "-dPDFA=2", "-dPDFACompatibilityPolicy=1", "-sColorConversionStrategy=RGB"),
}
