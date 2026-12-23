"""Our tank destroyer, by hand, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the Rats'
rover its sample): traced point by point on the director's construction sheet
references/concepts/alleato_cacciacarri/alleato_cacciacarri-c01.png (catalogo.toml alleato_cacciacarri, step m109); the
first version (2026-12-21) summed it up in boxes. Second round the same day, on the coordinator's notes: the gun's mount
as the sheet draws it, the running gear at the sheet's size, the fittings, the common spots.

Measured on the sheet against its 0-6 m bar (68.33 px a metre), the side view for the profile, the top, front and back
views for the widths (ricalco/alleato_cacciacarri.toml places the views): 6.48 m from the fenders' front lip to the back
one, brought to the catalogue's 6.6 m along (SL = 1.02, as the first version and the recipe's running gear); heights
and widths as drawn (the procedure takes the widths from the front view), 3.36 m over the fenders where the catalogue
said 3.0 (the first version squeezed it to that). The game sees the destroyer as a circle of units.toml's radius_m
2.5 m, so the width changes nothing in its moves, passages or bridges.
- the low casemate: its sides leaning in from the fenders to the roof, the glacis in one plate from the nose to the
  roof; on it the bolted frame, wider than tall with its corners cut, flush on the plate; the driver's visor on the
  left; the cupola on the right of the roof with its periscopes and handles, the hatch on the left with its hinges, the
  periscope, the lifting hooks; the hatch in the casemate's back wall; the tow cables along the sides;
- the nose between the fenders, its lamps and tow hooks; the fenders with their lips; the engine deck behind the
  casemate, lower, its sides sloping to the fenders, its slatted grilles (along at the front, across at the back) and
  its hatch, the two boxes on each fender, the back plate leaning back with its slatted grilles; the lower hull between
  the tracks; two return rollers a side;
- the gun's mount: the grey wedge block coming out of the frame, its back deep in the hull so it never opens a gap
  when it turns; the gun born from it in a collar and a thick sleeve, then the long barrel and the muzzle brake with
  its two windows (drawn a little thicker than the sheet's, rule L2).
Olive `paint` with the common spots (mimetica.py), darker olive `paint2`, the block `steel`, the fittings `gunmetal`.
The running gear (five big road wheels, the toothed sprocket, the idler, round with set-back discs and bolts) is the
recipe's kit 3 (ricette/alleato_cacciacarri.toml [rodiggio]): its numbers checked on the side view, the tracks' place
and width on the front view.

The gun's mount is the TURRET: the wedge block, turning on its own middle within the frame (units.toml gun_arc_deg).
The GUN turns on the trunnions just behind the block's face, so its collar and sleeve stay in the block at every
elevation.

Out: tools/asset-pipeline/modelli/mano/alleato_cacciacarri.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame
(front -Y, x the vehicle's left, metres, the origin on the ground under the middle of the tracks); costruisci.py with
ricette/alleato_cacciacarri.toml cuts the parts, lays the running gear and writes assets/models/alleato_cacciacarri.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_cacciacarri.py -- export [<path .glb>]"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, ROOT
import mimetica

m = Model('ALLEATO_CACCIACARRI')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'alleato_cacciacarri.glb')
SL = 1.02                      # the sheet's metres to the catalogue's, along
MID = 3.06                     # the middle of the tracks, sheet metres behind the bar's 0
WL = 0.96                      # the lower hull's half width, between the tracks
FX0, FX1 = 0.99, 1.68          # the fenders, inner and outer edge
GUARD, FT = 1.21, 1.32         # the fenders' underside and top
WIDE, NARROW = 1.57, 1.08      # the casemate's half width at its foot and at its roof
G0, ROOF_F, ROOF_R, BACK = 0.72, 1.93, 3.75, 3.91    # the glacis' foot, the roof's front and back, the back wall's foot
ROOF, BACK_Z, DECK = 2.28, 1.78, 1.75
SEAM = 1.35                    # where the glacis plate meets the casemate's sides
TRUN = (0.74, 1.82)            # the trunnions: along, up, just behind the block's face (the recipe's orecchioni)
TRACK_X = 1.34                 # the tracks' middle (the recipe's cingolo_x)


def P(x, s, z):
    """A point `s` sheet metres behind the bar's 0, `x` left, `z` up, in the model's metres (Blender's frame)."""
    return (x, (s - MID) * SL, z)


def solid(name, pts, key, mirror=False):
    return m.solid(name, [P(*p) for p in pts], key, mirror=mirror)


def box(name, x0, x1, s0, s1, z0, z1, key):
    return solid(name, [(x, s, z) for x in (x0, x1) for s in (s0, s1) for z in (z0, z1)], key)


def both(name, x0, x1, s0, s1, z0, z1, key):
    for t, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, t), *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, key)


