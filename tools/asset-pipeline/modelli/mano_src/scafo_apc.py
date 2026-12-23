"""The player's APC hull, by hand, on the approved sheet references/concepts/scafo_apc/scafo_apc-c01.png: a high box
hull with vertical sides over the tracks, a steep glacis with a trim vane panel over a short rounded nose, the rear
plate nearly upright with a big ramp, its door off to the left and a jerrycan each side, dark side skirts, curved
fenders front and back, two engine grilles and the driver's round hatch with its ring of periscopes ahead of the
turret, the roof hatches behind it, and the one-man turret OFF TO THE LEFT, a regular octagon in plan with every face
leaning in, its cupola on the outer side, the green stripe along its roof and the rear deck.

Redone on 2026-12-23 at the sheet's proportions (the coordinator's choice B, after the first version of 2026-12-19
squeezed it to the catalogue's 2.9 m): 6.32 m from the front fenders' tip to the back ones', 3.56 m over the skirts'
lips. The side and top views measured at 78.8 px a metre (the overall 6.32 m; the sheet's own bar draws it 8 m: the
bar is wrong), the ground at 671 px, the tracks' middle at x 668 px; the widths from the front and back views, drawn
at their own scale (75.6 px a metre, from the roof's 2.49 m). The game's collision keeps config's [tank] footprint
(the coordinator, 2026-12-23: the director decides it per hull after playing). The turret: the end views put its
middle 0.6 m left of the hull's, the top view 0.2 m; it keeps the approved relation of 2026-12-19, its outer side
about 0.25 m in from the hull's side: its middle 0.50 m left.

Frame: Blender's, front -Y, x the game's left, metres, the origin on the ground under the tracks' middle.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/scafo_apc.py -- export [<path .glb>]"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, ROOT
import mimetica

m = Model('APC_V3')
W, LIP = 1.73, 1.78                         # the hull's half width over its vertical sides; over the skirts' lips
WL = 1.10                                   # the lower hull's half width, between the tracks
ROOF, BODY = 2.49, 1.33                     # the roof; the upper hull's foot over the skirts
GLF, GLT = (-3.02, 1.35), (-2.20, ROOF)     # the glacis' foot and top (y, z)
GL = math.degrees(math.atan2(GLT[1] - GLF[1], GLT[0] - GLF[0]))     # its slope from the horizontal (54 degrees)
NG = (0.0, -math.sin(math.radians(GL)), math.cos(math.radians(GL)))    # its outward normal
SK = (-2.62, 2.67)                          # the skirts' ends


def on_glacis(z, out=0.0):
    """The point on the glacis' middle line at height `z`, `out` metres off its face."""
    y = GLF[0] + (z - GLF[1]) / math.tan(math.radians(GL))
    return (NG[0] * out, y + NG[1] * out, z + NG[2] * out)


def glacis_quad(name, x0, x1, z0, z1, d0, d1, key):
    """A plate lying on the glacis between `x0`..`x1` and heights `z0`..`z1`, `d0` to `d1` metres off its face."""
    return m.solid(name, [(x, p[1], p[2]) for x in (x0, x1) for z in (z0, z1) for d in (d0, d1)
                          for p in [on_glacis(z, d)]], key)


def rear_y(z):
    """The rear plate's y at height `z`: nearly upright, 2.97 at the roof, 2.92 at the body's foot, 2.88 at 0.6 m."""
    return 2.92 + (z - 1.38) * 0.05 / 1.11 if z >= 1.38 else 2.88 + (z - 0.60) * 0.04 / 0.78


def bent(name, pts, x0, x1, key, t=0.05):
    """A bent plate across `x0`..`x1` along the (y, z) polyline `pts`, `t` thick: a piece per segment."""
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        dy, dz = b[0] - a[0], b[1] - a[1]
        n = math.hypot(dy, dz)
        oy, oz = -dz / n * t, dy / n * t
        m.solid('%s%d' % (name, i), [(x, y + e * oy, z + e * oz) for x in (x0, x1) for y, z in (a, b) for e in (0, 1)], key)


# ---- HULL ------------------------------------------------------------------------------------------------------
C = 0.07                                    # the roof's edges chamfered
# the glacis' edge on the very line the plates on it lie on (on_glacis), or light shows between them from the side
m.solid('HULL_upper', [(W, SK[0], BODY), (W, GLF[0], GLF[1]), (W, on_glacis(ROOF - C)[1], ROOF - C),
                       (W - C, GLT[0] + 0.05, ROOF),
                       (W - C, rear_y(ROOF) - 0.01, ROOF), (W, rear_y(ROOF - C), ROOF - C), (W, rear_y(BODY), BODY)],
        'paint', mirror=True)
