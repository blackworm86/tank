"""Brings the director's interface drawings into the game (design/interfaccia.md).

    python tools/ui-import/importa.py [folder with the .aseprite files]

The folder defaults to the user's Desktop. It reads:

- Units.aseprite: the soldiers' icons, 24 x 24 each, four a row (recruit, scout, rifle, medic / machine gun, sniper,
  anti-tank, engineer), white on black: the game tints the white;
- Tanks.aseprite: the vehicles' icons, 36 x 24 each (support tank, tank destroyer);
- Interface.aseprite: the cursors (layer CURSOR, 16 x 24 each: normal, over something to use, attack), the wrench
  and the gear (layer MAIN INTERFACE, in the options and scrap buttons);

and writes assets/ui/*.png. It also turns the Aseprite font (Aseprite's data/fonts/aseprite_font.png, David
Capello, CC BY 4.0) into assets/fonts/AsepriteFont.ttf: a TrueType font of square pixels, 7 units high, so at a
size of 7 px one pixel of the font is one pixel of the screen (14 px: two).

Only the standard library and Pillow.
"""

import math
import os
import shutil
import struct
import sys
import zlib
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
UI = ROOT / "assets" / "ui"
FONTS = ROOT / "assets" / "fonts"
ASEPRITE_DIRS = [
    Path(os.environ.get("ProgramFiles(x86)", "C:/Program Files (x86)")) / "Steam/steamapps/common/Aseprite",
    Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Aseprite",
]


# ------------------------------------------------------------------------------------------------- .aseprite reading
def _rd(fmt, b, o):
    return struct.unpack_from("<" + fmt, b, o)


def _str(b, o):
    (n,) = _rd("H", b, o)
    return b[o + 2 : o + 2 + n].decode("utf8", "replace"), o + 2 + n


def read_ase(path):
    """Per layer name, its first frame's picture as a full-canvas RGBA image (None for an empty layer)."""
    b = path.read_bytes()
    _, _, frames, w, h, depth = _rd("IHHHHH", b, 0)
    if depth != 32:
        raise SystemExit(f"{path.name}: serve un file RGBA (Sprite → Color Mode → RGBA), è a {depth} bit")
    o, layers, pics = 128, [], {}
    for fi in range(frames):
        fsize, _, oldn, _ = _rd("IHHH", b, o)
        (newn,) = _rd("I", b, o + 12)
        p = o + 16
        for _ in range(newn or oldn):
            csz, ct = _rd("IH", b, p)
            d = b[p + 6 : p + csz]
            if ct == 0x2004:
                name, _ = _str(d, 16)
                layers.append(name)
            elif ct == 0x2005 and fi == 0:
                li, x, y, _, ctype = _rd("HhhBH", d, 0)
                if ctype in (0, 2):
                    cw, ch = _rd("HH", d, 16)
                    raw = zlib.decompress(d[20:]) if ctype == 2 else d[20 : 20 + cw * ch * 4]
                    full = Image.new("RGBA", (w, h))
                    full.paste(Image.frombytes("RGBA", (cw, ch), raw), (x, y))
                    pics[li] = full
            p += csz
        o += fsize
    return {name: pics.get(i) for i, name in enumerate(layers)}


def layer(pics, name, path):
    for k, v in pics.items():
        if k.strip().upper() == name and v is not None:
            return v
    raise SystemExit(f"{path.name}: manca il livello «{name}»")


def flat(pics):
    out = None
    for v in pics.values():
        if v is not None:
            out = v if out is None else Image.alpha_composite(out, v)
    return out


# ------------------------------------------------------------------------------------------------- pictures
def strip_white_box(img, box):
    """The drawing inside a white button (wrench, gear): what is neither white nor the black ring, on transparency."""
    x, y, w, h = box
    crop = img.crop((x + 3, y + 3, x + w - 3, y + h - 3))
    out = Image.new("RGBA", crop.size)
    for j in range(crop.height):
        for i in range(crop.width):
            p = crop.getpixel((i, j))
            if p[3] and p[:3] != (255, 255, 255):
                out.putpixel((i, j), p)
    return out.crop(out.getbbox()) if out.getbbox() else out


def inverted(sheet):
    """White and black swapped, transparency kept: the dead one's icon (a filled square, the symbol black)."""
    out = sheet.copy()
    px = out.load()
    for j in range(out.height):
        for i in range(out.width):
            r, g, b, a = px[i, j]
            if a:
                px[i, j] = (255 - r, 255 - g, 255 - b, a)
    return out


