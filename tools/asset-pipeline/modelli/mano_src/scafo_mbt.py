"""The player's main battle tank hull, by hand, on the approved sheet references/concepts/scafo_mbt/scafo_mbt-c01.png:
a long low hull with a shallow glacis over a short lower nose, sponsons over the tracks behind full-length side skirts
in six panels bolted along their top, the engine deck raised at the back with two slatted grilles, the rear plate with
two big louvres and the round tail lights; a wide wedge turret with a pointed nose carrying the gun, its upper plate
rising long to a flat roof, the cheeks swept back, the sides leaning in over a chamfered foot, the bustle overhanging
the deck with a stowage basket behind, a slanted box on each side, the commander's octagonal cupola with its sight on
the right, the loader's hatch on the left, the gunner's sight at the roof's front edge, the green stripe along the roof.

Redone on 2026-12-23 at the coordinator's choice A (the game's 7.8 x 3.9 m kept): the side and top views measured at
59.6 px a metre (the hull's 7.8 m from the nose to the rear plate; the sheet's own bar draws it 9 m: the bar is wrong),
the ground at 541.5 px, the hull's middle at x 718.5 px; the end views at 61.3 px a metre (the skirts' 3.93 m)
(ricalco/scafo_mbt.toml). The common camouflage of ours (mimetica.py).

Frame: Blender's, front -Y, x the game's left, metres, the origin on the ground under the hull's middle.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/scafo_mbt.py -- export [<path .glb>]"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, ROOT
import mimetica

m = Model('MBT_V3')
W, SKO = 1.91, 1.97                         # the sponsons' half width; the skirts' outer face
WL = 1.12                                   # the lower hull's half width, between the tracks
DECK, ENG = 1.71, 1.87                      # the deck round the turret; the raised engine deck
SKT, SKB = 1.45, 0.85                       # the skirts' top and foot
GLF, GLT = (-3.80, 1.54), (-1.99, DECK)     # the glacis' foot over the nose and its top (y, z)
REAR = 3.84                                 # the rear plate at the deck


def glacis(y):
    """The glacis' height at `y`."""
    return GLF[1] + (DECK - GLF[1]) * (y - GLF[0]) / (GLT[0] - GLF[0])


# ---- HULL ------------------------------------------------------------------------------------------------------
# the sponsons over the tracks: the nose's upper edge, the shallow glacis, the deck, the rear plate
m.solid('HULL_upper', [(W, -3.86, 1.30), (W, GLF[0], GLF[1]), (W - 0.04, GLT[0], DECK), (W - 0.04, REAR - 0.04, DECK),
                       (W, REAR, DECK - 0.04), (W, REAR + 0.02, 1.20), (W, 3.70, 1.12), (W, -3.70, 1.12)],
        'paint', mirror=True)
# the lower hull between the tracks: the lower nose plate, the belly, the rear under the louvres
m.solid('HULL_lower', [(WL, -3.86, 1.30), (WL, -3.70, 0.98), (WL, -3.30, 0.46), (WL, 3.52, 0.46), (WL, 3.80, 0.78),
                       (WL, REAR + 0.02, 1.20)], 'paint', mirror=True)
# the engine deck, raised over the back at the full width, its front sloped up from the deck
m.solid('HULL_engine', [(W - 0.06, 1.12, DECK - 0.01), (W - 0.06, 1.37, ENG), (W - 0.06, 3.70, ENG),
                        (W - 0.04, REAR + 0.02, ENG - 0.06), (W - 0.04, REAR + 0.02, DECK - 0.01)], 'paint', mirror=True)
# the two grilles on it, dark slats across over a black well, so they read from above (the coordinator, 2026-12-23),
# the handles beside them
for i, (x0, x1) in enumerate(((0.07, 1.02), (-1.02, -0.07))):
    m.box('HULL_grille%d' % i, x0, x1, 2.59, 3.41, ENG - 0.02, ENG + 0.01, 'rubber')
    m.box('HULL_gframe%d' % i, x0 - 0.04, x1 + 0.04, 2.55, 3.45, ENG - 0.01, ENG + 0.015, 'paint2')
    for k in range(9):
        y = 2.64 + k * 0.09
        m.box('HULL_gslat%d_%d' % (i, k), x0 + 0.03, x1 - 0.03, y, y + 0.04, ENG + 0.01, ENG + 0.04, 'gunmetal')
    xs = 1.15 if i == 0 else -1.15
    for k, y in enumerate((2.90, 3.30)):
        m.box('HULL_ghandle%d_%d' % (i, k), xs - 0.05, xs + 0.05, y - 0.08, y + 0.08, ENG, ENG + 0.07, 'gunmetal')
