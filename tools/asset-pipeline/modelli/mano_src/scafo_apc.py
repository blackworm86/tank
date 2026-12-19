"""The player's APC hull, by hand (2026-12-19), on the approved sheet references/concepts/scafo_apc/scafo_apc-c01.png:
a high box hull with vertical sides over the tracks, a long glacis with a trim vane panel over a short rounded nose,
the rear plate leaning in with a big ramp, its door off to the left and a jerrycan each side, dark side skirts, sloped
fenders front and back, two engine grilles and the driver's round hatch with its ring of periscopes ahead of the
turret, the roof hatches behind it, and the one-man turret OFF TO THE LEFT (its centre 0.30 m left of the middle),
a regular octagon in plan with every face leaning in, its cupola on the outer side, the green stripe along its roof
and the rear deck.

Measured on the sheet's side view at 78.6 px/m (the overall 6.3 m of the catalogue between the fenders' tips, the
sheet's own scale bar draws it 8 m: the bar is wrong), ground at 670 px, the middle at 674.5 px; widths from the end
views, scaled to the catalogue's 2.9 m over the skirts. Frame: Blender's, front -Y, x the game's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/scafo_apc.py -- export"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, patches, tris, export, ROOT

m = Model('APC_V2')
W = 1.40                                    # the hull's half width over its vertical sides
ROOF = 2.48
GLF, GLT = (-3.08, 1.37), (-1.84, ROOF)     # the glacis' foot and top (y, z)
GL = math.degrees(math.atan2(GLT[1] - GLF[1], GLT[0] - GLF[0]))     # 41.8 degrees from the horizontal
NG = (0.0, -math.sin(math.radians(GL)), math.cos(math.radians(GL)))    # the glacis' outward normal


def on_glacis(z, out=0.0):
    """The point on the glacis' middle line at height `z`, `out` metres off its face."""
    y = GLF[0] + (z - GLF[1]) / math.tan(math.radians(GL))
    return (NG[0] * out, y + NG[1] * out, z + NG[2] * out)


def rear_y(z):
    """The rear plate's y at height `z`: it leans in from 2.93 at the roof to 2.74 at 1.34 m, then 2.72 at 1.0."""
    return 2.74 + (z - 1.34) * 0.19 / 1.14 if z >= 1.34 else 2.72 + (z - 1.0) * 0.02 / 0.34


# ---- HULL ------------------------------------------------------------------------------------------------------
# the upper hull over the tracks: vertical sides, the glacis, the leaning rear plate, the roof's edges chamfered
C = 0.07
m.solid('HULL_upper', [(W, -3.10, 1.0), (W, GLF[0] - 0.02, GLF[1]), (W, GLT[0], ROOF - C), (W - C, GLT[0] + 0.04, ROOF),
                       (W - C, 2.93 - 0.01, ROOF), (W, rear_y(ROOF - C), ROOF - C), (W, rear_y(1.34), 1.34),
                       (W, rear_y(1.0), 1.0)], 'paint', mirror=True)
# the lower hull between the tracks: the rounded nose under the glacis, the belly, the rear under the ramp
m.solid('HULL_lower', [(0.89, -3.10, 1.05), (0.89, -3.05, 0.78), (0.89, -2.80, 0.55), (0.89, 2.50, 0.53),
                       (0.89, 2.68, 0.62), (0.89, 2.72, 1.05)], 'paint', mirror=True)
