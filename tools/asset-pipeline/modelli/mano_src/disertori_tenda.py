"""The Deserters' black army tent, by hand (2026-12-22, step 133; catalogo.toml disertori_tenda), traced on the Studio's
sheet references/concepts/disertori_tenda/disertori_tenda-c01.png by design/procedura-veicoli.md, with the Horde
structures' kit (orda_strutture.Kit); no Meshy. The first version (the door on the long wall, 1.6 m eaves, corner posts
standing out, the wreck a flat heap) failed the comparison with the sheet; this one is traced off its views.

Measured on the sheet against its 0-5 m bar (52.6 px a metre): the door gable 5.0 m wide, the side walls 4.0 m long,
the eaves at 1.95 m, the ridge at 3.2 m running from the door to the back; the fly roof standing a little out over the
gables and the walls, slate-blue bindings along its edges, the ridge, the eaves and the corners; the door in the front
gable, 1.45 m wide and 1.85 m high, its flap rolled up over it; two windows with rolled flaps on each side wall; the
guy poles, two at each corner (one out to the side, one out to the front or the back), one in the middle of each side
and one at the back gable's top, each to a stake; two black crates stacked by the door on the left, a folding stool on
the right. The chalk-white X runs over the whole roof from corner to corner, as the sheet's top view draws it.
Colours: the walls dark grey `fasta`, lighter than the door's dark `fcatrame` as on the sheet (in charcoal the door
did not read), the fly charcoal `fcarbone` under the chalk `fgesso` X, slate-blue `fardesia` bindings, poles `rope`.
The sheet's views disagree: the back view draws the back gable 4.1 m wide and the top view the roof 5.1 by 3.75 m with
a seam across: the front view's widths and the side view's depth are kept (the procedure's rule).

Destroyed (`_distrutta`), as the sheet's strip draws it: the roof sagged between the corner poles, the ridge down to
about 1.75 m in the middle and 2.4 at the gables, the eaves to 1.05-1.7, the walls slumped and bulging at their feet, the canvas wrinkled and
holed, the X dirty; poles snapped, one fallen; the crates and the stool left.

One mesh of palette colours each. Frame: Blender's, front -Y (the door), up +Z, metres, the origin on the ground in the
middle of the footprint.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/disertori_tenda.py -- [export | prova]
`prova` writes the two GLBs to tools/asset-pipeline/out/modelli/disertori_tenda/ instead of assets/models/."""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import orda_strutture as OS
importlib.reload(OS)
import brucia
importlib.reload(brucia)
from mathutils import Vector

HW, HD = 2.5, 2.0                 # the walls' half width (the gables) and half depth (the side walls)
EAVE, RIDGE = 1.95, 3.2           # the roof's edge over the walls, its ridge
RUN, OVER = 2.57, 0.15            # the roof's half span to its edge, its overhang over the gables
THICK = 0.08                      # the fly's thickness
WALL = 1.9                        # the side walls' top, under the fly
X_W = 0.40                        # the white X's strokes
POLE = 0.10
DOOR = (0.72, 1.85)               # the door's half width and height


def roof_z(x):
    """The roof's top at x across the tent."""
    return RIDGE - abs(x) / RUN * (RIDGE - EAVE)


def on_roof(x, y, off):
    """A point on the roof's top at (x, y), `off` out of it along its slope's normal."""
    t = math.atan2(RIDGE - EAVE, RUN)
    s = 1.0 if x >= 0 else -1.0
    return (x + s * math.sin(t) * off, y, roof_z(x) + math.cos(t) * off)


