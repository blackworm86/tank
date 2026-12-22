"""The Merchants' road-train tractor, redone on 2026-12-22 by the vehicles' procedure (design/procedura-veicoli.md, the
Rats' rover its sample): traced point by point on the Studio's construction sheet
references/concepts/mercanti_autotreno/mercanti_autotreno-c01.png; no Meshy. The first version (mercanti_autotreno.py's
motrice) summed it up in boxes.

Measured on the sheet against its 0-14 m bar (47.9 px a metre), the side view for the profile, the front view for the
widths (ricalco/mercanti_motrice.toml places the views):
- from the plough's tip 6.62 m to the frame's end, the coupling's pin at 6.92 m and 0.88 m up (caravan.rs PIN_M keeps
  it 3.52 m behind the middle of LEN, 6.8 m); the axles 1.49, 4.42 and 5.88 m back, the tyres 0.62 m in radius;
- the cab's roof at 3.02 m, 2.4 m wide at its sides and 1.9 m at the roof; the tyres 3.1 m across, the fenders 3.08;
- the plough a steel V on two arms, its foot ahead, its worn lower band light; a long hood narrowing to its face
  (1.6 m) with its chamfered top, the slatted grille, an intake of six slats on each side; flat-topped wings over
  the front wheels standing apart from it, their noses set back with the corner cut, the lamps on them;
- the cab's front leaning back under two louvred windscreens, a door with its louvred window and the coin (a white
  ring and a white heart on the purple), a slit window behind, a grab bar, the grey mirrors on their arms; behind
  the cab an air drum with the thin whip antenna (left) and the exhaust stack (right); the fuel tanks between the
  axles;
- one long flare over both rear wheels, the deck on it: a brown crate (`flegno`) with two kegs lying across, the
  locker at the tail;
- on the roof, a little right of the middle, the ring mount: the pedestal, the shield of two plates with the gap for
  the barrel, the machine gun with its finned jacket and ammunition box.
Purple `mviola`, dark `mporpora` outlines and chassis, steel `steel` plough, grille and rims, `gunmetal` gun, white
`mtela` coin. Wheels: ruote.py.

Out: assets/models/mercanti_motrice.glb and _distrutta, as the sheet's strip draws it: the tyres burnt off and the
truck down on its rims, burnt face by face (brucia.py), the windows broken, the gun drooping on its mount, the drum's
snorkel bent. The contract as before: HULL (extras: budget, collision, running), TYRE.L/R.01 (steering), .02, .03, TURRET
with GUN on the trunnions, ANT.1, FX.muzzle, FX.exhaust, FX.hitch. Origin on the ground in the middle of LEN;
Blender's frame, front -Y, x the truck's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_motrice.py -- [export]"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import mercanti_blindo as Bl
importlib.reload(Bl)
import bpy
from mathutils import Vector
import ruote
import brucia
import mercanti_rimorchio as R
importlib.reload(R)

L1 = A.L1
LEN = A.T_LEN                                   # 6.8: the pin's place behind the middle is caravan.rs PIN_M
HITCH = A.HITCH                                 # (6.92, 0.88)
TYRE_R, TYRE_W, TYRE_X, RIM_R = 0.62, 0.50, 1.30, 0.35
AXLES = (('01', 1.49), ('02', 4.42), ('03', 5.88))
WELL = TYRE_R * 2 + A.TRAVEL + 0.03            # the wings' underside over the tyres at full travel
FRAME_END = 6.62
HOOD0, HOOD_Z0, HOOD_Z1, HOOD_TOP = 0.55, 1.12, 2.08, 2.29
HOOD_X0 = 0.80                                  # the hood's half width at its face: it narrows ahead of the wings
NOSE = 0.80                                     # the wings' noses stand back from the hood's face
SCREEN0, SCREEN1 = (2.12, 2.29), (2.42, 2.92)   # the windscreen's foot and top (s, z)
CAB_X, CAB_XR, CAB_BEVEL, ROOF, CAB_END = 1.20, 0.95, 2.75, 3.02, 4.47
WING_X = 1.54
FLARE = (3.67, 3.91, 6.41, FRAME_END)           # the rear flare: foot ahead, top ahead, top behind, foot behind
DECK = 1.46
RING_X, RING_S, RING_R = -0.30, 3.74, 0.50
GUN_S, TRUNNION, MUZZLE_S = 3.22, 3.52, 1.34
DROP = TYRE_R - RIM_R - 0.02
BUDGET = 5000


def wheel(b, tag, sd, sx, s):
    part = 'TYRE_%s%s' % (sd, tag)
    name = lambda: b._name(part)
    if b.burnt:
        c = b.P(sx * TYRE_X, s, RIM_R + 0.02)
        ruote.tyre(b.m, name, c, sx, TYRE_R, TYRE_W, keep=lambda i: False, rim='gunmetal', hub='mud', rim_r=RIM_R, closed=False)
        b.m.cyl(name(), tuple(c), RIM_R + 0.02, TYRE_W * 0.5, 'gunmetal', axis='X', sides=10)
        return RIM_R + 0.02
    ruote.tyre(b.m, name, b.P(sx * TYRE_X, s, TYRE_R), sx, TYRE_R, TYRE_W, rim='steel', hub='bare', rim_r=RIM_R, closed=False)
    return TYRE_R


def side_box(b, part, sx, x0, x1, s0, s1, z0, z1, k):
    """A box on the side `sx` between |x| x0 and x1."""
    b.box(part, *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, k)


def plough(b):
    """The plough: a steel V, its tip ahead and its foot forward of its top, on two arms to the frame."""
    H = 'HULL'
    lean, t = 0.36, 0.07
    for sx in (1, -1):
        b.solid(H, [(sx * x, s + lean * f + d, z) for x, s in ((0.0, -0.06), (1.50, 0.34)) for d in (0.0, t)
                    for f, z in ((0.0, 0.30), (1.0, 1.16))], 'steel')
        b.solid(H, [(sx * x, s + lean + d, z) for x, s in ((0.0, -0.06), (1.50, 0.34)) for d in (0.0, t + 0.03)
                    for z in (1.12, 1.20)], 'steel')                                      # the top's lip
        b.solid(H, [(sx * x, s + lean * f - 0.012, z) for x, s in ((0.0, -0.06), (1.50, 0.34))
                    for f, z in ((0.0, 0.30), (0.30, 0.56)) for _ in (0,)]
                + [(sx * x, s + lean * f + 0.01, z) for x, s in ((0.0, -0.06), (1.50, 0.34))
                   for f, z in ((0.0, 0.30), (0.30, 0.56))], 'gunmetal' if b.burnt else 'bare')   # the worn lower band
        b.beam(H, (sx * 0.62, 0.40, 0.72), (sx * 0.62, 0.95, 0.72), 0.15, 'gunmetal')
        b.beam(H, (sx * 0.62, 0.48, 0.98), (sx * 0.62, 0.95, 0.80), 0.10, 'gunmetal')


def chassis(b):
    """The frame's rails, the dark nose under the hood, the axles and the differentials, the rear frame and the
    coupling."""
    H = 'HULL'
    b.box(H, -0.48, 0.48, 0.70, FRAME_END, 0.50, 0.86, 'mporpora')
    b.box(H, -HOOD_X0, HOOD_X0, HOOD0 + 0.05, 0.95, 0.70, HOOD_Z0, 'mporpora')
    b.box(H, -0.30, 0.30, FRAME_END - 0.02, FRAME_END + 0.08, 0.66, 1.06, 'mporpora')       # the tail plate
    b.beam(H, (0.0, FRAME_END + 0.06, HITCH[1]), (0.0, HITCH[0] - 0.06, HITCH[1]), 0.14, 'gunmetal', sides=6)
    b.cyl(H, 0.0, HITCH[0], HITCH[1], 0.11, 0.18, 'gunmetal', axis='Z', sides=8)


def hood(b):
    """The hood: its chamfered top rising to the windscreen, its face with the grille, the raised panel on top, the
    louvres along its sides."""
    H = 'HULL'
    b.sym(H, [(HOOD_X0, HOOD0, HOOD_Z0), (HOOD_X0, HOOD0, 1.90), (0.50, HOOD0 + 0.02, HOOD_Z1),
              (CAB_X - 0.02, SCREEN0[0] + 0.02, HOOD_Z0), (CAB_X - 0.02, SCREEN0[0] + 0.02, 2.04),
              (0.62, SCREEN0[0] + 0.02, HOOD_TOP)], 'mviola')
    lift = lambda s: HOOD_Z1 + (HOOD_TOP - HOOD_Z1) * (s - HOOD0) / (SCREEN0[0] - HOOD0)
    b.sym(H, [(x, s, lift(s) + dz) for x in (0.0, 0.50) for s in (0.85, 1.78) for dz in (-0.03, 0.04)], 'mviola')
    b.box(H, -0.60, 0.60, HOOD0 - 0.02, HOOD0 + 0.01, 1.15, 1.84, 'mporpora')                  # the grille's frame
    for i in range(7):
        z = 1.21 + i * 0.087
        b.box(H, -0.53, 0.53, HOOD0 - 0.04, HOOD0 - 0.01, z, z + 0.045, 'steel')
    side_x = lambda s: HOOD_X0 + (CAB_X - 0.02 - HOOD_X0) * (s - HOOD0) / (SCREEN0[0] - HOOD0)
    for sx in (1, -1):                                                 # the intake on each side: slats over its dark well
        b.solid(H, [(sx * (side_x(s) + e), s, z) for s in (1.05, 1.92) for z in (1.58, 1.98) for e in (-0.01, 0.012)],
                'mporpora')
        for i in range(6):
            s = 1.12 + i * 0.14
            b.solid(H, [(sx * (side_x(q) + e), q, z) for q in (s, s + 0.05) for z in (1.61, 1.95) for e in (0.0, 0.025)],
                    'mviola')


def wings(b, burnt):
    """The flat-topped wings over the front wheels with their noses, the lamps on them; the long flare over the rear
    wheels and the deck on it."""
    H = 'HULL'
    for sx in (1, -1):
        b.solid(H, [(sx * x, s, z) for x, s in ((0.98, NOSE), (WING_X - 0.16, NOSE), (WING_X, NOSE + 0.16), (0.98, 0.97),
                                                 (WING_X, 0.97)) for z in (1.10, 1.52)], 'mviola')    # the nose, its corner cut
        b.solid(H, [(sx * x, s, z) for x in (0.98, WING_X) for s, z in ((0.97, WELL), (0.97, 1.52), (2.17, WELL),
                                                                        (2.17, 1.52))], 'mviola')            # the wing
        b.solid(H, [(sx * x, s, z) for x in (CAB_X - 0.05, WING_X - 0.04) for s, z in ((2.17, WELL), (2.17, 1.52),
                                                                                       (2.36, 1.15), (2.36, 1.28))], 'mviola')
        side_box(b, H, sx, WING_X - 0.02, WING_X + 0.01, NOSE + 0.16, 2.20, 1.10, 1.17, 'mporpora')  # the edge's line
        b.cyl(H, sx * 1.15, NOSE - 0.01, 1.36, 0.15, 0.05, 'gunmetal', axis='Y', sides=8)           # the lamps
        if not burnt:
            b.cyl(H, sx * 1.15, NOSE - 0.035, 1.36, 0.115, 0.03, 'bare', axis='Y', sides=8)
        # the rear flare: its sloped ends down to the feet, the flat top over both wheels
        f0, t0, t1, f1 = FLARE
        for (sa, za), (sb, zb) in (((f0, 1.11), (t0, DECK)), ((t1, DECK), (f1, 1.11))):
            b.solid(H, [(sx * x, s, z + dz) for x in (0.96, 1.46) for (s, z) in ((sa, za), (sb, zb)) for dz in (-0.12, 0.0)],
                    'mviola')
        b.solid(H, [(sx * x, s, z) for x in (0.96, 1.46) for s in (t0, t1) for z in (DECK - 0.12, DECK)], 'mviola')
        side_box(b, H, sx, 1.45, 1.475, t0, t1, DECK - 0.11, DECK - 0.05, 'mporpora')
    b.box(H, -0.97, 0.97, CAB_END - 0.05, FRAME_END, 0.86, DECK, 'mporpora')                    # the deck's body
    b.box(H, -1.0, 1.0, CAB_END - 0.05, FRAME_END, DECK - 0.04, DECK, 'mviola')


def cab(b):
    """The cab: its sides upright to the bevel, the roof, the windscreen leaning back, the rear face."""
    H = 'HULL'
    s_bevel = SCREEN0[0] + (SCREEN1[0] - SCREEN0[0]) * (CAB_BEVEL - SCREEN0[1]) / (SCREEN1[1] - SCREEN0[1])
    b.sym(H, [(CAB_X, SCREEN0[0], 1.15), (CAB_X, SCREEN0[0], SCREEN0[1]), (CAB_X, s_bevel, CAB_BEVEL),
              (CAB_XR, SCREEN1[0] + 0.03, ROOF), (CAB_XR, CAB_END - 0.12, ROOF), (CAB_X, CAB_END, CAB_BEVEL),
              (CAB_X, CAB_END, 1.15)], 'mviola')
    b.box(H, -CAB_X - 0.01, CAB_X + 0.01, CAB_END - 0.02, CAB_END + 0.01, 1.40, 1.50, 'mporpora')    # the step's line


def screens(b, burnt):
    """The two windscreens on the leaning front, each a louvre of five slats over its glass in a dark frame."""
    H = 'HULL'
    (sa, za), (sb, zb) = SCREEN0, SCREEN1
    n = Vector((-(zb - za), sb - sa)).normalized() * 0.02
    on = lambda xa, xb, fa, fb, o0, o1, k: b.solid(H, [
        (x, sa + (sb - sa) * f + n.x * o, za + (zb - za) * f + n.y * o)
        for x in (xa, xb) for f in (fa, fb) for o in (o0, o1)], k)
    for sx in (1, -1):
        xa, xb = sorted((sx * 0.06, sx * 1.04))
        on(xa, xb, 0.06, 0.92, -0.5, 1.0, 'mporpora')
        on(xa + 0.05, xb - 0.05, 0.14, 0.84, 1.0, 1.3, 'rubber' if burnt else 'glass')
        if burnt and sx == 1:                                  # the left louvre torn off
            continue
        for i in range(5):
            f = 0.16 + i * 0.14
            on(xa + 0.06, xb - 0.06, f, f + 0.06, 1.3, 2.4, 'mviola')


def cab_sides(b, burnt):
    """Each side: the door in its dark outline, its louvred window, hinges and handle, the coin on it; the slit window
    behind; the grab bar; the mirror on its arm."""
    H = 'HULL'
    d0, d1, foot, top = 2.36, 3.39, 1.28, 2.86
    for sx in (1, -1):
        side_box(b, H, sx, CAB_X - 0.005, CAB_X + 0.014, d0 - 0.04, d1 + 0.04, foot - 0.04, top + 0.03, 'mporpora')
        b.solid(H, [(sx * (CAB_X + 0.014 + e), s, z) for s in (d0, d1) for z in (foot, top) for e in (0.0, 0.022)], 'mviola')
        w0, w1, wz0, wz1 = 2.60, 3.30, 2.22, 2.67
        side_box(b, H, sx, CAB_X + 0.036, CAB_X + 0.046, w0 - 0.03, w1 + 0.03, wz0 - 0.03, wz1 + 0.03, 'mporpora')
        side_box(b, H, sx, CAB_X + 0.046, CAB_X + 0.052, w0, w1, wz0, wz1, 'rubber' if burnt else 'glass')
        if not burnt:
            for i in range(3):
                z = wz0 + 0.08 + i * 0.13
                side_box(b, H, sx, CAB_X + 0.052, CAB_X + 0.07, w0 + 0.03, w1 - 0.03, z, z + 0.04, 'mporpora')
        for z in (1.62, 2.38):                                                                   # the hinges
            side_box(b, H, sx, CAB_X + 0.03, CAB_X + 0.07, d0 - 0.05, d0 + 0.07, z, z + 0.12, 'steel')
        side_box(b, H, sx, CAB_X + 0.036, CAB_X + 0.08, 3.18, 3.33, 2.06, 2.11, 'steel')        # the handle
        R.ring_x(b, H, sx * (CAB_X + 0.036), sx, 2.92, 1.77, 0.24, 0.18, 0.012,
                 'canvas2' if burnt else 'mtela')                       # the coin: a white ring, purple, a white heart
        b.cyl(H, sx * (CAB_X + 0.042), 2.92, 1.77, 0.08, 0.02, 'canvas2' if burnt else 'mtela', axis='X', sides=8)
        side_box(b, H, sx, CAB_X - 0.005, CAB_X + 0.014, 3.73, 4.26, 2.43, 2.66, 'mporpora')   # the slit window
        side_box(b, H, sx, CAB_X + 0.014, CAB_X + 0.026, 3.77, 4.22, 2.47, 2.62, 'rubber' if burnt else 'glass')
        side_box(b, H, sx, CAB_X + 0.01, CAB_X + 0.06, 3.60, 3.65, 1.62, 2.42, 'steel')    # the grab bar
        # the mirror on its arm from the cab's front corner
        b.beam(H, (sx * CAB_X, 2.30, 2.62), (sx * 1.56, 2.26, 2.62), L1 * 0.45, 'steel')
        b.beam(H, (sx * 1.56, 2.26, 2.62), (sx * 1.56, 2.26, 2.20), L1 * 0.45, 'steel')
        b.box(H, *sorted((sx * 1.50, sx * 1.64)), 2.21, 2.31, 2.24, 2.68, 'steel')


def tanks(b):
    """The fuel tanks between the front wing and the rear flare, strapped, a step plate on them."""
    H = 'HULL'
    for sx in (1, -1):
        b.cyl(H, sx * 0.98, 2.93, 0.82, 0.29, 1.06, 'steel', axis='Y', sides=8)
        side_box(b, H, sx, 0.90, 1.30, 2.45, 3.41, 1.11, 1.15, 'gunmetal')


def behind_cab(b, burnt):
    """The air drum (left) with the antenna's foot and the exhaust stack (right) behind the cab; the crate with its
    barrel lying across; the locker at the tail, its lid and handles."""
    H = 'HULL'
    b.cyl(H, 0.86, 4.62, 2.70, 0.16, 0.92, 'gunmetal', axis='Z', sides=10)                   # the air drum
    b.cyl(H, 0.86, 4.62, 3.18, 0.10, 0.04, 'gunmetal', axis='Z', sides=8)
    b.beam(H, (0.86, 4.62, 2.24), (0.86, CAB_END + 0.01, 2.10), 0.08, 'rubber')
    b.cyl(H, -0.86, 4.62, 2.66, 0.11, 1.0, 'gunmetal', axis='Z', sides=8)                    # the exhaust stack
    if burnt:                                                                                  # the drum's snorkel bent
        b.beam(H, (0.86, 4.62, 3.16), (0.86, 4.66, 3.55), 0.10, 'gunmetal', sides=6)
        b.beam(H, (0.86, 4.66, 3.55), (0.86, 4.50, 3.68), 0.10, 'gunmetal', sides=6)
    for sx in (1, -1):
        b.beam(H, (sx * 0.86, CAB_END, 2.4), (sx * 0.86, 4.62, 2.4), 0.06, 'steel')
    wood = 'fruggine' if burnt else 'flegno'
    b.box(H, -0.60, 0.60, 4.55, 5.24, DECK, 1.84, wood)                                       # the crate
    for x in (-0.57, 0.57):
        b.box(H, x - 0.035, x + 0.035, 4.54, 5.25, DECK, 1.85, 'mud')
    for s in (4.73, 5.05):                                                                     # two kegs lying across
        b.cyl(H, 0.0, s, 1.84 + 0.155, 0.155, 1.10, 'rubber' if burnt else 'flegno', axis='X', sides=8)
    b.box(H, -0.97, 0.97, 5.30, 6.55, DECK, 1.92, 'mviola')                                   # the locker
    b.box(H, -0.99, 0.99, 5.28, 6.57, 1.88, 1.95, 'mporpora')
    b.box(H, -0.70, 0.70, 5.45, 6.35, 1.95, 1.98, 'mviola')
    for sx in (1, -1):                                                                         # the tail lamps
        side_box(b, H, sx, 0.70, 0.90, FRAME_END - 0.01, FRAME_END + 0.02, 1.20, 1.30, 'mud' if burnt else 'frosso')


def roof(b):
    """The small hatch on the roof's left and the strip along its back."""
    H = 'HULL'
    b.cyl(H, 0.62, 4.12, ROOF + 0.02, 0.16, 0.05, 'mporpora', axis='Z', sides=10)
    b.box(H, -0.85, 0.85, CAB_END - 0.32, CAB_END - 0.20, ROOF - 0.01, ROOF + 0.04, 'mporpora')


