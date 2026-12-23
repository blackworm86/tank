"""Our cargo truck, by hand, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the Rats' rover
its sample): traced point by point on the director's construction sheet
references/concepts/alleato_camion/alleato_camion-c01.png (catalogo.toml alleato_camion, step m110); the first version
(2026-12-21) summed it up in boxes.

Measured on the sheet against its 0-7 m bar (69.43 px a metre), the side view for the profile, the top, front and back
views for the widths (ricalco/alleato_camion.toml places the views): 7.92 m from the front bumper to the tailgate, 3.04 m
wide over the tilt, the tyres 0.65 m in radius. The whole is drawn in the sheet's metres and scaled by K to the
catalogue's 7.0 m, the same K across, so the shape stays the sheet's: 2.69 m wide over the tilt, the tyres 0.57 m.
- the flat-nosed cab over the engine: the front face with the grille of six slots between the two lamp boxes, the
  bumper and its two shackles, the windscreen in two panes leaning back, the side window and the door's handle, the
  wheel arch cut into the cab's flank, the mudguard behind the front tyre, the step, the raised hatch and the four ribs
  on the roof, the mirrors on their frames;
- the spare wheel standing behind the cab on the right, a box on the left, the fuel tank and the battery box on the
  left under the bed, the frame, the axles and their housings;
- the bed with low sides of three planks, its posts, the tailgate; the canvas tilt over it, round at the shoulders,
  with its three bows and the ropes laced down to the sides in V; the tail lamps, the mud flaps, the tow hook.
The hulls' olive `paint` with the common spots (mimetica.py), the tilt a darker olive `paint2` with the same spots
(built `ghillie2`, painted over), its bows `paint3`, its ropes dark `boot`; the door and the window outlined in
`gunmetal`; the frame `gunmetal`, rims and fittings `steel`.
Wheels: ruote.py, the rover's. The rear tyres' tops stand 0.07 m under the bed (the sheet's gap), so the springs'
travel is 0.07 m.

Out: assets/models/alleato_camion.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (extras:
budget, collision, running), TYRE.L/R.01 (front, steering), .02 and .03 (rear) round their axles, FX.exhaust; no
weapon, so no TURRET or GUN. Origin on the ground at the middle of the length; Blender's frame, front -Y, x the truck's
left, metres. No wreck: the sheet draws none.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_camion.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import mercanti_blindo as Bl
importlib.reload(Bl)
from mathutils import Vector
import ruote
import mimetica

LEN = 7.0                                     # the catalogue's length, metres
LENB = 7.92                                   # the sheet's, by its bar
K = LEN / LENB                                # the sheet's metres to the model's
TYRE_R, TYRE_W, TYRE_X, RIM_R = 0.65, 0.62, 1.22, 0.33
AXLES = (('01', 1.56), ('02', 4.97), ('03', 6.42))
TRAVEL = 0.07                                 # the springs' travel (model metres): the gap under the bed
CAB_X, CAB_S1 = 1.32, 2.09                    # the cab's half width, its back
BED_X, BED_S0, BED_S1 = 1.48, 2.79, 7.92      # the bed's half width, its front and its tailgate
FLOOR, RAIL = 1.51, 2.05                      # the bed's floor, the sides' top
TILT_X = 1.52
BUDGET = 5000
FINE = 2.4                                    # fewer spots (mimetica.py) on its wide faces, to stay in the budget


class Truck(Bl.Blindo):
    """The builder in the sheet's metres: every point, radius and thickness scaled by K."""

    def P(self, x, s, z):
        return Vector((x * K, (s - LENB / 2) * K, z * K))

    def cyl(self, part, x, s, z, r, depth, k, axis='X', sides=10):
        return super().cyl(part, x, s, z, r * K, depth * K, k, axis=axis, sides=sides)

    def beam(self, part, a, b, w, k, sides=4):
        return super().beam(part, a, b, w * K, k, sides=sides)


def side_box(b, part, sx, x0, x1, s0, s1, z0, z1, k):
    b.box(part, *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, k)


def wheel(b, tag, sd, sx, s):
    part = 'TYRE_%s%s' % (sd, tag)
    ruote.tyre(b.m, lambda: b._name(part), b.P(sx * TYRE_X, s, TYRE_R), sx, TYRE_R * K, TYRE_W * K, rim='steel',
               hub='paint2', rim_r=RIM_R * K, closed=False)