# the lower hull between the tracks: the rounded nose under the glacis, the belly, the rear under the ramp
m.solid('HULL_lower', [(WL, GLF[0], GLF[1]), (WL, -3.04, 1.05), (WL, -2.96, 0.80), (WL, -2.78, 0.58), (WL, 2.70, 0.52),
                       (WL, 2.86, 0.62), (WL, rear_y(BODY), BODY)], 'paint', mirror=True)
for s, sx in (('L', 1), ('R', -1)):
    X = lambda a, b: tuple(sorted((sx * a, sx * b)))
    # the dark side skirt over the track's top run, its light top rail, the bolts along it
    m.box('HULL_skirt.' + s, *X(W - 0.01, LIP), SK[0], SK[1], 0.99, BODY - 0.04, 'paint2')
    m.box('HULL_rail.' + s, *X(W - 0.01, LIP + 0.01), SK[0], SK[1], BODY - 0.05, BODY + 0.01, 'paint')
    for i in range(9):
        y = SK[0] + 0.25 + i * (SK[1] - SK[0] - 0.50) / 8
        m.box('HULL_sbolt%d.%s' % (i, s), *X(LIP, LIP + 0.02), y - 0.025, y + 0.025, BODY - 0.04, BODY - 0.01, 'gunmetal')
    # the curved fenders at the skirts' ends, down to the front and the back
    bent('HULL_fender_f.' + s, [(SK[0], BODY - 0.01), (-2.86, 1.27), (-3.02, 1.15), (-3.08, 0.96)], sx * (W - 0.40),
         sx * LIP, 'paint')
    bent('HULL_fender_r.' + s, [(SK[1], BODY - 0.01), (2.96, 1.24), (3.16, 1.08), (3.24, 0.88)], sx * (W - 0.40),
         sx * LIP, 'paint')
    # the headlight boxes on the glacis' top corners, a lamp and a blackout light in each
    g = on_glacis(2.25)
    # its foot carried down onto the glacis, so no light shows under its front from the side
    m.solid('HULL_lightbox.' + s, [(sx * x, g[1] + dy, z) for x in (1.13, 1.64) for dy, z in
                                   ((-0.22, 2.09), (0.08, 2.09), (-0.10, 2.40), (0.16, 2.40))] +
            [(sx * x, on_glacis(1.98)[1] + 0.02, 1.98) for x in (1.13, 1.64)], 'paint2')
    for k, (x, key) in enumerate(((1.51, 'white'), (1.27, 'glass'))):
        m.cyl('HULL_lamp%d.%s' % (k, s), (sx * x, g[1] - 0.20, 2.25), 0.085, 0.06, key, axis='Y', sides=10)
        m.cyl('HULL_lrim%d.%s' % (k, s), (sx * x, g[1] - 0.17, 2.25), 0.11, 0.05, 'gunmetal', axis='Y', sides=10)
    # the tow hooks on the nose
    m.box('HULL_hook.' + s, *X(0.64, 0.82), -3.10, -2.96, 0.72, 0.97, 'gunmetal')
    # a jerrycan each side of the ramp on the rear plate, its cross; the round tail light and the slot beside it
    m.box('HULL_can.' + s, *X(1.13, 1.62), rear_y(1.99) - 0.02, rear_y(1.99) + 0.14, 1.44, 1.99, 'paint2')
    m.box('HULL_canlid.' + s, *X(1.30, 1.50), rear_y(2.02), rear_y(2.02) + 0.10, 1.99, 2.05, 'paint2')
    for k, (z0, z1) in enumerate(((1.50, 1.93), (1.93, 1.50))):
        m.solid('HULL_canx%d.%s' % (k, s), [(sx * x, rear_y(1.99) + 0.14 + d, z) for (x, z) in ((1.18, z0), (1.57, z1))
                                           for d in (0.0, 0.02) for dz in (-0.025, 0.025) for z in [z + dz]], 'gunmetal')
    m.cyl('HULL_tail.' + s, (sx * 1.50, rear_y(2.17) + 0.03, 2.17), 0.09, 0.06, 'red', axis='Y', sides=10)
    m.box('HULL_slot.' + s, *X(1.17, 1.33), rear_y(2.18), rear_y(2.18) + 0.04, 2.15, 2.21, 'gunmetal')
    # the lifting eyes on the roof's four corners
    for y in (-2.02, 2.80):
        m.box('HULL_eye%d.%s' % (y > 0, s), *X(1.48, 1.60), y - 0.06, y + 0.06, ROOF - 0.02, ROOF + 0.16, 'gunmetal')