m.box('HULL_rearhatch', -0.30, 0.30, 3.50, 3.70, ENG - 0.01, ENG + 0.04, 'paint2')

SEAMS = (-2.58, -1.62, -0.31, 0.90, 2.12)
for s, sx in (('L', 1), ('R', -1)):
    X = lambda a, b: tuple(sorted((sx * a, sx * b)))
    # the full-length side skirt, its front edge slanting back to the foot, the seams between its six panels, the
    # bolts along its top, the brackets it hangs from; a darker lip along its foot
    m.solid('HULL_skirt.' + s, [(sx * x, y, z) for x in (W - 0.01, SKO) for y, z in
                                ((-3.80, SKT + 0.08), (-3.93, 1.28), (-3.60, SKB), (3.70, SKB), (3.84, SKT))], 'paint')
    m.box('HULL_skirtlip.' + s, *X(SKO - 0.03, SKO + 0.02), -3.55, 3.72, SKB, SKB + 0.10, 'paint2')
    for k, y in enumerate(SEAMS):
        m.box('HULL_seam%d.%s' % (k, s), *X(SKO, SKO + 0.015), y - 0.02, y + 0.02, SKB + 0.10, SKT, 'paint2')
        for j, dy in enumerate((-0.12, 0.12)):
            m.box('HULL_sbolt%d_%d.%s' % (k, j, s), *X(SKO, SKO + 0.025), y + dy - 0.03, y + dy + 0.03, SKT - 0.10,
                  SKT - 0.04, 'gunmetal')
    for k, y in enumerate((-3.10, -2.10, -0.95, 0.30, 1.50, 2.70)):
        m.box('HULL_sbracket%d.%s' % (k, s), *X(SKO - 0.02, SKO + 0.03), y - 0.12, y + 0.12, SKT - 0.01, SKT + 0.07,
              'paint2')
    # the stowage lids on the sponsons, front and middle, two handles each; the box at the back corner
    for i, (y0, y1) in enumerate(((-2.78, -1.99), (0.03, 1.37))):
        m.box('HULL_lid%d.%s' % (i, s), *X(1.24, 1.80), y0, y1, DECK - 0.02, DECK + 0.04, 'paint2')
        for j, y in enumerate((y0 + 0.18, y1 - 0.18)):
            m.box('HULL_lhandle%d_%d.%s' % (i, j, s), *X(1.22, 1.30), y - 0.05, y + 0.05, DECK + 0.02, DECK + 0.07,
                  'gunmetal')
    m.box('HULL_cornerbox.' + s, *X(1.45, 1.78), 3.25, 3.62, ENG - 0.01, ENG + 0.10, 'paint2')
    # the headlights on the nose's upper plate in their guards, the tow hooks under them, the eyes on the glacis
    m.box('HULL_lighthouse.' + s, *X(0.72, 1.02), -3.88, -3.74, 1.20, 1.44, 'paint2')
    m.cyl('HULL_lamp.' + s, (sx * 0.87, -3.89, 1.33), 0.08, 0.04, 'white', axis='Y', sides=10)
    for k, x in enumerate((0.70, 1.04)):
        m.box('HULL_lguard%d.%s' % (k, s), *X(x - 0.02, x + 0.02), -3.98, -3.86, 1.18, 1.48, 'gunmetal')
    m.box('HULL_lguardtop.' + s, *X(0.68, 1.06), -3.98, -3.86, 1.46, 1.49, 'gunmetal')
    m.box('HULL_hook.' + s, *X(0.86, 0.98), -3.80, -3.62, 0.56, 0.82, 'gunmetal')
    m.box('HULL_eye.' + s, *X(0.84, 1.00), -3.44, -3.28, glacis(-3.36) - 0.02, glacis(-3.36) + 0.10, 'gunmetal')
    # the rear: a big louvre each side of the middle, slatted across, the round tail lights in the sponsons' ends
    m.box('HULL_louvre.' + s, *X(0.06, 0.97), REAR + 0.01, REAR + 0.05, 1.05, 1.60, 'gunmetal')
    for k in range(6):
        z = 1.09 + k * 0.085
        m.box('HULL_lslat%d.%s' % (k, s), *X(0.09, 0.94), REAR + 0.05, REAR + 0.09, z, z + 0.04, 'paint2')
    m.cyl('HULL_tail.' + s, (sx * 1.67, REAR + 0.03, 1.61), 0.10, 0.05, 'red', axis='Y', sides=10)
    m.cyl('HULL_tailrim.' + s, (sx * 1.67, REAR + 0.02, 1.61), 0.13, 0.04, 'gunmetal', axis='Y', sides=10)
    m.box('HULL_rhandle.' + s, *X(1.32, 1.36), REAR + 0.02, REAR + 0.07, 1.40, 1.70, 'gunmetal')
