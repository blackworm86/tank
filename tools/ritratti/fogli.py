"""Sprite sheets for the Gemini portraits (design/ritratti.md § 9): the 51 sheets of the director's procedure.

    python tools/ritratti/fogli.py modelli [sheet names]
    python tools/ritratti/fogli.py taglia <sheet name> <picture from Gemini>

The sheets and their cells are `scrivi_prompt.sheet_plan()`; each has a name (teste-stretto-1, espr-F02, copricapi-1,
capelli-3, barba-C1, segni1, ...). Two layouts, each cell framed by a 4 px black line on light grey:

- `ritratti` («ritratto intero»): four portraits of 40 x 71, 2 x 2, in Gemini's vertical 9:16 (756 x 1344), 8 px a
  portrait pixel: the heads (each cell the mannequin of its skull, or a head already drawn) and the pieces on the
  head (each cell the mannequin of the piece's skull);
- `facce` («solo viso»): eight faces of 32 x 42 (the portrait's columns 4-35, rows 16-57), 4 x 2, in 16:9
  (1344 x 756), 8 px a pixel: a head's expressions (its neutral face eight times; cell 1 stays neutral) and the face
  pieces (the medium mannequin's face eight times) and the beards (the medium mannequin's face with the mouth of
  each of the eight expressions marked, MOUTHS). The game pastes a face on the whole head.

`modelli` writes the sheets to attach, design/ritratti/riferimento/foglio-<name>.png (an expression sheet only once
its head is cleaned, design/ritratti/puliti/<head>.png). `taglia` reads the picture Gemini returned: finds each cell
where the grey gutter stops (Gemini drifts and rescales a little), reads its blocks like pulisci.py and writes
- heads: design/ritratti/puliti/<code>.png (40 x 71) and <code>-card.png (rows 12-55, the squad card's 40 x 44);
- pieces: design/ritratti/pezzi/<code>-<skull>.png, what differs from the mannequin;
- expressions: design/ritratti/espressioni/<head>-<expression>.png, what differs from the head;
- beards: design/ritratti/pezzi/<code>-<expression>.png (neutra for cell 1), what differs from its cell's face;
- face pieces: design/ritratti/pezzi/<code>.png, what differs from the medium mannequin;
and a check picture beside the picture (<picture>-celle.png) with the found cells outlined.

Pillow and numpy.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pulisci  # noqa: E402
import scrivi_prompt as sp  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
RIT = ROOT / "design" / "ritratti"
REF = RIT / "riferimento"
FRAME, GREY, MAG = 4, (210, 210, 210), (255, 0, 255)
# the face crop of the 40 x 71 portrait (left, top, right, bottom)
FACE = (4, 16, 36, 58)
SIZE = {"ritratti": (756, 1344), "facce": (1344, 756)}


def layout(kind):
    """(cells as (left, top, right, bottom) in sheet pixels, grid width, grid height, pixel size)."""
    w, h = SIZE[kind]
    if kind == "ritratti":
        s, gw, gh, cols, rows, gx, gy = 8, 40, 71, 2, 2, 36, 64
    else:
        s, gw, gh, cols, rows, gx, gy = 8, FACE[2] - FACE[0], FACE[3] - FACE[1], 4, 2, 48, 36
    cw, ch = gw * s, gh * s
    x0, y0 = (w - cols * cw - (cols - 1) * gx) // 2, (h - rows * ch - (rows - 1) * gy) // 2
    return ([(x0 + c * (cw + gx), y0 + r * (ch + gy), x0 + c * (cw + gx) + cw, y0 + r * (ch + gy) + ch)
             for r in range(rows) for c in range(cols)], gw, gh, s)


def on_magenta(img):
    """An RGBA portrait flattened on magenta."""
    img = img.convert("RGBA")
    out = Image.new("RGB", img.size, MAG)
    out.paste(img, mask=img.split()[3])
    return out


def mannequin(skull):
    """A skull's 40 x 71 mannequin."""
    return Image.open(REF / f"manichino-{skull}.png").convert("RGB")


# the mouth of each expression on the mannequin's face, as (row, first column, last column) runs of the dark mark in
# the 40 x 71 portrait grid; the mannequin's own mark is the neutral mouth, row 45, columns 16-23
MARK = (36, 36, 36)
MOUTHS = {
    None: [(45, 16, 23)],
    "sx": [(45, 16, 23)], "dx": [(45, 16, 23)], "chiusi": [(45, 16, 23)],
    "dolore": [(44, 15, 24), (45, 15, 24), (46, 15, 23), (47, 15, 15)],  # clenched and bared, the left corner down
    "urlo": [(44, 17, 22), (45, 15, 24), (46, 15, 24), (47, 15, 24), (48, 15, 24), (49, 16, 23), (50, 17, 22)],
    "ghigno": [(44, 24, 25), (45, 15, 24), (46, 17, 23)],  # wide, the right corner raised
    "paura": [(45, 17, 22), (46, 17, 22), (47, 18, 21)],  # slightly open
}


