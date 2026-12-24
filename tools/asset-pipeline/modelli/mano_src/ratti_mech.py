"""The Desert Rats' two-legged mech, redrawn (2026-12-24, step 174; the director: «le animazioni sono grossolane, il
salto non sembra un salto, la geometria del mech é poco sexy. Voglio ridisegnarlo, in particolare zampe e "piedi", che
devono essere articolari»), traced by design/procedura-veicoli.md on the fourth sheet
references/concepts/ratti_mech/ratti_mech-c04.png; no Meshy. It took the place of the first mech (boxes on legs of
two pieces) when the director approved it, its walk and its jump (2026-12-24): it writes ratti_mech.glb and
ratti_mech_distrutto.glb among the game's models.

THE SCALE. The sheet's bar is wrong (it would make the mech 3.2 m tall). The director's height is 4.4 m with the
modules' plates on the roof: 58.6 px a metre, the ground at y 566.5 of the side view. The gun pods come out 0.85 m
wide, as the weapons' standard mount (0.8 x 0.6 x 0.35 m) wants.

Measured on the sheet in its pixels: the side view for the profile (the front to the left, the ring's axis at x 700),
the front view for the widths (its middle at x 1091), the back view for the radiator and the jets (its middle at
x 251), the top view for the plan (its middle at y 156). Where the top view is narrower than the front view (the
torso 1.98 against 2.17 m, the pods 0.76 against 0.85 m, the side toes' tips 0.60 against 0.79 m off the leg) the
front view rules (procedura-veicoli.md 1.2).
- 4.40 m tall, 4.88 m long from the muzzles to the jets' mouths, 2.17 m across the torso, 4.13 m across the pods,
  4.49 m across the feet; the guns' axes 1.64 m off the middle and 3.45 m up, the legs 1.44 m off the middle;
- the joints, side view (ahead of the hip, up): hip 0 / 2.36, knee +0.76 / 1.74, hock -0.73 / 1.03, ankle +0.06 / 0.35;
  the thigh 0.98 m, the shin 1.64 m, the metatarsus 1.04 m.

Shapes that make it read (procedura-veicoli.md 1.3), each as the sheet draws it:
- the torso, a faceted helmet: a pink roof in two gentle slopes with the black crescent, a glacis from the roof down
  to the brow, the upper sides chamfered in to the roof, the lower ones in to the floor; in front the cabin, the
  mech's face: a six-sided block jutting out between the two side blocks, a frame standing out of its front round a
  big glass leaning back (the upper half of the block, wider below), a three-cornered pane on each side, a plain nose
  and a dark chin; the side blocks' fronts cut back in plan, three dark louvres in each; behind, the radiator with
  its fins and under it two big jump jets pointing back, each on its gimbal; two modules' plates on the roof's back
  corners (the mech's top);
- every big piece in armour plates, as the sheet draws them (the director threw the sheet before out as «semplice»):
  the body dark, a plate on each of its faces drawn in from the edges, so a dark joint runs between two plates, its
  rim chamfered; three of the palette's greys between neighbouring plates (`armour`, the tones below). The torso
  and the pelvis are drawn by their planes (`polytope`) and the pods' ends are their octagon drawn in edge by edge
  (`inset_each`), so every face is flat and one plate: no joint runs across a face (the coordinator, 2026-12-24:
  «togli le diagonali fra due triangoli della stessa piastra»);
- the neck, a dark ring in two bands, the torso turning all round on it; the pelvis under it, faceted like a cup
  as the front view draws it: a flat panel in front and behind, a plane leaning back on each side of it, four planes
  leaning in to the flat bottom; a dark collar and the hips' balls at its sides;
- the gun pods, octagons in profile close to the torso on a thick shaft, the outer edges chamfered, a round boss and
  a small panel on the outer face, a modules' plate on top, the feed box behind (dark, a bolted plate on its side and
  on its back); on the pod's face the mount's dark frame, and the sheet's gun: sleeve, collar, barrel, a fat muzzle
  brake with its slots, a recuperator beside the sleeve;
- the legs, digitigrade, three segments: the thigh forward and down from the hip to the knee, two cheeks each of two
  plates (the upper lighter, the lower one behind coming down towards the knee, darker, a dark joint between them)
  and a plate over the two; the hip's drum the biggest of all (0.32 m in radius); the knee's guard on the thigh's
  end, lying on the knee's drum; the shin back and down to the hock, a thick plate with its corners cut, thicker
  towards the knee, its side plates cut square at their ends, the jump jet's housing on its back coming out from
  under the thigh and out of it the jet's bell, its dark mouth 0.36 m across with its lip (the back view's, nearly
  the shin's width: the widest that goes up between the thigh's cheeks, 0.39 m apart), forked at the hock; the
  metatarsus forward and down to the ankle, a bone and behind it a real piston (a barrel on the foot, a rod on the
  metatarsus, each on its pin); every joint a dark drum with lighter hubs. The shin folds up between the thigh's
  cheeks, housing and all: the knee bends 45 degrees past its rest (the housing's front upper corner is 8 cm lower
  than the sheet's for it), the hock 33;
- the foot: two lugs holding the ankle's drum, a low hub, three toes ahead (one straight, two splayed 36 degrees) and
  one behind, each of two pieces on a hinge drum, the last a claw sloping to the ground.
Sheet grey `fgrigio`, lighter `fcerchio` for the plates and the hubs, darker `fgrigioscuro` for the feed boxes, the
bosses and the frames, dark `fasta` for the joints, the neck, the radiator and the nozzles, tar `fcatrame` for the
glass, the louvres and the mouths, the roof `frosa`, the guns `gunmetal`; the crescent `finsegna` and under it our
stripe `nstriscia`, so the game shows one or the other (the player's version).

The contract (the walk is src/presentation/walker.rs; every piece rigid on its node, no skinning):
HULL (extras: budget, collision, walker) > PELVIS (the ring's lower band, the hips' balls) >
  TURRET (the torso, turning about Z on the ring) > ARM.<L|R> (the pod, lifting about X on the shoulder's shaft) with
      GUN.<L|R> (an empty on the mount: the recoil slides it back) > WEAPON.<L|R> (the sheet's gun, hidden when a
      weapon is fitted) and FX.muzzle.<L|R>; SOCK.gun.1 (left) and .2 (right) on the pods' faces; SOCK.side.<L|R>.1,
      the modules' plates on the pods' tops; SOCK.turret.roof.1, .2, the roof's plates; JET.1, .2, the torso's
      nozzles on their gimbals (turning about X to follow the thrust) with FX.jet.1, .2 in their mouths;
  LEG.<L|R>.THIGH (on the hip's ball: swing, turn, roll) > LEG.<L|R>.SHIN (knee) > LEG.<L|R>.META (hock) >
      LEG.<L|R>.FOOT (ankle: pitch) > LEG.<L|R>.TOE.<F|I|O|B>.1 (the hinge on the hub) > .2 (the claw's hinge);
      F ahead, I the inner and O the outer of the two splayed ones, B behind;
      LEG.<L|R>.PISTON.ROD under META and LEG.<L|R>.PISTON.CYL under FOOT, each on its pin: the code turns each
      towards the other's pin; FX.jet.3 (left), .4 (right) in the calves' nozzles, under SHIN.
Every FX.jet's -Y (Blender's) is the way its flame goes. Origin on the ground under the ring; Blender's frame,
front -Y, x the mech's left, metres.
The wreck, as the sheet's strip draws it (ratti_mech_distrutto.glb, HULL and one body; the strip is drawn
smaller, about 48 px a metre): the torso fallen forward off the ring, nose down and turned, its cabin blown open; the
left pod torn off, on the ground beside it with its gun along the ground, the right one hanging on its shaft, its
gun's mouth on the ground; behind, the pelvis kneeling on its legs, folded closer than the strip's (the coordinator:
about 8 m, not the strip's 10): one knee on the ground with its hock up and the foot turned over on its toes, the
other leg folded flat; the pistons gone; burnt face by face (brucia): dark burnt metal and soot, a few brown stains,
the roof dirty pink. 8.4 m long, 2.4 m tall.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_mech.py -- [export]"""
import os, sys, json, math, itertools
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import segni
import brucia
import ratti_rover as R
import bpy
import bmesh
from mathutils import Matrix, Vector
from forme import tris

