"""Our jeep, by hand, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the Rats' rover its
sample): traced point by point on the director's construction sheet references/concepts/alleato_jeep/alleato_jeep-c01.png
(catalogo.toml alleato_jeep, step m106); the first version (2026-12-21) summed it up in boxes.

Measured on the sheet against its 0-4 m bar (122.5 px a metre), the side view for the profile, the top and front views
for the widths (ricalco/alleato_jeep.toml places the views): 4.29 m from the front bumper to the spare wheel, the tyres
0.43 m in radius on a 2.6 m wheelbase. The whole is drawn in the sheet's metres and scaled by K to the catalogue's
3.6 m, as the first version was, so that the riders' seats and floor stay where config/game.toml [infantry.ride] puts
them (floor 0.53 m, front seats at the middle, back seats 1.15 m behind it): the tyres come out at 0.36 m.
- an open 4x4: the bumper with its two hooks, the hood narrowing to its face (the grille of five slots, the round lamps
  on it), the flat wings standing apart over the front tyres, the windscreen folded down on the hood;
- the body dipping low at the doorway between the hood and the tub, the dash, the steering wheel on the left, two
  front seats with their backs, the benches along the open tub's sides, the rear wings over the tyres;
- the spare wheel on the tail, the grab handles, the mirrors on their arms;
- the heavy machine gun on its post behind the seats, braced to the tub, with its finned jacket, its handle and its
  ammunition box.
The hulls' olive `paint` with the common spots of rust and darker olive (mimetica.py), the seats brown `rope`, the
benches the body's, rims and fittings `steel`, the gun `gunmetal`; the tail as the sheet's back view, the spare wheel
off to the right, the hatch on the left, two red lamps. Wheels: ruote.py, the rover's.

Out: assets/models/alleato_jeep.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (extras: budget,
collision, running), TYRE.L.01/R.01 (front, steering), TYRE.L.02/R.02 round their axles, TURRET on the post with GUN on
the pintle and FX.muzzle at the barrel's mouth, FX.exhaust. Origin on the ground at the middle of the length; Blender's
frame, front -Y, x the jeep's left, metres. No wreck: the sheet draws none.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_jeep.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import mercanti_blindo as Bl
importlib.reload(Bl)
import bpy
from mathutils import Vector
import ruote
import mimetica

LEN = 3.6                                     # the catalogue's length, metres
LENB = 4.29                                   # the sheet's, by its bar
K = LEN / LENB                                # the sheet's metres to the model's
TYRE_R, TYRE_W, TYRE_X, RIM_R = 0.43, 0.31, 0.86, 0.24
AXLES = (('01', 0.67), ('02', 3.27))
TRAVEL = 0.10                                 # the springs' travel (model metres)
FLOOR = 0.66                                  # the tub's floor (0.55 m in the model: config [infantry.ride.floor_m] 0.53)
TUB, BODY_X = 1.22, 0.90
MOUNT_S, TRUNNION, MUZZLE_S = 2.98, 2.02, 1.74
BUDGET = 5000                                 # vehicles: up to 5000 a version (procedura-veicoli.md)


class Jeep(Bl.Blindo):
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


def front(b):
    """The bumper and its hooks, the hood narrowing to its face, the grille, the lamps, the folded windscreen."""
    H = 'HULL'
    b.box(H, -0.40, 0.40, 0.15, 4.00, 0.40, 0.58, 'paint2')                                   # the frame
    b.box(H, -0.88, 0.88, 0.0, 0.14, 0.47, 0.66, 'paint')                                     # the bumper
    for sx in (1, -1):
        side_box(b, H, sx, 0.36, 0.46, -0.04, 0.02, 0.50, 0.62, 'steel')                       # its hooks
    b.sym(H, [(0.69, 0.26, 0.62), (0.69, 0.26, 1.20), (0.58, 0.31, 1.28), (0.85, 1.58, 0.62), (0.85, 1.58, 1.30),
              (0.74, 1.58, 1.34)], 'paint')                                                    # the hood
    b.box(H, -0.42, 0.42, 0.235, 0.26, 0.70, 1.20, 'paint')                                    # the grille's face
    for i in range(5):                                                                          # its five wide slots
        z = 0.78 + i * 0.09
        b.box(H, -0.36, 0.36, 0.225, 0.24, z, z + 0.055, 'gunmetal')
    for sx in (1, -1):                                                                          # the lamps in their rims
        b.cyl(H, sx * 0.56, 0.22, 1.02, 0.14, 0.07, 'paint2', axis='Y', sides=12)
        b.cyl(H, sx * 0.56, 0.20, 1.02, 0.10, 0.04, 'lens', axis='Y', sides=12)
        b.cyl(H, sx * 0.50, 0.225, 0.82, 0.045, 0.02, 'rust', axis='Y', sides=8)               # the indicators
    b.cyl(H, 0.84, 0.62, 1.13, 0.075, 0.10, 'paint2', axis='Y', sides=10)                      # the small lamp on the
    b.cyl(H, 0.84, 0.565, 1.13, 0.055, 0.02, 'lens', axis='Y', sides=10)                       # left wing
    b.box(H, -0.78, 0.78, 0.84, 1.49, 1.30, 1.37, 'paint2')                                   # the folded windscreen
    for sx in (1, -1):
        side_box(b, H, sx, 0.04, 0.70, 0.90, 1.43, 1.37, 1.385, 'glass')


def wings(b):
    """The flat front wings standing apart over the tyres, the rear wings on the tub's sides."""
    H = 'HULL'
    for sx in (1, -1):
        for (sa, za), (sb, zb) in (((0.27, 0.72), (0.44, 1.04)), ((1.30, 1.04), (1.50, 0.62))):
            b.solid(H, [(sx * x, s, z + dz) for x in (0.69, 0.96) for s, z in ((sa, za), (sb, zb)) for dz in (-0.07, 0.0)],
                    'paint')
        b.solid(H, [(sx * x, s, z) for x in (0.69, 0.96) for s in (0.44, 1.30) for z in (0.98, 1.04)], 'paint')
        side_box(b, H, sx, 0.95, 0.97, 0.44, 1.30, 0.98, 1.02, 'paint2')                         # the wing's edge
        for (sa, za), (sb, zb) in (((2.70, 0.62), (2.95, 1.04)), ((3.62, 1.04), (3.86, 0.62))):
            b.solid(H, [(sx * x, s, z + dz) for x in (BODY_X - 0.02, 0.98) for s, z in ((sa, za), (sb, zb))
                        for dz in (-0.07, 0.0)], 'paint')
        b.solid(H, [(sx * x, s, z) for x in (BODY_X - 0.02, 0.98) for s in (2.95, 3.62) for z in (0.98, 1.04)], 'paint')