m.box('HULL_louvremid', -0.06, 0.06, REAR + 0.01, REAR + 0.07, 1.02, 1.66, 'paint2')
m.box('HULL_towhook', -0.14, 0.14, REAR, REAR + 0.14, 0.62, 0.90, 'gunmetal')
# the driver's hatch on the glacis and his periscopes ahead of it
m.box('HULL_dhatch', -0.38, 0.38, -2.74, -2.26, glacis(-2.74) - 0.02, glacis(-2.26) + 0.05, 'paint2')
m.box('HULL_dscopes', -0.36, 0.36, -2.92, -2.80, glacis(-2.92) - 0.02, glacis(-2.80) + 0.09, 'glass')
m.cyl('HULL_collar', (0.0, 0.0, (DECK + 1.79) / 2), 1.05, 1.79 - DECK, 'gunmetal', sides=16)

# ---- TURRET: a wide wedge (the side, top and end views). The nose 2.27 m ahead, 1.1 m wide, nearly upright from
# 1.79 m to 2.48 m with a shallow point at the gun's height: the sheet's sharp point is the gun's grey block, set in it
# (the weapon's MANT, 0.8 m wide and 0.6 tall round the trunnions at 2.12 m, comes out of this face through a dark
# lip; 2026-12-23, the coordinator: «il collare grigio nasce dal muso della torretta»); its upper plate rising long to
# the flat roof at 2.64 m 0.3 m ahead of the ring; the cheeks swept back to the widest, 3.0 m, 1.5 m ahead; the sides
# leaning in to 2.3 m at the roof over a chamfered foot; the body ending 1.95 m behind, its underside rising from
# 1.79 m to 2.02 m over the engine deck ---------------------------------------------------------------------------
Z0, ZR = 1.79, 2.64
NOSE = -2.27
roof = lambda y: 2.48 + (ZR - 2.48) * (y + 2.19) / 1.88 if y < -0.31 else ZR
m.solid('TURRET_body', [
    (0.55, NOSE, 2.15), (0.55, -2.19, 2.48), (0.55, -2.17, Z0),                                   # the nose's face
    (1.10, -1.40, roof(-1.40)), (1.16, -0.31, ZR), (1.12, 1.95, ZR),                               # the roof's edge
    (1.48, -1.52, 1.95), (1.50, -0.40, 1.92), (1.42, 1.95, 2.10),                                  # the belt
    (1.28, -1.42, Z0), (1.30, 0.15, Z0), (1.24, 1.70, 2.00), (1.20, 1.95, 2.02),                    # the foot
], 'paint', mirror=True)
# the dark lip round the mount in the nose's face, framing the weapon's 0.8 x 0.6 m block (a little over, mano scale)
for k, (x0, x1, z0, z1) in enumerate(((-0.52, 0.52, 2.45, 2.51), (-0.52, 0.52, 1.80, 1.86),
                                      (0.42, 0.52, 1.80, 2.51), (-0.52, -0.42, 1.80, 2.51))):
    m.box('TURRET_lip%d' % k, x0, x1, NOSE - 0.02, -2.13, z0, z1, 'gunmetal')
m.box('TURRET_socket', -0.42, 0.42, NOSE + 0.02, -2.10, 1.86, 2.45, 'rubber')
# the stowage basket behind: a floor, the frame round it, two bars across the back, a low load
m.box('TURRET_bfloor', -1.00, 1.00, 1.95, 2.52, 2.02, 2.06, 'gunmetal')
for s, sx in (('L', 1), ('R', -1)):
    m.box('TURRET_bside.' + s, *sorted((sx * 0.96, sx * 1.02)), 1.95, 2.55, 2.40, 2.46, 'gunmetal')
    m.box('TURRET_bpost.' + s, *sorted((sx * 0.96, sx * 1.02)), 2.49, 2.55, 2.02, 2.46, 'gunmetal')
m.box('TURRET_bback', -1.02, 1.02, 2.49, 2.55, 2.40, 2.46, 'gunmetal')
# the basket's back closed by a plate (the back view), the green stripe down it
m.solid('TURRET_bplate', [(x, y, z) for y in (2.46, 2.50) for x, z in ((0.98, 2.04), (0.86, 2.40))], 'paint', mirror=True)
m.box('TURRET_bstripe', -0.28, 0.28, 2.50, 2.51, 2.06, 2.39, 'verde')
m.box('TURRET_bload', -0.80, 0.80, 2.00, 2.44, 2.06, 2.20, 'canvas2')
# a slanted stowage box on each side, leaning with the side
for s, sx in (('L', 1), ('R', -1)):
    m.solid('TURRET_box.' + s, [(sx * x, y, z) for y in (0.19, 1.62) for x, z in
                                ((1.33, 2.12), (1.60, 2.14), (1.22, 2.54), (1.48, 2.56))], 'paint2')
    m.box('TURRET_boxlatch.' + s, *sorted((sx * 1.53, sx * 1.62)), 0.85, 0.97, 2.28, 2.40, 'gunmetal')
