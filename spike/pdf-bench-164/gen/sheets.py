"""Contact sheets for the pilot: page 1 of each file, 4 x 3 to a sheet, with its id, producer, layout
and special values written under it. A person reads the sheets to check that each label is true and
that the truth holds each visible string. Usage: python3 sheets.py CORPUS OUT_DIR"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw

corpus, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
rows = [json.loads(p.read_text()) for p in sorted((corpus / "files").glob("*.json"))]
DEFAULT = dict(fonts="standard", hidden="none", geometry="upright", interactive="none", structure="classic",
               encryption="none", size="normal", damage="none")
W, H, COLS, ROWS = 420, 594, 4, 3
tiles = []
for r in rows:
    if r["expected"] in ("damaged",) or r["encryption"] == "user-password" or r["size"] != "normal":
        continue
    label = f"{r['id']} {r['producer']} {r['layout']} {r['script']}"
    special = " ".join(f"{k}={v}" for k, v in DEFAULT.items() if r.get(k) not in (v, None) and k != "structure")
    with tempfile.TemporaryDirectory() as d:
        pdf = corpus / "files" / f"{r['id']}.pdf"
        p = subprocess.run(["pdftoppm", "-f", "1", "-l", "1", "-r", "40", "-png", "-opw", "owner1", str(pdf), f"{d}/p"],
                           capture_output=True)
        pngs = list(Path(d).glob("p*.png"))
        img = Image.open(pngs[0]).convert("RGB") if pngs else Image.new("RGB", (W, H), "#fdd")
    img.thumbnail((W, H - 40))
    tile = Image.new("RGB", (W, H), "white")
    tile.paste(img, (0, 0))
    dr = ImageDraw.Draw(tile)
    dr.text((4, H - 38), label[:64], fill="black")
    dr.text((4, H - 22), special[:64], fill="#a00")
    tiles.append(tile)
for n in range(0, len(tiles), COLS * ROWS):
    sheet = Image.new("RGB", (W * COLS, H * ROWS), "#888")
    for i, t in enumerate(tiles[n:n + COLS * ROWS]):
        sheet.paste(t, ((i % COLS) * W, (i // COLS) * H))
    sheet.save(out / f"sheet-{n // (COLS * ROWS):03d}.png")
print(len(tiles), "tiles")