def import_pictures(src):
    UI.mkdir(parents=True, exist_ok=True)
    sheet = flat(read_ase(src / "Units.aseprite"))
    sheet.save(UI / "units.png")
    inverted(sheet).save(UI / "units-dead.png")
    vs = flat(read_ase(src / "Tanks.aseprite"))
    vs.save(UI / "vehicles.png")
    inverted(vs).save(UI / "vehicles-dead.png")
    face = read_ase(src / "Interface.aseprite")
    cur = layer(face, "CURSOR", src / "Interface.aseprite")
    cur = cur.crop(cur.getbbox())
    cur.save(UI / "cursors.png")
    main = layer(face, "MAIN INTERFACE", src / "Interface.aseprite")
    # the scrap button at (322, 22) 64 x 28: the gear is its left part; the options button at (394, 22) 28 x 28
    gear = strip_white_box(main, (322, 22, 26, 28))
    gear.save(UI / "gear.png")
    wrench = strip_white_box(main, (394, 22, 28, 28))
    wrench.save(UI / "wrench.png")
    print(f"icone: {sheet.size} soldati, {vs.size} mezzi; cursori {cur.size}; ingranaggio {gear.size}; chiave {wrench.size}")


# ------------------------------------------------------------------------------------------------- the font
def aseprite_font_png():
    for d in ASEPRITE_DIRS:
        f = d / "data/fonts/aseprite_font.png"
        if f.exists():
            return f
    raise SystemExit("non trovo Aseprite (data/fonts/aseprite_font.png)")


def glyphs(png):
    """The Latin-1 glyphs 32-255: boxes on a white (or red) ground, 16 a row, the ink black: code -> (width, rows)."""
    im = Image.open(png).convert("RGBA")
    px = im.load()
    w, h = im.size

    def sep(p):
        return p[3] == 255 and p[:3] in ((255, 255, 255), (255, 0, 0))

    boxes = []
    for y in range(1, h):
        for x in range(1, w):
            if not sep(px[x, y]) and sep(px[x - 1, y]) and sep(px[x, y - 1]):
                bw = bh = 0
                while x + bw < w and not sep(px[x + bw, y]):
                    bw += 1
                while y + bh < h and not sep(px[x, y + bh]):
                    bh += 1
                boxes.append((x, y, bw, bh))
    out = {}
    for i, (x, y, bw, bh) in enumerate(boxes[:224]):
        code = 32 + i
        if 127 <= code < 160:
            continue
        out[code] = (bw, [[px[x + c, y + r][3] > 0 and px[x + c, y + r][:3] == (0, 0, 0) for c in range(bw)] for r in range(bh)])
    return out


def _checksum(data):
    data += b"\0" * (-len(data) % 4)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def _glyph(bw, ink, unit, base):
    """A simple glyph: a box a run of ink pixels, runs equal on consecutive rows joined."""
    boxes = []
    for r, row in enumerate(ink):
        c = 0
        while c < bw:
            if row[c]:
                s = c
                while c < bw and row[c]:
                    c += 1
                for i, m in enumerate(boxes):
                    if m[0] == s and m[2] == c and m[3] == r:
                        boxes[i] = (s, m[1], c, r + 1)
                        break
                else:
                    boxes.append((s, r, c, r + 1))
            else:
                c += 1
    if not boxes:
        return b"", 0, 0, 0
    pts = []
    for x0, r0, x1, r1 in boxes:
        top, bot = (base - r0) * unit, (base - r1) * unit
        pts += [(x0 * unit, bot), (x0 * unit, top), (x1 * unit, top), (x1 * unit, bot)]  # clockwise: an outer contour
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    g = struct.pack(">hhhhh", len(boxes), min(xs), min(ys), max(xs), max(ys))
    g += b"".join(struct.pack(">H", 4 * i + 3) for i in range(len(boxes)))
    g += struct.pack(">H", 0) + bytes([0x01]) * len(pts)
    lx = ly = 0
    dx = dy = b""
    for x, y in pts:
        dx += struct.pack(">h", x - lx)
        dy += struct.pack(">h", y - ly)
        lx, ly = x, y
    g += dx + dy
    g += b"\0" * (-len(g) % 4)
    return g, len(pts), len(boxes), max(xs)


