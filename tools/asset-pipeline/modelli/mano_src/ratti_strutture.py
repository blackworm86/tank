"""The Desert Rats' automatic turret, generator and lattice antenna (catalogo.toml ratti_torretta, ratti_generatore,
ratti_antenna; steps 143, 145, 146), modelled by hand on the Studio's construction sheets
references/concepts/<id>/<id>-c01.png (2026-12-22); no Meshy. Redone the same day traced on the sheets, point by point
against each sheet's scale bar, after the first versions summed the sheets up in boxes (each section says what it took
off its sheet).

Each has two models, polygonal and destroyed whole: assets/models/<id>.glb and its second state, the turret and the
generator destroyed (`distrutta`, `distrutto`: the tripod knocked flat, the dome cracked and blackened, the barrel bent
to the ground; the casing burst and blackened, the top blown off, the stack bent over), the antenna fallen
(`abbattuta`: snapped above its footing and lying flat, one dish broken off apart). The turret and the generator are
big scenery (design/pipeline-modelli.md budget, «Scenografia grande»: one mesh, at most four palette colours, about 400
triangles; traced, they take about 600, which the sheets' legs, frame and drums need), the antenna a structure
(«Struttura»: 1200 triangles, at most eight colours); members at least 18 cm (L1). The Rats are clean and precise:
smooth sheet grey `fgrigio` (#7C7F84), tail pink `frosa`, tar black `fcatrame`, no rust. The turret
fires from the empty FX.muzzle at its barrel's mouth. Frame: Blender's, front -Y, up +Z, metres, the origin on the
ground in the middle of the footprint.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_strutture.py -- <id ...|all> [export]
"""
import os, sys, math, random
import bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from orda_strutture import Kit, L1, ROOT  # noqa: E402
import brucia  # noqa: E402
import mimetica  # noqa: E402
from segni import crescent_bm  # noqa: E402


def crescent(k, place, r, key, t=0.03, steps=8):
    """The Rats' sign on a Kit's model, set by the matrix `place` after the Kit's own `xf` (see `crescent_bm`)."""
    return k.note(k.m.add(k._id(), crescent_bm(k.xf @ place, r, t, steps), key))


def dome(k, c, profile, key, sides=10):
    """A body of revolution standing on Z round `c`: `profile` is (z, r) stations from the bottom up."""
    o = k.m.lathe(k._id(), profile, key, sides=sides)
    o.data.transform(k.xf @ Matrix.Translation(c) @ Matrix.Rotation(math.radians(90), 4, 'X'))
    return k.note(o)


def settle(k, start, ground=0.0):
    """Lift or drop the pieces made since `start` so the lowest of them rests at `ground`."""
    objs = [o for o in k.m.objs[start:] if o.type == 'MESH']
    low = min(v.co.z for o in objs for v in o.data.vertices)
    for o in objs:
        o.data.transform(Matrix.Translation((0, 0, ground - low)))
    return ground - low


# ------------------------------------------------------------------------------------------------------------ turret
# Traced on references/concepts/ratti_torretta/ratti_torretta-c01.png against its 0-3 m bar (106.7 px a metre): the
# dome 1.24 m across and 1.68 m high, its band 1.10-1.38 m; the collar 0.82-0.96 m; the hub 0.53-0.82 m and the battery
# box under it to 0.25 m; three legs 120 degrees apart, one under the barrel, each a thigh and a strut from the hub to a
# knee 1.15 m out and 0.72 m up, a shin down to an ankle and a foot pad 1.3 m out, 2.9 m across the feet; the barrel at
# 1.24 m, 1.5 m out of the dome, a sleeve at its root and a slotted brake at its mouth.

HUB_Z0, HUB_Z1, HUB_R = 0.53, 0.82, 0.40
DOME_Z, DOME_R = 0.96, 0.62
BAND = (1.10, 1.38)
BARREL_Z, BARREL_L = 1.24, 1.50
KNEE_R, KNEE_Z, FOOT_R = 0.90, 0.70, 1.40
LEGS = (270, 30, 150)                       # the legs' bearings: one under the barrel (-Y), two behind