PXM = 58.6                       # the sheet's pixels a metre: 4.4 m between the ground and the roof's plates
GROUND, AXIS = 566.5, 700.0      # the side view's ground and the ring's axis, px
HEIGHT = 4.4                     # the director's (2026-12-23)
TOP = GROUND - HEIGHT * PXM      # the roof plates' top, px (308.7; the sheet draws 309)
BUDGET, WRECK_BUDGET = 7000, 5000   # the whole one: the coordinator's leave (2026-12-24) for the plates, the cabin and the legs; it uses 6046
# the leg, side view px (s, z): hip, knee, hock (garretto), ankle; its middle off the mech's middle, px
HIP, KNEE, HOCK, ANKLE = (699.8, 428.5), (655.3, 464.8), (742.4, 505.9), (696.4, 545.9)
LX, BALL = 84.4, 54.0            # the leg's middle plane and the hip's ball, px off the mech's middle
POD_X, GUN_Z, POD_FACE = 96.0, 364.5, 645.0   # the pod's middle (px off the middle), the gun's axis, the mount's face
SHOULDER = (698.5, 364.5)        # the pod's shaft
SPLAY = 36.0                     # the side toes, degrees off straight ahead
TOE = {'F': (0.0, 20.4, 43.9, 73.4), 'O': (SPLAY, 20.4, 43.9, 73.4), 'I': (-SPLAY, 20.4, 43.9, 73.4),
       'B': (180.0, 20.4, 33.0, 57.4)}   # each toe: its angle, then the hub's hinge, the claw's hinge, the tip (px out)
TOE_Z = (559.0, 558.75)          # the two hinges' height, px
PIN_ROD, PIN_CYL = (748.9, 519.4), (713.0, 549.0)   # the piston's pins: on the metatarsus by the hock, on the foot
ROD_LEN, CYL_LEN = 38.0, 26.0    # px: the rod stays in the barrel from 42 to 63 px between the pins
JET = (27.0, 776.5, 380.0)       # a torso nozzle's gimbal: px off the middle, s, z
CHEEK = (11.5, 15.5)             # a thigh's cheek, px off the leg's middle plane: the shin folds up between the two
SHIN_W = 10.2                    # the shin's plate, half its width, px
HIP_R = 19.0                     # the hip's drum, px (0.32 m: the sheet's biggest drum)
THIGH_JOINT = 449.5              # the level joint between the thigh's two plates, px
NOZZLE_BOX = ((29, 12), (29, 19), (48, 26.3), (54, 27), (57, 24), (57, 9))   # the calf jet's housing on the shin (px along, px behind)
NOZZLE_W = 7.0                   # half its width, px
NOZZLE = ((53.0, 19.0), (62.0, 19.0), (70.5, 19.0))   # the bell out of its end: throat, waist, mouth
NOZZLE_R = (7.0, 9.3, 10.0)      # its radii there, px: the mouth 0.36 m with its lip, nearly the shin's width (the back view)
# The joints' free ranges from rest, degrees, measured on the model with the joints moved TOGETHER (the leg over the
# whole space its solution uses, the four joints of its plane over a grid, the torso all the way round with the arms
# raised: nothing enters anything inside them), two degrees inside what was found. Signs: the model's turns about a
# node's own X (hip + swings the thigh back, knee + folds, hock - folds, ankle + puts the toes down), the hip's yaw about
# Z and roll about Y for the left leg (the right mirrors). `hock_ankle_min`: hock + ankle never under it (the front toe
# would meet the shin); `hip_knee_max`: hip + knee never over it (the leg thrown up behind would meet the pod). The
# ankle is a hinge: the foot rolls with the leg. `hip_turned_in`: the thigh turned in past `yaw_under` stops at
# `hip_min` (raised higher it would meet the torso). `toes`: each toe's two hinges, + lifts the toe; `hind_toe_up`: the
# hind toe lifts `at_rest` at most, less by `less_per_ankle_deg` for every degree the ankle puts the toes down (the
# piston's barrel comes down over it).
JOINTS = {'hip': [-42, 55], 'hip_yaw': [-43, 38], 'hip_roll': [-18, 8], 'knee': [-37, 43], 'hock': [-31, 58], 'ankle': [-49, 18],
          'ankle_roll': [-4, 4], 'hock_ankle_min': -46, 'hip_knee_max': 76, 'delta': [-40, 60], 'torso': 'free',
          'hip_turned_in': {'yaw_under': -8, 'hip_min': -36}, 'hind_toe_up': {'at_rest': 27, 'less_per_ankle_deg': 1.15},
          'arm': [-45, 10], 'jet': [-67, 9],
          'toes': {'F': [[-47, 61], [-18, 20]], 'O': [[-47, 37], [-18, 20]], 'I': [[-47, 37], [-18, 20]], 'B': [[-42, 27], [-18, 20]]}}
# The foot's sizes the walk keeps off the ground (src/presentation/mech_gait.rs), metres.
FOOT_SIZES = {'half': 0.30, 'toe_half': 0.12, 'toe_nose': 0.06}
# How far the arms rise (degrees) at each turn of the torso, every 5 degrees from 0: the pod's back comes down on the
# hip's drum where the torso is turned a little off the legs' line; the worst over the legs' poses of a stride.
ARM_UP = [38, 38, 34, 29, 25, 24, 24, 28, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 35, 24, 24, 22, 20, 18, 17, 29, 30, 31, 28, 25, 24, 24, 28, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 38, 22, 17, 17, 17, 17, 19, 23, 29, 28, 24, 24, 25, 29, 34, 38]
LOW = False                      # the wreck's pieces: fewer sides, no hubs, no chamfers (its burns cost the triangles)
WRECK_PITCH = 22.0               # the wreck: the torso's nose down, degrees
WRECK_POD = (2.0, -1.2, 0.0)     # the torn pod's gun root on the ground, m
WRECK_LEGS = (-0.1, 0.55, 0.0)   # the kneeling pelvis behind the torso, m


def P(x, s, z):
    """The sheet's px to Blender's metres: x off the middle (the mech's left +), s along the side view, z down it."""
    return Vector((x / PXM, (s - AXIS) / PXM, (GROUND - z) / PXM))


def L(px):
    return px / PXM


def along(a, c):
    """The axes of a member from a to c (side px): the point at t px along it and m px off it, behind and below a
    member that goes forward and down (the thigh, the metatarsus), behind and above one that goes back and down (the
    shin)."""
    d = Vector((c[0] - a[0], c[1] - a[1])).normalized()
    n = Vector((d.y, -d.x))
    return lambda t, m: (a[0] + d.x * t + n.x * m, a[1] + d.y * t + n.y * m)


def inset(poly, ch):
    """The polygon drawn in by `ch` px along every edge (mitred corners)."""
    n = len(poly)
    area = sum(poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1] for i in range(n))
    sg = 1.0 if area > 0 else -1.0
    out = []
    for i in range(n):
        p0, p1, p2 = Vector(poly[i - 1]), Vector(poly[i]), Vector(poly[(i + 1) % n])
        e1, e2 = (p1 - p0).normalized(), (p2 - p1).normalized()
        n1, n2 = Vector((-e1.y, e1.x)) * sg, Vector((-e2.y, e2.x)) * sg
        k = 1.0 + n1.dot(n2)
        m = (n1 + n2) / k if k > 0.2 else (n1 + n2)
        out.append((p1.x + m.x * ch, p1.y + m.y * ch))
    return out


def clip(poly, z, above):
    """The part of the side outline `poly` above (smaller px) or below the level line z."""
    inside = (lambda q: q[1] <= z) if above else (lambda q: q[1] >= z)
    out = []
    for i, a in enumerate(poly):
        c = poly[(i + 1) % len(poly)]
        if inside(a):
            out.append(a)
        if inside(a) != inside(c):
            k = (z - a[1]) / (c[1] - a[1])
            out.append((a[0] + (c[0] - a[0]) * k, z))
    return out


def arc(c, r, a0, a1, steps):
    """Points on the circle round c (side px) from a0 to a1 degrees (0 back, 90 down, as the px run)."""
    return [(c[0] + r * math.cos(math.radians(a0 + (a1 - a0) * i / steps)),
             c[1] + r * math.sin(math.radians(a0 + (a1 - a0) * i / steps))) for i in range(steps + 1)]


def inset_each(poly, ds):
    """The polygon with each edge i (from corner i to the next) drawn in by ds[i] px, its corners where the moved edges
    meet: every edge stays parallel to its own, so a wall between the two outlines is made of flat faces."""
    n = len(poly)
    area = sum(poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1] for i in range(n))
    sg = 1.0 if area > 0 else -1.0
    lines = []
    for i in range(n):
        p, q = Vector(poly[i]), Vector(poly[(i + 1) % n])
        e = (q - p).normalized()
        lines.append((p + Vector((-e.y, e.x)) * sg * ds[i], e))
    out = []
    for i in range(n):
        (p, e), (q, g) = lines[i - 1], lines[i]
        k = (q - p).cross(g) / e.cross(g)
        out.append(tuple(p + e * k))
    return out


