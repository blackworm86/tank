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
V01_SKIP = {"LAYER 1", "LAYER 2", "CURSOR_TEST", "KEY BINDINGS", "BACK", "EXP_RADIO"}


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


def _boxes_by_columns(img):
    """The drawing's parts split by fully clear columns: [(x0, x1)] in the image's pixels, x1 excluded."""
    a = img.getchannel("A").load()
    cols = [any(a[x, y] for y in range(img.height)) for x in range(img.width)]
    out, start = [], None
    for x, c in enumerate(cols + [False]):
        if c and start is None:
            start = x
        elif not c and start is not None:
            out.append((start, x))
            start = None
    return out


def _bands(img):
    """The drawing's rows split by fully clear rows (opaque pixels only): [(y0, y1)], y1 excluded."""
    a = img.getchannel("A").load()
    rows = [any(a[x, y] == 255 for x in range(img.width)) for y in range(img.height)]
    out, start = [], None
    for y, c in enumerate(rows + [False]):
        if c and start is None:
            start = y
        elif not c and start is not None:
            out.append((start, y))
            start = None
    return out


def _opaque_runs(img, y0, y1):
    """The opaque parts of rows y0..y1 split by columns with no opaque pixel: [(x0, x1)], x1 excluded."""
    a = img.getchannel("A").load()
    cols = [any(a[x, y] == 255 for y in range(y0, y1)) for x in range(img.width)]
    out, start = [], None
    for x, c in enumerate(cols + [False]):
        if c and start is None:
            start = x
        elif not c and start is not None:
            out.append((start, x))
            start = None
    return out


def _ink_box(img, x0, x1, want=None):
    """The box [x, y, w, h] of the pixels in columns x0..x1 (of colour `want`, if given), or None."""
    px = img.load()
    pts = [(x, y) for x in range(x0, x1) for y in range(img.height) if px[x, y][3] and (want is None or px[x, y] == want + (255,))]
    if not pts:
        return None
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return [min(xs), min(ys), max(xs) - min(xs) + 1, max(ys) - min(ys) + 1]


def _text_runs(img, x0, x1):
    """A line's words in columns x0..x1, split where 4 or more clear columns part them: [[x, y, w, h]]."""
    a = img.getchannel("A").load()
    cols = [x for x in range(max(0, x0), min(x1, img.width)) if any(a[x, y] for y in range(img.height))]
    runs, cur = [], []
    for x in cols:
        if cur and x - cur[-1] > 4:
            runs.append(cur)
            cur = []
        cur.append(x)
    if cur:
        runs.append(cur)
    return [_ink_box(img, r[0], r[-1] + 1) for r in runs]


