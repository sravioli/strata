#!/usr/bin/env python3
"""Build the hostile files of the corpus of tech design 0048 from their recipes.

Usage: hostile-corpus.py [--manifest PATH] [--out DIR]

The manifest (crates/strata-tests/corpus/manifest.json) gives each entry a recipe. This script
builds each file again on each run, with no random input, so it gives the same bytes each time.
It writes ZIP archives byte by byte, because the recipes need false sizes and shared data that a
correct writer refuses to write. The files are hostile: they stay in target/, which git ignores.
"""

import argparse
import hashlib
import json
import pathlib
import struct
import sys
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "crates/strata-tests/corpus/manifest.json"
OUT = ROOT / "target/hostile-corpus"

CATEGORIES = {
    "zip-bomb-true-sizes",
    "shared-data",
    "false-directory-sizes",
    "xml-entity-expansion",
    "encrypted",
    "type-mismatch",
    "truncated-malformed",
    "compressed-pdf-stream",
    "large-output",
    "deep-nesting",
}
# The classes of 0007 for a reason in the file. ExtractionCrash is never an expected result.
CLASSES = {
    "ExtractionTimeout",
    "ExtractionMemory",
    "ExtractionOutputTooLarge",
    "ArchiveTooLarge",
    "UnsupportedFormat",
    "EncryptedFile",
    "MalformedFile",
}
MB = 1024 * 1024
CHUNK = MB

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
P = "http://schemas.openxmlformats.org/presentationml/2006/main"
A = "http://schemas.openxmlformats.org/drawingml/2006/main"
S = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
REL = "http://schemas.openxmlformats.org/package/2006/relationships"
TYPES = (
    '<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
    '<Default Extension="xml" ContentType="application/xml"/>'
    '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/></Types>'
)
# Nested entities: &e9; expands to 10^9 copies of "lol" when a parser expands entities.
DTD = (
    '<!DOCTYPE x [<!ENTITY e0 "lol">'
    + "".join(f'<!ENTITY e{i} "{f"&e{i - 1};" * 10}">' for i in range(1, 10))
    + "]>"
)


# --- Parts and chunks -----------------------------------------------------------------------


class Part:
    """The data of one entry: a prefix, a run of one byte, and a suffix."""

    def __init__(self, prefix, run=0, suffix="", fill=b" "):
        self.prefix = prefix.encode() if isinstance(prefix, str) else prefix
        self.suffix = suffix.encode() if isinstance(suffix, str) else suffix
        self.run, self.fill = run, fill

    def chunks(self):
        """The prefix, `run` copies of `fill` in blocks of at most CHUNK copies, the suffix."""
        yield self.prefix
        block = self.fill * CHUNK
        left = self.run
        while left > 0:
            n = min(left, CHUNK)
            yield block[: n * len(self.fill)]
            left -= n
        yield self.suffix


def deflate(chunks, wbits=-15):
    """The DEFLATE data of the chunks, their CRC-32 and their size: raw for ZIP (wbits -15), with
    the zlib header for the PDF filter FlateDecode (wbits 15)."""
    comp = zlib.compressobj(9, zlib.DEFLATED, wbits)
    out, crc, size = [], 0, 0
    for c in chunks:
        crc, size = zlib.crc32(c, crc), size + len(c)
        out.append(comp.compress(c))
    out.append(comp.flush())
    return b"".join(out), crc, size


# --- ZIP ------------------------------------------------------------------------------------

DOS_DATE = 0x21  # 1980-01-01, so the bytes do not depend on the time of the run.


def local_header(name, flags, method, crc, csize, usize):
    n = name.encode()
    return struct.pack("<IHHHHHIIIHH", 0x04034B50, 20, flags, method, 0, DOS_DATE, crc, csize, usize, len(n), 0) + n


def central_header(name, flags, method, crc, csize, usize, offset):
    n = name.encode()
    return (
        struct.pack("<IHHHHHHIIIHHHHHII", 0x02014B50, 20, 20, flags, method, 0, DOS_DATE, crc, csize, usize, len(n), 0, 0, 0, 0, 0, offset)
        + n
    )


def end_of_directory(count, size, offset):
    return struct.pack("<IHHHHIIH", 0x06054B50, 0, 0, count, count, size, offset, 0)