def cyl(name, x, s, z, r, depth, key, axis='Z', sides=10):
    return m.cyl(name, P(x, s, z), r, depth * (SL if axis == 'Y' else 1.0), key, axis=axis, sides=sides)


def glacis(s):
    """The glacis' height at `s`: from its foot on the fenders to the roof's front."""
    return 1.36 + (s - G0) / (ROOF_F - G0) * (ROOF - 1.36)


def glacis_at(z):
    """Where along the glacis reaches height `z`."""
    return G0 + (z - 1.36) / (ROOF - 1.36) * (ROOF_F - G0)


def on_glacis(name, quad, d0, d1, key):
    """A plate on the glacis: the (x, z) points of `quad` standing `d0` to `d1` metres off it."""
    return solid(name, [(x, glacis_at(z) - d, z) for x, z in quad for d in (d0, d1)], key)


def back_at(z):
    """Where along the casemate's back wall reaches height `z` (it leans from the roof back to its foot)."""
    return ROOF_R + (ROOF - z) / (ROOF - BACK_Z) * (BACK - ROOF_R)


def side_at(z):
    """The casemate's half width at height `z`, its sides leaning in from the foot to the roof."""
    return WIDE - (WIDE - NARROW) * (z - FT) / (ROOF - FT)


def hook(name, x, s, z, along=True):
    """A lifting hook: a small arch of round bar, its legs `along` the hull or across it."""
    w, h, t = 0.07, 0.09, 0.025
    for k, d in enumerate((-w, w)):
        dx, ds = (0.0, d) if along else (d, 0.0)
        box('%s_leg%d' % (name, k), x + dx - t, x + dx + t, s + ds - t, s + ds + t, z, z + h, 'gunmetal')
    if along:
        box(name + '_top', x - t, x + t, s - w - t, s + w + t, z + h - 2 * t, z + h, 'gunmetal')
    else:
        box(name + '_top', x - w - t, x + w + t, s - t, s + t, z + h - 2 * t, z + h, 'gunmetal')


# ---- HULL: the lower hull, the nose, the fenders and their boxes, the engine deck --------------------------------------
solid('HULL_lower', [(WL, s, z) for s, z in ((0.02, 1.00), (0.30, 0.42), (5.80, 0.42), (6.10, 0.90), (6.10, GUARD),
                                              (0.02, GUARD))], 'paint2', mirror=True)
solid('HULL_nose', [(x, s, z) for x in (FX0, -FX0) for s, z in ((0.0, 1.00), (0.0, FT), (G0 + 0.05, FT), (0.30, 1.00))],
      'paint')