def turret_top(k, burnt=False):
    """The faceted dome on its dark collar, the broad pink band round it with a black lens slit each side, the pink
    stripe over its crown front to back, the square mantlet with the barrel's dark mouth. Burnt: the stripe gone,
    the rest left to the face-by-face paint of the wreck (BURN)."""
    prof = [(0.0, 0.54), (0.06, DOME_R), (BAND[1] - DOME_Z, DOME_R), (0.56, 0.52), (0.66, 0.34), (0.72, 0.08)]
    dome(k, (0, 0, DOME_Z), prof, 'fgrigio', sides=10)
    k.drum((0, 0, DOME_Z - 0.07), 0.52, 0.14, 'gunmetal', sides=10)                # the collar under it
    k.drum((0, 0, sum(BAND) / 2), DOME_R + 0.015, BAND[1] - BAND[0], 'frosapolvere', sides=10)   # the band
    for sx in (-1, 1):                                                              # the lens slits, one each side
        k.box(*sorted((sx * (DOME_R - 0.03), sx * (DOME_R + 0.03))), -0.16, 0.16, 1.21, 1.29, 'fcatrame')
    if not burnt:                       # the stripe over the crown: a cap hugging the dome's top, 30 cm wide
        w, e = 0.15, 0.02
        pts = []
        for z, r in prof[2:]:
            y = math.sqrt(max(r * r - w * w, 0.0)) + e
            pts += [(sx * w, sy * y, DOME_Z + z + e) for sx in (-1, 1) for sy in (-1, 1)]
        k.solid(pts, 'frosapolvere')
    k.box(-0.21, 0.21, -DOME_R - 0.10, -DOME_R + 0.14, BARREL_Z - 0.20, BARREL_Z + 0.20, 'gunmetal')   # the mantlet
    k.box(-0.08, 0.08, -DOME_R - 0.12, -DOME_R - 0.08, BARREL_Z - 0.08, BARREL_Z + 0.08, 'fcatrame')   # its mouth


def leg(k, a, key='fgrigio'):
    """One leg on bearing `a` (degrees): the thigh from the hub's top and the strut from its foot to the knee, the
    knee's pivot block, the shin down to the ankle, the foot pad."""
    d = Vector((math.cos(math.radians(a)), math.sin(math.radians(a)), 0))
    up = Vector((0, 0, 1))
    hip, low = d * (HUB_R - 0.05) + up * (HUB_Z1 - 0.06), d * (HUB_R - 0.08) + up * (HUB_Z0 + 0.04)
    knee = d * KNEE_R + up * KNEE_Z
    ankle = d * FOOT_R + up * 0.20
    k.beam(hip, knee, 0.24, key, h=0.20)                                            # the thigh
    k.beam(low, (hip + knee) / 2 + d * 0.10 - up * 0.10, 0.12, 'gunmetal')          # the strut under it
    k.cbox(tuple(knee), (0.30, 0.30, 0.26), 'gunmetal', rz=a)                      # the knee's pivot block
    k.beam(knee - up * 0.08, ankle, 0.22, key, h=0.20)                             # the shin
    k.cbox(tuple(ankle - up * 0.06), (0.24, 0.26, 0.16), 'gunmetal', rz=a)          # the ankle
    k.cbox(tuple(d * (FOOT_R + 0.04) + up * 0.05), (0.50, 0.34, 0.10), 'gunmetal', rz=a)   # the foot pad


def tripod(k):
    """The octagonal hub, the battery box under it, the three legs."""
    k.drum((0, 0, (HUB_Z0 + HUB_Z1) / 2), HUB_R, HUB_Z1 - HUB_Z0, 'fgrigio', sides=8, rz=22.5)
    k.box(-0.27, 0.27, -0.27, 0.27, 0.25, HUB_Z0, 'gunmetal')                       # the battery box
    for a in LEGS:
        leg(k, a)


def barrel(k, root, d, key='gunmetal'):
    """The barrel from `root` along `d` (a unit vector): a thick sleeve at its root, the tube 16 cm thick, the brake
    at its mouth with its two slots."""
    d, root = Vector(d), Vector(root)
    k.beam(root, root + d * 0.36, 0.26, key, sides=6)                               # the sleeve
    k.beam(root + d * 0.36, root + d * (BARREL_L - 0.34), 0.16, key, sides=6)       # the tube
    a = root + d * (BARREL_L - 0.34)
    k.beam(a, root + d * BARREL_L, 0.26, key, h=0.22)                               # the brake
    for f in (0.10, 0.22):
        k.beam(a + d * f, a + d * (f + 0.07), 0.28, 'fcatrame', h=0.08)             # its slots


