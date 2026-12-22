"""The factions' flag and the Horde's drape, modelled by hand (2026-12-22) on the Studio's sheets
references/concepts/bandiera_fazioni/bandiera_fazioni-c01.png (step 124) and references/concepts/orda_drappo/
orda_drappo-c01.png (step 123); no Meshy.

The flag is one pole for every faction and seven cloths that swap: assets/models/bandiera_fazioni.glb holds the pole
and its drum as one mesh, `bandiera_fazioni`, and the seven cloths as meshes of their own, `TELO.<faction>` (coloni,
mercanti, disertori, culto, ratti, esercito, orda: the ids of data/base/factions.toml and the Horde), each a thick flat
panel with one gentle wave and its one big sign on both faces; the game shows the faction's and hides the rest.
bandiera_fazioni_abbattuta.glb is the same fallen: the drum on its side, the pole bent lying on the ground, the cloths
crumpled flat under its end. Origin on the ground in the drum's middle, front -Y (the cloth's face), the crossbar
toward +X.

The drape hangs under a window of a house the Horde has taken: assets/models/orda_drappo.glb, and orda_drappo_
bruciato.glb torn and burnt to a third. Origin on the wall's face at the middle of the pipe's axis, the wall at y = 0
and the drape out in front of it (-Y), hanging down to -2.4 m.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/bandiere.py -- <id ...|all> [export]
"""
import os, sys, math
import bpy, bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import orda_strutture as OS  # noqa: E402
from orda_strutture import Kit, L1  # noqa: E402
from forme import ROOT  # noqa: E402


# ------------------------------------------------------------------------------------------------------- cloth panels

def circle(r, n=16, at=(0.0, 0.0)):
    return [(at[0] + r * math.cos(2 * math.pi * i / n), at[1] + r * math.sin(2 * math.pi * i / n)) for i in range(n)]


def crescent(r=0.5, inner=0.42, off=(0.2, 0.1), n=32):
    """A crescent moon: the outer circle less an inner one pushed toward its right, as one polygon."""
    inside = lambda p, c, rr: (p[0] - c[0]) ** 2 + (p[1] - c[1]) ** 2 < rr * rr
    outer = [p for p in circle(r, n) if not inside(p, off, inner)]
    k = max(range(len(outer)), key=lambda i: math.dist(outer[i], outer[i - 1]))
    outer = outer[k:] + outer[:k]
    cut = [p for p in circle(inner, n, off) if inside(p, (0, 0), r)]
    k = max(range(len(cut)), key=lambda i: math.dist(cut[i], cut[i - 1]))
    cut = cut[k:] + cut[:k]
    return outer + cut[::-1]


def gear(r_out=0.4, r_in=0.2, teeth=8, tooth=0.15, w=0.17):
    """A toothed wheel as polygons: its ring in quads, a block a tooth."""
    polys, n = [], 16
    for i in range(n):
        a0, a1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        polys.append([(r_in * math.cos(a0), r_in * math.sin(a0)), (r_out * math.cos(a0), r_out * math.sin(a0)),
                      (r_out * math.cos(a1), r_out * math.sin(a1)), (r_in * math.cos(a1), r_in * math.sin(a1))])
    for i in range(teeth):
        a = 2 * math.pi * (i + 0.5) / teeth
        d, s = Vector((math.cos(a), math.sin(a))), Vector((-math.sin(a), math.cos(a)))
        p0, p1 = d * (r_out - 0.03), d * (r_out + tooth)
        polys.append([tuple(p0 - s * w / 2), tuple(p1 - s * w / 2), tuple(p1 + s * w / 2), tuple(p0 + s * w / 2)])
    return polys


def bar(a, b, w):
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    s = Vector((-d.y, d.x)) * w / 2
    return [tuple(a - s), tuple(b - s), tuple(b + s), tuple(a + s)]


def clip(poly, w, h):
    """`poly` cut to the cloth's rectangle `w` by `h` round its middle (Sutherland-Hodgman), so a sign that runs
    corner to corner stops at the hems."""
    for axis, lim in ((0, w / 2), (0, -w / 2), (1, h / 2), (1, -h / 2)):
        inside = (lambda p, a=axis, l=lim: p[a] <= l) if lim > 0 else (lambda p, a=axis, l=lim: p[a] >= l)
        out = []
        for i, cur in enumerate(poly):
            prev = poly[i - 1]
            if inside(cur) != inside(prev):
                t = (lim - prev[axis]) / (cur[axis] - prev[axis])
                out.append((prev[0] + t * (cur[0] - prev[0]), prev[1] + t * (cur[1] - prev[1])))
            if inside(cur):
                out.append(cur)
        poly = out
    return poly


