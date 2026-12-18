"""Unit tests for scripts/hostile-corpus.py: the manifest of tech design 0048, and the cheap
properties of each recipe. No test expands a bomb."""

import importlib.util
import pathlib
import struct
import tempfile
import unittest
import zlib

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "hostile-corpus.py"
spec = importlib.util.spec_from_file_location("hostile_corpus", SCRIPT)
hc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(hc)

ENTRIES = {e["name"]: e for e in hc.load()}


def directory(data):
    """The entries of the central directory: (name, flags, method, compressed size,
    uncompressed size, offset of the local header)."""
    end = data.rindex(b"PK\x05\x06")
    count, size, offset = struct.unpack("<HII", data[end + 10 : end + 20])
    entries, i = [], offset
    for _ in range(count):
        (flags, method), (csize, usize) = struct.unpack("<HH", data[i + 8 : i + 12]), struct.unpack("<II", data[i + 20 : i + 28])
        name_len = struct.unpack("<H", data[i + 28 : i + 30])[0]
        local = struct.unpack("<I", data[i + 42 : i + 46])[0]
        entries.append((data[i + 46 : i + 46 + name_len].decode(), flags, method, csize, usize, local))
        i += 46 + name_len
    return entries


def build(name):
    return hc.build(ENTRIES[name]["recipe"])


class Manifest(unittest.TestCase):
    def test_each_entry_is_complete(self):
        """TC-48-01: each entry has a file, an expected result and the limit or check that stops it."""
        for name, e in ENTRIES.items():
            with self.subTest(name):
                for key in ("tc", "category", "format", "recipe", "content_type", "file_name", "expect", "stops"):
                    self.assertTrue(e.get(key), key)
                self.assertIn(e["category"], hc.CATEGORIES)
                self.assertIn(e["recipe"]["kind"], hc.RECIPES)
                for result in e["expect"]:
                    self.assertIn(result, hc.CLASSES | {"text"})

    def test_no_entry_expects_a_crash(self):
        """TC-48-01: ExtractionCrash is never an expected result."""
        for name, e in ENTRIES.items():
            self.assertNotIn("ExtractionCrash", e["expect"], name)

    def test_each_class_has_an_entry(self):
        """TC-48-01: at least one entry permits each class of 0007 for a reason in the file."""
        permitted = {r for e in ENTRIES.values() for r in e["expect"]}
        self.assertEqual(hc.CLASSES - permitted, set())

    def test_each_test_case_has_an_entry(self):
        self.assertEqual({e["tc"] for e in ENTRIES.values()}, {f"TC-48-{n:02d}" for n in range(2, 11)})

    def test_an_unknown_recipe_is_an_error(self):
        with self.assertRaises(ValueError):
            hc.build({"kind": "nothing"})