def torretta(k, broken=False):
    """The Rats' automatic turret at the enclave's gates (step 143), as the sheet draws it: three articulated legs
    2.9 m across the feet under an octagonal hub and its battery box, the faceted sensor dome 1.24 m across on a dark
    collar, a broad pink band with a black lens slit each side, a pink stripe over its crown, a square mantlet and a
    long barrel 1.5 m forward with a sleeve and a slotted brake; 1.68 m tall. Destroyed, as the sheet's strip: knocked
    flat, the dome on its side cracked and blackened, the barrel lying in the dirt in front of it, the legs splayed flat
    behind."""
    y0 = -DOME_R - 0.10
    if not broken:
        tripod(k)
        turret_top(k)
        barrel(k, (0, y0, BARREL_Z), (0, -1, 0))
        k.m.empty('FX.muzzle', (0.0, y0 - BARREL_L - 0.02, BARREL_Z))
        return
    # one heap, as the sheet's strip: the hub crushed flat, the dome fallen on it tipped toward its barrel (-X), its
    # dark cracks; the barrel broken in two in front of it, the legs bent flat behind
    k.drum((0.12, 0.0, 0.14), HUB_R + 0.04, 0.26, 'fgrigio', sides=8, rz=12, tilt=12)            # the hub, crushed
    k.cbox((0.52, 0.34, 0.13), (0.50, 0.40, 0.26), 'gunmetal', rz=18)                         # the battery box, burst
    TOP = Matrix.Translation((0.06, 0.0, -0.45)) @ Matrix.Rotation(math.radians(-22), 4, 'Y') \
        @ Matrix.Rotation(math.radians(-90), 4, 'Z')
    k.xf = TOP
    turret_top(k, burnt=True)
    k.cbox((0.10, -DOME_R + 0.02, DOME_Z + 0.40), (0.44, 0.10, 0.10), 'frosapolvere', rz=15)   # a scrap of the stripe
    # the cracks: dark seams over the dome's crown and down its side, a split by the lens
    for line in (((-0.30, 0.05, 1.66), (-0.05, 0.20, 1.68), (0.12, 0.34, 1.60), (0.20, 0.50, 1.44)),
                 ((0.05, 0.20, 1.68), (0.30, 0.10, 1.60), (0.48, 0.18, 1.44)),
                 ((0.58, 0.05, 1.32), (0.60, 0.22, 1.18))):
        for p_, q in zip(line, line[1:]):
            k.beam(p_, q, 0.05, 'fcatrame', h=0.04)
    k.xf = Matrix.Identity(4)
    root = TOP @ Vector((0.0, -DOME_R - 0.10, BARREL_Z))                                       # the mantlet's face
    d1 = Vector((-0.92, 0.06, -0.40)).normalized()
    k.beam(root, root + d1 * 0.36, 0.26, 'gunmetal', sides=6)                                  # the sleeve, still on
    kink = root + d1 * 0.72
    k.beam(root + d1 * 0.36, kink, 0.16, 'gunmetal', sides=6)                                  # the stub, broken
    a2 = Vector((kink.x - 0.10, kink.y - 0.04, 0.09))
    d2 = Vector((-1.0, -0.10, 0.0)).normalized()
    k.beam(a2, a2 + d2 * 0.50, 0.16, 'gunmetal', sides=6)                                       # the rest, in the dirt
    mz = a2 + d2 * 0.50
    k.beam(mz, mz + d2 * 0.34, 0.26, 'gunmetal', h=0.22)                                        # the brake
    for f in (0.10, 0.22):
        k.beam(mz + d2 * f, mz + d2 * (f + 0.07), 0.28, 'fcatrame', h=0.08)
    # the legs bent flat behind the heap, from under the hub; the third bent up short against the dome
    for y, ln, turn in ((-0.38, 1.05, -25), (0.40, 0.95, 30)):
        hip = Vector((0.42, y * 0.6, 0.16))
        knee = Vector((0.42 + ln, y * 1.5, 0.14))
        k.beam(hip, knee, 0.24, 'fgrigio', h=0.20)
        k.cbox(tuple(knee), (0.30, 0.30, 0.26), 'gunmetal', rz=20)
        foot = knee + Vector((0.45 * math.cos(math.radians(turn)), 0.45 * math.sin(math.radians(turn)), -0.04))
        k.beam(knee, foot, 0.22, 'fgrigio', h=0.20)
        k.cbox(tuple(foot), (0.50, 0.34, 0.10), 'gunmetal', rz=turn)
    k.beam((0.40, 0.10, 0.20), (0.95, 0.25, 0.62), 0.24, 'fgrigio', h=0.20)
    k.cbox((0.95, 0.25, 0.62), (0.30, 0.30, 0.26), 'gunmetal', rz=40)