def turret(b, burnt):
    """The ring mount a little right of the middle: the ring, the pedestal ahead in it, the shield of two plates
    leaning back with the gap for the barrel."""
    T = 'TURRET'
    b.cyl(T, RING_X, RING_S, ROOF + 0.05, RING_R, 0.10, 'gunmetal', axis='Z', sides=12)
    b.cyl(T, RING_X, RING_S, ROOF + 0.11, RING_R - 0.08, 0.02, 'mporpora', axis='Z', sides=12)
    b.box(T, RING_X - 0.08, RING_X + 0.08, GUN_S - 0.08, GUN_S + 0.08, ROOF + 0.10, TRUNNION - 0.1, 'gunmetal')
    b.box(T, RING_X - 0.14, RING_X + 0.14, GUN_S - 0.05, GUN_S + 0.05, TRUNNION - 0.12, TRUNNION + 0.06, 'gunmetal')
    lean = 0.12 if not burnt else 0.32
    for sx in (1, -1):
        x0, x1 = sorted((RING_X + sx * 0.09, RING_X + sx * 0.52))
        b.solid(T, [(x, 2.88 + lean * f + d, z) for x in (x0, x1) for d in (0.0, 0.05)
                    for f, z in ((0.0, 3.24), (1.0, 3.88))], 'mviola')
        b.solid(T, [(x, 2.88 + lean * f + d, z) for x in (x0 + 0.03, x1 - 0.03) for d in (-0.012, 0.0)
                    for f, z in ((0.03, 3.26), (0.97, 3.86))], 'mporpora')


