"""Our half-track, by hand, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the Rats' rover
its sample): traced point by point on the director's construction sheet
references/concepts/alleato_semicingolato/alleato_semicingolato-c01.png (catalogo.toml alleato_semicingolato, step
m107); the first version (2026-12-21) summed it up in boxes.

Measured on the sheet against its 0-6 m bar (86.33 px a metre), the side view for the profile, the top, front and back
views for the widths (ricalco/alleato_semicingolato.toml places the views): 6.25 m from the front bumper to the back,
2.68 m wide over the track guards. The whole is drawn in the sheet's metres and scaled by K to the catalogue's 6.2 m.
- the armoured bonnet: the bumper and its shackles, the grille of six slots in the narrow nose, the square lamps, the
  bonnet widening back to the cab with its sloped flanks and the louvres, the wings over the steering tyres;
- the armoured cab: its section an octagon (the flanks lean in above the waist), the windscreen of two slits under
  their visors leaning back, the side windows, the door's handle, the mirrors on their arms, the ring on the roof;
- the open troop bay of the same section behind it, its walls leaning in at the top, the benches down its sides, the
  back wall leaning back and in with its door and steps;
- the tracks: the toothed sprocket in front, four road wheels on two bogies, the return roller, the idler behind,
  the guards over them;
- the heavy machine gun on its post on the ring: the receiver, the finned jacket, the barrel, the ammunition box.
The hulls' olive `paint` with the common spots (mimetica.py), the benches brown `rope`, the gun `gunmetal`; the
door outlined with its hinges, the skirt's seam and bolts, the air intake of five slats, the mirrors on short arms.
Steering tyres: ruote.py, the rover's.

The riders' floor stays where config/game.toml [infantry.ride.floor_m] htrack puts it (0.78 m in the model).

Out: assets/models/alleato_semicingolato.glb with the vehicle contract (src/presentation/vehicle_model.rs,
transport_view.rs): HULL (an empty, its extras: budget, collision, running), the pieces under it, TYRE.L.01/R.01
(steering), the tracks' WHEEL.L/R.01-04, SPROCKET.L/R and IDLER.L/R under the HULL and TRACK.SHOE at the root (the
game lays the shoes round them), TURRET on the ring with GUN on the cradle and FX.muzzle, FX.exhaust. Origin on the
ground at the middle of the length; Blender's frame, front -Y, x the half-track's left, metres. No wreck: the sheet
draws none.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_semicingolato.py -- export"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import mercanti_blindo as Bl
importlib.reload(Bl)
from mathutils import Vector
import ruote
import mimetica

LEN = 6.2                                     # the catalogue's length, metres
LENB = 6.25                                   # the sheet's, by its bar
K = LEN / LENB                                # the sheet's metres to the model's
TYRE_R, TYRE_W, TYRE_X, TYRE_S, RIM_R = 0.53, 0.44, 1.07, 0.88, 0.30
TRAVEL = 0.10                                 # the springs' travel (model metres)
# the tracks: four road wheels, the toothed sprocket in front, the idler behind (sheet metres)
WHEEL_R, WHEEL_SS, TRACK_X, TRACK_W, THICK, SHOE = 0.24, (3.73, 4.25, 4.75, 5.25), 1.07, 0.46, 0.06, 0.20
SPROCKET = (3.25, 0.67, 0.30)                 # from the front, up, radius
IDLER = (5.74, 0.65, 0.24)
FLOOR = 0.786                                 # the bay's floor (0.78 m in the model: config [infantry.ride.floor_m] htrack)
WAIST, LOW, TOP_X = 1.23, 1.09, 0.97          # the octagon: its half width at the waist, at the bottom, at the cab's roof
CAB_S0, ROOF, BAY_S0, BAY_TOP = 1.85, 2.37, 3.95, 2.02
RING_S, RING_R = 3.08, 0.56                   # the gun's ring on the cab's roof
POST_S, TRUNNION, MUZZLE_S = 2.68, 2.80, 1.17
BUDGET = 5000
FINE = 1.0                                    # the common spots' density divisor (mimetica.py)


class Track(Bl.Blindo):
    """The builder in the sheet's metres: every point, radius and thickness scaled by K."""

    def P(self, x, s, z):
        return Vector((x * K, (s - LENB / 2) * K, z * K))

    def cyl(self, part, x, s, z, r, depth, k, axis='X', sides=10):
        return super().cyl(part, x, s, z, r * K, depth * K, k, axis=axis, sides=sides)

    def beam(self, part, a, b, w, k, sides=4):
        return super().beam(part, a, b, w * K, k, sides=sides)


