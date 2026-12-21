"""The Horde boss's tank, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_boss/orda_boss-c01.png (catalogo.toml orda_boss, step m105): a big tracked tank in rusted
red with yellow and black hazard stripes, a long faceted turret with the commander's cupola, a long gun with a
muzzle brake, side skirts over the front half of the tracks, stowage boxes on the rear fenders, two exhaust stacks
at the back and a dozer blade in front painted with a grinning face.

Measured on the sheet's side, top and end views at the catalogue's length (9.0 m from the stacks to the blade's toe,
64.7 px/m; the sheet's own bar draws it 10.4 m: the bar is wrong, as on the MBT's sheet). The origin is on the ground
under the middle of the tracks, near the turret's ring. Two things differ from the drawing so the parts keep clear
(rules M2-M3): the stacks stop at 2.1 m, under the gun held level over the back; the fenders and boxes behind sit
lower than the turret's floor, as the side view draws them.

Out: tools/asset-pipeline/modelli/mano/orda_boss.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y, x
the tank's left, metres); costruisci.py with ricette/orda_boss.toml cuts the parts, keeps the gun, lays the running
gear and writes assets/models/orda_boss.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_boss.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, patches, tris, export, ROOT

m = Model('ORDA_BOSS')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'orda_boss.glb')
W = 1.93                       # the skirts' and fenders' outer half width
WL = 1.10                      # the lower hull's half width, between the tracks (their inner faces at 1.16)
DECK = 2.02                    # the hull's roof, under the turret
GUARD = 1.42                   # the sponsons' and fenders' underside, over the tracks' top run (1.36)
FENDER = 1.63                  # the fenders' top behind the skirts
RING = 2.04                    # the turret's floor (the ring's plane)
ROOF = 2.95
TRUN = (1.98, 2.48)            # the trunnions: along, up
REAR, NOSE = -3.00, 3.06


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


def sponson(sx):
    return [B(sx * x, z, h) for x in (WL, W - 0.05) for z, h in ((-0.42, GUARD), (-0.42, DECK), (2.56, DECK),
                                                                  (NOSE, 1.67), (NOSE, GUARD))]


# ---- HULL: the lower hull between the tracks, its nose plate, the upper hull with the glacis -------------------------
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR, 0.62), (REAR + 0.25, 0.42), (2.70, 0.42), (NOSE, 0.95),
                                                  (NOSE, GUARD), (REAR, GUARD))], 'rred2', mirror=True)
m.solid('HULL_upper', [B(WL, z, h) for z, h in ((REAR, GUARD), (REAR, DECK), (2.56, DECK), (NOSE, 1.67), (NOSE, GUARD))],
        'rred2', mirror=True)
# the front half's sponsons with their skirts down over the tracks, the glacis carried out over them
m.solid('HULL_sponson.L', sponson(1), 'rred2')
m.solid('HULL_sponson.R', sponson(-1), 'rred2')
both('HULL_skirt', W - 0.05, W + 0.02, -0.42, 2.90, 0.94, DECK - 0.02, 'rred')
# the rear fenders, the stowage boxes on them, the front track guards over the idlers
both('HULL_fender', WL, W, REAR - 0.10, -0.42, GUARD, FENDER, 'rred')
both('HULL_boxa', 1.15, 1.80, -2.55, -1.75, FENDER, 1.98, 'rbrown')
both('HULL_boxb', 1.15, 1.80, -1.50, -0.65, FENDER, 1.98, 'rgrey')
both('HULL_guard', WL, W, NOSE, 3.70, GUARD, 1.55, 'rred')
both('HULL_lamp', 1.45, 1.75, 3.30, 3.50, 1.55, 1.70, 'lens')
# the engine deck's grilles, the rear plate's mufflers and the two stacks (1.75 to 2.10 m)
both('HULL_grille', 0.08, 0.89, -2.85, -2.04, DECK - 0.01, DECK + 0.04, 'gunmetal')
both('HULL_muffler', 0.42, 0.82, REAR - 0.20, REAR, 1.40, 2.00, 'steel')
for s, sx in (('L', 1), ('R', -1)):
    m.cyl('HULL_stack.' + s, B(sx * 0.62, REAR - 0.12, 1.925), 0.08, 0.35, 'gunmetal', sides=8)
    m.cyl('HULL_stacktop.' + s, B(sx * 0.62, REAR - 0.12, 2.04), 0.10, 0.12, 'gunmetal', sides=6)
box('HULL_towbar', -0.30, 0.30, REAR - 0.12, REAR, 0.70, 0.90, 'gunmetal')
# the hazard stripes on the skirts: yellow and black bands leaning back
for s, sx in (('L', 1), ('R', -1)):
    for i, (z, key) in enumerate(((0.55, 'ryel'), (0.95, 'gunmetal'), (1.35, 'ryel'), (2.05, 'ryel'), (2.45, 'gunmetal'))):
        m.slab('HULL_stripe%d.%s' % (i, s), B(sx * (W + 0.03), z, 1.47), (0.02, 0.26, 0.95), key, rx=-32)
# the dozer blade on two arms: an upright plate curving out to a toe, teeth along its foot, the painted face
both('HULL_arm', 0.70, 0.95, 3.00, 4.20, 0.70, 0.95, 'gunmetal')
m.solid('HULL_blade', [B(x, z, h) for x in (1.85, -1.85) for z, h in ((4.15, 1.59), (4.30, 1.59), (4.15, 0.80), (4.30, 0.80))], 'rred')
m.solid('HULL_bladefoot', [B(x, z, h) for x in (1.85, -1.85) for z, h in ((4.15, 0.80), (4.30, 0.80), (5.25, 0.18), (5.40, 0.18))], 'steel')
for i, x in enumerate((-1.45, -0.75, 0.0, 0.75, 1.45)):
    m.solid('HULL_tooth%d' % i, [B(x + dx, 5.30, 0.20 + dz) for dx in (-0.09, 0.09) for dz in (-0.05, 0.05)] + [B(x, 5.62, 0.16)], 'bare')
for s, sx in (('L', 1), ('R', -1)):
    # an eye: a yellow wedge slanting down to the middle
    m.solid('HULL_eye.' + s, [B(sx * x, z, h) for x, h in ((0.20, 1.12), (0.88, 1.48), (0.84, 1.08), (0.30, 1.00)) for z in (4.31, 4.34)], 'rgiallo')
for i in range(8):
    x = -0.98 + i * 0.28
    m.solid('HULL_fang%d' % i, [B(x + dx, z, h) for dx, h in ((-0.10, 1.00), (0.10, 1.00), (0.0, 0.84 if i % 2 else 0.88))
                                for z in (4.31, 4.34)], 'lens')

# ---- TURRET: a long faceted wedge, its sides leaning in, the mantlet on its nose ------------------------------------
m.solid('TURRET_body', [B(x, z, h) for x, z, h in ((1.00, -1.50, RING), (1.35, -0.50, RING), (1.35, 0.60, RING),
                                                     (0.75, 1.98, RING), (0.85, -1.40, ROOF), (1.10, -0.40, ROOF),
                                                     (1.10, 0.50, ROOF), (0.55, 1.67, ROOF))], 'rred2', mirror=True)
box('TURRET_mantlet', -0.45, 0.45, 1.70, 2.10, 2.22, 2.76, 'steel')
m.cyl('TURRET_cupola', B(-0.46, -0.11, ROOF + 0.11), 0.42, 0.22, 'rred', sides=8)
m.cyl('TURRET_cuphatch', B(-0.46, -0.11, ROOF + 0.24), 0.30, 0.04, 'plate', sides=8)
m.cyl('TURRET_hatch', B(0.66, 0.16, ROOF + 0.03), 0.30, 0.06, 'plate', sides=8)
box('TURRET_scope', -0.10, 0.10, 0.75, 0.95, ROOF - 0.01, ROOF + 0.12, 'gunmetal')
for s, sx in (('L', 1), ('R', -1)):
    box('TURRET_rail.' + s, *sorted((sx * 1.05, sx * 1.15)), -1.20, -0.30, 2.70, 2.78, 'gunmetal')
# the two yellow stripes across the roof
for i, z in enumerate((-0.75, 0.55)):
    m.slab('TURRET_stripe%d' % i, B(0.0, z, ROOF + 0.006), (0.30, 1.70, 0.02), 'ryel', rz=40)

# ---- GUN: the sleeve, the long barrel, the muzzle brake (costruisci.py cuts its back clear of the mantlet) ------------
m.cyl('GUN_sleeve', B(0, 2.55, TRUN[1]), 0.15, 0.90, 'steel', axis='Y', sides=10)
m.cyl('GUN_barrel', B(0, 4.05, TRUN[1]), 0.10, 2.30, 'steel', axis='Y', sides=8)
m.cyl('GUN_brake', B(0, 5.35, TRUN[1]), 0.16, 0.40, 'gunmetal', axis='Y', sides=8)

# ---- the rust and grey patches over the red, as on the sheet ---------------------------------------------------------
# on what shows from above, in cells of three blocks so they hold under the filter and the budget (3500 with the tracks)
paint = [o for o in m.objs if o.name.startswith(('HULL_upper', 'HULL_sponson', 'TURRET_body'))]
m.camo(paint, patches(53, 60, (-2.0, -3.6, 1.4), (2.0, 3.2, 3.0), ['rred', 'rgrey', 'rred', 'rust'], r=(0.4, 0.7)),
       base='rred2', cell=0.54)

print('ORDA_BOSS', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, OUT)
