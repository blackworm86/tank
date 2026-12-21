"""The Horde's tank, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_carro/orda_carro-c01.png (catalogo.toml orda_carro, step m103): an old tank rebuilt by
raiders, scrap plates hung as a skirt over the tracks, spikes on the turret and the bow, a ram under the nose, boxes
along the hull's sides, two exhaust stacks at the back.

Measured on the sheet's side and top views against its 0-6 m bar. Two things follow the step's note rather than the
drawing: the hull is the Horde's blood red with yellow and grey patches (the sheet's khaki ground reads as the
player's tank in play), and the gun is short and thick, out of the mantlet by about a third of the hull's length,
with no muzzle brake. The origin is on the ground under the middle of the tracks.

Out: tools/asset-pipeline/modelli/mano/orda_carro.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y, x
the tank's left, metres); costruisci.py with ricette/orda_carro.toml cuts the parts, keeps the gun, lays the running
gear and writes assets/models/orda_carro.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_carro.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, patches, ROOT
from mathutils import Vector

m = Model('ORDA_CARRO')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'orda_carro.glb')
W = 1.60                       # the fenders' outer half width (3.2 m over them)
SIDE = 1.10                    # the upper hull's side, over the tracks' inner edge (the tracks 1.08-1.58)
WL = 1.04                      # the lower hull's half width, between the tracks
DECK = 1.86
GUARD = 1.34                   # the fenders' underside, over the tracks' top run (1.28)
FENDER = 1.44                  # the fenders' top
RING = 1.88                    # the turret's floor (the ring's plane)
ROOF = 2.72
TRUN = (1.10, 2.30)            # the trunnions: along, up
REAR, NOSE = -3.02, 2.73


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


def spike(name, base, tip, key='bare', r=0.06):
    """A four-sided spike from `base` to `tip` (game points: x, along, up), its square base across the line."""
    a, b = Vector(B(*base)), Vector(B(*tip))
    n = (b - a).normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    m.solid(name, [tuple(a + (su * u + sv * v) * r) for su in (-1, 1) for sv in (-1, 1)] + [tuple(b)], key)


# ---- HULL: the lower hull between the tracks with the bow plate, the upper hull with its glacis, the ram ------------
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR, 0.62), (REAR + 0.25, 0.42), (2.25, 0.42), (NOSE, 0.95),
                                                  (NOSE, GUARD), (REAR, GUARD))], 'rred2', mirror=True)
m.solid('HULL_upper', [B(SIDE, z, h) for z, h in ((REAR, GUARD), (REAR, DECK - 0.10), (REAR + 0.20, DECK),
                                                    (1.55, DECK), (NOSE, 1.46), (NOSE, GUARD))], 'rred2', mirror=True)
m.solid('HULL_ram', [B(x, z, h) for x in (0.85, -0.85) for z, h in ((2.55, 0.80), (2.55, 0.52), (3.40, 0.60))],
        'steel')
# the fenders outboard of the hull, the boxes on them, the scrap plates hung over the tracks from a rail
both('HULL_fender', SIDE, W, REAR + 0.10, NOSE - 0.05, GUARD, FENDER, 'rbrown')
both('HULL_boxa', SIDE, 1.55, -2.14, -1.12, FENDER, 1.76, 'rgrey')
both('HULL_boxb', SIDE, 1.55, -0.78, 0.75, FENDER, 1.76, 'rbrown')
for i, (z0, z1, drop, key) in enumerate(((-2.27, -1.58, 0.86, 'rred'), (-1.49, -0.96, 0.92, 'ryel'),
                                         (-0.90, -0.16, 0.84, 'plate'), (-0.09, 0.65, 0.90, 'rred'),
                                         (0.68, 1.30, 0.86, 'ryel'), (1.37, 1.99, 0.92, 'plate'))):
    both('HULL_plate%d' % i, W, W + 0.04, z0, z1, drop, FENDER - 0.04, key)
# the engine deck's grilles, flush, the two stacks behind and the tow plate
both('HULL_grille', 0.10, 0.85, -2.80, -2.20, DECK - 0.01, DECK + 0.015, 'gunmetal')
for s, sx in (('L', 1), ('R', -1)):
    m.cyl('HULL_stack.' + s, B(sx * 0.62, REAR - 0.11, 1.62), 0.09, 0.46, 'gunmetal', sides=6)
box('HULL_tow', -0.40, 0.40, REAR - 0.08, REAR, 0.68, 0.92, 'gunmetal')
# the chain across the glacis and the bow's spikes
box('HULL_chain', -0.95, 0.95, 2.20, 2.32, 1.62, 1.70, 'gunmetal')
for i, (x, h) in enumerate(((1.30, 1.40), (0.65, 1.15), (-0.65, 1.15), (-1.30, 1.40))):
    spike('HULL_spike%d' % i, (x, NOSE - 0.05, h), (x, NOSE + 0.40, h + 0.08))

# ---- TURRET: a hexagonal box, its sides leaning in, spikes on its back corners, the mantlet on its nose --------------
m.solid('TURRET_body', [B(x, z, h) for x, z, h in ((0.70, -1.62, RING), (1.00, -0.95, RING), (1.00, 0.55, RING),
                                                     (0.62, 0.98, RING), (0.60, -1.52, ROOF), (0.86, -0.90, ROOF),
                                                     (0.86, 0.45, ROOF), (0.50, 0.85, ROOF))], 'rred2', mirror=True)
box('TURRET_mantlet', -0.45, 0.45, 0.85, 1.20, 2.02, 2.58, 'steel')
m.cyl('TURRET_cupola', B(0.30, -0.55, ROOF + 0.10), 0.34, 0.20, 'rgrey', sides=6)
box('TURRET_hatch', -0.62, -0.18, -0.10, 0.34, ROOF - 0.01, ROOF + 0.05, 'plate')
box('TURRET_stripe', -0.20, 0.20, -1.40, 0.70, ROOF - 0.005, ROOF + 0.01, 'ryel')
for s, sx in (('L', 1), ('R', -1)):
    spike('TURRET_spikeb.' + s, (sx * 0.50, -1.55, 2.45), (sx * 0.60, -2.05, 2.50))
    for i, z in enumerate((-0.60, 0.25)):
        spike('TURRET_spike%d.%s' % (i, s), (sx * 0.94, z, 2.35), (sx * 1.30, z - 0.08, 2.40))

# ---- GUN: short and thick, a heavier sleeve at the root, a lip at the muzzle -----------------------------------------
m.cyl('GUN_barrel', B(0, 2.25, TRUN[1]), 0.13, 2.10, 'steel', axis='Y', sides=8)
m.cyl('GUN_sleeve', B(0, 1.48, TRUN[1]), 0.17, 0.56, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_lip', B(0, 3.23, TRUN[1]), 0.16, 0.14, 'gunmetal', axis='Y', sides=8)

# the Horde's patches on the faces that show from above, in cells big enough to hold under the filter
paint = [o for o in m.objs if o.name.startswith(('HULL_upper', 'TURRET_body'))]
m.camo(paint, patches(61, 26, (-1.2, -2.9, 1.4), (1.2, 2.6, 2.8), ['ryel', 'rgrey', 'rred'], r=(0.45, 0.75)),
       base='rred2', cell=0.54)

print('ORDA_CARRO', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, OUT)