def polytope(planes, inside, mirror=False):
    """The corners (x, s, z px) of the convex body shut in by `planes`, each given by three of its points, `inside` a
    point within; with `mirror` every plane also across the middle. A body drawn by its planes has one flat face a
    plane, so its plates have one edge between two of them and no joint across a face."""
    ps = []
    for pl in list(planes) + ([[(-x, s, z) for x, s, z in pl] for pl in planes] if mirror else []):
        a, c, d = (Vector(q) for q in pl)
        n = (c - a).cross(d - a).normalized()
        k = n.dot(a)
        if n.dot(Vector(inside)) > k:
            n, k = -n, -k
        if not any((n - m).length < 1e-6 and abs(k - j) < 1e-6 for m, j in ps):
            ps.append((n, k))
    out = []
    for i, j, l in itertools.combinations(range(len(ps)), 3):
        m = Matrix((ps[i][0], ps[j][0], ps[l][0]))
        if abs(m.determinant()) < 1e-6:
            continue
        v = m.inverted() @ Vector((ps[i][1], ps[j][1], ps[l][1]))
        if all(n.dot(v) <= k + 1e-4 for n, k in ps) and not any((v - o).length < 1e-3 for o in out):
            out.append(v)
    return [tuple(v) for v in out]


def level(z):
    return [(0, 0, z), (10, 0, z), (0, 10, z)]


def across(s):
    return [(0, s, 0), (10, s, 0), (0, s, 10)]


def beside(x):
    return [(x, 0, 0), (x, 10, 0), (x, 0, 10)]


class Mech(A.Build):
    def __init__(self, name):
        super().__init__(name, 0.0)

    # ---- pieces in the mech's own px ---------------------------------------------------------------------------
    def hull(self, part, pts, k):
        """One convex solid of (x, s, z) px."""
        return self.m.solid(self._name(part), [P(*q) for q in pts], k)

    def mirror(self, part, pts, k):
        """The solid of `pts` and its mirror across the middle, as one."""
        return self.hull(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def armour(self, part, pts, tone, mirror=False, gap=1.1, ch=1.0, lift=0.5, core='fasta', small=0.1):
        """A convex body of (x, s, z) px in armour plates, as the sheet draws every piece: the body itself dark (the
        joints between the plates), and on each of its faces a plate drawn in `gap` px from the face's edges, its rim
        chamfered by `ch` px, standing `lift` px proud. `tone(normal, middle)` gives a plate's colour. A face too
        small for it takes a plate to its edges; one under `small` m², or looking down, a plate with no rim (the
        triangles go where they are seen). The wreck's (LOW): the bare faces in their colours."""
        bm = bmesh.new()
        for q in list(pts) + ([(-x, s, z) for x, s, z in pts] if mirror else []):
            bm.verts.new(P(*q))
        bmesh.ops.convex_hull(bm, input=bm.verts[:])
        bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(1.0), verts=bm.verts[:], edges=bm.edges[:])
        loose = [v for v in bm.verts if not v.link_faces]
        if loose:
            bmesh.ops.delete(bm, geom=loose, context='VERTS')
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        out = {}
        for f in bm.faces:
            n, o = f.normal.copy(), f.verts[0].co.copy()
            m = out.setdefault(tone(n, f.calc_center_median()), bmesh.new())
            if LOW:
                m.faces.new([m.verts.new(v.co) for v in f.verts])
                continue
            u = (f.verts[1].co - o).normalized()
            w = n.cross(u)
            poly = [((v.co - o).dot(u), (v.co - o).dot(w)) for v in f.verts]
            cnt = len(poly)

            def sound(pl):
                return all((Vector(pl[(i + 1) % cnt]) - Vector(pl[i])).dot(Vector(poly[(i + 1) % cnt]) - Vector(poly[i])) > L(0.6) ** 2
                           for i in range(cnt))

            base, top = inset(poly, L(gap)), inset(poly, L(gap + ch))
            if not sound(base):
                base = top = poly
            elif not sound(top):
                top = base
            at = lambda q, h: o + u * q[0] + w * q[1] + n * h
            if base is not poly and (f.calc_area() < small or n.z < -0.25):
                m.faces.new([m.verts.new(at(q, L(lift))) for q in base])
                continue
            lo = [m.verts.new(at(q, 0.0)) for q in base]
            hi = [m.verts.new(at(q, L(lift))) for q in top]
            for i in range(cnt):
                j = (i + 1) % cnt
                m.faces.new((lo[i], lo[j], hi[j], hi[i]))
            m.faces.new(hi)
        if LOW:
            bm.free()
        else:
            self.m.add(self._name(part), bm, core)
        return [self.m.add(self._name(part), m, k) for k, m in out.items()]

    def loft(self, part, sections, k, caps=(True, True)):
        """A body through `sections`, each a list of world points of the same count in the same order: quads between
        them, the two ends closed (an end may be any simple polygon, hollowed too)."""
        bm = bmesh.new()
        rings = [[bm.verts.new(p) for p in sec] for sec in sections]
        n = len(rings[0])
        for a, c in zip(rings, rings[1:]):
            for i in range(n):
                j = (i + 1) % n
                bm.faces.new((a[i], a[j], c[j], c[i]))
        if caps[0]:
            bm.faces.new(rings[0][::-1])
        if caps[1]:
            bm.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        return self.m.add(self._name(part), bm, k)

    def tube(self, part, a, c, r0, r1, k, sides=10, caps=(True, True)):
        """A round piece from the world point a to c, r0 to r1 in radius (metres)."""
        d = (c - a).normalized()
        ref = Vector((0, 0, 1)) if abs(d.z) < 0.9 else Vector((0, 1, 0))
        u = d.cross(ref).normalized(); v = d.cross(u).normalized()
        ring = lambda p, r: [p + (u * math.cos(2 * math.pi * i / sides) + v * math.sin(2 * math.pi * i / sides)) * r
                             for i in range(sides)]
        return self.loft(part, [ring(a, r0), ring(c, r1)], k, caps)

    def plate(self, part, quad, k, proud=0.012, sunk=0.004, out=None):
        """A thin plate on the plane of the world points `quad`, standing `proud` out of it, away from the point
        `out` (the body's inside)."""
        q = [Vector(p) for p in quad]
        nrm = (q[1] - q[0]).cross(q[2] - q[0]).normalized()
        if out is not None and (q[0] - Vector(out)).dot(nrm) < 0:
            nrm = -nrm
        return self.loft(part, [[p - nrm * sunk for p in q], [p + nrm * proud for p in q]], k, caps=(False, True))


class Frame:
    """A way of placing pieces drawn in a member's own px: the leg's (dx off its middle plane, outwards; s; z), or a
    toe's (w across, u out from the ankle's upright, z), turned about the ankle's upright."""

    def __init__(self, b, sx, toe=None):
        self.b, self.sx, self.toe = b, sx, toe

    def at(self, dx, s, z):
        if self.toe is not None:
            a = math.radians(self.toe)
            u, w = s, dx
            dx, ds = u * math.sin(a) + w * math.cos(a), -u * math.cos(a) + w * math.sin(a)
            s = ANKLE[0] + ds
        return P(self.sx * (LX + dx), s, z)

    def prism(self, part, poly, d0, d1, k, ch=0.0, caps=(True, True)):
        """The side outline `poly` ((s, z) px, or a toe's (u, z)) drawn across from d0 to d1 px; with `ch` its two
        faces' edges chamfered by that much."""
        if ch and not LOW:
            secs = [(d0, inset(poly, ch)), (d0 + ch, poly), (d1 - ch, poly), (d1, inset(poly, ch))]
        else:
            secs = [(d0, poly), (d1, poly)]
        return self.b.loft(part, [[self.at(d, s, z) for s, z in pl] for d, pl in secs], k, caps)

    def drum(self, part, c, r, d0, d1, k, sides=12, caps=(True, True), r1=None):
        """A round piece across the member from d0 to d1 px, its axis through c (s, z)."""
        if LOW:
            if abs(d1 - d0) < 1.7:
                return None
            sides = max(6, sides - 4)
        return self.b.tube(part, self.at(d0, *c), self.at(d1, *c), L(r), L(r if r1 is None else r1), k, sides, caps)

    def slab(self, part, plan, z0, z1, k):
        """The plan outline `plan` ((dx, ds off the ankle) px) from z0 down to z1."""
        return self.b.loft(part, [[self.at(dx, ANKLE[0] + ds, z) for dx, ds in plan] for z in (z0, z1)], k)

    def hull(self, part, pts, k):
        return self.b.m.solid(self.b._name(part), [self.at(*q) for q in pts], k)


# =========================================================================================================== torso
def roof_z(s):
    """The grey roof's height (px) at s: two gentle slopes meeting on a ridge before the plates."""
    pts = ((666.0, 323.0), (728.0, 316.0), (764.0, 319.5))
    for (s0, z0), (s1, z1) in zip(pts, pts[1:]):
        if s <= s1:
            return z0 + (z1 - z0) * (s - s0) / (s1 - s0)
    return pts[-1][1]