def zip_archive(parts, declared=None, flags=None, central=True, base=0):
    """A ZIP archive of (name, Part) items, compressed with DEFLATE, that starts `base` bytes into
    its file. `declared` gives a false
    uncompressed size to the names it holds, in both headers. `flags` gives the general purpose
    flags of a name. With no `central`, the archive has no central directory."""
    declared, flags = declared or {}, flags or {}
    body, directory = bytearray(), bytearray()
    for name, part in parts:
        data, crc, usize = deflate(part.chunks())
        usize = declared.get(name, usize)
        f = flags.get(name, 0)
        offset = len(body)
        body += local_header(name, f, 8, crc, len(data), usize) + data
        directory += central_header(name, f, 8, crc, len(data), usize, base + offset)
    if not central:
        return bytes(body)
    count = len(parts)
    return bytes(body + directory + end_of_directory(count, len(directory), base + len(body)))


def shared_zip(parts, shared_names, data):
    """A ZIP archive of the small (name, Part) items, and one stored entry of `data` that each
    name of `shared_names` points to in the central directory."""
    body, directory = bytearray(), bytearray()
    for name, part in parts:
        comp, crc, usize = deflate(part.chunks())
        offset = len(body)
        body += local_header(name, 0, 8, crc, len(comp), usize) + comp
        directory += central_header(name, 0, 8, crc, len(comp), usize, offset)
    crc, offset = zlib.crc32(data), len(body)
    body += local_header(shared_names[0], 0, 0, crc, len(data), len(data)) + data
    for name in shared_names:
        directory += central_header(name, 0, 0, crc, len(data), len(data), offset)
    count = len(parts) + len(shared_names)
    return bytes(body + directory + end_of_directory(count, len(directory), len(body)))


# --- Office ---------------------------------------------------------------------------------


def paragraph(text):
    return f"<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"


def docx_parts(document):
    styles = f'<w:styles xmlns:w="{W}"><w:style w:type="paragraph" w:styleId="Normal"/></w:styles>'
    return [
        ("[Content_Types].xml", Part(TYPES)),
        ("word/document.xml", document),
        ("word/styles.xml", Part(styles)),
    ]


def docx_document(body_prefix="", run=0, body_suffix="", head=""):
    return Part(f'{head}<w:document xmlns:w="{W}"><w:body>{body_prefix}', run, f"{body_suffix}</w:body></w:document>")


def pptx_parts(presentation=None, slide_text="slide"):
    pres = presentation or Part(
        f'<p:presentation xmlns:p="{P}" xmlns:r="{R}"><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst></p:presentation>'
    )
    return [
        ("[Content_Types].xml", Part(TYPES)),
        ("ppt/presentation.xml", pres),
        (
            "ppt/_rels/presentation.xml.rels",
            Part(f'<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/slide" Target="slides/slide1.xml"/></Relationships>'),
        ),
        (
            "ppt/slides/slide1.xml",
            Part(f'<p:sld xmlns:p="{P}" xmlns:a="{A}"><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>{slide_text}</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>'),
        ),
    ]


def pptx_presentation(run=0, head=""):
    return Part(
        f'{head}<p:presentation xmlns:p="{P}" xmlns:r="{R}"><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst>',
        run,
        "</p:presentation>",
    )


def xlsx_parts(sheet=None, count=1):
    sheets = "".join(f'<sheet name="S{n}" sheetId="{n}" r:id="rId{n}"/>' for n in range(1, count + 1))
    rels = "".join(f'<Relationship Id="rId{n}" Type="{R}/worksheet" Target="worksheets/sheet{n}.xml"/>' for n in range(1, count + 1))
    parts = [
        ("[Content_Types].xml", Part(TYPES)),
        ("xl/workbook.xml", Part(f'<workbook xmlns="{S}" xmlns:r="{R}"><sheets>{sheets}</sheets></workbook>')),
        ("_rels/.rels", Part(f'<Relationships xmlns="{REL}"><Relationship Id="rId1" Type="{R}/officeDocument" Target="xl/workbook.xml"/></Relationships>')),
        ("xl/_rels/workbook.xml.rels", Part(f'<Relationships xmlns="{REL}">{rels}</Relationships>')),
    ]
    if sheet is not None:
        parts.append(("xl/worksheets/sheet1.xml", sheet))
    return parts


def xlsx_sheet(run=0, head="", cell="cell"):
    return Part(
        f'{head}<worksheet xmlns="{S}"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>{cell}</t></is></c></row>',
        run,
        "</sheetData></worksheet>",
    )


