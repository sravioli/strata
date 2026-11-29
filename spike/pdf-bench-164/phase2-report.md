# Phase 2 and 3 of #164: results

The seven engines ran a corpus of 6,015 generated files in nsjail, with the limits and relaxations of `deviations.md`. `score.py` and `report.py` apply `rules.md` as the owner accepted it on 2026-11-29. The full tables follow this summary.

## Result

`quality` counts each quality file. The quarantine is held aside for a person to examine, not dropped: no file in it has a truth error. The full tables also give `quality` with the quarantine left out. The order of the engines is the same.

| Engine | Failure rate | Quality (aggregated) | Median kept (damaged) | Median ms_page (serial) | Median peak MB |
|---|---|---|---|---|---|
| mupdf | 1.06 % | **0.834** | 0.368 | 14.3 | 2.8 |
| pdfbox | 0.57 % | 0.814 | **0.500** | 141.2 | 87.4 |
| pdfium | 0.13 % | 0.808 | 0.010 | **13.8** | 2.0 |
| xpdf | 0.07 % | 0.803 | 0.152 | 15.0 | 2.6 |
| pdf_oxide | 0.58 % | 0.794 | 0.418 | 15.5 | 3.3 |
| poppler | **0.03 %** | 0.778 | 0.110 | 15.6 | 3.7 |
| pdfjs | 0.10 % | 0.758 | 0.050 | 81.8 | 53.3 |

- By the scores: `accurate` MuPDF, `fast` PDFium, `robust` PDFBox (of Poppler, PDFium and MuPDF, MuPDF). The owner's decisions are below.
- Each engine is within 2 points of the lowest failure rate (Poppler), and no confidence interval includes the limit. The default is the highest quality of these: MuPDF.
- Values not used (fewer than 100 files): the five `size` values (`huge-page` 8, `large-images` 8, `many-pages-1000` 8, `many-pages-5000` 4, `near-output-limit` 3). The rules report `size` and do not gate it.

## Decisions of the owner (2026-11-29)

The results raised four questions. The owner decided each one:

1. `robust` goes to PDFBox, which is not Poppler, PDFium or MuPDF, so it needed a new decision. **Decided: PDFBox is `robust`.**
2. Without PDFBox, MuPDF would win `accurate` and `robust`. **Decided: MuPDF is `accurate`** (and, with PDFBox `robust`, no engine wins two names).
3. The quarantine: 161 quality files have each engine below 0.5. A rule sorted them into the causes below, and one example of each was checked by hand. **Decided: the owner examined the examples, and each page shows the text of its truth. The causes stand, and the files stay in `quality`.**
4. The corpus has 6,015 files, not about 4,000. The minimum of 100 files for each value sets the size. No rule changed. **Decided: accepted.**

So the names are: `accurate` MuPDF, `fast` PDFium, `robust` PDFBox. The default is MuPDF.

## Findings

- MuPDF and xpdf read the file from a read-only bind mount, not from a pipe (phase 1). If MuPDF takes a name, the worker needs this mount. This changes 0007 and design 0161.
- pdf_oxide stops with SIGSEGV on each file with a cyclic reference (33 of 33). The other engines read them.
- Almost all other failures are files with no ToUnicode, where the engine gives no letter: MuPDF 62, PDFBox 32, PDFium 7, pdf.js 6, xpdf 4, Poppler 2, pdf_oxide 2. No run stopped on time, memory or output size.
- PDFBox and pdf.js are about 6 to 10 times slower for each page and use about 20 to 30 times more memory, mostly the start of the JVM and of Node.

## The corpus

- Truth check: each producer scores about 1.0 on its control files (one column, en or de, each other value at its default) with each engine.
- The pilot found truth errors from the generator. They were fixed from the source before the full run: Korean spacing in XeTeX and LuaTeX, Korean line breaks in WeasyPrint, lost glyphs in TeX fonts, and the header and footer in fonts with no Latin glyphs.
- The quarantine of the full run found two more truth errors, after scores existed. Both were fixed from the source, never from engine output: RTL chart labels that Chromium clipped at the edge of the SVG, and RTL chart labels that WeasyPrint draws mirrored. The fix rebuilt the 36 RTL `chart-labels` files, and 26 of them moved from WeasyPrint to Chromium (the producer counts changed for these 26 rows, and each value still has at least 100 files). Their runs, twins and serial times were done again.
- 170 TeX files lost rare characters that their font has no glyph for (mostly ASCII punctuation in Noto Sans Arabic, and foreign words in other scripts). The page does not show them, so they are not in the truth. Each manifest row records them in `lost`.
- Limits: Hebrew and Arabic `monospace` in TeX use the normal font (no font here has monospace Hebrew). AcroForm values are Latin-1 only (ReportLab). The source text of English, German and Lao is used more than once.
- Not produced: XFA, certificate encryption, hybrid-reference files, and Microsoft Office, Google Docs, macOS Quartz and InDesign as producers.

## How to run it again

```sh
python3 -I fetch_texts.py corpus/src                      # Wikipedia texts, about 40 articles a language
podman build -t strata-pdf-corpus2 -f gen/Containerfile gen/
podman run --rm --network=none --pids-limit=-1 -v "$PWD":/w:Z -w /w/gen strata-pdf-corpus2 \
  python3 build.py plan /w/corpus/src /w/corpus/full      # then: build, gate
../../scripts/in-cgroup.sh .bench/venv/bin/python -I phase2.py corpus/full out/full
../../scripts/in-cgroup.sh .bench/venv/bin/python -I phase2.py corpus/full out/full-twins --twins
../../scripts/in-cgroup.sh .bench/venv/bin/python -I phase2.py corpus/full out/full-serial --serial 300
.bench/venv/bin/python -I report.py corpus/full out/full --twins out/full-twins --serial out/full-serial
```

The serial run must run alone on the machine.

## Quarantine causes

A rule sorted each file by its values. One example of each cause was checked by hand, and the owner examined them on 2026-11-29: each page shows the text of its truth, so no cause is an error in the truth.

| Cause | Files | Ids |
|---|---|---|
| no ToUnicode (the value under test) | 60 | 00021, 00053, 00057, 00112, 00138, 00176, 00181, 00210, 00241, 00324, 00352, 00363, 00454, 00461, 00468, 00481, 00539, 00568, 00609, 00747, 00764, 00783, 00856, 00874, 00890, 00998, 01067, 01120, 01159, 01321, 01354, 01401, 01420, 01459, 01465, 01480, 01554, 01577, 01595, 01601, 01621, 01766, 01800, 01894, 01946, 01956, 01968, 02012, 02075, 02114, 02164, 02191, 02227, 02373, 02418, 02510, 02590, 02601, 02703, 02760 |
| complex shaping: weasyprint maps glyph clusters of bn to the wrong text | 35 | 00000, 00069, 00114, 00184, 00200, 00224, 00303, 00338, 00455, 00491, 00545, 00644, 00676, 00834, 00931, 00987, 01078, 01290, 01394, 01442, 01552, 01634, 01671, 01776, 01796, 01865, 01889, 01961, 02025, 02085, 02115, 02153, 02264, 02525, 02610 |
| Ghostscript rewrite drops the ToUnicode of the font of the script | 20 | 00042, 00253, 00297, 00331, 00343, 00642, 00727, 00898, 00928, 01016, 01163, 01347, 01388, 01504, 01609, 01953, 01966, 02019, 02408, 02783 |
| complex shaping: weasyprint maps glyph clusters of ta to the wrong text | 20 | 00623, 00804, 00860, 00868, 00953, 00990, 01019, 01087, 01115, 01131, 01233, 01281, 01350, 01397, 01703, 02233, 02266, 02396, 02473, 02727 |
| complex shaping: xetex maps glyph clusters of ta to the wrong text | 7 | 00312, 00328, 00554, 00971, 01026, 02443, 02513 |
| complex shaping: xetex maps glyph clusters of bn to the wrong text | 6 | 01175, 01308, 01586, 01638, 02333, 02677 |
| LuaTeX writes RTL table cells in visual order | 4 | 00613, 01119, 02653, 02742 |
| complex shaping: typst maps glyph clusters of bn to the wrong text | 3 | 00279, 00650, 00759 |
| complex shaping: weasyprint maps glyph clusters of hi to the wrong text | 2 | 00362, 01061 |
| complex shaping: typst maps glyph clusters of ta to the wrong text | 2 | 00812, 00912 |
| complex shaping: typst maps glyph clusters of hi to the wrong text | 2 | 01226, 01781 |