CORNER = ((39.0, 631.0), (63.5, 650.0))     # a side block's front, cut back in plan: (half width, s) px
ROOF_PLATES = ((20.5, 45.5), (733.5, 758.0))   # the two modules' plates: across (px off the middle), along


def torso_tone(n, c):
    """The torso's plates: the glacis and the roof's rim lighter, the flanks and the chamfers below darker."""
    if n.z < -0.25 or abs(n.x) > 0.8:
        return 'fgrigioscuro'
    if n.y < -0.3 and n.z > 0.3:
        return 'fcerchio'
    return 'fgrigio'


def cabin_tone(n, c):
    """The cabin's: its chin darker, the face behind the glass dark."""
    if n.z < -0.25:
        return 'fgrigioscuro'
    if n.y < -0.5 and 0.2 < n.z < 0.9:
        return 'fasta'
    return 'fgrigio'


def pod_tone(sx):
    """A pod's: the top and the outer chamfers lighter, the outer face the sheet's grey, what looks at the torso and
    the ground darker."""
    def tone(n, c):
        if n.x * sx < -0.5 or n.z < -0.5:
            return 'fgrigioscuro'
        if n.x * sx > 0.9:
            return 'fgrigio'
        return 'fcerchio' if n.z > 0.3 or n.x * sx > 0.3 else 'fgrigio'
    return tone


def pelvis_tone(n, c):
    return 'fgrigioscuro' if n.z < -0.25 else 'fgrigio'


def torso(b):
    """The torso on the ring: the faceted helmet, the pink roof and its signs, the cabin, the louvres, the radiator,
    the nozzles' mounts, the roof's plates, the ring's upper band, the shoulders' shafts."""
    T = 'TOR'
    # the helmet by its planes, one flat face each (the sheet's chamfers have one edge between two of them): the roof's
    # two slopes, the chamfer and the face behind, the front, the glacis, the bottom and its chamfers; and on each
    # side the flank, the chamfer over it, the front corner cut back in plan with the chamfer over it, the corner
    # behind, the chamfer under the flank and the two corners under it
    main = polytope([[(0, 666, 323), (10, 666, 323), (0, 728, 316)], [(0, 728, 316), (10, 728, 316), (0, 764, 319.5)],
                     [(0, 764, 319.5), (10, 764, 319.5), (0, 767, 322)], [(0, 767, 322), (10, 767, 322), (0, 771, 388)],
                     across(631), [(34, 666, 323), (-34, 666, 323), (39, 631, 354)], level(403),
                     [(39, 631, 388), (-39, 631, 388), (30, 641, 403)], [(46, 759, 403), (-46, 759, 403), (52, 771, 388)],
                     beside(63.5), [(63.5, 663, 342), (63.5, 757, 342), (48.5, 728, 316)],
                     [(39, 631, 354), (39, 631, 388), (63.5, 650, 386)], [(39, 631, 354), (63.5, 650, 354), (34, 666, 323)],
                     [(63.5, 757, 342), (63.5, 759, 386), (52, 771, 388)], [(46, 648, 403), (46, 759, 403), (63.5, 650, 386)],
                     [(30, 641, 403), (46, 648, 403), (39, 631, 388)], [(52, 771, 388), (63.5, 759, 386), (46, 759, 403)]],
                    (0, 700, 360), mirror=True)
    b.armour(T, main, torso_tone)
    # the pink roof, a slab on the two slopes, its front corners cut; the crescent on the front slope, horns to the
    # mech's right as the top view draws it, and our stripe under the same place
    pink = [(33, 668), (47, 683), (47, 728), (47, 757), (42, 762.5)]
    b.mirror(T, [(x, s, roof_z(s) + dz) for x, s in pink for dz in (-3.0, 0.6)], 'frosa')
    tilt = math.atan2(323.0 - 316.0, 728.0 - 666.0)
    c = P(0.0, 703.0, roof_z(703.0) - 3.0)
    place = Matrix.Translation(c) @ Matrix.Rotation(tilt, 4, 'X') @ Matrix.Rotation(math.pi, 4, 'Z')
    for bm, k in ((segni.crescent_bm(place, L(24.0), t=0.03, steps=12), 'finsegna'),
                  (segni.stripe_bm(place, L(24.0), t=0.03), 'nstriscia')):
        low = [f for f in bm.faces if f.normal.z < -0.9]
        bmesh.ops.delete(bm, geom=low, context='FACES_ONLY')
        b.m.add(b._name(T), bm, k)
    # the cabin, the mech's face: a six-sided block jutting out between the side blocks; a frame standing out of its
    # front round a big glass leaning back (wider below), a three-cornered pane on each side, a plain nose under it
    eb, ab, bb, hb = (22, 664, 339.5), (29.5, 664, 358.5), (29.5, 664, 387), (20, 664, 399.5)      # on the torso
    ft, mm, ct, dn, gc = (21, 640, 341.5), (27.71, 640, 358.5), (23, 612.5, 370.5), (23, 612.5, 386.5), (19, 626.5, 400)
    b.armour(T, [eb, ab, bb, hb, ft, mm, ct, dn, gc], cabin_tone, mirror=True, gap=0.9, ch=0.8)
    inside = P(0, 650, 372)
    on = lambda x, k: P(x, ft[1] + (ct[1] - ft[1]) * k, ft[2] + (ct[2] - ft[2]) * k)       # on the glass' plane
    wide = lambda k: ft[0] + (ct[0] - ft[0]) * k
    k0, k1, g0, g1 = 0.03, 0.97, 0.19, 0.9
    gw = lambda k: 15.5 + (19.6 - 15.5) * (k - g0) / (g1 - g0)                                # the glass' half width
    b.plate(T, [on(-gw(g0), g0), on(gw(g0), g0), on(gw(g1), g1), on(-gw(g1), g1)], 'fcatrame', proud=0.016, out=inside)
    b.plate(T, [on(-2, g0 + 0.03), on(gw(g0) - 1, g0 + 0.03), on(gw(g1) - 1.2, g1 - 0.03), on(-gw(g1) + 9, g1 - 0.03)],
            'gunmetal', proud=0.019, out=inside)
    if not LOW:
        rim = lambda k: wide(k) - 1.0
        for quad in ([on(-rim(k0), k0), on(rim(k0), k0), on(gw(g0), g0), on(-gw(g0), g0)],
                     [on(-gw(g1), g1), on(gw(g1), g1), on(rim(k1), k1), on(-rim(k1), k1)],
                     [on(gw(g0), g0), on(rim(k0), k0), on(rim(k1), k1), on(gw(g1), g1)],
                     [on(-rim(k0), k0), on(-gw(g0), g0), on(-gw(g1), g1), on(-rim(k1), k1)]):
            b.plate(T, quad, 'fcerchio', proud=0.034, out=inside)
    for sx in (1, -1):
        tri3 = [Vector(P(sx * q[0], q[1], q[2])) for q in (ft, mm, ct)]
        mid3 = sum(tri3, Vector()) / 3
        b.plate(T, [mid3 + (q - mid3) * 0.6 for q in tri3], 'fcatrame', proud=0.016, out=inside)
    # three louvres in each side block's front, lying on the face cut back in plan
    (h0, s0), (h1, s1) = CORNER
    on = lambda h: s0 + (h - h0) * (s1 - s0) / (h1 - h0)
    for sx in (1, -1):
        for zc in (365.0, 373.5, 382.0):
            b.plate(T, [P(sx * 42, on(42), zc - 2.3), P(sx * 59, on(59), zc - 2.3), P(sx * 59, on(59), zc + 2.3),
                        P(sx * 42, on(42), zc + 2.3)], 'fcatrame', out=inside)
    # the radiator behind: its box, the dark back, four fins standing out of it
    b.hull(T, [(x, s, z) for x in (-44, 44) for s, z in ((764, 321), (784, 324), (764, 365), (784, 365))], 'fgrigioscuro')
    b.hull(T, [(x, s, z) for x in (-40, 40) for s in (764, 774.5) for z in (362, 372)], 'fgrigioscuro')
    b.hull(T, [(x, s, z) for x in (-40, 40) for s in (783.5, 785) for z in (329.5, 361.5)], 'fcatrame')
    for zc in (334.0, 342.0, 350.0, 358.0):
        b.hull(T, [(x, s, z) for x in (-41, 41) for s in (784, 788.5) for z in (zc - 1.6, zc + 1.6)], 'fasta')
    # the nozzles' mounts under it, the roof's plates on their feet (the mech's top), the ring's upper band, the shafts
    (p0, p1), (a0, a1) = ROOF_PLATES
    for sx in (1, -1):
        b.tube(T, P(sx * JET[0], 762, JET[2]), P(sx * JET[0], JET[1] - 1.0, JET[2]), L(9.0), L(9.0), 'fgrigioscuro', sides=10,
               caps=(False, True))
        b.hull(T, [(sx * x, s, z) for x in (p0 + 2, p1 - 2) for s in (a0 + 2, a1 - 2) for z in (TOP + 4.0, roof_z(a0) + 1)],
               'fasta')
        b.hull(T, [(sx * x, s, z) for x in (p0, p1) for s in (a0, a1) for z in (TOP, TOP + 4.5)], 'fcerchio')
        b.tube(T, P(sx * 62, *SHOULDER), P(sx * 71.5, *SHOULDER), L(12), L(12), 'fasta', sides=10, caps=(False, False))
    b.tube(T, P(0, AXIS, 408.5), P(0, AXIS, 401.5), L(40), L(40), 'fasta', sides=18)


