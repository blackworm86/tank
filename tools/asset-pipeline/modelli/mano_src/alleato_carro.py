"""Our support tank, by hand, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the Rats'
rover its sample): traced point by point on the director's construction sheet
references/concepts/alleato_carro/alleato_carro-c01.png (catalogo.toml alleato_carro, step m108); the first version
(2026-12-21) summed it up in boxes.

Measured on the sheet against its 0-5 m bar (98.5 px a metre), the side view for the profile, the top, front and back
views for the widths (ricalco/alleato_carro.toml places the views): 5.10 m from the fenders' front lip to the back one,
brought to the catalogue's 5.0 m (S = 0.98, as the first version and the recipe's running gear).
- the hull: the glacis in one plate from the lower nose to the deck, the ball machine gun in it on the right, the
  driver's visor on the left, the two lamps; the upper hull's sides leaning in over the fenders; the deck with the two
  engine grilles and the louvres; the back plate leaning back with its two grilles; the lower hull between the tracks;
- the fenders over the tracks with their lips, the two stowage boxes and the fuel drum on each;
- the turret: a hexagon in plan, widest at its middle, its sides leaning in above a crease; the square mantlet; the
  cupola on the left, the hatch on the right; the short thick gun with its sleeve (drawn thicker than the sheet's, as
  rule L2 asks of a main weapon).
The hulls' olive `paint` with the common spots (mimetica.py), the fittings `gunmetal`. Second round (the
coordinator, 2026-12-22): the gun in three steps out of a collar on the bevelled mantlet, its mouth bored; the ring
under the turret; the low tapering cupola with its slits, hatch and hinges; periscopes, lifting hooks; the hull
machine gun in a half sphere with its collar; hinges and latches on the boxes, cages on the lamps, tow hooks, the four
engine grilles slatted, three return rollers. The running gear (four big road wheels, the sprocket, the idler) is the
recipe's kit 3 (ricette/alleato_carro.toml [rodiggio]: round wheels, discs set back, bolts, the sprocket holed).

Out: tools/asset-pipeline/modelli/mano/alleato_carro.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y,
x the tank's left, metres, the origin on the ground under the middle of the tracks); costruisci.py with
ricette/alleato_carro.toml cuts the parts, lays the running gear and writes assets/models/alleato_carro.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_carro.py -- export [<path .glb>]"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, ROOT
import math
import mimetica

m = Model('ALLEATO_CARRO')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'alleato_carro.glb')
S = 0.98                       # the sheet's metres to the catalogue's
MID = 2.50                     # the middle of the tracks, sheet metres from the front lip
WL = 0.84                      # the lower hull's half width, between the tracks
FX0, FX1 = 0.88, 1.32          # the fenders, inner and outer edge
GUARD = 1.13                   # the fenders' underside (the tracks' top run under it)
FT = 1.17                      # the fenders' top
DECK = 1.55
RING = 1.577                   # the turret's floor: the recipe's ring at 1.545 m (rule M3)
ROOF = 2.15
TRUN = (1.357, 1.888)          # the trunnions, sheet metres from the front and up (ricette/alleato_carro.toml orecchioni)
MANTLET_S = 1.337              # the mantlet's face (the recipe's mantelletto_z)


def P(x, s, z):
    """A point `s` sheet metres behind the front lip, `x` left, `z` up, in the model's metres (Blender's frame)."""
    return ((x * S), (s - MID) * S, z * S)


def solid(name, pts, key, mirror=False):
    return m.solid(name, [P(*p) for p in pts], key, mirror=mirror)


def box(name, x0, x1, s0, s1, z0, z1, key):
    return solid(name, [(x, s, z) for x in (x0, x1) for s in (s0, s1) for z in (z0, z1)], key)


def both(name, x0, x1, s0, s1, z0, z1, key):
    for t, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, t), *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, key)


def cyl(name, x, s, z, r, depth, key, axis='Z', sides=10):
    return m.cyl(name, P(x, s, z), r * S, depth * S, key, axis=axis, sides=sides)


# ---- HULL ------------------------------------------------------------------------------------------------------------
glacis = lambda z: 0.15 + (z - 0.78) * 0.96 / 0.78            # the glacis' face, from (0.15, 0.78) to (1.11, 1.56)
solid('HULL_lower', [(WL, s, z) for s, z in ((0.15, 0.78), (0.40, 0.40), (4.78, 0.40), (4.97, 0.78), (4.97, GUARD),
                                              (0.15, GUARD))], 'paint2', mirror=True)
solid('HULL_upper', [(x, s, z) for x, s, z in ((WL, 0.15, 0.78), (0.98, glacis(FT), FT), (0.88, 1.11, DECK),
                                               (0.88, 4.72, DECK), (0.95, 4.97, 1.23), (0.98, 4.97, FT),
                                               (WL, 4.97, 0.78), (0.98, 0.70, FT), (0.98, 4.90, FT))], 'paint', mirror=True)
for t, sx in (('L', 1), ('R', -1)):
    # the fender with its lips, the two boxes and the drum on it
    solid('HULL_fender.%s' % t, [(sx * x, s, z) for x in (FX0, FX1) for s, z in ((0.0, 0.97), (0.0, 1.02), (0.25, GUARD),
                                                                                (0.25, FT), (4.87, GUARD), (4.87, FT),
                                                                                (5.10, 0.95), (5.10, 1.00))], 'paint2')
    for i, (s0, s1) in enumerate(((1.72, 2.91), (3.04, 3.93))):
        box('HULL_box%d.%s' % (i, t), *sorted((sx * 0.93, sx * 1.27)), s0, s1, FT, 1.46, 'paint')
        box('HULL_lid%d.%s' % (i, t), *sorted((sx * 0.92, sx * 1.28)), s0 + 0.04, s1 - 0.04, 1.44, 1.48, 'paint2')
        for h in (s0 + 0.22, s1 - 0.22):                                   # the lid's hinges on its inner edge
            box('HULL_hinge%d%d.%s' % (i, int(h * 100), t), *sorted((sx * 0.89, sx * 0.95)), h - 0.06, h + 0.06, 1.42,
                1.50, 'gunmetal')
        box('HULL_latch%d.%s' % (i, t), *sorted((sx * 1.27, sx * 1.30)), (s0 + s1) / 2 - 0.05, (s0 + s1) / 2 + 0.05,
            1.32, 1.45, 'gunmetal')                                         # the latch on its outer face
    cyl('HULL_drum.%s' % t, sx * 1.10, 4.345, 1.33, 0.16, 0.62, 'paint2', axis='Y', sides=10)
    for s in (4.12, 4.57):
        cyl('HULL_band%d.%s' % (int(s * 100), t), sx * 1.10, s, 1.33, 0.17, 0.04, 'gunmetal', axis='Y', sides=10)
    # the engine grilles on the deck, the louvres beside the turret
    box('HULL_grille.%s' % t, *sorted((sx * 0.06, sx * 0.70)), 4.10, 4.66, DECK - 0.01, DECK + 0.02, 'gunmetal')
    for k in range(5):
        x = 0.12 + k * 0.12
        box('HULL_slat%d.%s' % (k, t), *sorted((sx * x, sx * (x + 0.05))), 4.13, 4.63, DECK + 0.02, DECK + 0.04, 'paint2')
    box('HULL_louvre.%s' % t, *sorted((sx * 0.55, sx * 0.80)), 3.20, 3.98, DECK - 0.01, DECK + 0.02, 'gunmetal')
    for k in range(6):                                                     # the side grilles slatted too
        s = 3.25 + k * 0.13
        box('HULL_lslat%d.%s' % (k, t), *sorted((sx * 0.56, sx * 0.79)), s, s + 0.05, DECK + 0.02, DECK + 0.04, 'paint2')
    # the return rollers under the fender, on the track's top run (game: y 0.84, z 0.95, 0, -0.95)
    for k, zg in enumerate((0.95, 0.0, -0.95)):
        cyl('HULL_roller%d.%s' % (k, t), sx * 1.08 / S, MID - zg / S, 0.845 / S, 0.10, 0.30, 'rubber', axis='X', sides=10)
        cyl('HULL_rhub%d.%s' % (k, t), sx * 1.08 / S, MID - zg / S, 0.845 / S, 0.05, 0.34, 'paint', axis='X', sides=8)
    # the tow hooks, two in front under the nose, two at the back
    for k, (s, z) in enumerate(((0.22, 0.62), (4.92, 0.66))):
        box('HULL_hook%d.%s' % (k, t), *sorted((sx * 0.48, sx * 0.62)), s - 0.08, s + 0.08, z - 0.06, z + 0.06, 'gunmetal')
        box('HULL_hookeye%d.%s' % (k, t), *sorted((sx * 0.51, sx * 0.59)), s - 0.15 if k == 0 else s + 0.07,
            s - 0.07 if k == 0 else s + 0.15, z - 0.03, z + 0.03, 'gunmetal')
    # the lamps on the nose and the back plate's grilles
    cyl('HULL_lamp.%s' % t, sx * 0.64, glacis(1.02) - 0.06, 1.02, 0.08, 0.12, 'plate', axis='Y', sides=10)
    for dx in (-0.05, 0.05):                                               # its cage: two bars and a hoop
        box('HULL_cage%d.%s' % (int(dx * 100) + 5, t), *sorted((sx * (0.64 + dx) - 0.012, sx * (0.64 + dx) + 0.012)),
            glacis(1.02) - 0.15, glacis(1.02) - 0.13, 0.94, 1.11, 'gunmetal')
    box('HULL_cagetop.%s' % t, *sorted((sx * 0.55, sx * 0.73)), glacis(1.12) - 0.16, glacis(1.12) - 0.04, 1.10, 1.13,
        'gunmetal')
    box('HULL_rgrille.%s' % t, *sorted((sx * 0.08, sx * 0.70)), 4.97, 5.00, 0.86, 1.30, 'gunmetal')
    for k in range(5):
        z = 0.90 + k * 0.08
        box('HULL_rslat%d.%s' % (k, t), *sorted((sx * 0.10, sx * 0.68)), 5.00, 5.02, z, z + 0.035, 'paint2')
# the ball machine gun on the right, a half sphere in its collar; the driver's visor on the left
y0 = (glacis(1.30) - MID) * S
cyl('HULL_collar', -0.47, glacis(1.30) - 0.01, 1.30, 0.24, 0.05, 'paint2', axis='Y', sides=14)
m.lathe('HULL_ball', [(y0 + 0.02, 0.19 * S), (y0 - 0.05, 0.18 * S), (y0 - 0.11, 0.14 * S), (y0 - 0.15, 0.08 * S),
                      (y0 - 0.165, 0.03 * S)], 'paint2', centre=(-0.47 * S, 1.30 * S), sides=12)
cyl('HULL_mg', -0.47, glacis(1.30) - 0.30, 1.30, 0.045, 0.36, 'gunmetal', axis='Y', sides=6)
solid('HULL_visor', [(x, glacis(z) - d, z) for x in (0.06, 0.60) for z in (1.15, 1.43) for d in (0.0, 0.06)], 'paint2')
solid('HULL_slit', [(x, glacis(z) - d, z) for x in (0.16, 0.50) for z in (1.27, 1.31) for d in (0.06, 0.08)], 'gunmetal')

# ---- TURRET: a hexagon in plan widest at its middle, the sides leaning in above the crease; the mantlet, the cupola ----
base = ((1.49, 0.48), (2.28, 0.85), (3.37, 0.48))
crease = ((1.53, 0.46), (2.28, 0.81), (3.35, 0.46))
top = ((1.70, 0.36), (2.30, 0.68), (3.25, 0.38))
pts = []
for ring, z in ((base, RING), (crease, 1.96), (top, ROOF)):
    for s, x in ring:
        pts += [(x, s, z), (-x, s, z)]
solid('TURRET_body', pts, 'paint')
# the mantlet bevelled all round its face; the collar standing out of it round the gun (fixed: it covers rule M8's gap
# before the gun's root at every elevation, design/pipeline-modelli.md section 9)
solid('TURRET_mantlet', [(x, s, z) for s, d in ((MANTLET_S, 0.08), (MANTLET_S + 0.09, 0.0), (1.67, 0.0))
                         for x in (-0.36 + d, 0.37 - d) for z in (1.66 + d, 2.10 - d)], 'gunmetal')
cyl('TURRET_collar', 0.0, MANTLET_S - 0.10, TRUN[1], 0.21, 0.22, 'gunmetal', axis='Y', sides=14)
cyl('TURRET_collarlip', 0.0, MANTLET_S - 0.20, TRUN[1], 0.23, 0.04, 'gunmetal', axis='Y', sides=14)
# the ring between the turret and the deck
cyl('HULL_ring', 0.0, 2.42, (DECK + RING) / 2, 0.80, RING - DECK + 0.03, 'paint2', sides=16)
# the cupola, low and tapering, its slits round it, its hatch on hinges; the periscopes; the loader's hatch; the hooks
m.cyl('TURRET_cupola', P(0.25, 2.66, ROOF + 0.08), 0.35 * S, 0.16 * S, 'paint2', sides=12, r1=0.28 * S)
for k in range(6):
    a = 2 * math.pi * k / 6 + 0.3
    cx, cs = 0.25 + 0.31 * math.cos(a), 2.66 + 0.31 * math.sin(a)
    solid('TURRET_slit%d' % k, [(cx + dx * math.cos(a) - dy * math.sin(a), cs + dx * math.sin(a) + dy * math.cos(a), z)
                                for dx in (-0.03, 0.03) for dy in (-0.07, 0.07) for z in (ROOF + 0.09, ROOF + 0.13)],
          'gunmetal')
cyl('TURRET_cuphatch', 0.25, 2.66, ROOF + 0.18, 0.25, 0.04, 'paint', sides=12)
box('TURRET_cuphinge', 0.12, 0.38, 2.90, 2.97, ROOF + 0.16, ROOF + 0.22, 'gunmetal')
for x in (-0.20, 0.55):
    box('TURRET_periscope%d' % int(abs(x) * 100), x - 0.06, x + 0.06, 1.88, 1.98, ROOF, ROOF + 0.09, 'gunmetal')
box('TURRET_hatch', -0.55, -0.17, 2.20, 2.57, ROOF, ROOF + 0.05, 'paint2')
for s in (2.26, 2.51):
    box('TURRET_hhinge%d' % int(s * 100), -0.60, -0.52, s - 0.04, s + 0.04, ROOF + 0.02, ROOF + 0.08, 'gunmetal')
for x in (-0.32, 0.25):
    cyl('TURRET_vent%d' % int(abs(x) * 100), x, 3.13, ROOF + 0.02, 0.07, 0.05, 'paint2', sides=8)
for t, sx in (('L', 1), ('R', -1)):                                        # the lifting hooks on the turret's sides
    for s in (1.90, 2.95):
        for j, (x0, x1, s0, s1, z0, z1) in enumerate(((0.66, 0.70, s - 0.07, s - 0.03, 1.98, 2.10),
                                                      (0.66, 0.70, s + 0.03, s + 0.07, 1.98, 2.10),
                                                      (0.66, 0.70, s - 0.07, s + 0.07, 2.10, 2.13))):
            box('TURRET_lhook%d%d.%s' % (int(s * 100), j, t), *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, 'gunmetal')

# ---- GUN: short and thick, a heavier sleeve at the root --------------------------------------------------------------
# three steps widening back to the mantlet, as the sheet; the mouth bored; the root runs into the collar
cyl('GUN_barrel', 0.0, (0.55 - 0.32) / 2, TRUN[1], 0.08, 0.55 + 0.32, 'gunmetal', axis='Y', sides=10)
cyl('GUN_mid', 0.0, (0.55 + 0.98) / 2, TRUN[1], 0.105, 0.98 - 0.55, 'gunmetal', axis='Y', sides=10)
cyl('GUN_sleeve', 0.0, (0.98 + MANTLET_S + 0.05) / 2, TRUN[1], 0.14, MANTLET_S + 0.05 - 0.98, 'gunmetal', axis='Y',
    sides=12)
cyl('GUN_bore', 0.0, -0.325, TRUN[1], 0.045, 0.02, 'rubber', axis='Y', sides=8)


# the common spots of ours (mimetica.py) on the painted plates
for i, o in enumerate([o for o in m.objs if o.type == 'MESH' and o.data.materials and o.data.materials[0].name == 'VC.paint']):
    mimetica.dipingi(o, seed=6 + i)

print('ALLEATO_CARRO', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    a = sys.argv[sys.argv.index('export') + 1:]
    export(m, a[0] if a else OUT)