## Full tables

6015 files in the corpus, 42105 runs, minimum 100 files a value.

- 48 control files (plain, one column, en or de).
- 170 files lost glyphs in TeX (the font has no glyph, so the page does not show the character); these characters are not in their truth. By script: ar 89, bn 13, el 2, he 1, hi 18, ja 7, ko 6, ru 4, ta 22, vi 6, zh 2.

### Truth check

161 quality files where each engine has `quality` below 0.5:

- 00000: producer=weasyprint, layout=sidebar, script=bn, structure=tagged (best 0.22)
- 00021: producer=typst, layout=invoice, script=de, fonts=no-tounicode (best 0.16)
- 00042: producer=ghostscript, layout=poster-scattered, script=mixed-bidi, structure=native-objstm (best 0.11)
- 00053: producer=libreoffice, layout=math-super-sub, script=zh, fonts=no-tounicode (best 0.02)
- 00057: producer=luatex, layout=justified-hyphens, script=he, fonts=no-tounicode, structure=native-objstm (best 0.43)
- 00069: producer=weasyprint, layout=newspaper, script=bn, structure=native-objstm (best 0.15)
- 00112: producer=typst, layout=header-footer, script=ta, fonts=no-tounicode (best 0.01)
- 00114: producer=weasyprint, layout=tables-side-by-side, script=bn, fonts=soft-hyphen, structure=native-objstm (best 0.37)
- 00138: producer=weasyprint, layout=newspaper, script=ta, fonts=no-tounicode, structure=native-objstm (best 0.04)
- 00176: producer=weasyprint, layout=form-positioned, script=bn, fonts=no-tounicode, structure=native-objstm (best 0.23)
- 00181: producer=libreoffice, layout=dense-small, script=mixed-bidi, fonts=no-tounicode (best 0.17)
- 00184: producer=weasyprint, layout=sidebar, script=bn, structure=native-objstm (best 0.13)
- 00200: producer=weasyprint, layout=watermark, script=bn, geometry=rotated-matrix, structure=native-objstm (best 0.18)
- 00210: producer=xetex, layout=header-footer, script=ar, fonts=no-tounicode, structure=native-objstm (best 0.00)
- 00224: producer=weasyprint, layout=form-positioned, script=bn, structure=objstm (best 0.48)
- 00241: producer=weasyprint, layout=watermark, script=bn, fonts=no-tounicode, structure=native-objstm (best 0.30)
- 00253: producer=ghostscript, layout=multicolumn-3plus, script=ta, structure=native-objstm (best 0.47)
- 00279: producer=typst, layout=multicolumn-3plus, script=bn, encryption=rc4-40 (best 0.45)
- 00297: producer=ghostscript, layout=tables-side-by-side, script=hi, structure=native-objstm (best 0.12)
- 00303: producer=weasyprint, layout=chart-labels, script=bn, structure=linearized (best 0.13)
- 00312: producer=xetex, layout=footnotes, script=ta, structure=linearized (best 0.42)
- 00324: producer=xetex, layout=justified-hyphens, script=zh, fonts=no-tounicode, structure=native-objstm (best 0.00)
- 00328: producer=xetex, layout=header-footer, script=ta, hidden=ocg-off, structure=native-objstm (best 0.42)
- 00331: producer=ghostscript, layout=table-borders, script=ar, structure=native-objstm (best 0.36)
- 00338: producer=weasyprint, layout=newspaper, script=bn, fonts=soft-hyphen, structure=native-objstm (best 0.31)
- 00343: producer=ghostscript, layout=table-across-pages, script=hi, structure=native-objstm (best 0.37)
- 00352: producer=typst, layout=mixed-fonts, script=th, fonts=no-tounicode (best 0.04)
- 00362: producer=weasyprint, layout=chart-labels, script=hi, fonts=soft-hyphen, structure=native-objstm (best 0.23)
- 00363: producer=xetex, layout=1col, script=ja, fonts=no-tounicode, structure=native-objstm (best 0.01)
- 00454: producer=xetex, layout=table-across-pages, script=ko, fonts=no-tounicode, structure=native-objstm (best 0.23)
- 00455: producer=weasyprint, layout=tables-side-by-side, script=bn, structure=native-objstm, encryption=aes-128 (best 0.21)
- 00461: producer=chromium, layout=chart-labels, script=ta, fonts=no-tounicode (best 0.10)
- 00468: producer=typst, layout=header-footer, script=hi, fonts=no-tounicode (best 0.01)
- 00481: producer=typst, layout=table-no-borders, script=bn, fonts=no-tounicode (best 0.14)
- 00491: producer=weasyprint, layout=watermark, script=bn, structure=native-objstm (best 0.34)
- 00539: producer=xetex, layout=footnotes, script=el, fonts=no-tounicode, structure=native-objstm (best 0.00)
- 00545: producer=weasyprint, layout=poster-scattered, script=bn, structure=pdfa (best 0.05)
- 00554: producer=xetex, layout=footnotes, script=ta, interactive=attachment, structure=native-objstm (best 0.38)
- 00568: producer=weasyprint, layout=form-positioned, script=ta, fonts=no-tounicode, structure=native-objstm (best 0.00)
- 00609: producer=typst, layout=multicolumn-3plus, script=mixed-bidi, fonts=no-tounicode (best 0.17)
- 00613: producer=luatex, layout=table-no-borders, script=he, structure=native-objstm, encryption=aes-256 (best 0.37)
- 00623: producer=weasyprint, layout=line-numbers, script=ta, geometry=rotate-attr, structure=native-objstm (best 0.48)
- 00642: producer=ghostscript, layout=chart-labels, script=hi, structure=native-objstm (best 0.08)
- 00644: producer=weasyprint, layout=line-numbers, script=bn, structure=incremental (best 0.28)
- 00650: producer=typst, layout=header-footer, script=bn, hidden=ocg-off (best 0.14)
- 00676: producer=weasyprint, layout=newspaper, script=bn, structure=native-objstm, encryption=rc4-128 (best 0.26)
- 00727: producer=ghostscript, layout=table-across-pages, script=bn, structure=native-objstm (best 0.37)
- 00747: producer=typst, layout=slides, script=ar, fonts=no-tounicode (best 0.18)
- 00759: producer=typst, layout=header-footer, script=bn, structure=pdf20 (best 0.12)
- 00764: producer=weasyprint, layout=letter-spaced, script=ja, fonts=no-tounicode, structure=native-objstm (best 0.48)
- 00783: producer=luatex, layout=dense-small, script=zh, fonts=no-tounicode, structure=native-objstm (best 0.07)
- 00804: producer=weasyprint, layout=watermark, script=ta, fonts=soft-hyphen, structure=native-objstm (best 0.39)
- 00812: producer=typst, layout=header-footer, script=ta, interactive=javascript (best 0.16)
- 00834: producer=weasyprint, layout=form-positioned, script=bn, structure=pdf20 (best 0.33)
- 00856: producer=libreoffice, layout=mixed-fonts, script=mixed-bidi, fonts=no-tounicode (best 0.17)
- 00860: producer=weasyprint, layout=chart-labels, script=ta, structure=native-objstm, encryption=rc4-40 (best 0.04)
- 00868: producer=weasyprint, layout=sidebar, script=ta, fonts=soft-hyphen, structure=native-objstm (best 0.26)
- 00874: producer=libreoffice, layout=table-no-borders, script=zh, fonts=no-tounicode (best 0.05)
- 00890: producer=xetex, layout=dense-small, script=ko, fonts=no-tounicode, structure=native-objstm (best 0.19)
- 00898: producer=ghostscript, layout=drop-caps, script=lo, structure=native-objstm (best 0.17)
- 00912: producer=typst, layout=header-footer, script=ta, structure=pdfa (best 0.06)
- 00928: producer=ghostscript, layout=tables-side-by-side, script=ta, structure=native-objstm (best 0.01)
- 00931: producer=weasyprint, layout=newspaper, script=bn, structure=incremental (best 0.32)
- 00953: producer=weasyprint, layout=watermark, script=ta, fonts=soft-hyphen, structure=native-objstm (best 0.34)
- 00971: producer=xetex, layout=header-footer, script=ta, hidden=ocg-off, structure=native-objstm (best 0.41)
- 00987: producer=weasyprint, layout=chart-labels, script=bn, structure=incremental (best 0.18)
- 00990: producer=weasyprint, layout=newspaper, script=ta, structure=objstm (best 0.39)
- 00998: producer=chromium, layout=line-numbers, script=ko, fonts=no-tounicode (best 0.07)
- 01016: producer=ghostscript, layout=justified-hyphens, script=hi, structure=native-objstm (best 0.44)
- 01019: producer=weasyprint, layout=line-numbers, script=ta, hidden=white-text, structure=native-objstm (best 0.49)
- 01026: producer=xetex, layout=footnotes, script=ta, structure=pdfa (best 0.10)
- 01061: producer=weasyprint, layout=chart-labels, script=hi, hidden=white-text, structure=native-objstm (best 0.17)
- 01067: producer=typst, layout=dense-small, script=ar, fonts=no-tounicode (best 0.17)
- 01078: producer=weasyprint, layout=tables-side-by-side, script=bn, interactive=attachment, structure=native-objstm (best 0.16)
- 01087: producer=weasyprint, layout=form-positioned, script=ta, geometry=cropbox-offset, structure=native-objstm (best 0.25)
- 01115: producer=weasyprint, layout=sidebar, script=ta, structure=native-objstm (best 0.42)
- 01119: producer=luatex, layout=table-no-borders, script=ar, structure=objstm (best 0.35)
- 01120: producer=weasyprint, layout=poster-scattered, script=ko, fonts=no-tounicode, structure=native-objstm (best 0.19)
- 01131: producer=weasyprint, layout=chart-labels, script=ta, hidden=white-text, structure=native-objstm (best 0.10)
- 01159: producer=libreoffice, layout=table-borders, script=lo, fonts=no-tounicode (best 0.44)
- 01163: producer=ghostscript, layout=tables-side-by-side, script=ta, structure=native-objstm (best 0.11)
- 01175: producer=xetex, layout=footnotes, script=bn, structure=objstm (best 0.27)
- 01226: producer=typst, layout=table-no-borders, script=hi, structure=pdfa (best 0.40)
- 01233: producer=weasyprint, layout=tables-side-by-side, script=ta, hidden=white-text, structure=native-objstm (best 0.48)
- 01281: producer=weasyprint, layout=chart-labels, script=ta, geometry=cropbox-offset, structure=native-objstm (best 0.13)
- 01290: producer=weasyprint, layout=sidebar, script=bn, hidden=white-text, structure=native-objstm (best 0.27)
- 01308: producer=xetex, layout=footnotes, script=bn, interactive=javascript, structure=native-objstm (best 0.28)
- 01321: producer=typst, layout=header-footer, script=mixed-bidi, fonts=no-tounicode (best 0.01)
- 01347: producer=ghostscript, layout=poster-scattered, script=hi, structure=native-objstm (best 0.13)
- 01350: producer=weasyprint, layout=newspaper, script=ta, interactive=javascript, structure=native-objstm (best 0.47)
- 01354: producer=xetex, layout=header-footer, script=ru, fonts=no-tounicode, structure=native-objstm (best 0.00)
- 01388: producer=ghostscript, layout=chart-labels, script=hi, structure=native-objstm (best 0.11)
- 01394: producer=weasyprint, layout=form-positioned, script=bn, geometry=rotated-matrix, structure=native-objstm (best 0.38)
- 01397: producer=weasyprint, layout=tables-side-by-side, script=ta, geometry=rotated-matrix, structure=native-objstm (best 0.46)
- 01401: producer=libreoffice, layout=dense-small, script=lo, fonts=no-tounicode (best 0.47)
- 01420: producer=weasyprint, layout=letter-spaced, script=km, fonts=no-tounicode, structure=native-objstm (best 0.49)
- 01442: producer=weasyprint, layout=form-positioned, script=bn, hidden=white-text, structure=native-objstm (best 0.22)
- 01459: producer=typst, layout=table-no-borders, script=bn, fonts=no-tounicode (best 0.14)
- 01465: producer=xetex, layout=mixed-fonts, script=hi, fonts=no-tounicode, structure=native-objstm (best 0.19)
- 01480: producer=xetex, layout=table-across-pages, script=ta, fonts=no-tounicode, structure=native-objstm (best 0.11)
- 01504: producer=ghostscript, layout=monospace, script=ta, structure=native-objstm (best 0.50)
- 01552: producer=weasyprint, layout=form-positioned, script=bn, hidden=white-text, structure=native-objstm (best 0.20)
- 01554: producer=typst, layout=invoice, script=ta, fonts=no-tounicode (best 0.12)
- 01577: producer=typst, layout=table-across-pages, script=mixed-bidi, fonts=no-tounicode (best 0.17)
- 01586: producer=xetex, layout=header-footer, script=bn, geometry=cropbox-offset, structure=native-objstm (best 0.22)
- 01595: producer=typst, layout=dense-small, script=mixed-bidi, fonts=no-tounicode (best 0.17)
- 01601: producer=libreoffice, layout=invoice, script=km, fonts=no-tounicode (best 0.41)
- 01609: producer=ghostscript, layout=table-across-pages, script=ta, structure=native-objstm (best 0.32)
- 01621: producer=typst, layout=justified-hyphens, script=ja, fonts=no-tounicode (best 0.01)
- 01634: producer=weasyprint, layout=chart-labels, script=bn, fonts=soft-hyphen, structure=native-objstm (best 0.12)
- 01638: producer=xetex, layout=header-footer, script=bn, structure=objstm (best 0.23)
- 01671: producer=weasyprint, layout=watermark, script=bn, structure=native-objstm (best 0.19)
- 01703: producer=weasyprint, layout=watermark, script=ta, structure=tagged (best 0.40)
- 01766: producer=xetex, layout=table-borders, script=ja, fonts=no-tounicode, structure=native-objstm (best 0.06)
- 01776: producer=weasyprint, layout=chart-labels, script=bn, structure=objstm (best 0.25)
- 01781: producer=typst, layout=header-footer, script=hi, structure=pdfa (best 0.07)
- 01796: producer=weasyprint, layout=tables-side-by-side, script=bn, structure=native-objstm, encryption=rc4-40 (best 0.30)
- 01800: producer=luatex, layout=monospace, script=ja, fonts=no-tounicode, structure=native-objstm (best 0.02)
- 01865: producer=weasyprint, layout=watermark, script=bn, structure=native-objstm, encryption=rc4-40 (best 0.30)
- 01889: producer=weasyprint, layout=poster-scattered, script=bn, structure=pdf20 (best 0.25)
- 01894: producer=xetex, layout=multicolumn-3plus, script=ar, fonts=no-tounicode, structure=native-objstm (best 0.11)
- 01946: producer=luatex, layout=footnotes, script=ar, fonts=no-tounicode, structure=native-objstm (best 0.03)
- 01953: producer=ghostscript, layout=justified-hyphens, script=km, structure=native-objstm (best 0.04)
- 01956: producer=xetex, layout=1col, script=bn, fonts=no-tounicode, structure=native-objstm (best 0.14)
- 01961: producer=weasyprint, layout=sidebar, script=bn, structure=linearized (best 0.12)
- 01966: producer=ghostscript, layout=drop-caps, script=ta, structure=native-objstm (best 0.46)
- 01968: producer=typst, layout=slides, script=ko, fonts=no-tounicode (best 0.22)
- 02012: producer=luatex, layout=multicolumn-3plus, script=ko, fonts=no-tounicode, structure=native-objstm (best 0.22)
- 02019: producer=ghostscript, layout=header-footer, script=hi, structure=native-objstm (best 0.08)
- 02025: producer=weasyprint, layout=line-numbers, script=bn, fonts=soft-hyphen, structure=native-objstm (best 0.39)
- 02075: producer=luatex, layout=drop-caps, script=zh, fonts=no-tounicode, structure=native-objstm (best 0.06)
- 02085: producer=weasyprint, layout=watermark, script=bn, interactive=attachment, structure=native-objstm (best 0.27)
- 02114: producer=xetex, layout=table-borders, script=ko, fonts=no-tounicode, structure=native-objstm (best 0.23)
- 02115: producer=weasyprint, layout=line-numbers, script=bn, fonts=soft-hyphen, structure=native-objstm (best 0.42)
- 02153: producer=weasyprint, layout=sidebar, script=bn, hidden=ocg-off, structure=native-objstm (best 0.22)
- 02164: producer=chromium, layout=dense-small, script=ja-vertical, fonts=no-tounicode (best 0.12)
- 02191: producer=xetex, layout=footnotes, script=bn, fonts=no-tounicode, structure=native-objstm (best 0.01)
- 02227: producer=xetex, layout=footnotes, script=ru, fonts=no-tounicode, structure=native-objstm (best 0.00)
- 02233: producer=weasyprint, layout=watermark, script=ta, hidden=white-text, structure=native-objstm (best 0.37)
- 02264: producer=weasyprint, layout=poster-scattered, script=bn, hidden=white-text, structure=native-objstm (best 0.33)
- 02266: producer=weasyprint, layout=chart-labels, script=ta, geometry=mixed-orientation, structure=native-objstm (best 0.13)
- 02333: producer=xetex, layout=header-footer, script=bn, structure=native-objstm, encryption=rc4-128 (best 0.44)
- 02373: producer=luatex, layout=multicolumn-3plus, script=ja, fonts=no-tounicode, structure=native-objstm (best 0.04)
- 02396: producer=weasyprint, layout=chart-labels, script=ta, structure=incremental (best 0.26)
- 02408: producer=ghostscript, layout=header-footer, script=bn, structure=native-objstm (best 0.27)
- 02418: producer=libreoffice, layout=table-borders, script=mixed-bidi, fonts=no-tounicode (best 0.16)
- 02443: producer=xetex, layout=header-footer, script=ta, structure=native-objstm, encryption=aes-128 (best 0.45)
- 02473: producer=weasyprint, layout=chart-labels, script=ta, structure=native-objstm, encryption=rc4-40 (best 0.10)
- 02510: producer=xetex, layout=multicolumn-3plus, script=ar, fonts=no-tounicode, structure=native-objstm (best 0.11)
- 02513: producer=xetex, layout=header-footer, script=ta, structure=native-objstm, encryption=aes-256 (best 0.47)
- 02525: producer=weasyprint, layout=tables-side-by-side, script=bn, geometry=rotated-matrix, structure=native-objstm (best 0.24)
- 02590: producer=chromium, layout=chart-labels, script=ta, fonts=no-tounicode (best 0.18)
- 02601: producer=typst, layout=slides, script=ja, fonts=no-tounicode (best 0.04)
- 02610: producer=weasyprint, layout=chart-labels, script=bn, structure=tagged (best 0.20)
- 02653: producer=luatex, layout=table-borders, script=he, structure=incremental (best 0.43)
- 02677: producer=xetex, layout=header-footer, script=bn, structure=native-objstm, encryption=aes-256 (best 0.24)
- 02703: producer=libreoffice, layout=monospace, script=ta, fonts=no-tounicode (best 0.42)
- 02727: producer=weasyprint, layout=line-numbers, script=ta, fonts=soft-hyphen, structure=native-objstm (best 0.38)
- 02742: producer=luatex, layout=table-borders, script=ar, interactive=attachment, structure=native-objstm (best 0.34)
- 02760: producer=weasyprint, layout=letter-spaced, script=ta, fonts=no-tounicode, structure=native-objstm (best 0.40)
- 02783: producer=ghostscript, layout=chart-labels, script=ta, structure=native-objstm (best 0.11)