def jet(b, part, sx):
    """One of the torso's two jump jets, a mesh of its own on its gimbal: the bell, its dark mouth. Returns the
    flame's point in the mouth."""
    x, s, z = JET
    b.tube(part, P(sx * x, s - 3.0, z), P(sx * x, s, z), L(7.0), L(11.0), 'fasta', sides=14, caps=(True, False))
    b.tube(part, P(sx * x, s, z), P(sx * x, 795, z), L(11.0), L(15.5), 'fasta', sides=14, caps=(False, True))
    b.tube(part, P(sx * x, 794.6, z), P(sx * x, 795.5, z), L(12.5), L(12.5), 'fcatrame', sides=14, caps=(False, True))
    return P(sx * x, 795.5, z)


# =========================================================================================================== pods
POD = [(645, 347), (656, 338), (720.5, 338), (733.5, 350.5), (733.5, 379), (720.5, 389.5), (654, 389.5), (645, 382)]
# its inner and outer ends, each edge parallel to the octagon's own: the chamfers between them are flat faces
POD_IN = inset_each(POD, (5.0, 5.5, 5.0, 5.0, 5.0, 5.0, 5.0, 5.0))
POD_OUT = inset_each(POD, (10.6, 12.0, 9.2, 7.5, 8.6, 9.5, 11.2, 7.0))
FEED = [(733, 346), (757, 344), (762, 349), (762, 381), (757, 386), (733, 386)]
POD_PLATE = ((81.0, 106.0), (667.0, 714.0), 335.0)   # the modules' plate on the pod: across, along, its top (px)


def pod(b, sx):
    """One gun pod: the octagon, its outer edges chamfered; the boss and the panel on its outer face, the modules'
    plate on top, the feed box behind with its two bolted plates."""
    ar = 'AR' + 'LR'[sx < 0]
    b.armour(ar, [(sx * x, s, z) for x, pl in ((68, POD_IN), (74, POD), (111, POD), (121, POD_OUT)) for s, z in pl], pod_tone(sx))
    b.tube(ar, P(sx * 120.5, *SHOULDER), P(sx * 124.5, *SHOULDER), L(13.5), L(13.5), 'fgrigioscuro', sides=12,
           caps=(False, True))
    b.plate(ar, [P(sx * 121, 656.5, 366.5), P(sx * 121, 678.5, 366.5), P(sx * 121, 678.5, 378.5), P(sx * 121, 656.5, 378.5)],
            'fgrigioscuro', proud=0.02, out=P(sx * 96, 690, 364))
    (x0, x1), (s0, s1), top = POD_PLATE
    b.hull(ar, [(sx * x, s, z) for x in (x0, x1) for s in (s0, s1) for z in (top, 338.3)], 'fcerchio')
    b.loft(ar, [[P(sx * x, s, z) for s, z in FEED] for x in (76, 113)], 'fgrigioscuro')
    b.plate(ar, [P(sx * 113, 741, 347), P(sx * 113, 760, 347), P(sx * 113, 760, 367), P(sx * 113, 741, 367)], 'fcerchio',
            proud=0.02, out=P(sx * 96, 750, 364))
    b.plate(ar, [P(sx * 80, 762, 352), P(sx * 110, 762, 352), P(sx * 110, 762, 381), P(sx * 80, 762, 381)], 'fcerchio',
            proud=0.02, out=P(sx * 96, 750, 364))
    return ar


def gun(b, sx):
    """The sheet's gun, a mesh of its own on the mount: the dark frame on the pod's face, the sleeve, the collar, the
    barrel, the muzzle brake with its slots, the recuperator beside the sleeve."""
    wp = 'WP' + 'LR'[sx < 0]
    c = P(sx * POD_X, POD_FACE, GUN_Z)
    prof = [(645, 11), (620, 11), (620, 9), (604, 9), (604, 6.5), (537, 6.5), (537, 9.5), (510, 9.5)]
    b.m.lathe(b._name(wp), [((s - AXIS) / PXM, L(r)) for s, r in prof], 'gunmetal', centre=(c.x, c.z), sides=10)
    b.tube(wp, P(sx * POD_X, 510.4, GUN_Z), P(sx * POD_X, 509.6, GUN_Z), L(5.5), L(5.5), 'fcatrame', sides=8, caps=(False, True))
    for s0 in (516.5, 525.5):                                       # the brake's slots, through it from side to side
        b.hull(wp, [(sx * (POD_X + x), s, GUN_Z + z) for x in (-9.9, 9.9) for s in (s0, s0 + 3.5) for z in (-3.6, 3.6)],
               'fcatrame')
    b.hull(wp, [(sx * (POD_X + x), s, z) for x in (-21, 21) for s in (642.6, 645.2) for z in (349, 382)], 'fasta')
    b.hull(wp, [(sx * (POD_X + x), s, z) for x in (-16.5, 16.5) for s in (642.0, 643) for z in (351.5, 379.5)], 'fcatrame')
    b.hull(wp, [(sx * x, s, z) for x in (76, 85.5) for s in (619, 642.5) for z in (359, 371)], 'fasta')
    return wp


# ========================================================================================================== pelvis
def pelvis(b):
    """The ring's lower band, the pelvis under it chamfered below, the plate on its front, the hips' balls."""
    T = 'PEL'
    b.tube(T, P(0, AXIS, 414.5), P(0, AXIS, 408.5), L(38.5), L(38.5), 'fgrigioscuro', sides=18)
    # a faceted cup, as the front view draws it: the flat panel in front and behind, a plane leaning back in plan on
    # each side of it, the sides, and under them four planes leaning in to the flat bottom
    cup = polytope([level(414), level(449.5), across(657.5), across(742.5),
                    [(0, 657.5, 436), (10, 657.5, 436), (0, 668, 449.5)], [(0, 742.5, 437), (10, 742.5, 437), (0, 731, 449.5)],
                    beside(39), [(22, 657.5, 0), (22, 657.5, 10), (39, 668, 0)], [(22, 742.5, 0), (22, 742.5, 10), (39, 731, 0)],
                    [(39, 0, 440), (39, 10, 440), (22, 0, 449.5)]], (0, 700, 430), mirror=True)
    b.armour(T, cup, pelvis_tone)
    for sx in (1, -1):
        b.tube(T, P(sx * 38.5, *HIP), P(sx * 45.5, *HIP), L(13), L(13), 'fgrigioscuro', sides=6 if LOW else 10, caps=(False, True))
        b.tube(T, P(sx * 45, *HIP), P(sx * (BALL + 1), *HIP), L(11.5), L(10), 'fasta', sides=10, caps=(False, True))