def v01_slots(face, layout):
    """The live parts of the drawing, measured on it, in canvas pixels: where the game draws what changes."""
    green = (77, 255, 61)

    def at(name, b):
        x, y = layout[name][0], layout[name][1]
        return [b[0] + x, b[1] + y, b[2], b[3]]

    def crop(name):
        x, y, w, h = layout[name]
        return face[name].crop((x, y, x + w, y + h))

    slots = {}
    bar = crop("TANK_HEALT_BAR")
    mid = bar.height // 2
    px = bar.load()
    segs, x = [], 0
    while x < bar.width:
        if px[x, mid][:3] == green and px[x, mid][3]:
            x1 = x
            while x1 < bar.width and px[x1, mid][:3] == green:
                x1 += 1
            segs.append(at("TANK_HEALT_BAR", _ink_box(bar, x, x1, green)))
            x = x1
        else:
            x += 1
    slots["health_segs"] = segs
    load = crop("LOADING_AMMO")
    slots["reload_fill"] = at("LOADING_AMMO", _ink_box(load, 0, load.width, green))
    for state in ("AMMO", "AMMO_SELECTED"):
        box, text = crop(state), crop(state + "_TEXT")
        dx = layout[state + "_TEXT"][0] - layout[state][0]
        parts = []
        for x0, x1 in _boxes_by_columns(box):
            # the box without its shadow (half-clear black): the opaque pixels only
            solid = box.copy()
            sp = solid.load()
            for j in range(solid.height):
                for i in range(solid.width):
                    if sp[i, j][3] < 255:
                        sp[i, j] = (0, 0, 0, 0)
            frame = at(state, _ink_box(solid, x0, x1))
            words = _text_runs(text, max(0, x0 - dx), max(0, x1 - dx))
            words = [at(state + "_TEXT", w) for w in words]
            part = {"box": frame, "tag": words[0], "num": words[-1]}
            if state == "AMMO_SELECTED":
                part["num_bg"] = at(state, _ink_box(box, x0 + (x1 - x0) // 2, x1, (0, 0, 0)))
            parts.append(part)
        slots[state.lower()] = parts
    def panel_and_tab(name):
        """A white-framed panel and the tab under its right end (its ▼ or ▲): the tab's opaque pixels below the
        panel's last row."""
        img = crop(name)
        a = img.getchannel("A").load()
        bottom = max(y for y in range(img.height) if a[img.width // 2, y] == 255)
        pts = [(x, y) for y in range(bottom + 1, img.height) for x in range(img.width) if a[x, y] == 255]
        xs, ys = [q[0] for q in pts], [q[1] for q in pts]
        return at(name, [0, 0, img.width, bottom + 1]), at(name, [min(xs), min(ys), max(xs) - min(xs) + 1, max(ys) - min(ys) + 1])

    def panel_and_corner_tab(name):
        """A white-framed panel whose tab sits on its bottom-right corner, inside it (the big map's ▲): the panel the
        whole piece; the tab from the highest row of the corner with a white run of 16 or more that does not reach the
        right edge, down to the corner, from the leftmost white of its rows above the frame's foot."""
        img = crop(name)
        px = img.load()
        w, h = img.size
        white = lambda x, y: px[x, y][3] == 255 and px[x, y][:3] == (255, 255, 255)
        top = None
        for y in range(h - 40, h):
            run = best = 0
            for x in range(w - 40, w - 1):
                run = run + 1 if white(x, y) else 0
                best = max(best, run)
            if best >= 16 and not white(w - 1, y):
                top = y
                break
        left = min(next(x for x in range(w - 40, w) if white(x, y)) for y in range(top, h - 4))
        return at(name, [0, 0, w, h]), at(name, [left, top, w - left, h - top])

    def line_tops(name):
        img = crop(name)
        a = img.getchannel("A").load()
        rows = [y for y in range(img.height) if any(a[x, y] for x in range(img.width))]
        tops = [y for i, y in enumerate(rows) if i == 0 or y - rows[i - 1] > 1]
        return [t + layout[name][1] for t in tops]

    radio, radio_tab = panel_and_tab("RADIO")
    radio_exp, radio_exp_tab = panel_and_tab("RADIO_EXP")
    tops = line_tops("RADIO_EXP_TEXT")
    slots["radio"] = {
        "panel": radio,
        "tab": radio_tab,
        "panel_open": radio_exp,
        "tab_open": radio_exp_tab,
        "text_x": layout["TEXT_RADIO"][0],
        "line_top": layout["TEXT_RADIO"][1],
        "line_step": tops[1] - tops[0],
    }
    mini, mini_tab = panel_and_tab("MAP_MINI")
    mm = crop("MAP_MINI").crop((0, 0, mini[2], mini[3]))
    slots["minimap"] = {"panel": mini, "tab": mini_tab, "inner": at("MAP_MINI", _ink_box(mm, 0, mm.width, (0, 0, 0)))}
    big, big_tab = panel_and_corner_tab("MAP_EXPANDED")
    bm = crop("MAP_EXPANDED").crop((0, 0, big[2], big[3]))
    slots["bigmap"] = {"panel": big, "tab": big_tab, "inner": at("MAP_EXPANDED", _ink_box(bm, 0, bm.width, (0, 0, 0)))}
    slots["cards"] = v01_cards(crop("SQUADS"), layout["SQUADS"], squad_pitch(face))
    slots["detail"] = v01_detail(crop("SQUAD_Soldier_Detail"))
    slots["order_menu"] = v01_order_menu(crop("ORDER_MENU"), crop("ORDER_MENU_TEXT"), layout)
    # the workshop's button (the scrap, its gear still to draw) and the game menu's wrench
    shop, shop_text = crop("WORKSHOP_BUTTON"), crop("WORKSHOP_TEXT")
    menu = crop("SETTINGS_BUTTON")
    slots["workshop"] = {
        "scrap": at("WORKSHOP_BUTTON", _ink_box(shop, 0, shop.width)),
        "menu": at("SETTINGS_BUTTON", _ink_box(menu, 0, menu.width)),
        "num": at("WORKSHOP_TEXT", _ink_box(shop_text, 0, shop_text.width)),
    }
    return slots


SQUAD_BLUE = (46, 123, 255)
SQUAD_PINK = (255, 63, 208)
YELLOW = (255, 242, 61)
GREEN = (77, 255, 61)


def v01_detail(card):
    """The soldier's detail card (the director's SQUAD_Soldier_Detail, drawn in squad D's pink): cut into a template
    (the squad colour white, for tinting; under the portrait black) and the test portrait without the pink round it;
    returns its size, the portrait's box and the black box's, in the card's pixels."""
    cp = card.load()
    w, h = card.size
    # the portrait: the opaque pixels of the left half that are neither the squad's colour nor the black box's black
    pts = [(x, y) for y in range(h) for x in range(w // 2) if cp[x, y][3] == 255 and cp[x, y][:3] not in (SQUAD_PINK, (0, 0, 0))]
    xs, ys = [q[0] for q in pts], [q[1] for q in pts]
    portrait = [min(xs), min(ys), max(xs) - min(xs) + 1, max(ys) - min(ys) + 1]
    pic = card.crop((portrait[0], portrait[1], portrait[0] + portrait[2], portrait[1] + portrait[3]))
    pp = pic.load()
    for y in range(pic.height):
        for x in range(pic.width):
            if pp[x, y][:3] == SQUAD_PINK:
                pp[x, y] = (0, 0, 0, 0)
    pic.save(V01 / "PORTRAIT_DETAIL_TEST.png")
    # the black box: the pure black of the right half
    box = _ink_box(card.crop((w // 2, 0, w, h)), 0, w - w // 2, (0, 0, 0))
    box = [box[0] + w // 2, box[1], box[2], box[3]]
    tpl = card.copy()
    tp = tpl.load()
    for y in range(h):
        for x in range(w):
            c = tp[x, y]
            if c[3] != 255:
                continue
            if c[:3] == SQUAD_PINK:
                tp[x, y] = (255, 255, 255, 255)
            elif portrait[0] <= x < portrait[0] + portrait[2] and portrait[1] <= y < portrait[1] + portrait[3]:
                tp[x, y] = (0, 0, 0, 255)
    tpl.save(V01 / "DETAIL.png")
    return {"w": w, "h": h, "portrait": portrait, "box": box}


def squad_pitch(face):
    """From a squad's block to the next (interface v03): the first and third squads' name buttons, both unselected,
    are two blocks apart."""
    img = face["SQUAD_BARS"]
    names = [r for r in _opaque_runs(img, *_bands(img)[0]) if r[1] - r[0] >= 90]
    return (names[2][0] - names[0][0]) // 2


def v01_cards(sq, at_xy, pitch):
    """The squads' row: four cards a squad, each a health bar and a card, measured on the first squad's four and
    repeated a block `pitch` apart; the first card cut into a template (its squad colour white, for tinting; its rank
    pips, role symbol and portrait taken out) and its parts."""
    ox, oy = at_xy[0], at_xy[1]
    comps = _boxes_by_columns(sq)
    bars, cards = comps[0:8:2], comps[1:8:2]
    px = sq.load()
    bx0, bx1 = bars[0]
    cx0, cx1 = cards[0]
    card = sq.crop((cx0, 0, cx1, sq.height))
    cp = card.load()
    # the parts, in the card's pixels
    yel = _ink_box(card, 0, card.width, YELLOW)
    pip_rows = sorted({y for y in range(card.height) for x in range(card.width) if cp[x, y][:3] == YELLOW and cp[x, y][3] == 255})
    pip_tops = [y for i, y in enumerate(pip_rows) if i == 0 or y - pip_rows[i - 1] > 1]
    pip_h = pip_rows[0] - 0
    # a pip with its black ring: the yellow's box one pixel out every way
    pw = yel[2] + 2
    first_pip_h = max(y for y in pip_rows if y < (pip_tops[1] if len(pip_tops) > 1 else 999)) - pip_tops[0] + 1 + 2
    pips = [[yel[0] - 1, t - 1] for t in pip_tops]
    pip = card.crop((pips[0][0], pips[0][1], pips[0][0] + pw, pips[0][1] + first_pip_h))
    pip.save(V01 / "PIP.png")
    # the role's box: the black square at the card's top left, as Units_Big's cell inside its 4 px ring
    icon = [0, 0, 32, 32]
    # the portrait: the black box under the icon, from the first black row under the icon box to the card's foot
    blacks = [(x, y) for y in range(32, card.height) for x in range(card.width) if cp[x, y][3] == 255 and cp[x, y][:3] != SQUAD_BLUE]
    pxs, pys = [b[0] for b in blacks], [b[1] for b in blacks]
    portrait = [min(pxs), min(pys), max(pxs) - min(pxs) + 1, max(pys) - min(pys) + 1]
    card.crop((portrait[0], portrait[1], portrait[0] + portrait[2], portrait[1] + portrait[3])).save(V01 / "PORTRAIT_TEST.png")
    # the template: squad colour to white, the pips to the card's white, the symbol to black, the portrait to black
    tpl = card.copy()
    tp = tpl.load()
    for y in range(tpl.height):
        for x in range(tpl.width):
            c = tp[x, y]
            if c[3] != 255:
                continue
            in_pips = yel[0] - 1 <= x < yel[0] + yel[2] + 1 and yel[1] - 1 <= y < yel[1] + yel[3] + 1
            in_icon = 4 <= x < 28 and 4 <= y < 28
            in_portrait = portrait[0] <= x < portrait[0] + portrait[2] and portrait[1] <= y < portrait[1] + portrait[3]
            if c[:3] == SQUAD_BLUE or in_pips:
                tp[x, y] = (255, 255, 255, 255)
            elif in_icon or in_portrait:
                tp[x, y] = (0, 0, 0, 255)
    tpl.save(V01 / "CARD.png")
    # the health bar: its black ring as drawn, the inside cleared; the game fills it
    bar = sq.crop((bx0, 0, bx1, sq.height))
    bp = bar.load()
    inner = _ink_box(bar, 0, bar.width, GREEN)
    for y in range(bar.height):
        for x in range(bar.width):
            if bp[x, y][:3] == GREEN:
                bp[x, y] = (0, 0, 0, 0)
    bar.save(V01 / "HEALTH_BAR.png")
    # the symbols without their white ring, for the cards: the black inside and the white symbol
    ub = Image.open(V01 / "Units_Big.png")
    sym = ub.copy()
    spx = sym.load()
    for y in range(sym.height):
        for x in range(sym.width):
            lx, ly = x % 32, y % 32
            inside = 4 <= lx < 28 and 4 <= ly < 28
            # the ring's rounded corners reach inside the square: 3 pixels a corner, white, not the symbol's
            corner = inside and min(lx - 4, 27 - lx) + min(ly - 4, 27 - ly) < 2
            if not inside or corner:
                spx[x, y] = (0, 0, 0, 0)
    sym.save(V01 / "UNIT_SYMBOLS.png")
    return {
        "bars": [ox + b[0] + s * pitch for s in range(4) for b in bars],
        "cards": [ox + c[0] + s * pitch for s in range(4) for c in cards],
        "y": oy,
        "card_w": cx1 - cx0,
        "bar_w": bx1 - bx0,
        "h": sq.height,
        "bar_inner": [inner[0], inner[1], inner[2], inner[3]],
        "icon": icon,
        "pips": pips,
        "portrait": portrait,
    }


def v01_order_menu(menu, text, layout):
    """The order menu cut in three bands, so it grows with its rows: the top (frame, the squad's band, the gap to the
    first row), one row, the foot (the rule, the fire rule, the pace, the frame's foot); the band apart, white, for
    tinting. Its lines measured on the drawing, from the menu's corner. The second row is the measure: the first
    row's words sit a pixel high in the drawing, the fire rule's value a pixel high too."""
    mx, my = layout["ORDER_MENU"][0], layout["ORDER_MENU"][1]
    tx, ty = layout["ORDER_MENU_TEXT"][0] - mx, layout["ORDER_MENU_TEXT"][1] - my
    tp = text.load()
    white = Image.new("RGBA", text.size)
    wp = white.load()
    hi = []
    for y in range(text.height):
        for x in range(text.width):
            if tp[x, y] == (255, 255, 255, 255):
                wp[x, y] = (255, 255, 255, 255)
            elif tp[x, y][3] == 255:
                hi.append((x, y))
    # the highlight: the coloured box behind the second row
    hx0, hx1 = min(q[0] for q in hi), max(q[0] for q in hi)
    hy0, hy1 = min(q[1] for q in hi), max(q[1] for q in hi)
    bar = [hx0 + tx, hy0 + ty, hx1 - hx0 + 1, hy1 - hy0 + 1]
    # the lines: the white ink's rows, grouped
    a = white.getchannel("A").load()
    rows = [y for y in range(white.height) if any(a[x, y] for x in range(white.width))]
    groups, cur = [], []
    for y in rows:
        if cur and y - cur[-1] > 1:
            groups.append(cur)
            cur = []
        cur.append(y)
    groups.append(cur)

    def words(g):
        band = white.crop((0, g[0], white.width, g[-1] + 1))
        return [[w[0] + tx, w[1] + g[0] + ty, w[2], w[3]] for w in _text_runs(band, 0, band.width)]

    head, r1, r2, r3, roe, pace = (words(g) for g in groups)
    row_h = r3[0][1] - r2[0][1]
    first_top = r2[0][1] - row_h
    top_h = bar[1] - row_h
    rows_n = 3
    foot_y = top_h + rows_n * row_h
    # the band: the coloured pixels of the menu's top, white; the top without them
    mp = menu.load()
    band = Image.new("RGBA", menu.size)
    bp = band.load()
    clean = menu.copy()
    cp = clean.load()
    for y in range(top_h):
        for x in range(menu.width):
            c = mp[x, y]
            if c[3] == 255 and c[:3] not in ((255, 255, 255), (0, 0, 0)):
                bp[x, y] = (255, 255, 255, 255)
                cp[x, y] = (0, 0, 0, 0)
    clean.crop((0, 0, menu.width, top_h)).save(V01 / "ORDER_TOP.png")
    band.crop((0, 0, menu.width, top_h)).save(V01 / "ORDER_BAND.png")
    menu.crop((0, top_h, menu.width, top_h + row_h)).save(V01 / "ORDER_ROW.png")
    menu.crop((0, foot_y, menu.width, menu.height)).save(V01 / "ORDER_FOOT.png")
    return {
        "w": menu.width,
        "top_h": top_h,
        "row_h": row_h,
        "foot_h": menu.height - foot_y,
        "title": [head[0][0], head[0][1]],
        "num_x": r2[0][0],
        "label_x": r2[1][0],
        "text_dy": r2[0][1] - bar[1],
        "bar_x": bar[0],
        "bar_w": bar[2],
        "roe": [roe[0][0], roe[0][1] - foot_y],
        "roe_value_x": roe[1][0],
        "pace": [pace[0][0], pace[0][1] - foot_y],
        "pace_value_x": pace[1][0],
        "first_top": first_top,
    }


def v03_buttons(face):
    """Interface v03's buttons (design/interfaccia-v01.md section 6), found by their rows in the layers, each saved as
    drawn with its shadow; one with a squad's colour also as a body (that colour cleared) and a frame (that colour
    white, for tinting). Returns their places on the canvas and the squads' block measures."""
    def element(layer, run, band):
        img = face[layer]
        x0, x1 = run
        y0, y1 = band
        reg = img.crop((x0, y0, x1 + 3, y1 + 3))
        bx = reg.getbbox()
        return img.crop((x0 + bx[0], y0 + bx[1], x0 + bx[2], y0 + bx[3])), [x0 + bx[0], y0 + bx[1], bx[2] - bx[0], bx[3] - bx[1]]

    def save(name, pic):
        pp = pic.load()
        squad = [(x, y) for y in range(pic.height) for x in range(pic.width) if pp[x, y][3] and pp[x, y][:3] in (SQUAD_BLUE, SQUAD_PINK)]
        if squad:
            body, frame = pic.copy(), Image.new("RGBA", pic.size)
            bp, fp = body.load(), frame.load()
            for x, y in squad:
                bp[x, y] = (0, 0, 0, 0)
                fp[x, y] = (255, 255, 255, pp[x, y][3])
            if name.startswith("SQ_NAME"):
                # the name is the game's: its white ink measured, then cleared to what is under it (the dark fill;
                # on the chosen squad's button, the squad's colour)
                ink = _ink_box(pic, 0, pic.width, (255, 255, 255))
                texts[name] = [ink[0], ink[1]]
                fill = next(pp[x, y] for y in range(pic.height) for x in range(pic.width) if pp[x, y][3] and pp[x, y][:3] not in (SQUAD_BLUE, SQUAD_PINK, (255, 255, 255)))  if name == "SQ_NAME" else None
                for y in range(pic.height):
                    for x in range(pic.width):
                        if pp[x, y] == (255, 255, 255, 255):
                            if fill is None:
                                bp[x, y] = (0, 0, 0, 0)
                                fp[x, y] = (255, 255, 255, 255)
                            else:
                                bp[x, y] = fill
            body.save(V01 / f"{name}.png")
            frame.save(V01 / f"{name}_FRAME.png")
        else:
            pic.save(V01 / f"{name}.png")

    out, texts = {}, {}

    def take(name, layer, run, band):
        pic, box = element(layer, run, band)
        save(name, pic)
        out[name] = box

    bars = face["SQUAD_BARS"]
    b0, b1, b2 = _bands(bars)
    row = _opaque_runs(bars, *b0)
    pause, block = row[0], row[1:]
    take("PAUSE_BTN", "SQUAD_BARS", pause, b0)
    # squad 1: its name and four buttons (state 0); squad 2's name is the chosen squad's
    take("SQ_NAME", "SQUAD_BARS", block[0], b0)
    for i, kind in enumerate(("SQ_GAIT", "SQ_ROE", "SQ_FOLLOW", "SQ_MOUNT")):
        take(f"{kind}_0", "SQUAD_BARS", block[1 + i], b0)
    take("SQ_NAME_SEL", "SQUAD_BARS", block[5], b0)
    for band, names in ((b1, ("ALL_SELECT", "ALL_FOLLOW")), (b2, ("ALL_GAIT", "ALL_ROE"))):
        for run, name in zip(_opaque_runs(bars, *band), names):
            take(name, "SQUAD_BARS", run, band)
    # the other states over squad 1's buttons, bottom up
    st = face["SQUAD_BUTTONS_STATES"]
    sb = _bands(st)
    for k, band in enumerate(reversed(sb)):
        for run in _opaque_runs(st, *band):
            i = [r[0] for r in block[1:5]].index(run[0])
            kind = ("SQ_GAIT", "SQ_ROE", "SQ_FOLLOW", "SQ_MOUNT")[i]
            take(f"{kind}_{k + 1}", "SQUAD_BUTTONS_STATES", run, band)
    # the tank's and the view's buttons, and their other states
    fsv = face["FORMATION, SPEED, VIEW"]
    f0, f1, f2 = _bands(fsv)
    for run, name in zip(_opaque_runs(fsv, *f0), ("CONES_0", "ROT_CW", "ROT_CCW")):
        take(name, "FORMATION, SPEED, VIEW", run, f0)
    systems = _opaque_runs(fsv, *f1)
    take("SYSTEM", "FORMATION, SPEED, VIEW", systems[0], f1)
    form, speed = _opaque_runs(fsv, *f2)
    take("FORM_0", "FORMATION, SPEED, VIEW", form, f2)
    take("SPEED_0", "FORMATION, SPEED, VIEW", speed, f2)
    sv = face["FORMATION, SPEED, VIEW - STATES"]
    s_bands = _bands(sv)
    take("CONES_1", "FORMATION, SPEED, VIEW - STATES", _opaque_runs(sv, *s_bands[0])[0], s_bands[0])
    for k, band in enumerate(s_bands[1:]):
        runs = _opaque_runs(sv, *band)
        take(f"FORM_{k + 1}", "FORMATION, SPEED, VIEW - STATES", runs[0], band)
        if len(runs) > 1:
            take(f"SPEED_{k + 1}", "FORMATION, SPEED, VIEW - STATES", runs[1], band)
    # the empty place a dragged soldier can go to (half-clear: every pixel counts); drawn in the squad's colour by
    # the game, so its coloured pixels are saved white with their alpha, the black ones as they are
    es = face["SQUADS_EmptySlot"]
    bx = es.getbbox()
    slot = es.crop(bx).convert("RGBA")
    px = slot.load()
    for y in range(slot.size[1]):
        for x in range(slot.size[0]):
            r, g, b, a = px[x, y]
            if a and (r, g, b) != (0, 0, 0):
                px[x, y] = (255, 255, 255, a)
    slot.save(V01 / "EMPTY_SLOT.png")
    out["EMPTY_SLOT"] = [bx[0], bx[1], bx[2] - bx[0], bx[3] - bx[1]]
    blocks = {
        "pitch": squad_pitch(face),
        "name_text": texts["SQ_NAME"],
        "name_text_sel": texts["SQ_NAME_SEL"],
        "systems": [[r[0], f1[0]] for r in systems],
    }
    return out, blocks


def import_v01(src):
    """The director's interface v01 (design/interfaccia-v01.md): Interface_2's layers cropped to their drawing, with
    their place on the 1280 x 720 canvas in layout.json; the cursors, the Horde's signs and the role symbols."""
    import json

    V01.mkdir(parents=True, exist_ok=True)
    face = read_frames(src / "Interface_3.aseprite")[0]
    layout = {}
    for name, img in face.items():
        if img is None or name.strip().upper() in V01_SKIP or img.getbbox() is None:
            continue
        x0, y0, x1, y1 = img.getbbox()
        img.crop((x0, y0, x1, y1)).save(V01 / f"{name}.png")
        layout[name] = [x0, y0, x1 - x0, y1 - y0]
    for state in ("AMMO", "AMMO_SELECTED"):
        x, y, w, h = layout[state]
        full = face[state].crop((x, y, x + w, y + h))
        for i, (x0, x1) in enumerate(_boxes_by_columns(full)):
            # white where the drawing has the round's colour: the game tints it with the loaded round's
            part = full.crop((x0, 0, x1, h))
            pp = part.load()
            for j in range(part.height):
                for k in range(part.width):
                    if pp[k, j][3] == 255 and pp[k, j][:3] != (0, 0, 0):
                        pp[k, j] = (255, 255, 255, 255)
            part.save(V01 / f"{state}_{i}.png")
            layout[f"{state}_{i}"] = [x + x0, y, x1 - x0, h]
    # the workshop's count is the game's: the drawn one cleared to the button's white
    x, y, w, h = layout["WORKSHOP_BUTTON"]
    tx, ty, tw, th = layout["WORKSHOP_TEXT"]
    shop = Image.open(V01 / "WORKSHOP_BUTTON.png")
    sp = shop.load()
    for j in range(ty - y, ty - y + th):
        for i in range(tx - x, tx - x + tw):
            if sp[i, j][3] == 255:
                sp[i, j] = (255, 255, 255, 255)
    shop.save(V01 / "WORKSHOP_BUTTON.png")
    buttons, blocks = v03_buttons(face)
    # the director, 2026-12-17 (his own mock-up, not yet in Interface_3.aseprite): the formation's and the tank's pace
    # buttons up on the systems' row, their states opening under them; up to six systems' boxes, right-aligned with
    # the rounds. Drop this once the drawing has them there.
    if buttons["FORM_0"][1] != 94:
        for k, b in buttons.items():
            if k.startswith("FORM_") or k.startswith("SPEED_"):
                b[1] -= 48
        blocks["systems"] = [[158 + 48 * k, 94] for k in range(6)]
    out = {"pieces": layout, "slots": v01_slots(face, layout), "buttons": buttons, "blocks": blocks}
    (V01 / "layout.json").write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf8")
    cursors = read_frames(src / "Cursors.aseprite")[0]
    for name, img in cursors.items():
        img.save(V01 / f"{name}.png")
    for name in ("Cursor_Load", "Cursor_Unload", "Enemy_Radio", "Eye_Detection", "Enemy_Alert", "Enemy_Investigate", "Enemy_Pinned", "Enemy_Retreat", "Units_Big", "Units_Small"):
        strip([flat_frame(f) for f in read_frames(src / f"{name}.aseprite")]).save(V01 / f"{name}.png")
    print(f"interfaccia v01: {len(layout)} pezzi, {len(cursors)} cursori, in {V01}")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--v01":
        import_v01(Path(sys.argv[2]) if len(sys.argv) > 2 else V01_SRC)
        sys.exit(0)
    src = Path(sys.argv[1]) if len(sys.argv) > 1 else Path.home() / "Desktop"
    import_pictures(src)
    import_font()