# the trim vane: a big panel lying on the glacis, 2.16 m wide, its bar and handles
glacis_quad('HULL_vane', -1.08, 1.08, 1.32, 2.20, 0.0, 0.06, 'paint2')
glacis_quad('HULL_vanebar', -0.55, 0.55, 2.10, 2.16, 0.06, 0.12, 'gunmetal')
for k, x in enumerate((-0.62, -0.22, 0.42)):
    glacis_quad('HULL_vgrip%d' % k, x - 0.04, x + 0.04, 1.62, 1.80, 0.06, 0.10, 'gunmetal')
glacis_quad('HULL_vplate', 0.10, 0.36, 1.78, 2.00, 0.06, 0.09, 'paint')
# the ramp on the rear plate, the door in it off to the left, its vision block, handle and hinges
m.solid('HULL_ramp', [(1.04, rear_y(z) + d, z) for z in (2.41, 1.38, 0.57) for d in (-0.02, 0.06)], 'paint', mirror=True)
m.solid('HULL_door', [(x, rear_y(z) + d, z) for x in (0.71, -0.24) for z in (2.18, 1.38, 0.86) for d in (0.06, 0.12)],
        'paint2')
m.box('HULL_doorvis', 0.10, 0.46, rear_y(2.02) + 0.12, rear_y(2.02) + 0.16, 1.96, 2.08, 'gunmetal')
m.box('HULL_doorhandle', 0.56, 0.60, rear_y(1.6) + 0.12, rear_y(1.6) + 0.17, 1.46, 1.70, 'gunmetal')
for k, z in enumerate((1.90, 1.08)):
    m.box('HULL_dhinge%d' % k, -0.36, -0.18, rear_y(z) + 0.10, rear_y(z) + 0.16, z - 0.06, z + 0.06, 'gunmetal')
for k, x in enumerate((-0.86, 0.86)):
    m.box('HULL_rhinge%d' % k, x - 0.06, x + 0.06, rear_y(2.30) + 0.04, rear_y(2.30) + 0.10, 2.22, 2.40, 'gunmetal')
# the engine grilles at the front right: slats along in the outer one with its fan, across in the inner one
m.box('HULL_grille0', -1.44, -0.66, -1.69, -0.76, ROOF - 0.02, ROOF + 0.02, 'gunmetal')
for k in range(5):
    x = -1.38 + k * 0.155
    m.box('HULL_gslat%d' % k, x, x + 0.07, -1.46, -0.80, ROOF + 0.02, ROOF + 0.05, 'paint2')
m.cyl('HULL_fan', (-1.30, -1.58, ROOF + 0.04), 0.12, 0.06, 'paint2', sides=10)
m.box('HULL_grille1', -0.51, 0.30, -1.69, -0.77, ROOF - 0.02, ROOF + 0.02, 'gunmetal')
for k in range(6):
    y = -1.64 + k * 0.15
    m.box('HULL_islat%d' % k, -0.47, 0.26, y, y + 0.07, ROOF + 0.02, ROOF + 0.05, 'paint2')
m.box('HULL_box', -1.30, -1.09, -0.91, -0.55, ROOF - 0.02, ROOF + 0.14, 'paint2')
m.box('HULL_boxlid', -1.32, -1.07, -0.93, -0.53, ROOF + 0.14, ROOF + 0.17, 'paint')
# the driver's round hatch at the front left with its ring of six periscopes and its hinge
DH = (0.87, -1.20)
m.cyl('HULL_dring', (DH[0], DH[1], ROOF + 0.05), 0.42, 0.10, 'paint2', sides=14)
m.cyl('HULL_dhatch', (DH[0], DH[1], ROOF + 0.115), 0.30, 0.03, 'paint', sides=12)
m.box('HULL_dhinge', DH[0] - 0.40, DH[0] - 0.30, DH[1] - 0.20, DH[1] + 0.20, ROOF + 0.08, ROOF + 0.16, 'gunmetal')
for i in range(6):
    a = math.radians(30 + 60 * i)
    m.slab('HULL_scope%d' % i, (DH[0] + 0.42 * math.cos(a), DH[1] + 0.42 * math.sin(a), ROOF + 0.12), (0.18, 0.09, 0.12),
           'glass', rz=math.degrees(a) + 90)
# the roof hatches behind the turret: the small one at the right, the cargo hatch in two leaves, the last at the back,
# their hinges
m.box('HULL_hatch_r', -1.35, -0.91, 0.43, 1.23, ROOF - 0.02, ROOF + 0.04, 'paint2')
m.box('HULL_cargo.L', 0.02, 0.85, 1.34, 2.29, ROOF - 0.02, ROOF + 0.04, 'paint2')
m.box('HULL_cargo.R', -0.83, -0.02, 1.34, 2.29, ROOF - 0.02, ROOF + 0.04, 'paint2')
for k, (x, y) in enumerate(((0.40, 1.34), (-0.40, 1.34), (0.40, 2.29), (-0.40, 2.29), (0.88, 1.60), (0.88, 2.05),
                            (-0.86, 1.60), (-0.86, 2.05))):
    m.box('HULL_chinge%d' % k, x - 0.05, x + 0.05, y - 0.05, y + 0.05, ROOF + 0.02, ROOF + 0.08, 'gunmetal')