for t, sx in (('L', 1), ('R', -1)):
    solid('HULL_fender.%s' % t, [(sx * x, s, z) for x in (FX0, FX1) for s, z in ((-0.20, 1.00), (-0.20, 1.05), (0.09, GUARD),
                                                                                (0.09, FT), (5.75, GUARD), (5.75, FT),
                                                                                (6.28, 1.00), (6.28, 1.05))], 'paint2')
    for i, (s0, s1) in enumerate(((4.12, 4.87), (4.95, 5.71))):
        box('HULL_box%d.%s' % (i, t), *sorted((sx * 1.13, sx * 1.57)), s0, s1, FT, 1.65, 'paint')
        box('HULL_lid%d.%s' % (i, t), *sorted((sx * 1.12, sx * 1.58)), s0 + 0.03, s1 - 0.03, 1.63, 1.67, 'paint2')
        for k, sh in enumerate((s0 + 0.15, s1 - 0.15)):   # the lid's hinges on the outer edge, the latch on the inner
            box('HULL_hinge%d%d.%s' % (i, k, t), *sorted((sx * 1.55, sx * 1.60)), sh - 0.05, sh + 0.05, 1.60, 1.68, 'gunmetal')
        box('HULL_latch%d.%s' % (i, t), *sorted((sx * 1.10, sx * 1.14)), (s0 + s1) / 2 - 0.04, (s0 + s1) / 2 + 0.04,
            1.52, 1.64, 'gunmetal')
    # the tow cable along the casemate's side
    z = 1.46
    solid('HULL_cable.%s' % t, [(sx * (side_at(z) + d), s, z + e) for s in (1.65, 3.85) for d in (0.0, 0.06)
                                for e in (-0.03, 0.03)], 'gunmetal')
    # the engine deck's grilles: at the front slats along, at the back slats across
    box('HULL_grille.%s' % t, *sorted((sx * 0.60, sx * 0.97)), 4.11, 5.10, DECK - 0.01, DECK + 0.02, 'gunmetal')
    for k in range(4):
        x = 0.64 + k * 0.09
        box('HULL_gslat%d.%s' % (k, t), *sorted((sx * x, sx * (x + 0.04))), 4.14, 5.07, DECK + 0.02, DECK + 0.05, 'paint2')
    box('HULL_vent.%s' % t, *sorted((sx * 0.06, sx * 0.88)), 5.21, 5.76, DECK - 0.01, DECK + 0.02, 'gunmetal')
    for k in range(6):
        s = 5.25 + k * 0.085
        box('HULL_slat%d.%s' % (k, t), *sorted((sx * 0.09, sx * 0.85)), s, s + 0.04, DECK + 0.02, DECK + 0.05, 'paint2')
    # the back plate's grilles, slats across
    box('HULL_rgrille.%s' % t, *sorted((sx * 0.10, sx * 0.85)), 6.00, 6.04, 1.36, 1.64, 'gunmetal')
    for k in range(4):
        z = 1.39 + k * 0.065
        box('HULL_rslat%d.%s' % (k, t), *sorted((sx * 0.12, sx * 0.83)), 6.04, 6.07, z, z + 0.03, 'paint2')
    # the nose: a lamp in its guard on each side, a tow hook under it
    cyl('HULL_lamp.%s' % t, sx * 0.80, 0.08, FT + 0.09, 0.08, 0.12, 'gunmetal', axis='Y', sides=10)
    cyl('HULL_lens.%s' % t, sx * 0.80, 0.015, FT + 0.09, 0.06, 0.02, 'steel', axis='Y', sides=10)
    box('HULL_guard.%s' % t, *sorted((sx * 0.70, sx * 0.90)), -0.02, 0.00, FT + 0.19, FT + 0.21, 'gunmetal')
    for k, dx in enumerate((-0.10, 0.10)):
        box('HULL_gpost%d.%s' % (k, t), *sorted((sx * (0.80 + dx - 0.01), sx * (0.80 + dx + 0.01))), -0.02, 0.08,
            FT, FT + 0.21, 'gunmetal')
    box('HULL_towf.%s' % t, *sorted((sx * 0.66, sx * 0.78)), -0.06, 0.06, 1.04, 1.12, 'gunmetal')
    box('HULL_towr.%s' % t, *sorted((sx * 0.66, sx * 0.78)), 6.08, 6.20, 0.98, 1.06, 'gunmetal')
    # two return rollers a side, on the hull, under the track's top run
    for k, s in enumerate((1.66, 4.41)):
        cyl('HULL_roller%d.%s' % (k, t), sx * TRACK_X, s, 0.93, 0.12, 0.22, 'rubber', axis='X', sides=10)
        cyl('HULL_rhub%d.%s' % (k, t), sx * TRACK_X, s, 0.93, 0.06, 0.26, 'paint', axis='X', sides=8)
solid('HULL_deck', [(x, s, z) for x, s, z in ((1.40, BACK, FT), (1.00, BACK, DECK), (1.00, 5.75, DECK), (1.00, 6.05, 1.26),
                                             (1.20, 6.05, FT), (1.40, 5.75, FT))], 'paint', mirror=True)
box('HULL_hatch', -0.42, 0.42, 4.13, 5.08, DECK - 0.01, DECK + 0.04, 'paint2')
for k, x in enumerate((-0.25, 0.25)):
    box('HULL_hhandle%d' % k, x - 0.06, x + 0.06, 4.20, 4.24, DECK + 0.04, DECK + 0.08, 'gunmetal')

