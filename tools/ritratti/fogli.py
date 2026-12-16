"""Sprite sheets for the Gemini portraits (design/ritratti.md § Fogli): fewer, fuller pictures than one per face.

    python tools/ritratti/fogli.py modelli
    python tools/ritratti/fogli.py taglia facce F01 foglio-F01.png
    python tools/ritratti/fogli.py taglia tre A1 foglio-A1.png

Two layouts, both 1344 x 756 (Gemini's 16:9), each cell framed by a 4 px black line on light grey:

- `tre`: three busts of 40 x 71 side by side, 10 px a portrait pixel: the narrow, the medium and the wide
  skull's mannequin (a head sheet draws three new people, a piece sheet one piece on the three skulls);
- `ritratti`: four whole portraits of 40 x 71, 2 x 2 in Gemini's 9:16 (756 x 1344), 8 px a pixel: a head's
  expressions on two sheets, `a` (sx, dx, chiusi, dolore) and `b` (urlo, ghigno, paura, the fourth left neutral), for
  when the director wants each cell to show the whole head;
- `facce`: eight faces of 32 x 42 (the portrait's columns 4-35, rows 16-57), 8 px a pixel, 4 x 2: an expression
  sheet repeats a head's neutral face in all eight cells and Gemini changes cells 2-8; a marks sheet repeats the
  medium mannequin's face.

`modelli` writes the templates to design/ritratti/riferimento/foglio-*.png (the expression templates for every
cleaned head in design/ritratti/puliti/). `taglia` reads a sheet Gemini returned: finds each cell's frame near its
place (where the grey gutter stops: Gemini drifts a little), reads the cell's blocks like pulisci.py and writes
- ritratti + <head>-a / <head>-b: that sheet's expression patches, as below;
- facce + a head code: the seven expression patches, design/ritratti/espressioni/<head>-<expr>.png, each what differs
  from the cleaned head;
- facce + `segni1`/`segni2`: the eight marks of a D/E/G sheet, design/ritratti/pezzi/<code>.png;
- tre + a piece code: the piece on each skull, design/ritratti/pezzi/<code>-<skull>.png;
- tre + `teste<n>`: the three heads of head sheet n (scrivi_prompt.head_sheets), design/ritratti/puliti/<code>.png
  and <code>-card.png;
and a check picture beside the sheet (<sheet>-celle.png) with the found cells outlined.

Pillow and numpy.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pulisci  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
RIT = ROOT / "design" / "ritratti"
REF = RIT / "riferimento"
W, H = 1344, 756
VW, VH = 756, 1344  # the vertical sheet of four whole portraits
FRAME, GREY, MAG = 4, (210, 210, 210), (255, 0, 255)
SKULLS = ["stretto", "medio", "largo"]
EXPR = ["sx", "dx", "chiusi", "dolore", "urlo", "ghigno", "paura"]
# the marks sheets: cell order
MARKS = {"segni1": ["D1", "D2", "D3", "D4", "D5", "E1", "E2", "E3"],
         "segni2": ["E4", "E5", "E6", "E7", "G1", "G2", "G3", "G4"]}
# the face crop of the 40 x 71 portrait (left, top, right, bottom)
FACE = (4, 16, 36, 58)


def layout(kind):
    """(cells as (left, top, right, bottom) in sheet pixels, grid width, grid height, pixel size)."""
    if kind == "ritratti":  # four whole portraits, 2 x 2, in Gemini's 9:16 (756 x 1344), 8 px a pixel
        s, gw, gh = 8, 40, 71
        cw, ch, gx, gy = gw * s, gh * s, 36, 64
        x0, y0 = (VW - 2 * cw - gx) // 2, (VH - 2 * ch - gy) // 2
        return ([(x0 + c * (cw + gx), y0 + r * (ch + gy), x0 + c * (cw + gx) + cw, y0 + r * (ch + gy) + ch)
                 for r in range(2) for c in range(2)], gw, gh, s)
    if kind == "tre":
        s, gw, gh = 10, 40, 71
        cw, ch, gap = gw * s, gh * s, 24
        x0, y0 = (W - 3 * cw - 2 * gap) // 2, (H - ch) // 2
        return [(x0 + i * (cw + gap), y0, x0 + i * (cw + gap) + cw, y0 + ch) for i in range(3)], gw, gh, s
    s, gw, gh = 8, FACE[2] - FACE[0], FACE[3] - FACE[1]
    cw, ch, gx, gy = gw * s, gh * s, 48, 36
    x0, y0 = (W - 4 * cw - 3 * gx) // 2, (H - 2 * ch - gy) // 2
    return ([(x0 + c * (cw + gx), y0 + r * (ch + gy), x0 + c * (cw + gx) + cw, y0 + r * (ch + gy) + ch)
             for r in range(2) for c in range(4)], gw, gh, s)


def size(kind):
    """A sheet's size in pixels."""
    return (VW, VH) if kind == "ritratti" else (W, H)


