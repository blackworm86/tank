"""The Free Peoples' farm van, by hand (2026-12-22, step 128; catalogo.toml coloni_furgone), traced on the Studio's
construction sheet references/concepts/coloni_furgone/coloni_furgone-c01.png by design/procedura-veicoli.md; no Meshy.
The first version, boxes summing the sheet up, failed the coordinator's comparison («la tavola si ricalca, non si
riassume con scatole»): this one is traced point by point off the sheet's views.

Measured on the sheet against its 0-5 m bar (89.6 px a metre), the side view for the profile, the front view for the
widths, s from the front bumper:
- 5.08 m from the bumper to the tow hook, the bed's tail at 5.05; the cab's roof at 2.14 m, rounded at its edges;
  the axles 0.85 and 3.91 m from the front, the tyres 0.44 m in radius and 0.34 m wide, their middles 0.81 m out;
- a vintage lorry's nose: the bonnet bulging and drawing in toward the grille (0.74 m a side at the windscreen, 0.42 at
  the grille), its top from 1.56 m at the windscreen down to 1.38 at the grille; the round fenders wrapping the front
  wheels, 1.0 m out, their crest at 1.12 m, the round lamps on them at 1.03 m, 0.60 m out; the upright grille of nine
  bars, 0.62 m wide; louvres on the bonnet's sides; the bumper 1.84 m wide, its ends swept back, with two tow hooks;
- the cab 1.60 m wide, from 1.38 to 2.43 m, the windscreen split in two and leaning back from 1.56 to 2.00 m; the door
  with its window and a small vent window, handle and hinges; the mirrors on arms out to 1.0 m; a running board;
- the bed 1.96 m wide from 2.49 m to the tail, its floor at 1.00 m, its sides three separate planks to 1.49 m held by
  iron stakes; the wheel tubs inside; under it the bearers, the fuel tank on the right, the rear mudflaps on their
  braces with the tail lamps, the rear cross member and its hook;
- the load: an upright spare wheel behind the cab on the right, a crate on the left and two sacks.
The sheet's top and back views disagree on the load's side (the back view is mirrored): the top view's sides are kept,
the one that agrees with the side view (fuel tank on the right).
Ultramarine `fblu` body, the cab's roof pale periwinkle `fpervinca` with the Free Peoples' house (an ultramarine
pentagon, its point forward); walnut planks `rope`, the crate's frame darker `boot`; grey iron `steel`, the chassis
`gunmetal`; light glass `bare` in dark frames `fcatrame`, as the sheet draws it; sacks `canvas`.

Out: assets/models/coloni_furgone.glb and _distrutto, as the sheet's strip draws it: sunk on its rims (the tyres burnt
off), the whole body burnt face by face (soot, rust, dark grey, little blue left), the roof crumpled, the glass gone,
a hole in the bonnet, the bed's planks broken, some pieces sticking up and some lying in the bed, stakes leaning; the
load gone. The vehicle contract: HULL (extras: budget, collision, running), TYRE.L/R.01 (front, steering) and .02,
FX.exhaust. Origin on the ground in the middle of the length; Blender's frame, front -Y, x the van's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/coloni_furgone.py -- [export | prova]
`prova` writes the two GLBs to tools/asset-pipeline/out/modelli/coloni_furgone/ instead of assets/models/."""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import mercanti_autotreno as A
importlib.reload(A)
import ruote
import brucia
importlib.reload(ruote)
importlib.reload(brucia)
import bpy
import bmesh
from mathutils import Matrix, Vector

LEN = 5.08
TYRE_R, TYRE_W, TYRE_X = 0.44, 0.34, 0.81
AXLES = (('01', 0.853), ('02', 3.91))
RIM_R = 0.24
WRECK_R = 0.27                                  # the wreck's rims on the ground
DROP = TYRE_R - WRECK_R                         # how far the wreck sits lower
CAB0, CAB1, CAB_X, CAB_Z0 = 1.38, 2.43, 0.80, 0.48
ROOF = 2.14
SCREEN0, SCREEN1 = (1.31, 1.56), (1.53, 2.00)   # the windscreen's foot and top (s, z)
BED0, BED1, BED_X, FLOOR, BED_TOP = 2.49, 5.05, 0.98, 1.00, 1.49
BOARDS = ((1.00, 1.155), (1.17, 1.325), (1.34, 1.49))
STAKES = (BED0 + 0.03, 2.66, 3.37, 4.17, 4.88, BED1 - 0.03)
# the bonnet's sections (s, its half profile (x, z) from the side's foot to the middle of the top)
HOOD = ((0.17, ((0.42, 0.75), (0.42, 1.28), (0.30, 1.36), (0.0, 1.38))),
        (0.26, ((0.46, 0.75), (0.46, 1.37), (0.36, 1.46), (0.18, 1.485), (0.0, 1.49))),
        (0.70, ((0.56, 0.90), (0.58, 1.38), (0.48, 1.48), (0.25, 1.51), (0.0, 1.52))),
        (1.33, ((0.72, 0.90), (0.74, 1.42), (0.62, 1.52), (0.30, 1.555), (0.0, 1.56))))
