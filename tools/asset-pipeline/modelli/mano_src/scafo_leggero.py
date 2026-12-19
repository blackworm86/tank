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
    # two return rollers under the guard, carrying the track's top run (static on the hull)
    for i, y in enumerate((-1.10, 1.01)):
        m.cyl('HULL_roller%d.%s' % (i, s), (sx * 1.18, y, 0.85), 0.10, 0.22, 'paint2', axis='X', sides=8)
    # the engine deck behind the turret: a grille each side
    m.box('HULL_grille.' + s, *sorted((sx * 0.14, sx * 0.80)), 1.48, 2.06, 1.56, 1.585, 'gunmetal')
    # the headlights on the glacis' corners and the tow hooks on the lower nose
    m.box('HULL_light.' + s, *sorted((sx * 0.62, sx * 0.80)), -2.06, -1.90, 1.08, 1.20, 'gunmetal')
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
Z0 = 1.60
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
m.solid('TURRET_stripe', [(0.19, y, roof(y) + dz) for y in (-0.74, -0.07, 1.07) for dz in (0.003, 0.016)],
        'verde', mirror=True)
# the ring collar under the turret, dark, on the deck
m.cyl('HULL_collar', (0.0, 0.15, 1.58), 0.82, 0.04, 'gunmetal', sides=16)

# ---- the camouflage: rust and darker olive patches, as on the sheet --------------------------------------------
paint = [o for o in m.objs if o.name in ('HULL_lower', 'HULL_upper', 'HULL_guard.L', 'HULL_guard.R', 'TURRET_body', 'TURRET_bustle')]
m.camo(paint, patches(19, 60, (-1.5, -2.7, 0.4), (1.5, 2.5, 2.3), ['paint2', 'rust', 'paint2', 'paint2', 'rust', 'paint2'], r=(0.28, 0.5)))

print('LEGGERO_V2', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_leggero.glb'))
