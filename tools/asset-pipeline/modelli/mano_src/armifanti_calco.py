"""Our soldiers' weapons by hand over their Meshy models (director 2026-12-19: «Rifalle sul Meshy»), as the approved
assault rifle was made (9c458690): Meshy's model (references/meshy/armafanti_<id>/, shape only) is the tracing (calco),
brought to the weapon's length L along x; its side silhouette is read station by station (`profile`), and each part
is a prism of its side outline (`Gun.part`) with its hidden faces left out, so the weapon stays in its budget. The
sheet (references/concepts/armafanti_noi*/viste/) only checks and gives the colours, which stay those of the drawing
from the sheets (mano_src/armifanti.py, now replaced): metal `gunmetal`, wood `stock`, camouflage `paint`.

Coordinates in the tables: u from the butt toward the muzzle, v up, metres, at the weapon's own length. The model is in
Meshy's frame, as the recipes want it (barrel along x, the muzzle toward -x, down -z), its origin at mid-length.
In the live Blender (MCP): G = load('mitragliatrice'); profile(G); WEAPONS['mitragliatrice'](G); export(G)
Headless: <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/armifanti_calco.py -- export <id ...>"""
import os, sys, glob, math
import numpy as np
import bpy, bmesh
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
MODELLI = os.path.dirname(HERE)
sys.path.insert(0, HERE); sys.path.insert(0, MODELLI)
import costruisci as C                                             # noqa: E402
import soldati                                                     # noqa: E402

ROOT = C.ROOT
M, W, P = 'gunmetal', 'stock', 'paint'
LENGTH = {'mitragliatrice': 1.15, 'lanciarazzi': 1.30, 'pistola': 0.22, 'carabina': 0.80, 'precisione': 1.25,
          'esploratore': 1.00, 'recluta': 1.20}                    # the lengths drawn from the sheets, kept


class Gun:
    """One weapon: its calco at length L (collection CALCO) and its parts (collection ARMA)."""

    def __init__(self, wid):
        self.id, self.L, self.n = wid, LENGTH[wid], 0

    def name(self, tag):
        self.n += 1
        return 'P_%02d_%s' % (self.n, tag)

    def part(self, tag, pts, w, key, y=0.0, drop=()):
        """A prism of the side outline pts (u, v), w wide, its middle at y across. drop: side indices (the side from
        point i to i+1) or 'F' / 'B' (the -y / +y caps) left out because another part hides them."""
        name = self.name(tag)
        o, me = new_obj(name)
        bm = bmesh.new(); n = len(pts)
        a = [bm.verts.new((self.L / 2 - u, y - w / 2, v)) for u, v in pts]
        b = [bm.verts.new((self.L / 2 - u, y + w / 2, v)) for u, v in pts]
        if 'F' not in drop:
            bm.faces.new(a)
        if 'B' not in drop:
            bm.faces.new(list(reversed(b)))
        for i in range(n):
            if i in drop:
                continue
            j = (i + 1) % n
            bm.faces.new([a[i], a[j], b[j], b[i]])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me); bm.free()
        me.materials.append(C.colour_mat(key, 'noi'))
        return o

    def box(self, tag, u0, u1, v0, v1, w, key, y=0.0, drop=()):
        """drop by side: 0 bottom, 1 front (muzzle end), 2 top, 3 back (butt end)."""
        return self.part(tag, [(u0, v0), (u1, v0), (u1, v1), (u0, v1)], w, key, y, drop)

    def drum(self, tag, u, v, r, w, key, sides=6, phase=0.5):
        """A round drum across the weapon (axis y), its middle at (u, v); phase 0 puts a flat side on top (a hexagon)."""
        pts = [(u + r * math.cos(2 * math.pi * (k + phase) / sides), v + r * math.sin(2 * math.pi * (k + phase) / sides))
               for k in range(sides)]
        return self.part(tag, pts, w, key)

    def tube(self, tag, u0, u1, v, r, key, r1=None, sides=6, caps=(True, True)):
        """A tube along the weapon from u0 to u1 round the line v (radius r1 at u0 for a cone)."""
        return self.lathe(tag, [(u0, r if r1 is None else r1), (u1, r)], v, key, sides, caps)

    def lathe(self, tag, prof, v, key, sides=6, caps=(True, True)):
        """A body of revolution along the weapon round the line v: prof is (u, r) stations from the butt end;
        caps: the first and the last station's end faces."""
        name = self.name(tag)
        o, me = new_obj(name)
        bm = bmesh.new(); R = []
        for u, rr in prof:
            R.append([bm.verts.new((self.L / 2 - u, rr * math.cos(2 * math.pi * (k + 0.5) / sides),
                                    v + rr * math.sin(2 * math.pi * (k + 0.5) / sides))) for k in range(sides)])
        for a, b in zip(R, R[1:]):
            for k in range(sides):
                bm.faces.new([a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]])
        if caps[0]:
            bm.faces.new(list(reversed(R[0])))
        if caps[1]:
            bm.faces.new(R[-1])
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bm.to_mesh(me); bm.free()
        me.materials.append(C.colour_mat(key, 'noi'))
        return o