def gun(b):
    """The machine gun on its trunnions: the receiver and its grips, the ammunition box on its left, the finned jacket,
    the barrel, the muzzle brake."""
    G = 'GUN'
    b.box(G, RING_X - 0.09, RING_X + 0.09, 2.97, 3.77, TRUNNION - 0.11, TRUNNION + 0.13, 'gunmetal')
    b.box(G, RING_X - 0.04, RING_X + 0.04, 3.72, 3.86, TRUNNION - 0.18, TRUNNION + 0.02, 'gunmetal')
    b.box(G, RING_X + 0.09, RING_X + 0.27, 3.08, 3.32, TRUNNION - 0.20, TRUNNION + 0.04, 'mud')
    b.cyl(G, RING_X, 2.64, TRUNNION, 0.07, 0.66, 'gunmetal', axis='Y', sides=8)
    for q in (2.40, 2.52, 2.64, 2.76, 2.88):
        b.cyl(G, RING_X, q, TRUNNION, 0.085, 0.03, 'gunmetal', axis='Y', sides=8)
    b.cyl(G, RING_X, (MUZZLE_S + 2.31) / 2, TRUNNION, L1 * 0.3, 2.31 - MUZZLE_S, 'gunmetal', axis='Y', sides=6)
    b.cyl(G, RING_X, MUZZLE_S + 0.06, TRUNNION, L1 * 0.45, 0.13, 'gunmetal', axis='Y', sides=6)


