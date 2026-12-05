"""Concept sheets for the bridge construction rules (design/bridge-rules.md).

Draws the three bridge kinds of the asset Studio (wood, concrete, steel) voxel by voxel at the game's
25 cm grid, in the four voxel directions (0, 45, 90, 135 degrees), with a side elevation and the length
variants the rules allow. Every size comes from RULES below, the same table the rules document gives.

Run: python tools/asset-pipeline/bridges/bridge_sheets.py [out_dir]
Writes ponti-legno.png, ponti-cemento.png, ponti-ferro.png and ponti-direzioni.png.
"""

import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

VOX = 0.25  # metres per voxel

# The fixed parameters of each kind (metres). Kept equal to the table in design/bridge-rules.md.
RULES = {
    "legno": dict(module=4.0, widths={"pista": 4.5, "strada": 6.0}, edge=0.5, abut=3.0, deck_z=1.5,
                  bank_z=1.5, bed_z=-1.0, max_modules=3, name="Legno: campata 4 m, fino a 12 m"),
    "cemento": dict(module=10.0, widths={"strada": 7.0, "statale": 9.0}, edge=0.5, abut=3.0, deck_z=3.0,
                    bank_z=3.0, bed_z=-1.5, max_modules=4, name="Cemento: campata 10 m, da 12 a 40 m"),
    "ferro": dict(module=6.0, widths={"strada": 7.0}, edge=0.5, abut=3.0, deck_z=2.5, bank_z=2.5,
                  bed_z=-1.5, max_modules=10, name="Ferro: pannello 6 m, da 40 a 60 m (oltre: due travate)"),
}

C = {  # palette, one colour per part so the plan reads at a glance
    "bank": (196, 160, 110), "bank2": (178, 143, 96), "water": (70, 120, 150), "water2": (82, 134, 164),
    "bed": (120, 96, 70),
    "plank": (139, 100, 62), "plank2": (120, 84, 50), "log": (96, 66, 40), "crib": (110, 104, 96),
    "trestle": (82, 58, 36), "rail": (70, 48, 30),
    "asphalt": (78, 78, 80), "line": (222, 190, 60), "parapet": (196, 192, 184), "joint": (60, 60, 62),
    "pier_c": (170, 166, 158), "abut_c": (150, 146, 138),
    "chord": (132, 92, 70), "chord2": (112, 76, 58), "brace": (150, 108, 84), "deck_s": (150, 140, 124),
    "masonry": (160, 120, 96),
    "bg": (236, 232, 224), "ink": (40, 36, 32),
}


def font(size):
    for name in ("segoeui.ttf", "arial.ttf", "DejaVuSans.ttf"):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            pass
    return ImageFont.load_default()


F_T, F_S, F_XS = font(26), font(17), font(13)


def layout(kind, width_key, n):
    """The bridge in local metres: u along the road from the first abutment's back, v across from the axis."""
    r = RULES[kind]
    w = r["widths"][width_key]
    span = n * r["module"]
    total = span + 2 * r["abut"]
    return dict(r=r, w=w, span=span, total=total, n=n, kind=kind)


def near_joint(s, m, span, tol):
    """True within `tol` metres of a joint between two modules (not the ends)."""
    return 0 < s < span and min(s % m, m - s % m) < tol