class Recipes(unittest.TestCase):
    def test_the_same_bytes_on_each_run(self):
        """The generator gives the same bytes each time (H3)."""
        for name in ("entities.docx", "owner-password.pdf", "password.docx", "shared-data.xlsx"):
            self.assertEqual(build(name), build(name), name)

    def test_a_bomb_with_true_sizes_declares_more_than_500_mb(self):
        """TC-48-02"""
        for office in ("docx", "pptx", "xlsx"):
            data = build(f"bomb-true-sizes.{office}")
            self.assertGreater(sum(e[4] for e in directory(data)), 500 * hc.MB, office)
            self.assertLess(len(data), hc.MB, office)

    def test_entries_share_one_local_header(self):
        """TC-48-03: 1,000 sheet entries point to the same stored data of 1 MB."""
        sheets = [e for e in directory(build("shared-data.xlsx")) if e[0].startswith("xl/worksheets/")]
        self.assertEqual(len(sheets), 1000)
        self.assertEqual({e[5] for e in sheets}.__len__(), 1)
        self.assertEqual({(e[2], e[3], e[4]) for e in sheets}, {(0, hc.MB, hc.MB)})

    def test_false_sizes_are_below_1_kb_in_both_headers(self):
        """TC-48-04: the headers say that each entry is below 1 KB."""
        for office in ("docx", "pptx", "xlsx"):
            data = build(f"false-sizes.{office}")
            for name, _, _, _, usize, local in directory(data):
                self.assertLess(usize, 1024, (office, name))
                self.assertEqual(struct.unpack("<I", data[local + 22 : local + 26])[0], usize, (office, name))
            big = max(directory(data), key=lambda e: e[3])
            self.assertGreater(big[3], 500 * 1024, office)  # 600 MB of data, compressed

    def test_each_entity_part_has_a_dtd(self):
        """TC-48-05"""
        for office in ("docx", "pptx", "xlsx"):
            self.assertIn(b"<!DOCTYPE x [", self.parts(build(f"entities.{office}")), office)

    def parts(self, data):
        out = b""
        for name, _, method, csize, _, local in directory(data):
            name_len, extra = struct.unpack("<HH", data[local + 26 : local + 30])
            start = local + 30 + name_len + extra
            raw = data[start : start + csize]
            out += zlib.decompress(raw, -15) if method == 8 else raw
        return out

    def test_the_encrypted_files(self):
        """TC-48-06: the PDF passwords, the CFB stream and the ZIP flag."""
        owner, user = build("owner-password.pdf"), build("user-password.pdf")
        for pdf in (owner, user):
            self.assertIn(b"/Encrypt", pdf)
            self.assertNotIn(b"Tj", pdf)  # the content stream is encrypted
        o, u, _ = hc.security("", "owner", b"\0" * 16)
        self.assertNotEqual(o, hc.security("user", "owner", b"\0" * 16)[0])
        cfb = build("password.docx")
        self.assertTrue(cfb.startswith(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1"))
        self.assertIn("EncryptedPackage".encode("utf-16-le"), cfb)
        flagged = directory(build("encryption-flag.docx"))
        self.assertEqual([e[1] & 1 for e in flagged if e[0] == "word/document.xml"], [1])

    def test_rc4_of_a_known_vector(self):
        self.assertEqual(hc.rc4(b"Key", b"Plaintext").hex(), "bbf316e8d940af0ad3")

    def test_the_files_of_a_type_that_does_not_agree(self):
        """TC-48-07"""
        self.assertTrue(build("docx-declared-pdf.pdf").startswith(b"PK\x03\x04"))
        self.assertEqual(ENTRIES["docx-declared-pdf.pdf"]["content_type"], "application/pdf")
        self.assertIn(b"\0", build("no-format.bin"))
        polyglot = build("pdf-with-zip.pdf")
        self.assertTrue(polyglot.startswith(b"%PDF-"))
        self.assertTrue(directory(polyglot))

    def test_the_csv_file_is_60_mb_of_text(self):
        """TC-48-08"""
        data = build("large.csv")
        self.assertGreaterEqual(len(data), 60 * hc.MB)
        self.assertNotIn(b"\0", data[:4096])

    def test_the_stream_bomb_expands_to_more_than_1_gb(self):
        """TC-48-09: the size is the run of the recipe, so the test does not inflate the stream."""
        recipe = ENTRIES["stream-bomb.pdf"]["recipe"]
        self.assertGreater(recipe["bomb"], 1024 * hc.MB)
        data = build("stream-bomb.pdf")
        self.assertIn(b"/FlateDecode", data)
        # FlateDecode is zlib data with its header, not the raw DEFLATE of ZIP.
        start = data.index(b"stream\n") + len(b"stream\n")
        self.assertTrue(zlib.decompressobj().decompress(data[start : start + 4096], 64).startswith(b"BT /F1 12 Tf 72 720 Td\n(hostile corpus) Tj 0 -14 Td"))

    def test_the_truncated_and_deep_files(self):
        """TC-48-10"""
        self.assertNotIn(b"PK\x05\x06", build("no-central-directory.docx"))
        self.assertNotIn(b"%%EOF", build("truncated.pdf"))
        self.assertIn(b"[" * 1000, build("nested-arrays.pdf"))
        self.assertIn(b"<w:x>" * 1000, self.parts(build("nested-elements.docx")))

    def test_all_files_together_are_below_100_mb(self):
        with tempfile.TemporaryDirectory() as out:
            hc.main(["--out", out])
            total = sum(p.stat().st_size for p in pathlib.Path(out).iterdir())
            self.assertLess(total, 100 * hc.MB)
            self.assertEqual(len(list(pathlib.Path(out).iterdir())), len(ENTRIES))


if __name__ == "__main__":
    unittest.main()
