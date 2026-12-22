"""The Merchants' shop trailer, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the Rats'
rover its sample): traced point by point on the Studio's construction sheet
references/concepts/mercanti_autotreno/mercanti_autotreno-c01.png; no Meshy. The first version (mercanti_autotreno.py's
rimorchio) summed it up in boxes.

Measured on the sheet against its 0-14 m bar (48 px a metre), the side view for the profile, the rear view for the
widths (ricalco/mercanti_rimorchio.toml places the views):
- the box 6.2 m long (LEN, as before), 2.78 m wide, from 1.35 m to 2.9 m on a steel rail 1.18-1.35 m standing out
  past it, grey posts at its corners; the axles 0.85 and 4.80 m behind its front and the drawbar 1.7 m from the front
  axle to its eye, as caravan.rs (BAR_M, FRONT_M, REAR_M) keeps them; the tyres 0.52 m in radius;
- the awning a gable roof of purple and white stripes across, its ridge at 3.9 m, its eaves 3.3 m wide at 3.3 m, a
  scalloped valance hanging to 2.95 m all round;
- on each side the hinged panel in its steel frame, its hinges along the top and the latches along the foot, the
  coin (a white ring and its heart) behind it; at the tail two doors with their hinges, the lamps on their bar, the mud
  flaps; two doors at the front as well; under the box between the axles the two toolboxes in their trapezoid
  cradle.
Purple `mviola`, the stripes cream `mcrema`, the coin white `mtela`, dark `mporpora` outlines, steel `steel` frame and
rail, `gunmetal` chassis, the tail lamps red and orange (`frosso`, `farancio`), the crates brown wood (`flegno`).

Out, three states (the game hitches the trailer to the tractor's FX.hitch, F4):
- assets/models/mercanti_rimorchio.glb on the road;
- _negozio parked as a shop, as the sheet's strip draws it: both sides open on an alcove, a narrow counter along the
  rail on three legs, crates on the alcove's floor and its shelf, a striped lean-to canopy under the eaves on poles;
- _distrutto: burnt (brucia.py), the awning gone to rags on its bare bows, the sides burnt down ragged, the tyres to
  the rims.
HULL (extras: budget, collision, running) with TYRE.L/R.01 and .02 and TIMONE, the drawbar, its pivot on the front
axle, so the game can swing it to the tractor's pin. Origin on the ground in the middle of LEN; Blender's frame, front
-Y, x the trailer's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_rimorchio.py -- [export]"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import mercanti_blindo as Bl
importlib.reload(Bl)
import bpy
import bmesh
from mathutils import Vector
import ruote
import brucia

L1 = A.L1
LEN = A.R_LEN                                  # 6.2
AXLES = A.R_AXLES                              # (('01', 0.85), ('02', 4.80)): caravan.rs FRONT_M and REAR_M
BAR = 1.70                                     # caravan.rs BAR_M: the front axle to the drawbar's eye
HITCH_Z = A.HITCH[1]                           # the tractor's pin, 0.88 m up
TYRE_R, TYRE_W, TYRE_X, RIM_R = 0.52, 0.50, 1.32, 0.29
RAIL, RAIL_X = (1.18, 1.35), 1.45
BOX_X, BOX_Z0, BOX_Z1 = 1.39, 1.35, 2.90
POST = 0.16
EAVE_X, EAVE_Z, RIDGE_Z, HEM, HEM_LOW = 1.65, 3.30, 3.90, 3.04, 2.95
OVER = 0.07                                    # the awning's overhang at the ends
STRIPES, END_STRIPES = 12, 7
PANEL = (1.20, 4.88, 1.42, 2.84)               # the side panel: s0, s1, its hinge's z (the counter when down), its top
COIN_S, COIN_Z = 5.43, 2.15
DROP = TYRE_R - RIM_R - 0.02
BUDGET = 5000


def wheel(b, tag, sd, sx, s):
    part = 'TYRE_%s%s' % (sd, tag)
    name = lambda: b._name(part)
    if b.burnt:
        c = b.P(sx * TYRE_X, s, RIM_R + 0.02)
        ruote.tyre(b.m, name, c, sx, TYRE_R, TYRE_W, keep=lambda i: False, rim='gunmetal', hub='mud', rim_r=RIM_R,
                   closed=False)
        b.m.cyl(name(), tuple(c), RIM_R + 0.02, TYRE_W * 0.5, 'gunmetal', axis='X', sides=10)
        return RIM_R + 0.02
    ruote.tyre(b.m, name, b.P(sx * TYRE_X, s, TYRE_R), sx, TYRE_R, TYRE_W, rim='steel', hub='bare', rim_r=RIM_R,
               closed=False)
    return TYRE_R


def side_box(b, part, sx, x0, x1, s0, s1, z0, z1, k):
    """A box on the side `sx` between |x| x0 and x1."""
    b.box(part, *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, k)


def ring_x(b, part, x, sx, s, z, ro, ri, t, k, sides=16):
    """A flat ring on the side face at `x`, looking out to `sx`: the coin's circle."""
    bm = bmesh.new()
    rings = [[bm.verts.new(tuple(b.P(x + sx * e, s + r * math.cos(2 * math.pi * i / sides), z + r * math.sin(2 * math.pi * i / sides)
                                     - b.dz(part))))
              for i in range(sides)] for r, e in ((ri, t), (ro, t), (ro, 0.0))]
    for a, c in zip(rings, rings[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            bm.faces.new((a[i], a[j], c[j], c[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return b.m.add(b._name(part), bm, k)


def chassis(b):
    """The rail all round the box's foot, the frame's beams, the toolboxes in their cradle between the axles, the
    tail's lamp bar and its lamps, the mud flaps."""
    H = 'HULL'
    b.box(H, -RAIL_X, RAIL_X, -0.03, LEN + 0.03, RAIL[0], RAIL[1], 'steel')
    b.box(H, -RAIL_X - 0.01, RAIL_X + 0.01, -0.04, LEN + 0.04, RAIL[0] + 0.07, RAIL[0] + 0.09, 'gunmetal')
    for sx in (1, -1):
        side_box(b, H, sx, 0.35, 0.55, 0.0, LEN, 0.80, RAIL[0], 'gunmetal')
        # the cradle and its two toolboxes, the lid lines and the bolts
        b.solid(H, [(sx * x, s, z) for x in (0.70, 1.28) for s, z in ((1.47, RAIL[0]), (4.52, RAIL[0]), (1.80, 0.55), (4.19, 0.55))],
                'steel')
        for s0, s1 in ((1.95, 2.98), (3.04, 4.07)):
            side_box(b, H, sx, 1.28, 1.30, s0, s1, 0.66, 1.09, 'gunmetal')
            side_box(b, H, sx, 1.30, 1.315, s0 + 0.03, s1 - 0.03, 0.69, 1.06, 'steel')
        side_box(b, H, sx, 1.07, 1.57, LEN - 0.68, LEN - 0.64, 0.36, RAIL[0], 'rubber')        # the mud flap
    b.box(H, -1.48, 1.48, LEN - 0.06, LEN + 0.06, 0.86, RAIL[0], 'steel')                     # the lamp bar
    for sx in (1, -1):
        for x, k in ((1.08, 'frosso'), (1.36, 'farancio')):
            b.cyl(H, sx * x, LEN + 0.07, 1.01, 0.075, 0.03, 'mud' if b.burnt else k, axis='Y', sides=8)
        side_box(b, H, sx, 0.50, 0.58, LEN + 0.05, LEN + 0.08, 0.88, RAIL[0] - 0.02, 'gunmetal')


def box_walls(b, shop):
    """The box: its walls (cut round the panels' openings as a shop), the corner posts, the dark line at its top."""
    H = 'HULL'
    if shop:
        b.box(H, -BOX_X, BOX_X, 0.0, PANEL[0], BOX_Z0, BOX_Z1, 'mviola')
        b.box(H, -BOX_X, BOX_X, PANEL[1], LEN, BOX_Z0, BOX_Z1, 'mviola')
        b.box(H, -BOX_X, BOX_X, PANEL[0], PANEL[1], PANEL[3], BOX_Z1, 'mviola')
        b.box(H, -BOX_X + 0.75, BOX_X - 0.75, PANEL[0], PANEL[1], BOX_Z0, PANEL[3], 'mporpora')      # the dark inside
    else:
        b.box(H, -BOX_X, BOX_X, 0.0, LEN, BOX_Z0, BOX_Z1, 'mviola')
    for sx in (1, -1):
        for s0 in (0.0, LEN - POST):
            side_box(b, H, sx, BOX_X - 0.08, BOX_X + 0.05, s0, s0 + POST, BOX_Z0, BOX_Z1 + 0.02, 'steel')
    b.box(H, -BOX_X - 0.01, BOX_X + 0.01, -0.01, LEN + 0.01, BOX_Z1 - 0.06, BOX_Z1, 'mporpora')
    b.box(H, -BOX_X, BOX_X, 0.0, LEN, BOX_Z1, EAVE_Z + 0.02, 'mviola')       # up under the awning: no light under it


def panels(b):
    """Each side shut: the hinged panel in its steel frame, proud of the wall, its three hinges along the top and the
    two latches along the foot; the low panel at the front."""
    H = 'HULL'
    s0, s1, z0, z1 = PANEL
    for sx in (1, -1):
        side_box(b, H, sx, BOX_X, BOX_X + 0.03, s0, s1, z0, z1, 'steel')
        side_box(b, H, sx, BOX_X + 0.03, BOX_X + 0.045, s0 + 0.08, s1 - 0.08, z0 + 0.07, z1 - 0.07, 'mviola')
        for s in (s0 + 0.48, (s0 + s1) / 2, s1 - 0.48):
            side_box(b, H, sx, BOX_X + 0.03, BOX_X + 0.07, s - 0.09, s + 0.09, z1 - 0.12, z1 + 0.04, 'steel')
        for s in (s0 + 0.48, s1 - 0.48):
            side_box(b, H, sx, BOX_X + 0.03, BOX_X + 0.07, s - 0.07, s + 0.07, z0 - 0.04, z0 + 0.12, 'steel')
        side_box(b, H, sx, BOX_X, BOX_X + 0.012, 0.30, 1.10, 1.42, 1.92, 'mporpora')
        side_box(b, H, sx, BOX_X + 0.012, BOX_X + 0.02, 0.34, 1.06, 1.46, 1.88, 'mviola')


def coins(b):
    """The coin on each side behind the panel: a white ring, the purple between, the white heart."""
    H = 'HULL'
    for sx in (1, -1):
        ring_x(b, H, sx * BOX_X, sx, COIN_S, COIN_Z, 0.42, 0.33, 0.015, 'mtela')
        b.cyl(H, sx * (BOX_X + 0.008), COIN_S, COIN_Z, 0.14, 0.02, 'mtela', axis='X', sides=10)


def tail(b):
    """Each end, the tail and the front alike (the sheet's three-quarter): two doors in their dark outline, the hinges
    at their outer edges."""
    H = 'HULL'
    for face, out in ((LEN, 1), (0.0, -1)):
        b.box(H, -0.82, 0.82, *sorted((face - out * 0.005, face + out * 0.012)), 1.40, 2.86, 'mporpora')
        for sx in (1, -1):
            b.box(H, *sorted((sx * 0.02, sx * 0.79)), *sorted((face + out * 0.012, face + out * 0.03)), 1.43, 2.83, 'mviola')
            for z in (1.70, 2.48):
                b.box(H, *sorted((sx * 0.62, sx * 0.86)), *sorted((face + out * 0.02, face + out * 0.06)), z, z + 0.10, 'steel')


def scallop(a, b_, hem, low, top):
    """The points of one rounded scallop of the valance between `a` and `b_` along its edge: `top` above, its
    corners at `hem` and its belly down to `low`."""
    w = b_ - a
    return [(a, top), (b_, top), (a, hem), (b_, hem), (a + w * 0.2, low + (hem - low) * 0.35),
            (b_ - w * 0.2, low + (hem - low) * 0.35), (a + w * 0.4, low), (b_ - w * 0.4, low)]


def awning(b, shop):
    """The awning: a gable roof of stripes across, the scalloped valance hanging along the sides, the ends a gable of
    upright stripes over their own valance; as a shop a lean-to canopy of the same stripes under the eaves, over the
    counter."""
    H = 'HULL'
    zt = lambda x: EAVE_Z + (RIDGE_Z - EAVE_Z) * (1 - abs(x) / EAVE_X)
    w = (LEN + 2 * OVER) / STRIPES
    reach, z_in, z_out = BOX_X + 0.78, 2.96, 2.70            # the canopy: its outer edge, its foot on the wall
    for i in range(STRIPES):
        s0, s1 = -OVER + i * w, -OVER + (i + 1) * w
        k = 'mviola' if i % 2 == 0 else 'mcrema'
        b.solid(H, [(x, s, z) for s in (s0, s1) for x, z in ((EAVE_X, EAVE_Z), (-EAVE_X, EAVE_Z), (0.0, RIDGE_Z),
                                                              (EAVE_X, EAVE_Z - 0.06), (-EAVE_X, EAVE_Z - 0.06),
                                                              (0.0, RIDGE_Z - 0.06))], k)
        for sx in (1, -1):
            xo = sx * EAVE_X
            b.solid(H, [(x, s, z) for x in (xo, xo + sx * 0.03) for s, z in scallop(s0, s1, HEM, HEM_LOW, EAVE_Z)], k)
            if shop and s0 >= PANEL[0] - 0.3 and s1 <= PANEL[1] + 0.3:
                xc = sx * reach
                b.solid(H, [(x, s, z) for s in (s0, s1) for x, z in ((sx * BOX_X, z_in), (sx * BOX_X, z_in - 0.05),
                                                                      (xc, z_out + 0.05), (xc, z_out))], k)
                b.solid(H, [(x, s, z) for x in (xc, xc + sx * 0.03) for s, z in scallop(s0, s1, z_out - 0.20,
                                                                                       z_out - 0.29, z_out + 0.05)], k)
    we = 2 * EAVE_X / END_STRIPES
    for sa, sb in ((-OVER, -OVER - 0.03), (LEN + OVER, LEN + OVER + 0.03)):
        for j in range(END_STRIPES):
            x0, x1 = -EAVE_X + j * we, -EAVE_X + (j + 1) * we
            k = 'mcrema' if j % 2 == 0 else 'mviola'
            tops = [(x, zt(x)) for x in (x0, x1)] + ([(0.0, RIDGE_Z)] if x0 < 0.0 < x1 else [])
            b.solid(H, [(x, s, z) for s in (sa, sb) for x, z in tops]
                    + [(x, s, z) for s in (sa, sb) for x, z in scallop(x0, x1, HEM, HEM_LOW, HEM)], k)
    if shop:                                                     # the canopy's poles at its ends, on the counter
        for sx in (1, -1):
            for s in (PANEL[0] + 0.05, PANEL[1] - 0.05):
                b.beam(H, (sx * (reach - 0.12), s, RAIL[1]), (sx * (reach - 0.12), s, z_out + 0.03), L1 * 0.5, 'steel')


def shop_fit(b):
    """The shop, as the sheet's strip draws it: each side open on its alcove, the counter a narrow board along the
    rail on three legs, crates on the alcove's floor and on a shelf at its back."""
    H = 'HULL'
    s0, s1 = PANEL[0], PANEL[1]
    top = RAIL[1] + 0.04
    for sx in (1, -1):
        side_box(b, H, sx, RAIL_X - 0.02, BOX_X + 0.62, s0 - 0.05, s1 + 0.05, top - 0.06, top, 'steel')    # the counter
        for s in (s0 + 0.12, (s0 + s1) / 2, s1 - 0.12):
            side_box(b, H, sx, BOX_X + 0.50, BOX_X + 0.58, s - 0.04, s + 0.04, 0.0, top - 0.06, 'steel')
        side_box(b, H, sx, 0.64, 1.05, s0 + 0.05, s1 - 0.05, 2.12, 2.17, 'flegno')                       # the shelf
        for c0, w, h in ((1.60, 0.40, 0.30), (3.40, 0.45, 0.34)):
            side_box(b, H, sx, 0.66, 0.66 + w, c0, c0 + w, 2.17, 2.17 + h, 'flegno')
        for c0, w, h in ((1.50, 0.58, 0.42), (2.15, 0.48, 0.26), (3.55, 0.50, 0.40), (4.08, 0.58, 0.55)):
            side_box(b, H, sx, 0.70, 0.70 + w, c0, c0 + w, RAIL[1], RAIL[1] + h, 'flegno')
            side_box(b, H, sx, 0.69 + w, 0.71 + w, c0 + 0.04, c0 + w - 0.04, RAIL[1] + 0.04, RAIL[1] + h - 0.04, 'mud')


def wreck(b):
    """The burnt box: its walls burnt down ragged, the bare bows of the awning, a few rags hanging on them, the scorched
    coin, a crate left inside."""
    H = 'HULL'
    b.box(H, -BOX_X, BOX_X, 0.0, LEN, BOX_Z0, BOX_Z0 + 0.10, 'mporpora')                       # the floor
    tops = (2.95, 2.70, 2.15, 1.80, 1.68, 1.62, 1.66, 1.74, 1.92, 2.55, 3.00, 3.15, 3.15)
    n = len(tops) - 1
    for sx in (1, -1):
        for i in range(n):
            s0, s1 = i * LEN / n, (i + 1) * LEN / n
            ta, tb = (tops[i], tops[i + 1]) if sx == 1 else (tops[n - i] - 0.2, tops[n - 1 - i] - 0.2)
            b.solid(H, [(sx * x, s, z) for x in (BOX_X - 0.04, BOX_X) for s, z in ((s0, BOX_Z0), (s1, BOX_Z0),
                                                                                    (s0, ta), (s1, tb))], 'mviola')
    for s0, s1, t in ((0.0, 0.04, 2.70), (LEN - 0.04, LEN, 2.55)):
        b.solid(H, [(x, s, z) for s in (s0, s1) for x, z in ((-BOX_X, BOX_Z0), (BOX_X, BOX_Z0), (-BOX_X, t - 0.25),
                                                             (BOX_X, t), (0.3, t + 0.1))], 'mviola')
    for sx in (1, -1):
        for s0 in (0.0, LEN - POST):
            side_box(b, H, sx, BOX_X - 0.08, BOX_X + 0.05, s0, s0 + POST, BOX_Z0, BOX_Z1, 'steel')
    top, rail = 3.83, 3.27
    for i in range(7):                                                    # the bows, each a hoop standing on a side
        s = 0.12 + i * (LEN - 0.24) / 6
        for sx in (1, -1):
            x = sx * (BOX_X - 0.02)
            pts = [(s - 0.11, BOX_Z0 + 0.1), (s - 0.11, top - 0.12), (s - 0.06, top), (s + 0.06, top),
                   (s + 0.11, top - 0.12), (s + 0.11, rail)]
            for (sa, za), (sb, zb) in zip(pts, pts[1:]):
                b.beam(H, (x, sa, za), (x, sb, zb), L1 * 0.5, 'gunmetal')
    for sx in (1, -1):                                                    # the rail the rags hang from
        b.beam(H, (sx * (BOX_X - 0.02), 0.0, rail), (sx * (BOX_X - 0.02), LEN, rail), L1 * 0.5, 'gunmetal')
    for s0, s1, z1, sx in ((1.25, 1.95, 2.85, 1), (2.15, 2.75, 2.55, 1), (2.75, 3.15, 2.95, 1), (3.30, 3.85, 2.80, 1),
                           (1.80, 2.60, 2.75, -1), (3.60, 4.30, 2.90, -1)):  # the rags, burnt to drips
        x = sx * (BOX_X + 0.01)
        m = (s0 + s1) / 2
        b.solid(H, [(x + sx * e, s, z) for e in (0.0, 0.02) for s, z in ((s0, rail), (s1, rail), (s0 + 0.08, rail - 0.25),
                                                                          (s1 - 0.08, rail - 0.22), (m, z1))], 'canvas')
    b.box(H, -0.80, 0.30, 3.45, 4.00, BOX_Z0 + 0.10, 1.85, 'fruggine')                          # the crates left, charred
    b.box(H, -0.70, 0.40, 4.02, 4.62, BOX_Z0 + 0.10, 2.05, 'flegno')
    ring_x(b, H, BOX_X, 1, COIN_S, COIN_Z + 0.10, 0.36, 0.28, 0.015, 'canvas2')                  # the coin, blackened


def rimorchio(state='marcia'):
    burnt, shop = state == 'distrutto', state == 'negozio'
    b = Bl.Blindo('mercanti_rimorchio' + ('' if state == 'marcia' else '_' + state), LEN, burnt, drop=DROP if burnt else 0.0)
    rz = {}
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            rz[sd + tag] = wheel(b, tag, sd, sx, s)
    chassis(b)
    if burnt:
        wreck(b)
    else:
        box_walls(b, shop)
        if shop:
            shop_fit(b)
        else:
            panels(b)
        coins(b)
        tail(b)
        awning(b, shop)
    # the drawbar: two arms from the front axle to the eye, its own piece
    eye = AXLES[0][1] - BAR
    for sx in (1, -1):
        b.beam('TIMONE', (sx * 0.50, AXLES[0][1], 0.80), (sx * 0.08, eye + 0.12, HITCH_Z), 0.12, 'gunmetal')
    b.beam('TIMONE', (0.0, eye + 0.30, HITCH_Z), (0.0, eye + 0.06, HITCH_Z), 0.14, 'gunmetal')
    b.cyl('TIMONE', 0.0, eye, HITCH_Z, 0.12, 0.08, 'steel', axis='Z', sides=8)

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 3.4}
    hull['running'] = json.dumps({'travel': A.TRAVEL, 'tyres': [
        {'x': TYRE_X, 'y': TYRE_R, 'z': -b.Y(s), 'r': TYRE_R, 'w': TYRE_W} for _, s in AXLES]})
    out = [hull]
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            r = rz[sd + tag]
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, r), hull)
            t['steer'] = 0; t['r'] = r
            out.append(t)
    out.append(b.join('TIMONE', 'TIMONE', b.P(0, AXLES[0][1], 0.80 - b.drop), hull))
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    if burnt:
        brucia.burn(body_o, {'VC.mviola': Bl.paint_purple, 'VC.mtela': Bl.paint_white, 'VC.mporpora': Bl.paint_dark,
                             'VC.steel': brucia.STEEL},
                    spacing=(0.5, 1.0), area=0.25, reach=4.4, cells=(0.45, 0.3))
    out.append(body_o)
    b.export(out, BUDGET)


def all_states(_burnt=False):
    """For esporta_prova.py, which calls its function with False then True: the three states once."""
    if not _burnt:
        for st in ('marcia', 'negozio', 'distrutto'):
            rimorchio(st)


if __name__ == '__main__':
    all_states()