def chassis(b):
    """The frame's two rails and its cross members, the axles and their housings, the steps (the springs, hidden
    behind the tyres, are left out)."""
    H = 'HULL'
    for sx in (1, -1):
        side_box(b, H, sx, 0.42, 0.58, 0.20, 7.80, 0.92, 1.25, 'gunmetal')                    # the rails
    for s in (0.30, 2.70, 5.70, 7.75):
        b.box(H, -0.42, 0.42, s, s + 0.12, 1.00, 1.20, 'gunmetal')                             # the cross members
    for _, s in AXLES:
        b.cyl(H, 0.0, s, TYRE_R, 0.08, 2 * TYRE_X - TYRE_W, 'gunmetal', axis='X', sides=6)     # the axle
        b.cyl(H, 0.0, s, TYRE_R, 0.20, 0.30, 'gunmetal', axis='Y', sides=6)                     # its housing
    for sx in (1, -1):
        side_box(b, H, sx, 1.05, 1.32, 0.45, 0.72, 0.62, 0.68, 'steel')                       # the step
        for s in (0.47, 0.70):
            side_box(b, H, sx, 1.08, 1.12, s - 0.02, s + 0.02, 0.62, 1.20, 'steel')


def cab(b):
    """The cab over the engine: its block leaning back to the windscreen, the wheel arch cut in its flank, the front
    face with the grille and the lamps, the bumper, the glass, the roof's hatch and ribs, the mirrors."""
    H = 'HULL'
    # the block above the arch, and below it the front corner down to the bumper
    b.sym(H, [(CAB_X, 0.14, 1.54), (CAB_X, 0.14, 2.12), (CAB_X - 0.04, 0.48, 3.12), (CAB_X - 0.06, 0.62, 3.20),
              (CAB_X - 0.06, 2.00, 3.20), (CAB_X, CAB_S1, 3.10), (CAB_X, CAB_S1, 1.54)], 'paint')
    b.sym(H, [(CAB_X, 0.14, 1.18), (CAB_X, 0.14, 1.56), (CAB_X, 0.86, 1.18), (CAB_X, 0.86, 1.56)], 'paint')
    b.box(H, -0.95, 0.95, 0.86, CAB_S1, 1.18, 1.56, 'paint2')                                # the engine between the arches
    for sx in (1, -1):
        # the arch's flare: down in front of the tyre, flat over it, the mudguard behind it down to the step
        b.solid(H, [(sx * x, s, z) for x in (0.92, 1.36) for s, z in ((0.86, 1.18), (0.86, 1.30), (1.06, 1.54), (1.06, 1.60))],
                'paint2')
        side_box(b, H, sx, 0.92, 1.36, 1.06, 2.00, 1.54, 1.60, 'paint2')
        b.solid(H, [(sx * x, s, z) for x in (0.92, 1.36) for s, z in ((2.00, 1.54), (2.00, 1.60), (2.30, 0.62), (2.36, 0.66))],
                'paint2')
        # the side window and its frame, the door's seam and handle
        side_box(b, H, sx, CAB_X - 0.01, CAB_X + 0.025, 0.54, 1.45, 2.30, 2.96, 'gunmetal')     # the window's frame, sharp
        side_box(b, H, sx, CAB_X, CAB_X + 0.03, 0.60, 1.40, 2.35, 2.91, 'glass')
        for s0, s1, z0, z1 in ((0.49, 0.535, 1.60, 2.98), (1.51, 1.555, 1.60, 2.98), (0.49, 1.555, 1.60, 1.645)):
            side_box(b, H, sx, CAB_X, CAB_X + 0.02, s0, s1, z0, z1, 'gunmetal')                  # the door's outline
        side_box(b, H, sx, CAB_X, CAB_X + 0.04, 1.12, 1.32, 1.98, 2.03, 'steel')
        # the mirror on its frame out of the front corner
        b.beam(H, (sx * CAB_X, 0.55, 2.90), (sx * 1.62, 0.58, 2.90), 0.03, 'steel')
        b.beam(H, (sx * CAB_X, 0.50, 2.30), (sx * 1.62, 0.58, 2.36), 0.03, 'steel')
        side_box(b, H, sx, 1.55, 1.76, 0.56, 0.64, 2.40, 2.85, 'gunmetal')
    # the windscreen in two panes on the leaning face (the face runs from s 0.14 at z 2.12 to s 0.48 at z 3.12)
    on = lambda z: 0.14 + (z - 2.12) * 0.34 - 0.012
    for x0, x1 in ((-1.22, -0.03), (0.05, 1.25)):
        b.solid(H, [(x, on(z) + d, z) for x in (x0, x1) for z in (2.30, 3.04) for d in (0.0, 0.02)], 'glass')
    b.solid(H, [(x, on(z) + d, z) for x in (-0.03, 0.05) for z in (2.26, 3.08) for d in (-0.02, 0.02)], 'paint2')
    # the front face: the grille of six slots, the lamp boxes, the headlamps and the indicators
    b.box(H, -0.68, 0.68, 0.12, 0.16, 1.30, 1.92, 'gunmetal')
    for i in range(6):
        z = 1.36 + i * 0.094
        b.box(H, -0.62, 0.62, 0.10, 0.13, z, z + 0.05, 'paint')
    for sx in (1, -1):
        side_box(b, H, sx, 0.76, 1.29, 0.10, 0.15, 1.32, 1.68, 'gunmetal')
        b.cyl(H, sx * 0.94, 0.10, 1.49, 0.13, 0.03, 'lens', axis='Y', sides=10)
        b.cyl(H, sx * 1.17, 0.10, 1.49, 0.05, 0.03, 'yel', axis='Y', sides=6)
    # the bumper and its shackles
    b.box(H, -1.48, 1.48, 0.0, 0.24, 0.84, 1.18, 'steel')
    for sx in (1, -1):
        side_box(b, H, sx, 0.46, 0.58, -0.05, 0.0, 0.94, 1.10, 'gunmetal')
    # the roof: the raised hatch and the four ribs
    b.box(H, -0.45, 0.45, 0.82, 1.59, 3.20, 3.27, 'paint2')
    for x in (-1.00, -0.69, 0.69, 1.00):
        b.box(H, x - 0.03, x + 0.03, 0.68, 1.94, 3.20, 3.23, 'paint2')