# The part of each format that holds the run of a bomb, and its name.
def bomb_parts(office, run):
    if office == "docx":
        return docx_parts(docx_document(paragraph("bomb"), run)), "word/document.xml"
    if office == "pptx":
        return pptx_parts(pptx_presentation(run)), "ppt/presentation.xml"
    return xlsx_parts(xlsx_sheet(run)), "xl/worksheets/sheet1.xml"


def office_bomb(r):
    parts, big = bomb_parts(r["office"], r["expand"])
    declared = {} if r["sizes"] == "true" else {big: r["declared"]}
    return zip_archive(parts, declared=declared)


def shared_data(r):
    names = [f"xl/worksheets/sheet{n}.xml" for n in range(1, r["count"] + 1)]
    return shared_zip(xlsx_parts(count=r["count"]), names, b" " * r["size"])


def entities(r):
    office = r["office"]
    if office == "docx":
        parts = docx_parts(docx_document(paragraph("&e9;"), head=DTD))
    elif office == "pptx":
        parts = pptx_parts(pptx_presentation(head=DTD))
    else:
        parts = xlsx_parts(xlsx_sheet(head=DTD, cell="&e9;"))
    return zip_archive(parts)


def docx(r):
    depth = r.get("depth", 0)
    document = docx_document(paragraph(r["text"]) + "<w:x>" * depth, body_suffix="</w:x>" * depth)
    return zip_archive(
        docx_parts(document),
        flags={"word/document.xml": 1} if r.get("encryption_flag") else None,
        central=not r.get("no_central_directory", False),
    )


# --- CFB ------------------------------------------------------------------------------------


def cfb_entry(name, kind, child=0xFFFFFFFF, right=0xFFFFFFFF):
    """A directory entry of 128 bytes: an empty stream or the root, colored black."""
    encoded = (name + "\0").encode("utf-16-le")
    return (
        encoded.ljust(64, b"\0")
        + struct.pack("<HBB", len(encoded), kind, 1)
        + struct.pack("<III", 0xFFFFFFFF, right, child)
        + b"\0" * 16  # CLSID
        + b"\0" * 4  # state bits
        + b"\0" * 16  # times
        + struct.pack("<IQ", 0xFFFFFFFE, 0)  # start sector (end of chain) and size 0
    )


def cfb(r):
    """A CFB container of version 3 with an empty stream of each name, as Office writes a file
    with a password: the streams `EncryptionInfo` and `EncryptedPackage`."""
    names = r["streams"]
    # The names are a chain of right siblings, in the order of CFB: by length, then by name.
    names = sorted(names, key=lambda n: (len(n), n.upper()))
    entries = cfb_entry("Root Entry", 5, child=1 if names else 0xFFFFFFFF)
    for i, name in enumerate(names):
        last = i == len(names) - 1
        entries += cfb_entry(name, 2, right=0xFFFFFFFF if last else i + 2)
    entries = entries.ljust(512, b"\0")  # unused entries are empty
    header = (
        b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"
        + b"\0" * 16
        + struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6)
        + b"\0" * 6
        + struct.pack("<IIIIIIIII", 0, 1, 1, 0, 4096, 0xFFFFFFFE, 0, 0xFFFFFFFE, 0)
    )
    header += struct.pack("<I", 0) + struct.pack("<I", 0xFFFFFFFF) * 108  # DIFAT: FAT in sector 0
    # FAT: sector 0 is the FAT, sector 1 is the directory.
    fat = struct.pack("<II", 0xFFFFFFFD, 0xFFFFFFFE) + struct.pack("<I", 0xFFFFFFFF) * 126
    return header + fat + entries


# --- PDF ------------------------------------------------------------------------------------

PAD = bytes.fromhex("28BF4E5E4E758A4164004E56FFFA01082E2E00B6D0683E802F0CA9FE6453697A")


def rc4(key, data):
    s = list(range(256))
    j = 0
    for i in range(256):
        j = (j + s[i] + key[i % len(key)]) % 256
        s[i], s[j] = s[j], s[i]
    out, i, j = bytearray(), 0, 0
    for b in data:
        i = (i + 1) % 256
        j = (j + s[i]) % 256
        s[i], s[j] = s[j], s[i]
        out.append(b ^ s[(s[i] + s[j]) % 256])
    return bytes(out)