# ---------------------------------------------------------------------------------------------------------- generator
# Traced on references/concepts/ratti_generatore/ratti_generatore-c01.png against its 0-3 m bar (93.3 px a metre),
# redone on 2026-12-22 by the coordinator's notes on the sheet: one smooth grey casing 2.57 m long and 1.39 wide with
# bevelled edges (no dark posts or frame), from 0.32 m on its skid to its pink lid at 1.50-1.63 m, the lid's edges
# sloped and its seam a quarter of the length from the stack's end; the skid tall (0.29 m), two runners with bevelled
# tips under three cross beams; the louvred vent in the front half and two separate cable drums with grey flanges on a
# bracket in the back half of the right side, a cable's end hanging from the second; the door at the front end, its
# hinges on its right and its handle on its left as the sheet draws them, a plate at the back; the stack 0.28 m across,
# open at its top, at the back to 2.09 m.

GEN_L, GEN_W, GEN_Z0, GEN_H, LID, SKID = 2.57, 1.39, 0.32, 1.63, 0.13, 0.29
STACK_X, STACK_R, STACK_TOP = 0.93, 0.14, 2.09
BEVEL = 0.06
# built along X, then turned a quarter (Kit.xf) so that, as on the sheet, its door end faces the front (-Y), the
# louvred vent and the cable drums are on its right (+X) side and the stack stands at the back
GEN_TURN = Matrix.Rotation(math.radians(90), 4, 'Z')


def bevel_box(k, x0, x1, y0, y1, z0, z1, c, key, top_only=False):
    """A box with its edges bevelled by `c` (with `top_only`, only round its top face): the hull of three boxes."""
    zb = z0 if top_only else z0 + c
    k.solid([(x, y, z) for x in (x0 + c, x1 - c) for y in (y0, y1) for z in (zb, z1 - c)]
            + [(x, y, z) for x in (x0, x1) for y in (y0 + c, y1 - c) for z in (zb, z1 - c)]
            + [(x, y, z) for x in (x0 + c, x1 - c) for y in (y0 + c, y1 - c) for z in (z0, z1)], key)


def skid(k):
    """The tall skid, the casing's grey: two runners with bevelled tips outside the casing's width, three cross beams
    on them up to the casing's floor (no light line between), the feet at the ends."""
    for sy in (-1, 1):
        y = sy * (GEN_W / 2 + 0.06)                                       # wider than the casing, as the top view
        k.solid([(sx * x, y + dy, z) for sx in (-1, 1) for dy in (-0.08, 0.08)
                 for x, z in ((1.47, 0.20), (1.47, 0.13), (1.36, 0.0), (1.40, 0.20))], 'fgrigio')
    for x in (-1.05, 0.0, 1.05):                                          # the beams, the casing sitting on them
        k.box(x - 0.09, x + 0.09, -GEN_W / 2 - 0.12, GEN_W / 2 + 0.12, 0.20, GEN_Z0 + 0.02, 'fgrigio')
    for sx in (-1, 1):                                                                    # the feet at the ends
        k.box(sx * 1.24 - 0.08, sx * 1.24 + 0.08, -GEN_W / 2 - 0.14, GEN_W / 2 + 0.14, 0.0, 0.20, 'fgrigio')


def louvres(k, x0, x1, y, z0, z1, key='gunmetal'):
    """A louvred vent on the side at `y`: a dark frame and six slats across it, standing proud of the panel, as the
    sheet's eight thin ones read at the game's distance."""
    s = -1 if y < 0 else 1
    k.box(x0, x1, min(y, y + s * 0.02), max(y, y + s * 0.02), z0, z1, 'fcatrame')
    for i in range(6):
        z = z0 + 0.11 + i * (z1 - z0 - 0.22) / 5
        k.box(x0 + 0.05, x1 - 0.05, min(y, y + s * 0.06), max(y, y + s * 0.06), z - 0.03, z + 0.03, key)


def cable_drums(k, x0, x1, y, z, hang=True):
    """Two separate cable drums side by side on the side at `y`, between `x0` and `x1`: each with two grey flanges and
    the black cable wound between them; a bracket carries them off the casing, a cable's end hangs from the second."""
    r, w = 0.33, (x1 - x0 - 0.10) / 2
    for a in (x0, x0 + w + 0.10):
        for f in (a, a + w):
            k.drum((f, y, z), r, 0.05, 'fgrigio', axis='X', sides=10)
        k.drum((a + w / 2, y, z), r - 0.07, w - 0.05, 'fcatrame', axis='X', sides=10)
        for g in (0.3, 0.7):                                                            # the windings standing out
            k.drum((a + w * g, y, z), r - 0.055, 0.04, 'gunmetal', axis='X', sides=10)
    s = -1 if y < 0 else 1
    k.box(x0 - 0.04, x1 + 0.04, *sorted((s * GEN_W / 2, y)), z - 0.06, z + 0.06, 'gunmetal')      # the bracket
    k.box((x0 + x1) / 2 - 0.05, (x0 + x1) / 2 + 0.05, *sorted((s * GEN_W / 2, y)), z - 0.30, z + 0.30, 'gunmetal')
    if hang:
        k.beam((x1 - 0.12, y + s * 0.10, z - r + 0.05), (x1 - 0.02, y + s * 0.14, 0.42), 0.05, 'fcatrame')


