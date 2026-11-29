"""Blocks -> LaTeX for pdfTeX, XeTeX, LuaTeX and dvips (Type 3 bitmap fonts)."""
import re

from model import HEADER, MATH_TAIL

# Layouts that LaTeX renders as the label says.
TEX_LAYOUTS = {"1col", "dense-small", "multicolumn-2", "multicolumn-3plus", "justified-hyphens",
               "header-footer", "footnotes", "table-borders", "table-no-borders", "table-across-pages",
               "math-super-sub", "drop-caps", "mixed-fonts", "monospace"}
# Scripts for each engine. pdfTeX and dvips: Latin only. XeTeX and LuaTeX: no Thai, Lao, Khmer
# (no word breaking) and no vertical Japanese.
PDFTEX_SCRIPTS = {"en", "de"}
UNICODE_TEX_SCRIPTS = {"en", "de", "ru", "el", "vi", "ar", "he", "ja", "zh", "ko", "hi", "bn", "ta"}
# fontspec drops a glyph that the font does not have, with no error. These scripts get paragraphs
# with no Latin letter, so the truth holds.
NO_LATIN = {"ar", "he", "hi", "bn", "ta"}

SPECIAL = {"\\": r"\textbackslash{}", "&": r"\&", "%": r"\%", "$": r"\$", "#": r"\#", "_": r"\_",
           "{": r"\{", "}": r"\}", "~": r"\textasciitilde{}", "^": r"\textasciicircum{}"}


def esc(s):
    return re.sub(r"[\\&%$#_{}~^]", lambda m: SPECIAL[m.group()], s)


def preamble(engine, script, layout):
    opts = "10pt,twocolumn" if layout in ("multicolumn-2", "justified-hyphens") else "11pt"
    if layout == "dense-small":
        opts = "8pt"
    cls = "extarticle" if layout == "dense-small" else "article"
    p = [f"\\documentclass[{opts}]{{{cls}}}", "\\usepackage[margin=2cm]{geometry}", "\\usepackage{multicol,longtable,lettrine,array}"]
    if engine in ("pdftex", "dvips"):
        p += ["\\usepackage[T1]{fontenc}", "\\usepackage[utf8]{inputenc}"]
        if engine == "pdftex":  # dvips needs Metafont sources for its PK fonts: EC, not lmodern
            p.append("\\usepackage{lmodern}")
        if engine == "pdftex":
            p += ["\\input{glyphtounicode}", "\\pdfgentounicode=1"]
        p.append("\\newcommand{\\lat}[1]{#1}")
    else:
        lang = {"mixed-bidi": "ar"}.get(script, script)
        p.append("\\usepackage{fontspec}")
        hb = ",Renderer=HarfBuzz" if engine == "luatex" else ""
        if lang in ("ja", "zh", "ko"):
            font = {"ja": "Noto Sans CJK JP", "zh": "Noto Sans CJK SC", "ko": "Noto Sans CJK KR"}[lang]
            if engine == "xetex":
                p += ["\\usepackage{xeCJK}", f"\\setCJKmainfont{{{font}}}", "\\setmainfont{Noto Sans}",
                      # The page keeps the spaces of the source and adds none, so the truth holds.
                      "\\xeCJKsetup{CJKspace=true,CJKecglue={},xCJKecglue=false}"]
            else:
                p += ["\\usepackage{luatexja-fontspec}", f"\\setmainjfont{{{font}}}", "\\setmainfont{Noto Sans}",
                      "\\ltjsetparameter{autoxspacing=false,autospacing=false}"]
        elif lang in ("ar", "he"):
            name, font = {"ar": ("arabic", "Noto Sans Arabic"), "he": ("hebrew", "DejaVu Sans")}[lang]  # Noto Sans Hebrew has no digit or ASCII punctuation
            p += ["\\usepackage{polyglossia}", f"\\setmainlanguage{{{name}}}" if name == "hebrew" else "\\setmainlanguage[numerals=maghrib]{arabic}", "\\setotherlanguage{english}",
                  f"\\setmainfont{{{font}}}[Script={name.capitalize()}{hb}]",
                  f"\\newfontfamily\\{name}font{{{font}}}[Script={name.capitalize()}{hb}]",
                  # No font here has monospace Hebrew, and DejaVu Sans Mono gives Arabic presentation forms
                  # in XeTeX: \\ttfamily and \\sffamily keep the main font (the report names this limit).
                  f"\\newfontfamily\\{name}fonttt{{{font}}}[Script={name.capitalize()}{hb}]",
                  f"\\newfontfamily\\{name}fontsf{{{font}}}[Script={name.capitalize()}{hb}]",
                  "\\newfontfamily\\englishfont{Noto Sans}"]
        elif lang in ("hi", "bn", "ta"):
            font, scr = {"hi": ("Noto Sans Devanagari", "Devanagari"), "bn": ("Noto Sans Bengali", "Bengali"),
                         "ta": ("Noto Sans Tamil", "Tamil")}[lang]
            # No font here has monospace or a second sans for these scripts: all three are the one font.
            p += [f"\\set{fam}font{{{font}}}[Script={scr}{hb}]" for fam in ("main", "sans", "mono")]
        else:
            p.append(f"\\setmainfont{{Noto Sans}}[{hb.lstrip(',')}]" if hb else "\\setmainfont{Noto Sans}")
        if lang not in ("hi", "bn", "ta"):
            # The defaults (Latin Modern) have no Cyrillic, Greek or most of Vietnamese.
            p += ["\\setsansfont{Noto Sans}", "\\setmonofont{Noto Sans Mono}"]
        if lang in ("ar", "he"):
            p.append("\\newcommand{\\lat}[1]{\\textenglish{#1}}")
        else:  # the fonts of these scripts have no Latin glyphs
            p.append("\\newcommand{\\lat}[1]{{\\fontspec{Noto Sans}#1}}")
    if layout == "header-footer":
        p += ["\\usepackage{fancyhdr,lastpage}", "\\pagestyle{fancy}", "\\fancyhf{}",
              f"\\chead{{\\lat{{{HEADER}}}}}", "\\cfoot{\\lat{Page \\thepage\\ of \\pageref*{LastPage}}}",
              "\\renewcommand{\\headrulewidth}{0pt}"]
    else:
        p.append("\\pagestyle{empty}")
    if layout == "justified-hyphens":
        p.append("\\emergencystretch=1em")
    else:
        p.append("\\hyphenpenalty=10000 \\exhyphenpenalty=10000 \\sloppy")
    if layout == "header-footer":
        p.append("\\usepackage[hidelinks]{hyperref}")
    p.append("\\setlength{\\parindent}{0pt}\\setlength{\\parskip}{6pt}")
    return p


