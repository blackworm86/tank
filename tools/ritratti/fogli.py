"""Sprite sheets for the Gemini portraits (design/ritratti.md § 9): the 51 sheets of the director's procedure.

    python tools/ritratti/fogli.py modelli [sheet names]
    python tools/ritratti/fogli.py taglia <sheet name> <picture from Gemini>

The sheets and their cells are `scrivi_prompt.sheet_plan()`; each has a name (teste-medio-1, espr-F02, copricapi-1,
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
    box = (x0 + FRAME, y0 + FRAME, x1 + 1 - FRAME, y1 + 1 - FRAME)
    # a light picture (white teeth, pale skin) can read as gutter and cut the run short: a box more than 6 % off the
    # template's size is not trusted, the template place is used
    if abs((box[2] - box[0]) - (r - l)) > 0.06 * (r - l) or abs((box[3] - box[1]) - (b - t)) > 0.06 * (b - t):
        return cell
    return box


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


def coloured(img, chroma, warm=False):
    """`img` without its grey pixels (largest less smallest channel under `chroma`): the mannequin's marks and the
    mouths Gemini redrew, which are not the piece; with `warm` only the browns (red over blue) stay, for a beard."""
    out = img.copy()
    for y in range(img.height):
        for x in range(img.width):
            c = img.getpixel((x, y))
            if c[3] and (max(c[:3]) - min(c[:3]) < chroma or (warm and c[0] < c[2] + 12)):
                out.putpixel((x, y), (0, 0, 0, 0))
    return out


def cut_piece(img, base, threshold):
    """The piece drawn on the mannequin: what differs from `base` by more than `threshold`, and also each coloured
    pixel (chroma 16 or more) over the mannequin's greys that differs from it at all. The mannequin is grey: brown hair
    on its dark outline or olive camo on its grey skin came out within the threshold and left holes and loose strands
    (the director's reports of 21 December)."""
    out = Image.new("RGBA", img.size, (0, 0, 0, 0))
    for y in range(img.height):
        for x in range(img.width):
            c, b = img.getpixel((x, y)), base.getpixel((x, y))
            if not c[3]:
                continue
            d = sum((p - q) ** 2 for p, q in zip(c[:3], b[:3])) ** 0.5
            if d > threshold or (d > 12 and chroma(c) >= 16 and chroma(b) < 8):
                out.putpixel((x, y), c)
    return out


def cuci(piece, drawn, base):
    """`piece` with the slits on the mannequin's outline stitched: a pixel over the outline (`base` dark grey) that the
    cut dropped, with the piece on both its sides (left and right, or above and below), takes the colour drawn there.
    A dark beanie or dark hair over the outline came out within the threshold and left a slit one pixel wide that cut
    a strand off the piece (F10 with the beanie, 21 December)."""
    out = piece.copy()
    w, h = piece.size
    kept = lambda x, y: 0 <= x < w and 0 <= y < h and piece.getpixel((x, y))[3] > 0
    for y in range(h):
        for x in range(w):
            b, c = base.getpixel((x, y)), drawn.getpixel((x, y))
            if kept(x, y) or not c[3] or chroma(b) >= 8 or max(b[:3]) > 80:
                continue
            if (kept(x - 1, y) and kept(x + 1, y)) or (kept(x, y - 1) and kept(x, y + 1)):
                out.putpixel((x, y), c[:3] + (255,))
    return out


# the helmets, whose loose chin straps `sfila` takes away (the bandana's hanging knot, A6, stays)
STRAPS = ("A1", "A2")


def sfila(piece, base, below=30, thin=2):
    """A headgear `piece` without the thin strands hanging in the air: from row `below` down, each run of at most
    `thin` opaque pixels across a row that lies on the mannequin's background (`base` magenta) goes. The helmet's
    loose chin straps, one or two pixels wide beside the face, read as detached curls at 40 pixels (A1, 21 December)."""
    out = piece.copy()
    w, h = piece.size
    for y in range(below, h):
        x = 0
        while x < w:
            if piece.getpixel((x, y))[3] == 0:
                x += 1
                continue
            end = x
            while end + 1 < w and piece.getpixel((end + 1, y))[3] > 0:
                end += 1
            if end - x + 1 <= thin and all(base.getpixel((k, y))[:3] == MAG for k in range(x, end + 1)):
                for k in range(x, end + 1):
                    out.putpixel((k, y), (0, 0, 0, 0))
            x = end + 1
    # what the strands held up and now hangs alone, all of it on the background below `below`, goes too
    opaque = [[out.getpixel((x, y))[3] > 0 for x in range(w)] for y in range(h)]
    for group in components(opaque, True):
        if all(y >= below and base.getpixel((x, y))[:3] == MAG for x, y in group):
            for p in group:
                out.putpixel(p, (0, 0, 0, 0))
    return out


def chroma(c):
    """The largest less the smallest channel."""
    return max(c[:3]) - min(c[:3])


def components(mask, diagonal):
    """The connected groups of True cells of `mask` (a list of rows), each a list of (x, y)."""
    h, w = len(mask), len(mask[0])
    seen, out = set(), []
    steps = [(1, 0), (-1, 0), (0, 1), (0, -1)] + ([(1, 1), (1, -1), (-1, 1), (-1, -1)] if diagonal else [])
    for y in range(h):
        for x in range(w):
            if not mask[y][x] or (x, y) in seen:
                continue
            group, todo = [], [(x, y)]
            seen.add((x, y))
            while todo:
                cx, cy = todo.pop()
                group.append((cx, cy))
                for dx, dy in steps:
                    nx, ny = cx + dx, cy + dy
                    if 0 <= nx < w and 0 <= ny < h and mask[ny][nx] and (nx, ny) not in seen:
                        seen.add((nx, ny))
                        todo.append((nx, ny))
            out.append(group)
    return out


def ripara(piece, drawn, holes=40, specks=2, near=60.0):
    """`piece` with its small holes filled and its specks gone: each hole (transparent, enclosed by the piece, up to
    `holes` pixels) takes the colours drawn there (`drawn`, the cell) when they are like the piece's colours around it
    (within `near`: a lens of the sunglasses, a patch of camo; the clear glasses' lens stays empty); each group of up
    to `specks` opaque pixels touching nothing goes."""
    out = piece.copy()
    w, h = piece.size
    opaque = [[piece.getpixel((x, y))[3] > 0 for x in range(w)] for y in range(h)]
    for group in components([[not v for v in row] for row in opaque], False):
        if len(group) > holes or any(x in (0, w - 1) or y in (0, h - 1) for x, y in group):
            continue
        cells = set(group)
        ring = {(x + dx, y + dy) for x, y in group for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))} - cells
        around = [piece.getpixel(p)[:3] for p in ring]
        mean = [sum(c[k] for c in around) / len(around) for k in range(3)]
        fill = [drawn.getpixel(p) for p in group]
        if not all(f[3] for f in fill):
            continue
        if sum(sum((f[k] - mean[k]) ** 2 for k in range(3)) ** 0.5 for f in fill) / len(fill) <= near:
            for p, f in zip(group, fill):
                out.putpixel(p, f[:3] + (255,))
    opaque = [[out.getpixel((x, y))[3] > 0 for x in range(w)] for y in range(h)]
    for group in components(opaque, True):
        if len(group) <= specks:
            for p in group:
                out.putpixel(p, (0, 0, 0, 0))
    return out