# ============================================================================================================ legs
def leg(b, sx):
    """One leg, each piece a mesh on its joint: thigh, shin, metatarsus, the piston's rod and barrel, the foot and
    its eight toe pieces. Returns the pieces' names, the toes' points, the calf jet's flame point and its way."""
    sd = 'LR'[sx < 0]
    f = Frame(b, sx)
    th, sh, mt, ft, pr, pc = ('%s%s' % (k, sd) for k in ('TH', 'SH', 'MT', 'FT', 'PR', 'PC'))

    # ---- the thigh: the shaft on the hip's ball; two cheeks a shin's width apart, each of two plates (the upper
    # lighter, the lower one coming down behind towards the knee, darker) on a dark back that shows in the joint
    # between them; the plate over the two that closes it above and in front; the hip's big drum outside, the joint's
    # body between the cheeks; the knee's caps; the knee's guard on its end, lying on the knee's drum. The shin folds
    # up between the cheeks, its nozzle with it.
    t = along(HIP, KNEE)
    lk = math.hypot(KNEE[0] - HIP[0], KNEE[1] - HIP[1])
    top = math.degrees(math.atan2(KNEE[1] - HIP[1], KNEE[0] - HIP[0])) + 90.0        # the knee's cap from above ...
    cheek = [t(-6, -12.5), t(44, -15)] + arc(KNEE, 15.0, top, top - 180.0, 4) + [t(22, 21), t(4, 24), t(-10, 16),
                                                                                 t(-14, 2), t(-11, -11)]
    for d0, d1 in ((-CHEEK[1], -CHEEK[0]), CHEEK):
        f.prism(th, clip(cheek, THIGH_JOINT - 0.7, True), d0, d1, 'fgrigio', ch=1.0)
        f.prism(th, clip(cheek, THIGH_JOINT + 0.7, False), d0, d1, 'fgrigioscuro')
        if not LOW:
            f.prism(th, clip(clip(cheek, THIGH_JOINT + 0.8, True), THIGH_JOINT - 0.8, False), d0 + 0.7, d1 - 0.7, 'fasta',
                    caps=(d0 < 0, d0 > 0))
    f.prism(th, [t(-6, -12.5), t(46, -14.8), t(46, -12.4), t(-6, -10.2)], -CHEEK[0], CHEEK[0], 'fgrigio')
    f.drum(th, HIP, 7.5, -31.5, -CHEEK[1], 'fasta', sides=8, caps=(True, False))
    f.drum(th, HIP, 12.0, -CHEEK[1] - 3.0, -CHEEK[1] - 8.5, 'fasta', sides=10, caps=(False, True))
    # the drum's cover between the cheeks, over the top and the front only: behind, the folding shin's nozzle comes up
    f.prism(th, arc(HIP, HIP_R, -72, -150, 4) + arc(HIP, HIP_R - 2.6, -150, -72, 4), -CHEEK[0], CHEEK[0], 'fgrigio')
    f.drum(th, HIP, 17.0, -CHEEK[1], -CHEEK[1] - 3.0, 'fasta', sides=12, caps=(False, True))
    f.drum(th, HIP, HIP_R, CHEEK[1], CHEEK[1] + 3.5, 'fasta', sides=14, caps=(False, True))
    f.drum(th, HIP, 12.5, CHEEK[1] + 3.5, CHEEK[1] + 5.1, 'fgrigio', sides=12, caps=(False, True))
    f.drum(th, HIP, 6.5, CHEEK[1] + 5.1, CHEEK[1] + 6.3, 'fcerchio', sides=8, caps=(False, True))
    for sg in (1, -1):
        f.drum(th, KNEE, 14.7, sg * CHEEK[1], sg * (CHEEK[1] + 4.0), 'fasta', sides=12, caps=(False, True))
    f.drum(th, KNEE, 11.0, CHEEK[1] + 4.0, CHEEK[1] + 5.5, 'fgrigio', sides=10, caps=(False, True))
    f.drum(th, KNEE, 7.5, CHEEK[1] + 5.5, CHEEK[1] + 6.7, 'fcerchio', sides=8, caps=(False, True))
    guard = [(649, 450), (641, 445.5), (629.5, 463), (638.5, 482.5), (646.5, 478.8)] + arc(KNEE, 15.3, 124, 245, 5)
    f.prism(th, guard, -17, 17, 'fgrigio', ch=1.4)

    # ---- the shin: the knee's hub; a thick plate, its corners cut, narrow enough to go between the thigh's cheeks;
    # at the hock a cross piece and two side plates forked round the metatarsus' tongue, the hock's caps; the jump jet
    # lying sunk in the plate's back, its mouth to the hock
    s_ = along(KNEE, HOCK)
    f.drum(sh, KNEE, 11.5, -SHIN_W, SHIN_W, 'fasta', sides=10, caps=(False, False))
    # the plate's underside rises to the hock in the middle, where the folded metatarsus comes up; the sheet's
    # lower edge is the side plates', drawn on towards the knee as far as the thigh's cheeks let them when it folds
    body = [s_(2, -10), s_(7, -11.5), s_(15, -21.2), s_(34, -19.3), s_(46, -18.0), s_(48, -11.6), s_(80, 6), s_(83, 8.5),
            s_(32, 13.7), s_(24, 13), s_(10, 9.5), s_(3, 8)]
    f.prism(sh, body, -SHIN_W, SHIN_W, 'fgrigio', ch=1.8)
    f.prism(sh, [s_(76, 4), s_(83.5, 8.6), s_(83.5, 9.6), s_(76, 9.6)], -CHEEK[1], CHEEK[1], 'fgrigioscuro')
    # the side plates end cut square beside the plate's thick part, a block joining each to it: no thin point
    side = [s_(76, 9.6), (731.5, 490.5)] + arc(HOCK, 14.4, -90, 135, 5) + [s_(80, -14.3), s_(44, -18.2), s_(44, -13.7),
                                                                         s_(76, 5.2)]
    for d0, d1 in ((-CHEEK[1], -12.5), (12.5, CHEEK[1])):
        f.prism(sh, side, d0, d1, 'fgrigio')
        e0, e1 = sorted((min(d0, d1, key=abs) * 0.82, min(d0, d1, key=abs) * 1.01))
        if not LOW:
            f.prism(sh, [s_(43, -18.3), s_(46.5, -18.0), s_(46.5, -13.0), s_(43, -13.5)], e0, e1, 'fgrigio')
    for sg in (1, -1):
        f.drum(sh, HOCK, 14.4, sg * CHEEK[1], sg * (CHEEK[1] + 4.0), 'fasta', sides=12, caps=(False, True))
    f.drum(sh, HOCK, 9.0, CHEEK[1] + 4.0, CHEEK[1] + 5.4, 'fgrigio', sides=10, caps=(False, True))
    f.drum(sh, HOCK, 5.6, CHEEK[1] + 5.4, CHEEK[1] + 6.5, 'fcerchio', sides=8, caps=(False, True))
    # the jump jet where the sheet has it, on the plate's back towards the hock: its housing (lower towards the knee:
    # it goes up under the thigh's plate when the knee folds) and the round nozzle out of its end
    f.prism(sh, [s_(a, u) for a, u in NOZZLE_BOX], -NOZZLE_W, NOZZLE_W, 'fgrigioscuro', ch=1.2)
    j0, j1, j2 = (f.at(0, *s_(*q)) for q in NOZZLE)
    way = (j2 - j0).normalized()
    sides = 6 if LOW else 12
    if LOW:
        b.tube(sh, j0, j2, L(NOZZLE_R[0]), L(NOZZLE_R[2]), 'fgrigioscuro', sides=sides, caps=(True, False))
    else:
        b.tube(sh, j0, j1, L(NOZZLE_R[0]), L(NOZZLE_R[1]), 'fgrigioscuro', sides=sides, caps=(True, False))
        b.tube(sh, j1, j2, L(NOZZLE_R[1]), L(NOZZLE_R[2]), 'fgrigioscuro', sides=sides, caps=(False, False))
    if not LOW:
        b.tube(sh, j2 - way * L(1.6), j2 + way * L(0.4), L(NOZZLE_R[2] + 0.6), L(NOZZLE_R[2] + 0.6), 'fasta', sides=sides)   # the dark lip
    b.tube(sh, j2, j2 + way * L(0.7), L(NOZZLE_R[2] - 1.3), L(NOZZLE_R[2] - 1.3), 'fcatrame', sides=sides, caps=(False, True))
    flame = j2 + way * L(0.7)

    # ---- the metatarsus: the hock's hub, the bone, the ankle's hub, the lug for the piston's rod
    m_ = along(HOCK, ANKLE)
    f.drum(mt, HOCK, 11.0, -11.2, 11.2, 'fasta', sides=10, caps=(False, False))
    f.prism(mt, [m_(-3, -12.5), m_(55, -12.5), m_(60, -8), m_(58, 1), m_(3, 1)], -11.2, 11.2, 'fgrigio', ch=1.8)
    f.drum(mt, ANKLE, 11.0, -11.2, 11.2, 'fasta', sides=10, caps=(False, False))
    f.prism(mt, [m_(-2, 7), m_(9, 7), m_(7, 18), m_(0.5, 18)], -4.5, 4.5, 'fasta')

    # ---- the piston: the rod on its pin by the hock, the barrel on its pin on the foot, each drawn towards the other
    d = Vector((PIN_CYL[0] - PIN_ROD[0], PIN_CYL[1] - PIN_ROD[1])).normalized()
    b.tube(pr, f.at(0, *PIN_ROD), f.at(0, PIN_ROD[0] + d.x * ROD_LEN, PIN_ROD[1] + d.y * ROD_LEN), L(3.0), L(3.0), 'fcerchio', sides=6)
    f.drum(pr, PIN_ROD, 4.6, -6, 6, 'fcerchio', sides=6)
    b.tube(pc, f.at(0, *PIN_CYL), f.at(0, PIN_CYL[0] - d.x * CYL_LEN, PIN_CYL[1] - d.y * CYL_LEN), L(5.2), L(5.2), 'fasta', sides=8)
    f.drum(pc, PIN_CYL, 5.2, -6, 6, 'fasta', sides=6)

    # ---- the foot: the two lugs round the ankle's drum, their caps, the hub, the barrel's lug, the toes' hinges
    lug = [(682, 558.5), (680.5, 548), (681, 540), (686.5, 536), (696.4, 534.4), (706.3, 536), (712, 541), (718.5, 558.5)]
    for d0, d1 in ((-17.5, -12.4), (12.4, 17.5)):
        f.prism(ft, lug, d0, d1, 'fgrigio')
    f.drum(ft, ANKLE, 9.0, 17.5, 19.5, 'fasta', sides=10, caps=(False, True))
    f.drum(ft, ANKLE, 5.6, 19.5, 20.6, 'fcerchio', sides=8, caps=(False, True))
    f.drum(ft, ANKLE, 9.0, -17.5, -19.2, 'fasta', sides=10, caps=(False, True))
    plan = [(-9, -20), (9, -20), (17.5, -11), (17.5, 14), (8, 20), (-8, 20), (-17.5, 14), (-17.5, -11)]
    f.slab(ft, plan, 558.5, GROUND, 'fgrigio')
    f.prism(ft, [(707, 558.5), (719, 558.5), (717, 546.5), (710, 545)], -4.5, 4.5, 'fasta')
    f.prism(ft, [(674, 558.5), (681, 541), (684, 541), (684, 558.5)], -8.5, 8.5, 'fgrigio')
    toes = {}
    for key, (ang, root, mid, tip) in TOE.items():
        tf = Frame(b, sx, toe=ang)
        tf.drum(ft, (root, TOE_Z[0]), 5.5, -7.25, 7.25, 'fasta', sides=8)
        p1, p2 = 'T%s%s1' % (key, sd), 'T%s%s2' % (key, sd)
        end = mid - 2.4
        r0, r1 = root + 3.6, min(root + 9.6, end - 3.5)
        tf.hull(p1, [(w, r0, z) for w in (-4.6, 4.6) for z in (556.5, GROUND)] +
                [(w, u, z) for w in (-7.25, 7.25) for u, z in ((r1, 552.5), (end - 3.5, 552.5), (end, 555), (end, GROUND), (r1, GROUND))], 'fgrigio')
        tf.drum(p1, (mid, TOE_Z[1]), 6.9, -8.25, 8.25, 'fasta', sides=8)
        base = mid + 2.4
        tf.hull(p2, [(w, base, z) for w in (-7.25, 7.25) for z in (552.6, GROUND)] +
                [(w, tip, z) for w in (-5.0, 5.0) for z in (GROUND - 5.0, GROUND)], 'fgrigio')
        toes[key] = (p1, p2, tf.at(0, root, TOE_Z[0]), tf.at(0, mid, TOE_Z[1]), tf.at(0, tip, GROUND))
    return {'th': th, 'sh': sh, 'mt': mt, 'ft': ft, 'pr': pr, 'pc': pc, 'toes': toes, 'flame': flame, 'way': way, 'f': f}


