"""Damage types of corpus v2. Each takes a base with a classic cross-reference table (qpdf
--object-streams=disable) and a random source. The truth of a damaged file is the truth of its base:
`kept` measures how much of it an engine still gives."""
import io
import re

import pikepdf


def _flip(b, rate, rnd):
    a = bytearray(b)
    for _ in range(max(1, int(len(a) * rate))):
        a[rnd.randrange(len(a))] = rnd.randrange(256)
    return bytes(a)


def _bad_startxref(b, rnd):
    return re.sub(rb"startxref\s+(\d+)", lambda m: b"startxref\n" + str(int(m.group(1)) + 37).encode(), b)


def _bad_xref_offsets(b, rnd):
    return re.sub(rb"(?m)^(\d{10}) (\d{5}) n", lambda m: f"{int(m.group(1)) + 7:010d} ".encode() + m.group(2) + b" n", b)


def _no_eof(b, rnd):
    i = b.rfind(b"startxref")
    return b[:i] if i > 0 else b


def _bad_length(b, rnd):
    def half(m):
        return b"/Length " + str(max(1, int(m.group(1)) // 2)).encode()
    return re.sub(rb"/Length (\d+)", half, b, count=1 + rnd.randrange(3))


def _bad_flate(b, rnd):
    starts = [m.end() for m in re.finditer(rb"stream\r?\n", b)]
    a = bytearray(b)
    for s in starts[:3]:
        for k in range(8):
            if s + 10 + k < len(a):
                a[s + 10 + k] = rnd.randrange(256)
    return bytes(a)


def _missing_object(b, rnd):
    objs = [m for m in re.finditer(rb"(?m)^(\d+) 0 obj\b", b)]
    content = [m for m in objs if b"stream" in b[m.end():m.end() + 300]]
    pick = rnd.choice(content or objs)
    end = b.find(b"endobj", pick.end())
    return b[:pick.start()] + b" " * (end + 6 - pick.start()) + b[end + 6:]


def _cyclic(b, rnd):
    pdf = pikepdf.open(io.BytesIO(b))
    pages = pdf.Root.Pages
    pages.Kids.append(pages)  # the page tree holds itself
    out = io.BytesIO()
    pdf.save(out, object_stream_mode=pikepdf.ObjectStreamMode.disable)
    return out.getvalue()


DAMAGE = {
    "trunc50": lambda b, r: b[: len(b) // 2],
    "trunc90": lambda b, r: b[: len(b) * 9 // 10],
    "zero-tail": lambda b, r: b[: -min(4096, len(b) // 10)] + bytes(min(4096, len(b) // 10)),
    "flip-0.1pct": lambda b, r: _flip(b, 0.001, r),
    "flip-2pct": lambda b, r: _flip(b, 0.02, r),
    "junk-prefix": lambda b, r: bytes(r.randrange(256) for _ in range(1500)) + b,
    "junk-after-eof": lambda b, r: b + bytes(r.randrange(256) for _ in range(2000)),
    "bad-startxref": _bad_startxref,
    "bad-xref-offsets": _bad_xref_offsets,
    "no-eof": _no_eof,
    "bad-length": _bad_length,
    "bad-flate": _bad_flate,
    "missing-object": _missing_object,
    "cyclic-ref": _cyclic,
}