def stack(k, top, bent=False):
    """The fat round stack at the back, its collar, open at its top (a dark mouth inside the rim)."""
    k.drum((STACK_X, -0.30, top + 0.04), STACK_R + 0.04, 0.08, 'gunmetal', sides=10)
    if not bent:
        k.drum((STACK_X, -0.30, (top + STACK_TOP) / 2), STACK_R, STACK_TOP - top, 'fgrigio', sides=10)
        k.drum((STACK_X, -0.30, STACK_TOP - 0.02), STACK_R - 0.035, 0.05, 'fcatrame', sides=10)
        return
    a, b, c = (STACK_X, -0.30, top), (STACK_X + 0.02, -0.34, top + 0.46), (STACK_X + 0.10, -1.02, top + 0.70)
    k.beam(a, b, 0.28, 'fgrigio', sides=8)                    # the foot still up, then bent over to the side: from the
    k.beam(b, c, 0.27, 'fgrigio', sides=8)                    # side it reads as an elbow
    k.drum(b, 0.15, 0.22, 'gunmetal', sides=8)                # the kink
    k.cbox(c, (0.16, 0.10, 0.16), 'fcatrame', rx=-75)


def torn(k, place, w, h, seed, inward):
    """A side panel blown off and torn: strips across its width `w` standing to uneven heights (at most `h`), so its
    top edge is ragged; the grey outside, a black layer inside (`inward` +1 or -1: on its local +Y or -Y). `place`
    sets its foot's corner and lean."""
    rng = random.Random(seed)
    old = k.xf
    k.xf = old @ place
    n = 5
    tops = [h * rng.uniform(0.45, 1.0) for _ in range(n + 1)]
    for i in range(n):
        x0, x1 = w * i / n, w * (i + 1) / n - 0.01
        if rng.random() < 0.15:
            continue                                                       # a strip gone: a notch in the panel
        z0, z1 = tops[i], tops[i + 1] * rng.uniform(0.7, 1.0)
        for y0, y1, key in ((0.0, 0.04, 'fgrigio'), (0.04, 0.07, 'fcatrame')):
            k.solid([(x, inward * y, z) for x, zt in ((x0, z0), (x1, z1)) for y in (y0, y1) for z in (0.0, zt)], key)
    k.xf = old


