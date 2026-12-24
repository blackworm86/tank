"""The Desert Rats' two-legged mech, by hand (2026-12-23, step 164; catalogo.toml ratti_mech), traced on the Studio's
construction sheet references/concepts/ratti_mech/ratti_mech-c01.png by design/procedura-veicoli.md; no Meshy.

The director: «come un Mac di MacWarrior, quindi con il tronco superiore indipendente dalle gambe e i due attacchi per le
due armi principali sul braccio destro e sul braccio sinistro». So it is built of separate pieces on their pivots, for
the walk the code will animate: the pelvis with its ring, the torso turning all round on the ring, each leg a thigh, a
shin and a foot on the hip, the knee and the ankle, each arm lifting on its shoulder, each main gun on its own mount at
the arm's front, where a weapon of the workshop takes its place.

Measured on the sheet in its pixels against the 0-5 m bar (78.4 px a metre): the side view for the profile (the front
to the left, the ground at y 513, the ring's axis at x 690), the front view for the widths (its middle at x 1133.3), the
back view for the jets (its middle at x 211.7). The sheet draws the mech 2.63 m tall; the director approved it 4.4 m
tall (2026-12-23, on the comparison sheet): every measure is the sheet's times F. The weapons' standard mounts
(SOCK.gun.*, 0.8 x 0.6 x 0.35 m) keep their true size: the workshop's weapons fit them as they are.

Shapes that make it read (procedura-veicoli.md 1.3):
- the torso: a wide box, its front sloping back to the flat top, both pink with the black crescent on the slope; one
  dark vision slit across the front and round the front corners; a raised panel on each side; two hatches on the top;
  two big jump jets on the back, in hoods, pointing down and back;
- the neck under the torso, dark, two rings closing the gap to the pelvis, a trapezoid seen from the front, the hips'
  thick dark joints at its sides;
- the arms: a round boss on each side of the torso, a thick upper arm, a link, the gun pod under it, its gun long and
  dark (the sleeve, the thin barrel, the fat muzzle);
- the legs bending backwards: the thigh from the hip back to the knee, a fork of two cheeks, the shin's wide tongue
  turning between them, the knee's armour closing onto it with a jump jet on its back, the shin forward down to the
  ankle, square from the front almost to the ankle's ball; the foot a bevelled block with four thick toes splayed out
  (the three-quarter view) and a round collar on it holding the ball, high before and at the sides, low behind.
Sheet grey `fgrigio`, pink `frosa`, tar black `fcatrame` for the crescent, the slit, the ring and the nozzles' mouths,
dark grey `fasta` for the joints (hips, knees, ankles, shoulders' shafts), mid grey `fcerchio` for the hatches, the
panels and the shoulders' bosses, the guns `gunmetal`; the arms' pods and links and the shoulders' drums bevelled wide.

The contract (a proposal: the code is not started, design/ratti-nuove-unita.md 1.1): HULL (extras: budget, collision,
walker: the joints' places), PELVIS (the ring and the hips) under it; TURRET (the torso, turning about Z on the ring)
and LEG.<L|R>.THIGH > LEG.<L|R>.SHIN > LEG.<L|R>.FOOT under the pelvis: the thigh swings, turns and rolls on the hip,
the shin folds on the knee, the foot pitches, turns and rolls on the ankle's ball (HULL's walker: the joints' places,
the segments' lengths, the joints' free ranges LIMITS, the poses tried);
ARM.<L|R> (lifting about X on the shoulder) under the torso, and on each arm GUN.<L|R> with SOCK.gun.<1|2> (the
standard mount, where the workshop's weapon goes) and WEAPON.<L|R>, the sheet's gun, which the code hides when a weapon
is fitted, with FX.muzzle.<L|R> at its mouth; the modules' sockets SOCK.turret.roof.1, .2 (the hatches) and
SOCK.side.L.1, SOCK.side.R.1 (the side panels) on the torso; the jump jets' flames FX.jet.1, .2 (the torso) and
FX.jet.3, .4 (the knees), points in the nozzles' mouths. Origin on the ground under the ring; Blender's frame, front -Y,
x the mech's left, metres.
The wreck, as the sheet's strip draws it (ratti_mech_distrutto.glb, HULL and one body), low on the ground: the torso
pitched nose down onto it with the right arm still on it, the left arm's gun pod torn off and lying ahead with its gun,
the pelvis knocked off behind, the legs stretched back along the ground with the feet's toes up at their ends; all burnt face by face as the rover's wreck (brucia; the rover's soot, rust and dirty pink).
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_mech.py -- [export]"""
import os, sys, json, math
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

