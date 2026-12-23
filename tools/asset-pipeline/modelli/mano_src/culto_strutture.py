"""The Rust Cult's totem and pyre (catalogo.toml culto_totem, culto_pira; steps 138-139), modelled by hand on the
Studio's construction sheets references/concepts/<id>/<id>-c01.png (2026-12-22), at the catalogue's measures; no
Meshy; redone the same day traced on the sheets, after the first versions summed them up in boxes. The totem's sheet
draws its scale bar a third too short (the grey man stands 2.7 m on it): the model keeps the
catalogue's 4 m, its post 40 cm wide as the sheet against the man.

Each has two models, polygonal and destroyed whole: assets/models/<id>.glb and its second state, the totem fallen
(`abbattuto`: the post toppled beside its cairn, the toothed wheel broken off apart), the pyre burnt (`bruciata`: a low
heap of charred logs, ash and blackened scrap, half as tall). Big scenery (design/pipeline-modelli.md budget, «Scenografia
grande»): one mesh, at most four palette colours and about 400 triangles; traced, the totem takes about 830 and the
pyre 1100, for the sheets' boulders, chains, open wheel, round logs and stone ring; members at least 18 cm (L1). The pyre is
unlit: the game lays its fire, a plume (plumes.rs), at the empty FX.fire on its platform. Frame: Blender's, front -Y,
up +Z, metres, the origin on the ground in the middle of the footprint.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/culto_strutture.py -- <id ...|all> [export]
"""
import os, sys, math
import bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from orda_strutture import Kit, L1, ROOT  # noqa: E402
import brucia  # noqa: E402
import forme as F  # noqa: E402

# the totem as the sheet draws it against its man (1.8 m): the post 42 cm wide to 2.78 m, the boxed V crossbeam from
# 2.0 m at the post to 2.65 m at its ends 1.86 m apart, the toothed wheel 1.16 m across round 2.62 m: 3.2 m in all
POST_W, POST_TOP = 0.42, 2.78
CROWN_X, CROWN_D = 0.93, 0.30                    # the crossbeam's half span and half depth
CROWN_IN, CROWN_OUT, CROWN_H = 2.00, 2.30, 0.35  # its bottom at the post, at its ends; its height
WHEEL_R, WHEEL_Z, WHEEL_T = 0.58, 2.62, 0.16
BANDS = ((0.78, 0.95), (1.18, 1.36), (1.58, 1.76))
LINK_L, LINK_W, LINK_BAR, LINK_PITCH = 0.26, 0.15, 0.05, 0.18


def stone(k, c, size, key, rz=0.0):
    """A boulder: a hexagon at its girth, narrower at its foot and its top, so it reads round under the filter."""
    sx, sy, sz = (s / 2 for s in size)
    mt = Matrix.Translation(c) @ Matrix.Rotation(math.radians(rz), 4, 'Z')
    ring = lambda f, z, off: [mt @ Vector((sx * f * math.cos(a), sy * f * math.sin(a), z))
                              for a in (2 * math.pi * (i + off) / 6 for i in range(6))]
    pts = ring(0.72, -sz, 0.0) + ring(1.0, -sz * 0.15, 0.5) + ring(0.55, sz, 0.0)[::2]
    return k.solid([tuple(p) for p in pts], key)


