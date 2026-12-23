"""The Horde's tank, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on the director's
construction sheet references/concepts/orda_carro/orda_carro-c01.png (catalogo.toml orda_carro, step m103): an old tank
rebuilt by raiders; six scrap plates of different metals hung from a rail over each track, boxes on the fenders, two
exhaust stacks with silencers on the back plate and the engine deck's two grilles, a faceted turret with spikes, the
cupola on its left and the hatches, a chain slung across the bow, spikes on the fenders' ends and a spiked blade low
on the nose.

Traced on the sheet's side, top and rear views against its 0-6 m bar (80.67 px a metre; the rear view stands on the
side view's ground and is drawn to its scale, so the widths are taken there: 3.4 m over the fenders, the tracks'
middles 2.76 m apart). The origin is on the ground at the middle of the road wheels. Two things follow the step's
note rather than the drawing: the colours are the Horde's (blood red worn to bare metal, ochre and grey; the sheet's
khaki reads as the player's tanks in play). The gun is the sheet's, long with its muzzle brake (the coordinator,
2026-12-23). The patches are small
and their edges broken (the coordinator, 2026-12-22): tilted cuts, a frayed edge, faces of one colour merged back.

Out: tools/asset-pipeline/modelli/mano/orda_carro.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y, x
the tank's left, metres); costruisci.py with ricette/orda_carro.toml joins them, keeps the gun, lays the running gear
and writes assets/models/orda_carro.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_carro.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, math, forme, orda_macchie as mimetica
importlib.reload(forme); importlib.reload(mimetica)  # orda_macchie.py, the Horde's own copy
import bpy, bmesh
from forme import Model, tris, export, ROOT
from mathutils import Vector

m = Model('ORDA_CARRO')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'orda_carro.glb')
WL = 1.08                      # the hull's half width between the tracks (the tracks 1.12-1.64)
W = 1.70                       # the fenders' outer half width
GUARD = 1.34                   # the fenders' underside, over the tracks' top run (1.30)
FENDER = 1.47                  # the fenders' top
DECK = 1.93
RING = 1.95                    # the turret's floor
ROOF = 2.72
TRUN = (1.26, 2.30)            # the trunnions: along, up, just inside the mantlet's face (1.30)
REAR, NOSE = -2.98, 2.98
_n = [0]


def nm(prefix):
    _n[0] += 1
    return '%s.%03d' % (prefix, _n[0])


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


def side(name, x0, x1, outline, key):
    """A plate standing across x0..x1 (both sides) with the side view's `outline` (along, up)."""
    for s, sx in (('L', 1), ('R', -1)):
        m.solid('%s.%s' % (name, s), [B(sx * x, z, h) for x in (x0, x1) for z, h in outline], key)


def spike(name, base, tip, key='bare', r=0.06):
    """A four-sided spike from `base` to `tip` (game points: x, along, up), its square base across the line."""
    a, b = Vector(B(*base)), Vector(B(*tip))
    n = (b - a).normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    m.solid(name, [tuple(a + (su * u + sv * v) * r) for su in (-1, 1) for sv in (-1, 1)] + [tuple(b)], key)