def canvas(k):
    """The walls and gables in one prism, the fly roof's two slopes over them, the bindings."""
    prof = [(-HW, 0.0), (HW, 0.0), (HW, WALL), (0.0, RIDGE - 0.1), (-HW, WALL)]
    k.solid([(x, y, z) for y in (-HD, HD) for x, z in prof], 'fasta')        # the walls a dark grey, as the sheet draws them
    for s in (-1, 1):
        k.solid([(x, y, z) for x in (0.0, s * RUN) for y in (-HD - OVER, HD + OVER)
                 for z in (roof_z(x), roof_z(x) - THICK)], 'fcarbone')
        # the bindings: along the eave, down each gable's edge of the fly, up each corner of the walls
        k.beam((s * (RUN + 0.02), -HD - OVER, EAVE - 0.03), (s * (RUN + 0.02), HD + OVER, EAVE - 0.03), 0.10, 'fardesia')
        for e in (-1, 1):
            k.beam(on_roof(s * RUN, e * (HD + OVER + 0.02), 0.0), on_roof(0.0, e * (HD + OVER + 0.02), 0.0), 0.10,
                   'fardesia', h=0.14)
            k.box(*sorted((s * (HW - 0.04), s * (HW + 0.02))), *sorted((e * (HD - 0.04), e * (HD + 0.02))), 0.0, WALL,
                  'fardesia')
    k.beam((0.0, -HD - OVER - 0.03, RIDGE + 0.01), (0.0, HD + OVER + 0.03, RIDGE + 0.01), 0.14, 'fardesia', h=0.08)


RIDGE_TOP = RIDGE + 0.06              # the ridge's binding's top: the X passes over it, as the sheet draws it


def cross(k):
    """The white X over the whole roof, corner to corner: four strokes, each from an eave's corner up its slope to
    the roof's middle, the last of it lifted over the ridge's binding so the X runs over the ridge, as the sheet."""
    for s in (-1, 1):
        for e in (-1, 1):
            a = Vector((s * (RUN - X_W * 0.6), e * (HD + OVER - X_W * 0.6)))
            c = Vector((0.0, 0.0))
            d = (c - a).normalized()
            n = Vector((-d.y, d.x)) * X_W / 2
            pts = []
            for p in (a, c, a.lerp(c, 0.93)):
                for q in (p + n, p - n):
                    for off in (0.012, 0.03):
                        if abs(q.x) < 0.12:                              # over the binding
                            pts.append((q.x, q.y, RIDGE_TOP + off - 0.012))
                        else:
                            pts.append(on_roof(q.x, q.y, off))
            k.solid(pts, 'fgesso')
    k.box(-0.16, 0.16, -0.16, 0.16, RIDGE_TOP, RIDGE_TOP + 0.018, 'fgesso')     # where the strokes cross


def door_windows(k):
    """The door in the front gable, dark, bound in slate blue, its flap rolled up over it; two windows on each side
    wall with their rolled flaps."""
    w, h = DOOR
    k.box(-w, w, -HD - 0.03, -HD + 0.02, 0.0, h, 'fcatrame')
    for s in (-1, 1):
        k.box(*sorted((s * w, s * (w + 0.12))), -HD - 0.04, -HD + 0.01, 0.0, h + 0.02, 'fardesia')
    k.drum((0.0, -HD - 0.11, h + 0.12), 0.11, 2 * w + 0.2, 'fasta', axis='X', sides=8)
    for x in (-0.55, 0.0, 0.55):
        k.box(x - 0.03, x + 0.03, -HD - 0.23, -HD - 0.01, h + 0.0, h + 0.25, 'fardesia')
    for s in (-1, 1):
        for y0, y1 in ((-1.35, -0.60), (0.55, 1.30)):
            k.box(*sorted((s * (HW - 0.01), s * (HW + 0.03))), y0, y1, 0.85, 1.45, 'fardesia')
            k.box(*sorted((s * (HW + 0.03), s * (HW + 0.045))), y0 + 0.06, y1 - 0.06, 0.91, 1.39, 'fcatrame')
            k.beam((s * (HW + 0.08), y0 - 0.05, 1.52), (s * (HW + 0.08), y1 + 0.05, 1.52), 0.12, 'fasta', sides=6)


# the guy poles: (top, stake), the corners' two each, the sides' middles, the back gable's top
def poles():
    out = []
    for s in (-1, 1):
        for e in (-1, 1):
            top = (s * (HW + 0.03), e * (HD + 0.03), EAVE)
            out.append((top, (s * 3.45, e * 2.15, 0.0)))
            out.append((top, (s * 2.65, e * 2.75, 0.0)))
        out.append(((s * (HW + 0.03), 0.0, EAVE), (s * 3.6, 0.0, 0.0)))
    out.append(((0.0, HD + OVER, RIDGE - 0.1), (0.0, 2.75, 0.0)))
    return out