def body(b):
    """The doorway dipping low between the hood and the tub, the dash, the floor, the tub's sides over the rear tyres,
    the tail."""
    H = 'HULL'
    b.box(H, -BODY_X, BODY_X, 1.55, 3.98, 0.58, FLOOR, 'paint2')                             # the floor
    b.box(H, -BODY_X + 0.05, BODY_X - 0.05, 1.56, 1.66, FLOOR, 1.30, 'paint2')               # the dash
    for sx in (1, -1):
        b.solid(H, [(sx * x, s, z) for x in (BODY_X - 0.08, BODY_X) for s, z in ((1.55, 0.58), (1.55, 1.02), (1.78, 0.58),
                                                                               (1.80, 0.84))], 'paint')   # the cowl
        side_box(b, H, sx, BODY_X - 0.08, BODY_X, 1.78, 2.50, 0.58, 0.82, 'paint')            # the sill
        b.solid(H, [(sx * x, s, z) for x in (BODY_X - 0.08, BODY_X) for s, z in ((2.46, 0.58), (2.46, 0.82), (2.70, 0.58),
                                                                               (2.70, TUB))], 'paint')    # the tub's nose
        side_box(b, H, sx, BODY_X - 0.08, BODY_X, 2.70, 3.98, 1.04, TUB, 'paint')                # over the tyre
        side_box(b, H, sx, BODY_X - 0.08, BODY_X, 3.86, 3.98, 0.58, 1.04, 'paint')
        side_box(b, H, sx, 0.64, 0.69, 2.70, 3.86, 0.58, 1.04, 'paint2')                       # the wheel well's wall
        side_box(b, H, sx, 0.64, BODY_X, 2.70, 3.86, 1.00, 1.04, 'paint2')                     # and its roof, closed
        side_box(b, H, sx, BODY_X - 0.10, BODY_X + 0.01, 1.80, 3.98, TUB - 0.04, TUB, 'paint2')  # the top's edge
    b.box(H, -BODY_X, BODY_X, 3.92, 3.99, 0.58, TUB, 'paint')                                 # the tail
    # the hatch on its left half, its outline and handle, as the sheet's back view
    b.box(H, 0.13, 0.65, 3.99, 4.01, 0.72, 1.39, 'paint2')
    b.box(H, 0.16, 0.62, 4.00, 4.02, 0.75, 1.36, 'paint')
    b.box(H, 0.44, 0.62, 4.01, 4.06, 1.09, 1.15, 'steel')
    for sx in (1, -1):
        b.cyl(H, sx * 0.76, 4.00, 0.80, 0.075, 0.03, 'red', axis='Y', sides=10)              # the two red tail lamps
        side_box(b, H, sx, 0.35, 0.65, 3.95, 4.10, 0.50, 0.66, 'paint2')                      # the rear bumpers