for s, sx in (('L', 1), ('R', -1)):
    X = lambda a, b: tuple(sorted((sx * a, sx * b)))
    # the dark side skirt, a plate standing proud of the side over the track's top run
    m.box('HULL_skirt.' + s, *X(W - 0.02, W + 0.05), -2.67, 2.61, 0.99, 1.30, 'paint2')
    # the sloped fenders at the skirt's ends, down to the front and to the back
    m.solid('HULL_fender_f.' + s, [(sx * x, y, z) for x in (0.95, W + 0.04) for y, z in
                                   ((-2.67, 1.31), (-2.67, 1.25), (-3.17, 1.10), (-3.17, 1.04))], 'paint')
    m.solid('HULL_fender_r.' + s, [(sx * x, y, z) for x in (0.95, W + 0.04) for y, z in
                                   ((2.61, 1.34), (2.61, 1.28), (3.15, 0.93), (3.15, 0.87))], 'paint')
    # the headlight boxes on the glacis' top corners, a lamp and a blackout light in each
    g = on_glacis(2.24)
    m.solid('HULL_lightbox.' + s, [(sx * x, g[1] + dy, z) for x in (0.90, 1.34) for dy, z in
                                   ((-0.17, 2.06), (0.10, 2.06), (-0.17, 2.40), (0.20, 2.40))], 'paint2')
    m.box('HULL_lamp.' + s, *X(0.94, 1.30), g[1] - 0.21, g[1] - 0.15, 2.04, 2.40, 'white')
    # the tow hooks on the nose
    m.box('HULL_hook.' + s, *X(0.50, 0.68), -3.16, -3.02, 0.72, 0.96, 'gunmetal')
    # a jerrycan each side of the ramp on the rear plate, and the tail lights above them
    m.box('HULL_can.' + s, *X(0.94, 1.34), rear_y(2.02) - 0.02, 3.04, 1.42, 2.02, 'paint2')
    m.box('HULL_canx.' + s, *X(1.02, 1.26), 3.04, 3.06, 1.52, 1.92, 'gunmetal')
    m.box('HULL_tail.' + s, *X(1.08, 1.32), rear_y(2.30), rear_y(2.30) + 0.08, 2.18, 2.36, 'red')
    # the lifting eyes on the roof's four corners
    for y in (-1.70, 2.80):
        m.box('HULL_eye%d.%s' % (y > 0, s), *X(1.20, 1.32), y - 0.06, y + 0.06, ROOF - 0.02, ROOF + 0.16, 'gunmetal')
# the trim vane: a big panel lying on the glacis, 1.76 m wide
c = on_glacis(1.80, 0.03)
m.slab('HULL_vane', c, (1.76, (2.19 - 1.40) / math.sin(math.radians(GL)), 0.06), 'paint2', rx=GL)
m.slab('HULL_vanebar', on_glacis(2.12, 0.07), (1.20, 0.10, 0.06), 'gunmetal', rx=GL)
# the ramp on the rear plate, the door in it off to the left, a vision block in the door
m.solid('HULL_ramp', [(0.84, rear_y(z) + d, z) for z in (2.41, 1.34, 0.60) for d in (-0.02, 0.06)], 'paint', mirror=True)
m.solid('HULL_door', [(x, rear_y(z) + d, z) for x in (0.57, -0.20) for z in (2.20, 1.34, 0.86) for d in (0.04, 0.10)],
        'paint2')
m.box('HULL_doorvis', 0.04, 0.34, rear_y(2.00) + 0.10, rear_y(2.00) + 0.14, 1.92, 2.06, 'gunmetal')
# the engine grilles at the front right, a fan in the outer one
m.box('HULL_grille0', -1.31, -0.60, -1.78, -0.95, ROOF - 0.02, ROOF + 0.03, 'gunmetal')
m.box('HULL_grille1', -0.46, 0.20, -1.78, -0.95, ROOF - 0.02, ROOF + 0.03, 'gunmetal')
m.cyl('HULL_fan', (-1.10, -1.55, ROOF + 0.05), 0.16, 0.06, 'paint2', sides=10)
m.box('HULL_box', -1.27, -1.05, -0.82, -0.44, ROOF - 0.02, ROOF + 0.14, 'paint2')
# the driver's round hatch at the front left with its ring of six periscopes
DH = (0.77, -1.33)
m.cyl('HULL_dring', (DH[0], DH[1], ROOF + 0.05), 0.42, 0.10, 'paint2', sides=14)
m.cyl('HULL_dhatch', (DH[0], DH[1], ROOF + 0.115), 0.30, 0.03, 'paint', sides=12)
for i in range(6):
    a = math.radians(30 + 60 * i)
    m.slab('HULL_scope%d' % i, (DH[0] + 0.40 * math.cos(a), DH[1] + 0.40 * math.sin(a), ROOF + 0.12), (0.18, 0.09, 0.12),
           'glass', rz=math.degrees(a) + 90)
