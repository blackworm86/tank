"""The Desert Rats' six-wheeled rover, by hand (2026-12-22, step 144; catalogo.toml ratti_rover), traced on the
Studio's construction sheet references/concepts/ratti_rover/ratti_rover-c01.png; no Meshy. The first version, boxes
summing the sheet up, was turned down by the director («rifallo seguendo più fedelmente le immagini»): this one is
traced point by point off the sheet's views.

Measured on the sheet against its 0-6 m bar (78.3 px a metre), the side view for the profile, the top and the front
views for the widths:
- 6.46 m from the nose to the tail, the roof at 2.07 m, the turret ring 1.43 m across and 0.17 m high, its middle 3.17 m
  from the nose; the axles 1.38, 3.97 and 5.31 m from the nose, the tyres 0.58 m in radius and 0.55 m wide;
- the hull 2.42 m wide at its sides, 2.9 m over the fenders, the tyres standing out to 3.05 m;
- the nose a long, almost flat bonnet rising gently to the windscreen, its tip thick (1.06 to 1.38 m off the ground) and
  its chin drawn in under it; one wide dark windscreen and two trapezoid windows in the cab's chamfers, two grey hatches
  on the cab's roof, the pink roof from 2.2 m back;
- the sides upright to 1.5 m, then a chamfer to the roof; under a crease at 1.35 m the hull draws in down to 0.77 m,
  closed between the wheels; wide faceted fenders over the wheels, part of the hull, one over the two rear wheels;
- on each side a big door with its window, hinges and handle, a step of pipe under it, a small panel and two big ones
  with their latches behind; at the tail a broken plane (upright, then leaning in to the roof), two doors with their
  windows, louvres in the chamfers, lamps and hooks; at the nose sunken lamps, two ribs on the bonnet, tow hooks.
Sheet grey `fgrigio` (#7C7F84), roof pink `frosa` (#D47FA3), tar black `fcatrame` for the crescent, the glass and the
dark outlines round the doors, the panels and the lamps; the rims mid grey `fcerchio`, a little lighter than the body,
the lamps' glass light `bare`; clean, no rust. The wreck's rust is the brown `fruggine`, away from the Horde's orange.
The wheels (second round, 2026-12-22): 20 sides, the sidewall open on a grey rim sunk 9 cm, half the tyre's diameter,
with its hub and six bolts; the tread in two staggered rows of blocks standing 4 cm proud, stepped seen from the front.

Out: assets/models/ratti_rover.glb and _distrutto, as the sheet's strip draws it: the nose down on the ground on its lost
front wheels, the roof caved in a V before the ring and the ring knocked askew in it, the whole body burnt face by face
(blackened grey and soot, patches of rust, little grey left, the pink dirty), the glass shattered, the left door and a
panel torn open, a small panel gone; the middle wheel torn off and lying crushed under the hull, the front ones burnt to
small rims, one rear tyre in shreds on its rim, the other rims bare. The vehicle
contract: HULL (extras: budget, collision, running), TYRE.L/R.01 (front, steering), .02, .03, TURRET (an empty on the
ring, where arma_laser.glb is fitted), FX.exhaust (a point, no pipe: the sheet draws none). Origin on the ground in the
middle of the length; Blender's frame, front -Y, x the rover's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_rover.py -- [export]"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import segni
import bmesh
from mathutils import Euler, Matrix, Vector
import bpy
import ruote
import brucia

LEN = 6.46
TYRE_R, TYRE_W, TYRE_X = 0.58, 0.55, 1.255
AXLES = (('01', 1.38), ('02', 3.97), ('03', 5.31))
WELL = TYRE_R * 2 + A.TRAVEL + 0.025           # the body's underside over the tyres at full travel
SIDE, ROOF_X, ROOF = 1.21, 0.96, 2.07          # the sides' half width, the roof's, the roof's height
CH_X, CH_Z, BELT = 1.07, 1.95, 1.50            # the chamfer from the upright side (to BELT) up to (CH_X, CH_Z)
CREASE, SKIRT, CORE = 1.35, 0.77, 0.93         # the crease, the lower hull's foot, the core's half width
SCREEN0, SCREEN1, ROOF0, TAIL = (1.00, 1.56), (1.62, 1.97), 2.20, 6.21   # windscreen foot, top; pink roof; tail top
RING_S, RING_RO, RING_RI, RING_H = 3.17, 0.715, 0.55, 0.17
MOON_S, MOON_R = 4.99, 0.62
ARCHES = ((0.65, 0.91, 1.80, 2.15), (3.37, 3.59, 5.95, 6.08))   # each arch: foot ahead, top ahead, top behind, foot behind
ARCH_TOP, FENDER_X = 1.27, 1.45
SAGS = ((ROOF0, 0.0), (2.85, 0.34), (3.50, 0.30), (5.00, 0.06), (TAIL, 0.0))   # the wreck's roof caved in a V: (s, deep)
NOSE_DROP, TAIL_DROP = 0.70, 0.25              # the wreck sunk on its lost front wheels, the nose on the ground
TORN, SHRED = ('L01', 'R01', 'L02'), ('L03',)  # the wreck's wheels: torn off, the tyre in pieces; the rest bare rims
RIM_R = 0.30                                   # the rims' radius (the tyres themselves: ruote.py)
RING_TILT = (math.radians(8) + math.atan2(NOSE_DROP - TAIL_DROP, LEN), math.radians(-5))   # the wreck's ring, askew
P1, P2, P3 = Vector((SIDE, 1.00, BELT)), Vector((0.84, 1.62, 1.97)), Vector((CH_X, 2.00, CH_Z))   # the cab's front facet
_N = (P2 - P1).cross(P3 - P1)
_N = -_N if _N.x < 0 else _N


def chamfer_x(z):
    """The side's half width at height z: upright to BELT, then the chamfer up to CH_Z."""
    return SIDE if z <= BELT else SIDE - (z - BELT) * (SIDE - CH_X) / (CH_Z - BELT)


