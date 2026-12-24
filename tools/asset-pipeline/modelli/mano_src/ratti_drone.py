"""The Desert Rats' scout drone, by hand (2026-12-23; catalogo.toml ratti_drone, ratti-nuove-unita.md 3: the module
Drone esploratore, launched from a hull, flown by the player, blown up at the end), traced on the Studio's sheet
references/concepts/ratti_drone/ratti_drone-c01.png by design/procedura-veicoli.md; no Meshy.

Scaled so that the round body is 0.9 m across, as the catalogue wants, and the rest in proportion: the sheet's bar and
its little man draw it twice as big and are not followed. On the sheet that is 192.6 px a metre in every view (the body
173.3 px across in the top, front and back views). Measured in the top view (front down, its middle at x 673.3, y 200)
for the plan, in the front view (its middle at x 672.5, the ground at y 521.7) and the back view (its middle at x 251.7)
for the heights, in the side view (its middle at x 1133.8, the front to the left) for the camera and the antenna.

Shapes that make it read (procedura-veicoli.md 1.3):
- the body: a flat sixteen-sided drum, its top a low pink cone with the black crescent, horns to its left, drawn a
  third bigger than the sheet's (0.42 m across) so that it keeps a few blocks from above at the game's distance; its sides grey, its belly bevelled in; at the front a grey box and under it the round black
  camera with its lens; at the back a grey box with a short thick antenna leaning back;
- four thick rings at the corners, dark, on four thick arms, a rotor of six blades in each: the rings 0.5 m across;
- four legs at the corners under the belly, bent at the knee, a square pad each.
Pink `frosa` for the top, sheet grey `fgrigio` for the body, the boxes, the arms and the blades, `gunmetal` for the
rings, the hubs, the legs and the antenna, tar black `fcatrame` for the camera, `bare` for its glass; the crescent
is `finsegna` with our stripe `nstriscia` in its place, as on the hulls (segni.py), so a drone of the player's shows the stripe.

The contract, as our hulls' (vehicle_model.rs): HULL (empty, extras: budget, collision, `stand` = the belly's height
off the ground on its legs), BODY (the body, the rings, the arms, the legs, the antenna: one mesh), ROTOR.<L|R>.<1|2>
(each rotor its own mesh, turning about Z on its ring's middle; 1 the front pair, 2 the back), CAMERA (its own mesh,
tilting about X under the front box), FX.camera at the lens, FX.blast in the body's middle (the end's blast).
Origin on the ground under the body's middle; Blender's frame, front -Y, x the drone's left, metres.

The second state, as the sheet's strip: fallen on the ground on its belly, crushed a little flatter, tipped nose down,
burnt; all four arms snapped to stubs, two rings, rotors in them, thrown on the ground at either side, the other two
gone; the camera blown out, a big dark hollow in its box; the antenna bent back; the legs crushed under it.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_drone.py -- [export]"""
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

PXM = 192.6                       # the sheet's px a model metre: the body 173.3 px across is 0.9 m
GROUND = 521.7                    # the front view's ground (px)
BODY = ((68, 416.7), (86.5, 440), (86.5, 470), (55, 489))   # the drum's profile: radius, height (px, down)
RINGS = (125, 85.8)               # the rings' middles off the body's middle: across, along (px)
RING_Z, RING_R, RING_IN, RING_H = 453.3, 48, 39, 24        # their height, outer and inner radius, depth (px)
LEG_TOP, LEG_KNEE, LEG_FOOT = (52, 48, 477), (70, 64, 503), (73, 67, 514)   # across, along, height (px)
CAM_A, CAM_Z, CAM_R = -92, 481, 25                          # the camera ball: along, height, radius (px)
BUDGET = 1600


def L(px):
    return px / PXM


def P(x, a, z):
    """x across (the drone's left +), a along (the back +), z down from the top, all in sheet px."""
    return Vector((x / PXM, a / PXM, (GROUND - z) / PXM))


