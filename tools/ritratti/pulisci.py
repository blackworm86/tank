"""Turns the director's Gemini portraits into game-size pixel art (design/ritratti.md).

    python tools/ritratti/pulisci.py [image.png ...] [--out folder] [--colors N] [--sheet sheet.png]

Each input is one head generated from design/ritratti/prompt-gemini.md: a 9:16 picture whose 40 x 71 grid of
"pixels" is drawn as big blocks (Gemini gives 756 x 1344, 18.9 px a block) on flat magenta. For each it writes
`<name>.png` (40 x 71, the detail card's portrait) and `<name>-card.png` (40 x 44, the squad card's: rows 12-55
of the detail one, as in the prototype) with transparent background, and optionally a comparison sheet next
to the director's test portraits.

Steps: read every block at its centre (median of the middle half, which drops the seams and the compression
noise), magenta to transparent, the figure's colours cut to N (median cut, no dithering).

    python tools/ritratti/pulisci.py --pezzo medio A1-medio.png ...

A piece (design/ritratti/prompt-pezzi.md) is drawn by Gemini on a mannequin: with `--pezzo <skull>` the piece is
what differs from that skull's mannequin (design/ritratti/riferimento/manichino-<skull>.png), written 40 x 71 with
everything else transparent to `design/ritratti/pezzi/<name>.png`, for tools/ritratti/kit.py. Pieces drawn grey on
grey (a scar) are lost: such marks are kept only where they differ enough (`--soglia`).

    python tools/ritratti/pulisci.py --espressione F01-dolore.png ...

An expression (design/ritratti/prompt-espressioni.md) is a head changed by Gemini: the patch is what differs from the
cleaned head `design/ritratti/puliti/<head>.png` (the name's part before "-"), written to
`design/ritratti/espressioni/<name>.png`.

Only Pillow.
"""

import argparse
import statistics
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
V01 = ROOT / "assets" / "ui" / "v01"
GRID_W, GRID_H = 40, 71
CARD_W, CARD_H = 40, 44
# the squad card's portrait is the detail one's rows 12-55, same scale (the director's test pair: 0 pixels apart
# but the card's 12 corner pixels, which are the card's frame)
CARD_TOP = 12
MAGENTA = (255, 0, 255)


def is_background(rgb, tol=90):
    """True for the flat magenta around the figure (and its compression fringe)."""
    r, g, b = rgb
    return r > 255 - tol and b > 255 - tol and g < tol


def sample(src, x0, y0, x1, y1):
    """The median colour of the middle half of a block of `src`."""
    w, h = x1 - x0, y1 - y0
    xs = range(int(x0 + w / 4), max(int(x0 + w / 4) + 1, int(x1 - w / 4)))
    ys = range(int(y0 + h / 4), max(int(y0 + h / 4) + 1, int(y1 - h / 4)))
    px = [src.getpixel((x, y)) for y in ys for x in xs]
    return tuple(int(statistics.median(c[i] for c in px)) for i in range(3))


def downsample(src, box, out_w, out_h):
    """Reads `src` over `box` (left, top, right, bottom in source pixels) as an `out_w` x `out_h` grid."""
    left, top, right, bottom = box
    cw, ch = (right - left) / out_w, (bottom - top) / out_h
    out = Image.new("RGBA", (out_w, out_h))
    for gy in range(out_h):
        for gx in range(out_w):
            c = sample(src, left + gx * cw, top + gy * ch, left + (gx + 1) * cw, top + (gy + 1) * ch)
            out.putpixel((gx, gy), (0, 0, 0, 0) if is_background(c) else c + (255,))
    return out


def quantize(img, colors):
    """Cuts the opaque pixels of `img` to `colors` colours, without dithering; transparency is kept."""
    rgb = Image.new("RGB", img.size, MAGENTA)
    rgb.paste(img, mask=img.split()[3])
    q = rgb.quantize(colors=colors + 1, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).convert("RGB")
    out = img.copy()
    for y in range(img.height):
        for x in range(img.width):
            if img.getpixel((x, y))[3]:
                out.putpixel((x, y), q.getpixel((x, y)) + (255,))
    return out


