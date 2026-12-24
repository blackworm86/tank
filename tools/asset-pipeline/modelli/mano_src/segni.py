"""The factions' signs as plates for the models made by hand: the Desert Rats' crescent moon (their rover's roof, their
generator's lid, their antenna's footing); our green stripe, where a hull the player may drive has the crescent (the
director, 2026-12-24: the Rats' hulls driven by the player in the player's colours, without the Rats' signs; the
crescent's material `finsegna` and the stripe's `nstriscia` let the game show one or the other). Flags draw their signs
flat in bandiere.py.
    import segni; bm = segni.crescent_bm(place, r); bm = segni.stripe_bm(place, r)"""
import math
import bmesh


def crescent_bm(place, r, t=0.03, steps=8):
    """The Rats' sign, a crescent moon `r` in radius, a flat plate `t` thick in its own X-Y plane with its horns
    toward +X, set by the matrix `place`. The bite is a circle of 0.8 r, 0.45 r off: the plate is a strip of `steps`
    quads between the outer arc and the bite's, meeting at the horns."""
    off, r2 = 0.45 * r, 0.80 * r
    hx = (r * r - r2 * r2 + off * off) / (2 * off)                 # the horns, where the two circles cross
    hy = math.sqrt(r * r - hx * hx)
    a0, b0 = math.atan2(hy, hx), math.atan2(hy, hx - off)
    outer = [(r * math.cos(a0 + (2 * math.pi - 2 * a0) * i / steps), r * math.sin(a0 + (2 * math.pi - 2 * a0) * i / steps))
             for i in range(steps + 1)]
    inner = [(off + r2 * math.cos(b0 + (2 * math.pi - 2 * b0) * i / steps), r2 * math.sin(b0 + (2 * math.pi - 2 * b0) * i / steps))
             for i in range(1, steps)]
    bm = bmesh.new()
    layers = []
    for z in (0.0, t):
        o = [bm.verts.new((x, y, z)) for x, y in outer]
        layers.append((o, [o[0]] + [bm.verts.new((x, y, z)) for x, y in inner] + [o[-1]]))
    for (o, n), top in zip(layers, (False, True)):
        for i in range(steps):
            q = [o[i], o[i + 1], n[i + 1], n[i]]
            q = [v for j, v in enumerate(q) if v is not q[j - 1]]
            bm.faces.new(q if top else q[::-1])
    (ob, nb), (ot, nt) = layers
    for lo, hi in ((ob, ot), (nb, nt)):
        for i in range(steps):
            bm.faces.new((lo[i], lo[i + 1], hi[i + 1], hi[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bmesh.ops.transform(bm, matrix=place, verts=bm.verts)
    return bm


def stripe_bm(place, r, t=0.03, along='y'):
    """Our sign in the crescent's place: a band `2 r` long and `r / 2` wide, a flat plate `t` thick in the crescent's
    X-Y plane, along its Y (across the horns) or its X, set by the same matrix `place`."""
    hx, hy = (r, r / 4) if along == 'x' else (r / 4, r)
    bm = bmesh.new()
    vs = [bm.verts.new((x, y, z)) for z in (0.0, t) for x, y in ((-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy))]
    for f in ((0, 3, 2, 1), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)):
        bm.faces.new([vs[i] for i in f])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bmesh.ops.transform(bm, matrix=place, verts=bm.verts)
    return bm