def sag(s):
    """How deep the wreck's roof has caved in at s."""
    for (s0, d0), (s1, d1) in zip(SAGS, SAGS[1:]):
        if s0 <= s <= s1:
            return d0 + (d1 - d0) * (s - s0) / (s1 - s0)
    return 0.0


def lower_x(z):
    """The lower hull's half width at height z, drawn in from the crease to its foot."""
    return CORE + 0.05 + (z - SKIRT) / (CREASE - SKIRT) * (SIDE - CORE - 0.05)


def facet_x(s, z):
    """The half width of the cab's front facet's plane (P1, P2, P3) at (s, z)."""
    return P1.x - (_N.y * (s - P1.y) + _N.z * (z - P1.z)) / _N.x


def surf_x(s, z):
    """The side's half width at (s, z) over the belt: the chamfer, or the cab's facet where it cuts in."""
    return min(chamfer_x(z), facet_x(s, z))


def on_side(b, part, poly, k, sx, proud=0.02, out=lambda s: 0.0):
    """A plate of outline `poly` ((s, z) in order) laid on the side's upper surface, split where the cab's facet
    meets the chamfer so that each half lies flat on its plane."""
    g = lambda q: facet_x(*q) - chamfer_x(q[1])
    halves = ([], [])
    for i, a in enumerate(poly):
        c = poly[(i + 1) % len(poly)]
        ga, gc = g(a), g(c)
        halves[ga < 0].append(a)
        if (ga < 0) != (gc < 0):
            t = ga / (ga - gc)
            m = (a[0] + (c[0] - a[0]) * t, a[1] + (c[1] - a[1]) * t)
            halves[0].append(m); halves[1].append(m)
    for h in halves:
        if len(h) >= 3:
            b.solid(part, [(sx * (surf_x(s, z) + e + out(s)), s, z) for s, z in h for e in (-0.005, proud)], k)