def pole(k, top, foot, broken=None):
    """A guy pole from its top down to its stake, and the stake. `broken`: the fraction of it left standing from the
    foot, its top part lying on the ground beside."""
    top, foot = Vector(top), Vector(foot)
    if broken is None:
        k.beam(top, foot + Vector((0, 0, 0.1)), POLE, 'rope', sides=6)
    else:
        snap = foot + (top - foot) * broken
        k.beam(snap + Vector((0.04, 0.02, 0.0)), foot + Vector((0, 0, 0.1)), POLE, 'rope', sides=6)
        lie = (foot - top).normalized()
        lie.z = 0.0
        lie.normalize()
        a = foot + Vector((lie.y, -lie.x, 0.0)) * 0.35 + Vector((0, 0, POLE / 2))
        k.beam(a, a + lie * (1 - broken) * (top - foot).length, POLE, 'rope', sides=6)
    k.cbox((foot.x, foot.y, 0.15), (0.12, 0.12, 0.32), 'rope', rz=20)
    k.cbox((foot.x, foot.y, 0.26), (0.15, 0.15, 0.05), 'fardesia', rz=20)       # the rope's lashing


def props(k):
    """By the door: the black crates, two on the ground and one on them, with their lids and latches; the folding
    stool."""
    for x0, x1, z0, z1, y0, y1 in ((-2.39, -1.70, 0.0, 0.42, -2.62, -2.12), (-1.68, -1.06, 0.0, 0.40, -2.58, -2.14),
                                   (-2.17, -1.50, 0.42, 0.80, -2.56, -2.16)):
        k.box(x0, x1, y0, y1, z0, z1, 'fcarbone')
        k.box(x0 - 0.01, x1 + 0.01, y0 - 0.01, y1 + 0.01, z1 - 0.06, z1, 'fardesia')
        k.box((x0 + x1) / 2 - 0.06, (x0 + x1) / 2 + 0.06, y0 - 0.025, y0, z1 - 0.16, z1 - 0.08, 'steel')
    for d in (-1, 1):
        for x in (1.38, 1.92):
            k.beam((x, -2.35 + d * 0.16, 0.0), (x, -2.35 - d * 0.16, 0.48), 0.05, 'gunmetal')
    k.box(1.33, 1.97, -2.52, -2.18, 0.47, 0.52, 'fcarbone')


def holes(k):
    """The wreck's holes in the fly: torn patches, dark grey round their edges, on the roof before it sags."""
    for cx, cy, r, sides in ((-1.2, -0.6, 0.60, 7), (0.9, 0.9, 0.55, 7), (1.5, -1.1, 0.45, 6), (-0.8, 1.3, 0.42, 6),
                             (0.7, -1.6, 0.40, 6), (-1.6, 0.6, 0.38, 6), (1.6, 0.3, 0.32, 5), (-0.4, -1.5, 0.30, 5)):
        for rr, off, key in ((r * 1.6, 0.004, 'fruggine'), (r * 1.12, 0.02, 'fasta'), (r, 0.036, 'fcatrame')):   # brown scorch, grey, the black tear
            pts = []
            for i in range(sides):
                a = 2 * math.pi * i / sides + 0.3 * (((i * 5 + int(cx * 10)) % 3) - 1)
                q = rr * (0.62 + 0.38 * ((i * 7 + int(cy * 10)) % 4) / 3)       # ragged, not a regular polygon
                for o in (off, off + 0.006):
                    pts.append(on_roof(cx + q * math.cos(a), cy + q * math.sin(a), o))
            k.solid(pts, key)
    for s, y, z, r in ((1, 0.2, 0.9, 0.4), (-1, -0.2, 1.0, 0.35)):            # torn in the side walls
        k.solid([(s * (HW + o), y + r * math.cos(a) * (0.8 + 0.2 * (i % 2)), z + r * math.sin(a))
                 for i, a in enumerate(2 * math.pi * j / 7 for j in range(7)) for o in (0.01, 0.025)], 'fcatrame')


