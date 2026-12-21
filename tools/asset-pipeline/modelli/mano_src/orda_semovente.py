"""The Horde's self-propelled howitzer, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_semovente/orda_semovente-c01.png (catalogo.toml orda_semovente, step m104): an old tracked
chassis, an open-topped scrap shield over its back half, boxes and a long exhaust along the fenders.

Measured on the sheet's side, top and front views against its 0-7 m bar, at the catalogue's 6.8 x 3.1 m. Three things
follow the step's note or the game rather than the drawing: the colours are the Horde's (blood red, broad yellow
stripes, grey scrap plates: the sheet's khaki ground reads as the player's tanks in play); the howitzer is short and
twice as thick as real, out of the shield by less than the shield is long, with a big muzzle brake; and the shield
turns on a ring over the back of the hull (the game traverses the r_spg's turret all the way round), so it is a little
shorter than drawn, to stay inside the hull's width when it turns. The origin is on the ground under the middle of
the tracks.

Out: tools/asset-pipeline/modelli/mano/orda_semovente.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y,
x the vehicle's left, metres); costruisci.py with ricette/orda_semovente.toml keeps the parts, lays the running gear and
writes assets/models/orda_semovente.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_semovente.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, patches, ROOT

m = Model('ORDA_SEMOVENTE')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'orda_semovente.glb')
W = 1.55                       # the fenders' outer half width (3.1 m over them)
SIDE = 1.04                    # the upper hull's side, over the tracks' inner edge (the tracks 1.02-1.50)
WL = 0.98                      # the lower hull's half width, between the tracks
GUARD = 1.52                   # the fenders' underside, over the tracks' top run (1.48)
FENDER = 1.60
DECK = 2.10
RING = 2.12                    # the shield's floor (the ring's plane)
SH_REAR, SH_CHEEK, SH_FRONT = -2.85, -0.60, 0.0     # the shield along: its back, where its cheeks start, its front
SH_X, SH_FX = 1.20, 0.55       # its half width, its front plate's half width
TOP_REAR, TOP_FRONT = 3.15, 3.45
T = 0.06                       # the shield's plates
TRUN = (0.05, 3.00)            # the trunnions: along, up, in the mantlet
REAR, NOSE = -3.40, 3.30


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


def top(z):
    """The shield's top edge at `z`: higher at the front."""
    return TOP_REAR + (TOP_FRONT - TOP_REAR) * (z - SH_REAR) / (SH_FRONT - SH_REAR)


# ---- HULL: the lower hull between the tracks, the upper hull with its glacis, the fenders and what stands on them ----
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR, 0.78), (REAR + 0.30, 0.48), (2.60, 0.48), (NOSE, 1.05),
                                                  (NOSE, GUARD), (REAR, GUARD))], 'rred2', mirror=True)
m.solid('HULL_upper', [B(SIDE, z, h) for z, h in ((REAR, GUARD), (REAR, DECK), (2.30, DECK), (NOSE, 1.66),
                                                    (NOSE, GUARD))], 'rred2', mirror=True)
both('HULL_fender', SIDE, W, REAR, NOSE + 0.10, GUARD, FENDER, 'rbrown')
both('HULL_boxa', SIDE, 1.50, -0.86, 0.76, FENDER, 2.00, 'rgrey')
both('HULL_boxb', SIDE, 1.50, 1.23, 2.32, FENDER, 1.90, 'plate')
for s, sx in (('L', 1), ('R', -1)):
    m.cyl('HULL_exhaust.' + s, B(sx * 1.30, -2.30, 1.80), 0.11, 1.60, 'gunmetal', axis='Y', sides=6)
box('HULL_hood', -0.60, 0.10, 2.05, 2.55, DECK - 0.01, 2.30, 'rgrey')
box('HULL_stripe', -1.04, 1.04, 2.55, 2.85, 1.92, 1.98, 'ryel')
box('HULL_tow', -0.40, 0.40, REAR - 0.08, REAR, 0.80, 1.05, 'gunmetal')

# ---- TURRET: the open shield, thin plates round an open top, the breech and an ammunition box inside ----------------
for s, sx in (('L', 1), ('R', -1)):
    m.solid('TURRET_wall.' + s, [B(sx * x, z, h) for x in (SH_X, SH_X - T) for z in (SH_REAR, SH_CHEEK)
                                 for h in (RING, top(z))], 'rred')
    m.solid('TURRET_cheek.' + s, [B(sx * x, z, h) for x, z in ((SH_X, SH_CHEEK), (SH_X - T, SH_CHEEK - 0.03),
                                                             (SH_FX, SH_FRONT), (SH_FX - T, SH_FRONT - 0.05))
                                  for h in (RING, top(z))], 'plate')
    # the broad yellow stripes leaning across the walls
    for i, z in enumerate((-2.25, -1.25)):
        m.slab('TURRET_stripe%d.%s' % (i, s), B(sx * (SH_X + 0.01), z, 2.72), (0.02, 0.42, 1.0), 'ryel', rx=35)
m.solid('TURRET_back', [B(x, z, h) for x in (SH_X, -SH_X) for z in (SH_REAR, SH_REAR + T) for h in (RING, TOP_REAR)],
        'rred')
box('TURRET_front', -SH_FX, SH_FX, SH_FRONT - T, SH_FRONT, RING, TOP_FRONT, 'rred')
box('TURRET_mantlet', -0.36, 0.36, SH_FRONT, 0.18, 2.70, 3.30, 'steel')
box('TURRET_breech', -0.20, 0.20, -1.20, SH_FRONT - T, 2.85, 3.15, 'gunmetal')
box('TURRET_ammo', -1.10, -0.50, -2.70, -1.90, RING, 2.55, 'rbrown')
box('TURRET_seat', 0.50, 1.10, -2.40, -1.80, RING, 2.40, 'rgrey')

# ---- GUN: the howitzer, short and fat, its recuperators over and under it, a big muzzle brake ------------------------
m.cyl('GUN_barrel', B(0, 1.12, TRUN[1]), 0.17, 1.88, 'steel', axis='Y', sides=8)
# the recuperators start on a clamp band clear of the mantlet: near it the gun is cut to its own height (rule M8)
box('GUN_clamp', -0.20, 0.20, 0.62, 0.74, TRUN[1] - 0.35, TRUN[1] + 0.36, 'gunmetal')
m.cyl('GUN_recup.U', B(0, 1.04, TRUN[1] + 0.27), 0.09, 0.84, 'gunmetal', axis='Y', sides=6)
m.cyl('GUN_recup.D', B(0, 1.04, TRUN[1] - 0.26), 0.09, 0.84, 'gunmetal', axis='Y', sides=6)
m.cyl('GUN_brake', B(0, 2.31, TRUN[1]), 0.28, 0.50, 'gunmetal', axis='Y', sides=8)
box('GUN_brakeslot', -0.29, 0.29, 2.20, 2.42, TRUN[1] - 0.10, TRUN[1] + 0.10, 'steel')

# the Horde's patches on the hull's deck and sides, in cells big enough to hold under the filter
paint = [o for o in m.objs if o.name.startswith('HULL_upper')]
m.camo(paint, patches(67, 18, (-1.1, -3.3, 1.5), (1.1, 3.3, 2.2), ['ryel', 'rgrey', 'rred'], r=(0.45, 0.75)),
       base='rred2', cell=0.54)

print('ORDA_SEMOVENTE', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, OUT)
