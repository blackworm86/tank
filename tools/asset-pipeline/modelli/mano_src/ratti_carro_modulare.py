"""The Desert Rats' modular tank, by hand (2026-12-23, step 166; catalogo.toml ratti_carro_modulare), traced on the
Studio's construction sheet references/concepts/ratti_carro_modulare/ratti_carro_modulare-c01.png by
design/procedura-veicoli.md; no Meshy. Eight wheels, a flat roof, the turret free to turn all round with the main gun,
the two reserve weapons and the robotic arm that swaps them (design/ratti-nuove-unita.md 1.3).

Measured on the sheet in its pixels against the 0-8 m bar (63.75 px a metre): the side view for the profile (the front
to the left, the ground at y 513, the hull from x 405 to 910), the top view for the plan (its middle at y 169.5), the
front view (its middle at x 1141) and the back view (its middle at x 202.5) for the sections, the launcher, the top
weapon and the arm. The sheet draws the hull 7.92 m long; the catalogue wants 7.6 m: every measure is the sheet's
times 0.96, so a model metre is 66.45 sheet px. The front and back views draw the hull's sides wider and the turret
narrower than the top view: the plan follows the top view, drawn at the side view's scale.

Where the views disagree: the top view puts the reserve weapon with two tubes on the turret's right, the front and back
views put the six-tube launcher on the right and the weapon on a post on the left, by the arm. Read so: the launcher
(2 x 3 tubes, two seen from above) on the turret's right side, the top weapon on its post on the left, over the arm.

Shapes that make it read (procedura-veicoli.md 1.3):
- the hull: tall and boxy, a wedge nose, the windscreen one dark band as wide as the nose with a dark window at each
  corner, two framed lamps low on the nose, one flat roof from the windscreen to the back with two hatches before the
  turret; the side plates leaning out to thick faceted fenders over the wheels, covering half their tread, then the
  lower hull narrowing to the belly, a flattened hexagon from the front and the back; dark wells and arms behind the
  wheels, pointed plates between the arches; the back flat with the troops' ramp; the rear half of the roof pink with
  the big crescent, its horns to the tank's right;
- eight big wheels, four a side, standing out of the hull, dark tyres, mid grey hubs;
- the turret: low, eight-sided in plan, sloped all round, its rear part pink; the mantlet, the long gun with its muzzle
  brake; two round hatches; on its right side the six-tube launcher, on its left the top weapon on a post, both
  pointing back; the robotic arm folded along its left side, three thick segments on round joints, a gripper forward.
Sheet grey `fgrigio`, pink `frosa`, tar black `fcatrame` for the crescent, the windows and the mouths, dark grey
`fasta` for the joints, the turret's ring and the hinges, mid grey `fcerchio` for the hatches and the side panels,
the hubs the hull's grey, the guns (thick, twice the true, as the style wants), the arm and the tyres `gunmetal`.

The contract, as our hulls', and what the workshop swaps: HULL (extras: budget, collision), TURRET (turning about Z on
its ring); GUN (lifting about X on its trunnion) with SOCK.gun.1 and WEAPON.1, the gun in firing position, FX.muzzle;
SOCK.rack.1 with WEAPON.2 (the top weapon) and SOCK.rack.2 with WEAPON.3 (the launcher), the two reserve weapons, each
its own mesh under the turret, where the code puts the other two of the three; ARM.0 > ARM.1 > ARM.2 > ARM.3 (the robotic arm:
the turntable with the shoulder's drum turning about Z on its bracket, then the upper segment on the shoulder, the
forearm on the elbow, the gripper on the wrist, each turning about X) under the turret, ARM.grip the gripper's point; RAMP (the troops' door, opening about X on its foot); WHEEL.<L|R>.<1-4> (each
wheel its own mesh, turning about X); the modules' sockets (six slots) SOCK.glacis.1, SOCK.roof.1, SOCK.side.L.1,
SOCK.side.R.1, SOCK.rear.1, SOCK.turret.roof.1, and SOCK.mantlet.1; FX.exhaust. Origin on the ground under the middle
of the hull's length; Blender's frame, front -Y, x the tank's left, metres.

The wreck, as the sheet's strip: burnt, the two middle wheels of the left side gone and the hull down on that side,
the other left wheels flat, the turret blown off and lying beside it with its gun snapped, the arm snapped and standing on
the roof, rising over it with its gripper open, a dark tear in the left side, the ramp hanging open to the ground (brucia; the rover's soot, rust and dirty pink).
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_carro_modulare.py -- [export]"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import segni
import brucia
import ratti_rover as R
import bmesh
from mathutils import Matrix, Vector
from forme import tris

PXM = 66.45                       # sheet px a model metre: the bar's 63.75 a metre, the hull 7.92 m drawn, 7.6 m wanted
GROUND, MID = 513, 657.5          # the side view's ground and the hull's middle along (x 405 to 910), px
ROOF, SHELF = 380, 420            # the roof and the shelf over the wheels (px)
ROOF_X, SHELF_X, CORE_X = 80, 92.5, 76   # half widths, px: the roof, the shelf, the lower hull
WHEELS, WHEEL_Z, WHEEL_R = (507.5, 607.5, 710, 810), 470, 42.5   # the wheels' middles along, their axis, radius (px)
WHEEL_X, WHEEL_W = 101, 38        # the tyres' middle off the hull's middle and their width (px)
WHEEL_C = 4                       # the chamfer on the tyres' two edges (px)
# the turret stands LIFT px (0.24 m) higher on a taller ring than the sheet draws it, with all it carries: every one of
# the 21 weapons then turns all round level, and dips to -8 degrees over the front arc of +-45 (the weapon test,
# 2026-12-23: 0.23 m is the least)
LIFT = 16
TURRET_S, TURRET_Z0, TURRET_Z1 = 672, 375 - LIFT, 342 - LIFT   # the turret's ring along, its foot and its top (px)
TRUNNION, GUN_Z = 590, 358 - LIFT  # the gun's trunnion along (the turret's face) and its axis' height (px)
# the two reserve weapons' mounts, on a rack behind the turret, pointing back over the deck, apart enough that the
# widest weapons clear each other (along, up, px; across in TOP_X, LAUNCH_X)
RACK_S, RACK_Z = 790, 344
RAMP_S, RAMP_Z0, RAMP_Z1, RAMP_X = 908, 462, 393, 66   # the ramp: its back face, its hinge at the foot, its top, half width
BUDGET = 5000


def Y(s):
    return (s - MID) / PXM


def Z(z):
    return (GROUND - z) / PXM


def L(px):
    return px / PXM


def P(x, s, z):
    """x, s and z all in sheet px: x off the middle (the tank's left +), s along, z down from the top."""
    return Vector((x / PXM, Y(s), Z(z)))


class Carro(A.Build):
    def __init__(self, name):
        super().__init__(name, 0.0)

    def hull(self, part, pts, k):
        """One convex solid of (x, s, z) px points."""
        return self.m.solid(self._name(part), [P(x, s, z) for x, s, z in pts], k)

    def mirror(self, part, pts, k):
        return self.hull(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def side(self, part, sx, x0, x1, outline, k):
        """A plate across x0..x1 (px, on the side `sx`) with the side view's `outline` ((s, z) px)."""
        return self.hull(part, [(sx * x, s, z) for x in (x0, x1) for s, z in outline], k)

    def cbox(self, part, x0, x1, s0, s1, z0, z1, c, k):
        """A box across x0..x1, along s0..s1, up z0..z1 (px), every edge chamfered `c` px."""
        pts = [(x, s, z) for x in (x0 + c, x1 - c) for s in (s0, s1) for z in (z0 + c, z1 - c)]
        pts += [(x, s, z) for x in (x0, x1) for s in (s0 + c, s1 - c) for z in (z0 + c, z1 - c)]
        pts += [(x, s, z) for x in (x0 + c, x1 - c) for s in (s0 + c, s1 - c) for z in (z0, z1)]
        return self.hull(part, pts, k)

    def limb(self, part, a, c, t, x0, x1, k):
        """A member from `a` to `c` ((s, z) px), `t` px either side of the line, across x0..x1 (px)."""
        d = Vector((c[0] - a[0], c[1] - a[1])).normalized()
        n = Vector((-d.y, d.x)) * t
        pts = [(q[0] + e * n.x, q[1] + e * n.y) for q in (a, c) for e in (-1, 1)]
        return self.hull(part, [(x, s, z) for x in (x0, x1) for s, z in pts], k)

    def xdisc(self, part, x0, x1, s, z, r, k, sides=12):
        """A round piece with its axis across, from x0 to x1 (px), at (s, z), `r` px in radius."""
        return self.m.cyl(self._name(part), tuple(P((x0 + x1) / 2, s, z)), L(r), L(abs(x1 - x0)), k, axis='X', sides=sides)

    def zdisc(self, part, x, s, z0, z1, r, k, sides=12, r1=None):
        """A round piece standing up, from z0 to z1 (px) at (x, s), `r` px in radius (`r1` at the top)."""
        return self.m.cyl(self._name(part), tuple(P(x, s, (z0 + z1) / 2)), L(r), L(abs(z1 - z0)), k, axis='Z',
                          sides=sides, r1=None if r1 is None else L(r1))

    def ytube(self, part, x, s0, s1, z, r, k, sides=10):
        """A tube along the tank from s0 to s1 (px) at (x, z), `r` px in radius."""
        return self.m.cyl(self._name(part), tuple(P(x, (s0 + s1) / 2, z)), L(r), L(abs(s1 - s0)), k, axis='Y', sides=sides)


# ------------------------------------------------------------------------------------------------------------ the hull
def corner_window(b, sx):
    """The dark window on the nose's corner, between the windscreen and the side, on the face of the upper hull through
    the windscreen's foot, the roof's front corner and the shelf's front corner; a hair proud of it."""
    A, B, C = Vector((74, 412, 412)), Vector((ROOF_X, 512, ROOF)), Vector((SHELF_X, 480, SHELF))
    n = (B - A).cross(C - A).normalized()
    if n.x < 0:
        n = -n
    quad = [A + u * (B - A) + v * (C - A) for u, v in ((0.36, 0.05), (0.90, 0.03), (0.74, 0.40), (0.32, 0.46))]
    b.hull('HUL', [(sx * q.x, q.y, q.z) for p in quad for q in (p + n * 0.2, p + n * 1.3)], 'fcatrame')


def hull(b):
    """The upper hull, the fenders over the wheels, the lower hull narrowing under them, the wheel wells and the
    arms to the wheels, the plates between the arches, the windscreen and the windows, the lamps, the hatches before
    the turret, the panels, the pink deck and its crescent, the tow hooks."""
    H = 'HUL'
    # the upper hull: the wedge nose, the windscreen, the flat roof, the side plates leaning out to the shelf
    b.mirror(H, [(71, 405, SHELF), (74, 412, 412), (72, 465, 400), (ROOF_X, 512, ROOF), (ROOF_X, 895, ROOF),
                 (85, 905, 398), (SHELF_X, 480, SHELF), (SHELF_X, 905, SHELF), (86, 910, 410)], 'fgrigio')
    # the fenders, all the hull's grey: thick and faceted, the hull widening over the wheels and covering half their
    # tread; seen from the front or the back the hull is a flattened hexagon, widest here. Seen from the side, as on
    # the sheet, the arch is flat over each wheel and the side drops between two wheels in a sharp trapezoid, so the
    # hull reads as one piece down to the wheels and no band runs straight along it
    top = [(88, s, 414) for s in (440, 895)] + [(106, s, 419) for s in (452, 870)]
    b.mirror(H, top + [(106, s, 424) for s in (452, 870)] + [(88, s, 424) for s in (440, 895)], 'fgrigio')
    for c in WHEELS:      # the arch over the wheel, clear of its tread
        b.mirror(H, [(x, s, z) for x in (88, 106) for s in (c - 44, c + 44) for z in (419, 426.5)], 'fgrigio')
    for i, (c0, c1) in enumerate(zip(WHEELS, WHEELS[1:])):
        # between two wheels the side drops straight down to a short flat foot, its two flanks leaning in over the
        # tyres; the third gap is shallower, as drawn
        d, m = (447, 447, 438)[i], (c0 + c1) / 2
        b.mirror(H, [(x, s, z) for x in (88, 106) for s, z in ((c0 + 28, 424), (c1 - 28, 424), (m + 9, d), (m - 9, d))],
                 'fgrigio')
    # the lower hull under them, as wide as the tyres' inner faces allow down past the hubs, then narrowing to the
    # belly; its nose and tail sloping in
    b.mirror(H, [(66, 410, 428), (62, 417, 462), (50, 425, 480), (79, 440, 434), (79, 440, 470), (58, 440, 482),
                 (79, 895, 434), (79, 895, 470), (58, 895, 482), (78, 908, 430), (72, 908, 465), (58, 905, 480),
                 (88, 440, 424), (88, 895, 424)], 'fgrigio')
    for sx in (1, -1):
        for c in WHEELS:
            # the wheel well, dark behind the wheel, and the short arm from the hull to the hub
            b.hull(H, [(sx * x, s, z) for x in (78.5, 81) for s in (c - 44, c + 44) for z in (426, 472)], 'fasta')
            b.hull(H, [(sx * x, s, z) for x in (78, 86) for s in (c - 6, c + 6) for z in (464, 476)], 'fasta')
        # the plates between the arches, down to points between the wheels, and at the two ends
        for outline in (((414, 434), (458, 434), (446, 455), (416, 457)),
                        ((860, 434), (905, 434), (905, 456), (871, 456))):
            b.side(H, sx, 84, 96, outline, 'fgrigio')
    # the windscreen: one dark band as wide as the nose across the slope (the hull's face from the nose's top to the
    # roof's front); the corner windows, the side windows
    tilt = lambda s: 412 + (s - 412) * (ROOF - 412) / (512 - 412)
    b.mirror(H, [(66, s, tilt(s) + dz) for s in (446, 508) for dz in (0.4, -1.3)], 'fcatrame')
    side_x = lambda z: ROOF_X + (z - ROOF) * (SHELF_X - ROOF_X) / (SHELF - ROOF)
    for sx in (1, -1):
        corner_window(b, sx)
        win = ((492, 387), (522, 384), (554, 384), (546, 399), (500, 402))
        b.hull(H, [(sx * (side_x(z) + o), s, z) for s, z in win for o in (-0.5, 0.6)], 'fcatrame')
        # the raised panels on the side plates, a dark slot
        for s0, s1 in ((685, 710), (720, 785), (795, 860)):
            b.hull(H, [(sx * (side_x(z) + o), s, z) for s in (s0, s1) for z in (386, 410) for o in (-0.5, 1.2)], 'fcerchio')
        b.hull(H, [(sx * (side_x(z) + o), s, z) for s in (615, 635) for z in (390, 396) for o in (-0.5, 0.8)], 'fcatrame')
        # the two lamps low on the nose, framed; the two hatches on the roof before the turret; the tow hooks
        b.hull(H, [(sx * x, s, z) for x in (35, 61) for s in (405, 411) for z in (425, 436)], 'fasta')
        b.hull(H, [(sx * x, s, z) for x in (38, 58) for s in (404.4, 407) for z in (427, 434)], 'bare')
        b.hull(H, [(sx * x, s, z) for x in (21, 60) for s in (523, 562) for z in (ROOF + 0.3, ROOF - 0.9)], 'fasta')
        b.hull(H, [(sx * x, s, z) for x in (24, 57) for s in (526, 559) for z in (ROOF - 0.9, ROOF - 2.4)], 'fcerchio')
        for s in (420, 900):
            b.hull(H, [(sx * x, q, z) for x in (40, 50) for q in (s - 5, s + 5) for z in (455, 462)], 'fasta')
    # the pink rear half of the roof, the crescent on it, its horns to the tank's right as on the sheet's top view
    b.mirror(H, [(78, s, z) for s in (710, 893) for z in (ROOF - 0.4, ROOF - 1.4)], 'frosa')
    place = Matrix.Translation(P(0.0, 835, ROOF - 1.6)) @ Matrix.Rotation(math.pi, 4, 'Z')
    b.m.add(b._name(H), segni.crescent_bm(place, L(40), t=0.02, steps=24), 'finsegna')
    b.m.add(b._name(H), segni.stripe_bm(place, L(40), t=0.02, along='x'), 'nstriscia')
    # the back: the frame round the ramp, the exhaust's grille high on the right
    b.hull(H, [(x, s, z) for x in (-72, 72) for s in (906, 908) for z in (389, 466)], 'fasta')
    b.hull(H, [(x, s, z) for x in (-86, -72) for s in (906, 909) for z in (398, 404)], 'fcatrame')


def smashed_windscreen(b):
    """The wreck's windscreen smashed in: a rusty torn rim round the dark band, broader than it."""
    tilt = lambda s: 412 + (s - 412) * (ROOF - 412) / (512 - 412)
    b.mirror('HUL', [(70, s, tilt(s) + dz) for s in (440, 511) for dz in (0.3, -1.0)], 'fruggine')
    b.mirror('HUL', [(52, s, tilt(s) + dz) for s in (452, 500) for dz in (0.0, -1.8)], 'fcatrame')


def gash(b):
    """The wreck's dark tear in the left side, in the middle."""
    side_x = lambda z: ROOF_X + (z - ROOF) * (SHELF_X - ROOF_X) / (SHELF - ROOF)
    rim = ((592, 390), (618, 381.5), (642, 385), (668, 383), (676, 402), (668, 419), (636, 418.5), (604, 419), (590, 405))
    tear = ((598, 391), (620, 385), (641, 389), (663, 387), (670, 403), (662, 417), (634, 415), (606, 417), (596, 405))
    b.hull('HUL', [(side_x(z) + o, s, z) for s, z in rim for o in (-0.3, 0.8)], 'fruggine')       # the torn edge
    b.hull('HUL', [(side_x(z) + o, s, z) for s, z in tear for o in (-0.3, 1.4)], 'fcatrame')      # the dark hole


def wheels(b):
    """The eight wheels, each its own piece: the tyre, the hub and its nut."""
    out = []
    for sd, sx in (('L', 1), ('R', -1)):
        for i, s in enumerate(WHEELS):
            part = 'WH%s%d' % (sd, i + 1)
            x0, x1 = WHEEL_X - WHEEL_W / 2, WHEEL_X + WHEEL_W / 2
            # the tyre, its two edges chamfered WHEEL_C px
            ring = lambda x, r: [(sx * x, s + r * math.cos(a), WHEEL_Z + r * math.sin(a))
                                 for a in (2 * math.pi * k / 14 for k in range(14))]
            b.hull(part, ring(x0, WHEEL_R - WHEEL_C) + ring(x0 + WHEEL_C, WHEEL_R) + ring(x1 - WHEEL_C, WHEEL_R)
                   + ring(x1, WHEEL_R - WHEEL_C), 'gunmetal')
            b.xdisc(part, sx * (x1 - 0.5), sx * (x1 + 2), s, WHEEL_Z, 26, 'fgrigio', sides=12)
            b.xdisc(part, sx * (x1 + 1.5), sx * (x1 + 2.5), s, WHEEL_Z, 17, 'fasta', sides=10)
            b.xdisc(part, sx * (x1 + 2), sx * (x1 + 4), s, WHEEL_Z, 7, 'fasta', sides=6)
            out.append((part, 'WHEEL.%s.%d' % (sd, i + 1), P(sx * WHEEL_X, s, WHEEL_Z)))
    return out


def ramp(b):
    """The troops' ramp in the back: a plate with its frame and two hinges at the foot."""
    R_ = 'RMP'
    b.hull(R_, [(x, s, z) for x in (-RAMP_X, RAMP_X) for s in (RAMP_S, RAMP_S + 3) for z in (RAMP_Z1, RAMP_Z0)], 'fgrigio')
    b.hull(R_, [(x, s, z) for x in (-RAMP_X + 6, RAMP_X - 6) for s in (RAMP_S + 3, RAMP_S + 4) for z in (RAMP_Z1 + 6, RAMP_Z0 - 6)],
           'fgrigio')
    for x in (-40, 40):
        b.hull(R_, [(x + d, s, z) for d in (-5, 5) for s in (RAMP_S + 2, RAMP_S + 6) for z in (RAMP_Z0 - 8, RAMP_Z0 - 2)], 'fasta')


# --------------------------------------------------------------------------------------------------------- the turret
TURRET_PLAN = [(582, 37), (615, 65), (710, 65), (767, 42)]   # along (px), half width (px), at its foot
TURRET_TOP = [(597, 30), (622, 55), (705, 55), (760, 34)]
SKIRT_GAP = 2                     # the turret's sides end this far over the roof (px, 3 cm)


def turret(b):
    """The turret down to just over the roof, its pink rear, the rack, the two hatches."""
    T = 'TUR'
    # its sloping sides carried on down to SKIRT_GAP px over the roof, one wall from the top to the foot, so it turns
    # as one piece with no drum showing under it; the widest point sweeps 1.65 m round the ring, clear of the hatches
    k = (ROOF - SKIRT_GAP - TURRET_Z0) / (TURRET_Z0 - TURRET_Z1)
    skirt = [(s + (s - t) * k, x + (x - xt) * k) for (s, x), (t, xt) in zip(TURRET_PLAN, TURRET_TOP)]
    b.mirror(T, [(x, s, TURRET_Z1) for s, x in TURRET_TOP] + [(x, s, ROOF - SKIRT_GAP) for s, x in skirt], 'fgrigio')
    # the rear part pink on top and on its back
    b.mirror(T, [(x - 1, s, z) for s, x in ((712, 54), (760, 34)) for z in (TURRET_Z1 - 0.6, TURRET_Z1 + 1)], 'frosa')
    b.mirror(T, [(x + 0.8, s, z) for s, x in ((710, 54), (762, 34)) for z in (TURRET_Z1 - 0.3, TURRET_Z1 + 1.5)], 'fasta')
    b.mirror(T, [(x - 2, s, z) for s, x in ((761, 35), (766.6, 41)) for z in (TURRET_Z1 + 2, TURRET_Z0 - 3)], 'frosa')
    # the rack behind the turret for the two reserve weapons: a dark bar across, under their mounts
    b.hull(T, [(x, s, z) for x in (-58, 58) for s in (764, 792) for z in (RACK_Z + 6, RACK_Z + 13)], 'fasta')
    # the two round hatches
    for x in (-29.5, 18):
        b.zdisc(T, x, 672, TURRET_Z1 + 0.5, TURRET_Z1 - 6, 19, 'fgrigio', sides=14)
        b.zdisc(T, x, 672, TURRET_Z1 - 6, TURRET_Z1 - 7.5, 14, 'fcerchio', sides=12)


def gun(b):
    """The gun in firing position: the sleeve, the thin barrel, the muzzle brake, its dark mouth."""
    G = 'GUN'
    # the mantlet, square round the gun, its edges cut: the sheet's gun's own, gone with it when a weapon is fitted
    b.cbox(G, -21, 21, 565, 597, GUN_Z - 13, GUN_Z + 14, 3, 'fgrigio')
    b.ytube(G, 0.0, 567, 505, GUN_Z, 8.5, 'gunmetal', sides=10)          # thick, as the style wants: twice the true
    b.ytube(G, 0.0, 505, 416, GUN_Z, 5.6, 'gunmetal', sides=10)
    b.cbox(G, -9.5, 9.5, 397, 417, GUN_Z - 9.5, GUN_Z + 9.5, 2.5, 'gunmetal')
    b.ytube(G, 0.0, 396.4, 397.5, GUN_Z, 4.2, 'fcatrame', sides=8)


TOP_X, LAUNCH_X = 40, -40         # the top weapon's and the launcher's mounts off the turret's middle (px)


def top_weapon(b):
    """The reserve weapon on its post on the turret's left, pointing back: the body, its barrel, its mouth."""
    W = 'WTP'
    s, z = RACK_S, RACK_Z
    b.zdisc(W, TOP_X, s, z + 6, z, 3.2, 'fasta', sides=8)
    b.cbox(W, TOP_X - 8, TOP_X + 8, s - 30, s + 28, z - 18, z, 3, 'gunmetal')
    b.ytube(W, TOP_X, s + 28, s + 63, z - 10, 3.2, 'gunmetal', sides=8)
    b.ytube(W, TOP_X, s + 63, s + 64, z - 10, 2, 'fcatrame', sides=8)


def launcher(b):
    """The six-tube launcher on the turret's right, pointing back: the box, its six mouths, the bracket."""
    W = 'WLN'
    s, z0 = RACK_S, RACK_Z - 9
    b.cbox(W, LAUNCH_X - 11, LAUNCH_X + 11, s - 10, s + 43, z0 - 15, z0 + 15, 3, 'gunmetal')
    for dx in (-5.5, 5.5):
        for z in (z0 - 9.5, z0, z0 + 9.5):
            b.ytube(W, LAUNCH_X + dx, s + 42, s + 46, z, 4, 'fcatrame', sides=8)
    b.zdisc(W, LAUNCH_X, s, RACK_Z + 6, z0 + 15, 3.2, 'fasta', sides=8)


# the arm, folded along the turret's left: the shoulder at the back, the elbow raised, the wrist down by the turret's
# middle ((s, z) px), and its middle across (px)
# the shoulder on a turntable (ARM.0, turning about Z) at the end of a bracket from the turret's side, forward enough
# and the segments long enough that the gripper reaches both reserve mounts and the gun's mount (the arm's poses,
# 2026-12-23)
SHOULDER, ELBOW, WRIST, ARM_X = (720, 347 - LIFT), (655, 331 - LIFT), (606, 366 - LIFT), 72
TIP = 571                         # the gripper's jaws' tips, along (px)


def arm(b):
    """The robotic arm: the shoulder's drum, its bracket and the upper segment (one piece), the elbow's drum and the
    forearm, the wrist's drum and the gripper's two jaws. Each segment thick, on a round dark joint."""
    a0, a1 = ARM_X - 6, ARM_X + 6
    s0, z0 = SHOULDER
    # the bracket from the turret's side under the shoulder (the turret's), the turntable on it and the shoulder's drum
    b.hull('TUR', [(x, s, z) for x in (44, ARM_X + 8) for s in (s0 - 8, s0 + 8) for z in (z0 + 14, z0 + 21)], 'fasta')
    b.zdisc('AR0', ARM_X, s0, z0 + 14, z0 + 12, 11, 'fasta', sides=10)
    b.xdisc('AR0', a0 - 2, a1 + 3, *SHOULDER, 13, 'fasta', sides=12)
    b.limb('AR1', SHOULDER, ELBOW, 7, a0, a1, 'gunmetal')
    b.xdisc('AR2', a0 - 1, a1 + 1, *ELBOW, 10, 'fasta', sides=12)
    b.limb('AR2', ELBOW, WRIST, 6, a0 + 1, a1 - 1, 'gunmetal')
    b.xdisc('AR3', a0 - 1, a1 + 1, *WRIST, 10, 'fasta', sides=12)
    w0, wz = WRIST[0] - 22, WRIST[1]
    b.limb('AR3', WRIST, (w0, wz), 6, a0, a1, 'gunmetal')
    for jaw in (((w0, wz - 5), (w0 - 12, wz - 9), (TIP, wz - 5)), ((w0, wz + 5), (w0 - 12, wz + 9), (TIP, wz + 5))):
        b.hull('AR3', [(x, s, z) for x in (a0 + 1, a1 - 1) for s, z in jaw], 'gunmetal')


# ----------------------------------------------------------------------------------------------------------- building
def parts(b):
    hull(b); ramp(b); turret(b); gun(b); top_weapon(b); launcher(b); arm(b)
    return wheels(b)


def sockets(b, hull_o, tur):
    out = []
    side_x = ROOF_X + 20 * (SHELF_X - ROOF_X) / (SHELF - ROOF)
    for name, at, size, parent in (
            ('SOCK.glacis.1', P(0.0, 432, 408), [2.0, 0.8, 0.35], hull_o),
            ('SOCK.roof.1', P(0.0, 540, ROOF), [1.4, 0.6, 0.3], hull_o),
            ('SOCK.side.L.1', P(side_x, 790, 400), [3.0, 0.5, 0.3], hull_o),
            ('SOCK.side.R.1', P(-side_x, 790, 400), [3.0, 0.5, 0.3], hull_o),
            ('SOCK.rear.1', P(0.0, 909, 386), [2.0, 0.25, 0.3], hull_o),
            ('SOCK.turret.roof.1', P(0.0, 720, TURRET_Z1), [0.8, 0.8, 0.6], tur),
            ('SOCK.mantlet.1', P(0.0, 581, GUN_Z), [0.64, 0.42, 0.4], tur)):
        s = b.empty(name, at, parent)
        s['size'] = size
        out.append(s)
    return out


def bounds(objs):
    pts = [o.matrix_world @ Vector(c) for o in objs for c in o.bound_box]
    lo = [min(p[i] for p in pts) for i in range(3)]
    hi = [max(p[i] for p in pts) for i in range(3)]
    return lo, hi, max(math.hypot(p.x, p.y) for p in pts)


def build():
    b = Carro('ratti_carro_modulare')
    wheel = parts(b)
    hull_o = b.empty('HULL', Vector((0, 0, 0)), None)
    hull_o['budget'] = BUDGET
    out = [hull_o, b.join('HUL', 'HULL_body', Vector((0, 0, 0)), hull_o)]
    tur = b.join('TUR', 'TURRET', P(0.0, TURRET_S, ROOF), hull_o)
    g = b.empty('GUN', P(0.0, TRUNNION, GUN_Z), tur)
    sock = b.empty('SOCK.gun.1', P(0.0, TRUNNION, GUN_Z), tur)
    sock['size'] = [0.8, 0.6, 0.35]
    out += [tur, g, sock, b.join('GUN', 'WEAPON.1', P(0.0, TRUNNION, GUN_Z), g), b.empty('FX.muzzle', P(0.0, 396, GUN_Z), g)]
    for n, (pre, at) in enumerate((('WTP', P(TOP_X, RACK_S, RACK_Z)), ('WLN', P(LAUNCH_X, RACK_S, RACK_Z))), 1):
        r = b.empty('SOCK.rack.%d' % n, at, tur)
        r['size'] = [0.8, 0.6, 0.35]
        out += [r, b.join(pre, 'WEAPON.%d' % (n + 1), at, r)]
    a0 = b.join('AR0', 'ARM.0', P(ARM_X, *SHOULDER), tur)
    a1 = b.join('AR1', 'ARM.1', P(ARM_X, *SHOULDER), a0)
    a2 = b.join('AR2', 'ARM.2', P(ARM_X, *ELBOW), a1)
    a3 = b.join('AR3', 'ARM.3', P(ARM_X, *WRIST), a2)
    out += [a0, a1, a2, a3, b.empty('ARM.grip', P(ARM_X, TIP + 2, WRIST[1]), a3)]
    out.append(b.join('RMP', 'RAMP', P(0.0, RAMP_S, RAMP_Z0), hull_o))
    for part, name, at in wheel:
        out.append(b.join(part, name, at, hull_o))
    out.append(b.empty('FX.exhaust', P(-79, 910, 401), hull_o))
    out += sockets(b, hull_o, tur)
    meshes = [o for o in out if o.type == 'MESH']
    __import__('bpy').context.view_layer.update()
    lo, hi, span = bounds(meshes)
    hull_o['collision'] = {'radius': round(span, 2)}
    b.export(out, BUDGET)
    print('CARRO tri', tris(meshes), 'size', [round(h - l, 2) for l, h in zip(lo, hi)], 'top', round(hi[2], 2),
          'hull wide', round(2 * (SHELF_X + 2) / PXM, 2), 'span', round(span, 2))


def wreck():
    """The wreck: the groups moved whole as the strip lays them, joined in one body and burnt."""
    b = Carro('ratti_carro_modulare_distrutto')
    parts(b)
    gash(b)
    smashed_windscreen(b)
    bpy = __import__('bpy')
    objs = [o for o in b.m.c.objects if o.type == 'MESH']
    kind = lambda o: o.name.split('_')[0]
    mid = lambda o: sum((v.co for v in o.data.vertices), Vector()) / len(o.data.vertices)
    rot = lambda a, ax: Matrix.Rotation(math.radians(a), 4, ax)
    # gone: the two middle wheels of the left side, the reserve weapons, the gun's barrel and brake
    for o in list(objs):
        if kind(o) in ('WHL2', 'WHL3', 'WTP', 'WLN') or kind(o) == 'GUN' and mid(o).y < Y(505):
            objs.remove(o)
            bpy.data.objects.remove(o, do_unlink=True)

    def move(group, m):
        for o in objs:
            if kind(o) in group:
                o.data.transform(m)

    # the ramp hanging open from its foot to the ground
    h0 = P(0.0, RAMP_S, RAMP_Z0)
    move(('RMP',), Matrix.Translation(h0) @ rot(-118, 'X') @ Matrix.Translation(-h0))
    # the hull down on its left side and a little on its nose, sunk where the wheels went
    hm = Matrix.Translation((0, 0, -0.22)) @ rot(1.5, 'X') @ rot(4.5, 'Y')
    wheels_ = tuple('WH%s%d' % (sd, i) for sd in 'LR' for i in range(1, 5))
    move(('HUL', 'RMP') + wheels_, hm)
    for o in objs:                                     # every wheel left flat where it presses the ground, the ramp too
        if kind(o).startswith('WH') or kind(o) == 'RMP':
            for v in o.data.vertices:
                v.co.z = max(v.co.z, 0.0)
    # the arm snapped off the turret, standing on the roof by the turret's hole: the upper segment rising back over
    # the roof, the forearm level backwards, the gripper open
    sh, el, wr = (P(ARM_X, *q) for q in (SHOULDER, ELBOW, WRIST))
    ang = lambda v: math.degrees(math.atan2(v.z, v.y))
    base = hm @ P(40, 682, ROOF - 2)
    m1 = Matrix.Translation(base) @ rot(14 - ang(el - sh), 'X') @ Matrix.Translation(-sh)
    e1 = m1 @ el
    m2 = Matrix.Translation(e1) @ rot(0 - ang(wr - el), 'X') @ Matrix.Translation(-el)
    w2 = m2 @ wr
    m3 = Matrix.Translation(w2) @ rot(-15 - ang(wr - el), 'X') @ Matrix.Translation(-wr)
    move(('AR0', 'AR1'), m1); move(('AR2',), m2); move(('AR3',), m3)
    # the turret blown off, lying on the ground beside the hull tipped over toward the onlooker, so its top with the
    # two hatches, its ring and the stump of its gun all show, as the strip draws it
    t0 = P(0.0, TURRET_S, (TURRET_Z0 + TURRET_Z1) / 2)
    move(('TUR', 'GUN'), Matrix.Translation(P(150, 590, GROUND)) @ rot(12, 'Z') @ rot(30, 'Y') @ Matrix.Translation(-t0))
    tl = min(v.co.z for o in objs if kind(o) in ('TUR', 'GUN') for v in o.data.vertices)
    move(('TUR', 'GUN'), Matrix.Translation((0, 0, -tl)))
    for i, o in enumerate(objs):
        o.name = 'HB_%03d' % i
    hull_o = b.empty('HULL', Vector((0, 0, 0)), None)
    hull_o['budget'] = BUDGET
    body = b.join('HB', 'HULL_body', Vector((0, 0, 0)), hull_o)
    brucia.burn(body, {'VC.fgrigio': R.grey, 'VC.fcerchio': R.grey, 'VC.frosa': R.pink}, seed=17, spacing=(0.6, 1.2),
                area=0.30, reach=6.0, cells=(0.9, 0.5), seeds=(4, 5))
    lo, hi, span = bounds([body])
    hull_o['collision'] = {'radius': round(span, 2)}
    b.export([hull_o, body], BUDGET)
    print('CARRO WRECK tri', tris([body]), 'size', [round(h - l, 2) for l, h in zip(lo, hi)], 'low', round(lo[2], 2))


if __name__ == '__main__':
    build()
    wreck()