PXM = 78.4                       # the sheet's pixels a metre (its 0-5 m bar, x 481.5 to 873.5)
GROUND, AXIS_S = 513, 690        # the side view's ground and the ring's axis, px
TOP = 307                        # the top of the hatches, px: the mech's height on the sheet
HEIGHT = 4.4                     # the mech's height, the director's (2026-12-23)
F = HEIGHT * PXM / (GROUND - TOP)  # the sheet's measure to the model's, about 1.67

LX, FOOT_X = 0.73, 0.80          # the legs' and the feet's middle off the middle, sheet metres (front view)
SOLE = 501                       # the foot block's top (px): under the ankle's ball, so the foot rolls and turns on it
# the leg's widths across, sheet metres off the leg's middle: the thigh's fork (inner, outer), the shin's tongue between
# its cheeks, the knee's armour just outside the fork, the ankle's ball, its collar on the foot (its inner and outer
# radius in plan and its top, px), and the web closing the armour onto the tongue under the fork's reach (side px)
FORK, TONGUE, KNEE_X = (0.225, 0.295), 0.215, (0.30, 0.355)
BALL_X, COLLAR = 0.125, (21.5, 26.5, 487)
WEB = [(752, 455), (766, 449), (768, 466), (752, 475), (746, 467)]
HIP, KNEE, ANKLE = (693, 420), (740, 447), (700, 492)   # side view px (s, z)
RING = (381, 398, 0.60, 0.50)    # the neck: its top, its foot (px), the torso's ring's and the pelvis' radius (sheet m)
SHOULDER, SH_X = (697, 343), 1.0  # the shoulder's axis (px) and how far out it turns (sheet metres)
GUN_X, GUN_Z, GUN_ROOT = 1.37, 407, 643   # the gun's axis: off the middle (m), its height and its root (px)
BUDGET = 5000
# the joints' free ranges, measured turning each joint alone from rest until a piece enters another one deeper than
# 4 cm beyond the joint's cover (pose_test and sweep, 2026-12-23, the round 10 legs), in degrees about the node's own
# glTF axes (x across, y up, z back; positive x lifts what is behind the joint); the ankle's pitch is the range with
# the foot flat on the ground (beyond +25 the shin's foot touches the ground), its roll the range at any pitch from
# -40 to +10 (the collar round the ball stops it at -30 beyond)
LIMITS = {'hip': {'x': [-95, 45], 'y': [-20, 25], 'z': [-40, 30]}, 'knee': {'x': [-40, 120]},
          'ankle': {'x': [-40, 25], 'y': [-85, 85], 'z': [-30, 30]}}


def Y(s):
    """A side or top view's px along the mech to Blender's y (front -Y)."""
    return (s - AXIS_S) / PXM * F


def Z(z):
    return (GROUND - z) / PXM * F


def W(m):
    return m * F


def P(x, s, z):
    """x in sheet metres off the middle (the mech's left +), s and z in the side view's px."""
    return Vector((W(x), Y(s), Z(z)))


def L(px):
    """A length in px."""
    return px / PXM * F