# the face marks drawn pale on the grey mannequin (a burn, a scar, light scratches) are cut with this lower threshold,
# grey pixels dropped (MARK_CHROMA)
MARK_THRESHOLD, MARK_CHROMA = 22.0, 14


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
        if c[0] == "testa":
            d = pulisci.quantize_head(pic, colors)
            d.save(RIT / "puliti" / f"{c[1]}.png")
            d.crop((0, pulisci.CARD_TOP, pulisci.CARD_W, pulisci.CARD_TOP + pulisci.CARD_H)).save(RIT / "puliti" / f"{c[1]}-card.png")
            wrote.append(c[1])
        elif c[0] == "pezzo":
            (RIT / "pezzi").mkdir(exist_ok=True)
            man = mannequin(c[2]).convert("RGBA")
            piece = cuci(cut_piece(pic, man, threshold), pic, man)
            piece = ripara(sfila(piece, man) if c[1] in STRAPS else piece, pic)
            pulisci.quantize(piece, 16).save(RIT / "pezzi" / f"{c[1]}-{c[2]}.png")
            wrote.append(f"{c[1]}-{c[2]}")
        elif c[0] == "espr" and c[2]:
            (RIT / "espressioni").mkdir(exist_ok=True)
            head = Image.open(RIT / "puliti" / f"{c[1]}.png").convert("RGBA")
            pulisci.quantize(diff(full(pic), head, threshold), colors).save(RIT / "espressioni" / f"{c[1]}-{c[2]}.png")
            wrote.append(f"{c[1]}-{c[2]}")
        elif c[0] == "barba":
            (RIT / "pezzi").mkdir(exist_ok=True)
            base = full(mouth_face(c[2]).convert("RGBA"))
            beard = coloured(diff(full(pic), base, threshold), MARK_CHROMA, warm=True)
            # a beard's holes are filled only where a beard was drawn (never the mouth inside a ring beard)
            beard = ripara(beard, coloured(full(pic), MARK_CHROMA, warm=True), holes=6)
            pulisci.quantize(beard, 16).save(RIT / "pezzi" / f"{c[1]}-{c[2] or 'neutra'}.png")
            wrote.append(f"{c[1]}-{c[2] or 'neutra'}")
        elif c[0] == "segno":
            (RIT / "pezzi").mkdir(exist_ok=True)
            man = full(mannequin("medio").convert("RGBA").crop(FACE))
            if c[1][0] in "EG":  # marks on the skin: pale ones kept, the mannequin's grey left out
                piece = coloured(diff(full(pic), man, MARK_THRESHOLD), MARK_CHROMA)
            else:  # glasses, goggles, a patch, a scarf: dark and grey colours belong to the piece
                piece = ripara(diff(full(pic), man, threshold), full(pic))
            pulisci.quantize(piece, 16).save(RIT / "pezzi" / f"{c[1]}.png")
            wrote.append(c[1])
    return wrote


if __name__ == "__main__":
    if sys.argv[1:2] == ["modelli"]:
        print(" ".join(modelli(sys.argv[2:])))
    elif sys.argv[1:2] == ["taglia"] and len(sys.argv) == 4:
        print(" ".join(taglia(sys.argv[2], Path(sys.argv[3]))))
    else:
        print(__doc__)