def side_box(b, part, sx, x0, x1, s0, s1, z0, z1, k):
    b.box(part, *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, k)


def plates(b, part, sx, x0, x1, line, k, t=0.07):
    """A wing as plates along `line` ((s, top) front to back), `t` thick, between x0 and x1 on the side sx: an arch is
    not convex, so one hull of its points would fill it."""
    for u, v in zip(line, line[1:]):
        b.solid(part, [(sx * x, s, z - d) for x in (x0, x1) for s, z in (u, v) for d in (0.0, t)], k)


def running(b):
    """The steering tyres; the road wheels, the sprocket with its teeth and the idler, each its own piece for the
    contract; the return rollers and the bogies on the hull; the guards over the tracks."""
    H = 'HULL'
    for sd, sx in (('L', 1), ('R', -1)):
        part = 'TYRE_%s01' % sd
        ruote.tyre(b.m, lambda: b._name(part), b.P(sx * TYRE_X, TYRE_S, TYRE_R), sx, TYRE_R * K, TYRE_W * K,
                   rim='paint', hub='paint2', rim_r=RIM_R * K, closed=False)
        for i, s in enumerate(WHEEL_SS):
            W = 'WHEELP_%s%02d' % (sd, i + 1)
            b.cyl(W, sx * TRACK_X, s, WHEEL_R + THICK, WHEEL_R, TRACK_W * 0.85, 'rubber', sides=10)
            b.cyl(W, sx * TRACK_X, s, WHEEL_R + THICK, WHEEL_R * 0.72, TRACK_W * 0.90, 'paint', sides=10)
            b.cyl(W, sx * TRACK_X, s, WHEEL_R + THICK, WHEEL_R * 0.28, TRACK_W * 0.95, 'paint2', sides=6)
        for nm, (s, z, r) in (('SPROCKETP', SPROCKET), ('IDLERP', IDLER)):
            W = '%s_%s' % (nm, sd)
            b.cyl(W, sx * TRACK_X, s, z, r * (0.86 if nm == 'SPROCKETP' else 1.0), TRACK_W * 0.75, 'paint', sides=10)
            b.cyl(W, sx * TRACK_X, s, z, r * 0.35, TRACK_W * 0.85, 'paint2', sides=6)
        s, z, r = SPROCKET
        for i in range(10):                                                                     # the sprocket's teeth
            a = 2 * math.pi * i / 10
            c, e = (s + math.cos(a) * r * 0.80, z + math.sin(a) * r * 0.80), (s + math.cos(a) * r, z + math.sin(a) * r)
            b.beam('SPROCKETP_%s' % sd, (sx * TRACK_X, *c), (sx * TRACK_X, *e), 0.08, 'paint')
        b.cyl(H, sx * TRACK_X, 4.50, 0.80, 0.11, TRACK_W * 0.6, 'paint', sides=8)                  # the return roller
        for s0 in (3.99, 5.00):                                                                 # the bogies
            side_box(b, H, sx, 0.74, TRACK_X + 0.12, s0 - 0.16, s0 + 0.16, 0.42, 0.62, 'paint2')
            side_box(b, H, sx, 0.74, TRACK_X - 0.10, s0 - 0.08, s0 + 0.08, 0.62, 1.00, 'paint2')
        side_box(b, H, sx, 0.74, 1.34, 2.85, 6.15, 1.00, 1.15, 'paint')                         # the guard
        side_box(b, H, sx, 0.80, 1.34, 6.00, 6.15, 0.76, 1.00, 'paint2')                        # its end
        side_box(b, H, sx, 1.30, 1.34, 2.85, 6.15, 0.94, 1.00, 'paint2')