def clean(path, colors):
    """The detail (40 x 71) and card (40 x 44) portraits of one Gemini picture."""
    src = Image.open(path).convert("RGB")
    detail = quantize(downsample(src, (0, 0, src.width, src.height), GRID_W, GRID_H), colors)
    return detail, detail.crop((0, CARD_TOP, CARD_W, CARD_TOP + CARD_H))


def extract_piece(path, skull, colors, threshold, base=None):
    """The piece Gemini drew on the mannequin of `skull` (or on the picture `base`, an expression on its head): the
    pixels that differ from it by more than `threshold` (RGB distance), the rest transparent."""
    src = Image.open(path).convert("RGB")
    full = downsample(src, (0, 0, src.width, src.height), GRID_W, GRID_H)
    man = base.convert("RGB") if base is not None else Image.open(ROOT / "design" / "ritratti" / "riferimento" / f"manichino-{skull}.png").convert("RGB")
    out = Image.new("RGBA", (GRID_W, GRID_H), (0, 0, 0, 0))
    for y in range(GRID_H):
        for x in range(GRID_W):
            c = full.getpixel((x, y))
            if c[3] == 0:
                continue
            m = man.getpixel((x, y))
            if sum((a - b) ** 2 for a, b in zip(c[:3], m)) ** 0.5 > threshold:
                out.putpixel((x, y), c)
    return quantize(out, colors)


def sheet(rows, scale=5, pad=6):
    """A comparison sheet: one column per (name, detail, card), detail above card, `scale` times larger."""
    w = pad + len(rows) * (GRID_W * scale + pad)
    h = pad + (GRID_H * scale + pad) + (CARD_H * scale + pad)
    out = Image.new("RGBA", (w, h), (28, 28, 28, 255))
    for i, (_, d, c) in enumerate(rows):
        x = pad + i * (GRID_W * scale + pad)
        for y, img in ((pad, d), (pad + GRID_H * scale + pad, c)):
            big = img.resize((img.width * scale, img.height * scale), Image.NEAREST)
            out.alpha_composite(Image.new("RGBA", big.size, (42, 42, 42, 255)), (x, y))
            out.alpha_composite(big, (x, y))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("images", nargs="+", type=Path)
    ap.add_argument("--out", type=Path, default=ROOT / "design" / "ritratti" / "puliti")
    ap.add_argument("--colors", type=int, default=24)
    ap.add_argument("--sheet", type=Path)
    ap.add_argument("--pezzo", choices=["stretto", "medio", "largo"], help="a piece on that skull's mannequin")
    ap.add_argument("--soglia", type=float, default=48.0, help="a piece's least difference from the mannequin")
    ap.add_argument("--espressione", action="store_true", help="expressions of cleaned heads, named <head>-<expr>.png")
    a = ap.parse_args()
    if a.espressione:
        out = ROOT / "design" / "ritratti" / "espressioni"
        out.mkdir(parents=True, exist_ok=True)
        for p in a.images:
            head = Image.open(ROOT / "design" / "ritratti" / "puliti" / f"{p.stem.split('-')[0]}.png")
            extract_piece(p, None, a.colors, a.soglia, base=head).save(out / f"{p.stem}.png")
            print(p.stem, "ok")
        return
    if a.pezzo:
        out = ROOT / "design" / "ritratti" / "pezzi"
        out.mkdir(parents=True, exist_ok=True)
        for p in a.images:
            extract_piece(p, a.pezzo, min(a.colors, 16), a.soglia).save(out / f"{p.stem}.png")
            print(p.stem, "ok")
        return
    a.out.mkdir(parents=True, exist_ok=True)
    rows = [("prova", Image.open(V01 / "PORTRAIT_DETAIL_TEST.png").convert("RGBA"),
             Image.open(V01 / "PORTRAIT_TEST.png").convert("RGBA"))]
    for p in a.images:
        d, c = clean(p, a.colors)
        d.save(a.out / f"{p.stem}.png")
        c.save(a.out / f"{p.stem}-card.png")
        rows.append((p.stem, d, c))
        print(p.stem, "ok")
    if a.sheet:
        sheet(rows).save(a.sheet)


if __name__ == "__main__":
    main()