def gear(k, centre, r, t, teeth, key):
    """A toothed wheel standing in the X-Z plane, as the sheet draws it: twelve square teeth round a rim, an open
    middle crossed by six spokes, a hub; `t` thick along Y, round `centre` (k.xf turns it, lying)."""
    n = teeth * 4
    ro, ri = r * 0.84, r * 0.68                                                  # the teeth's root, the rim's inside
    out = [((r if (i % 4) in (1, 2) else ro) * math.cos(2 * math.pi * i / n),
            (r if (i % 4) in (1, 2) else ro) * math.sin(2 * math.pi * i / n)) for i in range(n)]
    inn = [(ri * math.cos(2 * math.pi * i / n), ri * math.sin(2 * math.pi * i / n)) for i in range(0, n, 2)]
    bm = bmesh.new()
    rings = {}
    for y in (-t / 2, t / 2):
        rings[y] = ([bm.verts.new((x, y, z)) for x, z in out], [bm.verts.new((x, y, z)) for x, z in inn])
    for y, flip in ((-t / 2, True), (t / 2, False)):
        o, i_ = rings[y]
        for j in range(len(i_)):                                                 # the rim's face: two outer to one inner
            a, b, c = o[2 * j], o[2 * j + 1], o[(2 * j + 2) % n]
            p, q = i_[j], i_[(j + 1) % len(i_)]
            for f in ((p, a, b), (p, b, c), (p, c, q)):
                bm.faces.new(f[::-1] if flip else f)
    (o0, i0), (o1, i1) = rings[-t / 2], rings[t / 2]
    for a, b in ((o0, o1), (i0, i1)):
        m = len(a)
        for j in range(m):
            bm.faces.new((a[j], a[(j + 1) % m], b[(j + 1) % m], b[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    place = k.xf @ Matrix.Translation(centre)
    bmesh.ops.transform(bm, matrix=place, verts=bm.verts)
    k.note(k.m.add(k._id(), bm, key))
    keep, k.xf = k.xf, place
    for a in (0, 60, 120):                                                       # the six spokes: three bars across
        q = Matrix.Rotation(math.radians(a), 4, 'Y')
        k.solid([tuple(q @ Vector((x, y, z))) for x in (-ri - 0.02, ri + 0.02) for y in (-t * 0.35, t * 0.35)
                 for z in (-0.045, 0.045)], key)
    k.drum((0, 0, 0), 0.13, t * 1.5, key, axis='Y', sides=6)                     # the hub
    k.xf = keep


def link(k, c, d, nrm, key):
    """One chunky chain link round `c`: an open ring LINK_L long along `d`, LINK_W across, in the plane normal to
    `nrm`; four bars of LINK_BAR."""
    c, d, nrm = Vector(c), Vector(d).normalized(), Vector(nrm).normalized()
    w = nrm.cross(d).normalized()
    hl, hw = (LINK_L - LINK_BAR) / 2, (LINK_W - LINK_BAR) / 2
    for s in (-1, 1):
        k.beam(c + w * (s * hw) - d * (hl + LINK_BAR / 2), c + w * (s * hw) + d * (hl + LINK_BAR / 2), LINK_BAR, key)
        k.beam(c + d * (s * hl) - w * hw, c + d * (s * hl) + w * hw, LINK_BAR, key)


def chain(k, top, length, key, face=Vector((0, -1, 0))):
    """A hanging chain from `top` down `length`: links one into the next, every other turned a quarter round."""
    n = max(1, round((length - LINK_L) / LINK_PITCH) + 1)
    side = Vector((1, 0, 0)) if abs(face.x) < 0.9 else Vector((0, 1, 0))
    for i in range(n):
        c = Vector(top) - Vector((0, 0, LINK_L / 2 + i * LINK_PITCH))
        link(k, c, (0, 0, -1), face if i % 2 == 0 else side, key)


def swag(k, a, b, sag, key, face=Vector((0, -1, 0))):
    """A chain slung from `a` to `b`, sagging `sag` in the middle: links along the parabola, turned in turn."""
    a, b = Vector(a), Vector(b)
    curve = lambda u: a.lerp(b, u) - Vector((0, 0, 4 * sag * u * (1 - u)))
    pts = [curve(i / 60) for i in range(61)]
    arc = sum((q - p).length for p, q in zip(pts, pts[1:]))
    n = max(2, round(arc / LINK_PITCH))
    for i in range(n):                                    # walk the curve by arc length, a link every pitch
        u0, u1 = (i + 0.5) / n - 0.5 / n * 0.9, (i + 0.5) / n + 0.5 / n * 0.9
        p, q = curve(u0), curve(u1)
        d = q - p
        side = d.cross(face).normalized()
        link(k, (p + q) / 2, d, face if i % 2 == 0 else side, key)


# the cairn: no gaps, a ring of six boulders hugging the post, ten round them, three between (bearing, out, size, top)
CAIRN = tuple((a, 0.34, 0.44, 0.50) for a in range(15, 360, 60)) \
    + tuple((a, 0.68, 0.46, 0.34 + 0.05 * (i % 3)) for i, a in enumerate(range(0, 360, 36))) \
    + tuple((a, 0.54, 0.36, 0.44) for a in (50, 170, 290))


def post(k, z0, z1, h=POST_W / 2):
    """The post from `z0` to `z1`: dirty beige riveted scrap (rust patches painted on it after, PAINT), the pitch
    black bands where they fall."""
    k.box(-h, h, -h, h, z0, z1, 'fsporco')
    for b0, b1 in BANDS:
        if b0 >= z0 and b1 <= z1:
            k.box(-h - 0.015, h + 0.015, -h - 0.015, h + 0.015, b0, b1, 'fpece')


def totem(k, fallen=False):
    """The Cult's sheet-metal totem (step 138), as the sheet draws it: a square post of riveted scrap 42 cm wide,
    dirty beige with grime and rust patches and three pitch black bands, standing in a full heap of boulders 1.8 m across;
    through its top a boxed crossbeam of rusted sheet bent in a V, 1.86 m across, passing in front of the post and
    behind it, a bolt standing at each end; behind the post's top, in its slot, a toothed wheel 1.16 m across with
    six spokes and a hub, the hub's bolt on the post's face; chains of chunky links hanging from the crossbeam's
    bolts and one slung between them in front. Fallen, as the sheet's strip: the post broken off at the cairn's top
    lying diagonal across the boulders, its splintered end up, the crown gone; the wheel lying tilted beside the
    cairn; two boulders rolled off."""
    for a, rr, s, top in CAIRN:
        t = math.radians(a)
        stone(k, (rr * math.cos(t), rr * math.sin(t), top / 2), (s, s * 0.88, top), 'fpietra', rz=a * 0.7)
    if not fallen:
        post(k, 0.0, POST_TOP)
        k.drum((0.0, -POST_W / 2 - 0.03, WHEEL_Z), 0.09, 0.06, 'rust', axis='Y', sides=8)   # the hub's bolt
        for sx in (1, -1):        # the crossbeam's two arms, boxed, round the post; a flange and a bolt at the end
            for y0, y1 in ((-CROWN_D, -CROWN_D + 0.06), (CROWN_D - 0.06, CROWN_D)):   # its two plates, the void between
                k.solid([(sx * x, y, z) for x in (0.0, CROWN_X) for y in (y0, y1)
                         for z in ((CROWN_IN, CROWN_IN + CROWN_H) if x == 0.0 else (CROWN_OUT, CROWN_OUT + CROWN_H))], 'rust')
            k.solid([(sx * x, y, z) for x in (0.0, CROWN_X) for y in (-CROWN_D + 0.06, CROWN_D - 0.06)
                     for z in ((CROWN_IN, CROWN_IN + 0.05) if x == 0.0 else (CROWN_OUT, CROWN_OUT + 0.05))], 'fpece')
            x0, x1 = sorted((sx * (CROWN_X - 0.07), sx * (CROWN_X + 0.01)))
            k.box(x0, x1, -CROWN_D - 0.05, CROWN_D + 0.05, CROWN_OUT - 0.05, CROWN_OUT + CROWN_H + 0.05, 'rust')
            k.drum((sx * 0.72, 0.0, CROWN_OUT + CROWN_H * 0.9), 0.06, 0.18, 'rust', sides=6)     # the bolt standing
            k.drum((sx * 0.72, 0.0, CROWN_OUT + CROWN_H * 0.9 + 0.12), 0.10, 0.07, 'rust', sides=6)  # its head
            k.drum((sx * 0.80, -CROWN_D - 0.03, CROWN_OUT + 0.16), 0.07, 0.06, 'rust', axis='Y', sides=6)
            k.drum((sx * 0.47, -CROWN_D - 0.04, 2.31), 0.08, 0.08, 'rust', axis='Y', sides=6)  # the chains' bolts
            chain(k, (sx * 0.53, -CROWN_D - 0.08, 2.27), 1.04 if sx < 0 else 1.10, 'rust')
        swag(k, (-0.45, -CROWN_D - 0.10, 2.27), (0.47, -CROWN_D - 0.10, 2.27), 0.50, 'rust')
        gear(k, (0.0, 0.04, WHEEL_Z), WHEEL_R, WHEEL_T, 12, 'rust')
    else:
        h = POST_W / 2                                    # the stump left in the cairn, splintered
        k.box(-h, h, -h, h, 0.0, 0.50, 'fsporco')
        for dx, dy, z in ((-0.12, -0.10, 0.78), (0.13, 0.06, 0.70), (0.0, 0.14, 0.64)):
            k.solid([(x, y, 0.48) for x in (dx - 0.10, dx + 0.10) for y in (dy - 0.09, dy + 0.09)] + [(dx, dy, z)], 'fsporco')
        for c, sz in (((2.35, 0.20, 0.13), 0.26), ((1.90, -0.25, 0.20), 0.40)):        # two boulders rolled off
            stone(k, c, (sz, sz * 0.9, sz), 'fpietra', rz=30)
        a, b = Vector((-0.42, 0.0, 0.88)), Vector((1.80, 0.05, 0.34))     # the broken post: its splintered end up
        d = (b - a).normalized()
        k.xf = Matrix.Translation(a) @ Vector((0, 0, 1)).rotation_difference(d).to_matrix().to_4x4() \
            @ Matrix.Translation((0, 0, -0.50))
        post(k, 0.50, POST_TOP)
        for dx, dy, z in ((-0.12, -0.10, 0.22), (0.13, 0.06, 0.30), (0.02, 0.14, 0.36)):    # its splinters
            k.solid([(x, y, 0.52) for x in (dx - 0.10, dx + 0.10) for y in (dy - 0.09, dy + 0.09)] + [(dx, dy, z)], 'fsporco')
        k.xf = Matrix.Translation((-0.98, -0.45, 0.31)) @ Matrix.Rotation(math.radians(18), 4, 'Z') \
            @ Matrix.Rotation(math.radians(-58), 4, 'X')
        gear(k, (0.0, 0.0, 0.0), WHEEL_R, WHEEL_T, 12, 'rust')           # the wheel leaning on the cairn
        k.xf = Matrix.Identity(4)
        for i in range(5):                                               # a chain fallen in the dust
            link(k, (0.55 + i * LINK_PITCH, -1.05 + 0.05 * i, LINK_BAR / 2), (1, 0.25, 0), (0, 0, 1) if i % 2 == 0
                 else (0, 1, 0), 'rust')


# the pyre as the sheet draws it against its man (1.8 m): a closed ring of stones 4 m across; a crib of round logs
# 34 cm thick, six layers turned in turn, 2.7 m across, a pallet on top to 1.76 m; scrap leaning on all four sides
LOG_R = 0.17
LAYER_Z = (0.36, 0.58, 0.84, 1.07, 1.31, 1.50)            # the layers' middles: along X, along Y, in turn
LOG_X, LOG_Y = 1.35, 1.25                                 # the logs' half lengths, along X and along Y
PALLET_Z = 1.60
RING_R, RING_P, RING_N = 1.80, 3.0, 27                    # the stones' line (a rounded square), how many


def block(k, c, size, key, rz=0.0):
    """A ring stone: a squat block bevelled toward its top, its long side along X turned `rz` about Z."""
    l, w, h = size
    mt = Matrix.Translation(c) @ Matrix.Rotation(math.radians(rz), 4, 'Z')
    pts = [(x * l * f, y * w * g, z) for (f, g, z) in ((0.42, 0.40, 0.0), (0.5, 0.5, h * 0.55), (0.36, 0.30, h))
           for x in (-1, 1) for y in (-1, 1)]
    k.solid([tuple(mt @ Vector(p)) for p in pts], key)


def ring(k):
    """The closed ring of stones round the pyre's foot: RING_N blocks along a rounded square, end to end."""
    pt = lambda t: Vector((math.cos(t), math.sin(t), 0)) * (RING_R / (abs(math.cos(t)) ** RING_P
                                                                     + abs(math.sin(t)) ** RING_P) ** (1 / RING_P))
    pts = [pt(2 * math.pi * i / 720) for i in range(721)]
    acc = [0.0]
    for p, q in zip(pts, pts[1:]):
        acc.append(acc[-1] + (q - p).length)
    for i in range(RING_N):
        target, j = acc[-1] * (i + 0.5) / RING_N, 0
        while acc[j + 1] < target:
            j += 1
        c, d = pts[j], pts[j + 1] - pts[j]
        block(k, (c.x, c.y, 0.0), (acc[-1] / RING_N + 0.02, 0.32, 0.32 + 0.05 * (i % 3 == 0)), 'fpietra',
              rz=math.degrees(math.atan2(d.y, d.x)))


def rim(k, c, key='rust'):
    """A car's wheel rim standing, its face toward -Y: a lipped barrel, the disc set back in it, the hub proud."""
    o = k.m.lathe(k._id(), [(-0.09, 0.09), (-0.03, 0.11), (-0.03, 0.25), (-0.10, 0.27), (-0.10, 0.33), (0.10, 0.33),
                            (0.10, 0.27)], key, sides=10)
    o.data.transform(k.xf @ Matrix.Translation(c))
    k.note(o)
    k.drum((c[0], c[1] - 0.035, c[2]), 0.21, 0.012, 'fpece', axis='Y', sides=10)     # the disc's dark ring of holes


def door(k, x, y, w=0.75, key='rust'):
    """A car door leaning on the heap, its face toward -Y: the panel, its window empty in a frame with a slanted
    front pillar, the handle; `x` its middle, `y` its foot."""
    lean = Matrix.Translation((x, y, 0.25)) @ Matrix.Rotation(math.radians(-9), 4, 'X')
    keep, k.xf = k.xf, k.xf @ lean
    t = 0.07
    k.box(-w / 2, w / 2, -t / 2, t / 2, 0.0, 0.66, key)                                     # the panel
    k.box(-w / 2 + 0.16, w / 2, -t / 2, t / 2, 0.92, 1.0, key)                              # the window's top
    k.box(w / 2 - 0.07, w / 2, -t / 2, t / 2, 0.66, 0.96, key)                              # its back post
    k.solid([(-w / 2, y_, 0.66) for y_ in (-t / 2, t / 2)] + [(-w / 2 + 0.08, y_, 0.66) for y_ in (-t / 2, t / 2)]
            + [(-w / 2 + 0.16, y_, 1.0) for y_ in (-t / 2, t / 2)] + [(-w / 2 + 0.24, y_, 1.0) for y_ in (-t / 2, t / 2)],
            key)                                                                            # the slanted front pillar
    k.box(w / 2 - 0.26, w / 2 - 0.10, -t / 2 - 0.03, -t / 2, 0.52, 0.57, 'fpece')         # the handle
    k.xf = keep


def pipe(k, pts, key='rust'):
    """A bent exhaust pipe: round segments through `pts`."""
    for a, b in zip(pts, pts[1:]):
        k.beam(a, b, 0.14, key, sides=6)


def scrap_side(k, turn, d, door_x, rim_x, pipe_x):
    """The scrap leaning on one side of the pyre, as the sheet draws it on all four: a door with its empty window,
    a rim propped on the bottom log, a bent pipe rising between them and turning over; built facing -Y at `d`,
    turned `turn` degrees about Z."""
    k.xf = Matrix.Rotation(math.radians(turn), 4, 'Z')
    door(k, door_x, -d - 0.06)
    rim(k, (rim_x, -d - 0.04, 0.55))
    pipe(k, [(pipe_x, -d + 0.02, 0.22), (pipe_x + 0.03, -d - 0.02, 0.98), (pipe_x + 0.22, -d + 0.02, 1.13),
             (pipe_x + 0.40, -d + 0.10, 1.05)])
    k.xf = Matrix.Identity(4)


def scrap_back(k, d):
    """The scrap on the pyre's back, as the sheet's back view: two rusted plates leaning on the logs, tilted against
    each other, a pipe across them from low on one side to high on the other, a rim at the foot; built facing -Y at
    `d`, then turned to the back."""
    k.xf = Matrix.Rotation(math.radians(180), 4, 'Z')
    for x, w, h, tilt, roll in ((-0.30, 0.62, 0.62, -12, 14), (0.38, 0.56, 0.70, -10, -18)):
        keep, k.xf = k.xf, k.xf @ Matrix.Translation((x, -d - 0.08, 0.30)) @ Matrix.Rotation(math.radians(roll), 4, 'Y') \
            @ Matrix.Rotation(math.radians(tilt), 4, 'X')
        k.box(-w / 2, w / 2, -0.035, 0.035, -h / 2, h / 2, 'rust')
        k.xf = keep
    pipe(k, [(0.70, -d - 0.16, 0.18), (0.20, -d - 0.18, 0.62), (-0.40, -d - 0.14, 1.02), (-0.62, -d - 0.04, 1.10)])
    rim(k, (-0.78, -d - 0.06, 0.40))
    k.xf = Matrix.Identity(4)


def log(k, a, b, key='boot', r=LOG_R):
    """A round log from `a` to `b`, eight-sided so it reads round under the filter."""
    k.beam(a, b, 2 * r, key, sides=8)


def pira(k, burnt=False):
    """The Cult's pyre at its shrine (step 139), as the sheet draws it: a closed ring of 27 pale stones 4 m across;
    in it a crib of round dark brown logs with light ends, six layers turned in turn 2.7 m across, a dark core
    between them, poles leaning on its sides; a pallet of planks on top to 1.76 m; on each of its four sides scrap
    leaning on it, a rusted car door with its window empty in the frame, a wheel rim with its hub, a bent pipe. Unlit:
    the game's fire stands at FX.fire. Burnt, as the sheet's strip: a heap a third taller than before, charred logs
    lying on its slopes over the ash, two crossed on its top, a charred rim, a bent pipe standing; the stones kept;
    FX.fire then a smoulder."""
    ring(k)
    if not burnt:
        for i, z in enumerate(LAYER_Z):
            for s_ in (-1, 1):
                if i % 2 == 0:                                                   # along X: long from the front
                    log(k, (-LOG_X, s_ * 1.05, z), (LOG_X, s_ * 1.05, z))
                else:                                                           # along Y: their ends to the front
                    log(k, (s_ * 1.05, -LOG_Y, z), (s_ * 1.05, LOG_Y, z))
        k.box(-0.95, 0.95, -0.95, 0.95, 0.20, PALLET_Z, 'fpece')                  # the dark core between the logs
        for sx, sy, a0, a1 in ((-1, -1, 1.70, 1.30), (1, 1, 1.72, 1.32), (-1, 1, 1.66, 1.28), (1, -1, 1.68, 1.30)):
            log(k, (sx * a0, sy * 0.70, 0.05), (sx * a1, sy * 0.55, 1.45), r=0.13)  # the poles leaning on its sides
        for i in range(8):                                                      # the pallet's planks, along Y
            x = -0.92 + i * 0.263
            k.box(x - 0.10, x + 0.10, -1.15, 1.15, PALLET_Z + 0.07, PALLET_Z + 0.16, 'fpece')
        for y in (-0.90, 0.0, 0.90):                                            # its stringers
            k.box(-1.05, 1.05, y - 0.08, y + 0.08, PALLET_Z - 0.02, PALLET_Z + 0.07, 'fpece')
        for turn, d, dx, rx, px in ((0, 1.36, -0.33, 0.55, 0.12), (-90, 1.47, -0.35, 0.45, 0.05),
                                    (90, 1.47, -0.30, 0.60, 0.12)):
            scrap_side(k, turn, d, dx, rx, px)
        scrap_back(k, 1.36)
        k.m.empty('FX.fire', (0.0, 0.0, PALLET_Z + 0.16))
    else:
        k.solid([(r * math.cos(2 * math.pi * i / 8), r * math.sin(2 * math.pi * i / 8), z)
                 for r, z in ((1.45, 0.0), (1.05, 0.25), (0.50, 0.55)) for i in range(8)], 'fasta')   # the ash heap
        for i in range(11):                         # charred logs fallen across its slopes, every way, two tiers
            t = math.radians(i * 137.5)
            lo, hi = (1.40, 0.55) if i < 7 else (0.95, 0.20)
            z0, z1 = (0.14, 0.62 + 0.06 * (i % 3)) if i < 7 else (0.45, 0.88 + 0.05 * (i % 2))
            a = Vector((lo * math.cos(t), lo * math.sin(t), z0))
            b = Vector((hi * math.cos(t + 1.9), hi * math.sin(t + 1.9), z1))
            log(k, a, b, 'fpece', r=0.15 if i % 2 else LOG_R)
        log(k, (-0.62, -0.08, 0.82), (0.48, 0.02, 1.32), 'fpece')                 # the two crossed on top
        log(k, (-0.38, 0.12, 1.26), (0.68, 0.02, 0.76), 'fpece')
        k.xf = Matrix.Translation((-1.05, -0.95, 0.0)) @ Matrix.Rotation(math.radians(30), 4, 'Z') \
            @ Matrix.Rotation(math.radians(-25), 4, 'X')
        rim(k, (0.0, 0.0, 0.34), 'fpece')                                         # a charred rim, propped
        k.xf = Matrix.Translation((1.05, 0.20, 0.0)) @ Matrix.Rotation(math.radians(70), 4, 'Z') \
            @ Matrix.Rotation(math.radians(-62), 4, 'X')
        door(k, 0.0, 0.0, key='fruggine')                                        # a door fallen on the heap
        k.xf = Matrix.Identity(4)
        pipe(k, [(0.82, -0.35, 0.40), (0.86, -0.40, 0.88), (0.98, -0.30, 1.06)], 'fruggine')   # a bent pipe standing
        k.m.empty('FX.fire', (0.0, 0.0, 0.95))


def log_ends(one):
    """The logs' cut ends the wood's colour: every eight-sided cap of a dark brown log takes flegno. Burnt, the
    stones blackened on their faces toward the fire (the faces turned inward, and the tops' inner half)."""
    me = one.data
    names = [m.name for m in me.materials]
    if 'VC.boot' in names:
        b = names.index('VC.boot')
        if 'VC.flegno' not in names:
            me.materials.append(F.mat('flegno'))
            names.append('VC.flegno')
        light = names.index('VC.flegno')
        for p in me.polygons:
            if p.material_index == b and len(p.vertices) == 8:
                p.material_index = light
    if one.name.endswith('_bruciata') and 'VC.fpietra' in names:
        s = names.index('VC.fpietra')
        if 'VC.fasta' not in names:
            me.materials.append(F.mat('fasta'))
            names.append('VC.fasta')
        soot = names.index('VC.fasta')
        for p in me.polygons:
            c, n = Vector(p.center), Vector(p.normal)
            flat = Vector((c.x, c.y, 0.0))
            inward = flat.length > 0 and n.dot(-flat.normalized()) > 0.3
            top_in = n.z > 0.7 and flat.length < RING_R - 0.02
            if p.material_index == s and (inward or top_in):
                p.material_index = soot


# the totem's post painted face by face (brucia.py) with rust patches, both states
def IRON(n1, n2):
    """Rusted scrap iron, as the sheets: grey metal showing in patches, a darker rust in others, the rust between."""
    return 'fgrigio' if n1 > 0.66 else 'fruggine' if n2 < 0.40 else 'rust'


PAINT = {
    'culto_totem': {'VC.fsporco': lambda n1, n2: 'rust' if n1 > 0.70 or n2 > 0.88 else 'rbrown' if n2 < 0.22 else 'fsporco'},
}


def iron(one):
    """The rusted iron painted in patches cut wide (small pieces, links and teeth, take one colour each, uncut)."""
    brucia.burn(one, {'VC.rust': IRON}, seed=13, spacing=(0.40, 0.80), area=0.12, cells=(0.40, 0.26))


def pyre_finish(one):
    log_ends(one)
    iron(one)


# done to the joined model after the paint, both states
FINISH = {
    'culto_totem': iron,
    'culto_pira': pyre_finish,
}


BUILD = {
    'culto_totem': (totem, 'abbattuto'),
    'culto_pira': (pira, 'bruciata'),
}


def build(i, second=False):
    fn, state = BUILD[i]
    k = Kit(i + ('_' + state if second else ''))
    fn(k, second)
    return k


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        for second in (False, True):
            k = build(i, second)
            n, cols = k.tris(), k.colours()
            one = k.finish()
            if i in PAINT:
                brucia.burn(one, PAINT[i], seed=11, spacing=(0.16, 0.36), area=0.03, cells=(0.30, 0.18))
                n, cols = sum(len(p.vertices) - 2 for p in one.data.polygons), sorted(m.name for m in one.data.materials)
            if i in FINISH:
                FINISH[i](one)
                cols = sorted({one.data.materials[p.material_index].name for p in one.data.polygons})
            dims = [round(v, 2) for v in one.dimensions]
            print('STRUTTURA', one.name, n, 'triangoli,', len(cols), 'colori', cols, 'misure', dims)
            if 'export' in args:
                k.export(os.path.join(ROOT, 'assets', 'models', one.name + '.glb'))