### Failure rate

Over the 6015 files that each engine ran. CI: paired bootstrap, 10,000 samples, against `poppler` (the lowest).

| Engine | Rate | Difference | 95 % CI | Within 2 points | Stops |
|---|---|---|---|---|---|
| mupdf | 1.06% | +1.03 | [+0.78, +1.30] | yes | ok 64 |
| pdf_oxide | 0.58% | +0.55 | [+0.37, +0.75] | yes | crash 33, ok 2 |
| pdfbox | 0.57% | +0.53 | [+0.35, +0.71] | yes | ok 34 |
| pdfium | 0.13% | +0.10 | [+0.03, +0.18] | yes | ok 8 |
| pdfjs | 0.10% | +0.07 | [+0.02, +0.13] | yes | ok 6 |
| poppler | 0.03% | +0.00 | [+0.00, +0.00] | yes | ok 2 |
| xpdf | 0.07% | +0.03 | [+0.00, +0.08] | yes | ok 4 |

### Quality (all quality files; the names use this)

| Engine | Aggregated |
|---|---|
| mupdf | 0.834 |
| pdfbox | 0.814 |
| pdfium | 0.808 |
| xpdf | 0.803 |
| pdf_oxide | 0.794 |
| poppler | 0.778 |
| pdfjs | 0.758 |

