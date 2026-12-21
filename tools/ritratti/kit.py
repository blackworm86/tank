"""Builds the portraits' kit the game reads (design/ritratti.md): every head and piece, 40 x 71, in one file.

    python tools/ritratti/kit.py

Reads:
- the heads cleaned by pulisci.py, `design/ritratti/puliti/<code>.png` (codes of scrivi_prompt.H: F01 ... M12);
- the director's pieces cut by `fogli.py taglia`: headgear and hair on each skull, `design/ritratti/pezzi/<code>-<skull>.png`
  (A1 ... B10, medio and largo); the face pieces, marks and wounds once, on the medium face, `<code>.png` (D1 ... E7,
  G1-G4, one wound a degree of health); the beards once per expression, `<code>-<expr>.png` (C1 ... C6, expr `neutra`
  for the neutral face): the game shows the beard of the face it shows;
- each head's expressions cleaned by `pulisci.py --espressione`, `design/ritratti/espressioni/<head>-<expr>.png`
  (expr: sx, dx, chiusi, dolore, urlo, ghigno, paura), only the zone that changes, the rest transparent;
- for what is still missing, provisional pieces: the helmet of the director's test portrait and a few drawn here by
  code (hair, cap, bandana, stubble, beard, glasses, scar, dirt, wounds), all on the medium skull. A head without
  its expressions gets the game's own: eyelids, pupils moved, the mouth opened.

Writes `assets/ui/ritratti/kit.rgba` (the pictures' RGBA bytes one after the other, 40 x 71 each), `kit.json` (what
each is, in the same order) and every picture as `assets/ui/ritratti/<code>-<skull>.png` to look at.

The pieces are drawn on the mannequins, the heads by Gemini each a little different: each head (`frame`) and each
mannequin (`mannequins`) gets its marks, so the game can carry the pieces that follow the head (`fit`: hair,
headgear, beards, the face cover) from the mannequin onto it: the skull's top, the brows, the chin, and the outline
row by row the pieces follow (design/ritratti.md §8, the director's reports of 21 December).

Layers (kit.json `layer`): head, mark, wound, expression, beard, hair, face, headgear. Modes: `paint` is drawn over; `shade` is a grey
picture that darkens (under 128) or lightens (over 128) the skin under it. Hair and beards are drawn medium brown
(`recolor`): the game recolours them by brightness.

Only Pillow.
"""

import json
import random
import sys
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scrivi_prompt  # noqa: E402  (the heads' and pieces' tables)

ROOT = HERE.parents[1]
REF = ROOT / "design" / "ritratti" / "riferimento"
HEADS = ROOT / "design" / "ritratti" / "puliti"
PIECES = ROOT / "design" / "ritratti" / "pezzi"
OUT = ROOT / "assets" / "ui" / "ritratti"
W, H = 40, 71
MAG = (255, 0, 255)
LAYER = {"A": "headgear", "B": "hair", "C": "beard", "D": "face", "E": "mark", "G": "wound"}
EXPRESSIONS = ["sx", "dx", "chiusi", "dolore", "urlo", "ghigno", "paura"]
EXPR = ROOT / "design" / "ritratti" / "espressioni"
AGE = {"giovane": "young", "adulta": "adult", "adulto": "adult", "anziana": "old", "anziano": "old"}
BUILD = {"magra": "thin", "magro": "thin", "media": "average", "medio": "average", "robusta": "heavy", "robusto": "heavy"}
# each head's skull is scrivi_prompt.HEAD_SKULL, medio or largo (the director, 16 December: no narrow skull)
# a headgear's brim: its lowest row over the face's middle columns (hair above it is hidden under the headgear)
BRIM_X = range(14, 26)
# marks Gemini drew in the mannequin's greys (a burn, soot): painted on a skin they turn lilac, so they become shades,
# their brightness against the mannequin's skin darkening or lightening each head's own skin
SHADED = {"E3", "E7"}
BROWN = [(46, 30, 20), (72, 48, 30), (104, 70, 44), (136, 96, 62), (166, 124, 84)]