def generatore(k, broken=False):
    """The Rats' generator (step 146), as the sheet draws it: one smooth grey casing with bevelled edges, 2.6 m long,
    1.4 wide and 1.6 tall, on a tall skid; the door at its front end, a plate at the back, a big louvred vent and two
    separate cable drums on its right side, the fat round stack open at its top at the back up to 2.1 m; the lid pink
    with sloped edges in two panels, the seam a quarter from the stack's end, one big black crescent, so that from
    above it reads pink. Destroyed, as the sheet's strip: the casing burst open and crushed on the ground, no skid
    under it, the lid's plate lifted off it at the front, the stack bent over, the drums fallen."""
    k.xf = GEN_TURN
    hx, hy = GEN_L / 2, GEN_W / 2
    top = GEN_H - LID
    if not broken:
        skid(k)
        bevel_box(k, -hx, hx, -hy, hy, GEN_Z0, top, BEVEL, 'fgrigio')
        seam = hx - GEN_L / 4                                                              # a quarter from the stack
        for x0, x1 in ((-hx, seam - 0.025), (seam + 0.025, hx)):                          # the lid's two panels
            bevel_box(k, x0, x1, -hy, hy, top - 0.01, GEN_H, 0.07, 'frosapolvere', top_only=True)
        crescent(k, Matrix.Translation((-0.40, 0.0, GEN_H)) @ Matrix.Rotation(math.radians(-90), 4, 'Z'), 0.48,
                 'fcatrame', t=0.02, steps=16)
        louvres(k, -hx + 0.14, -0.32, -hy, 0.45, 1.36)
        cable_drums(k, -0.05, 1.05, -hy - 0.20, 0.88)
        stack(k, GEN_H)
        k.box(-hx - 0.025, -hx, -0.61, 0.57, 0.44, 1.42, 'fcatrame')                      # the door's dark outline
        k.box(-hx - 0.045, -hx, -0.56, 0.52, 0.49, 1.37, 'fgrigio')                        # the front door
        k.box(-hx - 0.08, -hx - 0.02, -0.46, -0.36, 0.82, 1.04, 'fcatrame')                # its handle
        for z in (0.62, 1.20):                                                             # its hinges
            k.box(-hx - 0.08, -hx, 0.44, 0.58, z, z + 0.14, 'gunmetal')
        k.box(hx, hx + 0.02, -0.55, 0.55, 0.44, 1.41, 'fcatrame')                         # the back plate's outline
        k.box(hx, hx + 0.04, -0.50, 0.50, 0.49, 1.36, 'fgrigio')                          # the back plate
        for y in (-0.42, 0.42):                                                            # its bolts
            for z in (0.57, 1.28):
                k.box(hx + 0.04, hx + 0.07, y - 0.03, y + 0.03, z - 0.03, z + 0.03, 'gunmetal')
        k.m.empty('FX.exhaust', tuple(GEN_TURN @ Vector((STACK_X, -0.30, STACK_TOP + 0.02))))
        return
    # the casing burst open and crushed on the ground, no skid: its body low, the right panel bowed out, the left
    # blown open, the front door hanging (all burnt face by face, brucia)
    low = 0.78
    bevel_box(k, -hx, hx, -hy + 0.05, hy - 0.05, 0.0, low, BEVEL, 'fgrigio')
    k.box(-hx + 0.12, hx - 0.12, -hy + 0.17, hy - 0.17, low - 0.03, low + 0.006, 'fcatrame')     # burst open, black inside
    torn(k, Matrix.Translation((-1.12, -hy + 0.02, 0.05)) @ Matrix.Rotation(math.radians(-32), 4, 'X'), 1.34, 0.80, 3, 1)
    torn(k, Matrix.Translation((0.12, hy - 0.02, 0.05)) @ Matrix.Rotation(math.radians(38), 4, 'X')
         @ Matrix.Rotation(math.radians(-6), 4, 'Z'), 1.16, 0.74, 7, -1)
    torn(k, Matrix.Translation((-hx - 0.02, 0.58, 0.04)) @ Matrix.Rotation(math.radians(-90), 4, 'Z')
         @ Matrix.Rotation(math.radians(-26), 4, 'X'), 1.10, 0.76, 11, 1)                # the front door, hanging
    louvres(k, -hx + 0.20, -0.40, -hy + 0.05, 0.10, 0.62)
    # the lid's plate lifted off at the front, resting on the casing at the back, its crescent still on it
    lift = Matrix.Translation((0.55, 0.0, low + 0.02)) @ Matrix.Rotation(math.radians(8), 4, 'Y')
    old = k.xf
    k.xf = old @ lift
    bevel_box(k, -2.05, 0.10, -hy - 0.04, hy + 0.04, 0.0, LID, 0.07, 'frosapolvere', top_only=True)
    crescent(k, Matrix.Translation((-0.95, 0.05, LID)) @ Matrix.Rotation(math.radians(-90), 4, 'Z'), 0.46,
             'fcatrame', t=0.02, steps=16)
    k.xf = old
    k.cbox((1.05, 0.0, low + 0.06), (0.62, GEN_W - 0.02, 0.10), 'frosapolvere', ry=-6)          # the back panel, in place
    stack(k, low + 0.10, bent=True)
    # the drums fallen off on the ground, the cable's end
    k.drum((0.25, -hy - 0.45, 0.33), 0.33, 0.50, 'fcatrame', axis='X', sides=10, rz=20)
    k.drum((0.25, -hy - 0.45, 0.33), 0.33, 0.05, 'fgrigio', axis='X', sides=10, rz=20)
    k.beam((0.55, -hy - 0.55, 0.05), (1.35, -hy - 0.85, 0.03), 0.05, 'fcatrame')
    k.cbox((1.55, -1.10, 0.04), (0.50, 0.30, 0.08), 'fgrigio', rz=30)                     # a scrap of casing


# ------------------------------------------------------------------------------------------------------------ antenna
# Traced on references/concepts/ratti_antenna/ratti_antenna-c01.png against its 0-9 m bar (38.4 px a metre; the man
# drawn beside it is out of scale): the concrete footing 4.1 m square and 1.04 m high with a pink band round its top;
# the lattice from the footing to 5.6 m, 2.7 m between the posts at its foot and 1.0 m at its top, four bays shortening
# upward; a platform on it, the mast to 8.4 m, two pink dishes 2 m across at 7.0 m facing front and back, the black
# lamp box on the mast.

FOOT_W, FOOT_H = 4.1, 1.04
TOW_H, TOW_FOOT, TOW_TOP = 5.6, 2.7, 1.0
LEVELS = (FOOT_H, 2.55, 3.70, 4.70, TOW_H)          # the bays' rings, shortening upward as on the sheet
MAST_TOP, DISH_Z, DISH_R = 8.4, 7.0, 1.0