def new_obj(name):
    if name in bpy.data.objects:
        bpy.data.objects.remove(bpy.data.objects[name], do_unlink=True)
    me = bpy.data.meshes.new(name); o = bpy.data.objects.new(name, me); soldati.col('ARMA').objects.link(o)
    return o, me


def load(wid):
    """The calco: Meshy's model joined, at the weapon's length along x, centred; its surface points."""
    G = Gun(wid)
    g = sorted(glob.glob(os.path.join(ROOT, 'references', 'meshy', 'armafanti_' + wid, '*.glb')))
    keep = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=g[-1])
    new = [o for o in bpy.data.objects if o not in keep]
    ms = [o for o in new if o.type == 'MESH']
    soldati.deselect()
    for o in ms:
        o.select_set(True)
    bpy.context.view_layer.objects.active = ms[0]
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
    if len(ms) > 1:
        bpy.ops.object.join()
    src = bpy.context.active_object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in new:
        if o.name in bpy.data.objects and o is not src:
            bpy.data.objects.remove(o, do_unlink=True)
    for c in list(src.users_collection):
        c.objects.unlink(src)
    soldati.col('CALCO').objects.link(src)
    V = np.array([tuple(v.co) for v in src.data.vertices]); lo, hi = V.min(0), V.max(0)
    s = G.L / (hi[0] - lo[0])
    src.data.transform(Matrix.Scale(s, 4) @ Matrix.Translation(-Vector((lo + hi) / 2)))
    src.name = 'CALCO_' + wid; src.hide_select = True
    G.calco, G.scale = src, s
    G.P = soldati.surface_points(src, 150000)
    soldati.col('ARMA')
    return G


def profile(G, step=0.025, du=0.006):
    """The calco's side silhouette: at each station u, the runs of v it fills and its width across."""
    u = G.L / 2 - G.P[:, 0]
    for uu in np.arange(0.0, G.L + 1e-6, step):
        q = G.P[np.abs(u - uu) < du]
        if len(q):
            print('u %.3f  v %s  y %.3f..%.3f' % (uu, runs(q[:, 2]), q[:, 1].min(), q[:, 1].max()))


def runs(v, step=0.005, gap=3):
    b = np.unique(np.round(np.sort(v) / step).astype(int)); out = []; s = p = b[0]
    for x in b[1:]:
        if x - p > gap:
            out.append((round(s * step, 3), round(p * step, 3))); s = x
        p = x
    out.append((round(s * step, 3), round(p * step, 3)))
    return out


def tris(col='ARMA'):
    return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in soldati.col(col).objects)


def export(G):
    """The parts joined, welded, flat, as tools/asset-pipeline/modelli/mano/armafanti_<id>.glb."""
    soldati.deselect()
    cps = []
    for o in soldati.col('ARMA').objects:
        c = o.copy(); c.data = o.data.copy(); bpy.context.scene.collection.objects.link(c); cps.append(c)
    for c in cps:
        c.select_set(True)
    bpy.context.view_layer.objects.active = cps[0]
    bpy.ops.object.join()
    g = bpy.context.active_object; g.name = g.data.name = 'armafanti_' + G.id
    bm = bmesh.new(); bm.from_mesh(g.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bm.to_mesh(g.data); bm.free()
    for p in g.data.polygons:
        p.use_smooth = False
    n = sum(len(p.vertices) - 2 for p in g.data.polygons)
    path = os.path.join(MODELLI, 'mano', 'armafanti_%s.glb' % G.id)
    bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_selection=True, export_cameras=False,
                              export_lights=False)
    bpy.data.objects.remove(g, do_unlink=True)
    print('ARMIFANTI_CALCO', G.id, n, 'triangles ->', os.path.relpath(path, ROOT))
    return n


# ---- the weapons: each read off its calco's profile ------------------------------------------------------------------
WEAPONS = {}


def weapon(fn):
    WEAPONS[fn.__name__] = fn
    return fn