class Mech(A.Build):
    def __init__(self, name):
        super().__init__(name, 0.0)

    def hull(self, part, pts, k):
        """One convex solid of (x, s, z) points, x in sheet metres, s and z in px."""
        return self.m.solid(self._name(part), [P(x, s, z) for x, s, z in pts], k)

    def mirror(self, part, pts, k):
        """The solid of `pts` and its mirror across the middle, as one."""
        return self.hull(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def side(self, part, sx, x0, x1, outline, k):
        """A plate across x0..x1 (sheet metres, on the side `sx`) with the side view's `outline` ((s, z) px)."""
        return self.hull(part, [(sx * x, s, z) for x in (x0, x1) for s, z in outline], k)

    def limb(self, part, sx, a, c, t, x0, x1, k):
        """A member from `a` to `c` (side view px), `t` px either side of the line, across x0..x1 (sheet metres)."""
        d = Vector((c[0] - a[0], c[1] - a[1])).normalized()
        n = Vector((-d.y, d.x)) * t
        pts = [(q[0] + e * n.x, q[1] + e * n.y) for q in (a, c) for e in (-1, 1)]
        return self.side(part, sx, x0, x1, pts, k)

    def disc(self, part, x0, x1, s, z, r_px, k, sides=12):
        """A round piece across x0..x1 (sheet metres), its axis along x, at (s, z) px, `r_px` in radius."""
        return self.m.cyl(self._name(part), tuple(P((x0 + x1) / 2, s, z)), L(r_px), W(abs(x1 - x0)), k, axis='X', sides=sides)

    def cbox(self, part, sx, x0, x1, s0, s1, z0, z1, cm, cp, k):
        """A box across x0..x1 (sheet metres, on the side `sx`), along s0..s1, up z0..z1 (px), every edge chamfered
        `cm` across and `cp` along and up: the sheet's wide bevels."""
        pts = [(x, s, z) for x in (x0 + cm, x1 - cm) for s in (s0, s1) for z in (z0 + cp, z1 - cp)]
        pts += [(x, s, z) for x in (x0, x1) for s in (s0 + cp, s1 - cp) for z in (z0 + cp, z1 - cp)]
        pts += [(x, s, z) for x in (x0 + cm, x1 - cm) for s in (s0 + cp, s1 - cp) for z in (z0, z1)]
        return self.hull(part, [(sx * x, s, z) for x, s, z in pts], k)

    def drum(self, part, sx, xa, xb, s, z, r_px, ch_px, ch_m, k, sides=16):
        """A round piece across xa..xb (sheet metres from the middle, on the side `sx`), its axis along x, both rims
        bevelled `ch_px` deep over `ch_m`."""
        r, rc = L(r_px), L(r_px - ch_px)
        for a, b, ra, rb in ((xa, xa + ch_m, rc, r), (xa + ch_m, xb - ch_m, r, r), (xb - ch_m, xb, r, rc)):
            r1, r2 = (ra, rb) if sx > 0 else (rb, ra)
            self.m.cyl(self._name(part), tuple(P(sx * (a + b) / 2, s, z)), r1, W(b - a), k, axis='X', sides=sides, r1=r2)

    def tube(self, part, at, d, r, depth, k, sides=12):
        """A cylinder `depth` long from `at` (world) along `d`, `r` in radius."""
        bm = bmesh.new()
        bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=r, radius2=r, depth=depth)
        rot = Vector((0, 0, 1)).rotation_difference(d.normalized()).to_matrix().to_4x4()
        bmesh.ops.transform(bm, matrix=Matrix.Translation(at + d.normalized() * depth / 2) @ rot, verts=bm.verts)
        return self.m.add(self._name(part), bm, k)


# the torso's section: (s, z) px and its half width (sheet metres); its front corners cut back in plan, its sides
# bevelled to the flat top and to the bottom
TORSO = [(607, 344, 0.46), (607, 372, 0.46), (612, 382, 0.42), (660, 324, 0.80), (660, 345, 0.86), (660, 370, 0.86),
         (660, 382, 0.70), (680, 316, 0.80), (762, 316, 0.80), (767, 319, 0.86), (767, 375, 0.86), (760, 382, 0.70)]
SLOPE = ((607, 344), (680, 316))  # the front slope, pink, from the slit's top to the flat top
HATCHES = ((0.16, 0.58), (717, 753))   # the two hatches: across (sheet metres), along (px)
PANEL = ((721, 759), (323, 357))  # the side panel's dark frame: along, up (px)
JETS = ((0.24, 0.70), 0.47)       # the back jets' hoods across, and their nozzles' middle (sheet metres)


