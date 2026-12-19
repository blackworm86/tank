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

# ---- TURRET: measured on the side and top views (148 px/m): 2.1 m long, 1.76 m wide, 0.66 m high, six-sided, every
# face sloped; its floor on the ring (1.645), the ring's centre 0.13 m behind the hull's middle, the elevation axis on
# its narrow front face (0.88 m wide, it carries the 0.8 m plate) 1.03 m ahead of the ring's centre, at 1.95 m
m.solid('TURRET_body', [(0.44, -0.90, 1.645), (0.88, -0.12, 1.645), (0.88, 0.83, 1.645), (0.65, 1.22, 1.645),
                        (0.38, -0.84, 2.30), (0.72, -0.08, 2.30), (0.72, 0.78, 2.30), (0.52, 1.12, 2.30)],
        'paint', mirror=True)
m.cyl('TURRET_cupola', (-0.34, 0.50, 2.37), 0.27, 0.14, 'paint2', sides=12)
m.cyl('TURRET_cuphatch', (-0.34, 0.50, 2.46), 0.21, 0.04, 'paint', sides=12)
m.cyl('TURRET_hatch', (0.36, 0.48, 2.315), 0.19, 0.03, 'paint2', sides=10)
m.box('TURRET_periscope', 0.22, 0.42, -0.50, -0.34, 2.30, 2.39, 'gunmetal')
m.cyl('TURRET_vent', (-0.30, -0.30, 2.33), 0.10, 0.06, 'gunmetal', sides=8)
m.box('TURRET_bustle', -0.48, 0.48, 1.12, 1.36, 1.78, 2.10, 'paint2')
m.solid('TURRET_stripe', [(0.19, -0.80, 2.302), (0.19, 1.08, 2.302), (0.19, -0.80, 2.318), (0.19, 1.08, 2.318)],
        'verde', mirror=True)

# ---- the camouflage: rust and darker olive patches, as on the sheet --------------------------------------------
paint = [o for o in m.objs if o.name in ('HULL_lower', 'HULL_upper', 'HULL_guard.L', 'HULL_guard.R', 'TURRET_body')]
m.camo(paint, patches(19, 60, (-1.5, -2.7, 0.4), (1.5, 2.5, 2.3), ['paint2', 'rust', 'paint2', 'paint2', 'rust', 'paint2'], r=(0.28, 0.5)))

print('LEGGERO_V2', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_leggero.glb'))