@weapon
def mitragliatrice(G):
    """The machine gun, 1.15 m, read off its calco (2026-12-19): the camouflaged stock (butt -0.08 deep, wrist at
    u 0.25), the receiver u 0.26-0.58 with the rear sight hump to 0.125 at u 0.32, the drum under it (u 0.45-0.55, 0.15 across),
    the raked wooden grip to -0.13, the wooden carry handle over the barrel's root, the wooden handguard to u 0.75, the
    barrel with the gas tube under it to u 0.93, the front sight post at 1.05, the muzzle, the bipod folded at 0.86."""
    G.part('stock', [(0.0, -0.02), (0.03, -0.08), (0.15, -0.055), (0.265, 0.0), (0.265, 0.065), (0.0, 0.065)],
           0.054, P, drop=(3,))
    G.part('receiver', [(0.26, -0.03), (0.58, -0.03), (0.58, 0.095), (0.38, 0.095), (0.33, 0.125), (0.26, 0.10)],
           0.074, M)
    G.part('barrel', [(0.58, 0.005), (0.94, 0.005), (0.94, 0.04), (1.10, 0.04), (1.10, 0.075), (1.08, 0.075),
                      (1.075, 0.13), (1.04, 0.13), (1.035, 0.075), (0.58, 0.075)], 0.034, M, drop=(9,))
    G.box('muzzle', 1.10, 1.15, 0.032, 0.08, 0.044, M, drop=(3,))
    G.drum('drum', 0.50, -0.082, 0.06, 0.15, M, phase=0)
    G.part('grip', [(0.31, -0.05), (0.365, -0.05), (0.33, -0.13), (0.275, -0.12)], 0.034, W, drop=(0,))
    G.box('handle', 0.535, 0.65, 0.095, 0.152, 0.03, W, drop=(0,))
    G.box('handguard', 0.58, 0.75, -0.02, 0.056, 0.07, W, drop=(3,))
    G.box('bipod', 0.845, 0.88, -0.155, 0.005, 0.045, M, drop=(2,))


@weapon
def lanciarazzi(G):
    """The rocket launcher, 1.30 m, read off its calco (2026-12-19), on the bore line v 0.03: the flared venturi
    (r 0.075 at the butt), the olive tube (r 0.046) with the thicker rear sleeve u 0.30-0.55, the boxy optic on top
    u 0.575-0.725, the raked wooden pistol grip to -0.16 under it, the wooden front grip u 0.80-0.85 to -0.13, the
    metal ring u 0.90-0.95, the olive warhead (r 0.062, u 1.03-1.20) and its nose cone to 1.30."""
    v = 0.03
    G.tube('venturi', 0.0, 0.10, v, 0.046, M, r1=0.075, caps=(True, False))
    G.tube('tube', 0.10, 0.90, v, 0.046, P, caps=(False, False))
    G.tube('sleeve', 0.30, 0.55, v, 0.056, P)
    G.box('optic', 0.575, 0.725, 0.07, 0.155, 0.06, M, drop=(0,))
    G.part('grip', [(0.60, 0.0), (0.65, 0.0), (0.625, -0.16), (0.575, -0.16)], 0.035, W, drop=(0,))
    G.box('front_grip', 0.80, 0.85, -0.13, 0.0, 0.035, W, drop=(2,))
    G.tube('ring', 0.90, 0.95, v, 0.058, M, caps=(True, False))
    G.lathe('warhead', [(0.96, 0.035), (1.03, 0.062), (1.20, 0.062), (1.30, 0.012)], v, P, caps=(False, False))


@weapon
def pistola(G):
    """The pistol, 0.22 m, read off its calco (2026-12-19): the slide v 0.015-0.065 the whole length, the front sight
    at u 0.20, the frame with the trigger guard under it to -0.015 (u 0.065-0.13), the grip raked back to -0.075 with
    its wooden panels."""
    G.part('slide', [(0.0, 0.02), (0.22, 0.015), (0.22, 0.06), (0.21, 0.075), (0.197, 0.075),
                     (0.193, 0.065), (0.012, 0.065), (0.0, 0.058)], 0.032, M)
    G.part('frame', [(0.065, 0.016), (0.065, 0.0), (0.078, -0.015), (0.12, -0.015), (0.132, 0.0), (0.132, 0.016)],
           0.024, M, drop=(5,))
    G.part('grip', [(0.022, 0.017), (0.012, -0.06), (0.01, -0.075), (0.052, -0.075), (0.072, 0.017)], 0.028, M,
           drop=(4,))
    G.part('panel', [(0.026, 0.008), (0.018, -0.058), (0.05, -0.062), (0.064, 0.008)], 0.034, W)