def aim(e, way):
    """Turn the empty so that its -Y goes along `way`."""
    e.rotation_euler = Vector((0, -1, 0)).rotation_difference(way).to_euler()


def mech():
    b = Mech('ratti_mech')
    torso(b)
    jets = {n: jet(b, 'JT%d' % n, sx) for n, sx in ((1, 1), (2, -1))}
    pelvis(b)
    legs = {sx: leg(b, sx) for sx in (1, -1)}
    arms = {sx: (pod(b, sx), gun(b, sx)) for sx in (1, -1)}

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    out = [hull]
    pel = b.join('PEL', 'PELVIS', P(0.0, AXIS, HIP[1]), hull)
    tur = b.join('TOR', 'TURRET', P(0.0, AXIS, 408.5), pel)
    out += [pel, tur]
    for n, sx in ((1, 1), (2, -1)):
        j = b.join('JT%d' % n, 'JET.%d' % n, P(sx * JET[0], JET[1], JET[2]), tur)
        e = b.empty('FX.jet.%d' % n, jets[n], j)
        aim(e, Vector((0, 1, 0)))
        out += [j, e]
    walker = {'rig': 2, 'px_m': PXM}
    for sx, g in legs.items():
        sd, f = 'LR'[sx < 0], g['f']
        t = b.join(g['th'], 'LEG.%s.THIGH' % sd, P(sx * BALL, *HIP), pel)
        s = b.join(g['sh'], 'LEG.%s.SHIN' % sd, f.at(0, *KNEE), t)
        m = b.join(g['mt'], 'LEG.%s.META' % sd, f.at(0, *HOCK), s)
        ft = b.join(g['ft'], 'LEG.%s.FOOT' % sd, f.at(0, *ANKLE), m)
        rod = b.join(g['pr'], 'LEG.%s.PISTON.ROD' % sd, f.at(0, *PIN_ROD), m)
        cyl = b.join(g['pc'], 'LEG.%s.PISTON.CYL' % sd, f.at(0, *PIN_CYL), ft)
        e = b.empty('FX.jet.%d' % (3 if sx > 0 else 4), g['flame'], s)
        aim(e, g['way'])
        out += [t, s, m, ft, rod, cyl, e]
        tips = {}
        for key, (p1, p2, root, mid, tip) in g['toes'].items():
            a = b.join(p1, 'LEG.%s.TOE.%s.1' % (sd, key), root, ft)
            c = b.join(p2, 'LEG.%s.TOE.%s.2' % (sd, key), mid, a)
            out += [a, c]
            tips[key] = [round(v, 4) for v in tip]
        r3 = lambda v: [round(q, 4) for q in v]
        walker[sd] = {'ball': r3(P(sx * BALL, *HIP)), 'hip': r3(f.at(0, *HIP)), 'knee': r3(f.at(0, *KNEE)),
                      'hock': r3(f.at(0, *HOCK)), 'ankle': r3(f.at(0, *ANKLE)), 'pin_rod': r3(f.at(0, *PIN_ROD)),
                      'pin_cyl': r3(f.at(0, *PIN_CYL)), 'tips': tips}
    for sx, (ar, wp) in arms.items():
        sd, n = ('L', 1) if sx > 0 else ('R', 2)
        a = b.join(ar, 'ARM.' + sd, P(sx * 71.5, *SHOULDER), tur)
        root = P(sx * POD_X, POD_FACE, GUN_Z)
        g = b.empty('GUN.' + sd, root, a)
        sock = b.empty('SOCK.gun.%d' % n, root, a)
        sock['size'] = [0.8, 0.6, 0.35]
        w = b.join(wp, 'WEAPON.' + sd, root, g)
        (x0, x1), (s0, s1), top = POD_PLATE
        side = b.empty('SOCK.side.%s.1' % sd, P(sx * (x0 + x1) / 2, (s0 + s1) / 2, top), a)
        side['size'] = [round(L(x1 - x0), 2), round(L(s1 - s0), 2), 0.4]
        out += [a, g, sock, w, side, b.empty('FX.muzzle.' + sd, P(sx * POD_X, 509.6, GUN_Z), g)]
    (p0, p1), (a0, a1) = ROOF_PLATES
    for n, sx in ((1, 1), (2, -1)):
        s = b.empty('SOCK.turret.roof.%d' % n, P(sx * (p0 + p1) / 2, (a0 + a1) / 2, TOP), tur)
        s['size'] = [round(L(p1 - p0), 2), round(L(a1 - a0), 2), 0.6]
        out.append(s)
    seg = lambda a, c: round(L(math.hypot(c[0] - a[0], c[1] - a[1])), 4)
    walker['segments'] = {'thigh': seg(HIP, KNEE), 'shin': seg(KNEE, HOCK), 'meta': seg(HOCK, ANKLE),
                          'hip_height': round(L(GROUND - HIP[1]), 4), 'ankle_height': round(L(GROUND - ANKLE[1]), 4),
                          'leg_x': round(L(LX), 4), 'ball_x': round(L(BALL), 4)}
    walker['toes'] = {k: {'angle_deg': v[0], 'root': round(L(v[1]), 4), 'mid': round(L(v[2]), 4), 'tip': round(L(v[3]), 4)}
                      for k, v in TOE.items()}
    walker['toe_height'] = [round(L(GROUND - z), 4) for z in TOE_Z]
    walker['piston'] = {'rod': round(L(ROD_LEN), 4), 'barrel': round(L(CYL_LEN), 4)}
    walker['joints_deg'] = JOINTS
    walker['arm_up_deg'] = ARM_UP
    # what the walk keeps off the ground, metres: half the foot's hub across, half a toe across, the claw's nose ahead
    # of its tip's point (measured on the pieces built above)
    walker['foot'] = FOOT_SIZES
    hull['walker'] = json.dumps(walker)
    # the weapon fitted on the right arm is the mirrored one, so on both arms what sticks out of a weapon goes outwards,
    # away from the cockpit (today's mech mirrors the left: src/presentation/vehicle_model.rs mount_weapon)
    hull['weapon_mirror'] = 'R'
    meshes = [o for o in out if o.type == 'MESH']
    span = max(abs(v) for o in meshes for c in o.bound_box for v in (o.matrix_world @ Vector(c)).xy)
    hull['collision'] = {'radius': round(span, 2)}
    b.export(out, BUDGET)
    lo = [min((o.matrix_world @ Vector(c))[i] for o in meshes for c in o.bound_box) for i in range(3)]
    hi = [max((o.matrix_world @ Vector(c))[i] for o in meshes for c in o.bound_box) for i in range(3)]
    print('MECH tri', tris(meshes), 'meshes', len(meshes), 'size', [round(h - l, 2) for l, h in zip(lo, hi)],
          'span', round(span, 2))
    for o in sorted(meshes, key=lambda o: o.name):
        print('   ', o.name, tris([o]), len(o.material_slots))