class Drone(A.Build):
    def __init__(self, name):
        super().__init__(name, 0.0)

    def hull(self, part, pts, k):
        return self.m.solid(self._name(part), [P(x, a, z) for x, a, z in pts], k)

    def cbox(self, part, x0, x1, a0, a1, z0, z1, c, k):
        """A box across x0..x1, along a0..a1, up z0..z1 (px), its edges chamfered `c` px."""
        pts = [(x, a, z) for x in (x0 + c, x1 - c) for a in (a0, a1) for z in (z0 + c, z1 - c)]
        pts += [(x, a, z) for x in (x0, x1) for a in (a0 + c, a1 - c) for z in (z0 + c, z1 - c)]
        pts += [(x, a, z) for x in (x0 + c, x1 - c) for a in (a0 + c, a1 - c) for z in (z0, z1)]
        return self.hull(part, pts, k)

    def drum(self, part, profile, k, sides=16, at=(0, 0)):
        """A round solid of `sides` faces through the (radius, height) px rings of `profile`, its flats to the front."""
        pts = [(at[0] + r * math.cos(math.radians(360 / sides * (i + 0.5))),
                at[1] + r * math.sin(math.radians(360 / sides * (i + 0.5))), z) for r, z in profile for i in range(sides)]
        return self.hull(part, pts, k)

    def bar(self, part, p0, p1, w, h, k):
        """A square bar from p0 to p1 ((x, a, z) px), `w` px wide flat, `h` px deep."""
        a, b = P(*p0), P(*p1)
        d = (b - a).normalized()
        side = d.cross(Vector((0, 0, 1)))
        if side.length < 1e-4:
            side = Vector((1, 0, 0))
        side.normalize()
        n = side.cross(d).normalized()
        pts = [q + side * (s * L(w) / 2) + n * (t * L(h) / 2) for q in (a, b) for s in (-1, 1) for t in (-1, 1)]
        return self.m.solid(self._name(part), pts, k)

    def ring(self, part, x, a, z, r_out, r_in, h, k, sides=10):
        """A flat ring standing round Z at (x, a, z) px: `r_out`, `r_in` its radii, `h` its depth (px)."""
        bm = bmesh.new()
        c = P(x, a, z)
        lay = []
        for r in (r_out, r_in):
            for dz in (-h / 2, h / 2):
                lay.append([bm.verts.new(c + Vector((L(r) * math.cos(2 * math.pi * (i + 0.5) / sides),
                                                     L(r) * math.sin(2 * math.pi * (i + 0.5) / sides), L(dz))))
                            for i in range(sides)])
        ob, ot, ib, it = lay
        for i in range(sides):
            j = (i + 1) % sides
            bm.faces.new((ob[i], ob[j], ot[j], ot[i]))        # outside
            bm.faces.new((ib[j], ib[i], it[i], it[j]))        # inside
            bm.faces.new((ot[i], ot[j], it[j], it[i]))        # top
            bm.faces.new((ib[i], ib[j], ob[j], ob[i]))        # bottom
        return self.m.add(self._name(part), bm, k)

    def zdisc(self, part, x, a, z0, z1, r, k, sides=10):
        return self.m.cyl(self._name(part), tuple(P(x, a, (z0 + z1) / 2)), L(r), L(abs(z1 - z0)), k, axis='Z', sides=sides)

    def ydisc(self, part, x, a0, a1, z, r, k, sides=10):
        return self.m.cyl(self._name(part), tuple(P(x, (a0 + a1) / 2, z)), L(r), L(abs(a1 - a0)), k, axis='Y', sides=sides)


CORNERS = (('L', 1, 1, -1), ('R', 1, -1, -1), ('L', 2, 1, 1), ('R', 2, -1, 1))   # side, pair, x sign, along sign


def body(b, legs=True):
    """The drum, its pink top and the crescent, the front and back boxes, the antenna's foot, the four legs."""
    B = 'BOD'
    b.drum(B, BODY, 'fgrigio')
    b.drum(B, ((68.8, 416.0), (87.2, 440.0), (85, 441.5)), 'frosa')
    sign = Matrix.Translation(P(0, 0, 416.2))
    b.m.add(b._name(B), segni.crescent_bm(sign, L(40), t=0.012, steps=12), 'finsegna')
    b.m.add(b._name(B), segni.stripe_bm(sign, L(40), t=0.012), 'nstriscia')
    b.cbox(B, -31, 31, -108, -60, 425, 470, 4, 'fgrigio')          # the front box, over the camera
    b.cbox(B, -28.5, 28.5, 62, 100, 426.7, 478.3, 4, 'fgrigio')     # the back box, under the antenna
    b.zdisc(B, 0, 88, 424, 428, 9, 'gunmetal', sides=8)
    if legs:
        for _, _, sx, sa in CORNERS:
            top, knee, foot = [(sx * x, sa * a, z) for x, a, z in (LEG_TOP, LEG_KNEE, LEG_FOOT)]
            b.bar(B, top, knee, 11, 11, 'gunmetal')
            b.bar(B, knee, foot, 10, 10, 'gunmetal')
            b.cbox(B, foot[0] - 12, foot[0] + 12, foot[1] - 12, foot[1] + 12, 514, GROUND, 2, 'gunmetal')


