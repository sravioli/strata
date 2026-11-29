"""Source texts for corpus v2: long Wikipedia articles (CC BY-SA 4.0) for each language, as plain
text. Runs on the host. The corpus is not committed. Usage: python3 -I fetch_texts.py OUT_DIR"""
import json
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path

LANGS = ["en", "de", "ru", "el", "vi", "ar", "he", "ja", "zh", "ko", "hi", "bn", "ta", "th", "lo", "km"]
PER_LANG, MIN_CHARS = 40, 12000
UA = {"User-Agent": "strata-pdf-bench/0.2 (research benchmark)"}
out = Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)


def get(lang, params):
    url = f"https://{lang}.wikipedia.org/w/api.php?" + urllib.parse.urlencode({**params, "format": "json"})
    for attempt in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=30) as r:
                return json.load(r)
        except Exception:
            time.sleep(2 * (attempt + 1))
    return {}


def prose(text):
    """Share of lines that are sentences, not lists or tables."""
    lines = [l for l in text.split("\n") if l.strip()]
    return sum(len(l) > 200 for l in lines) / max(1, len(lines))


for lang in LANGS:
    have = len(list(out.glob(f"{lang}-*.txt")))
    # The longest pages of the wiki (Special:LongPages), then only pages that are mostly prose.
    d = get(lang, {"action": "query", "list": "querypage", "qppage": "Longpages", "qplimit": 400})
    titles = [r["title"] for r in d.get("query", {}).get("querypage", {}).get("results", [])]
    for t in titles:
        if have >= PER_LANG:
            break
        e = get(lang, {"action": "query", "prop": "extracts", "explaintext": 1, "titles": t})
        text = next(iter(e.get("query", {}).get("pages", {}).values()), {}).get("extract", "")
        if len(text) >= MIN_CHARS and prose(text) >= 0.3:
            (out / f"{lang}-{have:02d}.txt").write_text(text[:60000])
            have += 1
        time.sleep(0.2)
    print(lang, have, flush=True)