# the commander's octagonal cupola on the right with its ring of vision blocks, its hatch and handles, the sight on it
CU = (-0.65, 0.19)
m.cyl('TURRET_cupola', (CU[0], CU[1], ZR + 0.05), 0.50, 0.10, 'paint2', sides=8)
m.cyl('TURRET_cupscopes', (CU[0], CU[1], ZR + 0.135), 0.44, 0.07, 'glass', sides=8)
m.cyl('TURRET_cuphatch', (CU[0], CU[1], ZR + 0.19), 0.38, 0.04, 'paint', sides=8)
for k, dy in enumerate((-0.12, 0.12)):
    m.box('TURRET_cuphandle%d' % k, CU[0] - 0.12, CU[0] + 0.12, CU[1] + dy - 0.02, CU[1] + dy + 0.02, ZR + 0.21,
          ZR + 0.25, 'gunmetal')
m.box('TURRET_cupsight', CU[0] - 0.14, CU[0] + 0.14, CU[1] - 0.44, CU[1] - 0.20, ZR + 0.10, ZR + 0.33, 'paint2')
m.box('TURRET_cupsglass', CU[0] - 0.10, CU[0] + 0.10, CU[1] - 0.46, CU[1] - 0.44, ZR + 0.20, ZR + 0.29, 'glass')
# the loader's hatch on the left, its handle; the periscope ahead of it
LH = (0.59, 0.22)
m.cyl('TURRET_hatch', (LH[0], LH[1], ZR + 0.02), 0.36, 0.06, 'paint2', sides=8)
m.box('TURRET_hhandle', LH[0] + 0.24, LH[0] + 0.30, LH[1] - 0.14, LH[1] + 0.14, ZR + 0.05, ZR + 0.09, 'gunmetal')
m.cyl('TURRET_periscope', (0.69, -0.60, ZR + 0.04), 0.13, 0.10, 'gunmetal', sides=8)
m.box('TURRET_pglass', 0.62, 0.76, -0.74, -0.72, ZR + 0.04, ZR + 0.09, 'glass')
# the gunner's sight at the roof's front edge, its window to the front
m.box('TURRET_sight', -0.99, -0.49, -1.07, -0.56, roof(-1.07) - 0.03, ZR + 0.10, 'paint2')
m.box('TURRET_sightglass', -0.92, -0.56, -1.10, -1.07, roof(-1.07) + 0.01, ZR + 0.06, 'glass')
# the vent plate behind the hatch, its bolts; the lifting eyes at the back corners
m.box('TURRET_vent', 0.10, 0.69, 0.78, 1.70, ZR - 0.02, ZR + 0.03, 'paint2')
for k, (x, y) in enumerate(((0.16, 0.84), (0.63, 0.84), (0.16, 1.64), (0.63, 1.64))):
    m.box('TURRET_vbolt%d' % k, x - 0.025, x + 0.025, y - 0.025, y + 0.025, ZR + 0.03, ZR + 0.05, 'gunmetal')
for k, x in enumerate((-0.86, 0.86)):
    m.box('TURRET_eye%d' % k, x - 0.05, x + 0.05, 1.59, 1.69, ZR - 0.02, ZR + 0.08, 'gunmetal')
# the green stripe along the roof, from the upper plate to the back
m.solid('TURRET_stripe', [(0.28, y, roof(y) + dz) for y in (-1.52, -0.31, 1.95) for dz in (0.004, 0.018)],
        'verde', mirror=True)

# the common spots of ours (mimetica.py) on the painted plates: the director approved them on our five, the same
# on the player's hulls (the coordinator, 2026-12-23)
# no spots where no one looks (the belly, the turret's underside, the skirts' and guards' inner faces), and six
# corners a spot: the hull keeps the vehicles' 5000 triangles with its wheels
hidden = lambda c, n: n.z < -0.3 or (abs(n.x) > 0.7 and n.x * c.x < 0 and abs(c.x) > 1.0)
for i, o in enumerate([o for o in m.objs if o.type == 'MESH' and o.data.materials and o.data.materials[0].name == 'VC.paint']):
    mimetica.dipingi(o, seed=41 + i, hidden=hidden, corners=6, fine=1.5)      # the biggest: a little sparser

print('MBT_V3', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    a = sys.argv[sys.argv.index('export') + 1:]
    export(m, a[0] if a else os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_mbt.glb'))