Each value (mean, files):

| Dimension | Value | n | mupdf | pdf_oxide | pdfbox | pdfium | pdfjs | poppler | xpdf |
|---|---|---|---|---|---|---|---|---|---|
| damage | none | 4223 | 0.844 | 0.815 | 0.831 | 0.824 | 0.772 | 0.799 | 0.821 |
| encryption | aes-128 | 112 | 0.828 | 0.770 | 0.834 | 0.821 | 0.722 | 0.786 | 0.803 |
| encryption | aes-256 | 112 | 0.830 | 0.755 | 0.878 | 0.819 | 0.746 | 0.796 | 0.807 |
| encryption | none | 3775 | 0.847 | 0.821 | 0.830 | 0.824 | 0.775 | 0.802 | 0.825 |
| encryption | rc4-128 | 112 | 0.789 | 0.757 | 0.815 | 0.819 | 0.733 | 0.754 | 0.767 |
| encryption | rc4-40 | 112 | 0.813 | 0.770 | 0.838 | 0.834 | 0.777 | 0.770 | 0.766 |
| fonts | actualtext | 112 | 0.991 | 1.000 | 1.000 | 1.000 | 0.600 | 1.000 | 1.000 |
| fonts | custom-differences | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| fonts | ligatures | 112 | 0.987 | 0.949 | 0.987 | 0.987 | 0.957 | 0.921 | 0.949 |
| fonts | no-tounicode | 112 | 0.230 | 0.431 | 0.436 | 0.257 | 0.205 | 0.225 | 0.234 |
| fonts | positioned-spaces | 112 | 0.986 | 0.986 | 0.986 | 0.986 | 0.986 | 0.986 | 0.986 |
| fonts | soft-hyphen | 112 | 0.750 | 0.741 | 0.775 | 0.700 | 0.625 | 0.683 | 0.716 |
| fonts | standard | 3327 | 0.837 | 0.795 | 0.813 | 0.813 | 0.765 | 0.785 | 0.811 |
| fonts | std14-unembedded | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| fonts | type3 | 112 | 0.999 | 0.994 | 0.999 | 0.999 | 0.999 | 0.995 | 0.995 |
| geometry | cropbox-offset | 112 | 0.837 | 0.777 | 0.881 | 0.824 | 0.767 | 0.772 | 0.817 |
| geometry | large-page | 112 | 0.606 | 0.140 | 0.611 | 0.598 | 0.546 | 0.208 | 0.236 |
| geometry | mixed-orientation | 112 | 0.843 | 0.805 | 0.648 | 0.607 | 0.764 | 0.731 | 0.798 |
| geometry | rotate-attr | 112 | 0.855 | 0.805 | 0.615 | 0.535 | 0.783 | 0.696 | 0.793 |
| geometry | rotated-matrix | 112 | 0.837 | 0.653 | 0.409 | 0.759 | 0.771 | 0.473 | 0.792 |
| geometry | upright | 3663 | 0.851 | 0.842 | 0.862 | 0.849 | 0.779 | 0.834 | 0.841 |
| hidden | fake-bold | 112 | 0.500 | 1.000 | 1.000 | 1.000 | 0.503 | 1.000 | 1.000 |
| hidden | form-xobject | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | none | 3327 | 0.832 | 0.784 | 0.802 | 0.795 | 0.749 | 0.765 | 0.792 |
| hidden | ocg-off | 112 | 0.878 | 0.782 | 0.833 | 0.839 | 0.789 | 0.814 | 0.786 |
| hidden | ocr-layer | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | ocr-real | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | outside-cropbox | 112 | 1.000 | 1.000 | 0.974 | 0.957 | 1.000 | 0.974 | 1.000 |
| hidden | overlap | 112 | 1.000 | 0.999 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | white-text | 112 | 0.717 | 0.652 | 0.709 | 0.668 | 0.555 | 0.624 | 0.654 |
| interactive | acroform | 112 | 1.000 | 1.000 | 0.400 | 0.400 | 0.400 | 1.000 | 1.000 |
| interactive | annotations | 112 | 0.843 | 0.803 | 0.893 | 0.879 | 0.782 | 0.796 | 0.770 |
| interactive | attachment | 112 | 0.826 | 0.793 | 0.834 | 0.864 | 0.780 | 0.778 | 0.792 |
| interactive | javascript | 112 | 0.849 | 0.743 | 0.847 | 0.845 | 0.769 | 0.769 | 0.761 |
| interactive | none | 3775 | 0.840 | 0.812 | 0.842 | 0.834 | 0.783 | 0.795 | 0.820 |
| layout | 1col | 1392 | 0.933 | 0.964 | 0.970 | 0.972 | 0.898 | 0.958 | 0.961 |
| layout | chart-labels | 112 | 0.745 | 0.790 | 0.744 | 0.634 | 0.604 | 0.753 | 0.783 |
| layout | dense-small | 143 | 0.730 | 0.718 | 0.742 | 0.857 | 0.681 | 0.574 | 0.602 |
| layout | drop-caps | 112 | 0.882 | 0.798 | 0.817 | 0.791 | 0.842 | 0.879 | 0.896 |
| layout | footnotes | 112 | 0.651 | 0.742 | 0.687 | 0.788 | 0.724 | 0.788 | 0.816 |
| layout | form-positioned | 224 | 0.904 | 0.883 | 0.576 | 0.553 | 0.561 | 0.853 | 0.933 |
| layout | header-footer | 112 | 0.596 | 0.734 | 0.609 | 0.747 | 0.707 | 0.727 | 0.745 |
| layout | invoice | 112 | 0.894 | 0.835 | 0.869 | 0.876 | 0.833 | 0.758 | 0.786 |
| layout | justified-hyphens | 112 | 0.837 | 0.676 | 0.778 | 0.784 | 0.808 | 0.512 | 0.670 |
| layout | letter-spaced | 112 | 0.710 | 0.545 | 0.640 | 0.525 | 0.489 | 0.716 | 0.758 |
| layout | line-numbers | 112 | 0.812 | 0.861 | 0.853 | 0.811 | 0.759 | 0.845 | 0.870 |
| layout | math-super-sub | 112 | 0.846 | 0.856 | 0.826 | 0.832 | 0.773 | 0.821 | 0.879 |
| layout | mixed-fonts | 112 | 0.867 | 0.862 | 0.833 | 0.835 | 0.775 | 0.841 | 0.873 |
| layout | monospace | 112 | 0.840 | 0.848 | 0.795 | 0.825 | 0.773 | 0.824 | 0.877 |
| layout | multicolumn-2 | 112 | 0.699 | 0.424 | 0.687 | 0.691 | 0.664 | 0.335 | 0.424 |
| layout | multicolumn-3plus | 112 | 0.807 | 0.460 | 0.802 | 0.766 | 0.781 | 0.525 | 0.666 |
| layout | newspaper | 112 | 0.784 | 0.778 | 0.836 | 0.770 | 0.743 | 0.794 | 0.842 |
| layout | poster-scattered | 112 | 0.837 | 0.826 | 0.822 | 0.722 | 0.735 | 0.840 | 0.877 |
| layout | sidebar | 112 | 0.830 | 0.848 | 0.817 | 0.759 | 0.753 | 0.845 | 0.887 |
| layout | slides | 112 | 0.798 | 0.805 | 0.850 | 0.798 | 0.770 | 0.838 | 0.854 |
| layout | table-across-pages | 112 | 0.836 | 0.628 | 0.799 | 0.828 | 0.728 | 0.529 | 0.344 |
| layout | table-borders | 112 | 0.787 | 0.641 | 0.801 | 0.770 | 0.675 | 0.525 | 0.443 |
| layout | table-no-borders | 112 | 0.799 | 0.684 | 0.821 | 0.770 | 0.691 | 0.506 | 0.417 |
| layout | tables-side-by-side | 112 | 0.806 | 0.609 | 0.670 | 0.718 | 0.610 | 0.810 | 0.820 |
| layout | watermark | 112 | 0.817 | 0.799 | 0.830 | 0.762 | 0.720 | 0.790 | 0.858 |
| producer | chromium | 605 | 0.772 | 0.669 | 0.780 | 0.660 | 0.579 | 0.643 | 0.696 |
| producer | dvips | 112 | 0.999 | 0.994 | 0.999 | 0.999 | 0.999 | 0.995 | 0.995 |
| producer | ghostscript | 150 | 0.699 | 0.621 | 0.722 | 0.743 | 0.663 | 0.571 | 0.629 |
| producer | libreoffice | 296 | 0.879 | 0.867 | 0.832 | 0.831 | 0.660 | 0.789 | 0.805 |
| producer | luatex | 294 | 0.793 | 0.731 | 0.789 | 0.769 | 0.782 | 0.688 | 0.756 |
| producer | ocrmypdf | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| producer | pdftex | 139 | 0.995 | 0.920 | 0.898 | 0.916 | 0.994 | 0.787 | 0.859 |
| producer | reportlab | 1370 | 0.957 | 0.995 | 0.939 | 0.932 | 0.876 | 0.990 | 0.973 |
| producer | typst | 295 | 0.687 | 0.651 | 0.720 | 0.739 | 0.685 | 0.681 | 0.663 |
| producer | weasyprint | 555 | 0.736 | 0.662 | 0.708 | 0.748 | 0.709 | 0.714 | 0.759 |
| producer | xetex | 295 | 0.726 | 0.666 | 0.717 | 0.802 | 0.771 | 0.608 | 0.675 |
| script | ar | 156 | 0.687 | 0.566 | 0.558 | 0.588 | 0.378 | 0.541 | 0.645 |
| script | bn | 156 | 0.553 | 0.557 | 0.587 | 0.495 | 0.429 | 0.492 | 0.529 |
| script | de | 631 | 0.973 | 0.982 | 0.924 | 0.925 | 0.916 | 0.970 | 0.973 |
| script | el | 271 | 0.929 | 0.966 | 0.965 | 0.941 | 0.853 | 0.957 | 0.943 |
| script | en | 768 | 0.983 | 0.989 | 0.942 | 0.943 | 0.938 | 0.975 | 0.985 |
| script | he | 156 | 0.769 | 0.626 | 0.665 | 0.801 | 0.655 | 0.731 | 0.789 |
| script | hi | 156 | 0.597 | 0.718 | 0.728 | 0.657 | 0.659 | 0.657 | 0.669 |
| script | ja | 156 | 0.869 | 0.710 | 0.873 | 0.804 | 0.833 | 0.669 | 0.745 |
| script | ja-vertical | 154 | 0.514 | 0.257 | 0.524 | 0.670 | 0.463 | 0.091 | 0.102 |
| script | km | 156 | 0.779 | 0.689 | 0.783 | 0.686 | 0.503 | 0.650 | 0.653 |
| script | ko | 156 | 0.677 | 0.718 | 0.653 | 0.901 | 0.932 | 0.829 | 0.896 |
| script | lo | 155 | 0.911 | 0.794 | 0.885 | 0.830 | 0.743 | 0.725 | 0.807 |
| script | mixed-bidi | 155 | 0.650 | 0.627 | 0.686 | 0.608 | 0.445 | 0.653 | 0.743 |
| script | ru | 265 | 0.922 | 0.954 | 0.948 | 0.939 | 0.849 | 0.938 | 0.908 |
| script | ta | 155 | 0.633 | 0.585 | 0.627 | 0.488 | 0.497 | 0.627 | 0.640 |
| script | th | 155 | 0.796 | 0.713 | 0.771 | 0.751 | 0.714 | 0.677 | 0.648 |
| script | vi | 266 | 0.936 | 0.966 | 0.964 | 0.958 | 0.927 | 0.977 | 0.969 |
| script | zh | 156 | 0.880 | 0.728 | 0.889 | 0.819 | 0.839 | 0.667 | 0.760 |
| size | normal | 4192 | 0.843 | 0.813 | 0.830 | 0.823 | 0.770 | 0.798 | 0.820 |
| structure | classic | 2298 | 0.882 | 0.876 | 0.867 | 0.846 | 0.776 | 0.863 | 0.870 |
| structure | incremental | 112 | 0.788 | 0.788 | 0.825 | 0.810 | 0.729 | 0.754 | 0.740 |
| structure | linearized | 112 | 0.842 | 0.793 | 0.868 | 0.846 | 0.780 | 0.787 | 0.774 |
| structure | native-objstm | 1253 | 0.792 | 0.730 | 0.769 | 0.795 | 0.779 | 0.701 | 0.756 |
| structure | objstm | 112 | 0.808 | 0.767 | 0.815 | 0.823 | 0.761 | 0.797 | 0.762 |
| structure | pdf20 | 112 | 0.831 | 0.831 | 0.842 | 0.841 | 0.795 | 0.818 | 0.824 |
| structure | pdfa | 112 | 0.811 | 0.732 | 0.819 | 0.812 | 0.763 | 0.669 | 0.714 |
| structure | tagged | 112 | 0.778 | 0.664 | 0.791 | 0.702 | 0.636 | 0.768 | 0.834 |