# the whole-portrait expression sheets of a head: the expressions of each sheet's cells, None = left as it is
FULL = {"a": ["sx", "dx", "chiusi", "dolore"], "b": ["urlo", "ghigno", "paura", None]}


def on_magenta(img):
    """An RGBA portrait flattened on magenta."""
    img = img.convert("RGBA")
    out = Image.new("RGB", img.size, MAG)
    out.paste(img, mask=img.split()[3])
    return out


def template(kind, pictures):
    """A sheet: each grid-size picture in its cell, scaled up, framed."""
    cells, _, _, s = layout(kind)
    out = Image.new("RGB", size(kind), GREY)
    for (l, t, r, b), pic in zip(cells, pictures):
        out.paste((0, 0, 0), (l - FRAME, t - FRAME, r + FRAME, b + FRAME))
        out.paste(pic.resize((pic.width * s, pic.height * s), Image.NEAREST), (l, t))
    return out


def modelli():
    """Writes every template."""
    men = [Image.open(REF / f"manichino-{k}.png").convert("RGB") for k in SKULLS]
    template("tre", men).save(REF / "foglio-tre-crani.png")
    template("facce", [men[1].crop(FACE)] * 8).save(REF / "foglio-segni.png")
    print("foglio-tre-crani foglio-segni")
    for p in sorted((RIT / "puliti").glob("[FM][0-9][0-9].png")):
        template("facce", [on_magenta(Image.open(p)).crop(FACE)] * 8).save(REF / f"foglio-espressioni-{p.stem}.png")
        template("ritratti", [on_magenta(Image.open(p))] * 4).save(REF / f"foglio-ritratti-{p.stem}.png")
        print("foglio-espressioni e foglio-ritratti", p.stem)


def run(profile, centre, need):
    """The first and last index of the run of `profile` values >= `need` that holds `centre`."""
    lo = hi = centre
    while lo > 0 and profile[lo - 1] >= need:
        lo -= 1
    while hi < len(profile) - 1 and profile[hi + 1] >= need:
        hi += 1
    return lo, hi


