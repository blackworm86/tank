"""Draws the three framing mannequins of design/ritratti.md (narrow, medium, wide skull) for the Gemini prompts.

    python tools/ritratti/manichini.py

Each is 40 x 71, the director's test portrait's framing: crown on row 9, eyes on row 32, nose tip 41, mouth 45,
chin 53, shoulders from 56; grey on flat magenta, eye, nose and mouth marked. Writes
design/ritratti/riferimento/manichino-<name>.png (1:1) and manichino-<name>-16x.png (for Gemini), and the skulls'
anchors to design/ritratti/riferimento/crani.json.
"""

import json
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "design" / "ritratti" / "riferimento"
W, H = 40, 71
MAG, HEAD, BODY, LINE, MARK = (255, 0, 255), (158, 158, 158), (112, 112, 112), (58, 58, 58), (36, 36, 36)
CROWN, EYE, NOSE, MOUTH, CHIN = 9, 32, 41, 45, 53

# half-widths of the medium skull, row by row (the test portrait's head); the others add `d` from the temples down
MEDIUM = {9: 5, 10: 7, 11: 9, 12: 10, 13: 11, 14: 12, 15: 13, 16: 13}
MEDIUM.update({y: 14 for y in range(17, 40)})
MEDIUM.update({40: 13, 41: 13, 42: 13, 43: 12, 44: 12, 45: 11, 46: 11, 47: 10, 48: 10, 49: 9, 50: 8, 51: 7,
               52: 6, 53: 5})
# name: (extra half-width of skull and jaw, neck half-width, shoulders' half-width at row 56)
SKULLS = {"stretto": (-2, 5, 8), "medio": (0, 6, 10), "largo": (2, 8, 12)}


def half(y, d):
    """The skull's half-width on row `y`, `d` pixels wider a side than the medium one (the crown less)."""
    h = MEDIUM[y]
    grow = d if y >= 14 else round(d * (y - CROWN) / (14 - CROWN))
    return max(1, h + grow)


def draw(d, neck, shoulders):
    """One mannequin and its anchors."""
    im = Image.new("RGB", (W, H), MAG)
    px = im.load()

    def put(x, y, c):
        if 0 <= x < W and 0 <= y < H:
            px[x, y] = c

    for y in range(56, H):
        h = min(20, shoulders + (y - 56) * 4)
        for x in range(20 - h, 20 + h):
            put(x, y, BODY)
    for y in range(48, 60):
        for x in range(20 - neck, 20 + neck):
            put(x, y, HEAD)
    for y in MEDIUM:
        h = half(y, d)
        for x in range(20 - h, 20 + h):
            put(x, y, HEAD)
    temple = half(24, d)
    for y in range(31, 42):
        inset = 1 if y in (31, 41) else 0
        for x in (20 - temple - 2 + inset, 20 - temple - 1):
            put(x, y, HEAD)
        for x in (20 + temple, 20 + temple + 1 - inset):
            put(x, y, HEAD)
    src = im.copy().load()
    for y in range(H):
        for x in range(W):
            if src[x, y] != MAG and any(
                0 <= x + dx < W and 0 <= y + dy < H and src[x + dx, y + dy] == MAG
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
            ):
                px[x, y] = LINE
    for x in range(20 - neck, 20 + neck):
        if px[x, 59] == HEAD:
            px[x, 59] = LINE
    for x in list(range(11, 15)) + list(range(26, 30)):
        px[x, EYE] = MARK
    px[19, NOSE] = px[20, NOSE] = MARK
    for x in range(16, 24):
        px[x, MOUTH] = MARK
    anchors = {"crown": CROWN, "eye": EYE, "nose": NOSE, "mouth": MOUTH, "chin": CHIN,
               "temple": [20 - temple, 20 + temple - 1], "ears": [20 - temple - 2, 20 + temple + 1],
               "jaw": [20 - half(50, d), 20 + half(50, d) - 1], "neck": [20 - neck, 20 + neck - 1]}
    return im, anchors


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    table = {}
    for name, (d, neck, shoulders) in SKULLS.items():
        im, anchors = draw(d, neck, shoulders)
        im.save(OUT / f"manichino-{name}.png")
        im.resize((W * 16, H * 16), Image.NEAREST).save(OUT / f"manichino-{name}-16x.png")
        table[name] = anchors
    (OUT / "crani.json").write_text(json.dumps(table, indent=1), encoding="utf8")


if __name__ == "__main__":
    main()