def corner(i, z):
    """The lattice's corner post `i` at height `z`."""
    h = (TOW_FOOT + (TOW_TOP - TOW_FOOT) * (z - FOOT_H) / (TOW_H - FOOT_H)) / 2
    sx, sy = ((1, 1), (-1, 1), (-1, -1), (1, -1))[i]
    return Vector((sx * h, sy * h, z))


def tower(k, z0=FOOT_H, z1=TOW_H):
    """The square lattice from height `z0` to `z1`: four corner posts 26 cm thick, a ring of members at each bay's top
    and an X of diagonals on each face in each bay; all 18 cm or more, never a fine grid."""
    for i in range(4):
        k.beam(corner(i, z0), corner(i, z1), 0.26, 'fgrigio')
    for zi, z in enumerate(LEVELS):
        if z0 - 0.01 <= z <= z1 + 0.01 and zi > 0:
            for i in range(4):
                k.beam(corner(i, z), corner((i + 1) % 4, z), 0.20, 'fgrigio')
    for a, b in zip(LEVELS, LEVELS[1:]):
        if a >= z0 - 0.01 and b <= z1 + 0.01:
            for i in range(4):
                j = (i + 1) % 4
                k.beam(corner(i, a), corner(j, b), L1, 'fgrigio')
                k.beam(corner(j, a), corner(i, b), L1, 'fgrigio')


def dish(k, s, z=DISH_Z):
    """A big round pink dish 2 m across held off the mast on its arm, its deep bowl opening toward `s` (-1 the front,
    +1 the back), hollow inside; its black feed on a spike out of the middle."""
    o = k.m.lathe(k._id(), [(s * 0.59, 0.18), (s * 0.78, 0.72), (s * 1.00, DISH_R), (s * 0.95, DISH_R - 0.07),
                            (s * 0.76, 0.62), (s * 0.66, 0.10)], 'frosapolvere', sides=14)
    o.data.transform(k.xf @ Matrix.Translation((0, 0, z)))
    k.note(o)
    k.beam((0, s * 0.10, z), (0, s * 0.62, z), 0.20, 'fgrigio')                              # the arm off the mast
    k.beam((0, s * 0.66, z), (0, s * 1.40, z), 0.12, 'frosapolvere')                                # the feed's spike
    k.cbox((0, s * 1.44, z), (0.24, 0.16, 0.24), 'frosapolvere')                                     # the feed


def tower_head(k, dishes=(True, True)):
    """The top: the platform on the lattice, the thick mast to 8.4 m, two big round pink dishes on it facing front and
    back, and the black lamp box on the mast's side."""
    k.box(-0.68, 0.68, -0.68, 0.68, TOW_H - 0.04, TOW_H + 0.18, 'gunmetal')               # the platform
    k.beam((0, 0, TOW_H + 0.10), (0, 0, MAST_TOP), 0.26, 'fgrigio', sides=8)
    for s, keep in zip((-1, 1), dishes):
        if keep:
            dish(k, s)
    k.box(-0.24, 0.24, -0.24, 0.24, DISH_Z - 0.32, DISH_Z + 0.26, 'fgrigio')                # the box between the dishes
    k.box(-0.14, 0.14, -0.14, 0.14, DISH_Z - 0.78, DISH_Z - 0.32, 'fgrigio')                # the small box under it
    k.box(-0.15, 0.15, -0.15, 0.15, DISH_Z - 0.50, DISH_Z - 0.44, 'gunmetal')


def footing(k):
    """The square concrete footing 4.1 m across and 1 m high, a pink band round its top, the black crescent painted on
    its front, the posts' base plates."""
    h = FOOT_W / 2
    bevel_box(k, -h, h, -h, h, 0.0, FOOT_H, 0.12, 'fcemento', top_only=True)
    k.box(-h - 0.01, h + 0.01, -h - 0.01, h + 0.01, FOOT_H - 0.40, FOOT_H - 0.15, 'frosapolvere')   # the pink band
    crescent(k, Matrix.Translation((0.0, -h - 0.012, 0.42)) @ Matrix.Rotation(math.radians(90), 4, 'X')
             @ Matrix.Rotation(math.radians(90), 4, 'Z'), 0.28, 'fcatrame', t=0.02, steps=12)       # the tips up
    for i in range(4):                                                                    # the posts' base plates
        c = corner(i, FOOT_H)
        k.box(c.x - 0.22, c.x + 0.22, c.y - 0.22, c.y + 0.22, FOOT_H, FOOT_H + 0.07, 'gunmetal')