def blank():
    """A transparent 40 x 71 picture."""
    return Image.new("RGBA", (W, H), (0, 0, 0, 0))


def mannequin_mask(skull="medio"):
    """The set of (x, y) of the mannequin's head and neck (not the shirt, not the background)."""
    m = Image.open(REF / f"manichino-{skull}.png").convert("RGB")
    return {(x, y) for y in range(56) for x in range(W) if m.getpixel((x, y)) != MAG}


def outline(img, col=(34, 22, 14, 255)):
    """`img` with its outer pixels darkened to an outline."""
    out = img.copy()
    for y in range(H):
        for x in range(W):
            if img.getpixel((x, y))[3] and any(
                not (0 <= x + dx < W and 0 <= y + dy < H) or img.getpixel((x + dx, y + dy))[3] == 0
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))
            ):
                out.putpixel((x, y), col)
    return out


def shade(v, a=255):
    """A shade pixel: `v` under 128 darkens, over 128 lightens."""
    return (v, v, v, a)


# --------------------------------------------------------------------------------------------- provisional pieces
def helmet():
    """The director's test helmet: rows 0-24 of the test portrait; its brim is row 24."""
    ref = Image.open(REF / "ritratto-prova-16x.png").convert("RGB").resize((W, H), Image.NEAREST)
    img = blank()
    for y in range(25):
        for x in range(W):
            c = ref.getpixel((x, y))
            if c != MAG:
                img.putpixel((x, y), c + (255,))
    return img, 24


def skull_cover(top, bottom, grow, colour_at):
    """Pixels over the mannequin's skull from row `top` to `bottom`, `grow` pixels outside its outline."""
    mask = mannequin_mask()
    img = blank()
    for y in range(top - grow, bottom + 1):
        for x in range(W):
            near = any((x + dx, y + dy) in mask for dx in range(-grow, grow + 1) for dy in range(-grow, grow + 1))
            if near and y <= bottom:
                img.putpixel((x, y), colour_at(x, y))
    return outline(img)


def cap():
    """A dark grey knitted cap, ribbed, its folded edge lighter."""
    def col(x, y):
        base = 70 if y < 18 else 92
        rib = 10 if x % 2 else -6
        return (base + rib, base + rib + 2, base + rib + 6, 255)
    return skull_cover(8, 21, 1, col), 21


def bandana():
    """A red bandana over the skull, its knot's tails behind the right ear."""
    rng = random.Random(6)

    def col(x, y):
        k = 1.0 - (x - 8) / 60 + rng.uniform(-0.06, 0.06)
        return (int(170 * k), int(36 * k), int(30 * k), 255)
    img = skull_cover(8, 20, 1, col)
    for x, y in ((34, 21), (35, 22), (35, 23), (36, 24), (34, 22), (36, 25)):
        img.putpixel((x, y), (120, 24, 20, 255))
    return outline(img), 20