def motrice(burnt=False):
    b = Bl.Blindo('mercanti_motrice' + ('_distrutta' if burnt else ''), LEN, burnt, drop=DROP if burnt else 0.0)
    rz = {}
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            rz[sd + tag] = wheel(b, tag, sd, sx, s)
    plough(b)
    chassis(b)
    hood(b)
    wings(b, burnt)
    cab(b)
    screens(b, burnt)
    cab_sides(b, burnt)
    tanks(b)
    behind_cab(b, burnt)
    roof(b)
    turret(b, burnt)
    gun(b)
    if not burnt:                                       # the whip antenna on the drum; the wreck's lost
        b.cyl('ANT', 0.86, 4.62, 3.20 + 0.42, 0.04, 0.84, 'gunmetal', axis='Z', sides=4)    # a thin whip, as the sheet
    else:
        b.cyl('ANT', 0.86, 4.62, 3.20 + 0.05, L1 / 2, 0.10, 'gunmetal', axis='Z', sides=6)

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 3.6}
    hull['running'] = json.dumps({'travel': A.TRAVEL, 'tyres': [
        {'x': TYRE_X, 'y': TYRE_R, 'z': -b.Y(s), 'r': TYRE_R, 'w': TYRE_W} for _, s in AXLES]})
    out = [hull]
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            r = rz[sd + tag]
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, r), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = r
            out.append(t)
    tur = b.empty('TURRET', b.P(RING_X, RING_S, ROOF - b.drop), hull)
    g = b.empty('GUN', b.P(RING_X, GUN_S, TRUNNION - b.drop), tur)
    bpy.context.view_layer.update()
    out += [tur, g]
    out.append(b.join('ANT', 'ANT.1', b.P(0.86, 4.62, 3.20 - b.drop), hull))
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    tur_o = b.join('TURRET', 'TURRET_body', tur.matrix_world.translation.copy(), tur)
    if burnt:
        brucia.burn(body_o, {'VC.mviola': Bl.paint_purple, 'VC.mtela': Bl.paint_white, 'VC.mporpora': Bl.paint_dark},
                    spacing=(0.6, 1.2), area=0.35, reach=4.6, cells=(0.45, 0.3))
        brucia.burn(tur_o, {'VC.mviola': Bl.paint_purple, 'VC.mporpora': Bl.paint_dark}, spacing=(0.4, 0.8), area=0.12,
                    reach=4.6, cells=(0.5, 0.3), seed=11)
    out += [body_o, tur_o]
    out.append(b.join('GUN', 'GUN_body', g.matrix_world.translation.copy(), g))
    out.append(b.empty('FX.muzzle', b.P(RING_X, MUZZLE_S, TRUNNION - b.drop), g))
    out.append(b.empty('FX.exhaust', b.P(-0.86, 4.62, 3.18 - b.drop), hull))
    out.append(b.empty('FX.hitch', b.P(0, HITCH[0], HITCH[1] - b.drop), hull))
    if burnt:                                      # the gun drooping on its mount, the mount askew
        tur.rotation_euler = (0.0, 0.0, math.radians(-7))
        g.rotation_euler = (math.radians(14), 0.0, 0.0)
    b.export(out, BUDGET)


if __name__ == '__main__':
    motrice(False)
    motrice(True)