Values not used (fewer than 100 files): size=huge-page (8); size=large-images (8); size=many-pages-1000 (8); size=many-pages-5000 (4); size=near-output-limit (3)

### Quality with the quarantine left out (for comparison)

| Engine | Aggregated |
|---|---|
| mupdf | 0.864 |
| pdfbox | 0.841 |
| pdfium | 0.835 |
| xpdf | 0.830 |
| pdf_oxide | 0.818 |
| poppler | 0.804 |
| pdfjs | 0.783 |

Each value (mean, files):

| Dimension | Value | n | mupdf | pdf_oxide | pdfbox | pdfium | pdfjs | poppler | xpdf |
|---|---|---|---|---|---|---|---|---|---|
| damage | none | 4062 | 0.871 | 0.839 | 0.858 | 0.850 | 0.795 | 0.824 | 0.847 |
| encryption | aes-128 | 110 | 0.839 | 0.780 | 0.843 | 0.830 | 0.729 | 0.795 | 0.812 |
| encryption | aes-256 | 109 | 0.848 | 0.769 | 0.894 | 0.833 | 0.757 | 0.810 | 0.822 |
| encryption | none | 3626 | 0.876 | 0.847 | 0.858 | 0.851 | 0.800 | 0.828 | 0.852 |
| encryption | rc4-128 | 110 | 0.801 | 0.764 | 0.825 | 0.829 | 0.741 | 0.763 | 0.776 |
| encryption | rc4-40 | 107 | 0.840 | 0.796 | 0.868 | 0.863 | 0.803 | 0.797 | 0.792 |
| fonts | actualtext | 112 | 0.991 | 1.000 | 1.000 | 1.000 | 0.600 | 1.000 | 1.000 |
| fonts | custom-differences | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| fonts | ligatures | 112 | 0.987 | 0.949 | 0.987 | 0.987 | 0.957 | 0.921 | 0.949 |
| fonts | positioned-spaces | 112 | 0.986 | 0.986 | 0.986 | 0.986 | 0.986 | 0.986 | 0.986 |
| fonts | soft-hyphen | 102 | 0.796 | 0.784 | 0.826 | 0.741 | 0.657 | 0.725 | 0.760 |
| fonts | standard | 3236 | 0.855 | 0.811 | 0.831 | 0.829 | 0.780 | 0.802 | 0.827 |
| fonts | std14-unembedded | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| fonts | type3 | 112 | 0.999 | 0.994 | 0.999 | 0.999 | 0.999 | 0.995 | 0.995 |
| geometry | cropbox-offset | 109 | 0.857 | 0.793 | 0.901 | 0.842 | 0.783 | 0.789 | 0.835 |
| geometry | large-page | 112 | 0.606 | 0.140 | 0.611 | 0.598 | 0.546 | 0.208 | 0.236 |
| geometry | mixed-orientation | 111 | 0.850 | 0.811 | 0.654 | 0.611 | 0.770 | 0.737 | 0.804 |
| geometry | rotate-attr | 111 | 0.859 | 0.808 | 0.620 | 0.536 | 0.786 | 0.698 | 0.797 |
| geometry | rotated-matrix | 108 | 0.857 | 0.669 | 0.423 | 0.781 | 0.788 | 0.480 | 0.811 |
| geometry | upright | 3511 | 0.881 | 0.870 | 0.892 | 0.878 | 0.805 | 0.863 | 0.871 |
| hidden | fake-bold | 112 | 0.500 | 1.000 | 1.000 | 1.000 | 0.503 | 1.000 | 1.000 |
| hidden | form-xobject | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | none | 3179 | 0.864 | 0.812 | 0.832 | 0.824 | 0.776 | 0.793 | 0.821 |
| hidden | ocg-off | 108 | 0.905 | 0.801 | 0.855 | 0.860 | 0.808 | 0.836 | 0.806 |
| hidden | ocr-layer | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | ocr-real | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | outside-cropbox | 112 | 1.000 | 1.000 | 0.974 | 0.957 | 1.000 | 0.974 | 1.000 |
| hidden | overlap | 112 | 1.000 | 0.999 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| hidden | white-text | 103 | 0.758 | 0.684 | 0.750 | 0.704 | 0.581 | 0.659 | 0.690 |
| interactive | acroform | 112 | 1.000 | 1.000 | 0.400 | 0.400 | 0.400 | 1.000 | 1.000 |
| interactive | annotations | 112 | 0.843 | 0.803 | 0.893 | 0.879 | 0.782 | 0.796 | 0.770 |
| interactive | attachment | 108 | 0.848 | 0.813 | 0.856 | 0.887 | 0.799 | 0.799 | 0.813 |
| interactive | javascript | 109 | 0.866 | 0.755 | 0.863 | 0.860 | 0.782 | 0.783 | 0.775 |
| interactive | none | 3621 | 0.869 | 0.839 | 0.871 | 0.862 | 0.808 | 0.822 | 0.848 |
| layout | 1col | 1390 | 0.935 | 0.965 | 0.972 | 0.973 | 0.899 | 0.959 | 0.962 |
| layout | dense-small | 136 | 0.763 | 0.747 | 0.775 | 0.893 | 0.711 | 0.596 | 0.625 |
| layout | drop-caps | 109 | 0.901 | 0.814 | 0.833 | 0.807 | 0.859 | 0.897 | 0.915 |
| layout | footnotes | 103 | 0.704 | 0.795 | 0.735 | 0.842 | 0.773 | 0.845 | 0.874 |
| layout | form-positioned | 216 | 0.930 | 0.907 | 0.591 | 0.567 | 0.574 | 0.877 | 0.960 |
| layout | invoice | 109 | 0.913 | 0.852 | 0.889 | 0.895 | 0.852 | 0.773 | 0.802 |
| layout | justified-hyphens | 107 | 0.870 | 0.700 | 0.808 | 0.816 | 0.841 | 0.531 | 0.697 |
| layout | letter-spaced | 109 | 0.730 | 0.553 | 0.645 | 0.538 | 0.501 | 0.734 | 0.777 |
| layout | line-numbers | 105 | 0.844 | 0.894 | 0.892 | 0.844 | 0.787 | 0.881 | 0.907 |
| layout | math-super-sub | 111 | 0.854 | 0.864 | 0.834 | 0.839 | 0.780 | 0.829 | 0.886 |
| layout | mixed-fonts | 109 | 0.889 | 0.883 | 0.854 | 0.854 | 0.793 | 0.861 | 0.894 |
| layout | monospace | 109 | 0.857 | 0.863 | 0.809 | 0.840 | 0.789 | 0.839 | 0.893 |
| layout | multicolumn-2 | 112 | 0.699 | 0.424 | 0.687 | 0.691 | 0.664 | 0.335 | 0.424 |
| layout | multicolumn-3plus | 105 | 0.851 | 0.478 | 0.845 | 0.805 | 0.819 | 0.549 | 0.699 |
| layout | newspaper | 105 | 0.819 | 0.812 | 0.877 | 0.805 | 0.776 | 0.833 | 0.884 |
| layout | poster-scattered | 106 | 0.878 | 0.865 | 0.861 | 0.757 | 0.771 | 0.882 | 0.922 |
| layout | sidebar | 105 | 0.871 | 0.889 | 0.859 | 0.795 | 0.788 | 0.888 | 0.933 |
| layout | slides | 109 | 0.819 | 0.824 | 0.873 | 0.816 | 0.787 | 0.857 | 0.874 |
| layout | table-across-pages | 106 | 0.870 | 0.652 | 0.834 | 0.863 | 0.754 | 0.547 | 0.353 |
| layout | table-borders | 105 | 0.820 | 0.668 | 0.839 | 0.808 | 0.705 | 0.547 | 0.460 |
| layout | table-no-borders | 106 | 0.831 | 0.714 | 0.857 | 0.803 | 0.716 | 0.525 | 0.431 |
| layout | tables-side-by-side | 102 | 0.864 | 0.650 | 0.720 | 0.770 | 0.648 | 0.870 | 0.880 |
| layout | watermark | 102 | 0.871 | 0.849 | 0.886 | 0.811 | 0.765 | 0.844 | 0.919 |
| producer | chromium | 601 | 0.777 | 0.672 | 0.785 | 0.664 | 0.583 | 0.647 | 0.700 |
| producer | dvips | 112 | 0.999 | 0.994 | 0.999 | 0.999 | 0.999 | 0.995 | 0.995 |
| producer | ghostscript | 130 | 0.778 | 0.688 | 0.800 | 0.826 | 0.733 | 0.631 | 0.699 |
| producer | libreoffice | 287 | 0.900 | 0.887 | 0.851 | 0.850 | 0.678 | 0.808 | 0.824 |
| producer | luatex | 283 | 0.818 | 0.752 | 0.812 | 0.795 | 0.806 | 0.710 | 0.780 |
| producer | ocrmypdf | 112 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| producer | pdftex | 139 | 0.995 | 0.920 | 0.898 | 0.916 | 0.994 | 0.787 | 0.859 |
| producer | reportlab | 1370 | 0.957 | 0.995 | 0.939 | 0.932 | 0.876 | 0.990 | 0.973 |
| producer | typst | 272 | 0.738 | 0.697 | 0.777 | 0.791 | 0.732 | 0.729 | 0.709 |
| producer | weasyprint | 490 | 0.806 | 0.718 | 0.776 | 0.820 | 0.774 | 0.784 | 0.834 |
| producer | xetex | 266 | 0.797 | 0.720 | 0.781 | 0.871 | 0.834 | 0.656 | 0.729 |
| script | ar | 147 | 0.722 | 0.592 | 0.585 | 0.616 | 0.390 | 0.566 | 0.676 |
| script | bn | 104 | 0.744 | 0.720 | 0.793 | 0.641 | 0.535 | 0.648 | 0.702 |
| script | de | 630 | 0.974 | 0.983 | 0.925 | 0.926 | 0.918 | 0.972 | 0.974 |
| script | el | 270 | 0.933 | 0.969 | 0.968 | 0.944 | 0.856 | 0.961 | 0.947 |
| script | en | 768 | 0.983 | 0.989 | 0.942 | 0.943 | 0.938 | 0.975 | 0.985 |
| script | he | 153 | 0.778 | 0.632 | 0.673 | 0.813 | 0.662 | 0.741 | 0.800 |
| script | hi | 143 | 0.638 | 0.770 | 0.781 | 0.702 | 0.705 | 0.704 | 0.716 |
| script | ja | 149 | 0.909 | 0.742 | 0.910 | 0.841 | 0.871 | 0.700 | 0.779 |
| script | ja-vertical | 153 | 0.517 | 0.258 | 0.527 | 0.674 | 0.466 | 0.091 | 0.102 |
| script | km | 153 | 0.791 | 0.697 | 0.792 | 0.697 | 0.512 | 0.660 | 0.663 |
| script | ko | 149 | 0.705 | 0.745 | 0.680 | 0.941 | 0.969 | 0.862 | 0.932 |
| script | lo | 152 | 0.922 | 0.803 | 0.895 | 0.840 | 0.756 | 0.735 | 0.818 |
| script | mixed-bidi | 147 | 0.682 | 0.655 | 0.719 | 0.634 | 0.462 | 0.681 | 0.777 |
| script | ru | 263 | 0.929 | 0.962 | 0.956 | 0.946 | 0.855 | 0.945 | 0.915 |
| script | ta | 110 | 0.804 | 0.722 | 0.792 | 0.587 | 0.600 | 0.790 | 0.807 |
| script | th | 154 | 0.801 | 0.718 | 0.776 | 0.756 | 0.719 | 0.681 | 0.652 |
| script | vi | 266 | 0.936 | 0.966 | 0.964 | 0.958 | 0.927 | 0.977 | 0.969 |
| script | zh | 151 | 0.909 | 0.751 | 0.917 | 0.845 | 0.867 | 0.688 | 0.785 |
| size | normal | 4031 | 0.870 | 0.838 | 0.857 | 0.849 | 0.794 | 0.823 | 0.846 |
| structure | classic | 2266 | 0.893 | 0.886 | 0.878 | 0.856 | 0.786 | 0.873 | 0.880 |
| structure | incremental | 107 | 0.811 | 0.812 | 0.854 | 0.836 | 0.750 | 0.780 | 0.765 |
| structure | linearized | 109 | 0.863 | 0.810 | 0.887 | 0.863 | 0.795 | 0.804 | 0.790 |
| structure | native-objstm | 1149 | 0.849 | 0.778 | 0.822 | 0.851 | 0.831 | 0.749 | 0.809 |
| structure | objstm | 106 | 0.841 | 0.793 | 0.846 | 0.854 | 0.787 | 0.828 | 0.791 |
| structure | pdf20 | 109 | 0.848 | 0.847 | 0.860 | 0.858 | 0.812 | 0.835 | 0.841 |
| structure | pdfa | 107 | 0.843 | 0.762 | 0.851 | 0.844 | 0.793 | 0.695 | 0.742 |
| structure | tagged | 109 | 0.793 | 0.675 | 0.807 | 0.714 | 0.646 | 0.784 | 0.851 |