def hair(kind):
    """Provisional hair, medium brown: crew cut, fringe or long."""
    rng = random.Random(len(kind))

    def col(x, y):
        return BROWN[min(4, max(0, 3 - (y - 8) // 4 + rng.choice((-1, 0, 0, 1)) - (1 if x > 26 else 0)))] + (255,)
    if kind == "crew":
        return skull_cover(9, 19, 1, col)
    if kind == "fringe":
        img = skull_cover(9, 19, 1, col)
        for y in range(20, 25):
            for x in range(8, 20 - (y - 20) * 2):
                img.putpixel((x, y), col(x, y))
        return outline(img)
    img = skull_cover(8, 20, 2, col)
    for y in range(20, 58):
        for x in list(range(2, 7)) + list(range(33, 38)):
            if y > 50 and (x in (2, 37)):
                continue
            img.putpixel((x, y), col(x, 12 + y // 6))
    return outline(img)


def stubble():
    """A shade: a few days' stubble on the lower face (darker every other pixel)."""
    img = blank()
    for y in range(40, 54):
        for x in range(8, 32):
            if (x + y) % 2 == 0 and not (y in (44, 45, 46) and 16 <= x <= 23):
                img.putpixel((x, y), shade(92))
    return img


def beard():
    """A short full beard and moustache, medium brown; the mouth left open."""
    img = blank()
    mask = mannequin_mask()
    for y in range(41, 56):
        for x in range(W):
            if (x, y) in mask or (x, y - 1) in mask:
                if y < 47 and 8 < x < 31 and not (y == 43 and 15 < x < 24):
                    if y in (44, 45, 46) and 16 <= x <= 23:
                        continue
                    if y < 43 and not 14 <= x <= 25:
                        continue
                img.putpixel((x, y), BROWN[2 if (x + y) % 3 else 1] + (255,))
    return outline(img)


def glasses(dark):
    """Round glasses (`dark`: sunglasses) on the eye rows."""
    img = blank()
    frame = (40, 40, 44, 255)
    for cx in (12, 27):
        for y in range(29, 36):
            for x in range(cx - 4, cx + 5):
                edge = y in (29, 35) or x in (cx - 4, cx + 4)
                if edge and not ((y in (29, 35)) and x in (cx - 4, cx + 4)):
                    img.putpixel((x, y), frame)
                elif not edge and dark:
                    img.putpixel((x, y), (24, 26, 30, 255) if y > 30 else (70, 80, 96, 255))
    for x in range(17, 23):
        img.putpixel((x, 31), frame)
    for x in list(range(4, 8)) + list(range(32, 36)):
        img.putpixel((x, 31), frame)
    return img


def scar():
    """A shade: a pale scar down the right cheek."""
    img = blank()
    for i, y in enumerate(range(35, 48)):
        img.putpixel((27 + i // 4, y), shade(180))
    return img


def dirt():
    """A shade: soot on the forehead and the cheeks."""
    rng = random.Random(7)
    img = blank()
    for cx, cy, r in ((14, 22, 3), (28, 38, 3), (10, 40, 2)):
        for y in range(cy - r, cy + r + 1):
            for x in range(cx - r, cx + r + 1):
                if (x - cx) ** 2 + (y - cy) ** 2 <= r * r and rng.random() < 0.7:
                    img.putpixel((x, y), shade(rng.choice((80, 96, 104))))
    return img


def wound(n):
    """Provisional wound `n` (1-4): scratches, then a bruise and a cut, then blood, then a lot of it."""
    rng = random.Random(40 + n)
    img = blank()
    for _ in range(3 + n * 2):
        x, y = rng.randint(9, 29), rng.randint(18, 50)
        for k in range(rng.randint(2, 4)):
            img.putpixel((min(W - 1, x + k), min(H - 1, y + k // 2)), shade(84))
    if n >= 2:
        for y in range(24, 30):
            for x in range(26, 31):
                if (x - 28) ** 2 + (y - 27) ** 2 <= 6:
                    img.putpixel((x, y), (92, 52, 88, 120))
        for k in range(5):
            img.putpixel((11 + k, 38 + k // 2), (150, 24, 20, 255))
    if n >= 3:
        for x0 in (14, 22):
            for y in range(14, 14 + rng.randint(8, 16) + (n - 3) * 10):
                img.putpixel((x0 + (y % 3 == 0), y), (128, 16, 14, 255) if y % 4 else (170, 30, 24, 255))
    if n >= 4:
        for y in range(40, 54):
            for x in range(10, 30):
                if rng.random() < 0.18:
                    img.putpixel((x, y), (120, 14, 12, 255))
    return img


def provisional():
    """The provisional pieces: (code, picture, mode, brim or None, recolor)."""
    h, hb = helmet()
    c, cb = cap()
    b, bb = bandana()
    return [
        ("A1", h, "paint", hb, False),
        ("A3", c, "paint", cb, False),
        ("A6", b, "paint", bb, False),
        ("B1", hair("crew"), "paint", None, True),
        ("B2", hair("fringe"), "paint", None, True),
        ("B6", hair("long"), "paint", None, True),
        ("C1", stubble(), "shade", None, False),
        ("C2", beard(), "paint", None, True),
        ("D1", glasses(False), "paint", None, False),
        ("D2", glasses(True), "paint", None, False),
        ("E1", scar(), "shade", None, False),
        ("E7", dirt(), "shade", None, False),
    ] + [(f"G{n}", wound(n), "paint", None, False) for n in range(1, 5)]


# ------------------------------------------------------------------------------------------------------- the kit
def as_shade(img, skull="medio"):
    """A mark drawn on the mannequin turned into a shade: each pixel's brightness over the mannequin's own there,
    128 for the same, under 128 darker."""
    man = Image.open(REF / f"manichino-{skull}.png").convert("RGB")
    luma = lambda c: (c[0] * 3 + c[1] * 6 + c[2]) / 10
    out = blank()
    for y in range(H):
        for x in range(W):
            c = img.getpixel((x, y))
            if c[3]:
                v = max(0, min(255, round(128 * luma(c) / max(1, luma(man.getpixel((x, y)))))))
                out.putpixel((x, y), shade(v, c[3]))
    return out


# the pieces that follow the head's shape; the glasses and the marks stay where the eyes and the skin are
FIT_LAYERS = {"hair", "headgear", "beard"}
FIT_CODES = {"D5"}
# the mannequins' chin: the row where their jaw meets the neck (they have no shadow under it)
MANNEQUIN_CHIN = 51
# a chin's two sides where the jaw ends, the same on every face
CHIN_EDGES = (13, 26)


def luma(c):
    """A colour's brightness."""
    return (c[0] * 3 + c[1] * 6 + c[2]) / 10


def frame(img, mannequin=False):
    """The marks of a head (or a mannequin, its non-magenta pixels): its skull's top row, its brows' row, its chin's
    row and, row by row, the left and right edge the pieces follow (`edges`): the head's outline down to three rows
    over the chin, then the jaw narrowing to CHIN_EDGES at the chin, then below it the lower face's width (long hair
    and beards hang by the face, not by the collar)."""
    if mannequin:
        solid = [[img.getpixel((x, y))[:3] != MAG for x in range(W)] for y in range(H)]
    else:
        solid = [[img.getpixel((x, y))[3] > 0 for x in range(W)] for y in range(H)]
    rows = [(row.index(True), W - 1 - row[::-1].index(True)) if any(row) else None for row in solid]
    top = next(y for y in range(H) if rows[y])
    if mannequin:
        chin, brow = MANNEQUIN_CHIN, None
    else:
        # the chin: the shadow under it, in the middle columns, below the lit chin (rows 49-52)
        col = [sum(luma(img.getpixel((x, y))) for x in range(17, 23)) / 6 for y in range(H)]
        lit = max(col[49:53])
        chin = next((y for y in range(51, 59) if col[y] < 0.8 * lit), 53)
        # the brows: the first row darker than the forehead over the eyes' columns
        eyes = list(range(10, 16)) + list(range(24, 31))
        fore = [luma(img.getpixel((x, y))) for y in range(18, 22) for x in range(12, 28) if solid[y][x]]
        fore = sum(fore) / len(fore)
        brow = next((y for y in range(22, 33) if sum(luma(img.getpixel((x, y))) for x in eyes) / len(eyes) < 0.78 * fore), 27)
    low = chin - 3
    edges = []
    for y in range(H):
        if y < top:
            e = rows[min(top + 2, low)]
        elif y <= low:
            e = rows[y]
        elif y <= chin:
            t = (y - low) / (chin - low)
            e = tuple(round(a + (b - a) * t) for a, b in zip(rows[low], CHIN_EDGES))
        else:
            e = rows[low]
        edges.append(list(e))
    return {"top": top, "brow": brow, "chin": chin, "edges": edges}


def brim(img):
    """A headgear's brim row: the lowest opaque row over the face's middle columns above the eyes, or None."""
    rows = [y for y in range(32) for x in BRIM_X if img.getpixel((x, y))[3]]
    return max(rows) if rows else None


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    items, pics = [], []
    for code, sex, age, build, origin, *_ in scrivi_prompt.H:
        f = HEADS / f"{code}.png"
        if not f.exists():
            continue
        b = BUILD[build]
        pic = Image.open(f).convert("RGBA")
        items.append({"code": code, "layer": "head", "mode": "paint", "skull": scrivi_prompt.HEAD_SKULL[code],
                      "sex": "F" if code[0] == "F" else "M", "age": AGE[age.split(",")[0]], "build": b, "origin": origin,
                      "provisional": False, "frame": frame(pic)})
        pics.append(pic)
    names = {it[0]: it for g in scrivi_prompt.GROUPS for it in g[3]}
    beards = {b[0] for b in scrivi_prompt.BEARDS}
    done = set()
    files = sorted(PIECES.glob("*.png")) if PIECES.exists() else []
    for f in files:
        code, _, skull = f.stem.partition("-")
        if code not in names:
            continue
        g = code[0]
        img = Image.open(f).convert("RGBA")
        if code in SHADED:
            img = as_shade(img)
        items.append({"code": code, "layer": LAYER[g], "mode": "shade" if code in SHADED else "paint", "skull": skull or "medio",
                      "recolor": g == "B", "brim": brim(img) if g == "A" else None, "provisional": False,
                      "fit": LAYER[g] in FIT_LAYERS or code in FIT_CODES})
        pics.append(img)
        done.add(code)
    # the beards: the neutral one first (the one a recipe picks), then one per expression
    order = {"neutra": -1, **{e: i for i, e in enumerate(EXPRESSIONS)}}
    for f in sorted((f for f in files if f.stem.partition("-")[0] in beards), key=lambda f: (f.stem.partition("-")[0], order.get(f.stem.partition("-")[2], 99))):
        code, _, expr = f.stem.partition("-")
        if expr not in order:
            continue
        items.append({"code": code, "layer": "beard", "mode": "paint", "skull": "medio", "recolor": True, "brim": None,
                      "expr": None if expr == "neutra" else expr, "provisional": False, "fit": True})
        pics.append(Image.open(f).convert("RGBA"))
        done.add(code)
    for f in sorted(EXPR.glob("*.png")) if EXPR.exists() else []:
        head, _, expr = f.stem.partition("-")
        skull = next((i["skull"] for i in items if i["layer"] == "head" and i["code"] == head), None)
        if skull is None or expr not in EXPRESSIONS:
            continue
        items.append({"code": head, "layer": "expression", "mode": "paint", "skull": skull, "expr": expr, "provisional": False})
        pics.append(Image.open(f).convert("RGBA"))
    for code, img, mode, brim_row, recolor in provisional():
        if code in done:
            continue
        items.append({"code": code, "layer": LAYER[code[0]], "mode": mode, "skull": "medio", "recolor": recolor,
                      "brim": brim_row, "provisional": True})
        pics.append(img)
    for it, img in zip(items, pics):
        img.save(OUT / (f"{it['code']}-{it['expr']}.png" if it.get("expr") else f"{it['code']}-{it['skull']}.png"))
    (OUT / "kit.rgba").write_bytes(b"".join(p.tobytes() for p in pics))
    mannequins = {s: frame(Image.open(REF / f"manichino-{s}.png").convert("RGB"), mannequin=True) for s in ("medio", "largo")}
    (OUT / "kit.json").write_text(json.dumps({"w": W, "h": H, "mannequins": mannequins, "items": items}, indent=1, ensure_ascii=False), encoding="utf8")
    print(f"{len(items)} pezzi: {sum(1 for i in items if i['layer'] == 'head')} teste")


if __name__ == "__main__":
    main()
