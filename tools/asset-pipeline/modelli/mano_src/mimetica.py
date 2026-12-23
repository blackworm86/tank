"""Our vehicles' one camouflage (the coordinator, 2026-12-22), the same on the jeep, the truck, the half-track, the
support tank and the tank destroyer, so that ours read as one group with the player's hulls: the hulls' olive `paint`
as the ground; on it small soft spots scattered, a brown rust (`stock`, not the orange `rust`) and a dark olive
(`paint3`, darker than `paint2` so that they read), as the sheets draw them; no big triangles, no diamonds, no squares.

A spot is a thin irregular disc laid on a face: eight corners at jittered radii round a random point of the face,
clipped to the face's outline (the faces of a convex piece are convex), lifted a few millimetres along its normal. The
faces under them are not cut: a spot costs about seven triangles, so the camouflage stays light on a big truck.

    import mimetica
    mimetica.dipingi(body_o, seed=5)                                        # spots on the paint's faces
    mimetica.dipingi(body_o, seed=9, keys=('VC.ghillie2',), ground='paint2')   # a canvas: recoloured, then spotted
"""
import math, random
import bmesh
import forme as F

DENSITY = 1.7                    # spots a square metre of painted face
RADIUS = (0.10, 0.24)            # their radius, metres
RUST = 0.35                      # the share of rust spots; the rest dark olive
LIFT = 0.006                     # how far a spot stands off its face, metres
MIN_AREA = 0.04                  # faces smaller than this (m²) take no spot


def _slot(me, key):
    nm = 'VC.' + key
    names = [m.name for m in me.materials]
    if nm not in names:
        me.materials.append(F.mat(key))
        names.append(nm)
    return names.index(nm)


def _clip(poly, edge_a, edge_b):
    """Sutherland-Hodgman: the part of the 2D polygon `poly` on the left of the edge a->b."""
    out = []
    side = lambda p: (edge_b[0] - edge_a[0]) * (p[1] - edge_a[1]) - (edge_b[1] - edge_a[1]) * (p[0] - edge_a[0])
    for i, p in enumerate(poly):
        q = poly[(i + 1) % len(poly)]
        sp, sq = side(p), side(q)
        if sp >= 0:
            out.append(p)
        if (sp >= 0) != (sq >= 0):
            t = sp / (sp - sq)
            out.append((p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t))
    return out


def _area(poly):
    return 0.5 * abs(sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(poly, poly[1:] + poly[:1])))


def dipingi(o, seed=5, keys=('VC.paint',), ground=None, fine=1.0, colours=('stock', 'paint3'), hidden=None, corners=8):
    """Lay the common spots on the joined mesh object `o`, on its faces of the materials `keys`; with `ground`, those
    faces first take that colour (a canvas built in its own key). `fine` divides the density (above 1, fewer spots).
    `colours`: the rust spots' key and the dark ones' (ours: stock and paint3; other uses, their own stains).
    `hidden(centre, normal)`, in the object's frame: True for a face no one sees (a belly, a skirt's inner face), which
    takes no spot. `corners`: a spot's corners (8; 6 on the player's big hulls, 4 triangles a spot instead of 6, to
    keep them in the 5000)."""
    me = o.data
    names = [m.name for m in me.materials]
    want = {i for i, nm in enumerate(names) if nm in keys}
    if not want:
        return
    rng = random.Random(seed)
    bm = bmesh.new()
    bm.from_mesh(me)
    if ground:
        g = _slot(me, ground)
        for f in bm.faces:
            if f.material_index in want:
                f.material_index = g
        want = {g}
    # the faces' convex outlines: a copy with the coplanar pieces merged
    work = bm.copy()
    bmesh.ops.dissolve_limit(work, angle_limit=math.radians(0.5), verts=work.verts[:], edges=work.edges[:],
                             delimit={'MATERIAL'})
    rust, dark = _slot(me, colours[0]), _slot(me, colours[1])
    spots = []
    for f in work.faces:
        if f.material_index not in want:
            continue
        area = f.calc_area()
        if area < MIN_AREA:
            continue
        n = f.normal.normalized()
        if hidden and hidden(f.calc_center_median(), n):
            continue
        u = (f.verts[1].co - f.verts[0].co).normalized()
        v = n.cross(u)
        o0 = f.verts[0].co.copy()
        outline = [((p.co - o0).dot(u), (p.co - o0).dot(v)) for p in f.verts]
        if _area(outline) < 1e-6:
            continue
        if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1])) < 0:
            outline = outline[::-1]                                  # counter-clockwise, for the clip
        count = int(area * DENSITY / fine + rng.random())
        tris = [(outline[0], outline[i], outline[i + 1]) for i in range(1, len(outline) - 1)]
        weights = [_area(list(t)) for t in tris]
        for _ in range(count):
            a, b, c = rng.choices(tris, weights)[0]
            r1, r2 = rng.random(), rng.random()
            if r1 + r2 > 1:
                r1, r2 = 1 - r1, 1 - r2
            cx, cy = (a[0] + (b[0] - a[0]) * r1 + (c[0] - a[0]) * r2, a[1] + (b[1] - a[1]) * r1 + (c[1] - a[1]) * r2)
            r = rng.uniform(*RADIUS)
            turn = rng.uniform(0, math.pi)
            disc = [(cx + r * rng.uniform(0.65, 1.15) * math.cos(turn + 2 * math.pi * k / corners),
                     cy + r * rng.uniform(0.65, 1.15) * math.sin(turn + 2 * math.pi * k / corners)) for k in range(corners)]
            for i in range(len(outline)):
                disc = _clip(disc, outline[i], outline[(i + 1) % len(outline)])
                if len(disc) < 3:
                    break
            if len(disc) < 3 or _area(disc) < 0.008:
                continue
            lift = LIFT * (1 + len(spots) % 3)
            spots.append(([o0 + u * x + v * y + n * lift for x, y in disc], rust if rng.random() < RUST else dark))
    work.free()
    for pts, mat in spots:
        f = bm.faces.new([bm.verts.new(p) for p in pts])
        f.material_index = mat
    bm.to_mesh(me)
    bm.free()