def loop(name, centre, along, across, half_len, half_w, r, key, sides=3, n=6):
    """A chain link: a ring of a round bar `r` thick, `half_len` by `half_w`, round `centre` (Blender), lying in the
    plane of the unit vectors `along` and `across`."""
    c, a, b = Vector(centre), Vector(along), Vector(across)
    path = [c + a * half_len * math.cos(2 * math.pi * k / n) + b * half_w * math.sin(2 * math.pi * k / n) for k in range(n)]
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(path):
        t = (path[(i + 1) % n] - path[i - 1]).normalized()
        u = a.cross(b).normalized(); v = t.cross(u).normalized()
        rings.append([bm.verts.new(p + (u * math.cos(2 * math.pi * k / sides) + v * math.sin(2 * math.pi * k / sides)) * r)
                      for k in range(sides)])
    for i in range(n):
        A, Bv = rings[i], rings[(i + 1) % n]
        for k in range(sides):
            bm.faces.new((A[k], A[(k + 1) % sides], Bv[(k + 1) % sides], Bv[k]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return m.add(name, bm, key)


def horn(name, path, r0, key, sides=5):
    """A horn along `path` (game points), round, thinning from `r0` at its root to a point."""
    pts = [Vector(B(*p)) for p in path]
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(pts[:-1]):
        t = (pts[i + 1] - pts[max(i - 1, 0)]).normalized()
        u = t.cross(Vector((1, 0, 0)))
        if u.length < 1e-3:
            u = t.cross(Vector((0, 0, 1)))
        u.normalize(); v = t.cross(u).normalized()
        rr = r0 * (1 - i / (len(pts) - 1))
        rings.append([bm.verts.new(p + (u * math.cos(2 * math.pi * k / sides) + v * math.sin(2 * math.pi * k / sides)) * rr)
                      for k in range(sides)])
    tip = bm.verts.new(pts[-1])
    for A, Bv in zip(rings, rings[1:]):
        for k in range(sides):
            bm.faces.new((A[k], A[(k + 1) % sides], Bv[(k + 1) % sides], Bv[k]))
    for k in range(sides):
        bm.faces.new((rings[-1][k], rings[-1][(k + 1) % sides], tip))
    bm.faces.new(rings[0][::-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return m.add(name, bm, key)


def join(prefix, name):
    """The pieces whose names start with `prefix` joined into one called `name` (fewer draws, one paint)."""
    objs = [o for o in m.objs if o.name.startswith(prefix)]
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    keep = [o for o in m.objs if o not in objs]
    if len(objs) > 1:
        bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.name = o.data.name = name
    m.objs[:] = keep + [o]
    return o


# ---- HULL: the lower hull between the tracks (dark brown, as the sheet's running gear behind the wheels), the upper hull and its glacis, the fenders --------------------------
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR, 0.70), (REAR + 0.30, 0.42), (2.30, 0.42), (NOSE - 0.05, 0.92),
                                                  (NOSE - 0.05, GUARD), (REAR, GUARD))], 'rbrown', mirror=True)
m.solid('HULL_upper', [B(WL, z, h) for z, h in ((REAR, GUARD), (REAR, 1.62), (-2.75, 1.76), (-2.55, DECK),
                                                  (1.96, DECK), (NOSE, 1.50), (NOSE, GUARD))], 'rred2', mirror=True)
side('HULL_fender', WL, W, ((REAR - 0.02, 1.30), (-2.86, FENDER), (2.78, FENDER), (3.06, 1.26), (3.06, 1.20),
                            (2.80, GUARD), (-2.86, GUARD)), 'rred2')
# the fenders' boxes, their lids a little wider, their hasps
for z0, z1, key in ((-1.98, -1.02, 'rgrey'), (-0.56, 0.80, 'rbrown')):
    both(nm('HULL_box'), 1.16, 1.56, z0, z1, FENDER, 1.86, key)
    both(nm('HULL_lid'), 1.14, 1.58, z0 - 0.02, z1 + 0.02, 1.86, 1.92, 'gunmetal')
# the scrap plates over the tracks, hung from a rail by a strap each: their outlines as the side view draws them,
# each its own metal (dark red, yellow, bare, grey; two yellow, the coordinator 2026-12-23), so they read apart from the body
both('HULL_rail', W, W + 0.03, -2.45, 2.38, 1.40, 1.46, 'gunmetal')
PLATES = ((((-2.42, 1.42), (-1.62, 1.42), (-1.60, 1.04), (-1.70, 0.95), (-2.30, 0.97), (-2.42, 1.08)), 'rred'),
          (((-1.56, 1.42), (-1.06, 1.42), (-1.04, 0.95), (-1.50, 0.93), (-1.58, 1.02)), 'rocra'),
          (((-0.98, 1.42), (-0.12, 1.42), (-0.16, 0.96), (-0.40, 0.80), (-0.86, 0.86), (-0.98, 1.00)), 'plate'),
          (((-0.04, 1.42), (0.76, 1.42), (0.72, 1.02), (0.50, 0.88), (0.06, 0.90), (-0.04, 1.02)), 'rocra'),
          (((0.84, 1.42), (1.56, 1.42), (1.58, 1.04), (1.44, 0.90), (0.92, 0.95)), 'rgrey'),
          (((1.64, 1.42), (2.36, 1.42), (2.34, 1.10), (2.18, 0.98), (1.72, 0.98), (1.64, 1.06)), 'rred'))
for outline, key in PLATES:
    side(nm('HULL_plate'), W + 0.03, W + 0.07, outline, key)
    mid = sum(z for z, _ in outline) / len(outline)
    both(nm('HULL_strap'), W + 0.07, W + 0.10, mid - 0.05, mid + 0.05, 1.22, 1.48, 'gunmetal')