def torso(b):
    """The torso, its pink cap and crescent, the slit, the hatches, the side panels, the back jets' hoods, the
    shoulders' bosses; all on the turret (the torso turns on the ring)."""
    T = 'TOR'
    b.mirror(T, [(x, s, z) for s, z, x in TORSO], 'fgrigio')
    # the pink cap over the slope and the flat top, the crescent on the slope, horns to the back
    (s0, z0), (s1, z1) = SLOPE
    b.mirror(T, [(x, s, z + dz) for (s, z, x) in ((s0, z0, 0.44), (s1, z1, 0.78), (762, z1, 0.78))
                 for dz in (0.0, -2.2)], 'frosa')
    tilt = math.atan2(z0 - z1, s1 - s0)
    c = Vector((0.0, Y(657), Z(z0 - (657 - s0) * (z0 - z1) / (s1 - s0)) + L(2.4)))
    place = Matrix.Translation(c) @ Matrix.Rotation(tilt, 4, 'X') @ Matrix.Rotation(math.pi / 2, 4, 'Z')
    bm = segni.crescent_bm(place, W(0.40), t=0.03, steps=24)
    b.m.add(b._name(T), bm, 'finsegna')
    b.m.add(b._name(T), segni.stripe_bm(place, W(0.40), t=0.03), 'nstriscia')
    # the slit across the front and round its corners
    b.mirror(T, [(x, s, z) for x, s in ((0.44, 605.2), (0.62, 624.5), (0.65, 626.5)) for z in (350, 362)], 'fcatrame')
    (h0, h1), (a0, a1) = HATCHES
    (p0, p1), (q0, q1) = PANEL
    for sx in (1, -1):
        # the hatch on the top: a dark frame, the lid on it
        b.hull(T, [(sx * x, s, z) for x in (h0 - 0.02, h1 + 0.02) for s in (a0 - 1.5, a1 + 1.5) for z in (316, 313.5)], 'fcatrame')
        b.hull(T, [(sx * x, s, z) for x in (h0, h1) for s in (a0, a1) for z in (313.5, 308.5)], 'fcerchio')
        b.hull(T, [(sx * x, s, z) for x in (h0 + 0.06, h1 - 0.06) for s in (a0 + 4, a1 - 4) for z in (308.5, 307)], 'fgrigio')
        # the side panel, raised in its dark frame
        b.side(T, sx, 0.855, 0.875, [(s, z) for s in (p0, p1) for z in (q0, q1)], 'fcatrame')
        b.side(T, sx, 0.875, 0.90, [(s, z) for s in (p0 + 2, p1 - 2) for z in (q0 + 2, q1 - 2)], 'fcerchio')
        # the shoulder's boss: the round plate on the torso's side, its hub
        b.drum(T, sx, 0.80, 0.97, *SHOULDER, 24, 5, 0.05, 'fcerchio', sides=12)
        # the back jet's hood: an arch over the nozzle, standing out of the back plate
        c, r = JETS[1], (JETS[0][1] - JETS[0][0]) / 2
        zc = 325 + r * PXM
        arch = [(sx * (c + r * math.cos(math.pi * i / 6)), zc - r * PXM * math.sin(math.pi * i / 6)) for i in range(7)]
        b.hull(T, [(x, s, z) for s in (760, 783) for x, z in arch + [(sx * (c + r), 368), (sx * (c - r), 368)]], 'fgrigio')
    # the neck's upper ring, dark, from inside the torso's floor down onto the pelvis' ring: round, so no gap shows
    # whichever way the torso turns
    top, foot, r0, r1 = RING
    b.m.cyl(b._name(T), tuple(P(0.0, AXIS_S, (top + 390) / 2)), W(r0), L(390 - top), 'fcatrame', axis='Z', sides=18)


def back_jets(b):
    """The nozzles of the torso's two jump jets under their hoods, pointing down and back, their dark mouths; the
    flames' points in the mouths."""
    d = Vector((0.0, math.cos(math.radians(25)), -math.sin(math.radians(25))))
    out = []
    for i, sx in ((1, 1), (2, -1)):
        root = P(sx * JETS[1], 776, 356)
        b.tube('TOR', root, d, L(17), L(12), 'fcerchio', sides=14)
        b.tube('TOR', root + d * L(11), d, L(13), L(3.5), 'fcatrame', sides=14)
        out.append((i, root + d * L(13)))
    return out


def pelvis(b):
    """The ring under the torso, the pelvis under it, the hips' stubs at its sides."""
    T = 'PEL'
    top, foot, r0, r1 = RING
    b.m.cyl(b._name(T), tuple(P(0.0, AXIS_S, (389 + foot) / 2)), W(r1), L(foot - 389), 'fasta', axis='Z', sides=16)
    b.mirror(T, [(x, s, z) for s, z, x in ((668, 397, 0.38), (712, 397, 0.38), (668, 430, 0.30), (712, 430, 0.30),
                                         (673, 437, 0.27), (707, 437, 0.27))], 'fgrigio')
    for sx in (1, -1):       # the hips' joints, dark: a short stub, then a thin axle into the thigh's disc, so the
        # thigh has room to turn (15 degrees) and roll (10) on the hip as well as swing
        b.disc(T, sx * 0.28, sx * 0.32, *HIP, 15, 'fasta', sides=8)
        b.disc(T, sx * 0.32, sx * 0.36, *HIP, 8, 'fasta', sides=6)