def bonnet(b):
    """The bumper and its shackles, the engine narrow between the tyres, the bonnet over it widening to the cab, the
    grille, the lamps, the louvres, the wings over the tyres."""
    H = 'HULL'
    b.box(H, -1.05, 1.05, 0.0, 0.20, 0.64, 0.86, 'paint2')                                     # the bumper
    for sx in (1, -1):
        b.solid(H, [(sx * x, s, z) for x, s in ((1.05, 0.0), (1.10, 0.20), (0.95, 0.24)) for z in (0.64, 0.86)], 'paint2')
        side_box(b, H, sx, 0.47, 0.57, -0.05, 0.0, 0.60, 0.76, 'gunmetal')                    # the shackles
    b.box(H, -0.75, 0.75, 0.20, CAB_S0, 0.45, 1.06, 'paint2')                                  # the engine
    b.box(H, -0.52, 0.52, 0.18, 0.30, 0.86, 1.48, 'gunmetal')                                  # the grille
    for i in range(6):
        z = 0.92 + i * 0.093
        b.box(H, -0.48, 0.48, 0.16, 0.19, z, z + 0.045, 'paint')
    # the bonnet narrowing to the nose (the sheet's top view: 0.55 m a side at the nose, 0.92 at the cab on its top,
    # its flanks out to the waist at the cab), the wings standing apart from it over the tyres
    b.sym(H, [(0.76, 0.28, 1.05), (0.80, 0.32, 1.30), (0.55, 0.44, 1.60), (0.92, CAB_S0, 1.83), (WAIST, CAB_S0, 1.29),
              (1.00, CAB_S0, 1.05)], 'paint')
    b.box(H, -0.45, 0.45, 0.72, 1.50, 1.62, 1.72, 'paint2')                                    # its raised panel
    flank = lambda s, z: 1.00 + (s - 0.30) / (CAB_S0 - 0.30) * 0.23 - (z - 1.30) * 0.40   # the flank's x, about
    for sx in (1, -1):
        side_box(b, H, sx, 0.84, 1.02, 0.50, 0.66, 1.29, 1.47, 'gunmetal')                    # the lamps, on the wings
        side_box(b, H, sx, 0.87, 0.99, 0.48, 0.50, 1.31, 1.45, 'lens')
        # the air intake on the flank: a dark frame and five slats standing across it
        s0, s1, z0, z1 = 1.33, 1.72, 1.38, 1.60
        x = flank((s0 + s1) / 2, (z0 + z1) / 2)
        b.solid(H, [(sx * (x + d), s, z) for s in (s0, s1) for z in (z0, z1) for d in (-0.02, 0.025)], 'gunmetal')
        for i in range(5):
            s = s0 + 0.045 + i * (s1 - s0 - 0.09) / 4
            b.solid(H, [(sx * (x + d), s + e, z) for e in (-0.018, 0.018) for z in (z0 + 0.02, z1 - 0.02)
                        for d in (0.0, 0.045)], 'paint')
        plates(b, H, sx, 1.02, 1.27, ((0.30, 1.05), (0.53, 1.29), (1.21, 1.29), (1.85, 0.62)), 'paint')   # the wing


def cab(b):
    """The cab: its octagon leaning back to the windscreen at the front and down to the bay at the back, the low skirt
    in front of the tracks, the slits and their visors, the side windows, the handle, the mirrors, the ring."""
    H = 'HULL'
    pts = []
    for sx in (1, -1):
        pts += [(sx * 1.00, CAB_S0, 1.15), (sx * 1.00, CAB_S0, 1.83), (sx * WAIST, 2.05, 1.64), (sx * WAIST, 2.05, 1.83),
                (sx * LOW, 2.05, 1.15), (sx * TOP_X, 2.15, ROOF), (sx * TOP_X, 3.75, ROOF), (sx * LOW, BAY_S0, 1.15),
                (sx * WAIST, BAY_S0, 1.64), (sx * 1.06, BAY_S0, BAY_TOP)]
    b.solid(H, pts, 'paint')
    b.box(H, -LOW, LOW, CAB_S0, 2.85, 0.59, 1.15, 'paint')                                     # the skirt
    up = lambda z: CAB_S0 + (z - 1.83) * 0.30 / 0.54 - 0.015                                    # the windscreen's face
    for x0, x1 in ((-0.79, -0.06), (0.08, 0.80)):
        b.solid(H, [(x, up(z) + d, z) for x in (x0, x1) for z in (1.91, 2.14) for d in (0.0, 0.03)], 'glass')
        b.solid(H, [(x, up(z) + d, z) for x in (x0 - 0.03, x1 + 0.03) for z in (2.14, 2.24) for d in (-0.08, 0.03)],
                'paint2')
    side = lambda z: WAIST - (z - 1.83) * (WAIST - TOP_X) / (ROOF - 1.83) + 0.012               # the flank above the waist
    for sx in (1, -1):
        b.solid(H, [(sx * (side(z) + d), s, z) for s in (2.19, 2.75) for z in (1.86, 2.13) for d in (0.0, 0.02)], 'glass')
        side_box(b, H, sx, WAIST, WAIST + 0.03, 2.48, 2.72, 1.62, 1.68, 'steel')               # the handle
        # the door's outline, its hinges; the skirt's plate seam and the bolts that give the scale
        for s0, s1, z0, z1 in ((2.00, 2.035, 1.09, 1.82), (2.90, 2.935, 1.09, 1.82), (2.00, 2.935, 1.09, 1.125)):
            side_box(b, H, sx, WAIST, WAIST + 0.02, s0, s1, z0, z1, 'gunmetal')
        for z in (1.20, 1.62):
            side_box(b, H, sx, WAIST, WAIST + 0.05, 1.96, 2.03, z - 0.05, z + 0.05, 'paint2')
        side_box(b, H, sx, LOW, LOW + 0.02, CAB_S0, 2.85, 0.94, 0.97, 'gunmetal')
        for s in (1.98, 2.30, 2.62):
            side_box(b, H, sx, LOW, LOW + 0.035, s - 0.025, s + 0.025, 0.89, 0.93, 'steel')
        for s in (2.10, 2.50, 2.82):
            side_box(b, H, sx, WAIST, WAIST + 0.035, s - 0.025, s + 0.025, 1.60, 1.64, 'steel')
        b.beam(H, (sx * 1.13, 2.10, 1.98), (sx * 1.27, 2.06, 1.98), 0.035, 'steel')            # the mirror's short arm
        side_box(b, H, sx, 1.25, 1.34, 1.98, 2.06, 1.83, 2.11, 'gunmetal')
    b.cyl(H, 0.0, RING_S, ROOF + 0.05, RING_R, 0.10, 'paint2', axis='Z', sides=14)             # the ring