# ---- HULL: the casemate, the glacis in one plate, the bolted frame on it ------------------------------------------------
hs = glacis(SEAM)
solid('HULL_casemate', [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                        ((WIDE, SEAM, FT), (side_at(hs), SEAM, hs), (NARROW, ROOF_F, ROOF), (NARROW, ROOF_R, ROOF),
                         (side_at(BACK_Z), BACK, BACK_Z), (WIDE, BACK, FT))], 'paint')
solid('HULL_glacis', [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                      ((WIDE, G0, FT), (WIDE, G0, 1.36), (side_at(hs), SEAM, hs), (WIDE, SEAM, FT))], 'paint')
# the frame: wider than tall, its corners cut, a band of plate standing off the glacis, bolted
OUTER = [(0.38, 2.22), (0.56, 2.08), (0.56, 1.54), (0.38, 1.42), (-0.38, 1.42), (-0.56, 1.54), (-0.56, 2.08), (-0.38, 2.22)]
CX, CZ = 0.0, TRUN[1]
INNER = [(CX + (x - CX) * 0.84, CZ + (z - CZ) * 0.78) for x, z in OUTER]
for i in range(8):
    j = (i + 1) % 8
    on_glacis('HULL_frame%d' % i, [OUTER[i], OUTER[j], INNER[j], INNER[i]], 0.0, 0.05, 'paint2')
    for k, f in enumerate((0.3, 0.7)):
        bx = (OUTER[i][0] + INNER[i][0]) / 2 * (1 - f) + (OUTER[j][0] + INNER[j][0]) / 2 * f
        bz = (OUTER[i][1] + INNER[i][1]) / 2 * (1 - f) + (OUTER[j][1] + INNER[j][1]) / 2 * f
        on_glacis('HULL_bolt%d%d' % (i, k), [(bx - 0.025, bz - 0.025), (bx + 0.025, bz - 0.025), (bx + 0.025, bz + 0.025),
                                             (bx - 0.025, bz + 0.025)], 0.04, 0.08, 'steel')
# the driver's visor on the left of the frame, its slit; a grab handle on the right
on_glacis('HULL_visor', [(0.66, 1.52), (1.04, 1.52), (1.04, 1.84), (0.66, 1.84)], 0.0, 0.06, 'paint2')
on_glacis('HULL_slit', [(0.72, 1.66), (0.98, 1.66), (0.98, 1.71), (0.72, 1.71)], 0.06, 0.08, 'gunmetal')
for k, z in enumerate((1.70, 1.92)):
    on_glacis('HULL_grab%d' % k, [(-0.92, z), (-0.88, z), (-0.88, z + 0.04), (-0.92, z + 0.04)], 0.0, 0.07, 'gunmetal')
on_glacis('HULL_grabbar', [(-0.92, 1.70), (-0.88, 1.70), (-0.88, 1.96), (-0.92, 1.96)], 0.05, 0.08, 'gunmetal')
# the roof: the cupola on the right with its periscopes and handles, the hatch on the left with its hinges, the small
# round hatch, the periscope, the lifting hooks at the corners
cyl('HULL_cupola', -0.46, 3.18, ROOF + 0.09, 0.42, 0.18, 'paint2', sides=8)
cyl('HULL_cuplid', -0.46, 3.18, ROOF + 0.20, 0.30, 0.05, 'paint', sides=8)
for k, (dx, ds) in enumerate(((0.0, -0.36), (0.31, -0.18), (-0.31, -0.18))):
    box('HULL_cscope%d' % k, -0.46 + dx - 0.07, -0.46 + dx + 0.07, 3.18 + ds - 0.04, 3.18 + ds + 0.04,
        ROOF + 0.12, ROOF + 0.22, 'gunmetal')
for k, dx in enumerate((-0.14, 0.14)):
    box('HULL_chandle%d' % k, -0.46 + dx - 0.02, -0.46 + dx + 0.02, 3.08, 3.28, ROOF + 0.225, ROOF + 0.26, 'steel')
cyl('HULL_hatch2', 0.50, 3.17, ROOF + 0.02, 0.33, 0.05, 'paint2', sides=8)
for k, dx in enumerate((-0.15, 0.15)):
    box('HULL_h2hinge%d' % k, 0.50 + dx - 0.06, 0.50 + dx + 0.06, 3.44, 3.54, ROOF, ROOF + 0.08, 'gunmetal')