def leg(b, sx):
    """One leg: the thigh from the hip back to the knee, the shin with the knee's armour and its jump jet forward
    down to the ankle, the foot. Three meshes, each on its joint; returns their prefixes and the jet's flame point."""
    th, sh, ft = 'TH' + 'LR'[sx < 0], 'SH' + 'LR'[sx < 0], 'FT' + 'LR'[sx < 0]
    a, c = LX - 0.24, LX + 0.24
    b.disc(th, sx * (LX - 0.26), sx * (LX + 0.26), *HIP, 22, 'fgrigio', sides=12)    # clear of the neck's ring
    # the thigh a fork of two cheeks, the shin's tongue between them: the knee folds 40 degrees and opens freely
    for x0, x1 in ((LX - FORK[1], LX - FORK[0]), (LX + FORK[0], LX + FORK[1])):
        b.limb(th, sx, HIP, KNEE, 14, x0, x1, 'fgrigio')
    # the knee: the joint, the armour two cheeks just outside the fork with the jump jet between them on its back
    b.disc(sh, sx * (LX - KNEE_X[1] - 0.01), sx * (LX + KNEE_X[1] + 0.01), *KNEE, 12, 'fasta', sides=10)
    for x0, x1 in ((LX - KNEE_X[1], LX - KNEE_X[0]), (LX + KNEE_X[0], LX + KNEE_X[1])):
        b.side(sh, sx, x0, x1, [(727, 430), (752, 430), (768, 445), (768, 466), (752, 475)], 'fgrigio')
    # under the fork's reach the armour's foot closes onto the tongue, so no light shows between them from the front
    for x0, x1 in ((LX - KNEE_X[0] - 0.005, LX - TONGUE + 0.01), (LX + TONGUE - 0.01, LX + KNEE_X[0] + 0.005)):
        b.side(sh, sx, x0, x1, WEB, 'fgrigio')
    # the tongue ends high enough that its corners stay over the ankle's collar, the shin's foot below it
    mid = (KNEE[0] + 0.68 * (ANKLE[0] - KNEE[0]), KNEE[1] + 0.68 * (ANKLE[1] - KNEE[1]))
    b.limb(sh, sx, KNEE, mid, 13, LX - TONGUE, LX + TONGUE, 'fgrigio')
    d = Vector((ANKLE[0] - KNEE[0], ANKLE[1] - KNEE[1])).normalized(); n = Vector((-d.y, d.x)) * 11
    low = [(x, mid[0] + e * n.x, mid[1] + e * n.y) for x in (LX - 0.25, LX + 0.25) for e in (-1, 1)]
    # still wide close over the ankle, so from the front the shin goes down square into the collar, not to a point;
    # every point of it nearer the ankle than the collar's hole (21 px), so it turns freely inside it
    q = (KNEE[0] + 0.82 * (ANKLE[0] - KNEE[0]), KNEE[1] + 0.82 * (ANKLE[1] - KNEE[1])); m = n * (10 / 11)
    low += [(x, q[0] + e * m.x, q[1] + e * m.y) for x in (LX - 0.20, LX + 0.20) for e in (-1, 1)]
    low += [(x, ANKLE[0] + 8 * math.cos(k * math.pi / 3), ANKLE[1] + 8 * math.sin(k * math.pi / 3))
            for x in (LX - BALL_X + 0.01, LX + BALL_X - 0.01) for k in range(6)]
    b.hull(sh, [(sx * x, s_, z) for x, s_, z in low], 'fgrigio')         # wide, then narrowing into the ankle's ball
    root = P(sx * LX, 766, 457)
    b.tube(sh, root, Vector((0, 1, 0)), L(13), L(9), 'fgrigio', sides=12)
    b.tube(sh, root + Vector((0, L(8), 0)), Vector((0, 1, 0)), L(9.5), L(2.5), 'fcatrame', sides=12)
    # the ankle and the foot: a block in the middle, bevelled, and four thick toes splayed out from it, each its own
    # wedge sloping down to the ground (the sheet's three-quarter view)
    b.disc(ft, sx * (LX - BALL_X), sx * (LX + BALL_X), *ANKLE, 9, 'fasta', sides=8)
    fs = ANKLE[0]
    # the ball's seat: a round collar on the foot, eight blocks round the ankle's upright, as high as the ball's lower
    # half, so from every side the leg sits in the foot; wide enough inside that the shin's foot turns, rolls and
    # pitches in it through the measured ranges; lower behind, where the shin comes down from the knee
    r0, r1, top = COLLAR
    for i in range(8):
        a0, a1 = math.radians(45 * i - 22.5), math.radians(45 * i + 22.5)
        t = {1: 501, 2: 501, 3: 501, 0: 493, 4: 493}.get(i, top)
        pts = [(LX + r * math.cos(a) / PXM, fs + r * math.sin(a), z) for r in (r0, r1) for a in (a0, a1)
               for z in (t, SOLE + 1)]
        b.hull(ft, [(sx * x, s_, z) for x, s_, z in pts], 'fgrigio')
    b.cbox(ft, sx, FOOT_X - 0.22, FOOT_X + 0.22, fs - 17, fs + 17, SOLE, 513, 0.06, 4, 'fgrigio')
    for ux, us in ((1, -1), (-1, -1), (1, 1), (-1, 1)):
        d = Vector((ux * 0.62, us * 1.0)).normalized()          # in plan, sheet metres across and along
        n = Vector((-d.y, d.x))
        pts = []
        for q, (zt, w) in ((d * 0.12, (SOLE, 0.13)), (d * 0.64, (506, 0.10))):
            for e in (-1, 1):
                x, a = FOOT_X + q.x + e * n.x * w, fs + (q.y + e * n.y * w) * PXM
                pts += [(x, a, zt), (x, a, 513)]
        b.hull(ft, [(sx * x, s, z) for x, s, z in pts], 'fgrigio')
    return th, sh, ft, root + Vector((0, L(11), 0))