# the roof hatches behind the turret: the small one at the right, the cargo hatch in two leaves, the last at the back
m.box('HULL_hatch_r', -1.27, -0.83, 0.35, 1.15, ROOF - 0.02, ROOF + 0.04, 'paint2')
m.box('HULL_cargo.L', 0.03, 0.73, 1.24, 2.23, ROOF - 0.02, ROOF + 0.04, 'paint2')
m.box('HULL_cargo.R', -0.77, -0.03, 1.24, 2.23, ROOF - 0.02, ROOF + 0.04, 'paint2')
m.box('HULL_hatch_b', -0.58, 0.57, 2.32, 2.77, ROOF - 0.02, ROOF + 0.04, 'paint2')

# ---- TURRET, off to the left: in plan a REGULAR octagon, as wide as it is long (the top view; the director,
# 2026-12-19: «guardala dall'alto, non è un esagono schiacciato»), 1.80 m across the flats at its floor, a flat face to
# the front, the back and each side and four equal faces at 45 degrees; every face leaning in to 1.44 m at the roof,
# the front one most (the side view). Its centre 0.30 m left of the middle (its outer side 0.2 m in from the hull's,
# as the top and end views draw it) and 0.19 m behind; the floor on a dark ring collar 0.13 m over the roof --------
CX, CY = 0.30, 0.19
Z0, ZR = 2.61, 3.22
T8 = math.tan(math.radians(22.5))


def octagon(cx, cy, a, z):
    """The corners of a regular octagon `a` from its centre to each flat, flats to the front, back and sides."""
    return [(cx + sx * u, cy + sy * v, z) for u, v in ((a, a * T8), (a * T8, a)) for sx in (1, -1) for sy in (1, -1)]


m.solid('TURRET_body', octagon(CX, CY, 0.90, Z0) + octagon(CX, 0.25, 0.72, ZR), 'paint')
m.cyl('TURRET_cupola', (CX + 0.22, 0.46, ZR + 0.07), 0.30, 0.14, 'paint2', sides=12)
m.cyl('TURRET_cupslits', (CX + 0.22, 0.46, ZR + 0.10), 0.305, 0.05, 'gunmetal', sides=12)
m.cyl('TURRET_cuphatch', (CX + 0.22, 0.46, ZR + 0.155), 0.22, 0.03, 'paint', sides=12)
for i, (dx, y, r) in enumerate(((-0.46, -0.03, 0.12), (-0.38, 0.66, 0.11), (0.36, -0.14, 0.10))):
    m.cyl('TURRET_vent%d' % i, (CX + dx, y, ZR + 0.04), r, 0.08, 'paint2', sides=8)
# the green stripe along the turret's roof and on down the rear deck to the back
m.box('TURRET_stripe', CX - 0.20, CX + 0.20, -0.46, 0.96, ZR - 0.005, ZR + 0.012, 'verde')
m.box('HULL_stripe', CX - 0.20, CX + 0.20, 1.12, 2.92, ROOF + 0.043, ROOF + 0.055, 'verde')
m.cyl('HULL_collar', (CX, CY, (ROOF + Z0) / 2), 0.80, Z0 - ROOF, 'gunmetal', sides=16)

# ---- the camouflage: rust and darker olive patches, as on the sheet --------------------------------------------
paint = [o for o in m.objs if o.name.startswith(('HULL_upper', 'HULL_lower', 'HULL_fender', 'HULL_ramp', 'TURRET_body'))]
m.camo(paint, patches(23, 80, (-1.5, -3.2, 0.5), (1.5, 3.2, 3.3), ['paint2', 'rust', 'paint2', 'paint2', 'rust', 'paint2'],
                      r=(0.30, 0.55)))

print('APC_V2', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    export(m, os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_apc.glb'))