m.box('HULL_hatch_b', -0.64, 0.61, 2.42, 2.84, ROOF - 0.02, ROOF + 0.04, 'paint2')

# ---- TURRET, off to the left: in plan a REGULAR octagon, as wide as it is long (the top view; the director,
# 2026-12-19: «guardala dall'alto, non è un esagono schiacciato»), 1.90 m across the flats at its floor, a flat face to
# the front, the back and each side and four equal faces at 45 degrees; every face leaning in to 1.44 m at the roof,
# the front one most (the side view). Its centre 0.50 m left of the middle and 0.27 m behind; the floor on a dark ring
# collar 0.12 m over the roof --------
CX, CY = 0.50, 0.27
Z0, ZR = 2.61, 3.21
T8 = math.tan(math.radians(22.5))


def octagon(cx, cy, a, z):
    """The corners of a regular octagon `a` from its centre to each flat, flats to the front, back and sides."""
    return [(cx + sx * u, cy + sy * v, z) for u, v in ((a, a * T8), (a * T8, a)) for sx in (1, -1) for sy in (1, -1)]


m.solid('TURRET_body', octagon(CX, CY, 0.95, Z0) + octagon(CX, CY + 0.06, 0.72, ZR), 'paint')
m.cyl('TURRET_cupola', (CX + 0.24, CY + 0.27, ZR + 0.07), 0.30, 0.14, 'paint2', sides=12)
m.cyl('TURRET_cupslits', (CX + 0.24, CY + 0.27, ZR + 0.10), 0.305, 0.05, 'gunmetal', sides=12)
m.cyl('TURRET_cuphatch', (CX + 0.24, CY + 0.27, ZR + 0.155), 0.22, 0.03, 'paint', sides=12)
for k, dx in enumerate((-0.10, 0.10)):
    m.box('TURRET_cuphandle%d' % k, CX + 0.24 + dx - 0.02, CX + 0.24 + dx + 0.02, CY + 0.17, CY + 0.37, ZR + 0.17,
          ZR + 0.21, 'gunmetal')
for i, (dx, dy, r) in enumerate(((-0.49, -0.18, 0.12), (-0.38, 0.45, 0.11), (0.38, -0.29, 0.10))):
    m.cyl('TURRET_vent%d' % i, (CX + dx, CY + dy, ZR + 0.04), r, 0.08, 'paint2', sides=8)
for k, (dx, dy) in enumerate(((0.55, -0.40), (-0.55, -0.40), (0.55, 0.62), (-0.55, 0.62))):   # its lifting eyes
    m.box('TURRET_eye%d' % k, CX + dx - 0.05, CX + dx + 0.05, CY + dy - 0.05, CY + dy + 0.05, ZR - 0.02, ZR + 0.08,
          'gunmetal')
# the green stripe along the turret's roof and on down the rear deck to the back
m.box('TURRET_stripe', CX - 0.20, CX + 0.20, CY - 0.62, CY + 0.76, ZR - 0.005, ZR + 0.012, 'verde')
m.box('HULL_stripe', CX - 0.20, CX + 0.20, 1.30, 2.96, ROOF + 0.043, ROOF + 0.055, 'verde')
m.cyl('HULL_collar', (CX, CY, (ROOF + Z0) / 2), 0.82, Z0 - ROOF, 'gunmetal', sides=16)

# the common spots of ours (mimetica.py) on the painted plates: the director approved them on our five, the same
# on the player's hulls (the coordinator, 2026-12-23)
# no spots where no one looks (the belly, the turret's underside, the skirts' and guards' inner faces), and six
# corners a spot: the hull keeps the vehicles' 5000 triangles with its wheels
hidden = lambda c, n: n.z < -0.3 or (abs(n.x) > 0.7 and n.x * c.x < 0 and abs(c.x) > 1.0)
for i, o in enumerate([o for o in m.objs if o.type == 'MESH' and o.data.materials and o.data.materials[0].name == 'VC.paint']):
    mimetica.dipingi(o, seed=21 + i, hidden=hidden, corners=6)

print('APC_V3', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    a = sys.argv[sys.argv.index('export') + 1:]
    export(m, a[0] if a else os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'scafo_apc.glb'))