def arm(b, sx):
    """One arm: the shaft out of the shoulder, the thick upper arm, the link, the gun pod and its side plate, the
    mount's collar; and the sheet's gun, a mesh of its own on the mount."""
    ar, wp = 'AR' + 'LR'[sx < 0], 'WP' + 'LR'[sx < 0]
    b.disc(ar, sx * 0.97, sx * 1.06, *SHOULDER, 12, 'fasta', sides=10)
    b.drum(ar, sx, 1.04, 1.47, 697, 348, 32, 7, 0.08, 'fgrigio', sides=12)             # the drum, round from the side
    b.disc(ar, sx * 1.47, sx * 1.50, 697, 348, 23, 'fcerchio', sides=14)
    b.disc(ar, sx * 1.50, sx * 1.53, 697, 348, 12, 'fgrigio', sides=10)
    b.cbox(ar, sx, 1.14, 1.40, 679, 715, 368, 392, 0.05, 4, 'fgrigio')                     # the link to the pod
    b.cbox(ar, sx, 1.10, 1.60, 643, 738, 390, 428, 0.10, 8, 'fgrigio')                     # the gun pod
    b.side(ar, sx, 1.60, 1.63, [(653, 404), (700, 404), (700, 426), (653, 426)], 'fcerchio')
    b.tube(ar, P(sx * GUN_X, 646, GUN_Z), Vector((0, -1, 0)), L(15), L(4), 'fcatrame', sides=12)   # the mount's collar
    # the gun: the sleeve, the thin barrel, the fat muzzle with its dark mouth
    x = sx * GUN_X
    for s0, s1, r in ((643, 593, 11.5), (593, 530, 6.5), (530, 495, 10.0)):
        b.tube(wp, P(x, s0, GUN_Z), Vector((0, -1, 0)), L(r), L(s0 - s1), 'gunmetal', sides=10)
    b.tube(wp, P(x, 495.6, GUN_Z), Vector((0, -1, 0)), L(5.5), L(1.2), 'fcatrame', sides=8)
    return ar, wp