def sag(o):
    """The wreck's canvas sagged: the cuts that let it bend, and the bend itself, for brucia.burn."""
    names = [m.name for m in o.data.materials]
    soft = {i for i, nm in enumerate(names) if nm in ('VC.fcarbone', 'VC.fardesia', 'VC.fgesso', 'VC.fasta', 'VC.fcatrame', 'VC.fruggine')}
    # (the crates are fcarbone too: they stand below the walls' feet bulge and outside the canvas, so `bend` skips them)

    def bend(bm):
        for v in bm.verts:
            if not any(f.material_index in soft for f in v.link_faces):
                continue
            x, y, z = v.co
            if abs(x) > RUN + 0.2 or abs(y) > HD + OVER + 0.1 or z < 0.02 or (y < -HD - 0.08 and z < 1.0):
                continue
            by = max(0.0, 1.0 - (y / (HD + OVER)) ** 2)
            bx = max(0.0, 1.0 - (x / RUN) ** 2)
            drop = (0.25 + 0.55 * bx + 0.65 * by) * min(1.0, z / EAVE)
            drop += 0.08 * (brucia.noise(v.co, 0.6, 4) - 0.5) * min(1.0, z / EAVE)
            v.co.z -= drop
            if abs(x) > HW - 0.3 and z < WALL + 0.1:                    # the walls slumping out, most at mid height
                t = z / WALL
                v.co.x += math.copysign(by * (0.28 * (1.0 - t) + 0.35 * 4 * t * (1.0 - t)), x)
    cuts = [((x, 0.0, 0.0), (1.0, 0.0, 0.0)) for x in (-1.7, -0.85, 0.0, 0.85, 1.7)] + \
           [((0.0, y, 0.0), (0.0, 1.0, 0.0)) for y in (-1.3, -0.45, 0.45, 1.3)]
    return cuts, bend


def ROOF(n1, n2):
    """The charcoal fly after the fire and the rain: brown scorches and ash in patches."""
    return 'fruggine' if n1 > 0.78 else 'fasta' if n1 > 0.64 else 'fcarbone'


def WALLS(n1, n2):
    """The grey walls stained: soot in patches."""
    return 'fcarbone' if n1 < 0.32 else 'fasta'


def CHALK(n1, n2):
    """The X dirty: grey ash over the chalk."""
    return 'fasta' if n1 < 0.34 else 'fgesso'


# the wreck's poles: which snap and where (the fraction left standing), which fall whole
SNAPPED = {0: 0.45, 3: 0.55, 7: 0.4, 10: 0.5}
FALLEN = {9}


def tenda(k, broken=False):
    canvas(k)
    cross(k)
    door_windows(k)
    props(k)
    if broken:
        holes(k)
    for i, (top, foot) in enumerate(poles()):
        if broken and i in FALLEN:
            f = Vector(foot)
            k.beam(f + Vector((0.3, 0.0, POLE / 2)), f + Vector((0.3, -2.0, POLE / 2)), POLE, 'rope', sides=6)
            k.cbox((f.x, f.y, 0.15), (0.12, 0.12, 0.32), 'rope', rz=20)
        else:
            pole(k, top, foot, SNAPPED.get(i) if broken else None)


def build(broken, out_dir):
    name = 'disertori_tenda' + ('_distrutta' if broken else '')
    k = OS.Kit(name)
    tenda(k, broken)
    one = k.finish()
    if broken:
        cuts, bend = sag(one)
        brucia.burn(one, {'VC.fcarbone': ROOF, 'VC.fasta': WALLS, 'VC.fgesso': CHALK}, seed=9, spacing=(0.6, 1.1), area=0.25,
                    reach=4.0, cells=(0.7, 0.4), cuts=cuts, bend=bend)
    cols = sorted(m.name for m in one.data.materials)
    print('STRUTTURA', name, OS.tris([one]), 'triangoli,', len(cols), 'colori', cols, 'misure',
          [round(v, 2) for v in one.dimensions])
    if out_dir:
        os.makedirs(out_dir, exist_ok=True)
        k.export(os.path.join(out_dir, name + '.glb'))


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    out = (os.path.join(OS.ROOT, 'assets', 'models') if 'export' in args else
           os.path.join(OS.ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', 'disertori_tenda') if 'prova' in args else None)
    for broken in (False, True):
        build(broken, out)