def antenna(b, lean=28):
    """The short thick antenna on the back box, leaning back `lean` degrees."""
    t = math.radians(lean)
    base = (0, 88, 426)
    tip = (0, 88 + 53 * math.sin(t), 426 - 53 * math.cos(t))
    b.bar('BOD', base, tip, 9, 9, 'gunmetal')


def arm_ring(b, sd, n, sx, sa, part='BOD', snapped=False):
    """One arm from the body to its ring and the ring (`snapped`: only a jagged stub of the arm stays on the body)."""
    cx, ca = sx * RINGS[0], sa * RINGS[1]
    d = Vector((cx, ca)).normalized()
    root, end = d * 70, d * (math.hypot(cx, ca) - RING_IN + 2)
    if snapped:
        b.bar('BOD', (root.x, root.y, RING_Z), (d.x * 98, d.y * 98, RING_Z + 3), 20, 16, 'fgrigio')
        b.bar('BOD', (d.x * 96, d.y * 96, RING_Z + 3), (d.x * 104, d.y * 104, RING_Z - 6), 12, 9, 'fgrigio')
        return None
    b.bar(part, (root.x, root.y, RING_Z), (end.x, end.y, RING_Z), 20, 16, 'fgrigio')
    b.bar(part, (d.x * 80, d.y * 80, RING_Z), (d.x * 93, d.y * 93, RING_Z), 27, 22, 'fgrigio')    # its root block
    b.ring(part, cx, ca, RING_Z, RING_R, RING_IN, RING_H, 'gunmetal')
    return cx, ca


def rotor(b, part, cx, ca):
    """A rotor: the hub and three blades through it, six arms of blade, flat."""
    b.zdisc(part, cx, ca, RING_Z - 16.5, RING_Z + 16.5, 8, 'gunmetal', sides=8)
    for i in range(3):
        t = math.radians(30 + 60 * i)
        e = Vector((math.cos(t), math.sin(t))) * 37
        b.bar(part, (cx - e.x, ca - e.y, RING_Z), (cx + e.x, ca + e.y, RING_Z), 13, 3, 'fgrigio')


def camera(b, part='CAM'):
    """The camera under the front box: the black ball, the lens ring, the glass."""
    b.m.cyl(b._name(part), tuple(P(0, CAM_A, CAM_Z)), L(CAM_R), L(CAM_R * 1.6), 'fcatrame', axis='Y', sides=12)
    b.ydisc(part, 0, CAM_A - CAM_R * 0.8 - 1.5, CAM_A - CAM_R * 0.8, CAM_Z, 16, 'fcerchio', sides=10)
    b.ydisc(part, 0, CAM_A - CAM_R * 0.8 - 2.5, CAM_A - CAM_R * 0.8 - 1.5, CAM_Z, 11, 'gunmetal', sides=10)
    b.ydisc(part, -4, CAM_A - CAM_R * 0.8 - 3.2, CAM_A - CAM_R * 0.8 - 2.5, CAM_Z - 4, 3, 'bare', sides=6)  # a glint


def measure(meshes):
    __import__('bpy').context.view_layer.update()
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    return pts, [min(p[i] for p in pts) for i in range(3)], [max(p[i] for p in pts) for i in range(3)]