def plan_part(L, u, v):
    """The part seen from above at local (u, v), or None outside the bridge."""
    r, w, kind = L["r"], L["w"], L["kind"]
    a, span, e, m = r["abut"], L["span"], r["edge"], r["module"]
    half = w / 2
    in_span = a <= u < a + span
    in_abut = (0 <= u < a) or (a + span <= u < L["total"])
    s = u - a
    if kind == "legno":
        if in_abut and abs(v) < half + e + 0.5:
            return "crib" if abs(v) > half or (u % 1.0) < 0.5 else "log"
        if in_span:
            if half <= abs(v) < half + e:
                return "log"  # the kerb log on each edge
            if abs(v) < half:
                return "plank" if (s % 0.5) < 0.25 else "plank2"  # planks laid across
            if half + e <= abs(v) < half + e + 0.5 and near_joint(s, m, span, 0.25):
                return "trestle"  # the bent's cap sticks out past the deck
        return None
    if kind == "cemento":
        if in_abut:
            if abs(v) < half:
                return "asphalt"
            if abs(v) < half + e:
                return "parapet"
            if abs(v) < half + e + 0.5:
                return "abut_c"  # wing walls
            return None
        if in_span:
            if half <= abs(v) < half + e:
                return "parapet"
            if abs(v) < half:
                if near_joint(s, m, span, 0.25):
                    return "joint"
                if abs(v) < 0.125 and (s % 3.0) < 1.5:
                    return "line"
                return "asphalt"
            if half + e <= abs(v) < half + e + 0.5 and near_joint(s, m, span, 0.5):
                return "pier_c"  # the pier cap shows past the parapet
        return None
    if kind == "ferro":
        if in_abut and abs(v) < half + e + 0.75:
            return "masonry"
        if in_span:
            if half <= abs(v) < half + e:
                return "chord"  # top chord of each truss
            if abs(v) < half:
                p = s % m
                if min(p, m - p) < 0.25:
                    return "chord2"  # a cross beam of the top bracing at each panel point
                x = (p / m) * 2 * half - half  # the X of the top bracing, corner to corner of the panel
                if abs(v - x) < 0.3 or abs(v + x) < 0.3:
                    return "brace"
                return "deck_s"
        return None
    return None