def mouth_face(expr):
    """The medium mannequin's face (FACE crop) with the mouth of expression `expr` (None for the neutral one)."""
    man = mannequin("medio")
    skin = man.getpixel((20, 44))
    for x in range(16, 24):
        man.putpixel((x, 45), skin)
    for y, a, b in MOUTHS[expr]:
        for x in range(a, b + 1):
            man.putpixel((x, y), MARK)
    return man.crop(FACE)


# the narrow heads redone (the director, 16 December: «Rifalle strette»): each cell is the head already drawn, cut to
# the narrow mannequin's outline above GUIDE_BOTTOM, with a cyan band GUIDE_BAND pixels wide just outside it where the
# head must not be; Gemini finishes the head inside the cut and turns the band to magenta
CYAN = (0, 255, 255)
GUIDE_BOTTOM, GUIDE_BAND = 47, 4


def narrow_cut(code):
    """Head `code` cut to the narrow mannequin above GUIDE_BOTTOM (RGBA), with the head's own outline colour drawn
    along the cut: already a narrow head, with square ears for Gemini to finish."""
    man = np.asarray(mannequin("stretto")).astype(int)
    inside = ~((man[..., 0] == MAG[0]) & (man[..., 1] == MAG[1]) & (man[..., 2] == MAG[2]))
    a = np.asarray(Image.open(RIT / "puliti" / f"{code}.png").convert("RGBA")).copy()
    h, w = inside.shape
    edge = [tuple(a[y, x, :3]) for y in range(GUIDE_BOTTOM) for x in range(w)
            if a[y, x, 3] and any(not 0 <= x + dx < w or a[y, x + dx, 3] == 0 for dx in (-1, 1))]
    outline = max(set(edge), key=edge.count)
    a[:GUIDE_BOTTOM][~inside[:GUIDE_BOTTOM]] = 0
    cut = a.copy()
    for y in range(GUIDE_BOTTOM):
        for x in range(w):
            if a[y, x, 3] and any(not (0 <= x + dx < w and 0 <= y + dy < h) or a[y + dy, x + dx, 3] == 0
                                  for dx, dy in ((1, 0), (-1, 0), (0, -1))):
                cut[y, x, :3] = outline
    return Image.fromarray(cut)


def narrow_guide(code):
    """The guide cell of head `code` for the narrow skull: the head cut to the narrow mannequin (narrow_cut), the
    cyan band outside the cut, magenta beyond."""
    man = np.asarray(mannequin("stretto")).astype(int)
    inside = ~((man[..., 0] == MAG[0]) & (man[..., 1] == MAG[1]) & (man[..., 2] == MAG[2]))
    out = np.asarray(on_magenta(narrow_cut(code))).copy()
    h, w = inside.shape
    for y in range(GUIDE_BOTTOM):
        for x in range(w):
            if inside[y, x]:
                continue
            near = inside[max(0, y - GUIDE_BAND):y + GUIDE_BAND + 1, max(0, x - GUIDE_BAND):x + GUIDE_BAND + 1].any()
            out[y, x] = CYAN if near else MAG
    return Image.fromarray(out.astype(np.uint8))


def template(kind, pictures):
    """A sheet: each grid-size picture in its cell, scaled up, framed."""
    cells, _, _, s = layout(kind)
    out = Image.new("RGB", SIZE[kind], GREY)
    for (l, t, r, b), pic in zip(cells, pictures):
        out.paste((0, 0, 0), (l - FRAME, t - FRAME, r + FRAME, b + FRAME))
        out.paste(pic.resize((pic.width * s, pic.height * s), Image.NEAREST), (l, t))
    return out


def sheet(name):
    """The plan's sheet called `name`."""
    for sh in sp.sheet_plan():
        if sh["name"] == name:
            return sh
    raise SystemExit(f"nessun foglio «{name}»")


def pictures(sh):
    """The grid-size pictures of a sheet's cells, or None when its head is not cleaned yet."""
    out = []
    for c in sh["cells"]:
        if c is None:
            out.append(mannequin("medio"))
        elif c[0] == "testa":
            out.append(on_magenta(Image.open(RIT / "puliti" / f"{c[1]}.png")) if c[1] in sp.KEPT else mannequin(c[2]))
        elif c[0] == "pezzo":
            out.append(mannequin(c[2]))
        elif c[0] == "barba":
            out.append(mouth_face(c[2]))
        elif c[0] == "stretta":
            out.append(narrow_guide(c[1]))
        elif c[0] == "espr":
            head = RIT / "puliti" / f"{c[1]}.png"
            if not head.exists():
                return None
            out.append(on_magenta(Image.open(head)).crop(FACE))
        else:
            out.append(mannequin("medio").crop(FACE))
    return out


