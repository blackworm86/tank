"""Wheels for the vehicles modelled by hand (design/procedura-veicoli.md, 5): the open tyre of the Rats' rover, approved
by the director on 2026-12-22, for every wheeled vehicle redone the same way.

A tyre of 20 sides, its axle along X: the carcass, the sidewall open toward the outside on a rim sunk RIM_IN, half the
tyre's diameter, a little lighter than the body, with its hub and six bolts; the tread in two staggered rows of blocks
LUG proud of the carcass, stepped seen from the front and the three-quarter. Only the outer side is closed: the inner
one is hidden against the hull. One mesh a wheel: a wheel shared and turned half round on the other side would roll
backwards in the game (vehicle_model.rs: rest.rotation * rotation_x(spin)).
The wreck's wheels: `SHRED` (the segments left of a tyre in shreds on its rim) and `crushed` (a tyre torn off and
lying squashed on the ground).

    import ruote
    ruote.tyre(model, lambda: next_name(), centre, sx, r=0.58, w=0.55)     # sx = +1 its outer side toward +X
"""
import math
import bmesh
from mathutils import Matrix, Vector

LUG, RIM_IN, SIDES = 0.04, 0.09, 20      # the tread blocks' height, how deep the rim sits, the sides


def SHRED(i):
    """The segments that stand of a tyre in shreds: two in five gone, and a gap of two more."""
    return i % 5 not in (1, 2) and i not in (13, 14)


def _open_box(m, name, p, k, skip):
    """A box of the 8 points `p` (indexed i*4 + j*2 + k over its three pairs) without the face `skip` ('i0', 'j0',
    ...), the one hidden against the carcass or the rim; each face turned away from the middle."""
    bm = bmesh.new()
    v = [bm.verts.new(q) for q in p]
    mid = sum(p, Vector()) / 8
    quads = {'i0': (0, 1, 3, 2), 'i1': (4, 5, 7, 6), 'j0': (0, 1, 5, 4), 'j1': (2, 3, 7, 6), 'k0': (0, 2, 6, 4),
             'k1': (1, 3, 7, 5)}
    for side, q in quads.items():
        if side == skip:
            continue
        f = bm.faces.new([v[i] for i in q])
        f.normal_update()
        if f.normal.dot(f.calc_center_median() - mid) < 0:
            f.normal_flip()
    m.add(name, bm, k)


def tyre(m, name, c, sx, r, w, keep=lambda i: True, rim='fcerchio', key=lambda k: k, rim_r=None, hub='steel',
         bolts='gunmetal', closed=True):
    """A tyre round `c` on the forme.Model `m`, each piece named by `name()`: the carcass and the open sidewall toward
    `sx` on the segments `keep` lets stand; the rim, `rim_r` in radius (else 0.52 of the tyre's: the rover's 0.30 on
    0.58), sunk RIM_IN, its hub and six bolts; the tread's blocks in two staggered rows. `key` maps the colours (a
    wreck's steel goes dark). `closed` False leaves off the blocks' and bolts' faces hidden against the carcass and
    the rim (52 triangles a wheel, the same look: for the vehicles of many wheels)."""
    rim_r = r * 0.52 if rim_r is None else rim_r
    rc = r - LUG
    xo, xi = sx * w / 2, -sx * w / 2
    xr = xo - sx * RIM_IN
    ang = [2 * math.pi * (i + 0.5) / SIDES for i in range(SIDES + 1)]
    at = lambda x, rr, a: c + Vector((x, rr * math.cos(a), rr * math.sin(a)))
    faces = {}
    for i in range(SIDES):
        a0, a1 = ang[i], ang[i + 1]
        am = (a0 + a1) / 2
        rad = Vector((0, math.cos(am), math.sin(am)))
        if keep(i):
            faces.setdefault('rubber', []).append(([at(xi, rc, a0), at(xo, rc, a0), at(xo, rc, a1), at(xi, rc, a1)], rad))
            faces['rubber'].append(([at(xo, rc, a0), at(xo, rim_r, a0), at(xo, rim_r, a1), at(xo, rc, a1)],
                                    Vector((sx, 0, 0))))
        faces.setdefault(rim, []).append(([at(xo, rim_r, a0), at(xr, rim_r, a0), at(xr, rim_r, a1), at(xo, rim_r, a1)], -rad))
    faces[rim].append(([at(xr, rim_r, a) for a in ang[:-1]], Vector((sx, 0, 0))))
    for k, fs in faces.items():
        bm = bmesh.new()
        for pts, nrm in fs:
            f = bm.faces.new([bm.verts.new(p) for p in pts])
            f.normal_update()
            if f.normal.dot(nrm) < 0:
                f.normal_flip()
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
        m.add(name(), bm, key(k))
    for i in range(SIDES):                                             # the tread blocks
        if not keep(i):
            continue
        for row, (xa, xb) in enumerate(((xi, 0.0), (0.0, xo))):
            if (i + row) % 2 == 0:
                pts = [at(x, rr, a) for x in (xa, xb) for rr in (rc - 0.01, r) for a in (ang[i], ang[i + 1])]
                if closed:
                    m.solid(name(), pts, 'rubber')
                else:
                    _open_box(m, name(), pts, 'rubber', 'j0')
    m.cyl(name(), tuple(at(xr + sx * 0.025, 0.0, 0.0)), 0.12, 0.05, key(hub), axis='X', sides=8)   # the hub
    for k in range(6):                                                 # the bolts
        p = at(xr, 0.19 * rim_r / 0.30, math.radians(30 + 60 * k))
        pts = [p + Vector((sx * e, dy, dz)) for e in (0.0, 0.025) for dy in (-0.022, 0.022) for dz in (-0.022, 0.022)]
        if closed:
            m.solid(name(), pts, bolts)
        else:
            _open_box(m, name(), pts, bolts, 'i0')


def crushed(m, name, c, r, w, lean=-72.0, turn=-8.0, squash=0.7, key='rubber'):
    """A tyre torn off and lying on the ground at `c`, leaning `lean` degrees off upright, turned `turn`, squashed
    flat by `squash`: a plain 12-sided drum, the shape that reads at the game's distance."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=r, radius2=r, depth=w)
    bmesh.ops.transform(bm, matrix=Matrix.Translation(c) @ Matrix.Rotation(math.radians(turn), 4, 'X')
                        @ Matrix.Rotation(math.radians(lean), 4, 'Y') @ Matrix.Rotation(math.pi / 2, 4, 'Y')
                        @ Matrix.Diagonal((1.0, 1.0, squash, 1.0)), verts=bm.verts)
    return m.add(name(), bm, key)
