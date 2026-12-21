"""Our support tank, by hand (2026-12-21), on the director's construction sheet
references/concepts/alleato_carro/alleato_carro-c01.png (catalogo.toml alleato_carro, step m108): a small tank on four
big road wheels a side, a narrow hull with a sloped glacis and a ball machine gun in it, stowage boxes on the fenders
over the tracks, a hexagonal turret with its sides leaning in, a square mantlet and a short thick gun, a cupola.

Measured on the sheet's side and top views against its 0-5 m bar (5.10 m), brought to the catalogue's 5.0 m (x 0.98).
The gun is drawn thicker than the sheet's, as rule L2 asks of a main weapon. The sheet's camouflage and fine detail
(bolts, grilles' slats, lamps) are left out (rules L3, L8): olive, a few big patches of darker olive and rust. The
origin is on the ground under the middle of the tracks.

Out: tools/asset-pipeline/modelli/mano/alleato_carro.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y,
x the tank's left, metres); costruisci.py with ricette/alleato_carro.toml cuts the parts, lays the running gear and
writes assets/models/alleato_carro.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_carro.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, patches, ROOT

m = Model('ALLEATO_CARRO')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'alleato_carro.glb')
S = 0.98                       # the sheet's metres to the catalogue's
HULL_X = 0.92 * S              # the upper hull's side, between the fenders
WL = 0.82                      # the lower hull's half width, between the tracks (the tracks 0.88-1.28)
W = 1.29                       # the fenders' outer edge
GUARD = 1.07                   # the fenders and the upper hull's underside, over the tracks' top run (1.03)
DECK = 1.52
RING = DECK + 0.025            # the turret's floor (rule M3)
ROOF = 2.11
TRUN = (1.12, 1.85)            # the trunnions: along, up (ricette/alleato_carro.toml orecchioni)
NOSE, REAR = 2.45, -2.55


def zd(d):
    """The game's along (z forward) of a point `d` sheet metres behind the front."""
    return (2.50 - d) * S


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


# ---- HULL: the lower hull between the tracks, the upper hull with its glacis, the fenders and their boxes ---------------
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR + 0.10, 0.55), (REAR + 0.30, 0.42), (2.10, 0.42), (2.32, 0.70),
                                                  (2.32, GUARD), (REAR + 0.10, GUARD))], 'paint2', mirror=True)
m.solid('HULL_upper', [B(HULL_X, z, h) for z, h in ((REAR + 0.05, GUARD), (REAR + 0.05, 1.27), (zd(4.82), DECK),
                                                      (zd(0.78), DECK), (zd(0.33), GUARD + 0.03))], 'paint', mirror=True)
both('HULL_fender', HULL_X, W, REAR, NOSE, GUARD, GUARD + 0.05, 'paint2')
for i, (d0, d1) in enumerate(((1.72, 2.84), (3.04, 3.96), (4.00, 4.66))):
    both('HULL_box%d' % i, HULL_X + 0.02, W - 0.02, zd(d1), zd(d0), GUARD + 0.05, 1.38, 'paint2')
# the engine deck's two grilles, flush, and the ball machine gun in the glacis on the right
both('HULL_grille', 0.07, 0.70, zd(4.66), zd(4.08), DECK - 0.01, DECK + 0.015, 'gunmetal')
m.cyl('HULL_ball', B(-0.50, zd(0.62), 1.32), 0.15, 0.30, 'paint2', axis='Y', sides=8)
m.cyl('HULL_mg', B(-0.50, zd(0.40), 1.32), 0.07, 0.30, 'gunmetal', axis='Y', sides=6)

# ---- TURRET: a hexagon in plan, its sides leaning in, a square mantlet on its nose, the cupola on the left -----------------
plan = ((zd(1.47), 0.47), (zd(1.80), 0.82), (zd(3.25), 0.80), (zd(3.40), 0.45))
m.solid('TURRET_body', [B(x * S, z, RING) for z, x in plan] + [B((x - 0.12) * S, z - 0.04, ROOF) for z, x in plan],
        'paint', mirror=True)
box('TURRET_mantlet', -0.33, 0.33, zd(1.70), zd(1.34), 1.67, 2.06, 'gunmetal')
m.cyl('TURRET_cupola', B(0.20, zd(2.64), ROOF + 0.10), 0.30, 0.20, 'paint2', sides=8)

# ---- GUN: short and thick, a heavier sleeve at the root ------------------------------------------------------------------
m.cyl('GUN_barrel', B(0, (zd(1.34) + zd(-0.30)) / 2, TRUN[1]), 0.11, zd(-0.30) - zd(1.34), 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_sleeve', B(0, zd(1.34) + 0.25, TRUN[1]), 0.15, 0.50, 'gunmetal', axis='Y', sides=8)

# our patches on the faces that show from above, in cells big enough to hold under the filter
paint = [o for o in m.objs if o.name.startswith(('HULL_upper', 'TURRET_body'))]
# (rust one patch in five: a big rust patch on the turret's roof would read as the Horde's red from above)
m.camo(paint, patches(43, 22, (-1.0, -2.5, 1.2), (1.0, 2.4, 2.2), ['paint2', 'paint2', 'rust', 'paint2', 'paint2'],
                      r=(0.32, 0.52)), base='paint', cell=0.36)

print('ALLEATO_CARRO', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, OUT)