def mech():
    b = Mech('ratti_mech')
    torso(b)
    jets = back_jets(b)
    pelvis(b)
    legs = {sx: leg(b, sx) for sx in (1, -1)}
    arms = {sx: arm(b, sx) for sx in (1, -1)}

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    out = [hull]
    pel = b.join('PEL', 'PELVIS', P(0.0, AXIS_S, HIP[1]), hull)
    tur = b.join('TOR', 'TURRET', P(0.0, AXIS_S, RING[0]), pel)
    out += [pel, tur]
    walker = {}
    for sx, (th, sh, ft, jet) in legs.items():
        sd = 'LR'[sx < 0]
        t = b.join(th, 'LEG.%s.THIGH' % sd, P(sx * LX, *HIP), pel)
        s = b.join(sh, 'LEG.%s.SHIN' % sd, P(sx * LX, *KNEE), t)
        f = b.join(ft, 'LEG.%s.FOOT' % sd, P(sx * LX, *ANKLE), s)
        out += [t, s, f, b.empty('FX.jet.%d' % (3 if sx > 0 else 4), jet, s)]
        walker[sd] = {k: [round(v, 3) for v in P(sx * LX, *q)] for k, q in (('hip', HIP), ('knee', KNEE), ('ankle', ANKLE))}
    for i, at in jets:
        out.append(b.empty('FX.jet.%d' % i, at, tur))
    for sx, (ar, wp) in arms.items():
        sd, n = ('L', 1) if sx > 0 else ('R', 2)
        a = b.join(ar, 'ARM.' + sd, P(sx * SH_X, *SHOULDER), tur)
        root = P(sx * GUN_X, GUN_ROOT, GUN_Z)
        g = b.empty('GUN.' + sd, root, a)
        sock = b.empty('SOCK.gun.%d' % n, root, a)
        sock['size'] = [0.8, 0.6, 0.35]
        w = b.join(wp, 'WEAPON.' + sd, root, g)
        out += [a, g, sock, w, b.empty('FX.muzzle.' + sd, P(sx * GUN_X, 495, GUN_Z), g)]
    # the modules' sockets: the two hatches on the top, the panels on the sides
    (h0, h1), (a0, a1) = HATCHES
    for n, sx in ((1, 1), (2, -1)):
        s = b.empty('SOCK.turret.roof.%d' % n, P(sx * (h0 + h1) / 2, (a0 + a1) / 2, TOP), tur)
        s['size'] = [round(W(h1 - h0), 2), round(L(a1 - a0), 2), 0.6]
        out.append(s)
    (p0, p1), (q0, q1) = PANEL
    for sd, sx in (('L', 1), ('R', -1)):
        s = b.empty('SOCK.side.%s.1' % sd, P(sx * 0.90, (p0 + p1) / 2, (q0 + q1) / 2), tur)
        s['size'] = [round(L(p1 - p0), 2), round(L(q1 - q0), 2), 0.4]
        out.append(s)
    seg = lambda a, b: round((P(LX, *a) - P(LX, *b)).length, 3)
    walker['segments'] = {'thigh': seg(HIP, KNEE), 'shin': seg(KNEE, ANKLE), 'hip_height': round(L(GROUND - HIP[1]), 3),
                          'ankle_height': round(L(GROUND - ANKLE[1]), 3)}
    walker['limits_deg'] = LIMITS
    walker['tested'] = ('stride 2.0 m (pelvis +0.2), a foot 1 m higher (pelvis +0.3), crouch for the jump (pelvis -0.6), '
                        'turn 20 degrees a step, ground tilted 25 degrees every 45 (pelvis +0.4 to 0), no piece in '
                        'another, no leg under the ground')
    hull['walker'] = json.dumps(walker)
    meshes = [o for o in out if o.type == 'MESH']
    span = max(abs(v) for o in meshes for c in o.bound_box for v in (o.matrix_world @ Vector(c)).xy)
    hull['collision'] = {'radius': round(span, 2)}
    b.export(out, BUDGET)
    lo = [min((o.matrix_world @ Vector(c))[i] for o in meshes for c in o.bound_box) for i in range(3)]
    hi = [max((o.matrix_world @ Vector(c))[i] for o in meshes for c in o.bound_box) for i in range(3)]
    print('MECH F', round(F, 3), 'tri', tris(meshes), 'size', [round(h - l, 2) for l, h in zip(lo, hi)], 'span', round(span, 2))