def antenna(k, fallen=False):
    """The Rats' lattice antenna in their enclave (step 145), as the sheet draws it: a square lattice tower of four
    thick corner posts and X-braced bays, 2.7 m wide at the foot and 1 m at 5.6 m, on a concrete footing 4.1 m square
    and 1 m high with a pink band and a black crescent on its front; on top a platform, a thick mast to 8.4 m with two
    big round pink dishes 2 m across facing front and back, and a black lamp box, the lamp FX.lamp. Fallen, as the
    sheet's strip: snapped just above the footing and lying flat toward +X, the stumps of the posts left standing, a
    dish broken off and lying apart, its dome up (the other lost)."""
    footing(k)
    if not fallen:
        tower(k)
        tower_head(k)
        k.m.empty('FX.lamp', (0.0, 0.0, DISH_Z + 0.30))
        return
    snap = FOOT_H + 0.55
    tower(k, FOOT_H, snap)                                                                 # the stumps
    for i in range(4):                                                                   # their snapped ends, pointed
        c = corner(i, snap)
        tip = c + Vector(((-1) ** i * 0.06, 0.05, 0.32 + 0.08 * (i % 2)))
        k.solid([tuple(c + Vector((dx, dy, 0.0))) for dx in (-0.13, 0.13) for dy in (-0.13, 0.13)]
                + [tuple(c + Vector((0.10, -0.08, 0.14))), tuple(tip)], 'fgrigio')
    # the rest lying toward +X, one face flat on the ground (the taper tipped so the face lies level)
    start = len(k.m.objs)
    taper = math.degrees(math.atan2((TOW_FOOT - TOW_TOP) / 2, TOW_H - FOOT_H))
    k.xf = (Matrix.Translation((FOOT_W / 2 + 0.25, 0.25, 0.0)) @ Matrix.Rotation(math.radians(6), 4, 'Z')
            @ Matrix.Rotation(math.radians(90 + taper - 9), 4, 'Y') @ Matrix.Translation((0, 0, -snap)))
    tower(k, snap + 0.1, TOW_H)
    tower_head(k, dishes=(False, False))                   # both dishes off: the head lies on the ground, as the sheet
    settle(k, start)
    k.xf = Matrix.Translation((8.3, 1.4, 0.0)) @ Matrix.Rotation(math.radians(-80), 4, 'X') @ Matrix.Translation((0, 0, -DISH_Z))
    start = len(k.m.objs)
    dish(k, 1)                                                                             # the dish broken off
    settle(k, start)
    k.xf = Matrix.Identity(4)


BUILD = {
    'ratti_torretta': (torretta, 'distrutta'),
    'ratti_generatore': (generatore, 'distrutto'),
    'ratti_antenna': (antenna, 'abbattuta'),
}


def build(i, second=False):
    fn, state = BUILD[i]
    k = Kit(i + ('_' + state if second else ''))
    fn(k, second)
    return k


# the wrecks burnt face by face (brucia.py), at most four colours on big scenery
def GEN_WRECK(n1, n2):
    """The generator burnt: rust on about a quarter, soot and dark grey on the rest (no bright plates)."""
    return 'fruggine' if n1 > 0.70 else 'fcatrame' if n1 < 0.42 else 'fasta'


BURN = {
    'ratti_generatore': {'VC.fgrigio': GEN_WRECK, 'VC.frosapolvere': brucia.PINK, 'VC.gunmetal': brucia.STEEL},
    'ratti_torretta': {'VC.fgrigio': brucia.GREY4, 'VC.frosapolvere': brucia.PINK, 'VC.gunmetal': brucia.STEEL},
}


def stains(one):
    """A few darker stains on the footing's concrete (mimetica's spots, in the concrete's keys)."""
    mimetica.dipingi(one, seed=21, keys=('VC.fcemento',), fine=2.5, colours=('fcemento2', 'fcemento2'))


FINISH = {'ratti_antenna': stains}


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        for second in (False, True):
            k = build(i, second)
            n, cols = k.tris(), k.colours()
            one = k.finish()
            if i in FINISH:
                FINISH[i](one)
            if second and i in BURN:
                brucia.burn(one, BURN[i], spacing=(0.4, 0.75), area=0.1, cells=(0.45, 0.3))
                n, cols = sum(len(p.vertices) - 2 for p in one.data.polygons), sorted(m.name for m in one.data.materials)
            dims = [round(v, 2) for v in one.dimensions]
            print('STRUTTURA', one.name, n, 'triangoli,', len(cols), 'colori', cols, 'misure', dims)
            if 'export' in args:
                k.export(os.path.join(ROOT, 'assets', 'models', one.name + '.glb'))