def behind_cab(b):
    """The spare wheel standing on the right behind the cab, the box on the left, the fuel tank and the battery box
    under the bed's left side."""
    H = 'HULL'
    b.cyl(H, -0.66, 2.48, 2.15, 0.64, 0.46, 'rubber', axis='Y', sides=14)
    b.cyl(H, -0.66, 2.48, 2.15, RIM_R, 0.50, 'steel', axis='Y', sides=10)
    b.box(H, -0.80, -0.52, 2.25, 2.72, 1.25, 1.52, 'gunmetal')                                  # its cradle
    b.box(H, 0.27, 1.15, 2.25, 2.72, 1.25, 1.56, 'steel')                                       # the box
    b.cyl(H, 1.08, 3.44, 0.95, 0.30, 1.05, 'steel', axis='Y', sides=10)                         # the fuel tank
    b.box(H, 0.75, 1.25, 2.50, 2.84, 0.98, 1.20, 'gunmetal')                                    # the battery box


def bed(b):
    """The floor, the sides of three planks between their posts, the front board, the tailgate, the ropes in V."""
    H = 'HULL'
    b.box(H, -0.80, 0.80, BED_S0, BED_S1 - 0.10, 1.25, 1.38, 'gunmetal')                       # the sub-frame
    b.box(H, -BED_X, BED_X, BED_S0, BED_S1, 1.38, FLOOR, 'paint')                              # the floor
    for sx in (1, -1):
        side_box(b, H, sx, BED_X - 0.06, BED_X, BED_S0, BED_S1, FLOOR, RAIL, 'paint')          # the side
        for z in (1.70, 1.88):
            side_box(b, H, sx, BED_X, BED_X + 0.02, BED_S0, BED_S1, z, z + 0.035, 'paint2')     # the planks' seams
        for s in (2.85, 4.11, 5.35, 6.60, 7.84):
            side_box(b, H, sx, BED_X, BED_X + 0.05, s - 0.04, s + 0.04, FLOOR - 0.06, RAIL, 'paint2')   # the posts
        for sc in (3.48, 4.73, 5.98, 7.21):
            for d in (-1, 1):
                b.beam(H, (sx * (BED_X + 0.03), sc + d * 0.46, 2.18), (sx * (BED_X + 0.03), sc, 1.86), 0.035, 'boot')
        for s in (4.11, 7.00):
            b.beam(H, (sx * 1.05, s, FLOOR - 0.13), (sx * 0.58, s + 0.25, 1.00), 0.05, 'gunmetal')     # the braces
    b.box(H, -BED_X, BED_X, BED_S0, BED_S0 + 0.06, FLOOR, RAIL, 'paint')                       # the front board
    b.box(H, -BED_X, BED_X, BED_S1 - 0.06, BED_S1, 1.42, RAIL, 'paint')                        # the tailgate
    for z in (1.70, 1.88):
        b.box(H, -BED_X, BED_X, BED_S1, BED_S1 + 0.02, z, z + 0.035, 'paint2')
    for x in (-0.55, 0.55):
        b.box(H, x - 0.04, x + 0.04, BED_S1, BED_S1 + 0.05, 1.42, RAIL, 'paint2')