def cab(b):
    """The steering wheel on the left, the two front seats and their backs, the benches along the tub's sides, the
    mirrors on their arms."""
    H = 'HULL'
    b.beam(H, (0.44, 1.66, 1.02), (0.44, 1.92, 1.22), 0.06, 'gunmetal')
    b.cyl(H, 0.44, 1.94, 1.24, 0.17, 0.04, 'gunmetal', axis='Y', sides=8)
    for sx in (1, -1):
        side_box(b, H, sx, 0.18, 0.71, 2.10, 2.45, FLOOR, 0.86, 'rope')                         # the seats, brown
        b.solid(H, [(sx * x, s, z) for x in (0.22, 0.67) for s, z in ((2.40, 0.86), (2.54, 0.86), (2.56, 1.42), (2.68, 1.42))],
                'rope')
        side_box(b, H, sx, 0.53, 0.82, 2.78, 3.85, FLOOR, 0.92, 'paint')                        # the benches, the body's
        b.beam(H, (sx * 0.86, 1.50, 1.22), (sx * 1.02, 1.46, 1.32), 0.04, 'steel')
        side_box(b, H, sx, 0.98, 1.08, 1.42, 1.50, 1.28, 1.48, 'paint2')


def spare(b):
    """The spare wheel on the tail, on its bracket, off to the right as the sheet's back view."""
    H, x = 'HULL', -0.33
    b.cyl(H, x, 4.13, 1.13, TYRE_R, TYRE_W, 'rubber', axis='Y', sides=14)
    b.cyl(H, x, 4.13 + TYRE_W / 2, 1.13, RIM_R, 0.02, 'steel', axis='Y', sides=10)
    b.cyl(H, x, 4.14 + TYRE_W / 2, 1.13, 0.08, 0.02, 'paint2', axis='Y', sides=8)
    b.box(H, x - 0.08, x + 0.08, 3.99, 4.13, 1.04, 1.22, 'gunmetal')


