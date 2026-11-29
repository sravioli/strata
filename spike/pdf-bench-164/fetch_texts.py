"""Source texts for corpus v2: long Wikipedia articles (CC BY-SA 4.0) for each language, as plain
text. Runs on the host. The corpus is not committed. Usage: python3 -I fetch_texts.py OUT_DIR [LANG...]"""
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

LANGS = ["en", "de", "ru", "el", "vi", "ar", "he", "ja", "zh", "ko", "hi", "bn", "ta", "th", "lo", "km"]
PER_LANG, MIN_CHARS = 40, 12000
LANGS = sys.argv[2:] or LANGS  # optional: only these languages, so that each wiki can run in its own process
UA = {"User-Agent": "strata-pdf-bench/0.2 (https://github.com/sravioli/strata; research benchmark)"}
out = Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)


def get(lang, params):
    url = f"https://{lang}.wikipedia.org/w/api.php?" + urllib.parse.urlencode({**params, "format": "json"})
    # Wikimedia limits each client over all wikis: one request at a time, and a 429 waits for
    # Retry-After (or a backoff up to 5 min). A request that still fails stops the script, so that
    # no language is dropped with no message.
    for attempt in range(8):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=30) as r:
                time.sleep(1)
                return json.load(r)
        except urllib.error.HTTPError as e:
            wait = int(e.headers.get("Retry-After") or 0) or min(300, 10 * 2 ** attempt)
        except Exception:
            wait = min(300, 10 * 2 ** attempt)
        print(f"{lang}: retry in {wait} s", file=sys.stderr, flush=True)
        time.sleep(wait)
    sys.exit(f"{lang}: no answer from the API: {url}")


def prose(text):
    """Share of lines that are sentences, not lists or tables."""
    lines = [l for l in text.split("\n") if l.strip()]
    return sum(len(l) > 200 for l in lines) / max(1, len(lines))


for lang in LANGS:
    have = len(list(out.glob(f"{lang}-*.txt")))
    saved = {f.read_text()[:500] for f in out.glob(f"{lang}-*.txt")}  # a resumed run skips these
    # The longest pages of the wiki (Special:LongPages), then only pages that are mostly prose.
    d = get(lang, {"action": "query", "list": "querypage", "qppage": "Longpages", "qplimit": 400})
    titles = [r["title"] for r in d.get("query", {}).get("querypage", {}).get("results", [])]
    for t in titles:
        if have >= PER_LANG:
            break
        e = get(lang, {"action": "query", "prop": "extracts", "explaintext": 1, "titles": t})
        text = next(iter(e.get("query", {}).get("pages", {}).values()), {}).get("extract", "")
        if len(text) >= MIN_CHARS and prose(text) >= 0.3 and text[:500] not in saved:
            (out / f"{lang}-{have:02d}.txt").write_text(text[:60000])
            have += 1
    print(lang, have, flush=True)
    if have < PER_LANG:
        print(f"{lang}: only {have} of {PER_LANG} articles pass the filters", file=sys.stderr, flush=True)