# the engine deck: two grilles of slats, an access plate ahead of them
for i in range(5):
    both(nm('HULL_slat'), 0.15, 0.85, -2.72 + i * 0.15, -2.66 + i * 0.15, DECK - 0.01, DECK + 0.03, 'gunmetal')
both('HULL_access', 0.30, 0.90, -1.95, -1.25, DECK, DECK + 0.025, 'plate')
# the back plate: the two stacks with their silencers, the access door, the tow lugs
for s, sx in (('L', 1), ('R', -1)):
    m.cyl('HULL_silencer.' + s, B(sx * 0.55, REAR - 0.14, 1.18), 0.15, 0.44, 'rbrown', sides=8)
    m.cyl('HULL_stack.' + s, B(sx * 0.55, REAR - 0.14, 1.58), 0.075, 0.36, 'gunmetal', sides=6)
box('HULL_door', -0.30, 0.30, REAR - 0.03, REAR, 0.85, 1.32, 'plate')
both('HULL_lug', 0.62, 0.78, REAR - 0.10, REAR, 0.55, 0.75, 'gunmetal')
# the glacis: two octagonal hatches, the driver's periscope, a headlamp
for s, sx in (('L', 1), ('R', -1)):
    m.cyl('HULL_hatch.' + s, B(sx * 0.52, 1.45, DECK + 0.02), 0.26, 0.05, 'plate', sides=8)
box('HULL_periscope', 0.10, 0.40, 2.05, 2.25, 1.86, 1.98, 'gunmetal')
m.cyl('HULL_lamp', B(-0.55, 2.62, 1.80), 0.10, 0.16, 'gunmetal', axis='Y', sides=8)
# the chain slung across the bow from two eyes: seven big links, turned in turn, as the front view draws them
for s, sx in (('L', 1), ('R', -1)):
    box('HULL_eye.' + s, *sorted((sx * 0.80, sx * 0.97)), 2.84, NOSE + 0.04, 1.48, 1.64, 'gunmetal')
N = 7
for i in range(N):
    t = (i + 0.5) / N
    x, h = 0.86 - 1.72 * t, 1.54 - 0.40 * (1 - (2 * t - 1) ** 2)
    z = NOSE + 0.06 + 0.06 * (1 - (2 * t - 1) ** 2)
    slope = 0.40 * 4 * (2 * t - 1) / 1.72                          # the sag's slope across, for the links to follow it
    along = Vector((-1.0, 0.0, -slope)).normalized()
    across = Vector((0, 0, 1)) if i % 2 == 0 else Vector((0, -1, 0))
    if i % 2 == 0:
        across = (across - along * across.dot(along)).normalized()
    loop('HULL_link%d' % i, B(x, z, h), along, across, 0.16, 0.10, 0.05, 'gunmetal')
# the two horns low on the nose, one each side, curving forward and down, their tips turned up
for s, sx in (('L', 1), ('R', -1)):
    box('HULL_hornbase.' + s, *sorted((sx * 0.56, sx * 0.88)), 2.80, 3.02, 0.80, 1.12, 'gunmetal')
    horn('HULL_horn.' + s, [(sx * 0.72, 2.98, 0.98), (sx * 0.76, 3.22, 0.84), (sx * 0.80, 3.44, 0.62),
                            (sx * 0.82, 3.60, 0.52), (sx * 0.83, 3.72, 0.58)], 0.12, 'bare')
for i, (x, h) in enumerate(((1.30, 1.36), (1.56, 1.36), (-1.30, 1.36), (-1.56, 1.36))):
    spike('HULL_spike%d' % i, (x, NOSE + 0.02, h), (x, NOSE + 0.46, h + 0.04))

# ---- TURRET: a faceted box, its sides leaning in, the mantlet on its nose, the cupola, hatches, spikes -------------
m.solid('TURRET_body', [B(x, z, h) for x, z, h in ((0.74, -1.45, RING + 0.10), (1.02, 0.15, RING), (0.74, 1.12, RING),
                                                     (0.60, -1.28, ROOF), (0.86, 0.15, ROOF), (0.58, 0.92, ROOF))],
        'rred2', mirror=True)