box('HULL_h2handle', 0.40, 0.60, 2.92, 2.96, ROOF + 0.045, ROOF + 0.09, 'steel')
cyl('HULL_hatch3', 0.44, 2.41, ROOF + 0.02, 0.16, 0.05, 'paint2', sides=8)
box('HULL_periscope', -0.85, -0.60, 2.28, 2.48, ROOF, ROOF + 0.14, 'gunmetal')
box('HULL_pglass', -0.82, -0.63, 2.265, 2.28, ROOF + 0.05, ROOF + 0.11, 'steel')
for k, (x, s) in enumerate(((0.95, 2.02), (-0.95, 2.02), (0.95, 3.62), (-0.95, 3.62))):
    hook('HULL_hook%d' % k, x, s, ROOF, along=True)
# the hatch in the casemate's back wall, its hinges at the top
solid('HULL_rhatch', [(x, back_at(z) + d, z) for x in (-0.34, 0.34) for z in (1.86, 2.18) for d in (0.0, 0.04)], 'paint2')
for k, x in enumerate((-0.20, 0.20)):
    solid('HULL_rhinge%d' % k, [(xx, back_at(z) + d, z) for xx in (x - 0.05, x + 0.05) for z in (2.12, 2.20)
                                for d in (0.03, 0.08)], 'gunmetal')
solid('HULL_rhandle', [(x, back_at(z) + d, z) for x in (-0.10, 0.10) for z in (1.92, 1.96) for d in (0.04, 0.09)], 'steel')

# ---- TURRET: the grey wedge block coming out of the frame; its back runs deep into the hull ------------------------------
solid('TURRET_block', [(sx * x, s, z) for sx in (1, -1) for x, s, z in
                       ((0.22, 0.66, 1.60), (0.22, 0.66, 2.04), (0.34, 0.80, 1.50), (0.34, 0.80, 2.14),
                        (0.34, 1.22, 2.14), (0.34, 1.90, 1.50))], 'steel')   # its top meets the glacis by s 1.4

# ---- GUN: the collar in the block's face, the thick sleeve, the long barrel, the brake with its two windows -------------
Y = lambda s: (s - MID) * SL
m.lathe('GUN_collar', [(Y(0.56), 0.18), (Y(0.58), 0.23), (Y(0.76), 0.23), (Y(0.80), 0.19)], 'steel', centre=(0.0, TRUN[1]))
m.lathe('GUN_tube', [(Y(-2.25), 0.095), (Y(-0.04), 0.105), (Y(-0.04), 0.165), (Y(0.35), 0.175), (Y(1.05), 0.175)],
        'gunmetal', centre=(0.0, TRUN[1]))
BR0, BR1, TIP = -2.24, -2.47, -2.55          # the brake's back ring, its front ring, the muzzle
cyl('GUN_brakeb', 0.0, (BR0 - 0.08 + BR0) / 2, TRUN[1], 0.17, 0.08, 'gunmetal', axis='Y', sides=12)
cyl('GUN_brakef', 0.0, (BR1 + TIP) / 2, TRUN[1], 0.17, TIP - BR1 if TIP > BR1 else BR1 - TIP, 'gunmetal', axis='Y', sides=12)
for k, sz in enumerate((1, -1)):           # the top and bottom bars between the rings; the windows on the sides
    box('GUN_bbar%d' % k, -0.12, 0.12, BR1, BR0 - 0.08, TRUN[1] + sz * 0.10, TRUN[1] + sz * 0.17, 'gunmetal')
cyl('GUN_core', 0.0, (BR1 + BR0 - 0.08) / 2, TRUN[1], 0.085, (BR0 - 0.08) - BR1, 'rubber', axis='Y', sides=10)
cyl('GUN_bore', 0.0, TIP - 0.005, TRUN[1], 0.07, 0.01, 'rubber', axis='Y', sides=10)

# the common spots of ours (mimetica.py) on the painted plates
for i, o in enumerate([o for o in m.objs if o.type == 'MESH' and o.data.materials and o.data.materials[0].name == 'VC.paint']):
    mimetica.dipingi(o, seed=11 + i)

print('ALLEATO_CACCIACARRI', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
if 'export' in sys.argv:
    a = sys.argv[sys.argv.index('export') + 1:]
    export(m, a[0] if a else OUT)