def tilt(b):
    """The canvas over hoops: its section square at the sides, round at the shoulders; the ends round at the top; the
    three bows standing out of it; the rolled curtain at the back."""
    H = 'HULL'
    sec = [(TILT_X, 2.05), (TILT_X, 3.32), (1.30, 3.70), (0.62, 3.86), (0.0, 3.89)]
    pts = []
    for s, shrink in ((BED_S0, 0.12), (BED_S0 + 0.12, 0.0), (BED_S1 - 0.14, 0.0), (BED_S1, 0.14)):
        for x, z in sec:
            zz = z - shrink if z > 3.3 else z
            pts += [(x, s, zz), (-x, s, zz)]
    b.solid(H, pts, 'ghillie2')
    for s in (4.11, 5.37, 6.62):
        b.solid(H, [(sx * (x + 0.02), s + d, z + 0.02) for sx in (1, -1) for x, z in sec for d in (-0.05, 0.05)], 'paint3')
    b.solid(H, [(sx * x, BED_S1 + 0.01, z) for sx in (1, -1) for x, z in ((1.25, 2.12), (1.25, 3.30), (0.9, 3.55),
                                                                         (0.0, 3.62))], 'paint3')


def tail(b):
    """The tail lamps on their arms, the bumper's plates, the mud flaps behind the rear tyres, the tow hook."""
    H = 'HULL'
    for sx in (1, -1):
        side_box(b, H, sx, 0.65, 0.85, 7.84, 7.92, 0.98, 1.16, 'red')
        side_box(b, H, sx, 0.85, 1.05, 7.84, 7.92, 0.98, 1.16, 'yel')
        side_box(b, H, sx, 0.62, 1.08, 7.80, 7.84, 0.95, 1.19, 'gunmetal')
        side_box(b, H, sx, 0.85, 1.55, 7.18, 7.24, 0.48, 1.25, 'rubber')                        # the mud flap
    b.box(H, -0.68, 0.68, 7.80, 7.92, 0.92, 1.15, 'steel')
    b.box(H, -0.08, 0.08, 7.92, 8.02, 0.98, 1.12, 'gunmetal')                                   # the tow hook



def camion(_second=False):
    if _second:
        return
    b = Truck('alleato_camion', LENB)
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            wheel(b, tag, sd, sx, s)
    chassis(b)
    cab(b)
    behind_cab(b)
    bed(b)
    tilt(b)
    tail(b)
    Y = lambda s: (s - LENB / 2) * K
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 3.6}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': [
        {'x': TYRE_X * K, 'y': TYRE_R * K, 'z': -Y(s), 'r': TYRE_R * K, 'w': TYRE_W * K, **({'steer': True} if tag == '01' else {})}
        for tag, s in AXLES]})
    out = [hull]
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, TYRE_R), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = TYRE_R * K
            out.append(t)
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    mimetica.dipingi(body_o, seed=8, fine=FINE)                                   # the body's olive, the common spots
    mimetica.dipingi(body_o, seed=9, keys=('VC.ghillie2',), ground='paint2', fine=FINE)   # the tilt a darker olive
    out.append(body_o)
    out.append(b.empty('FX.exhaust', b.P(-0.80, 2.50, 0.90), hull))
    b.export(out, BUDGET)


if __name__ == '__main__':
    camion()