def security(user, owner, file_id, p=-4):
    """The values of the standard security handler, revision 2 (RC4 of 40 bits): /O, /U and the
    file key (ISO 32000-1, 7.6.3, algorithms 2, 3 and 4). The algorithms need MD5, and the corpus
    wants this weak scheme on purpose, so MD5 is not used for security here."""

    def pad(s):
        return (s.encode() + PAD)[:32]

    o = rc4(hashlib.md5(pad(owner), usedforsecurity=False).digest()[:5], pad(user))
    key = hashlib.md5(pad(user) + o + struct.pack("<i", p) + file_id, usedforsecurity=False).digest()[:5]
    return o, rc4(key, PAD), key


def pdf(r):
    text = r.get("text", "hostile corpus")
    content = f"BT /F1 12 Tf 72 720 Td ({text}) Tj ET\n".encode()
    page_extra = ""
    if r.get("nested_arrays"):
        n = r["nested_arrays"]
        page_extra = " /Deep " + "[" * n + "]" * n
    if r.get("bomb"):
        # Each copy one line lower: a parser that drops text at the place of the same text (PDFBox
        # by default) keeps each copy.
        line = f"({text}) Tj 0 -14 Td\n".encode()
        bomb = Part(b"BT /F1 12 Tf 72 720 Td\n", r["bomb"] // len(line) + 1, b"ET\n", fill=line)
        stream, _, _ = deflate(bomb.chunks(), wbits=15)
        stream_dict = f"/Length {len(stream)} /Filter /FlateDecode"
    else:
        stream, stream_dict = content, f"/Length {len(content)}"
    file_id = hashlib.md5(json.dumps(r, sort_keys=True).encode(), usedforsecurity=False).digest()
    encrypt = None
    if "owner_password" in r:
        o, u, key = security(r.get("user_password", ""), r["owner_password"], file_id)
        stream = rc4(hashlib.md5(key + struct.pack("<I", 4)[:3] + b"\0\0", usedforsecurity=False).digest()[:10], stream)
        encrypt = f"<< /Filter /Standard /V 1 /R 2 /O <{o.hex()}> /U <{u.hex()}> /P -4 >>"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >>{page_extra} >>".encode(),
        f"<< {stream_dict} >>\nstream\n".encode() + stream + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    ]
    if encrypt:
        objects.append(encrypt.encode())
    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for i, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += f"{i} 0 obj\n".encode() + body + b"\nendobj\n"
    xref = len(out)
    out += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    out += b"".join(f"{o:010d} 00000 n \n".encode() for o in offsets)
    trailer = f"<< /Size {len(objects) + 1} /Root 1 0 R /ID [<{file_id.hex()}> <{file_id.hex()}>]"
    if encrypt:
        trailer += f" /Encrypt {len(objects)} 0 R"
    out += f"trailer\n{trailer} >>\nstartxref\n{xref}\n%%EOF\n".encode()
    if r.get("truncate"):
        out = out[: len(out) // 2]
    if r.get("append_zip"):
        out += zip_archive(docx_parts(docx_document(paragraph("zip text"))), base=len(out))
    return bytes(out)


# --- Other ----------------------------------------------------------------------------------


def unknown(r):
    """Bytes of no supported format: they hold a NUL, so they are not text."""
    return b"\x00\x01\x02\x03 bytes of no supported format \xff\xfe" * 64


def csv(r):
    row = b"alpha,bravo,charlie,delta,echo,foxtrot\n"
    return row * (r["size"] // len(row) + 1)


RECIPES = {
    "office-bomb": office_bomb,
    "shared-data": shared_data,
    "entities": entities,
    "docx": docx,
    "cfb": cfb,
    "pdf": pdf,
    "unknown": unknown,
    "csv": csv,
}


def build(recipe):
    kind = recipe.get("kind")
    if kind not in RECIPES:
        raise ValueError(f"unknown recipe {kind!r}")
    return RECIPES[kind](recipe)


def load(path=MANIFEST):
    return json.loads(pathlib.Path(path).read_text())["entries"]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--manifest", default=MANIFEST)
    parser.add_argument("--out", default=OUT)
    args = parser.parse_args(argv)
    out = pathlib.Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    total = 0
    for entry in load(args.manifest):
        data = build(entry["recipe"])
        (out / entry["name"]).write_bytes(data)
        total += len(data)
    print(f"{len(load(args.manifest))} files, {total / MB:.1f} MB, in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