# the seven cloths: faction -> (cloth colour, sign colour, the sign's polygons in metres round the cloth's middle)
W, H = 2.2, 1.5
SIGNS = {
    'coloni': ('fblu', 'fpervinca', [[(-0.38, -0.48), (0.38, -0.48), (0.38, 0.1), (0.0, 0.48), (-0.38, 0.1)]]),
    'mercanti': ('mviola', 'mtela', [circle(0.5, 20)]),
    'disertori': ('fcarbone', 'fgesso', [clip(bar((-W / 2, H / 2), (W / 2, -H / 2), 0.3), W - 0.02, H - 0.02),
                                         clip(bar((-W / 2, -H / 2), (W / 2, H / 2), 0.3), W - 0.02, H - 0.02)]),
    'culto': ('fosso', 'fpece', gear()),
    'ratti': ('frosa', 'fcatrame', [crescent()]),
    'esercito': ('paint', 'fsabbia', [[(-0.58, -0.3), (-0.34, -0.3), (0.0, 0.08), (0.34, -0.3), (0.58, -0.3), (0.0, 0.4)]]),
    'orda': ('rred', 'helmet_y', [[(0.0, 0.52), (-0.42, 0.0), (0.0, -0.52), (0.42, 0.0)]]),
}


def wave(x, amp, period):
    return amp * math.sin(2 * math.pi * x / period)