def bay(b):
    """The open bay behind the cab: its walls of the cab's section, leaning in at the top to a lip, the floor, the
    benches, the back wall leaning back and in, its door and steps; the hull under it between the tracks."""
    H = 'HULL'
    S1 = 6.07
    for sx in (1, -1):
        b.solid(H, [(sx * x, s, z) for s in (BAY_S0, S1) for x, z in ((LOW, 1.15), (WAIST, 1.64), (LOW - 0.06, 1.15),
                                                                      (WAIST - 0.06, 1.64))], 'paint')
        b.solid(H, [(sx * x, s, z) for s in (BAY_S0, S1) for x, z in ((WAIST, 1.64), (1.06, BAY_TOP), (WAIST - 0.06, 1.64),
                                                                      (0.95, BAY_TOP))], 'paint')
        side_box(b, H, sx, 0.97, 1.03, BAY_S0, S1, FLOOR, 1.15, 'paint2')                      # the wall's inside
        side_box(b, H, sx, 0.54, 0.92, 3.94, 5.96, FLOOR, 1.22, 'rope')                        # the bench, brown
        for s0, s1 in ((3.96, 4.92), (5.00, 5.94)):
            b.solid(H, [(sx * x, s, z) for s in (s0, s1) for x, z in ((0.86, 1.22), (0.95, 1.22), (0.95, 1.72),
                                                                      (0.90, 1.72))], 'rope')      # its backs
    b.box(H, -1.03, 1.03, BAY_S0, S1, FLOOR - 0.06, FLOOR, 'paint2')                           # the floor
    b.box(H, -1.03, 1.03, S1 - 0.02, 6.14, FLOOR - 0.06, 1.17, 'paint2')                       # the back wall's foot, closed
    back = {1.15: 6.13, 1.64: 6.25, BAY_TOP: 6.11}
    b.solid(H, [(sx * x, back[z] - d, z) for sx in (1, -1) for x, z in ((LOW, 1.15), (WAIST, 1.64), (1.06, BAY_TOP))
                for d in (0.0, 0.08)], 'paint')                                                 # the back wall
    b.box(H, -0.74, 0.74, 2.80, 6.13, 0.40, FLOOR, 'paint2')                                   # the hull under it
    b.solid(H, [(x, s, z) for x in (-0.65, 0.65) for s, z in ((6.135, 1.12), (6.25, 1.64), (6.13, 1.88), (6.16, 1.12),
                                                              (6.27, 1.64), (6.15, 1.88))], 'paint2')   # the door
    for sx in (1, -1):
        side_box(b, H, sx, 0.45, 0.65, 6.13, 6.22, 0.85, 1.00, 'steel')                       # the steps
        side_box(b, H, sx, 0.50, 0.65, 6.20, 6.26, 1.45, 1.52, 'steel')                       # the door's hinges
    b.box(H, -0.30, 0.30, 6.13, 6.20, 0.40, 0.65, 'gunmetal')                                  # the axle's housing


def turret(b):
    """The post on the ring, its yoke."""
    T = 'TURRET'
    b.box(T, -0.10, 0.10, POST_S - 0.10, POST_S + 0.10, ROOF + 0.10, TRUNNION - 0.12, 'gunmetal')
    b.box(T, -0.14, 0.14, POST_S - 0.08, POST_S + 0.08, TRUNNION - 0.14, TRUNNION - 0.04, 'gunmetal')