def burnt_grey(n1, n2):
    """The mech's grey burnt, as the strip paints it: dark burnt metal and soot, a few brown stains; no bright rust."""
    return 'rbrown' if n1 > 0.8 else 'fcatrame' if n1 < 0.32 else 'fgrigioscuro' if n2 > 0.66 else 'fasta'


def burnt_pink(n1, n2):
    """Its roof: dirty pink under the soot."""
    return 'fcatrame' if n1 < 0.42 else 'rbrown' if n2 > 0.82 else 'frosporca'


def wreck():
    """The wreck, as the sheet's strip lays it: the pieces built again, plainer, each group moved whole, then joined
    in one body and burnt. The torso fallen forward off the ring, nose down and turned to its left; the cabin blown
    open; the left pod torn off, on the ground ahead; the right one hanging, its gun's mouth on the ground; the pelvis
    behind it kneeling on its legs: the knees on the ground, the hocks up, the feet turned over on their toes; the
    pistons gone."""
    global LOW
    LOW = True
    b = Mech('ratti_mech_distrutto')
    torso(b)
    # the cabin's hole: a ragged dark plate over the glass and the nose, shards of the frame left round it
    inside = P(0, 650, 375)
    on = lambda x, k: P(x, 640 - 27.5 * k, 341.5 + 29 * k)
    hole = [on(-18, 0.1), on(-5, 0.03), on(9, 0.08), on(19.5, 0.2), on(17, 0.6), on(20, 0.85), on(6, 0.95), on(-9, 0.88),
            on(-18, 0.7)]
    b.plate('TOR', hole, 'fcatrame', proud=0.03, out=inside)
    b.plate('TOR', [P(-17.5, 612.5, 374), P(4, 612.5, 374), P(9, 612.5, 381), P(-3, 612.5, 386), P(-17.5, 612.5, 384)], 'fcatrame',
            proud=0.03, out=inside)
    for n, sx in ((1, 1), (2, -1)):
        jet(b, 'JT%d' % n, sx)
    pelvis(b)
    legs = {sx: leg(b, sx) for sx in (1, -1)}
    for sx in (1, -1):
        pod(b, sx); gun(b, sx)
    LOW = False
    objs = [o for o in b.m.c.objects if o.type == 'MESH']
    kind = lambda o: o.name.split('_')[0]
    pick = lambda *ks: [o for o in objs if kind(o) in ks]
    rot = lambda a, ax: Matrix.Rotation(math.radians(a), 4, ax)
    about = lambda p, m: Matrix.Translation(p) @ m @ Matrix.Translation(-p)

    def move(os_, m):
        for o in os_:
            o.data.transform(m)

    def floor(os_, sink=0.0):
        low = min(v.co.z for o in os_ for v in o.data.vertices)
        move(os_, Matrix.Translation((0, 0, -low - sink)))

    for o in pick('PRL', 'PRR', 'PCL', 'PCR'):                     # the pistons torn out
        objs.remove(o)
        bpy.data.objects.remove(o, do_unlink=True)
    lowest = lambda os_, m: min((m @ v.co).z for o in os_ for v in o.data.vertices)
    # the torso fallen forward off the ring, nose down, turned and leaning a little to its left
    ring = P(0, AXIS, 408.5)
    body = pick('TOR', 'JT1', 'JT2')
    lay = Matrix.Translation((0.15, -0.4, 0)) @ about(ring, rot(46, 'Z') @ rot(10, 'Y') @ rot(WRECK_PITCH, 'X'))
    lay = Matrix.Translation((0, 0, -lowest(body, lay) - 0.05)) @ lay
    move(body, lay)
    # the right pod still on its shaft, dropped till its gun's mouth is on the ground
    right, shaft = pick('ARR', 'WPR'), P(-71.5, *SHOULDER)
    hang = [lay @ about(shaft, rot(-a, 'X')) for a in range(-25, 60)]
    move(right, next((m for m in hang if lowest(right, m) > -0.04), hang[-1]))
    # the left pod torn off its shaft, on the ground ahead, its gun along the ground
    left, root = pick('ARL', 'WPL'), P(POD_X, POD_FACE, GUN_Z)
    move(left, Matrix.Translation(Vector(WRECK_POD) - root) @ about(root, rot(-32, 'Z') @ rot(4, 'Y') @ rot(7.5, 'X')))
    floor(left, 0.03)
    # the pelvis behind, kneeling: the legs still on its hips, each a chain turned at its joints (degrees about the
    # mech's X: the thigh back and down to the knee on the ground, the shin back and up to the hock, the metatarsus
    # down again, the foot turned over on its toes); the hip of each is turned till knee and toes are level
    low, sides = pick('PEL'), {}
    for sx, (fixed, knee, hock, ankle), yaw in ((1, (0, -47, 32, 64), 38), (-1, (80, -54.7, -86, 30), -12)):
        g, f = legs[sx], legs[sx]['f']
        parts = [(pick(g['th']), f.at(0, *HIP)), (pick(g['sh']), f.at(0, *KNEE)), (pick(g['mt']), f.at(0, *HOCK)),
                 (pick(g['ft'], *[q for v in g['toes'].values() for q in v[:2]]), f.at(0, *ANKLE))]

        def chain(hip):
            m, ms = about(P(sx * BALL, *HIP), rot(yaw, 'Z')), []
            for (os_, piv), ang in zip(parts, (hip, knee, hock, ankle)):
                m = m @ about(piv, rot(ang, 'X'))
                ms.append(m)
            return ms

        tilt = lambda ms: min(lowest(parts[i][0], ms[i]) for i in (0, 1)) - lowest(parts[3][0], ms[3])
        hip = fixed or min(range(60, 125), key=lambda a: abs(tilt(chain(a))))
        ms = chain(hip)
        for (os_, piv), m in zip(parts, ms):
            move(os_, m)
            low += os_
        sides[sx] = [o for os_, piv in parts for o in os_]
    # the pelvis rolled till both legs touch the ground
    roll = lambda r: about(P(0, AXIS, HIP[1]), rot(r / 2, 'Y'))
    r = min(range(-40, 41), key=lambda r: abs(lowest(sides[1], roll(r)) - lowest(sides[-1], roll(r))))
    move(low, Matrix.Translation(WRECK_LEGS) @ roll(r))
    floor(low, 0.03)
    for name, os_ in (('torso', body), ('right pod', right), ('left pod', left), ('legs', low)):
        vs = [v.co for o in os_ for v in o.data.vertices]
        print('   WRECK', name, [(round(min(v[i] for v in vs), 2), round(max(v[i] for v in vs), 2)) for i in range(3)])
    for i, o in enumerate(objs):
        o.name = 'HB_%03d' % i
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = WRECK_BUDGET
    body = b.join('HB', 'HULL_body', Vector((0, 0, 0)), hull)
    grey = {'VC.fgrigio': burnt_grey, 'VC.fcerchio': burnt_grey, 'VC.fgrigioscuro': burnt_grey, 'VC.frosa': burnt_pink}
    brucia.burn(body, grey, seed=11, spacing=(0.55, 1.1), area=0.22, reach=7.0, cells=(0.9, 0.5), seeds=(3, 4))
    span = max(abs(v) for c in body.bound_box for v in (body.matrix_world @ Vector(c)).xy)
    hull['collision'] = {'radius': round(span, 2)}
    b.export([hull, body], WRECK_BUDGET)
    print('MECH WRECK tri', tris([body]), 'span', round(span, 2), 'size', [round(v, 2) for v in body.dimensions])


if __name__ == '__main__':
    mech()
    wreck()