m.solid('TURRET_mantlet', [B(x, z, h) for x in (0.46, -0.46) for z, h in ((1.02, 2.04), (1.02, 2.62), (1.30, 2.10),
                                                                           (1.30, 2.56))], 'steel')
# the collar standing out of the mantlet round the gun's sleeve: the sleeve runs into it, so no gap shows before
# the gun's root at any elevation (rule M8's cut, as on our tanks)
m.cyl('TURRET_collar', B(0, 1.40, TRUN[1]), 0.25, 0.24, 'gunmetal', axis='Y', sides=10)
m.cyl('TURRET_cupola', B(0.50, -0.30, ROOF + 0.11), 0.36, 0.22, 'rgrey', sides=8)
m.cyl('TURRET_cuplid', B(0.50, -0.30, ROOF + 0.24), 0.24, 0.05, 'plate', sides=8)
for i, z in enumerate((-0.55, -0.05)):
    box('TURRET_vision%d' % i, 0.40, 0.62, z - 0.08, z + 0.08, ROOF + 0.18, ROOF + 0.27, 'gunmetal')
m.cyl('TURRET_hatch', B(-0.48, -0.15, ROOF + 0.02), 0.24, 0.05, 'plate', sides=8)
m.cyl('TURRET_dome', B(0.52, 0.45, ROOF + 0.05), 0.16, 0.10, 'rgrey', sides=6)
box('TURRET_vent', -0.50, -0.30, 0.42, 0.62, ROOF, ROOF + 0.08, 'gunmetal')
box('TURRET_stripe', -0.22, 0.22, -1.26, 0.90, ROOF - 0.005, ROOF + 0.012, 'rocra')
box('TURRET_bin', -0.36, 0.36, -1.52, -1.40, 2.18, 2.52, 'plate')
for s, sx in (('L', 1), ('R', -1)):
    for i, (z, h) in enumerate(((-1.25, 2.55), (-0.55, 2.40), (0.15, 2.45), (0.75, 2.35))):
        x = 0.74 + (1.02 - 0.74) * (1 - abs(z - 0.15) / 1.6) - 0.10 * (h - RING) / (ROOF - RING) * 2
        spike('TURRET_spike%d.%s' % (i, s), (sx * x, z, h), (sx * (x + 0.40), z - 0.10, h + 0.06))
    spike('TURRET_spikeb.' + s, (sx * 0.62, -1.40, 2.40), (sx * 0.78, -1.86, 2.44))

# ---- GUN: long as the sheet draws it (the coordinator, 2026-12-23: the short gun made it another vehicle), a heavier
# sleeve running into the collar, the barrel, the muzzle brake with two windows each side ----------------------------
m.lathe('GUN_barrel', [(-1.30, 0.15), (-2.05, 0.15), (-2.05, 0.10), (-3.42, 0.10), (-3.42, 0.16), (-3.92, 0.16)],
        'steel', centre=(0.0, TRUN[1]), sides=8)
for z0 in (3.50, 3.70):
    box('GUN_window%d' % int(z0 * 100), -0.165, 0.165, z0, z0 + 0.13, TRUN[1] - 0.07, TRUN[1] + 0.07, 'gunmetal')

# ---- the paint: one hull and one turret, the Horde's patches small with broken edges ------------------------------
body = join('HULL_', 'HULL_body')
tur = join('TURRET_', 'TURRET_body')
gun = join('GUN_', 'GUN_body')
# the paint: the body's ground, then small irregular spots laid on the faces (orda_macchie.py, a copy of our vehicles' mimetica.py), bare
# plate and grey rust, then fewer yellow; the faces under them are not cut
HULL_GROUND, TURRET_GROUND = 'rvivo', 'rvivo'
mimetica.RADIUS = (0.12, 0.28)
mimetica.DENSITY = 1.2
for o, ground, sd in ((body, HULL_GROUND, 31), (tur, TURRET_GROUND, 37)):
    mimetica.dipingi(o, seed=sd, keys=('VC.rred2',), ground=ground, colours=('plate', 'rgrey'))
    mimetica.LIFT = 0.0045
    mimetica.dipingi(o, seed=sd + 1, keys=('VC.' + ground,), fine=2.5, colours=('rocra', 'rred'))
    mimetica.LIFT = 0.006

print('ORDA_CARRO', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli', {o.name: tris([o]) for o in m.objs},
      {o.name: len(o.data.materials) for o in m.objs})
if 'export' in sys.argv:
    export(m, OUT)