def wreck():
    """The wreck: the intact pieces built again, each group moved whole to where the strip lays it, then joined in one
    body and burnt."""
    b = Mech('ratti_mech_distrutto')
    torso(b)
    back_jets(b)
    pelvis(b)
    for sx in (1, -1):
        leg(b, sx)
        arm(b, sx)
    objs = [o for o in b.m.c.objects if o.type == 'MESH']
    mid = lambda o: sum((v.co for v in o.data.vertices), Vector()) / len(o.data.vertices)
    kind = lambda o: o.name.split('_')[0]
    pod = lambda o: kind(o) == 'ARL' and mid(o).z < Z(372)
    groups = {'body': [o for o in objs if kind(o) == 'TOR' or kind(o) == 'ARL' and not pod(o)],
              'pelvis': [o for o in objs if kind(o) == 'PEL'],
              'armR': [o for o in objs if kind(o) in ('ARR', 'WPR')],
              'pod': [o for o in objs if pod(o) or kind(o) == 'WPL'],
              'thighL': [o for o in objs if kind(o) == 'THL'], 'lowerL': [o for o in objs if kind(o) in ('SHL', 'FTL')],
              'thighR': [o for o in objs if kind(o) == 'THR'], 'lowerR': [o for o in objs if kind(o) in ('SHR', 'FTR')]}

    def move(os, m):
        for o in os:
            o.data.transform(m)

    def floor(os):
        low = min(v.co.z for o in os for v in o.data.vertices)
        move(os, Matrix.Translation((0, 0, -low)))

    rot = lambda a, ax: Matrix.Rotation(math.radians(a), 4, ax)
    # the strip: everything low on the ground. The torso pitched nose down onto the ground, alone on its lowest
    # point; its right arm turned back against the pitch, hanging from it to the ground
    c0, sh = P(0.0, AXIS_S, 350), P(-SH_X, *SHOULDER)
    pitch = Matrix.Translation((0.0, Y(700), c0.z)) @ rot(-5, 'Y') @ rot(35, 'X') @ Matrix.Translation(-c0)
    move(groups['body'], pitch)
    low = min(v.co.z for o in groups['body'] for v in o.data.vertices)
    move(groups['body'], Matrix.Translation((0, 0, -low)))
    move(groups['armR'], Matrix.Translation((0, 0, -low)) @ pitch @ Matrix.Translation(sh) @ rot(-35, 'X')
         @ Matrix.Translation(-sh))
    floor(groups['armR'])
    # the pelvis knocked off the ring, lying behind the torso
    p0 = P(0.0, AXIS_S, 415)
    move(groups['pelvis'], Matrix.Translation((0.0, Y(752), 0.0)) @ rot(70, 'X') @ Matrix.Translation(-p0))
    floor(groups['pelvis'])
    # the left gun pod torn off, lying ahead with its gun
    c0 = P(GUN_X, 690, GUN_Z)
    move(groups['pod'], Matrix.Translation((W(GUN_X) + 0.4, Y(690) - L(82), 0.0)) @ rot(8, 'Z') @ Matrix.Translation(-c0))
    floor(groups['pod'])
    # the legs stretched back along the ground: the thigh turned level, the shin folded on back from the knee, the
    # foot's toes up at the end; the hip by the pelvis
    for sd, sx, a1, a2, s, dx in (('L', 1, 30, 100, 742, 0.15), ('R', -1, 24, 96, 760, -0.05)):
        h, k = P(sx * LX, *HIP), P(sx * LX, *KNEE)
        m1 = Matrix.Translation(h) @ rot(a1, 'X') @ Matrix.Translation(-h)
        k1 = m1 @ k
        m2 = Matrix.Translation(k1) @ rot(a2, 'X') @ Matrix.Translation(-k1)
        put = Matrix.Translation((h.x + dx - h.x, Y(s) - h.y, 0.0))
        move(groups['thigh' + sd], put @ m1)
        move(groups['lower' + sd], put @ m2 @ m1)
        floor(groups['thigh' + sd] + groups['lower' + sd])
    for i, o in enumerate(objs):
        o.name = 'HB_%03d' % i
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    body = b.join('HB', 'HULL_body', Vector((0, 0, 0)), hull)
    brucia.burn(body, {'VC.fgrigio': R.grey, 'VC.fcerchio': R.grey, 'VC.frosa': R.pink}, seed=11, spacing=(0.6, 1.2),
                area=0.30, reach=6.0, cells=(0.9, 0.5), seeds=(3, 4))
    span = max(abs(v) for c in body.bound_box for v in (body.matrix_world @ Vector(c)).xy)
    hull['collision'] = {'radius': round(span, 2)}
    b.export([hull, body], BUDGET)
    print('MECH WRECK tri', tris([body]), 'span', round(span, 2))


if __name__ == '__main__':
    mech()
    wreck()