def gun(b):
    """The heavy machine gun: the receiver, the spade grips, the finned jacket and the barrel, the flash hider, the
    ammunition box on its left."""
    G = 'GUN'
    b.box(G, -0.09, 0.09, 2.46, 3.18, TRUNNION - 0.08, TRUNNION + 0.12, 'gunmetal')
    b.box(G, -0.06, 0.06, 3.18, 3.28, TRUNNION - 0.05, TRUNNION + 0.12, 'mud')
    b.cyl(G, 0.0, 2.25, TRUNNION + 0.02, 0.07, 0.42, 'gunmetal', axis='Y', sides=8)
    for q in (2.10, 2.22, 2.34):
        b.cyl(G, 0.0, q, TRUNNION + 0.02, 0.085, 0.03, 'gunmetal', axis='Y', sides=8)
    b.cyl(G, 0.0, (MUZZLE_S + 2.04) / 2, TRUNNION + 0.02, 0.04, 2.04 - MUZZLE_S, 'gunmetal', axis='Y', sides=6)
    b.cyl(G, 0.0, MUZZLE_S + 0.05, TRUNNION + 0.02, 0.06, 0.10, 'gunmetal', axis='Y', sides=6)
    b.box(G, 0.12, 0.42, 2.48, 2.74, TRUNNION - 0.16, TRUNNION + 0.10, 'paint2')



def semicingolato(_second=False):
    if _second:
        return
    b = Track('alleato_semicingolato', LENB)
    running(b)
    bonnet(b)
    cab(b)
    bay(b)
    turret(b)
    gun(b)
    Z = lambda s: -(s - LENB / 2) * K
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 3.2}
    hull['running'] = json.dumps({
        'wheelR': WHEEL_R * K, 'trackX': TRACK_X * K, 'sprocket': [Z(SPROCKET[0]), SPROCKET[1] * K, SPROCKET[2] * K],
        'idler': [Z(IDLER[0]), IDLER[1] * K, IDLER[2] * K], 'shoe': SHOE * K, 'thick': THICK * K, 'travel': TRAVEL,
        'tyres': [{'x': TYRE_X * K, 'y': TYRE_R * K, 'z': Z(TYRE_S), 'r': TYRE_R * K, 'w': TYRE_W * K, 'steer': True}]})
    out = [hull]
    for sd, sx in (('L', 1), ('R', -1)):
        t = b.join('TYRE_%s01' % sd, 'TYRE.%s.01' % sd, b.P(sx * TYRE_X, TYRE_S, TYRE_R), hull)
        t['steer'] = 1; t['r'] = TYRE_R * K
        out.append(t)
        for i, s in enumerate(WHEEL_SS):
            out.append(b.join('WHEELP_%s%02d' % (sd, i + 1), 'WHEEL.%s.%02d' % (sd, i + 1),
                              b.P(sx * TRACK_X, s, WHEEL_R + THICK), hull))
        for nm, (s, z, r) in (('SPROCKET', SPROCKET), ('IDLER', IDLER)):
            out.append(b.join('%sP_%s' % (nm, sd), '%s.%s' % (nm, sd), b.P(sx * TRACK_X, s, z), hull))
    tur = b.empty('TURRET', b.P(0, RING_S, ROOF + 0.10), hull)
    g = b.empty('GUN', b.P(0, POST_S, TRUNNION), tur)
    out += [tur, g]
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    mimetica.dipingi(body_o, seed=4, fine=FINE)
    out.append(body_o)
    out.append(b.join('TURRET', 'TURRET_body', tur.matrix_world.translation.copy(), tur))
    out.append(b.join('GUN', 'GUN_body', g.matrix_world.translation.copy(), g))
    # one track shoe at the root: the game lays it round the wheels (vehicle_model.rs lay_shoes)
    shoe = b.m.box('TRACK.SHOE', -TRACK_W * K / 2, TRACK_W * K / 2, -SHOE * K * 0.45, SHOE * K * 0.45, -THICK * K / 2,
                   THICK * K / 2, 'track')
    shoe.name = shoe.data.name = 'TRACK.SHOE'
    out.append(shoe)
    out.append(b.empty('FX.muzzle', b.P(0, MUZZLE_S - 0.02, TRUNNION + 0.02), g))
    out.append(b.empty('FX.exhaust', b.P(-0.80, 1.70, 1.80), hull))
    b.export(out, BUDGET)


if __name__ == '__main__':
    semicingolato()