def modelli(names=()):
    """Writes the sheets named, or every sheet but the expression sheets of heads not yet redrawn in phase A (an
    older cleaned head would give the wrong face); returns their names."""
    plan = sp.sheet_plan()
    redrawn = set(sp.KEPT) | {c[1] for sh in plan if sh["phase"] == "A"
                              and (ROOT / "design/ritratti/gemini" / f"foglio-{sh['name']}.png").exists() for c in sh["cells"]}
    done = []
    for sh in plan:
        if names and sh["name"] not in names:
            continue
        if not names and sh["phase"] == "B" and sh["cells"][0][1] not in redrawn:
            continue
        pics = pictures(sh)
        if pics is None:
            continue
        template(sh["kind"], pics).save(REF / f"foglio-{sh['name']}.png")
        done.append(sh["name"])
    return done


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
    vx = filled[t + (b - t) // 4:b - (b - t) // 4, :].mean(axis=0)
    hy = filled[:, l + (r - l) // 4:r - (r - l) // 4].mean(axis=1)
    x0, x1 = run(vx, (l + r) // 2, 0.6)
    y0, y1 = run(hy, (t + b) // 2, 0.6)
    return x0 + FRAME, y0 + FRAME, x1 + 1 - FRAME, y1 + 1 - FRAME


def read_cells(path, kind):
    """Each cell of a returned sheet as a grid-size RGBA picture (magenta transparent), the found rectangles and
    the sheet."""
    src = Image.open(path).convert("RGB")
    if src.size != SIZE[kind]:
        src = src.resize(SIZE[kind], Image.LANCZOS)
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


def taglia(name, path, threshold=48.0, colors=24):
    """Cuts the picture Gemini returned for sheet `name` into heads, pieces or expressions; returns what it wrote."""
    sh = sheet(name)
    cells, found, src = read_cells(path, sh["kind"])
    check(src, found, path)
    wrote = []
    for c, pic in zip(sh["cells"], cells):
        if c is None:
            continue
        if c[0] in ("testa", "stretta"):
            d = pulisci.quantize_head(pic, colors)
            d.save(RIT / "puliti" / f"{c[1]}.png")
            d.crop((0, pulisci.CARD_TOP, pulisci.CARD_W, pulisci.CARD_TOP + pulisci.CARD_H)).save(RIT / "puliti" / f"{c[1]}-card.png")
            wrote.append(c[1])
        elif c[0] == "pezzo":
            (RIT / "pezzi").mkdir(exist_ok=True)
            pulisci.quantize(diff(pic, mannequin(c[2]).convert("RGBA"), threshold), 16).save(RIT / "pezzi" / f"{c[1]}-{c[2]}.png")
            wrote.append(f"{c[1]}-{c[2]}")
        elif c[0] == "espr" and c[2]:
            (RIT / "espressioni").mkdir(exist_ok=True)
            head = Image.open(RIT / "puliti" / f"{c[1]}.png").convert("RGBA")
            pulisci.quantize(diff(full(pic), head, threshold), colors).save(RIT / "espressioni" / f"{c[1]}-{c[2]}.png")
            wrote.append(f"{c[1]}-{c[2]}")
        elif c[0] == "barba":
            (RIT / "pezzi").mkdir(exist_ok=True)
            base = full(mouth_face(c[2]).convert("RGBA"))
            pulisci.quantize(diff(full(pic), base, threshold), 16).save(RIT / "pezzi" / f"{c[1]}-{c[2] or 'neutra'}.png")
            wrote.append(f"{c[1]}-{c[2] or 'neutra'}")
        elif c[0] == "segno":
            (RIT / "pezzi").mkdir(exist_ok=True)
            man = full(mannequin("medio").convert("RGBA").crop(FACE))
            pulisci.quantize(diff(full(pic), man, threshold), 16).save(RIT / "pezzi" / f"{c[1]}.png")
            wrote.append(c[1])
    return wrote


if __name__ == "__main__":
    if sys.argv[1:2] == ["modelli"]:
        print(" ".join(modelli(sys.argv[2:])))
    elif sys.argv[1:2] == ["taglia"] and len(sys.argv) == 4:
        print(" ".join(taglia(sys.argv[2], Path(sys.argv[3]))))
    else:
        print(__doc__)