@weapon
def carabina(G):
    """The carbine, 0.80 m, read off its calco (2026-12-19): the folding wire stock (butt plate to -0.07, top bar,
    strut), the receiver u 0.22-0.47 with the rear sight hump to 0.11 and the trigger guard, the raked wooden grip
    and the straight magazine to -0.11, the wooden handguard u 0.47-0.665, the gas block with the front sight post,
    the thin barrel and the thick muzzle device to 0.80."""
    G.part('stock', [(0.0, -0.07), (0.03, -0.07), (0.03, 0.03), (0.22, 0.03), (0.22, 0.055), (0.0, 0.055)], 0.026, M,
           y=-0.008, drop=(3,))
    G.part('strut', [(0.03, -0.07), (0.052, -0.07), (0.15, 0.03), (0.125, 0.03)], 0.02, M, y=-0.008, drop=(0, 2))
    G.part('receiver', [(0.22, -0.005), (0.31, -0.005), (0.315, -0.035), (0.37, -0.035), (0.375, 0.0), (0.47, 0.0),
                        (0.47, 0.09), (0.34, 0.09), (0.33, 0.11), (0.30, 0.11), (0.29, 0.09), (0.22, 0.07)], 0.06, M,
           drop=(6,))
    G.part('grip', [(0.255, -0.005), (0.31, -0.005), (0.285, -0.11), (0.228, -0.105)], 0.034, W, drop=(0,))
    G.part('mag', [(0.385, 0.0), (0.45, 0.0), (0.46, -0.105), (0.395, -0.112)], 0.03, M, drop=(0,))
    G.box('handguard', 0.47, 0.665, 0.0, 0.098, 0.056, W, drop=(3,))
    G.part('barrel', [(0.665, 0.012), (0.71, 0.012), (0.71, 0.025), (0.735, 0.025), (0.735, 0.015), (0.80, 0.015),
                      (0.80, 0.06), (0.735, 0.06), (0.735, 0.05), (0.71, 0.05), (0.71, 0.085), (0.705, 0.085),
                      (0.705, 0.11), (0.69, 0.11), (0.69, 0.085), (0.665, 0.085)], 0.04, M, drop=(15,))


@weapon
def precisione(G):
    """The sniper rifle, 1.25 m, read off its calco (2026-12-19): the long wooden stock to u 0.79 (butt to -0.12, the
    cheek riser to 0.04, the pistol grip to -0.09), the box magazine u 0.36-0.48, the receiver on top, the heavy
    barrel with its brake 1.17-1.25, the scope u 0.30-0.65 on one mount (objective bell to 0.125, turret to 0.13),
    the bipod folded under the fore-end u 0.72-0.90."""
    y = -0.011
    G.part('stock', [(0.0, -0.115), (0.03, -0.12), (0.06, -0.11), (0.18, -0.075), (0.21, -0.08), (0.25, -0.09),
                     (0.29, -0.08), (0.31, -0.03), (0.51, -0.03), (0.70, -0.015), (0.79, -0.01), (0.79, 0.04),
                     (0.30, 0.04), (0.25, 0.012), (0.215, 0.012), (0.20, 0.04), (0.085, 0.04), (0.06, 0.02),
                     (0.0, 0.015)], 0.05, W, y=y)
    G.box('mag', 0.36, 0.48, -0.08, -0.03, 0.035, M, y=y, drop=(2,))
    G.box('receiver', 0.30, 0.66, 0.04, 0.056, 0.036, M, y=y, drop=(0,))
    G.part('barrel', [(0.79, 0.015), (1.17, 0.015), (1.17, 0.01), (1.25, 0.01), (1.25, 0.055),
                      (1.17, 0.055), (1.17, 0.05), (0.79, 0.05)], 0.032, M, y=y, drop=(7,))
    G.box('mount', 0.40, 0.52, 0.056, 0.07, 0.024, M, y=y, drop=(0, 2))
    G.part('scope', [(0.30, 0.065), (0.30, 0.115), (0.36, 0.115), (0.37, 0.105), (0.44, 0.105), (0.44, 0.13),
                     (0.47, 0.13), (0.47, 0.105), (0.54, 0.105), (0.555, 0.125), (0.65, 0.125), (0.65, 0.065),
                     (0.555, 0.065), (0.54, 0.07), (0.37, 0.07), (0.36, 0.065)], 0.045, M, y=y)
    G.part('bipod', [(0.72, -0.012), (0.72, -0.05), (0.90, -0.05), (0.90, -0.02), (0.79, -0.012)], 0.07, M, y=y,
           drop=(4,))