Values not used (fewer than 100 files): fonts=no-tounicode (52); layout=chart-labels (94); layout=header-footer (92); size=huge-page (8); size=large-images (8); size=many-pages-1000 (8); size=many-pages-5000 (4); size=near-output-limit (3)

### Kept (damaged files)

| Engine | Median kept | Mean kept | Files |
|---|---|---|---|
| pdfbox | 0.500 | 0.507 | 1568 |
| pdf_oxide | 0.418 | 0.459 | 1568 |
| mupdf | 0.368 | 0.442 | 1568 |
| xpdf | 0.152 | 0.392 | 1568 |
| poppler | 0.110 | 0.364 | 1568 |
| pdfjs | 0.050 | 0.312 | 1568 |
| pdfium | 0.010 | 0.309 | 1568 |

### Resources (all runs, parallel)

| Engine | Median cpu_ms | Median peak_mb | Max peak_mb |
|---|---|---|---|
| mupdf | 12.0 | 2.8 | 52.4 |
| pdf_oxide | 12.0 | 3.3 | 213.8 |
| pdfbox | 875.2 | 87.4 | 300.7 |
| pdfium | 8.0 | 2.0 | 100.2 |
| pdfjs | 276.2 | 53.3 | 496.0 |
| poppler | 17.8 | 3.7 | 80.6 |
| xpdf | 11.2 | 2.6 | 48.9 |