class Rover(A.Build):
    """The Merchants' builder in the Rats' colours. Burnt, the grey stays grey under patches of soot and rust, the
    steel goes dark, and the hull sinks nose down (`lift`) on its lost front wheels."""

    def key(self, k):
        if not self.burnt:
            return k
        return {'steel': 'gunmetal'}.get(k, k)

    def lift(self, part, s):
        """How far the wreck's piece at s sits lower: nothing for the wheels, which stay on the ground."""
        if not self.burnt or part.startswith('TYRE'):
            return 0.0
        return NOSE_DROP + (TAIL_DROP - NOSE_DROP) * s / LEN

    def solid(self, part, pts, k):
        return self.m.solid(self._name(part), [self.P(x, s, z - self.lift(part, s)) for x, s, z in pts], self.key(k))

    def beam(self, part, a, c, w, k, sides=4):
        """A member from `a` to `c` (x, s, z), `w` thick."""
        a, c = self.P(*a), self.P(*c)
        a.z -= self.lift(part, a.y + LEN / 2); c.z -= self.lift(part, c.y + LEN / 2)
        d = (c - a).normalized()
        ref = Vector((0, 0, 1)) if abs(d.z) < 0.95 else Vector((1, 0, 0))
        u = d.cross(ref).normalized(); v = u.cross(d).normalized()
        pts = [q + u * (w / 2 * math.cos(2 * math.pi * (i + 0.5) / sides)) + v * (w / 2 * math.sin(2 * math.pi * (i + 0.5) / sides))
               for q in (a, c) for i in range(sides)]
        return self.m.solid(self._name(part), pts, self.key(k))

    def sym(self, part, pts, k):
        """One solid of `pts` (x, s, z) and their mirror across the middle."""
        return self.solid(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def pair(self, part, pts, k):
        """A solid of `pts` on each side."""
        for sx in (1, -1):
            self.solid(part, [(sx * x, s, z) for x, s, z in pts], k)

    def add(self, part, bm, k):
        """A piece made as a bmesh in the model's frame, lowered with the wreck."""
        for v in bm.verts:
            v.co.z -= self.lift(part, v.co.y + LEN / 2)
        return self.m.add(self._name(part), bm, self.key(k))


def wheel(b, tag, sd, sx, s):
    """A wheel (ruote.tyre). In the wreck: the front ones burnt to small rims on the ground, the middle one torn off (only
    the stub of its arm: the tyre lies crushed under the hull), one rear tyre in shreds on its rim, the rest bare rims."""
    part, k = 'TYRE_%s%s' % (sd, tag), sd + tag
    if b.burnt and k in TORN:
        if tag == '01':
            c = b.P(sx * (TYRE_X - 0.05), s, 0.22)
            b.m.cyl(b._name(part), tuple(c), 0.22, 0.24, 'gunmetal', axis='X', sides=8)
            b.m.cyl(b._name(part), (c.x + sx * 0.13, c.y, c.z), 0.09, 0.04, 'fruggine', axis='X', sides=6)
            return 0.22
        z = TYRE_R - b.lift('HULL', s)
        b.m.cyl(b._name(part), tuple(b.P(sx * (TYRE_X - 0.15), s, z)), 0.12, 0.14, 'gunmetal', axis='X', sides=8)
        return z
    if b.burnt and k in SHRED:
        c = b.P(sx * TYRE_X, s, 0.47)
        ruote.tyre(b.m, lambda: b._name(part), c, sx, 0.50, TYRE_W, keep=ruote.SHRED, rim='fruggine', key=b.key, rim_r=RIM_R)
        return 0.47
    if b.burnt:
        c = b.P(sx * TYRE_X, s, RIM_R + 0.03)
        ruote.tyre(b.m, lambda: b._name(part), c, sx, TYRE_R, TYRE_W, keep=lambda i: False, rim='gunmetal', key=b.key, rim_r=RIM_R)
        b.m.cyl(b._name(part), tuple(c), RIM_R + 0.03, TYRE_W * 0.62, 'fruggine', axis='X', sides=10)
        return RIM_R + 0.03
    ruote.tyre(b.m, lambda: b._name(part), b.P(sx * TYRE_X, s, TYRE_R), sx, TYRE_R, TYRE_W, key=b.key, rim_r=RIM_R)
    return TYRE_R


def ring_bm(c, ro, ri, h, sides=20):
    """The turret ring round `c` (its foot's middle): a hollow collar `ro` out, `ri` in, `h` high, its top's outer
    edge chamfered."""
    prof = [(ri, 0.0), (ro, 0.0), (ro, h - 0.05), (ro - 0.05, h), (ri, h)]
    bm = bmesh.new()
    rings = [[bm.verts.new((c.x + r * math.cos(2 * math.pi * i / sides), c.y + r * math.sin(2 * math.pi * i / sides), c.z + z))
              for i in range(sides)] for r, z in prof]
    for a, bb in zip(rings[1:], rings[2:] + rings[:1]):
        for i in range(sides):
            j = (i + 1) % sides
            bm.faces.new((a[i], a[j], bb[j], bb[i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return bm


def body(b, burnt):
    """The hull: the nose and the bonnet, the cab and the body, the core, the skirts, the fenders, the tail."""
    H = 'HULL'
    # the nose: its thick tip, the chin drawn in under it; then the bonnet rising gently to the windscreen's foot
    b.sym(H, [(0.83, 0.03, 1.38), (0.83, 0.03, 1.06), (0.88, 0.33, 0.80), (0.90, 0.62, 0.80), (0.90, 0.62, 1.42),
              (1.00, 0.40, 1.42)], 'fgrigio')
    b.sym(H, [(1.00, 0.40, 1.42), (1.02, 0.40, WELL), (1.05, SCREEN0[0], SCREEN0[1]), (1.05, SCREEN0[0], WELL),
              (0.83, 0.03, 1.38)], 'fgrigio')
    # the cab and the body: the windscreen leaning back to the cab's roof, the sides upright to BELT, the chamfer, the
    # roof, the tail's upper plane leaning in from its upright part
    up = [(SIDE, SCREEN0[0], WELL), tuple(P1), (1.05, SCREEN0[0], SCREEN0[1]), tuple(P2), tuple(P3), (ROOF_X, ROOF0, ROOF)]
    rear = [(ROOF_X, TAIL, ROOF), (CH_X, TAIL + 0.05, CH_Z), (SIDE, LEN, BELT), (SIDE, LEN, WELL)]
    b.sym(H, up + rear, 'fgrigio')                      # the wreck's V is bent in afterwards (burn)
    # the core between the wheels and the belly plate under it
    b.sym(H, [(CORE, 0.40, 0.80), (CORE, 0.40, WELL), (CORE, 6.30, 0.80), (CORE, 6.30, WELL), (0.85, 6.30, 0.72),
              (0.85, 0.45, 0.72)], 'gunmetal')
    if not burnt:                                       # the belly plate: in the wreck, torn off on the ground
        b.box(H, -0.55, 0.55, 0.55, 6.10, 0.50, 0.73, 'gunmetal')
    # the lower hull closed between the arches, drawn in from the crease to its foot
    s0, s1 = ARCHES[0][3], ARCHES[1][0]
    b.pair(H, [(x, s, z) for s in (s0, s1) for x, z in ((SIDE, CREASE), (SIDE, WELL), (CORE + 0.05, SKIRT), (CORE, SKIRT),
                                                         (CORE, CREASE))], 'fgrigio')
    # the tail under the leaning plane: upright to 1.06 m, then in to its foot
    b.sym(H, [(SIDE, 6.10, WELL), (SIDE, LEN, WELL), (SIDE, LEN, 1.06), (1.10, 6.33, SKIRT), (CORE, 6.12, SKIRT),
              (SIDE, 6.12, 0.95)], 'fgrigio')
    # the fenders: wide faceted arches over the wheels, standing out from the hull and wrapping the tyre's top
    for f0, t0, t1, f1 in ARCHES:
        for sx in (1, -1):
            for (sa, za), (sb, zb), dv in (((f0, SKIRT + 0.05), (t0, ARCH_TOP), -1), ((t1, ARCH_TOP), (f1, SKIRT + 0.05), 1)):
                pts = [(sx * x, s + dv * o, z + oz) for x in (CORE, FENDER_X) for (s, z), oz in (((sa, za), 0.0), ((sb, zb), 0.0),
                                                                                            ((sa, za), 0.06), ((sb, zb), 0.10))
                       for o in ((0.0,) if oz == 0.0 else (0.18,))]
                b.solid(H, pts, 'fgrigio')
            b.solid(H, [(sx * x, s, z) for s in (t0 - 0.04, t1 + 0.04) for x, z in ((CORE, ARCH_TOP), (FENDER_X, ARCH_TOP),
                                                                                    (FENDER_X - 0.06, ARCH_TOP + 0.12),
                                                                                    (SIDE, CREASE + 0.05), (CORE, CREASE))],
                    'fgrigio')
    # the rear fender's web between its two wheels
    b.pair(H, [(x, s, z) for s in (4.52, 4.78) for x, z in ((CORE, 1.00), (FENDER_X - 0.04, 1.00), (FENDER_X - 0.04, ARCH_TOP),
                                                            (CORE, ARCH_TOP))], 'fgrigio')


def cab_details(b, burnt):
    """The windscreen, the cab's side windows and hatches, the nose's lamps in their frames, ribs and hooks. In the
    wreck the glass is shattered: light shards left round the dark holes."""
    H = 'HULL'
    (s0, z0), (s1, z1) = SCREEN0, SCREEN1
    n = Vector((-(z1 - z0), s1 - s0)).normalized() * 0.02        # the glass's outward normal in (s, z)
    on_glass = lambda pts, k, o0, o1: b.solid(H, [
        (x * (0.88 - 0.12 * f), s0 + 0.05 + (s1 - s0 - 0.09) * f + n.x * o, z0 + 0.04 + (z1 - z0 - 0.07) * f + n.y * o)
        for x, f in pts for o in (o0, o1)], k)
    on_glass([(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)], 'fcatrame', 0.0, 1.0)
    if burnt:
        for tri in (((-1.0, 0.0), (-0.78, 0.0), (-0.95, 0.3)), ((0.35, 1.0), (0.58, 1.0), (0.5, 0.75)),
                    ((1.0, 0.3), (1.0, 0.62), (0.86, 0.45)), ((-0.12, 0.0), (0.08, 0.0), (0.0, 0.2))):
            on_glass(tri, 'bare', 1.0, 1.6)
    for sx in (1, -1):
        # the cab's side windows: trapezoids in the chamfers, their front edge leaning with the windscreen
        on_side(b, H, [(1.20, 1.62), (1.98, 1.62), (1.98, 1.90), (1.58, 1.90)], 'fcatrame', sx)
        if burnt:
            on_side(b, H, [(1.26, 1.63), (1.42, 1.63), (1.32, 1.72)], 'bare', sx, proud=0.032)
            on_side(b, H, [(1.97, 1.89), (1.97, 1.76), (1.86, 1.89)], 'bare', sx, proud=0.032)
        # the two grey hatches on the cab's roof
        rise = (ROOF - z1) / (ROOF0 - s1)
        b.solid(H, [(sx * x, s, z1 + (s - s1) * rise + dz) for x in (0.22, 0.66) for s in (1.68, 2.14) for dz in (0.0, 0.06)],
                'fgrigio')
        # the nose: the lamps at its corners, light glass in a dark frame; two ribs along the bonnet; the tow hooks
        b.box(H, *sorted((sx * 0.50, sx * 0.80)), 0.00, 0.05, 1.07, 1.23, 'fcatrame')
        if not burnt:
            b.box(H, *sorted((sx * 0.54, sx * 0.76)), -0.012, 0.02, 1.10, 1.20, 'bare')
        b.solid(H, [(sx * x, s, z + dz) for x in (0.36, 0.46) for s, z in ((0.20, 1.42), (0.98, 1.555)) for dz in (-0.02, 0.06)],
                'fgrigio')
        b.box(H, *sorted((sx * 0.46, sx * 0.62)), 0.12, 0.34, 0.72, 0.84, 'gunmetal')


def side_details(b, burnt):
    """Each side: the big door, its outline dark all round and cut slanting at its foot, with its window, hinges and
    handle; the step of pipe under it; the three panels standing proud in their dark frames, the big ones with two
    latches above and two below. In the wreck the left door is bent out, the left middle panel hangs open on its foot,
    the right small one is gone, the step is torn off."""
    H = 'HULL'
    d0, d1 = 2.25, 3.08
    for sx in (1, -1):
        out = 0.22 if burnt and sx == 1 else 0.0
        bend = lambda s: out * (s - d0) / (d1 - d0)

        def door(e0, e1, g, k):
            sa, sb, top, foot = d0 - g, d1 + g, 1.86 + g, 0.94 - g
            b.solid(H, [(sx * (chamfer_x(z) + e + bend(s)), s + (0.06 if z > 1.8 and s == sa else 0.0), z)
                        for s in (sa, sb) for z in (CREASE, BELT, top) for e in (e0, e1)], k)
            b.solid(H, [(sx * (lower_x(z) + e + bend(s)), s + (0.07 if z < 1.0 else 0.0) * (1 if s == sa else -1), z)
                        for s in (sa, sb) for z in (CREASE, foot) for e in (e0, e1)], k)

        door(-0.005, 0.012, 0.045, 'fcatrame')                          # the outline
        door(0.012, 0.035, 0.0, 'fgrigio')
        b.solid(H, [(sx * (chamfer_x(z) + e + bend(s)), s, z) for s, z in ((2.42, 1.62), (2.97, 1.62), (2.97, 1.82), (2.48, 1.82))
                    for e in (0.0, 0.05)], 'fcatrame')
        if burnt:
            b.solid(H, [(sx * (chamfer_x(z) + 0.055 + bend(s)), s, z) for s, z in ((2.44, 1.64), (2.60, 1.64), (2.48, 1.73))],
                    'bare')
        for z in (1.40, 1.72):                                          # the hinges at its front edge
            x = chamfer_x(z)
            b.solid(H, [(sx * xx, q, zz) for q in (2.14, 2.28) for xx, zz in ((x - 0.005, z), (x - 0.005, z + 0.10),
                                                                             (x + 0.06, z + 0.05))], 'gunmetal')
        x = SIDE + bend(2.94)
        b.box(H, *sorted((sx * (x + 0.03), sx * (x + 0.08))), 2.84, 3.02, 1.40, 1.46, 'gunmetal')   # the handle
        if not burnt:                                                   # the step of pipe, hung from the lower hull
            b.beam(H, (sx * 1.20, 2.33, 0.50), (sx * 1.20, 2.98, 0.50), 0.08, 'gunmetal', sides=4)
            b.solid(H, [(sx * x, q, z) for q in (2.40, 2.91) for x, z in ((1.00, 0.80), (1.00, 0.70), (1.20, 0.54))], 'gunmetal')
        # the small panel and the two big ones on the chamfer, in their dark frames
        for p0, p1, big in ((3.51, 3.81, False), (3.96, 4.80, True), (4.95, 5.81, True)):
            b.solid(H, [(sx * (chamfer_x(z) + o), s, z) for s in (p0 - 0.04, p1 + 0.04) for z in (1.53, 1.94) for o in (-0.005, 0.012)],
                    'fcatrame')
            if burnt and sx == -1 and not big:
                continue                                                # gone: the dark hole
            opened = burnt and sx == 1 and p0 == 3.96
            hx = chamfer_x(1.57)

            def lay(x, s, z):                                           # opened: swung 55 degrees out on its foot
                if not opened:
                    return (sx * x, s, z)
                dx, dz, a = x - hx, z - 1.57, math.radians(55)
                return (sx * (hx + dx * math.cos(a) + dz * math.sin(a)), s, 1.57 - dx * math.sin(a) + dz * math.cos(a))

            b.solid(H, [lay(chamfer_x(z) + o, s, z) for s in (p0, p1) for z in (1.57, 1.90) for o in (0.012, 0.045)], 'fgrigio')
            if big and not opened:
                for s in (p0 + 0.14, p1 - 0.14):                        # the latches over its top and bottom edges
                    for za, zb in ((1.86, 1.95), (1.52, 1.61)):
                        b.solid(H, [(sx * (chamfer_x(z) + o), q, z) for q in (s - 0.035, s + 0.035) for z in (za, zb)
                                    for o in (0.03, 0.06)], 'gunmetal')


def tail_details(b, burnt):
    """The tail: two doors over its upright and leaning planes in one dark outline, the line between them, their
    windows, handles and hasps; louvres of five slats in the chamfers; the lamps, light glass in dark frames; the
    bumper and the hooks."""
    H = 'HULL'
    lean = lambda z: TAIL + (ROOF - z) / (ROOF - BELT) * (LEN - TAIL)   # the leaning plane's s at height z
    b.box(H, -0.66, 0.66, LEN - 0.01, LEN + 0.012, 0.95, BELT, 'fcatrame')                       # the doors' outline
    b.solid(H, [(x, lean(z) + e, z) for x in (-0.66, 0.66) for z in (BELT, 1.96) for e in (-0.01, 0.012)], 'fcatrame')
    for sx in (1, -1):
        x0, x1 = sorted((sx * 0.025, sx * 0.62))
        b.box(H, x0, x1, LEN + 0.012, LEN + 0.03, 0.99, BELT, 'fgrigio')                          # the door's upright part
        b.solid(H, [(x, lean(z) + e, z) for x in (x0, x1) for z in (BELT, 1.92) for e in (0.012, 0.03)], 'fgrigio')
        b.solid(H, [(x, lean(z) + e, z) for x in sorted((sx * 0.12, sx * 0.52)) for z in (1.67, 1.84) for e in (0.03, 0.045)],
                'fcatrame')                                                                         # its window
        b.box(H, *sorted((sx * 0.08, sx * 0.20)), LEN + 0.03, LEN + 0.06, 1.35, 1.40, 'gunmetal')   # the handle
        b.box(H, *sorted((sx * 0.38, sx * 0.47)), LEN + 0.03, LEN + 0.06, 0.94, 1.04, 'gunmetal')   # the hasp
        # the louvres: a dark frame, five slats across it
        b.solid(H, [(sx * x, lean(z) + e, z) for x in (0.72, 1.00) for z in (1.58, 1.90) for e in (-0.01, 0.025)], 'fcatrame')
        for z in (1.62, 1.68, 1.74, 1.80, 1.86):
            b.solid(H, [(sx * x, lean(zz) + e, zz) for x in (0.75, 0.97) for zz in (z - 0.014, z + 0.014) for e in (0.025, 0.04)],
                    'fgrigio')
        b.box(H, *sorted((sx * 0.95, sx * 1.10)), LEN - 0.01, LEN + 0.03, 1.08, 1.30, 'fcatrame')   # the lamp's frame
        if not burnt:
            b.box(H, *sorted((sx * 0.975, sx * 1.075)), LEN + 0.03, LEN + 0.045, 1.11, 1.27, 'bare')
        b.box(H, *sorted((sx * 0.62, sx * 0.78)), 6.30, 6.52, 0.70, 0.80, 'gunmetal')               # the hooks
    b.box(H, -0.70, 0.70, 6.26, 6.44, 0.62, 0.86, 'gunmetal')                                      # the bumper's box


def ring(b, part, piv, tilt):
    """The hollow turret ring round `piv` (its foot's middle), its dark well and its notches, set by `tilt`."""
    bm = ring_bm(piv, RING_RO, RING_RI, RING_H)
    bmesh.ops.transform(bm, matrix=tilt, verts=bm.verts)
    b.m.add(b._name(part), bm, b.key('fgrigio'))
    well = b.m.cyl(b._name(part), tuple(piv + Vector((0, 0, 0.07))), RING_RI, 0.04, 'fcatrame', axis='Z', sides=10)
    well.data.transform(tilt)
    for i in range(4):                                                    # the notches round its top
        a = 2 * math.pi * (i + 0.5) / 4
        u, v = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
        o = b.m.solid(b._name(part), [piv + u * r + v * t + Vector((0, 0, RING_H + dz)) for r in (RING_RI - 0.01, RING_RI + 0.06)
                                      for t in (-0.04, 0.04) for dz in ((0.0, 0.025) if r > RING_RI else (0.0,))], 'gunmetal')
        o.data.transform(tilt)


def roof(b, burnt):
    """The pink roof with the crescent; the ring on it (in the wreck it is set afterwards, askew in the caved roof)."""
    H = 'HULL'
    b.sym(H, [(x, s, ROOF + dz) for s in (ROOF0, TAIL) for x, dz in ((ROOF_X + 0.01, 0.03), (ROOF_X + 0.045, -0.04), (0.0, 0.03))],
          'frosa')
    # the crescent, horns to the rover's right as on the sheet's top view, on the roof's back half
    bm = segni.crescent_bm(Matrix.Translation(b.P(0.0, MOON_S, ROOF + 0.03)) @ Matrix.Rotation(math.pi, 4, 'Z'), MOON_R, t=0.02,
                       steps=24)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.normal.z < -0.9], context='FACES_ONLY')
    b.add(H, bm, 'fcatrame')
    if not burnt:
        ring(b, H, b.P(0.0, RING_S, ROOF), Matrix.Identity(4))


def grey(n1, n2):
    """The rover's grey burnt (brucia): blackened grey and soot, brown rust, a little grey left."""
    return ('fruggine' if n2 > 0.62 else 'rbrown') if n1 > 0.64 else 'fcatrame' if n1 < 0.33 else \
        'fgrigio' if n2 > 0.78 else 'fasta'


def pink(n1, n2):
    """The rover's pink burnt: dirty pink under soot, a little rust."""
    return 'fcatrame' if n1 < 0.36 else 'fruggine' if n2 > 0.75 else 'frosporca'


def burn(b, o):
    """The wreck's body after the build (brucia.burn): cut through every piece at the V's folds, its big grey and pink
    faces cut by three families of slanting planes 0.45-0.9 m apart (patches, not squares), the roof bent down in the
    V of `sag` (the sides less, the more the lower), then each face painted from two smooth noises."""
    def bend(bm):
        for v in bm.verts:
            s = v.co.y + LEN / 2
            z0 = v.co.z + b.lift('HULL', s)
            w = min(max((z0 - BELT) / (ROOF + 0.05 - BELT), 0.0), 1.0)
            v.co.z -= sag(s) * w * (0.8 + 0.2 * max(0.0, 1 - abs(v.co.x) / SIDE))

    brucia.burn(o, {'VC.fgrigio': grey, 'VC.frosa': pink}, seed=7, spacing=(0.45, 0.9), area=0.12, reach=4.2,
                cells=(0.9, 0.5), seeds=(1, 2), cuts=[((0, b.Y(s), 0), (0, 1, 0)) for s, _ in SAGS], bend=bend)


def merge(b, prefix, into):
    """The pieces named <prefix>_* joined into the mesh of `into` (at the origin), their colours added to its slots."""
    tmp = b.join(prefix, '_tmp_' + prefix, Vector((0, 0, 0)), into.parent)
    me, names = into.data, [m.name for m in into.data.materials]
    bm = bmesh.new()
    bm.from_mesh(tmp.data)
    for f in bm.faces:
        nm = tmp.data.materials[f.material_index].name
        if nm not in names:
            me.materials.append(bpy.data.materials[nm]); names.append(nm)
        f.material_index = names.index(nm)
    bm.to_mesh(tmp.data)
    bm.free()
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.from_mesh(tmp.data)
    bm.to_mesh(me)
    bm.free()
    data = tmp.data
    bpy.data.objects.remove(tmp, do_unlink=True)
    bpy.data.meshes.remove(data)


def crushed_tyre(b):
    """The middle wheel torn off, crushed on the ground under the left side, leaning on the hull."""
    ruote.crushed(b.m, lambda: b._name('HULL'), b.P(1.30, 3.95, 0.37), TYRE_R * 0.9, TYRE_W)   # its low edge on the ground


BUDGET = 5000


def rover(burnt=False):
    b = Rover('ratti_rover' + ('_distrutto' if burnt else ''), LEN, burnt)
    rz = {}
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            rz[sd + tag] = wheel(b, tag, sd, sx, s)
    body(b, burnt)
    cab_details(b, burnt)
    side_details(b, burnt)
    tail_details(b, burnt)
    roof(b, burnt)
    if burnt:
        crushed_tyre(b)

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
            t['steer'] = 1 if tag == '01' else 0; t['r'] = r
            out.append(t)
    body_o = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    piv, tilt = b.P(0.0, RING_S, ROOF), Matrix.Identity(4)
    if burnt:
        burn(b, body_o)
        piv = b.P(0.0, RING_S, ROOF - sag(RING_S) - 0.02 - b.lift('HULL', RING_S))
        tilt = Matrix.Translation(piv) @ Euler((RING_TILT[0], RING_TILT[1], 0.0)).to_matrix().to_4x4() @ Matrix.Translation(-piv)
        ring(b, 'RING', piv, tilt)
        merge(b, 'RING', body_o)
    turret = b.empty('TURRET', tilt @ (piv + Vector((0, 0, RING_H))), hull)
    if burnt:
        turret.rotation_euler = (RING_TILT[0], RING_TILT[1], 0.0)
    out.append(turret)
    out.append(body_o)
    out.append(b.empty('FX.exhaust', b.P(-0.85, 6.05, ROOF + 0.05 - b.lift('HULL', 6.05)), hull))
    b.export(out, BUDGET)


if __name__ == '__main__':
    rover(False)
    rover(True)