def locate(filled, cell):
    """The cell's inner rectangle in a sheet Gemini drew: the block of non-grey pixels (frame and picture) around
    the template place, less the frame."""
    l, t, r, b = cell
    cx, cy = (l + r) // 2, (t + b) // 2
    vx = filled[t + (b - t) // 4:b - (b - t) // 4, :].mean(axis=0)
    hy = filled[:, l + (r - l) // 4:r - (r - l) // 4].mean(axis=1)
    x0, x1 = run(vx, cx, 0.6)
    y0, y1 = run(hy, cy, 0.6)
    return x0 + FRAME, y0 + FRAME, x1 + 1 - FRAME, y1 + 1 - FRAME


def read_cells(path, kind):
    """Each cell of a returned sheet as a grid-size RGBA picture (magenta transparent), the found rectangles and
    the sheet."""
    src = Image.open(path).convert("RGB")
    if src.size != size(kind):
        src = src.resize(size(kind), Image.LANCZOS)
    filled = (np.abs(np.asarray(src).astype(int) - GREY).max(axis=2) > 28).astype(float)
    cells, gw, gh, _ = layout(kind)
    found = [locate(filled, c) for c in cells]
    return [pulisci.downsample(src, box, gw, gh) for box in found], found, src


def diff(img, base, threshold):
    """The pixels of `img` that differ from `base` by more than `threshold` (RGB distance), the rest transparent."""
    out = Image.new("RGBA", img.size, (0, 0, 0, 0))
    for y in range(img.height):
        for x in range(img.width):
            c = img.getpixel((x, y))
            if c[3] and sum((p - q) ** 2 for p, q in zip(c[:3], base.getpixel((x, y))[:3])) ** 0.5 > threshold:
                out.putpixel((x, y), c)
    return out


def full(face):
    """A face crop put back at its place in a transparent 40 x 71 picture."""
    out = Image.new("RGBA", (pulisci.GRID_W, pulisci.GRID_H), (0, 0, 0, 0))
    out.paste(face, FACE[:2])
    return out


def check(src, found, path):
    """Writes the sheet with the found cells outlined in green, beside it."""
    out = src.copy()
    for l, t, r, b in found:
        for box in ((l - 2, t - 2, r + 2, t), (l - 2, b, r + 2, b + 2), (l - 2, t, l, b), (r, t, r + 2, b)):
            out.paste((0, 255, 0), box)
    out.save(path.with_name(path.stem + "-celle.png"))


def taglia(kind, code, path, threshold=48.0, colors=24):
    """Cuts a returned sheet into the pictures `code` names (see the module doc); returns their names."""
    cells, found, src = read_cells(path, kind)
    check(src, found, path)
    if kind == "facce" and code in MARKS:
        man = full(Image.open(REF / "manichino-medio.png").convert("RGBA").crop(FACE))
        out = RIT / "pezzi"
        out.mkdir(parents=True, exist_ok=True)
        for name, c in zip(MARKS[code], cells):
            pulisci.quantize(diff(full(c), man, threshold), 16).save(out / f"{name}.png")
        return MARKS[code]
    if kind == "ritratti":  # code = <head>-a or <head>-b
        hcode, part = code.split("-")
        head = Image.open(RIT / "puliti" / f"{hcode}.png").convert("RGBA")
        out = RIT / "espressioni"
        out.mkdir(parents=True, exist_ok=True)
        names = []
        for name, c in zip(FULL[part], cells):
            if name:
                pulisci.quantize(diff(c, head, threshold), colors).save(out / f"{hcode}-{name}.png")
                names.append(f"{hcode}-{name}")
        return names
    if kind == "facce":
        head = Image.open(RIT / "puliti" / f"{code}.png").convert("RGBA")
        out = RIT / "espressioni"
        out.mkdir(parents=True, exist_ok=True)
        for name, c in zip(EXPR, cells[1:]):
            pulisci.quantize(diff(full(c), head, threshold), colors).save(out / f"{code}-{name}.png")
        return [f"{code}-{e}" for e in EXPR]
    if code.startswith("teste"):
        import scrivi_prompt
        trio = [h[0] for h in scrivi_prompt.head_sheets()[int(code[5:]) - 1]]
        out = RIT / "puliti"
        for name, c in zip(trio, cells):
            d = pulisci.quantize(c, colors)
            d.save(out / f"{name}.png")
            d.crop((0, pulisci.CARD_TOP, pulisci.CARD_W, pulisci.CARD_TOP + pulisci.CARD_H)).save(out / f"{name}-card.png")
        return trio
    out = RIT / "pezzi"
    out.mkdir(parents=True, exist_ok=True)
    for k, c in zip(SKULLS, cells):
        man = Image.open(REF / f"manichino-{k}.png").convert("RGBA")
        pulisci.quantize(diff(c, man, threshold), 16).save(out / f"{code}-{k}.png")
    return [f"{code}-{k}" for k in SKULLS]


if __name__ == "__main__":
    if sys.argv[1:2] == ["modelli"]:
        modelli()
    elif sys.argv[1:2] == ["taglia"] and len(sys.argv) == 5:
        print(" ".join(taglia(sys.argv[2], sys.argv[3], Path(sys.argv[4]))))
    else:
        print(__doc__)