# the front fender's outer edge seen from the side (s, z), from its rear foot round to its front one, about the axle
FENDER = ((1.50, 0.50), (1.42, 0.70), (1.28, 0.88), (1.08, 1.04), (0.86, 1.12), (0.62, 1.12), (0.44, 1.07),
          (0.30, 0.98), (0.22, 0.86), (0.19, 0.72))
F_AXLE, F_RI, F_IN, F_OUT = (0.853, TYRE_R), 0.545, 0.46, 1.00
EXPORT_ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
PROVA = 'prova' in EXPORT_ARGS
BUDGET = 5000


class Van(A.Build):
    """The Merchants' builder in the Free Peoples' colours. Burnt: the glass and the lamps dark holes, the steel dark,
    the shards light; the body is painted face by face afterwards (brucia)."""

    def key(self, k):
        if not self.burnt:
            return 'bare' if k == 'shard' else k
        return {'bare': 'fcatrame', 'lens': 'fcatrame', 'shard': 'bare', 'steel': 'gunmetal', 'brass': 'fcatrame', 'rust': 'fcatrame'}.get(k, k)

    def sym(self, part, pts, k):
        """One solid of `pts` (x, s, z) and their mirror across the middle."""
        return self.solid(part, [(sx * x, s, z) for sx in (1, -1) for x, s, z in pts], k)

    def pair(self, part, pts, k):
        """A solid of `pts` on each side."""
        for sx in (1, -1):
            self.solid(part, [(sx * x, s, z) for x, s, z in pts], k)

    def board(self, part, a, c, w, t, k, up=Vector((0, 0, 1))):
        """A plank from `a` to `c` (x, s, z: the middle of its lower edge), `w` high (along `up`), `t` thick."""
        a, c = Vector(a), Vector(c)
        d = (c - a).normalized()
        n = d.cross(up).normalized()                  # across the plank's face
        v = n.cross(d).normalized()                   # up its face
        return self.solid(part, [tuple(p + n * e + v * h) for p in (a, c) for e in (-t / 2, t / 2) for h in (0.0, w)], k)

    def quad(self, part, pts, k, out):
        """One flat face through four points (x, s, z) in order, facing `out` (x, s, z): the details seen from one side
        only, a louvre or a seam, at two triangles."""
        bm = bmesh.new()
        f = bm.faces.new([bm.verts.new(self.P(x, s, z - self.dz(part))) for x, s, z in pts])
        f.normal_update()
        if f.normal.dot(Vector((out[0], out[1], out[2]))) < 0:
            f.normal_flip()
        return self.m.add(self._name(part), bm, self.key(k))

    def export(self, objs, budget):
        if not PROVA:
            return super().export(objs, budget)
        bpy.context.view_layer.update()
        out = os.path.join(A.ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', 'coloni_furgone')
        os.makedirs(out, exist_ok=True)
        lc = next(c for c in bpy.context.view_layer.layer_collection.children if c.collection == self.m.c)
        bpy.context.view_layer.active_layer_collection = lc
        bpy.ops.export_scene.gltf(filepath=os.path.join(out, self.name + '.glb'), export_format='GLB',
                                  use_active_collection=True, export_apply=True, export_yup=True, export_extras=True,
                                  export_cameras=False, export_lights=False)
        meshes = [o for o in objs if o.type == 'MESH']
        cols = sorted({ms.material.name for o in meshes for ms in o.material_slots if ms.material})
        print('FURGONE', self.name, A.tris(meshes), 'triangoli su', budget, ',', len(cols), 'colori', cols, ',',
              len(meshes), 'pezzi')


def hood_side(s):
    """The bonnet's side, its half width at s (the second point of each section)."""
    for (s0, p0), (s1, p1) in zip(HOOD, HOOD[1:]):
        if s0 <= s <= s1:
            return p0[1][0] + (p1[1][0] - p0[1][0]) * (s - s0) / (s1 - s0)
    return HOOD[-1][1][1][0]


def hood_top(s, x):
    """The bonnet's top at (s, x): along each section's top chain, then between the sections."""
    def at(prof):
        top = sorted(prof[1:], key=lambda p: p[0])
        x_ = min(abs(x), top[-1][0])
        for (xa, za), (xb, zb) in zip(top, top[1:]):
            if xa <= x_ <= xb:
                return za + (zb - za) * (x_ - xa) / (xb - xa)
        return top[0][1]
    for (s0, p0), (s1, p1) in zip(HOOD, HOOD[1:]):
        if s0 <= s <= s1:
            t = (s - s0) / (s1 - s0)
            return at(p0) * (1 - t) + at(p1) * t
    return at(HOOD[-1][1])


def wheel(b, tag, sd, sx, s):
    """A wheel (ruote.tyre, rim `RIM_R`). In the wreck the tyre is burnt off: the bare rim on the ground and the
    burnt rubber's remnant round it."""
    part = 'TYRE_%s%s' % (sd, tag)
    name = lambda: b._name(part)
    if b.burnt:
        c = b.P(sx * TYRE_X, s, WRECK_R)
        ruote.tyre(b.m, name, c, sx, WRECK_R, TYRE_W, keep=lambda i: False, rim='gunmetal', rim_r=RIM_R,
                   key=b.key, hub='gunmetal')
        b.m.cyl(name(), tuple(c), WRECK_R, TYRE_W - 2 * ruote.RIM_IN - 0.02, 'fcatrame', axis='X', sides=10)
        return WRECK_R
    ruote.tyre(b.m, name, b.P(sx * TYRE_X, s, TYRE_R), sx, TYRE_R, TYRE_W, rim_r=RIM_R, key=b.key)
    return TYRE_R


def nose(b):
    """The bonnet lofted through its sections, the grille, the lamps on the fenders, the bumper and its hooks; the
    louvres on the bonnet's sides."""
    H = 'HULL'
    for (s0, p0), (s1, p1) in zip(HOOD, HOOD[1:]):
        b.sym(H, [(x, s, z) for s, prof in ((s0, p0), (s1, p1)) for x, z in prof], 'fblu')
    # the grille: its dark well and nine upright bars, a small badge over it
    b.box(H, -0.31, 0.31, 0.150, 0.175, 0.78, 1.27, 'fcatrame')
    for i in range(9):
        x = -0.28 + 0.07 * i
        b.box(H, x - 0.0125, x + 0.0125, 0.140, 0.165, 0.79, 1.26, 'fblu')
    b.box(H, -0.05, 0.05, 0.155, 0.185, 1.29, 1.35, 'steel')
    for sx in (1, -1):
        # the round lamp on the fender, a bucket in the body's colour, its rim and its glass; the small side lamp
        b.cyl(H, sx * 0.60, 0.34, 1.03, 0.115, 0.14, 'fblu', axis='Y', sides=10)
        b.cyl(H, sx * 0.60, 0.262, 1.03, 0.085, 0.02, 'lens', axis='Y', sides=10)   # light: it reads under the filter
        b.cyl(H, sx * 0.84, 0.25, 0.95, 0.035, 0.05, 'brass', axis='Y', sides=6)
        # the louvres on the bonnet's side, over the fender
        for i in range(6):
            s = 0.65 + i * 0.075
            x = hood_side(s)
            b.quad(H, [(sx * (x + 0.012), s - 0.012, 1.19), (sx * (x + 0.012), s + 0.012, 1.19),
                       (sx * (x + 0.012), s + 0.012, 1.31), (sx * (x + 0.012), s - 0.012, 1.31)], 'fcatrame', (sx, 0, 0))
        # the bumper's swept-back end, its bracket to the chassis, the tow hook over it
        b.solid(H, [(sx * x, s, z) for x, s in ((0.62, 0.0), (0.62, 0.09), (0.92, 0.10), (0.92, 0.19)) for z in (0.55, 0.72)],
                'steel')
        b.box(H, *sorted((sx * 0.36, sx * 0.44)), 0.09, 0.20, 0.58, 0.68, 'gunmetal')
        b.box(H, *sorted((sx * 0.37, sx * 0.43)), 0.04, 0.12, 0.72, 0.84, 'gunmetal')
        b.box(H, *sorted((sx * 0.37, sx * 0.43)), 0.00, 0.06, 0.80, 0.86, 'gunmetal')
    b.box(H, -0.62, 0.62, 0.0, 0.09, 0.55, 0.72, 'steel')


def fenders(b):
    """The round front fenders wrapping the wheels: segments round the axle from the sheet's outline, each a section
    from the bonnet's side out to 1.0 m, its outer top edge rounded off."""
    H = 'HULL'
    cs, cz = F_AXLE
    for sx in (1, -1):
        for (sa, za), (sb, zb) in zip(FENDER, FENDER[1:]):
            pts = []
            for s, z in ((sa, za), (sb, zb)):
                d = Vector((s - cs, z - cz))
                R, u = d.length, d.normalized()
                for x, r in ((F_IN, R), (F_OUT - 0.10, R), (F_OUT, R - 0.09), (F_OUT, F_RI), (F_IN, F_RI)):
                    pts.append((sx * x, cs + u.x * r, cz + u.y * r))
            b.solid(H, pts, 'fblu')
        b.box(H, *sorted((sx * 0.44, sx * 0.47)), 0.22, 1.48, 0.50, 1.10, 'gunmetal')   # the wheel well's dark liner


def cab(b):
    """The cab: one rounded body, the leaning windscreen split in two, the roof's periwinkle and the house on it; the
    door, its windows, handle and hinges; the drip rail, the back window, the mirrors and the running board."""
    H = 'HULL'
    (s0, z0), (s1, z1) = SCREEN0, SCREEN1
    body = [(CAB_X, CAB0, CAB_Z0), (CAB_X, CAB1, CAB_Z0), (CAB_X, 1.31, 0.95), (CAB_X, 1.31, 1.50), (0.74, s0, z0),
            (0.70, s1, z1), (0.62, 1.60, 2.10), (0.48, 1.66, ROOF), (CAB_X, 1.56, 1.95), (0.75, 1.62, 2.08),
            (0.48, 2.31, ROOF), (0.75, 2.35, 2.08), (CAB_X, CAB1, 1.93), (0.70, 2.42, 2.03), (0.45, 2.40, 2.11)]
    b.sym(H, body, 'fblu')
    top = [(x, s, z) for x, s, z in body if z >= 2.05]
    b.sym(H, [(x + dx, s, z + dz) for x, s, z in top for dx, dz in ((0.0, 0.0), (0.004, 0.012))], 'fpervinca')
    b.solid(H, [(x, s, ROOF + dz) for x, s in ((0.0, 1.70), (0.35, 1.92), (0.35, 2.30), (-0.35, 2.30), (-0.35, 1.92))
                for dz in (0.008, 0.022)], 'fblu')                                   # the house, its point forward
    # the windscreen: a dark frame on the leaning plane, two light panes either side of the middle bar
    n = Vector((-(z1 - z0), s1 - s0)).normalized()
    on_screen = lambda pts, k, o0, o1: b.solid(H, [(x, s0 + (s1 - s0) * f + n.x * o, z0 + (z1 - z0) * f + n.y * o)
                                                    for x, f in pts for o in (o0, o1)], k)
    on_screen([(-0.68, 0.03), (0.68, 0.03), (-0.66, 0.97), (0.66, 0.97)], 'fcatrame', -0.01, 0.012)
    for sx in (1, -1):
        on_screen([(sx * 0.03, 0.10), (sx * 0.64, 0.10), (sx * 0.03, 0.92), (sx * 0.62, 0.92)], 'bare', 0.012, 0.02)
    for sx in (1, -1):
        X = lambda e: sorted((sx * (CAB_X + e[0]), sx * (CAB_X + e[1])))
        # the door: its dark outline, the panel, its front edge following the windscreen's pillar
        for (e0, e1), g, k in (((-0.004, 0.006), 0.0, 'fcatrame'), ((0.006, 0.012), 0.016, 'fblu')):
            b.solid(H, [(sx * (CAB_X + e), s, z) for e in (e0, e1) for s, z in
                        ((1.44 + g, 0.78 + g), (2.25 - g, 0.78 + g), (2.25 - g, 1.93 - g), (1.50 + g, 1.93 - g), (1.44 + g, 1.58))], k)
        for (a, c), (za, zc) in (((1.76, 2.20), (1.50, 1.90)), ((1.58, 1.73), (1.50, 1.90))):   # window, vent window
            b.box(H, *X((0.012, 0.018)), a, c, za, zc, 'fcatrame')
            b.box(H, *X((0.018, 0.022)), a + 0.03, c - 0.03, za + 0.03, zc - 0.03, 'bare')
        b.box(H, *X((0.012, 0.04)), 2.04, 2.16, 1.31, 1.35, 'steel')                  # the handle
        b.box(H, *X((0.0, 0.025)), 1.56, 2.42, 1.935, 1.955, 'fcatrame')               # the drip rail
        b.box(H, *X((0.0, 0.15)), 1.52, 2.40, 0.42, 0.47, 'gunmetal')                  # the running board
        # the back window, two panes
        b.box(H, *sorted((sx * 0.03, sx * 0.34)), CAB1 + 0.006, CAB1 + 0.012, 1.63, 1.89, 'bare')
        # the mirror on its arm
        b.beam(H, (sx * CAB_X, 1.52, 1.62), (sx * 0.94, 1.55, 1.68), 0.025, 'gunmetal')
        b.box(H, *sorted((sx * 0.92, sx * 1.00)), 1.55, 1.59, 1.55, 1.78, 'fcatrame')
        b.box(H, *sorted((sx * 0.93, sx * 0.99)), 1.59, 1.595, 1.57, 1.76, 'steel')
    b.box(H, -0.37, 0.37, CAB1, CAB1 + 0.006, 1.60, 1.92, 'fcatrame')


def chassis(b):
    """Under it: the rails, the springs, the axles and the differential, the sump; the fuel tank on the right."""
    H = 'HULL'
    b.pair(H, [(x, s, z) for x in (0.36, 0.44) for s in (0.10, 5.00) for z in (0.56, 0.72)], 'gunmetal')
    for s in (0.20, 2.46, 4.98):
        b.box(H, -0.44, 0.44, s - 0.04, s + 0.04, 0.58, 0.70, 'gunmetal')
    for a, c in ((0.45, 1.25), (3.40, 4.42)):
        b.pair(H, [(x, s, z) for x in (0.37, 0.45) for s in (a, c) for z in (0.50, 0.56)], 'gunmetal')
    b.box(H, -0.70, 0.70, 0.82, 0.89, 0.40, 0.48, 'gunmetal')
    b.cyl(H, 0.0, 3.91, TYRE_R, 0.06, 1.40, 'gunmetal', axis='X', sides=6)
    b.cyl(H, 0.0, 3.91, 0.42, 0.15, 0.30, 'gunmetal', axis='Y', sides=8)
    b.box(H, -0.22, 0.22, 0.40, 1.20, 0.32, 0.58, 'gunmetal')
    b.cyl(H, -0.70, 2.83, 0.63, 0.15, 0.66, 'steel', axis='Y', sides=10)
    for s in (2.62, 3.04):
        b.cyl(H, -0.70, s, 0.63, 0.158, 0.03, 'gunmetal', axis='Y', sides=10)


def bed(b):
    """The bed: its grey sill, the floor's planks, the sides, headboard and tailgate of three planks each held by iron
    stakes, the wheel tubs; under it the bearers, the mudflaps on their braces with the tail lamps, the cross member
    and the hook."""
    H = 'HULL'
    b.box(H, -BED_X, BED_X, BED0, BED1, 0.94, FLOOR, 'steel')
    b.box(H, -0.94, 0.94, BED0 + 0.04, BED1 - 0.04, FLOOR, FLOOR + 0.02, 'rope')
    for i in range(1, 6):
        x = -0.94 + i * 0.313
        b.quad(H, [(x - 0.01, BED0 + 0.04, FLOOR + 0.022), (x + 0.01, BED0 + 0.04, FLOOR + 0.022),
                   (x + 0.01, BED1 - 0.04, FLOOR + 0.022), (x - 0.01, BED1 - 0.04, FLOOR + 0.022)], 'boot', (0, 0, 1))
    if not b.burnt:
        for z0, z1 in BOARDS:
            b.both(H, 0.94, BED_X, BED0, BED1, z0, z1, 'rope')
            b.box(H, -BED_X, BED_X, BED1 - 0.04, BED1, z0, z1, 'rope')
        for s in STAKES:
            b.both(H, BED_X, BED_X + 0.025, s - 0.03, s + 0.03, 0.96, 1.47, 'steel')
        for x in (-0.73, 0.0, 0.73):
            b.box(H, x - 0.03, x + 0.03, BED1, BED1 + 0.025, 0.96, 1.47, 'steel')
    for z0, z1 in BOARDS:
        b.box(H, -BED_X, BED_X, BED0, BED0 + 0.04, z0, z1, 'rope')
    if not b.burnt:                                     # the dark backing: the gaps between the planks read as seams
        b.both(H, 0.93, 0.94, BED0, BED1, FLOOR, BED_TOP, 'boot')
        b.box(H, -0.94, 0.94, BED1 - 0.05, BED1 - 0.04, FLOOR, BED_TOP, 'boot')
    b.both(H, 0.58, 0.94, 3.51, 4.39, FLOOR, 1.12, 'gunmetal')
    b.both(H, 0.36, 0.46, BED0, BED1, 0.80, 0.94, 'gunmetal')
    for s in (2.62, 3.55, 4.98):
        b.box(H, -BED_X, BED_X, s - 0.04, s + 0.04, 0.86, 0.94, 'gunmetal')
    for sx in (1, -1):
        b.box(H, *sorted((sx * 0.62, sx * 0.97)), 4.555, 4.58, 0.50, 0.94, 'rubber')
        b.beam(H, (sx * 0.80, 4.41, 0.92), (sx * 0.80, 4.565, 0.52), 0.04, 'gunmetal')
        b.beam(H, (sx * 0.75, 3.51, 0.92), (sx * 0.75, 3.36, 0.56), 0.04, 'gunmetal')
        b.box(H, *sorted((sx * 0.66, sx * 0.84)), 4.58, 4.595, 0.83, 0.90, 'fcatrame')
        b.box(H, *sorted((sx * 0.68, sx * 0.82)), 4.595, 4.60, 0.845, 0.885, 'rust')
        b.box(H, *sorted((sx * 0.18, sx * 0.50)), 5.04, 5.05, 0.64, 0.76, 'steel')
    b.box(H, -0.80, 0.80, 4.98, 5.04, 0.60, 0.78, 'gunmetal')
    b.box(H, -0.04, 0.04, 5.04, LEN, 0.66, 0.71, 'gunmetal')
    b.box(H, -0.04, 0.04, LEN - 0.03, LEN, 0.66, 0.79, 'gunmetal')


def sack(b, x, s, r, h):
    """An upright sack on the bed's floor: a fat body narrowing to its tied neck, two ears over the tie."""
    H, z0 = 'HULL', FLOOR + 0.02
    rings = ((r * 0.8, z0), (r, z0 + h * 0.25), (r * 0.95, z0 + h * 0.52), (r * 0.68, z0 + h * 0.74), (r * 0.30, z0 + h * 0.86))
    b.solid(H, [(x + rr * math.cos(a), s + rr * math.sin(a), z) for rr, z in rings
                for a in (2 * math.pi * (i + 0.5) / 8 for i in range(8))], 'canvas')
    b.solid(H, [(x + 0.05 * math.cos(a), s + 0.05 * math.sin(a), z) for z in (z0 + h * 0.84, z0 + h * 0.93)
                for a in (2 * math.pi * i / 6 for i in range(6))], 'canvas')
    for d in (-1, 1):
        b.solid(H, [(x, s, z0 + h * 0.92), (x + d * 0.10, s - 0.03, z0 + h), (x + d * 0.10, s + 0.03, z0 + h),
                    (x + d * 0.02, s, z0 + h * 0.95)], 'canvas')


def load(b):
    """The spare wheel upright behind the cab on the right, the crate on the left, its darker frame and brace, the
    two sacks."""
    H = 'HULL'
    n0 = len(b.m.objs)
    ruote.tyre(b.m, lambda: b._name(H), Vector((0, 0, 0)), 1, TYRE_R, TYRE_W, rim_r=RIM_R, key=b.key)
    place = Matrix.Translation(b.P(-0.38, 2.72, FLOOR + 0.05 + TYRE_R)) @ Matrix.Rotation(math.pi / 2, 4, 'Z')
    for o in b.m.objs[n0:]:
        o.data.transform(place)
    x0, x1, a, c, z0, z1 = 0.27, 0.75, 2.68, 3.50, FLOOR + 0.02, 1.73
    b.box(H, x0, x1, a, c, z0, z1, 'flegno')                             # lighter than the bed's planks, as the sheet
    for s in (a, c - 0.06):                                               # the outer face's frame and brace
        b.box(H, x1, x1 + 0.012, s, s + 0.06, z0, z1, 'boot')
    for z in (z0, z1 - 0.06):
        b.box(H, x1, x1 + 0.012, a, c, z, z + 0.06, 'boot')
    b.board(H, (x1 + 0.006, a + 0.06, z0 + 0.03), (x1 + 0.006, c - 0.06, z1 - 0.09), 0.06, 0.012, 'boot',
            up=Vector((0.0, -0.6, 0.8)))
    for s in (a + 0.18, c - 0.24):                                        # the slats over its top
        b.box(H, x0, x1, s, s + 0.06, z1, z1 + 0.012, 'boot')
    sack(b, 0.42, 3.78, 0.20, 0.70)
    sack(b, -0.03, 3.48, 0.22, 0.76)


# the wreck's bed: each side's planks broken (s0, z0, s1, z1: the lower edge's ends, from the front), some sticking up
SIDE_WRECK = {1: ((BED0, 1.00, 3.95, 1.00), (4.30, 1.00, BED1, 1.00), (BED0, 1.17, 2.95, 1.17), (3.20, 1.10, 3.90, 1.28),
                  (4.55, 1.17, BED1, 1.17), (2.55, 1.34, 3.10, 1.40), (3.15, 1.20, 3.80, 1.46), (4.50, 1.22, BED1, 1.40)),
              -1: ((BED0, 1.00, 3.40, 1.00), (3.70, 1.00, BED1, 1.00), (BED0, 1.17, 3.60, 1.17), (4.10, 1.17, BED1, 1.12),
                   (2.60, 1.34, 3.20, 1.30), (3.55, 1.26, 4.20, 1.44))}
STAKES_WRECK = ((BED0 + 0.03, 0.0), (2.66, -6.0), (3.37, 14.0), (4.17, 0.0), (4.88, -10.0), (BED1 - 0.03, 0.0))


def bed_wreck(b):
    """The wreck's bed: the planks broken with ragged ends, some pieces sticking up, three lying across the floor;
    the stakes leaning; the tailgate's lowest plank left."""
    H = 'HULL'
    for sx, pieces in SIDE_WRECK.items():
        for s0, z0, s1, z1 in pieces:
            xm = sx * (BED_X - 0.02)
            b.board(H, (xm, s0, z0), (xm, s1, z1), 0.15, 0.04, 'rope', up=Vector((0, 0, 1)))
            a, c = Vector((xm, s0, z0)), Vector((xm, s1, z1))
            dv = (c - a).normalized()
            nv = dv.cross(Vector((0, 0, 1))).normalized()
            uv = nv.cross(dv).normalized()                                    # up the plank's face, as board() lays it
            for p, d in ((a, -1), (c, 1)):                                    # the ragged ends: a splinter out of the end
                if BED0 + 0.01 < p.y < BED1 - 0.01:
                    base = [p - dv * d * 0.02 + nv * e + uv * h for e in (-0.018, 0.018) for h in (0.05, 0.12)]
                    b.solid(H, [tuple(q) for q in base] + [tuple(p + dv * d * 0.07 + uv * 0.09)], 'rope')
        for s, lean in STAKES_WRECK:
            if sx == -1 and s in (3.37, 4.88):
                continue
            t = math.radians(lean * sx)
            b.solid(H, [(sx * x, s + ds + math.sin(t) * (z - 0.96), z) for x in (BED_X, BED_X + 0.025)
                        for ds in (-0.03, 0.03) for z in (0.96, 1.47)], 'steel')
    b.box(H, -BED_X, BED_X, BED1 - 0.04, BED1, BOARDS[0][0], BOARDS[0][1], 'rope')
    b.box(H, -BED_X, -0.20, BED1 - 0.04, BED1, BOARDS[1][0], BOARDS[1][1], 'rope')
    for x in (-0.73, 0.73):
        b.box(H, x - 0.03, x + 0.03, BED1, BED1 + 0.025, 0.96, 1.47 if x < 0 else 1.20, 'steel')
    for a, c in (((0.60, 2.95, 1.03), (-0.40, 4.10, 1.05)), ((0.70, 3.60, 1.03), (0.20, 4.80, 1.22)),
                 ((-0.75, 2.70, 1.03), (-0.55, 3.90, 1.03))):
        b.board(H, a, c, 0.15, 0.04, 'rope', up=Vector((0, 0, 1)) if a[2] == c[2] else Vector((0.3, 0, 0.95)))


def wreck_details(b):
    """The wreck's light shards round the windscreen's and the windows' corners, the hole in the bonnet."""
    H = 'HULL'
    (s0, z0), (s1, z1) = SCREEN0, SCREEN1
    n = Vector((-(z1 - z0), s1 - s0)).normalized()
    for tri in (((0.03, 0.10), (0.20, 0.10), (0.05, 0.30)), ((-0.62, 0.92), (-0.40, 0.92), (-0.60, 0.70)),
                ((0.64, 0.10), (0.64, 0.40), (0.50, 0.10))):
        b.solid(H, [(x, s0 + (s1 - s0) * f + n.x * o, z0 + (z1 - z0) * f + n.y * o) for x, f in tri for o in (0.012, 0.022)],
                'shard')
    for sx in (1, -1):
        X = lambda e: sx * (CAB_X + e)
        b.solid(H, [(X(e), s, z) for e in (0.018, 0.024) for s, z in ((1.79, 1.53), (1.95, 1.53), (1.80, 1.66))], 'shard')
    hole = ((-0.05, 0.38), (0.10, 0.33), (0.30, 0.36), (0.38, 0.48), (0.28, 0.58), (0.08, 0.61), (-0.06, 0.52))
    b.solid(H, [(x, s, hood_top(s, x) + dz) for x, s in hole for dz in (-0.01, 0.008)], 'fcatrame')


def BLUE(n1, n2):
    """The ultramarine burnt: soot, brown rust, dark grey, a little blue left."""
    return 'fruggine' if n1 > 0.56 else 'fcatrame' if n1 < 0.44 else 'fblu' if n2 > 0.86 else 'fasta'


def PERI(n1, n2):
    """The periwinkle roof burnt: soot and dark grey."""
    return 'fcatrame' if n1 < 0.45 else 'fasta'


def WOOD(n1, n2):
    """The walnut planks charred: black and dark brown."""
    return 'fcatrame' if n1 < 0.40 else 'boot'


def crumple(b):
    """The wreck's roof crumpled down: the cab's top dented by a smooth noise, deeper toward the middle."""
    top = ROOF - DROP

    def bend(bm):
        for v in bm.verts:
            s = v.co.y + LEN / 2
            if v.co.z > 1.80 - DROP and CAB0 - 0.1 < s < CAB1 + 0.05 and abs(v.co.x) < CAB_X + 0.03:
                w = min(1.0, (v.co.z - (1.80 - DROP)) / (top - (1.80 - DROP)))
                v.co.z -= w * (0.03 + 0.12 * brucia.noise(v.co, 0.45, 11)) * (1.2 - 0.5 * abs(v.co.x) / CAB_X)
    cuts = [((0.0, b.Y(s), 0.0), (0.0, 1.0, 0.0)) for s in (1.70, 2.00, 2.25)] + \
           [((0.0, 0.0, 0.0), (1.0, 0.0, 0.0))]
    return cuts, bend


def furgone(burnt=False):
    b = Van('coloni_furgone' + ('_distrutto' if burnt else ''), LEN, burnt, DROP if burnt else 0.0)
    rz = {}
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            rz[sd + tag] = wheel(b, tag, sd, sx, s)
    nose(b)
    fenders(b)
    cab(b)
    chassis(b)
    bed(b)
    if burnt:
        bed_wreck(b)
        wreck_details(b)
    else:
        load(b)

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 2.6}
    hull['running'] = json.dumps({'travel': A.TRAVEL, 'tyres': [
        {'x': TYRE_X, 'y': TYRE_R, 'z': -b.Y(s), 'r': TYRE_R, 'w': TYRE_W} for _, s in AXLES]})
    out = [hull]
    for tag, s in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            r = rz[sd + tag]
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * TYRE_X, s, r), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = r
            out.append(t)
    body = b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull)
    if burnt:
        cuts, bend = crumple(b)
        brucia.burn(body, {'VC.fblu': BLUE, 'VC.fpervinca': PERI, 'VC.rope': WOOD, 'VC.boot': WOOD}, seed=21,
                    reach=3.0, spacing=(0.5, 0.95), area=0.15, cells=(0.6, 0.35), cuts=cuts, bend=bend)
    out.append(body)
    out.append(b.empty('FX.exhaust', b.P(0.70, 2.46, 0.45 - b.drop), hull))
    b.export(out, BUDGET)


if __name__ == '__main__':
    furgone(False)
    furgone(True)