def render(blks, layout, script, engine):
    out = preamble(engine, script, layout) + ["\\begin{document}", "\\thispagestyle{" + ("fancy" if layout == "header-footer" else "empty") + "}"]
    if layout == "multicolumn-3plus":
        out.append("\\begin{multicols}{3}")
    sizes = ["\\normalsize", "\\large", "\\small\\ttfamily", "\\itshape", "\\bfseries\\sffamily"]
    for i, (kind, v) in enumerate(blks):
        if kind == "h":
            out.append(f"{{\\Large\\bfseries {esc(v)}\\par}}")
        elif kind == "p":
            if layout == "drop-caps" and len(v) > 2:
                out.append(f"\\lettrine{{{esc(v[0])}}}{{}}{esc(v[1:])}\\par")
            elif layout == "mixed-fonts":
                out.append(f"{{{sizes[i % len(sizes)]} {esc(v)}\\par}}")
            elif layout == "monospace":
                out.append(f"{{\\ttfamily {esc(v)}\\par}}")
            else:
                out.append(esc(v) + "\\par")
        elif kind == "foot":
            out.append(f"\\footnote{{{esc(v)}}}")
        elif kind == "math":
            a, sup, b, sub, c = MATH_TAIL
            out.append(f"{esc(v)} \\lat{{{a}\\textsuperscript{{{sup}}}{b}\\textsubscript{{{sub}}}{c}}}\\par")
        elif kind == "table":
            cols = len(v[0])
            rule = "|" if layout != "table-no-borders" else ""
            spec = rule + rule.join(["p{3.3cm}"] * cols) + rule
            hl = "\\hline" if rule else ""
            env = "longtable" if layout == "table-across-pages" else "tabular"
            # {} first: a cell that starts with [ after \\ is read as the optional argument of \\
            rows = "\n".join(" & ".join("{}" + esc(c) for c in r) + f" \\\\ {hl}" for r in v)
            out.append(f"\\begin{{{env}}}{{{spec}}}{hl}\n{rows}\n\\end{{{env}}}\\par")
    if layout == "multicolumn-3plus":
        out.append("\\end{multicols}")
    out.append("\\end{document}")
    return "\n".join(out)