def build():
    b = Drone('ratti_drone')
    body(b); antenna(b)
    rot = []
    for sd, n, sx, sa in CORNERS:
        cx, ca = arm_ring(b, sd, n, sx, sa)
        part = 'RO%s%d' % (sd, n)
        rotor(b, part, cx, ca)
        rot.append((part, 'ROTOR.%s.%d' % (sd, n), P(cx, ca, RING_Z)))
    camera(b)
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['stand'] = round(L(GROUND - BODY[-1][1]), 2)
    out = [hull, b.join('BOD', 'BODY', Vector((0, 0, 0)), hull)]
    for part, name, at in rot:
        out.append(b.join(part, name, at, hull))
    cam = b.join('CAM', 'CAMERA', P(0, CAM_A, 468), hull)
    out += [cam, b.empty('FX.camera', P(0, CAM_A - CAM_R * 0.8 - 3, CAM_Z), cam), b.empty('FX.blast', P(0, 0, 455), hull)]
    meshes = [o for o in out if o.type == 'MESH']
    pts, lo, hi = measure(meshes)
    span = max(math.hypot(p.x, p.y) for p in pts)
    hull['collision'] = {'radius': round(span, 2)}
    b.export(out, BUDGET)
    print('DRONE tri', tris(meshes), 'size', [round(h - l, 2) for l, h in zip(lo, hi)], 'top', round(hi[2], 2),
          'body top', round(L(GROUND - BODY[0][1]), 2), 'stand', hull['stand'], 'span', round(span, 2))


def wreck():
    """The second state: the pieces laid as the strip lays them, joined in one body and burnt."""
    b = Drone('ratti_drone_distrutto')
    body(b, legs=False)
    b.bar('BOD', (0, 88, 426), (-53 * math.sin(math.radians(55)), 96, 426 - 53 * math.cos(math.radians(55))), 9, 9,
          'gunmetal')                                  # the antenna bent over to the right
    rot = lambda d, ax: Matrix.Rotation(math.radians(d), 4, ax)
    kind = lambda o: o.name.split('_')[0]

    def objs():
        return [o for o in b.m.c.objects if o.type == 'MESH']

    def move(group, m):
        for o in objs():
            if kind(o) in group:
                o.data.transform(m)

    # the legs crushed under the belly: two splayed stubs showing
    for sx in (1, -1):
        b.bar('BOD', (sx * 50, -46, 480), (sx * 84, -62, 492), 11, 11, 'gunmetal')
    # all four arms snapped to jagged stubs; two rings, their rotors in them, thrown on the ground at either side, the
    # other two blown away
    for sd, n, sx, sa in CORNERS:
        arm_ring(b, sd, n, sx, sa, snapped=True)
        if n == 1:
            g = 'LOOSE%s' % sd
            b.ring(g, 0, 0, RING_Z, RING_R, RING_IN, RING_H, 'gunmetal')
            rotor(b, g, 0, 0)
            # beside the body, tipped up on one edge
            at = P(sx * 172, -10 + sx * 25, GROUND - RING_H / 2 - 6)
            move((g,), Matrix.Translation(at) @ rot(sx * (10 if sx > 0 else 14), 'Y') @ rot(sx * 25, 'Z')
                 @ Matrix.Translation(-P(0, 0, RING_Z)))
    # the camera blown out of its box: a big dark hollow there
    b.cbox('BOD', -25, 25, -109.5, -96, 430, 472, 4, 'fcatrame')
    # a few shards on the ground
    for x, a, s in ((-120, -110, 9), (95, -130, 7), (150, 60, 8), (-160, 70, 6)):
        b.bar('SHARD', (x - s, a, GROUND - 1.5), (x + s, a + s * 0.6, GROUND - 1.5), 9, 3, 'fgrigio')
    # the body down on its belly, tipped nose down
    grp = ('BOD',)
    move(grp, Matrix.Diagonal((1.04, 1.04, 0.82, 1.0)) @ rot(5, 'X'))       # crushed down and tipped nose down
    low = min((o.matrix_world @ v.co).z for o in objs() if kind(o) in grp for v in o.data.vertices)
    move(grp, Matrix.Translation((0, 0, -low - 0.01)))
    for i, o in enumerate(objs()):
        o.name = 'DW_%03d' % i
    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    body_o = b.join('DW', 'BODY', Vector((0, 0, 0)), hull)
    brucia.burn(body_o, {'VC.fgrigio': R.grey, 'VC.frosa': R.pink}, seed=7, spacing=(0.15, 0.3), area=0.30, reach=1.5,
                cells=(0.22, 0.12), seeds=(3, 4))
    pts, lo, hi = measure([body_o])
    hull['collision'] = {'radius': round(max(math.hypot(p.x, p.y) for p in pts), 2)}
    b.export([hull, body_o], BUDGET)
    print('DRONE WRECK tri', tris([body_o]), 'size', [round(h - l, 2) for l, h in zip(lo, hi)], 'low', round(lo[2], 3))


if __name__ == '__main__':
    build()
    wreck()