def draw_plan(L, angle, px, river_w):
    """A top view, voxel by voxel, of the bridge turned to `angle`, with the river across it."""
    th = math.radians(angle)
    cu, sv = math.cos(th), math.sin(th)
    half_ext = L["total"] / 2 + 6
    ext_v = L["w"] / 2 + 6
    corners = [(su * half_ext, sw * ext_v) for su in (-1, 1) for sw in (-1, 1)]
    xs = [a * cu - b * sv for a, b in corners]
    ys = [a * sv + b * cu for a, b in corners]
    nx = int(math.ceil((max(xs) - min(xs)) / VOX))
    ny = int(math.ceil((max(ys) - min(ys)) / VOX))
    img = Image.new("RGB", (nx * px, ny * px), C["bg"])
    d = ImageDraw.Draw(img)
    x0, y0 = min(xs), min(ys)
    mid = L["total"] / 2
    for j in range(ny):
        for i in range(nx):
            x = x0 + (i + 0.5) * VOX
            y = y0 + (j + 0.5) * VOX
            u = x * cu + y * sv + mid
            v = -x * sv + y * cu
            if abs(u - mid) > half_ext or abs(v) > ext_v:
                continue
            part = plan_part(L, u, v)
            if part is None:
                wet = abs(u - mid) < river_w / 2
                ripple = ((i + j) // 3) % 5 == 0
                part = ("water2" if ripple else "water") if wet else ("bank2" if (i * 7 + j * 3) % 11 == 0 else "bank")
            d.rectangle([i * px, (ny - 1 - j) * px, i * px + px - 1, (ny - 1 - j) * px + px - 1], fill=C[part])
    return img


def draw_elevation(L, px, river_w):
    """A side view along the road, voxel by voxel: banks, water, piers, deck, edges, trusses."""
    r, kind = L["r"], L["kind"]
    a, span, m = r["abut"], L["span"], r["module"]
    pad = 6.0
    u0, u1 = -pad, L["total"] + pad
    z0, z1 = r["bed_z"] - 1.0, r["deck_z"] + (6.0 if kind == "ferro" else 2.0)
    nx, nz = int((u1 - u0) / VOX), int((z1 - z0) / VOX)
    img = Image.new("RGB", (nx * px, nz * px), C["bg"])
    d = ImageDraw.Draw(img)
    mid = L["total"] / 2
    dz = r["deck_z"]

    def part(u, z):
        s = u - a
        wet = abs(u - mid) < river_w / 2
        dist = abs(u - mid) - river_w / 2
        ground = r["bank_z"] if dist > 2 else r["bed_z"] + (r["bank_z"] - r["bed_z"]) * max(dist, 0) / 2
        inside = a <= u < a + span
        ends = (0 <= u < a) or (a + span <= u < L["total"])
        joint = near_joint(s, m, span, 0.25)
        if kind == "legno":
            if ends and ground <= z < dz:
                return "crib"
            if inside and dz - 0.25 <= z < dz:
                return "plank"
            if inside and dz - 0.75 <= z < dz - 0.25:
                return "log"  # stringers
            if inside and dz <= z < dz + 0.5:
                return "log"  # kerb log
            if inside and dz + 0.5 <= z < dz + 1.0 and ((s % 2.0) < 0.25 or abs(z - (dz + 0.85)) < 0.13):
                return "rail"
            if joint and ground <= z < dz - 0.75:
                return "trestle"
            q = min(s % m, m - s % m)
            if inside and near_joint(s, m, span, 1.0) and ground <= z < dz - 0.75:
                if abs((dz - 0.75 - z) - q * (dz - 0.75 - ground)) < 0.25:
                    return "trestle"  # cross braces of the bent
        if kind == "cemento":
            if ends and ground <= z < dz:
                return "abut_c"
            if inside and dz - 0.5 <= z < dz:
                return "pier_c"
            if inside and dz - 1.25 <= z < dz - 0.5 and (s % 2.0) < 0.5:
                return "abut_c"  # the beams under the slab
            if 0 <= u < L["total"] and dz <= z < dz + 1.0:
                return "parapet"
            if near_joint(s, m, span, 0.75) and dz - 1.25 <= z < dz - 0.5:
                return "pier_c"  # cap beam
            if joint and ground <= z < dz - 0.5:
                return "pier_c"
        if kind == "ferro":
            if ends and ground <= z < dz:
                return "masonry"
            if inside and dz - 0.5 <= z < dz:
                return "deck_s"
            if inside:
                p = s % m
                k = int(s // m)
                endk = L["n"] - 1
                top = dz + 5.0
                if k == 0:
                    top = dz + 5.0 * (s / m)
                elif k == endk:
                    top = dz + 5.0 * ((span - s) / m)
                if top - 0.5 <= z < top and z >= dz:
                    return "chord"
                if dz <= z < dz + 0.5:
                    return "chord"
                if min(p, m - p) < 0.25 and dz <= z < top:
                    return "chord2"
                if 0 < k < endk and dz <= z < dz + 5.0:
                    h = (z - dz) / 5.0
                    if abs(p / m - h) < 0.05 or abs(p / m - (1 - h)) < 0.05:
                        return "brace"
        if z < ground:
            return "bed"
        if wet and z < 0:
            return "water"
        return None

    for j in range(nz):
        for i in range(nx):
            p = part(u0 + (i + 0.5) * VOX, z0 + (j + 0.5) * VOX)
            if p:
                d.rectangle([i * px, (nz - 1 - j) * px, i * px + px - 1, (nz - 1 - j) * px + px - 1], fill=C[p])
    return img


def frame(img, title, px=4):
    """A panel: the picture with a title over it and a 5 m scale bar under it."""
    W, H = max(img.width + 20, 360), img.height + 64
    out = Image.new("RGB", (W, H), C["bg"])
    out.paste(img, (10, 34))
    d = ImageDraw.Draw(out)
    d.text((10, 6), title, fill=C["ink"], font=F_S)
    bar = int(5 / VOX) * px
    y = H - 20
    d.rectangle([10, y, 10 + bar, y + 6], fill=C["ink"])
    d.text((16 + bar, y - 6), "5 m  (un quadratino = 25 cm)", fill=C["ink"], font=F_XS)
    return out


def stack(rows, gap=16):
    rows = [r for r in rows if r]
    W = max(sum(i.width for i in row) + gap * (len(row) - 1) for row in rows)
    H = sum(max(i.height for i in row) for row in rows) + gap * (len(rows) - 1)
    out = Image.new("RGB", (W, H), C["bg"])
    y = 0
    for row in rows:
        x = 0
        for im in row:
            out.paste(im, (x, y))
            x += im.width + gap
        y += max(i.height for i in row) + gap
    return out


def titled(img, title, notes):
    head = 50 + 22 * len(notes)
    out = Image.new("RGB", (img.width + 40, img.height + head + 20), C["bg"])
    d = ImageDraw.Draw(out)
    d.text((20, 12), title, fill=C["ink"], font=F_T)
    for k, n in enumerate(notes):
        d.text((20, 48 + 22 * k), n, fill=C["ink"], font=F_S)
    out.paste(img, (20, head))
    return out


def sheet(kind, width_key, n, river_w, first, notes, px=4):
    L = layout(kind, width_key, n)
    r = RULES[kind]
    p0 = frame(draw_plan(L, 0, px, river_w), f"Pianta a 0 gradi: {n} x {r['module']:g} m = {L['span']:g} m", px)
    p45 = frame(draw_plan(L, 45, px, river_w), "La stessa pianta a 45 gradi: bordi a gradino 1:1", px)
    el = frame(draw_elevation(L, px, river_w), "Prospetto laterale", px)
    vars_ = []
    for k in range(first, r["max_modules"] + 1):
        Lk = layout(kind, width_key, k)
        vars_.append(frame(draw_plan(Lk, 0, 2, max(Lk["span"] - 2, 2)), f"{k} x {r['module']:g} m = {Lk['span']:g} m", 2))
    rows = [[p0, p45], [el], vars_[:4], vars_[4:]]
    return titled(stack(rows), r["name"], notes)


def directions(px=3):
    """The four voxel directions for each kind, same bridge, so the turned ones can be compared."""
    rows = []
    for kind, wk, n, rw in (("legno", "strada", 3, 9), ("cemento", "strada", 3, 24), ("ferro", "strada", 7, 38)):
        L = layout(kind, wk, n)
        rows.append([frame(draw_plan(L, a, px, rw), f"{kind}, {a} gradi", px) for a in (0, 45, 90, 135)])
    return titled(stack(rows), "Le quattro direzioni dei voxel", [
        "Il ponte segue l'asse della strada: 0, 45, 90 o 135 gradi. Il fiume gli passa sotto ad angolo retto.",
        "Le misure non cambiano con la direzione: a 45 gradi i bordi diventano gradini da un voxel.",
    ])


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "design/art/ponti")
    out.mkdir(parents=True, exist_ok=True)
    sheet("legno", "strada", 3, 9.0, 1, [
        "Strada larga 6 m (pista 4,5 m), un tronco di bordo da 0,5 m per lato.",
        "Tavole posate di traverso, un cavalletto a ogni giunto ogni 4 m; spalle a cassone di tronchi e sassi.",
    ]).save(out / "ponti-legno.png")
    sheet("cemento", "strada", 3, 24.0, 2, [
        "Strada larga 7 m (statale 9 m), parapetto da 0,5 m per lato, linea gialla in mezzo.",
        "Un giunto scuro e una pila a due colonne ogni 10 m; spalle con muri d'ala.",
    ]).save(out / "ponti-cemento.png")
    sheet("ferro", "strada", 8, 44.0, 7, [
        "Strada larga 7 m fra due travature alte 5 m; dall'alto si leggono i due correnti e le X dei controventi.",
        "Un pannello ogni 6 m, travata unica da 7 a 10 pannelli; spalle in muratura.",
    ]).save(out / "ponti-ferro.png")
    directions().save(out / "ponti-direzioni.png")
    print("scritto in", out)


if __name__ == "__main__":
    main()
