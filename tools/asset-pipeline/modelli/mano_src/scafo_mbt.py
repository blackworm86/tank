"""The player's main battle tank hull, by hand (2026-12-19), on the approved sheet
references/concepts/scafo_mbt/scafo_mbt-c01.png: a long low hull with a shallow glacis over a short lower nose,
sponsons over the tracks behind full-length side skirts, the engine deck raised at the back with two grilles, the
rear plate with two big louvres and the tail lights; a wide wedge turret, its narrow nose carrying the gun, sloped
cheeks and sides leaning in, the bustle overhanging the deck with a stowage basket behind, a box on each side, the
commander's octagonal cupola on the right, the loader's hatch on the left, the gunner's sight, the green stripe along
the roof.

Measured on the sheet's side view at 58.5 px/m (the catalogue's 7.8 m over the hull; the sheet's own scale bar draws
it 8.9 m: the bar is wrong), ground at 544 px, the middle at 709 px; the plan from the top view at 60.6 px/m (3.84 m
over the skirts), the end views for the slopes. Frame: Blender's, front -Y, x the game's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/scafo_mbt.py -- export"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, patches, tris, export, ROOT

m = Model('MBT_V2')
W = 1.92                                   # the sponsons' half width
WL = 1.12                                  # the lower hull's half width, between the tracks
DECK = 1.78
GLF, GLT = (-3.84, 1.48), (-1.61, DECK)    # the glacis' foot (over the nose) and its top (y, z)
glacis = lambda y: GLF[1] + (DECK - GLF[1]) * (y - GLF[0]) / (GLT[0] - GLF[0])

# ---- HULL ------------------------------------------------------------------------------------------------------
# the upper hull and sponsons: the nose's upper edge, the shallow glacis, the deck, the rear plate
m.solid('HULL_upper', [(W, -3.86, 1.10), (W, -3.90, 1.32), (W, GLF[0], GLF[1]), (W - 0.06, GLT[0], DECK),
                       (W - 0.06, 3.90, DECK), (W, 3.92, 1.72), (W, 3.92, 1.10)], 'paint', mirror=True)
# the lower hull between the tracks: the lower nose plate, the belly, the rear under the louvres
m.solid('HULL_lower', [(WL, -3.90, 1.15), (WL, -3.62, 0.92), (WL, -3.25, 0.45), (WL, 3.55, 0.45), (WL, 3.90, 0.80),
                       (WL, 3.92, 1.15)], 'paint', mirror=True)
# the engine deck, raised over the back, its two grilles
m.box('HULL_engine', -1.40, 1.40, 2.30, 3.90, DECK - 0.02, 1.91, 'paint')
for i, (x0, x1) in enumerate(((-1.01, -0.11), (0.11, 1.01))):
    m.box('HULL_grille%d' % i, x0, x1, 2.62, 3.48, 1.89, 1.94, 'gunmetal')
for s, sx in (('L', 1), ('R', -1)):
    X = lambda a, b: tuple(sorted((sx * a, sx * b)))
    # the full-length side skirt, its front edge slanting back to the bottom, a darker lip along its foot
    m.solid('HULL_skirt.' + s, [(sx * x, y, z) for x in (W - 0.02, W + 0.05) for y, z in
                                ((-3.88, 1.62), (-3.57, 0.88), (3.86, 0.88), (3.86, 1.62))], 'paint')
    m.box('HULL_skirtlip.' + s, *X(W + 0.03, W + 0.07), -3.50, 3.86, 0.88, 1.02, 'paint2')
    # the stowage lids on the sponsons, front and back
    for i, (y0, y1) in enumerate(((-2.62, -1.80), (1.09, 2.12))):
        m.box('HULL_lid%d.%s' % (i, s), *X(1.22, 1.71), y0, y1, DECK - 0.02, DECK + 0.05, 'paint2')
    # the headlights on the nose, the tow hooks under them, the hooks on the deck's front corners
    m.box('HULL_lighthouse.' + s, *X(0.64, 1.08), -3.96, -3.80, 1.06, 1.42, 'paint2')
    m.box('HULL_lamp.' + s, *X(0.68, 1.04), -3.99, -3.95, 1.08, 1.40, 'white')
    m.box('HULL_hook.' + s, *X(0.80, 0.96), -3.80, -3.62, 0.72, 0.96, 'gunmetal')
    m.box('HULL_eye.' + s, *X(0.86, 1.10), -3.56, -3.32, glacis(-3.44) - 0.02, glacis(-3.44) + 0.10, 'gunmetal')
    # the rear: a big louvre each side of the middle, the tail lights in the sponsons' ends
    m.box('HULL_louvre.' + s, *X(0.06, 0.97), 3.90, 3.96, 1.06, 1.63, 'gunmetal')
    m.box('HULL_tail.' + s, *X(1.48, 1.73), 3.90, 3.97, 1.40, 1.64, 'red')
m.box('HULL_towhook', -0.18, 0.18, 3.90, 4.02, 0.76, 0.98, 'gunmetal')
# the driver's hatch on the glacis and his periscopes ahead of it
m.box('HULL_dhatch', -0.38, 0.38, -2.70, -2.22, glacis(-2.70) - 0.02, glacis(-2.22) + 0.05, 'paint2')
m.box('HULL_dscopes', -0.40, 0.40, -2.16, -2.04, glacis(-2.16) - 0.02, glacis(-2.04) + 0.10, 'glass')
m.cyl('HULL_collar', (0.0, 0.0, (DECK + 1.86) / 2), 1.05, 1.86 - DECK, 'gunmetal', sides=16)

# ---- TURRET: a wide wedge, measured on the side and top views. The nose 0.9 m wide at y -2.12, 2.12 m up, its upper
# plate rising to 2.50 m at -1.86 and the roof on to 2.72 m at -0.75; the cheeks run back to the sides 2.9 m apart
# at -1.38; the sides lean in from the floor (1.86 m) to the roof; the bustle overhangs the deck from 0.9 m, its
# underside at 2.03 m; the body ends at 2.0 m, the basket behind it ------------------------------------------------
Z0 = 1.86
roof = lambda y: 2.50 + 0.22 * (y + 1.86) / 1.11 if y < -0.75 else 2.72 - 0.04 * (y + 0.75) / 2.75
m.solid('TURRET_body', [(0.45, -2.12, 2.12), (1.12, -1.61, Z0), (1.45, -1.38, Z0), (1.38, 1.10, Z0),
                        (0.75, -1.86, roof(-1.86)), (1.15, -1.38, roof(-1.38)), (1.20, -0.75, roof(-0.75)),
                        (1.10, 1.10, roof(1.10))], 'paint', mirror=True)
m.solid('TURRET_bustle', [(1.38, 0.90, 2.03), (1.35, 1.55, 2.03), (1.15, 2.00, 2.03), (1.05, 2.05, roof(2.05)),
                          (1.10, 1.55, roof(1.55)), (1.10, 0.90, roof(0.90))], 'paint', mirror=True)
# the stowage basket behind: a canvas load inside a rail
m.box('TURRET_load', -0.92, 0.92, 2.04, 2.46, 2.10, 2.38, 'canvas2')
for s, sx in (('L', 1), ('R', -1)):
    m.box('TURRET_rail.' + s, *sorted((sx * 0.92, sx * 1.00)), 2.00, 2.52, 2.06, 2.52, 'gunmetal')
    # a stowage box on each side of the turret
    m.box('TURRET_box.' + s, *sorted((sx * 1.20, sx * 1.56)), 0.31, 1.71, 2.15, 2.55, 'paint2')
m.box('TURRET_railback', -1.00, 1.00, 2.46, 2.52, 2.06, 2.52, 'gunmetal')
# the commander's octagonal cupola on the right with its periscopes, the loader's hatch on the left
m.cyl('TURRET_cupola', (-0.60, 0.35, roof(0.35) + 0.08), 0.47, 0.16, 'paint2', sides=8)
m.cyl('TURRET_cupscopes', (-0.60, 0.35, roof(0.35) + 0.19), 0.40, 0.07, 'glass', sides=8)
m.cyl('TURRET_cuphatch', (-0.60, 0.35, roof(0.35) + 0.24), 0.32, 0.04, 'paint', sides=8)
m.box('TURRET_hatch', 0.32, 0.82, 0.06, 0.56, roof(0.30) - 0.02, roof(0.30) + 0.04, 'paint2')
# the gunner's sight ahead of the cupola, a periscope ahead of the hatch, the vent plate behind
m.box('TURRET_sight', -0.97, -0.52, -0.89, -0.48, roof(-0.68) - 0.03, roof(-0.68) + 0.18, 'paint2')
m.box('TURRET_sightglass', -0.92, -0.57, -0.92, -0.88, roof(-0.68) + 0.04, roof(-0.68) + 0.14, 'glass')
m.cyl('TURRET_periscope', (0.64, -0.47, roof(-0.47) + 0.04), 0.15, 0.10, 'gunmetal', sides=8)
m.box('TURRET_vent', 0.06, 0.72, 0.92, 1.75, roof(1.75) - 0.02, roof(0.92) + 0.03, 'paint2')
# the green stripe along the roof, from the nose's upper plate to the back
m.solid('TURRET_stripe', [(0.25, y, roof(y) + dz) for y in (-1.86, -0.75, 2.04) for dz in (0.004, 0.018)],
        'verde', mirror=True)

# ---- the camouflage: rust and darker olive patches, as on the sheet --------------------------------------------
paint = [o for o in m.objs if o.name.startswith(('HULL_upper', 'HULL_lower', 'HULL_engine', 'HULL_skirt.',
                                                 'TURRET_body', 'TURRET_bustle'))]
m.camo(paint, patches(31, 110, (-2.1, -4.0, 0.5), (2.1, 4.0, 2.8), ['paint2', 'rust', 'paint2', 'paint2', 'rust', 'paint2'],
                      r=(0.32, 0.6)))

print('MBT_V2', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_mbt.glb'))