def panel(k, name, w, h, key, amp, period, t=0.06, n=10, bottom=None, xf=Matrix.Identity(4)):
    """A thick flat cloth `w` wide hanging `h` down from its top edge's middle (the local origin), in the X-Z plane,
    waving along X by `amp` over `period`; `bottom(x)`, if given, its lower edge's height (ragged tongues)."""
    bm = bmesh.new()
    rows = []
    for i in range(n + 1):
        x = -w / 2 + w * i / n
        y = wave(x, amp, period)
        zb = -h if bottom is None else bottom(x)
        rows.append([bm.verts.new(xf @ Vector(p)) for p in ((x, y - t / 2, 0.0), (x, y - t / 2, zb), (x, y + t / 2, zb), (x, y + t / 2, 0.0))])
    for a, b in zip(rows, rows[1:]):
        for i in range(4):
            j = (i + 1) % 4
            bm.faces.new((a[i], b[i], b[j], a[j]))
    bm.faces.new(rows[0]); bm.faces.new(rows[-1][::-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return k.note(k.m.add(name, bm, key))


def sign(k, name, polys, key, centre, amp, period, t=0.06, xf=Matrix.Identity(4), step=0.15):
    """The sign's polygons on both faces of a panel (see `panel`): flat, cut every `step` along X so they follow its
    wave, a hair proud of the cloth, facing out on each side."""
    bm = bmesh.new()
    for side in (-1, 1):
        part = bmesh.new()
        for poly in polys:
            vs = [part.verts.new((centre[0] + x, 0.0, centre[1] + z)) for x, z in poly]
            f = part.faces.new(vs)
            f.normal_update()
            if (f.normal.y > 0) != (side > 0):
                f.normal_flip()
        xs = [v.co.x for v in part.verts]
        c = math.floor(min(xs) / step) * step + step
        while c < max(xs):
            bmesh.ops.bisect_plane(part, geom=part.verts[:] + part.edges[:] + part.faces[:], plane_co=(c, 0, 0), plane_no=(1, 0, 0))
            c += step
        for v in part.verts:
            v.co.y = wave(v.co.x, amp, period) + side * (t / 2 + 0.012)
        tmp = bpy.data.meshes.new('_s')
        part.to_mesh(tmp); part.free()
        bm.from_mesh(tmp)
        bpy.data.meshes.remove(tmp)
    for v in bm.verts:
        v.co = xf @ v.co
    return k.note(k.m.add(name, bm, key))


# ---------------------------------------------------------------------------------------------------------- the flag

POLE_H, BAR_L, BAR_Z = 6.0, 2.4, 5.82


def drum(k, lying=False):
    """The steel drum full of concrete the pole stands in, painted dark grey, worn to rust at its foot."""
    if not lying:
        k.drum((0, 0, 0.45), 0.45, 0.9, 'fasta', sides=10)
        for z in (0.04, 0.3, 0.62):
            k.drum((0, 0, z + 0.03), 0.47, 0.06, 'rust' if z < 0.1 else 'gunmetal', sides=10)
        k.drum((0, 0, 0.905), 0.4, 0.02, 'grey', sides=10)
    else:
        k.drum((0.0, 0.25, 0.45), 0.45, 0.9, 'fasta', axis='X', sides=10, rz=20)
        k.drum((0.0, 0.25, 0.45), 0.47, 0.06, 'gunmetal', axis='X', sides=10, rz=20)


def cloths(k, place, amp=0.12, period=2.6):
    """The seven cloths, each its own part `TELO.<faction>`, placed by `place` (the cloth's top middle to the world)."""
    for fac, (base, mark, polys) in SIGNS.items():
        k.group = 'TELO.' + fac
        panel(k, k._id(), W, H, base, amp, period, xf=place)
        sign(k, k._id(), polys, mark, (0.0, -H / 2), amp, period, xf=place)
    k.group = None


def bandiera(k, fallen=False):
    """The factions' flag (step 124): a steel pipe 6 m tall and 20 cm thick in a drum of concrete 0.9 m tall, both dark
    grey and worn; a crossbar 2.4 m long at the top toward +X, the cloth 2.2 by 1.5 m hanging from it on three rings.
    Fallen: the drum on its side, the pole bent in two lying on the ground toward +X, the cloth crumpled under its end."""
    if not fallen:
        drum(k)
        k.beam((0, 0, 0.88), (0, 0, POLE_H), 0.2, 'fasta', sides=8)
        k.box(-0.14, 0.14, -0.14, 0.14, 0.88, 1.02, 'gunmetal')                       # its collar on the drum
        k.beam((-0.12, 0, BAR_Z), (BAR_L, 0, BAR_Z), L1, 'fasta', sides=8)
        k.box(-0.16, 0.16, -0.16, 0.16, BAR_Z - 0.16, BAR_Z + 0.16, 'gunmetal')          # the clamp
        k.box(BAR_L - 0.04, BAR_L + 0.06, -0.12, 0.12, BAR_Z - 0.12, BAR_Z + 0.12, 'gunmetal')
        k.beam((0, 0, 3.0), (0.45, 0, 3.0), 0.1, 'gunmetal')                           # the cleat for the line
        cx = 0.12 + (BAR_L - 0.12) / 2
        for x in (cx - 0.95, cx, cx + 0.95):
            k.box(x - 0.06, x + 0.06, -0.13, 0.13, BAR_Z - 0.17, BAR_Z + 0.13, 'gunmetal')
        cloths(k, Matrix.Translation((cx, 0, BAR_Z - 0.12)))
        return
    drum(k, lying=True)
    k.beam((0.45, 0.3, 0.42), (3.0, 0.55, 0.12), 0.2, 'fasta', sides=8)                  # the pole, bent at its middle
    k.beam((3.0, 0.55, 0.12), (5.6, 0.25, 0.11), 0.2, 'fasta', sides=8)
    k.beam((5.6, 0.25, 0.11), (5.8, -2.1, 0.1), L1, 'fasta', sides=8)                   # the crossbar on the ground
    k.box(5.45, 5.75, 0.1, 0.4, 0.0, 0.25, 'gunmetal')
    # the cloth crumpled flat under the pole's end, its face up, a low wave in it
    place = (Matrix.Translation((4.6, -0.95, 0.07)) @ Matrix.Rotation(math.radians(-80), 4, 'Z')
             @ Matrix.Rotation(math.radians(-90), 4, 'X') @ Matrix.Translation((0, 0, H / 2)))
    cloths(k, place, amp=0.05, period=1.1)


# ------------------------------------------------------------------------------------------------------- the drape

DRAPE_W, DRAPE_H, PIPE_Y = 1.2, 2.4, -0.22


def tongues(x, h, rise=0.4):
    """The drape's lower edge cut into three ragged tongues: high in the two notches, low at the three tips."""
    u = (x + DRAPE_W / 2) / DRAPE_W * 3.0
    f = abs((u % 1.0) - 0.5) * 2                         # 1 at a notch, 0 at a tip
    return -h + rise * max(0.0, f * 1.6 - 0.6) + 0.06 * math.sin(7 * x)


def drappo(k, burnt=False):
    """The Horde's drape (step 123) under a window of a taken house: a scrap pipe 1.5 m long and 18 cm thick on two
    welded brackets fixed to the wall, the blood red drape 1.2 m wide and 2.4 m long hanging from it on two straps, a
    big yellow diamond painted in its middle, its lower edge cut into three ragged tongues, its hem scorched dark. Burnt:
    only two scorched scraps of it left on the straps, the longer a quarter of its length."""
    for x in (-0.6, 0.6):                                                         # the brackets
        k.box(x - 0.1, x + 0.1, -0.05, 0.0, -0.28, 0.28, 'gunmetal')
        k.box(x - 0.07, x + 0.07, PIPE_Y, -0.04, -0.07, 0.07, 'gunmetal')
        k.beam((x, -0.04, -0.26), (x, PIPE_Y + 0.05, -0.04), 0.1, 'gunmetal')
    k.beam((-0.78, PIPE_Y, 0.0), (0.78, PIPE_Y, 0.0), L1, 'rust', sides=8)              # the pipe
    for x in (-0.78, 0.78):
        k.beam((x - 0.04, PIPE_Y, 0.0), (x + 0.04, PIPE_Y, 0.0), 0.24, 'rust', sides=8)
    for x in (-0.4, 0.4):                                                        # the straps
        k.beam((x - 0.06, PIPE_Y, 0.0), (x + 0.06, PIPE_Y, 0.0), 0.24, 'rbrown', sides=6)
    place = Matrix.Translation((0.0, PIPE_Y, -0.1))
    if not burnt:
        edge = lambda x: tongues(x, DRAPE_H)
        panel(k, k._id(), DRAPE_W, DRAPE_H, 'rred', 0.07, 0.75, n=12, bottom=edge, xf=place)
        sign(k, k._id(), [[(0.0, 0.5), (-0.44, 0.0), (0.0, -0.5), (0.44, 0.0)]], 'rgiallo', (0.0, -1.05), 0.07, 0.75, xf=place)
        sign(k, k._id(), [scorch(DRAPE_W, edge, 0.22)], 'hleather', (0.0, 0.0), 0.07, 0.75, xf=place)
    else:
        for x, h in ((-0.4, 0.62), (0.4, 0.42)):                               # two scraps left at the straps
            edge = lambda u, h=h: -h + 0.12 * abs(math.sin(9 * u + 1.3)) + 0.05 * math.sin(23 * u)
            at = Matrix.Translation((x, PIPE_Y, -0.1))
            panel(k, k._id(), 0.32, h, 'rred', 0.03, 0.6, n=6, bottom=edge, xf=at)
            sign(k, k._id(), [scorch(0.32, edge, 0.2, n=6)], 'hleather', (0.0, 0.0), 0.03, 0.6, xf=at)


def scorch(w, edge, band, n=12):
    """The burnt hem: a band `band` tall following a panel's lower edge `edge`, sampled where the panel is."""
    xs = [-w / 2 + w * i / n for i in range(n + 1)]
    return [(x, edge(x) + band) for x in xs] + [(x, edge(x)) for x in reversed(xs)]


BUILD = {
    'bandiera_fazioni': (bandiera, 'abbattuta'),
    'orda_drappo': (drappo, 'bruciato'),
}


def build(i, second=False):
    fn, state = BUILD[i]
    k = Kit(i + ('_' + state if second else ''))
    if second:
        fn(k, True)
    else:
        fn(k)
    return k


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        for second in (False, True):
            k = build(i, second)
            k.finish()
            for o in k.m.objs:
                n = sum(len(p.vertices) - 2 for p in o.data.polygons)
                print('BANDIERA', o.name, n, 'triangoli', sorted(m.name for m in o.data.materials), [round(v, 2) for v in o.dimensions])
            if 'export' in args:
                k.export(os.path.join(ROOT, 'assets', 'models', k.name + '.glb'))