### Time (serial run)

| Engine | Median ms_page | Files |
|---|---|---|
| pdfium | 13.8 | 300 |
| mupdf | 14.3 | 300 |
| xpdf | 15.0 | 300 |
| pdf_oxide | 15.5 | 300 |
| poppler | 15.6 | 300 |
| pdfjs | 81.8 | 300 |
| pdfbox | 141.2 | 300 |

### Names and default

| Name | Best of all engines | Best of Poppler, PDFium, MuPDF |
|---|---|---|
| `accurate` | mupdf | mupdf |
| `robust` | pdfbox | mupdf |
| `fast` | pdfium | pdfium |

- Engines within 2 points of the lowest failure rate: mupdf, pdf_oxide, pdfbox, pdfium, pdfjs, poppler, xpdf.
- Default (the highest quality of those): mupdf.

Decisions for the owner:

- `robust` goes to pdfbox, which is not Poppler, PDFium or MuPDF: it takes the name only after a new decision of the owner; of the three, mupdf.
- mupdf wins `accurate`, `robust` among the three: one engine wins two names.

### Twins (each base before its transform, against its own truth)

| Transform | n | mupdf | pdf_oxide | pdfbox | pdfium | pdfjs | poppler | xpdf |
|---|---|---|---|---|---|---|---|---|
| damage/bad-flate | 112 | 0.806 | 0.731 | 0.827 | 0.786 | 0.734 | 0.719 | 0.742 |
| damage/bad-length | 112 | 0.833 | 0.765 | 0.819 | 0.815 | 0.755 | 0.769 | 0.767 |
| damage/bad-startxref | 112 | 0.817 | 0.751 | 0.832 | 0.819 | 0.761 | 0.753 | 0.762 |
| damage/bad-xref-offsets | 112 | 0.793 | 0.729 | 0.800 | 0.835 | 0.745 | 0.742 | 0.742 |
| damage/cyclic-ref | 112 | 0.789 | 0.738 | 0.780 | 0.813 | 0.728 | 0.768 | 0.761 |
| damage/flip-0.1pct | 112 | 0.829 | 0.779 | 0.854 | 0.856 | 0.783 | 0.764 | 0.773 |
| damage/flip-2pct | 112 | 0.855 | 0.836 | 0.876 | 0.834 | 0.786 | 0.800 | 0.828 |
| damage/junk-after-eof | 112 | 0.802 | 0.729 | 0.833 | 0.834 | 0.768 | 0.703 | 0.714 |
| damage/junk-prefix | 112 | 0.827 | 0.728 | 0.827 | 0.797 | 0.720 | 0.744 | 0.762 |
| damage/missing-object | 112 | 0.828 | 0.729 | 0.807 | 0.820 | 0.753 | 0.699 | 0.735 |
| damage/no-eof | 112 | 0.817 | 0.735 | 0.840 | 0.811 | 0.716 | 0.728 | 0.743 |
| damage/trunc50 | 112 | 0.801 | 0.734 | 0.807 | 0.787 | 0.731 | 0.714 | 0.744 |
| damage/trunc90 | 112 | 0.820 | 0.741 | 0.855 | 0.833 | 0.745 | 0.733 | 0.756 |
| damage/zero-tail | 112 | 0.843 | 0.774 | 0.853 | 0.833 | 0.775 | 0.789 | 0.802 |
| encryption/aes-128 | 112 | 0.828 | 0.770 | 0.834 | 0.821 | 0.722 | 0.786 | 0.803 |
| encryption/aes-256 | 112 | 0.830 | 0.755 | 0.878 | 0.819 | 0.746 | 0.796 | 0.807 |
| encryption/rc4-128 | 112 | 0.789 | 0.757 | 0.815 | 0.819 | 0.733 | 0.754 | 0.767 |
| encryption/rc4-40 | 112 | 0.813 | 0.770 | 0.838 | 0.834 | 0.777 | 0.770 | 0.766 |
| encryption/user-password | 112 | 0.838 | 0.759 | 0.831 | 0.846 | 0.770 | 0.764 | 0.761 |
| fonts/no-tounicode | 112 | 0.802 | 0.754 | 0.819 | 0.805 | 0.723 | 0.729 | 0.752 |
| fonts/outlines | 112 | 0.841 | 0.799 | 0.861 | 0.857 | 0.775 | 0.784 | 0.832 |
| geometry/cropbox-offset | 112 | 0.837 | 0.777 | 0.881 | 0.839 | 0.768 | 0.772 | 0.818 |
| geometry/mixed-orientation | 112 | 0.843 | 0.805 | 0.856 | 0.846 | 0.764 | 0.790 | 0.798 |
| geometry/rotate-attr | 112 | 0.855 | 0.806 | 0.876 | 0.841 | 0.783 | 0.779 | 0.793 |
| geometry/rotated-matrix | 112 | 0.837 | 0.797 | 0.843 | 0.850 | 0.771 | 0.792 | 0.792 |
| hidden/ocg-off | 112 | 0.878 | 0.823 | 0.865 | 0.873 | 0.819 | 0.814 | 0.786 |
| interactive/annotations | 112 | 0.860 | 0.820 | 0.893 | 0.879 | 0.782 | 0.815 | 0.804 |
| interactive/attachment | 112 | 0.826 | 0.793 | 0.834 | 0.864 | 0.780 | 0.778 | 0.792 |
| interactive/javascript | 112 | 0.849 | 0.743 | 0.847 | 0.845 | 0.769 | 0.769 | 0.761 |
| producer/ghostscript | 150 | 0.771 | 0.716 | 0.800 | 0.817 | 0.746 | 0.736 | 0.739 |
| structure/incremental | 112 | 0.781 | 0.782 | 0.817 | 0.808 | 0.717 | 0.746 | 0.732 |
| structure/linearized | 112 | 0.842 | 0.793 | 0.868 | 0.846 | 0.780 | 0.787 | 0.774 |
| structure/objstm | 112 | 0.808 | 0.767 | 0.815 | 0.823 | 0.761 | 0.797 | 0.762 |
| structure/pdf20 | 112 | 0.831 | 0.831 | 0.842 | 0.841 | 0.795 | 0.818 | 0.824 |
| structure/pdfa | 112 | 0.829 | 0.811 | 0.844 | 0.831 | 0.797 | 0.814 | 0.799 |

### Control cells (1col, en or de, every other value at its default; about 1.0 expected)

Plain files and twins.

| Producer | n | mupdf | pdf_oxide | pdfbox | pdfium | pdfjs | poppler | xpdf |
|---|---|---|---|---|---|---|---|---|
| chromium | 6 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| libreoffice | 6 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| luatex | 6 | 0.999 | 0.993 | 0.998 | 0.999 | 0.999 | 0.999 | 0.999 |
| pdftex | 9 | 1.000 | 0.999 | 1.000 | 1.000 | 1.000 | 0.999 | 0.999 |
| reportlab | 6 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| typst | 6 | 0.999 | 0.999 | 0.999 | 0.999 | 0.999 | 0.999 | 0.999 |
| weasyprint | 6 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| xetex | 6 | 0.999 | 0.999 | 0.997 | 0.999 | 0.999 | 0.999 | 0.999 |