def build_ttf(gl, family="Aseprite Font", rows=7, base=6, unit=128):
    """A TrueType font of `gl`: `unit` font units a pixel, `rows` pixels an em, the baseline under row `base`."""
    upm = rows * unit
    codes = sorted(gl)
    glyf, loca, hmtx = b"", [], struct.pack(">Hh", 4 * unit, 0)
    loca.append(0)  # glyph 0, .notdef: empty
    max_pts = max_cnt = xmax = 0
    for code in codes:
        loca.append(len(glyf))
        bw, ink = gl[code]
        hmtx += struct.pack(">Hh", bw * unit, 0)
        g, npts, ncnt, gx = _glyph(bw, ink, unit, base)
        glyf += g
        max_pts, max_cnt, xmax = max(max_pts, npts), max(max_cnt, ncnt), max(xmax, gx)
    loca.append(len(glyf))
    ng = len(codes) + 1
    asc, desc = base * unit, -(rows - base) * unit
    adv_max = max(gl[c][0] for c in gl) * unit
    t = {}
    t["head"] = struct.pack(">IIIIHHqqhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x000B, upm, 0, 0, 0, desc, xmax, asc, 0, 7, 2, 1, 0)
    t["hhea"] = struct.pack(">IhhhHhhhhhhhhhhhH", 0x00010000, asc, desc, 0, adv_max, 0, 0, xmax, 1, 0, 0, 0, 0, 0, 0, 0, ng)
    t["maxp"] = struct.pack(">IHHHHHHHHHHHHHH", 0x00010000, ng, max_pts, max_cnt, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0)
    t["hmtx"] = hmtx
    t["loca"] = b"".join(struct.pack(">I", v) for v in loca)
    t["glyf"] = glyf
    # cmap format 4: a segment a run of consecutive codes, then the closing 0xFFFF
    gid = {c: i + 1 for i, c in enumerate(codes)}
    segs, s = [], codes[0]
    for a, b in zip(codes, codes[1:] + [None]):
        if b != a + 1:
            segs.append((s, a))
            s = b
    segs.append((0xFFFF, 0xFFFF))
    n2 = 2 * len(segs)
    sr = 2 * 2 ** int(math.log2(len(segs)))
    ends = b"".join(struct.pack(">H", e) for _, e in segs)
    starts = b"".join(struct.pack(">H", a) for a, _ in segs)
    deltas = b"".join(struct.pack(">H", ((gid[a] - a) if a != 0xFFFF else 1) & 0xFFFF) for a, _ in segs)
    body = struct.pack(">HHHH", n2, sr, int(math.log2(sr // 2)), n2 - sr) + ends + b"\0\0" + starts + deltas + b"\0\0" * len(segs)
    t["cmap"] = struct.pack(">HHHHI", 0, 1, 3, 1, 12) + struct.pack(">HHH", 4, 6 + len(body), 0) + body
    names = {0: "Aseprite Font: David Capello, CC BY 4.0", 1: family, 2: "Regular", 3: family + " Regular", 4: family, 6: family.replace(" ", "") + "-Regular"}
    recs, strs = b"", b""
    for nid in sorted(names):
        s16 = names[nid].encode("utf-16-be")
        recs += struct.pack(">HHHHHH", 3, 1, 0x409, nid, len(s16), len(strs))
        strs += s16
    t["name"] = struct.pack(">HHH", 0, len(names), 6 + 12 * len(names)) + recs + strs
    u3 = unit * 3
    t["OS/2"] = struct.pack(
        ">HhHHHhhhhhhhhhhh10sIIII4sHHHhhhHHII",
        3, adv_max // 2, 400, 5, 0, u3, u3, 0, 0, u3, u3, 0, u3, unit, u3, 0,
        b"\0" * 10, 1, 0, 0, 0, b"NONE", 0x40, codes[0], codes[-1], asc, desc, 0, asc, -desc, 1, 0,
    ) + struct.pack(">hhHHH", 4 * unit, base * unit, 0, 32, 0)
    t["post"] = struct.pack(">IIhhIIIII", 0x00030000, 0, -unit, unit, 0, 0, 0, 0, 0)
    tags = sorted(t)
    nt = len(tags)
    es = 2 ** int(math.log2(nt))
    out = struct.pack(">IHHHH", 0x00010000, nt, es * 16, int(math.log2(es)), nt * 16 - es * 16)
    off = 12 + 16 * nt
    dirs, blob, head_at = b"", b"", 0
    for tag in tags:
        data = t[tag]
        if tag == "head":
            head_at = off + len(blob)
        dirs += struct.pack(">4sIII", tag.encode(), _checksum(data), off + len(blob), len(data))
        blob += data + b"\0" * (-len(data) % 4)
    font = bytearray(out + dirs + blob)
    struct.pack_into(">I", font, head_at + 8, (0xB1B0AFBA - _checksum(bytes(font))) & 0xFFFFFFFF)
    return bytes(font)


def import_font():
    png = aseprite_font_png()
    gl = glyphs(png)
    FONTS.mkdir(parents=True, exist_ok=True)
    (FONTS / "AsepriteFont.ttf").write_bytes(build_ttf(gl))
    shutil.copy(png.parent / "LICENSE.txt", FONTS / "AsepriteFont-License.txt")
    # the advances of the codes 32-255 in the font's pixels, for the game's measures (paint.rs `measure_px`)
    widths = [str(gl[c][0]) if c in gl else "0" for c in range(32, 256)]
    (FONTS / "AsepriteFont.widths").write_text(" ".join(widths), encoding="utf8")
    print(f"carattere: {len(gl)} lettere da {png}")


# ------------------------------------------------------------------------------------------------- interface v01
V01_SRC = ROOT / "design" / "interfaccia-v01" / "aseprite"
V01 = UI / "v01"
# Interface_2's layers that are only references for the director (game photos, the cursor test)
V01_SKIP = {"LAYER 1", "LAYER 2", "CURSOR_TEST"}


def read_frames(path):
    """Every frame of a file: a list of {layer name: full-canvas RGBA image or None}, linked cels resolved."""
    b = path.read_bytes()
    _, _, frames, w, h, depth = _rd("IHHHHH", b, 0)
    if depth != 32:
        raise SystemExit(f"{path.name}: serve un file RGBA (Sprite → Color Mode → RGBA), è a {depth} bit")
    o, layers, out = 128, [], []
    for fi in range(frames):
        fsize, _, oldn, _ = _rd("IHHH", b, o)
        (newn,) = _rd("I", b, o + 12)
        p, pics = o + 16, {}
        for _ in range(newn or oldn):
            csz, ct = _rd("IH", b, p)
            d = b[p + 6 : p + csz]
            if ct == 0x2004:
                (ltype,) = _rd("H", d, 2)
                name, _ = _str(d, 16)
                layers.append((name, ltype))
            elif ct == 0x2005:
                li, x, y, _, ctype = _rd("HhhBH", d, 0)
                if ctype in (0, 2):
                    cw, ch = _rd("HH", d, 16)
                    raw = zlib.decompress(d[20:]) if ctype == 2 else d[20 : 20 + cw * ch * 4]
                    full = Image.new("RGBA", (w, h))
                    full.paste(Image.frombytes("RGBA", (cw, ch), raw), (x, y))
                    pics[li] = full
                elif ctype == 1:
                    (src_frame,) = _rd("H", d, 16)
                    pics[li] = out[src_frame][layers[li][0]]
            p += csz
        out.append({name: pics.get(i) for i, (name, ltype) in enumerate(layers) if ltype != 1})
        o += fsize
    return out


def flat_frame(frame):
    pics = [v for v in frame.values() if v is not None]
    img = pics[0].copy()
    for v in pics[1:]:
        img.alpha_composite(v)
    return img


def strip(frames):
    """Frames side by side, left to right: an animation's sheet."""
    w, h = frames[0].size
    sheet = Image.new("RGBA", (w * len(frames), h))
    for i, f in enumerate(frames):
        sheet.paste(f, (i * w, 0))
    return sheet


def import_v01(src):
    """The director's interface v01 (design/interfaccia-v01.md): Interface_2's layers cropped to their drawing, with
    their place on the 1280 x 720 canvas in layout.json; the cursors, the Horde's signs and the role symbols."""
    import json

    V01.mkdir(parents=True, exist_ok=True)
    face = read_frames(src / "Interface_2.aseprite")[0]
    layout = {}
    for name, img in face.items():
        if img is None or name.strip().upper() in V01_SKIP or img.getbbox() is None:
            continue
        x0, y0, x1, y1 = img.getbbox()
        img.crop((x0, y0, x1, y1)).save(V01 / f"{name}.png")
        layout[name] = [x0, y0, x1 - x0, y1 - y0]
    (V01 / "layout.json").write_text(json.dumps(layout, indent=1, sort_keys=True), encoding="utf8")
    cursors = read_frames(src / "Cursors.aseprite")[0]
    for name, img in cursors.items():
        img.save(V01 / f"{name}.png")
    for name in ("Cursor_Load", "Cursor_Unload", "Enemy_Radio", "Enemy_Alert", "Enemy_Investigate", "Enemy_Pinned", "Enemy_Retreat", "Units_Big", "Units_Small"):
        strip([flat_frame(f) for f in read_frames(src / f"{name}.aseprite")]).save(V01 / f"{name}.png")
    print(f"interfaccia v01: {len(layout)} pezzi, {len(cursors)} cursori, in {V01}")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--v01":
        import_v01(Path(sys.argv[2]) if len(sys.argv) > 2 else V01_SRC)
        sys.exit(0)
    src = Path(sys.argv[1]) if len(sys.argv) > 1 else Path.home() / "Desktop"
    import_pictures(src)
    import_font()
