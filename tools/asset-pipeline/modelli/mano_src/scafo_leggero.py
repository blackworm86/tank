"""The player's light hull, by hand (2026-12-19), on the approved sheet references/concepts/scafo_leggero/ (viste/):
a long low hull with a sloped glacis over a short lower nose, sloped cheeks and side plates over the tracks, full-length
track guards with sloped mudguards and a lip, two stowage boxes on each guard, the engine deck at the back with two
grilles, two return rollers a side, an elongated six-sided turret with sloped faces, a cupola and a loader's hatch, the
green stripe across the turret roof, olive paint with rust and darker olive patches in cells of 2 x 2 blocks.

Kept from the game: the hull's size (4.9 m long over the hull, 2.84 m over the guards), the turret's floor on the ring
(1.64 m) round its centre, the elevation axis 1.30 m ahead of the ring's centre at 1.91 m (the recipe's taglio), the
running gear from the recipe (the kit). Frame: Blender's, front -Y, x the game's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/scafo_leggero.py -- export"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, patches, tris, export, ROOT
import mimetica

m = Model('LEGGERO_V2')
GL = math.degrees(math.atan2(0.53, 0.80))           # the glacis' slope from the horizontal (33.5 degrees)

# ---- HULL ------------------------------------------------------------------------------------------------------
# the lower hull between the tracks: the short lower nose plate, the glacis' foot, the sloped rear
m.solid('HULL_lower', [(0.85, -2.22, 0.40), (0.85, -2.50, 0.80), (0.85, -2.15, 1.03), (0.85, 2.30, 1.03),
                       (0.85, 2.42, 0.72), (0.85, 2.20, 0.40)], 'paint', mirror=True)
# the upper hull over the tracks: the glacis with its chamfered corners, the sloped cheeks and side plates, the deck
m.solid('HULL_upper', [(0.85, -2.15, 1.03), (1.12, -1.92, 1.03), (1.12, 2.28, 1.03), (0.98, 2.42, 1.20),
                       (0.75, -1.35, 1.56), (0.98, -1.18, 1.56), (0.98, 2.12, 1.56)], 'paint', mirror=True)
for s, sx in (('L', 1), ('R', -1)):
    # the track guard, its sloped mudguards front and back, its outer lip
    m.solid('HULL_guard.' + s, [(sx * x, y, z) for x in (1.08, 1.42) for y, z in
                                 ((-2.10, 1.00), (-2.10, 1.04), (-2.62, 0.84), (-2.62, 0.88), (2.30, 1.00),
                                  (2.30, 1.04), (2.52, 0.94), (2.52, 0.98))], 'paint')
    m.box('HULL_lip.' + s, *sorted((sx * 1.40, sx * 1.45)), -2.10, 2.30, 0.94, 1.04, 'paint2')
    # two stowage boxes on the guard, their lids a shade lighter
    for i, (y0, y1) in enumerate(((-0.62, 0.50), (0.84, 1.64))):
        m.box('HULL_box%d.%s' % (i, s), *sorted((sx * 1.15, sx * 1.39)), y0, y1, 1.04, 1.36, 'paint2')
        m.box('HULL_lid%d.%s' % (i, s), *sorted((sx * 1.13, sx * 1.41)), y0 - 0.02, y1 + 0.02, 1.36, 1.40, 'paint')
        for k, yh in enumerate((y0 + 0.15, y1 - 0.15)):        # the lid's hinges outside, the latch inside
            m.box('HULL_bhinge%d%d.%s' % (i, k, s), *sorted((sx * 1.39, sx * 1.44)), yh - 0.05, yh + 0.05, 1.32, 1.41,
                  'gunmetal')
        m.box('HULL_latch%d.%s' % (i, s), *sorted((sx * 1.11, sx * 1.15)), (y0 + y1) / 2 - 0.04, (y0 + y1) / 2 + 0.04,
              1.24, 1.38, 'gunmetal')
    # two return rollers under the guard, carrying the track's top run (static on the hull)
    for i, y in enumerate((-1.10, 1.01)):
        m.cyl('HULL_roller%d.%s' % (i, s), (sx * 1.18, y, 0.85), 0.10, 0.22, 'rubber', axis='X', sides=10)
        m.cyl('HULL_rhub%d.%s' % (i, s), (sx * 1.18, y, 0.85), 0.05, 0.26, 'paint', axis='X', sides=8)
    # the engine deck behind the turret: a grille each side
    m.box('HULL_grille.' + s, *sorted((sx * 0.14, sx * 0.80)), 1.48, 2.06, 1.56, 1.585, 'gunmetal')
    for k in range(6):                                                      # its slats across
        y = 1.52 + k * 0.088
        m.box('HULL_slat%d.%s' % (k, s), *sorted((sx * 0.17, sx * 0.77)), y, y + 0.04, 1.585, 1.61, 'paint2')
    # the two inspection plates ahead of the grilles, their handles
    m.box('HULL_plate.' + s, *sorted((sx * 0.22, sx * 0.72)), 0.98, 1.36, 1.555, 1.58, 'paint2')
    m.box('HULL_phandle.' + s, *sorted((sx * 0.40, sx * 0.54)), 1.30, 1.33, 1.58, 1.62, 'gunmetal')
    # the louvres on the rear plate, the exhaust's guard
    ry = lambda z: 2.28 + (z - 1.03) * 0.14 / 0.17                     # the rear slope over the tracks' guard line
    m.solid('HULL_rlouvre.' + s, [(sx * x, ry(z) + d, z) for x in (0.12, 0.80) for z in (1.05, 1.18) for d in (0.0, 0.03)],
            'gunmetal')
    for k in range(3):
        z = 1.07 + k * 0.04
        m.solid('HULL_rslat%d.%s' % (k, s), [(sx * x, ry(zz) + d, zz) for x in (0.14, 0.78) for zz in (z, z + 0.02)
                                             for d in (0.03, 0.05)], 'paint2')
    # the headlights on the glacis' corners and the tow hooks on the lower nose
    m.box('HULL_light.' + s, *sorted((sx * 0.62, sx * 0.80)), -2.06, -1.90, 1.08, 1.20, 'gunmetal')
    m.box('HULL_lens.' + s, *sorted((sx * 0.65, sx * 0.77)), -2.08, -2.06, 1.10, 1.18, 'white')
    m.box('HULL_lguard.' + s, *sorted((sx * 0.58, sx * 0.84)), -2.16, -2.12, 1.22, 1.25, 'gunmetal')
    for k, x in enumerate((0.59, 0.83)):
        m.box('HULL_lpost%d.%s' % (k, s), *sorted((sx * (x - 0.015), sx * (x + 0.015))), -2.16, -1.98, 1.06, 1.25,
              'gunmetal')
    m.box('HULL_hook.' + s, *sorted((sx * 0.48, sx * 0.64)), -2.46, -2.32, 0.50, 0.64, 'gunmetal')
# the driver's hatch and vision block on the glacis, left of the middle as on the sheet
c = (0.38, -1.80, 1.03 + 0.66 * (2.15 - 1.80))
m.slab('HULL_hatch', (c[0], c[1] - 0.55 * 0.02, c[2] + 0.83 * 0.02), (0.46, 0.42, 0.05), 'paint2', rx=GL)
m.slab('HULL_vision', (0.38, -1.52, 1.03 + 0.66 * (2.15 - 1.52) + 0.05), (0.30, 0.10, 0.10), 'gunmetal', rx=GL)
# the exhaust on the rear plate
m.box('HULL_exhaust', -0.78, -0.26, 2.38, 2.52, 0.92, 1.12, 'gunmetal')

# ---- TURRET, measured point by point on the side and top views (148 px/m, ground at 690 px, the hull's nose at
# 215 px): in plan a long hexagon, the front face 1.16 m wide, 1.70 m at the vertical crease where the front cheeks meet
# the sides (y -0.07), 1.13 m at the back; every face leaning in, the sides about 17 degrees; the roof two planes
# meeting over the crease (2.25 m), the front face leaning back from 1.60 to 2.14 m with its lower corners cut by a
# sloped facet; the rear part overhangs the engine deck, its underside raised to 1.72 m (the director's marks,
# 2026-12-19). Its floor 1.60 m, 4 cm over the deck, on a dark ring collar; the ring's centre at y 0.15.
Z0 = 1.57                  # 1 cm over the deck (2026-12-23: light showed under the turret from the side at 1.60)
def side_x(y, front, crease, rear):
    # the half width at `y` along a plan outline (front at -0.91, crease at -0.07, rear at 1.22)
    return front + (crease - front) * (y + 0.91) / 0.84 if y < -0.07 else crease + (rear - crease) * (y + 0.07) / 1.29
roof = lambda y: 2.136 + 0.11 * (y + 0.75) / 0.68 if y < -0.07 else 2.246 - 0.07 * (y + 0.07) / 1.15
top = [(0.505, -0.75, roof(-0.75)), (0.665, -0.07, roof(-0.07)), (0.585, 0.49, roof(0.49))]
m.solid('TURRET_body', [(0.40, -0.91, Z0), (0.58, -0.885, Z0 + 0.19), (0.68, -0.61, Z0), (0.85, -0.07, Z0),
                        (side_x(0.49, 0.58, 0.85, 0.565), 0.49, Z0)] + top, 'paint', mirror=True)
m.solid('TURRET_bustle', [(side_x(0.49, 0.58, 0.85, 0.565), 0.49, Z0 + 0.116), (0.565, 1.22, Z0 + 0.116),
                          (0.50, 1.08, roof(1.08)), (0.585, 0.49, roof(0.49)), (0.665, 0.30, roof(0.30)),
                          (side_x(0.30, 0.58, 0.85, 0.565), 0.30, Z0 + 0.116)], 'paint', mirror=True)
m.cyl('TURRET_cupola', (-0.30, 0.33, roof(0.33) + 0.07), 0.34, 0.16, 'paint2', sides=12)
m.cyl('TURRET_cupslits', (-0.30, 0.33, roof(0.33) + 0.10), 0.345, 0.05, 'gunmetal', sides=12)
m.cyl('TURRET_cuphatch', (-0.30, 0.33, roof(0.33) + 0.165), 0.25, 0.03, 'paint', sides=12)
m.cyl('TURRET_hatch', (0.35, 0.18, roof(0.18) + 0.015), 0.14, 0.03, 'paint2', sides=10)
m.cyl('TURRET_periscope', (-0.43, -0.30, roof(-0.30) + 0.03), 0.10, 0.10, 'gunmetal', sides=8)
m.cyl('TURRET_vent', (0.15, 0.62, roof(0.62) + 0.03), 0.11, 0.08, 'paint2', sides=8)
for i in range(5):                                              # the cupola's periscopes round its front half
    a = math.radians(110 + 35 * i)
    m.slab('TURRET_cscope%d' % i, (-0.30 + 0.33 * math.cos(a), 0.33 + 0.33 * math.sin(a), roof(0.33) + 0.12),
           (0.14, 0.07, 0.08), 'gunmetal', rz=math.degrees(a) + 90)
for k, dx in enumerate((-0.09, 0.09)):                         # its hatch's handles, the loader's hatch's hinge
    m.box('TURRET_chandle%d' % k, -0.30 + dx - 0.02, -0.30 + dx + 0.02, 0.24, 0.42, roof(0.33) + 0.18,
          roof(0.33) + 0.22, 'gunmetal')
m.box('TURRET_hhinge', 0.42, 0.50, 0.08, 0.28, roof(0.18) + 0.02, roof(0.18) + 0.07, 'gunmetal')
for k, (x, y) in enumerate(((0.62, -0.55), (-0.62, -0.55), (0.52, 0.95), (-0.52, 0.95))):   # the lifting eyes
    m.box('TURRET_eye%d' % k, x - 0.04, x + 0.04, y - 0.05, y + 0.05, roof(y) - 0.02, roof(y) + 0.07, 'gunmetal')
m.solid('TURRET_stripe', [(0.19, y, roof(y) + dz) for y in (-0.74, -0.07, 1.07) for dz in (0.003, 0.016)],
        'verde', mirror=True)
# the ring collar under the turret, dark, on the deck: up to 1.70 m, inside the turret's plan at every angle (0.78 m,
# the plan's narrowest from the ring's centre), so it fills under the bustle's raised underside
m.cyl('HULL_collar', (0.0, 0.15, 1.625), 0.78, 0.15, 'gunmetal', sides=16)

# the common spots of ours (mimetica.py) on the painted plates: the director approved them on our five, the same
# on the player's hulls (the coordinator, 2026-12-23)
# no spots where no one looks (the belly, the turret's underside, the skirts' and guards' inner faces), and six
# corners a spot: the hull keeps the vehicles' 5000 triangles with its wheels
hidden = lambda c, n: n.z < -0.3 or (abs(n.x) > 0.7 and n.x * c.x < 0 and abs(c.x) > 1.0)
for i, o in enumerate([o for o in m.objs if o.type == 'MESH' and o.data.materials and o.data.materials[0].name == 'VC.paint']):
    mimetica.dipingi(o, seed=31 + i, hidden=hidden, corners=6)

print('LEGGERO_V2', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    a = sys.argv[sys.argv.index('export') + 1:]
    export(m, a[0] if a else os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_leggero.glb'))
