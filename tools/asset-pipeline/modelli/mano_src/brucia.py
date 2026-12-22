"""The wrecks' burns, colour face by face (2026-12-22, the coordinator's note on the Rats' rover: «colore per faccia, non
toppe quadrate»): a wreck's big faces are cut by three families of slanting planes, unevenly spaced, then each face
takes a colour from two smooth noises at its middle, so that soot, rust and what is left of the paint run in patches
of slanting edges across the pieces. Before the paint a wreck can be bent (`bend`): the rover's roof caved in a V,
built whole and bent afterwards, so that every detail on it follows (cut first through every piece at the folds,
`cuts`). Used by ratti_rover.py, ratti_strutture.py, culto_strutture.py; for every vehicle redone by
design/procedura-veicoli.md.
    import brucia; brucia.burn(obj, {'VC.fgrigio': brucia.GREY, ...})"""
import math
import random
import bmesh
from mathutils import Vector
import forme as F

FAMILIES = ((0.0, 0.8, 0.6), (0.0, -0.75, 0.66), (0.72, 0.3, 0.62))


def noise(p, cell, seed):
    """Smooth value noise in 0..1 at the point p, `cell` metres across."""
    q = [c / cell for c in p]
    i0 = [math.floor(c) for c in q]
    f = [c - math.floor(c) for c in q]
    f = [c * c * (3 - 2 * c) for c in f]

    def h(i, j, k):
        n = ((i * 73856093) ^ (j * 19349663) ^ (k * 83492791) ^ (seed * 2654435761)) & 0xffffffff
        n = ((n ^ (n >> 13)) * 1274126177) & 0xffffffff
        return ((n ^ (n >> 16)) & 0xffff) / 65535

    acc = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (f[0] if dx else 1 - f[0]) * (f[1] if dy else 1 - f[1]) * (f[2] if dz else 1 - f[2])
                acc += w * h(i0[0] + dx, i0[1] + dy, i0[2] + dz)
    return acc


def GREY(n1, n2):
    """Sheet grey burnt: blackened grey, soot, brown rust, a little grey left."""
    return 'fruggine' if n1 > 0.64 else 'fcatrame' if n1 < 0.33 else 'fgrigio' if n2 > 0.80 else 'fasta'


def GREY4(n1, n2):
    """The same for big scenery (at most four colours): no grey left."""
    return 'fruggine' if n1 > 0.60 else 'fcatrame' if n1 < 0.38 else 'fasta'


def PINK(n1, n2):
    """The Rats' pink burnt: dirty pink under soot."""
    return 'fcatrame' if n1 < 0.38 else 'frosporca'


def STEEL(n1, n2):
    """Dark steel burnt: blackened, some soot."""
    return 'fcatrame' if n1 < 0.40 else 'fasta'


def burn(o, paint, seed=7, spacing=(0.35, 0.75), area=0.06, reach=6.0, cells=(0.9, 0.5), seeds=None, cuts=(),
         bend=None):
    """Paint the mesh object `o` face by face: the faces whose material is a key of `paint` (material name to a
    chooser of two noises) are cut where bigger than `area` m², then each takes the chooser's colour. `reach` is how
    far from the origin the planes go; `cells` the two noises' sizes (smaller on small models), `seeds` theirs (else
    seed and seed + 1). `cuts`: planes (point, normal) cut first through every face; `bend(bm)` moves the vertices
    after the cuts, before the paint."""
    me = o.data
    names = [m.name for m in me.materials]
    idx = {i: paint[nm] for i, nm in enumerate(names) if nm in paint}
    bm = bmesh.new()
    bm.from_mesh(me)
    def cut(co, no, every=False):
        dist = lambda v: (v.co - co).dot(no)
        fs = [f for f in bm.faces if (every or f.material_index in idx and f.calc_area() > area)
              and min(dist(v) for v in f.verts) < -1e-4 < 1e-4 < max(dist(v) for v in f.verts)]
        if fs:
            bmesh.ops.bisect_plane(bm, geom=fs + list({e for f in fs for e in f.edges}) + list({v for f in fs for v in f.verts}),
                                   plane_co=co, plane_no=no)

    for co, no in cuts:
        cut(Vector(co), Vector(no), True)
    rng = random.Random(seed)
    for nrm in FAMILIES:
        no, d = Vector(nrm).normalized(), -reach
        while d < reach:
            cut(no * d, no)
            d += rng.uniform(*spacing)
    if bend is not None:
        bend(bm)

    def slot(key):
        nm = 'VC.' + key
        if nm not in names:
            me.materials.append(F.mat(key)); names.append(nm)
        return names.index(nm)

    for f in bm.faces:
        if f.material_index in idx:
            c = f.calc_center_median()
            s0, s1 = seeds or (seed, seed + 1)
            f.material_index = slot(idx[f.material_index](noise(c, cells[0], s0), noise(c, cells[1], s1)))
    bm.to_mesh(me)
    bm.free()
    keep = sorted({p.material_index for p in me.polygons})             # drop the colours no face kept
    mats, idxs = [me.materials[i] for i in keep], [keep.index(p.material_index) for p in me.polygons]
    me.materials.clear()
    for m in mats:
        me.materials.append(m)
    for p, i in zip(me.polygons, idxs):
        p.material_index = i