def turret(b):
    """The post on its foot behind the seats, braced to the tub, the yoke at its top."""
    T = 'TURRET'
    b.cyl(T, 0.0, MOUNT_S, FLOOR + 0.02, 0.16, 0.04, 'gunmetal', axis='Z', sides=8)
    b.cyl(T, 0.0, MOUNT_S, (FLOOR + TRUNNION - 0.12) / 2, 0.075, TRUNNION - 0.12 - FLOOR, 'gunmetal', axis='Z', sides=8)
    b.beam(T, (0.0, MOUNT_S + 0.03, 1.62), (0.0, 3.34, TUB), 0.06, 'gunmetal')
    b.box(T, -0.12, 0.12, MOUNT_S - 0.05, MOUNT_S + 0.05, TRUNNION - 0.14, TRUNNION - 0.02, 'gunmetal')


def gun(b):
    """The heavy machine gun: the receiver, the spade grips, the finned jacket and the barrel, the carrying handle, the
    ammunition box on its left."""
    G = 'GUN'
    b.box(G, -0.08, 0.08, 2.94, 3.62, TRUNNION - 0.08, TRUNNION + 0.10, 'gunmetal')
    b.box(G, -0.05, 0.05, 3.62, 3.70, TRUNNION - 0.06, TRUNNION + 0.12, 'mud')
    b.cyl(G, 0.0, 2.70, TRUNNION + 0.01, 0.06, 0.48, 'gunmetal', axis='Y', sides=8)
    for q in (2.52, 2.64, 2.76, 2.88):
        b.cyl(G, 0.0, q, TRUNNION + 0.01, 0.075, 0.025, 'gunmetal', axis='Y', sides=8)
    b.cyl(G, 0.0, (MUZZLE_S + 2.46) / 2, TRUNNION + 0.01, 0.035, 2.46 - MUZZLE_S, 'gunmetal', axis='Y', sides=6)
    b.cyl(G, 0.0, MUZZLE_S + 0.04, TRUNNION + 0.01, 0.05, 0.08, 'gunmetal', axis='Y', sides=6)
    b.beam(G, (0.0, 2.66, TRUNNION - 0.06), (0.0, 2.66, TRUNNION - 0.22), 0.035, 'steel')
    b.beam(G, (0.0, 2.66, TRUNNION - 0.22), (0.0, 2.84, TRUNNION - 0.22), 0.035, 'steel')
    b.box(G, 0.08, 0.26, 2.98, 3.20, TRUNNION - 0.20, TRUNNION + 0.04, 'paint2')



def jeep(_second=False):
    if _second:
        return
    b = Jeep('alleato_jeep', LENB)
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            wheel(b, tag, sd, sx, s)
    front(b)
    wings(b)
    body(b)
    cab(b)
    spare(b)
    turret(b)
    gun(b)
    Y = lambda s: (s - LENB / 2) * K
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 1.9}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': [
        {'x': TYRE_X * K, 'y': TYRE_R * K, 'z': -Y(s), 'r': TYRE_R * K, 'w': TYRE_W * K, **({'steer': True} if tag == '01' else {})}
        for tag, s in AXLES]})
    out = [hull]
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, TYRE_R), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = TYRE_R * K
            out.append(t)
    tur = b.empty('TURRET', b.P(0, MOUNT_S, FLOOR), hull)
    g = b.empty('GUN', b.P(0, MOUNT_S, TRUNNION), tur)
    bpy.context.view_layer.update()
    out += [tur, g]
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    mimetica.dipingi(body_o, seed=5)
    out.append(body_o)
    out.append(b.join('TURRET', 'TURRET_body', tur.matrix_world.translation.copy(), tur))
    out.append(b.join('GUN', 'GUN_body', g.matrix_world.translation.copy(), g))
    out.append(b.empty('FX.muzzle', b.P(0, MUZZLE_S - 0.02, TRUNNION + 0.01), g))
    out.append(b.empty('FX.exhaust', b.P(-0.60, 3.98, 0.50), hull))
    b.export(out, BUDGET)


if __name__ == '__main__':
    jeep()