@weapon
def esploratore(G):
    """The scout's rifle, 1.00 m, read off its calco (2026-12-19): the metal butt plate, the camouflaged stock and
    handguard in one to u 0.80 (butt to -0.115, the wrist dip, the receiver bed), the receiver on top u 0.32-0.60,
    the trigger guard, the curved magazine raked forward to -0.17, the scope u 0.32-0.60 on its mount, the barrel
    with the front sight at 0.96 and the brake."""
    y = -0.012
    G.box('butt', 0.0, 0.025, -0.115, 0.04, 0.056, M, y=y, drop=(1,))
    G.part('stock', [(0.025, -0.115), (0.075, -0.105), (0.20, -0.06), (0.25, -0.075), (0.285, -0.068),
                     (0.305, -0.025), (0.60, 0.0), (0.80, 0.005), (0.80, 0.09), (0.60, 0.09), (0.60, 0.075),
                     (0.32, 0.07), (0.30, 0.045), (0.25, 0.025), (0.225, 0.04), (0.025, 0.04)], 0.06, P, y=y,
           drop=(15,))
    G.box('receiver', 0.32, 0.60, 0.07, 0.092, 0.046, M, y=y, drop=(0,))
    G.box('guard', 0.35, 0.42, -0.055, -0.015, 0.02, M, y=y, drop=(2,))
    G.part('mag', [(0.46, -0.01), (0.535, -0.005), (0.578, -0.14), (0.552, -0.168), (0.50, -0.172), (0.47, -0.12)],
           0.03, M, y=y, drop=(0,))
    G.box('mount', 0.40, 0.50, 0.092, 0.112, 0.024, M, y=y, drop=(0, 2))
    G.part('scope', [(0.32, 0.11), (0.32, 0.165), (0.37, 0.16), (0.43, 0.16), (0.43, 0.172), (0.47, 0.172),
                     (0.47, 0.16), (0.53, 0.16), (0.54, 0.166), (0.60, 0.166), (0.60, 0.11), (0.54, 0.11),
                     (0.53, 0.115), (0.37, 0.115)], 0.045, M, y=y)
    G.part('barrel', [(0.80, 0.015), (0.925, 0.02), (0.925, 0.045), (1.0, 0.045), (1.0, 0.075), (0.975, 0.075),
                      (0.975, 0.105), (0.955, 0.105), (0.955, 0.075), (0.80, 0.08)], 0.032, M, y=y, drop=(9,))


@weapon
def recluta(G):
    """The recruit's old bolt rifle, 1.20 m, read off its calco (2026-12-19): the long wooden stock to the upper ring
    at u 0.83 (butt to -0.125, the wrist), the receiver with the rear sight u 0.66-0.75, the bolt handle out to +y
    at u 0.41, the fixed magazine with its trigger guard, the bare barrel to 1.20 with the lower band at 1.05 and the
    front sight at 1.17."""
    y = -0.02
    G.part('stock', [(0.0, -0.11), (0.03, -0.125), (0.21, -0.06), (0.27, -0.065), (0.30, -0.035), (0.34, -0.01),
                     (0.60, 0.005), (0.83, 0.025), (0.83, 0.085), (0.36, 0.08), (0.33, 0.065), (0.21, 0.05),
                     (0.03, 0.035), (0.0, 0.03)], 0.06, W, y=y)
    G.part('metal', [(0.36, 0.06), (0.63, 0.06), (0.63, 0.08), (0.83, 0.08), (0.83, 0.045), (1.15, 0.05),
                     (1.20, 0.065), (1.20, 0.095), (1.18, 0.095), (1.18, 0.125), (1.165, 0.125), (1.165, 0.098),
                     (0.75, 0.105), (0.75, 0.125), (0.66, 0.125), (0.66, 0.108), (0.36, 0.11)], 0.036, M, y=y,
           drop=(0, 1, 2))
    G.box('bolt', 0.40, 0.43, 0.04, 0.09, 0.054, M, y=0.027)
    G.part('mag', [(0.36, -0.005), (0.54, -0.005), (0.54, -0.03), (0.44, -0.05), (0.36, -0.045)], 0.03, M, y=y,
           drop=(0,))
    G.box('ring', 0.825, 0.85, 0.02, 0.105, 0.064, M, y=y)
    G.box('band', 1.03, 1.07, 0.03, 0.10, 0.05, M, y=y)


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for w in args[1:]:
            soldati.clear()
            G = load(w)
            WEAPONS[w](G)
            export(G)
