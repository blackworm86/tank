"""Our soldiers' bodies by hand over their Meshy models (2026-12-19), as the approved rifleman was made (9c458690):
Meshy's model is the tracing (calco), scaled to 1.79 m and grounded like the rifleman's; the game's skeleton in the
mannequin's A-pose (arms out 16 degrees) gives the limbs' lines; each piece is an 8-sided loft whose rings are measured
on the calco across the bone (`bone_rings`), or a ring stack / side prism with numbers read off the calco
(`measure`). The role's sheet (references/concepts/soldato_<role>/) only checks. Pieces are named for their bones
(soldato.py piece_weights), coloured with the palette's VC.<key> materials, flat, in the game's frame (front -Y).

In the live Blender (MCP): exec this file with sys.argv = ['blender'], then
    S = Soldier('mitragliere').load(); S.measure([...]); ROLES['mitragliere'](S); S.export()
Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/soldato_<role>.glb; soldato.py then binds it (recipe `mano`)."""
import os, sys, math, glob, tomllib
import numpy as np
import bpy, bmesh
from mathutils import Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
MODELLI = os.path.dirname(HERE)
sys.path.insert(0, MODELLI)
import costruisci as C                                             # noqa: E402

ROOT = C.ROOT
ARM_OUT_DEG = 16.0                  # soldato.py ARM_OUT_DEG: the mannequin's A-pose
K8 = 1 / math.cos(math.pi / 8)      # an 8-sided ring's corner radius for a given flat half-width


class Soldier:
    """One role: its calco, the skeleton in A-pose, the pieces built so far (collection SOLDATO)."""

    def __init__(self, role, skeleton='assets/models/soldier_rifle.glb'):
        self.role, self.id = role, 'soldato_' + role
        self.skeleton = skeleton
        with open(os.path.join(MODELLI, 'ricette', 'soldato_fuciliere.toml'), 'rb') as f:
            self.R = tomllib.load(f)                               # misura and scala_su: the rifleman's, 1.79 m

    # ---- the calco and the bones --------------------------------------------------------------------------------
    def meshy_path(self):
        g = sorted(glob.glob(os.path.join(ROOT, 'references', 'meshy', self.id, '*.glb')))
        if not g:
            raise FileNotFoundError('no Meshy model in references/meshy/%s/' % self.id)
        return g[-1]

    def load(self):
        """The calco, the A-pose skeleton and the point samples the sections are measured on."""
        cs = col('CALCO')
        keep = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=os.path.join(ROOT, self.skeleton))
        new = [o for o in bpy.data.objects if o not in keep]
        arm = next(o for o in new if o.type == 'ARMATURE')
        for o in new:
            if o is not arm:
                bpy.data.objects.remove(o, do_unlink=True)
        for c in list(arm.users_collection):
            c.objects.unlink(arm)
        cs.objects.link(arm)
        arm.animation_data_clear()
        a = a_pose(arm)
        self.B = {b.name: (np.array(b.head_local), np.array(b.tail_local)) for b in a.data.bones}
        bpy.data.objects.remove(arm, do_unlink=True)
        a.hide_viewport = True
        keep = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=self.meshy_path())
        new = [o for o in bpy.data.objects if o not in keep]
        ms = [o for o in new if o.type == 'MESH']
        deselect()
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
        cs.objects.link(src)
        self.scale = C.place(src, self.R)
        src.name = 'CALCO_' + self.role
        src.hide_select = True
        self.calco = src
        self.P = surface_points(src)
        col('SOLDATO')
        return self

    def section(self, p, d, u, slab=0.025, rmax=0.2, P=None):
        """The calco's section at p, square to d: centre offset and half extents along u and v = d x u."""
        P = self.P if P is None else P
        d = d / np.linalg.norm(d); u = u - d * np.dot(u, d); u /= np.linalg.norm(u); v = np.cross(d, u)
        q = P - p
        m = (np.abs(q @ d) < slab) & (np.linalg.norm(q - np.outer(q @ d, d), axis=1) < rmax)
        if m.sum() < 3:
            return None
        a = q[m] @ u; b = q[m] @ v
        return (a.min() + a.max()) / 2, (b.min() + b.max()) / 2, (a.max() - a.min()) / 2, (b.max() - b.min()) / 2, u, v

    def bone_rings(self, pts, ts, u0, k=1.0, slab=0.012, rmax=0.15, follow=0.0, minr=0.02, P=None):
        """Rings along the polyline pts at parameters ts (0..1): the centre on the line, pulled toward the calco's
        section centre by `follow`; radii from the calco times k."""
        pts = [np.array(p, float) for p in pts]
        L = np.cumsum([0] + [np.linalg.norm(b - a) for a, b in zip(pts, pts[1:])]); L /= L[-1]
        out = []
        for t in ts:
            i = min(np.searchsorted(L, t, side='right') - 1, len(pts) - 2)
            f = (t - L[i]) / (L[i + 1] - L[i]); p = pts[i] + (pts[i + 1] - pts[i]) * f
            s = self.section(p, pts[i + 1] - pts[i], np.array(u0, float), slab, rmax, P)
            if s is None:
                print('no section at', round(t, 3))
                continue
            cu, cv, ru, rv, u, v = s
            out.append((p + (u * cu + v * cv) * follow, u, v, max(ru * k, minr), max(rv * k, minr)))
        return out

    def measure(self, zs, xmax=0.22, xmin=0.0, slab=0.012, side=0):
        """The calco across x (half width) and y (front, back) at heights zs, inside xmin <= |x| < xmax (side +1 or
        -1: only that side): for the trunk's rings. Printed and returned as (z, half_x, y_front, y_back, x_centre)."""
        out = []
        for z in zs:
            x = self.P[:, 0]
            m = (np.abs(self.P[:, 2] - z) < slab) & (np.abs(x) < xmax) & (np.abs(x) >= xmin)
            if side:
                m &= x * side > 0
            q = self.P[m]
            if len(q) < 3:
                print('z %.3f: nothing' % z); continue
            r = (round(z, 3), round((q[:, 0].max() - q[:, 0].min()) / 2, 3), round(q[:, 1].min(), 3),
                 round(q[:, 1].max(), 3), round((q[:, 0].max() + q[:, 0].min()) / 2, 3))
            print('z %.3f  half-x %.3f  y %.3f..%.3f  x0 %.3f' % r)
            out.append(r)
        return out

    def tris(self):
        return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in col('SOLDATO').objects)

    def export(self):
        """The pieces, flat, as tools/asset-pipeline/modelli/mano/soldato_<role>.glb (soldato.py weights them)."""
        deselect()
        for o in col('SOLDATO').objects:
            for p in o.data.polygons:
                p.use_smooth = False
            o.select_set(True)
        path = os.path.join(MODELLI, 'mano', self.id + '.glb')
        bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_selection=True, export_cameras=False,
                                  export_lights=False)
        print('SOLDATI', self.id, self.tris(), 'triangles ->', os.path.relpath(path, ROOT))
        return path


# ---- pieces ---------------------------------------------------------------------------------------------------------
def clear():
    """An empty scene, without reloading the file (which loses the context the glTF importer needs)."""
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for c in list(bpy.data.collections):
        bpy.data.collections.remove(c)
    for blocks in (bpy.data.meshes, bpy.data.armatures, bpy.data.actions):
        for b in list(blocks):
            if b.users == 0:
                blocks.remove(b)


def col(n):
    c = bpy.data.collections.get(n) or bpy.data.collections.new(n)
    if c.name not in bpy.context.scene.collection.children:
        bpy.context.scene.collection.children.link(c)
    return c


def deselect():
    for o in bpy.context.view_layer.objects:
        if o is not None:
            o.select_set(False)


def new_obj(name):
    if name in bpy.data.objects:
        bpy.data.objects.remove(bpy.data.objects[name], do_unlink=True)
    me = bpy.data.meshes.new(name); o = bpy.data.objects.new(name, me); col('SOLDATO').objects.link(o)
    return o, me


def finish(o, me, bm, key):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat(key, 'noi'))
    return o


def loft(name, rings, key, n=8, caps=(True, True)):
    """rings [(centre, u, v, ru, rv)] -> a closed tube of n sides with flat caps."""
    o, me = new_obj(name)
    bm = bmesh.new(); R = []
    for c, u, v, ru, rv in rings:
        R.append([bm.verts.new(tuple(np.asarray(c) + u * ru * math.cos(2 * math.pi * (k + 0.5) / n)
                                     + v * rv * math.sin(2 * math.pi * (k + 0.5) / n))) for k in range(n)])
    for a, b in zip(R, R[1:]):
        for k in range(n):
            bm.faces.new([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]])
    if caps[0]:
        bm.faces.new(list(reversed(R[0])))
    if caps[1]:
        bm.faces.new(R[-1])
    return finish(o, me, bm, key)


EX, EY, EZ = np.array([1., 0, 0]), np.array([0, 1., 0]), np.array([0, 0, 1.])


def ring(z, xh, yf, yb, x0=0.0):
    """A horizontal 8-sided ring whose flats touch x = x0 +- xh and y = yf, yb."""
    return (np.array([x0, (yf + yb) / 2, z]), EX, EY, xh * K8, (yb - yf) / 2 * K8)


def stack(name, rows, key, n=8):
    """A trunk-like loft of horizontal rings: rows [(z, half_x, y_front, y_back[, x0])]."""
    return loft(name, [ring(*r) for r in rows], key, n)


def prism_x(name, prof, x0, w, key):
    """A side profile [(y, z)] extruded across x from x0 - w to x0 + w."""
    return prism(name, [(x0 - w, y, z) for y, z in prof], [(x0 + w, y, z) for y, z in prof], key)


def prism_y(name, prof, y0, w, key):
    """A front profile [(x, z)] extruded along y from y0 - w to y0 + w."""
    return prism(name, [(x, y0 - w, z) for x, z in prof], [(x, y0 + w, z) for x, z in prof], key)


def prism(name, A, Bv, key):
    o, me = new_obj(name)
    bm = bmesh.new(); n = len(A)
    a = [bm.verts.new(p) for p in A]; b = [bm.verts.new(p) for p in Bv]
    bm.faces.new(a); bm.faces.new(list(reversed(b)))
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new([a[i], a[j], b[j], b[i]])
    return finish(o, me, bm, key)


def box(name, lo, hi, key):
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    return prism_x(name, [(y0, z0), (y1, z0), (y1, z1), (y0, z1)], (x0 + x1) / 2, (x1 - x0) / 2, key)


def strap(name, path, w, t, key, normal=(0, -1.0, 0)):
    """A flat band of width w and thickness t along a polyline (a bandolier, a sling): its width lies square to
    `normal` (default facing -y: the band lies on the chest)."""
    nrm = np.array(normal, float)
    pts = [np.array(p, float) for p in path]
    rings = []
    for i, p in enumerate(pts):
        d = pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]; d /= np.linalg.norm(d)
        u = np.cross(nrm, d); u /= np.linalg.norm(u)                 # across the band
        v = np.cross(d, u)                                             # its thickness
        rings.append((p, u, v, w / 2 * math.sqrt(2), t / 2 * math.sqrt(2)))
    return loft(name, rings, key, n=4)


def body_out(p, lo=1.0, hi=1.25, y0=0.02):
    """The body's outward direction at p: away from the spine's line (x 0, y y0) at p's height held between lo and hi,
    so over the shoulders it turns up."""
    q = np.array(p, float) - np.array([0.0, y0, min(max(p[2], lo), hi)])
    return q / np.linalg.norm(q)


def cartridge_belt(name, path, n, length, w, t, key='brass', link='gunmetal', normal=body_out, link_w=0.03):
    """A belt of rounds along a polyline: a dark link strap with n cartridges standing across it, each `length` long
    across the belt, `w` wide along it, `t` out from the body (`normal`, a direction or a function of the point: a belt
    the filter reads as brass, not a flat ribbon). One object, two materials."""
    nrm_at = normal if callable(normal) else (lambda p, n0=np.array(normal, float) / np.linalg.norm(normal): n0)
    pts = [np.array(p, float) for p in path]
    seg = np.cumsum([0] + [np.linalg.norm(b - a) for a, b in zip(pts, pts[1:])])
    o, me = new_obj(name)
    bm = bmesh.new()

    def frame(s):
        i = min(np.searchsorted(seg, s, side='right') - 1, len(pts) - 2)
        f = (s - seg[i]) / (seg[i + 1] - seg[i]); p = pts[i] + (pts[i + 1] - pts[i]) * f
        d = pts[i + 1] - pts[i]; d /= np.linalg.norm(d)
        u = np.cross(nrm_at(p), d); u /= np.linalg.norm(u)
        return p, d, u, np.cross(d, u)

    # a cuboid's faces: the two ends along the belt, the two edges across it, the side on the body, the side out
    ENDS, EDGE_IN, EDGE_OUT, BACK, OUT = ((0, 1, 3, 2), (4, 6, 7, 5)), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)

    def cuboid(c, ax, mi, faces):
        vs = [bm.verts.new(tuple(c + sx * ax[0] + sy * ax[1] + sz * ax[2]))
              for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
        for q in faces:
            f = bm.faces.new([vs[k] for k in q]); f.material_index = mi
    # the link strap: short boxes chained along the path, on the body side of the cartridges
    for a, b in zip(pts, pts[1:]):
        c = (a + b) / 2; d = b - a; L = np.linalg.norm(d); d /= L
        u = np.cross(nrm_at(c), d); u /= np.linalg.norm(u); v = np.cross(d, u)
        cuboid(c + u * (length / 2 - link_w / 2), (d * L / 2, u * link_w / 2, v * t * 0.35), 1, (OUT, EDGE_OUT))
    for k in range(n):
        p, d, u, v = frame(seg[-1] * (k + 0.5) / n)
        cuboid(p, (d * w / 2, u * length / 2, v * t / 2), 0, ENDS + (EDGE_IN, EDGE_OUT, OUT))
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat(key, 'noi')); me.materials.append(C.colour_mat(link, 'noi'))
    return o


# ---- helpers ---------------------------------------------------------------------------------------------------------
def a_pose(arm):
    """A copy of the skeleton whose rest pose has the arms swung out like the mannequin's (soldato.py a_pose_copy)."""
    b = arm.copy(); b.data = arm.data.copy(); b.name = 'A_POSE'; b.animation_data_clear()
    col('CALCO').objects.link(b)
    deselect(); bpy.context.view_layer.objects.active = b; b.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    eb = b.data.edit_bones
    for side, sign in (('L', -1), ('R', 1)):
        pivot = eb['upperarm.' + side].head.copy()
        rot = Matrix.Rotation(math.radians(ARM_OUT_DEG) * sign, 3, 'Y')
        for n in ('upperarm', 'forearm', 'hand'):
            e = eb[n + '.' + side]
            e.head = pivot + rot @ (e.head - pivot); e.tail = pivot + rot @ (e.tail - pivot)
    bpy.ops.object.mode_set(mode='OBJECT')
    return b


def surface_points(o, n=200000):
    """Points spread evenly over the mesh's surface (its vertices alone leave holes in big flat faces)."""
    me = o.data; me.calc_loop_triangles()
    V = np.array([tuple(v.co) for v in me.vertices]); T = np.array([tuple(t.vertices) for t in me.loop_triangles])
    A = V[T]
    area = np.linalg.norm(np.cross(A[:, 1] - A[:, 0], A[:, 2] - A[:, 0]), axis=1) / 2
    rng = np.random.default_rng(1)
    idx = rng.choice(len(T), n, p=area / area.sum())
    r1 = np.sqrt(rng.random(n)); r2 = rng.random(n)
    return A[idx, 0] * (1 - r1)[:, None] + A[idx, 1] * (r1 * (1 - r2))[:, None] + A[idx, 2] * (r1 * r2)[:, None]


# ---- the roles: each measured on its calco ----------------------------------------------------------------------------
ROLES = {}


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


def legs(S, key='uniform2', ts=(0.0, 0.25, 0.42, 0.5, 0.6, 0.8, 1.0), follow=0.5, k=1.0):
    """The trouser legs on the thigh and shin, measured on each side's half of the calco (the rifleman's way)."""
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[(S.P[:, 0] * sx > 0.012) & (np.abs(S.P[:, 0]) < 0.3)]
        hip, knee, ank = S.B['thigh.' + side][0], S.B['shin.' + side][0], S.B['shin.' + side][1]
        pts = [hip + (knee - hip) * 0.1, knee, knee + (ank - knee) * 0.7]
        loft('LEG.' + side, S.bone_rings(pts, ts, (1, 0, 0), k=k, follow=follow, rmax=0.16, P=P), key)


def arms(S, key='uniform', ts=(0.08, 0.25, 0.45, 0.52, 0.65, 0.85, 1.0), follow=0.8, k=1.0, xmin=0.16):
    """The sleeves on the upper arm and forearm, measured on the calco's arm (outside |x| > xmin)."""
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > xmin]
        sh, el, wr = S.B['upperarm.' + side][0], S.B['forearm.' + side][0], S.B['forearm.' + side][1]
        loft('ARM.' + side, S.bone_rings([sh, el, wr], ts, (0, 1, 0), k=k, follow=follow, rmax=0.11, P=P), key)


def hands(S, rings=((0.0, 0.045, 0.038), (0.06, 0.056, 0.036), (0.115, 0.052, 0.032), (0.15, 0.04, 0.026)),
          wrist_x=0.383, wrist_z=0.87):
    """The hands: 6-sided mitts down the hand bone from the wrist (the rifleman's sizes)."""
    for side, sx in (('L', 1), ('R', -1)):
        wr, tip = S.B['hand.' + side]
        d = (tip - wr) / np.linalg.norm(tip - wr)
        v = EX * sx; v = v - d * np.dot(v, d); v /= np.linalg.norm(v)
        u = np.cross(d, v)
        c0 = np.array([wrist_x * sx, 0.008, wrist_z])
        loft('HAND.' + side, [(c0 + d * t, u, v, ru, rv) for t, ru, rv in rings], 'skin', n=6)


def boots(S, prof, x0, w, key='boot'):
    for side, sx in (('L', 1), ('R', -1)):
        prism_x('BOOT.' + side, prof, x0 * sx, w, key)


@role
def build_mitragliere(S):
    """The machine gunner (catalogo.toml soldato_mitragliere): broad, a big pack, the ammunition belt from the right
    shoulder to the left hip, the gunmetal ammunition box at the left hip (pipeline 6: gunmetal on the weapon and the
    box). Numbers read off the calco's sections (S.measure, 2026-12-19)."""
    legs(S)
    # boots: the calco's sole runs y -0.15..0.14, its shaft to 0.30; the feet stand at x 0.16 (the bones at 0.10)
    boots(S, [(0.145, 0.0), (-0.155, 0.0), (-0.16, 0.06), (-0.075, 0.11), (-0.05, 0.30), (0.15, 0.30), (0.15, 0.12)],
          0.15, 0.068)
    # the trunk: broad (the calco 0.40 across at the chest against the rifleman's 0.38), the jacket to the hips
    stack('TORSO', [(0.80, 0.195, -0.135, 0.15), (0.92, 0.19, -0.13, 0.15), (1.05, 0.19, -0.145, 0.16),
                    (1.22, 0.205, -0.155, 0.165), (1.34, 0.215, -0.135, 0.15), (1.43, 0.16, -0.075, 0.11)], 'uniform')
    stack('BELT', [(0.93, 0.198, -0.14, 0.158), (0.99, 0.197, -0.145, 0.162)], 'webbing')
    arms(S)
    hands(S)
    # head and helmet: the calco's helmet 0.28 across, its brim at 1.56
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    # the helmet olive as on the sheet (director 2026-12-19), the uniform's darker tone
    stack('HELMET', [(1.585, 0.152, -0.158, 0.172), (1.62, 0.147, -0.15, 0.165), (1.70, 0.134, -0.14, 0.155),
                     (1.765, 0.106, -0.112, 0.13), (1.80, 0.05, -0.05, 0.07)], 'uniform2')
    # the big pack: the calco's 0.30 across, y 0.21..0.32, z 1.04..1.42, set on the back
    prism_x('PACK', [(0.13, 1.00), (0.32, 1.03), (0.335, 1.33), (0.30, 1.44), (0.13, 1.44)], 0.0, 0.165, 'webbing')
    # the ammunition box at the left hip: the calco's x 0.19..0.28, y -0.11..0.22, z 0.77..1.0; made thicker so its top
    # reads as a gunmetal patch (L3)
    box('AMMO', (0.19, -0.10, 0.75), (0.33, 0.20, 1.00), 'gunmetal')
    # the belt of rounds from the right shoulder over the chest to the left hip: brass cartridges standing on a dark
    # link strap (director 2026-12-19: the rounds must show, not a flat yellow band), 0.13 across so the filter keeps it
    # it runs over the right shoulder's top, where the camera looks (L9), and the cartridges stand close (brass most of
    # the belt) so the filter's blocks keep it
    cartridge_belt('BANDOLIER', [(-0.15, 0.10, 1.40), (-0.155, 0.0, 1.445), (-0.14, -0.125, 1.40), (-0.11, -0.168, 1.31),
                                 (0.0, -0.172, 1.18), (0.12, -0.162, 1.05), (0.2, -0.135, 0.98)], 15, 0.15, 0.038, 0.045)
    # the role's mark seen from above (L9): a second gunmetal ammunition box strapped on top of the pack
    box('CRATE', (-0.13, 0.15, 1.44), (0.13, 0.32, 1.56), 'gunmetal')


def rocket(name, x, y, z0, z1, r=0.042):
    """A spare rocket standing in the pack: a gunmetal tail tube with four fins from z0, a bare-steel ogive warhead
    (its widest ring at 30% up the head) ending in a point at z1 (catalogo.toml: «light bare-steel warheads»)."""
    zt = z0 + (z1 - z0) * 0.45                                         # where the tube meets the warhead
    stack(name + '_TUBE', [(z0, 0.02, y - 0.02, y + 0.02, x), (zt, 0.02, y - 0.02, y + 0.02, x)], 'gunmetal')
    for k, (dx, dy) in enumerate(((1, 0), (0, 1), (-1, 0), (0, -1))):
        a, b = 0.018, 0.05
        prof = [(0, z0), (b, z0), (b * 0.5, z0 + 0.09), (0, z0 + 0.11)]
        if dx:
            prism_y('%s_FIN%d' % (name, k), [(x + dx * (a + p), q) for p, q in prof], y, 0.004, 'gunmetal')
        else:
            prism_x('%s_FIN%d' % (name, k), [(y + dy * (a + p), q) for p, q in prof], x, 0.004, 'gunmetal')
    h = z1 - zt
    stack(name + '_HEAD', [(zt, r * 0.75, y - r * 0.75, y + r * 0.75, x), (zt + h * 0.3, r, y - r, y + r, x),
                           (zt + h * 0.7, r * 0.7, y - r * 0.7, y + r * 0.7, x), (z1, 0.004, y - 0.004, y + 0.004, x)],
          'bare')


@role
def build_anticarro(S):
    """The anti-tank soldier (catalogo.toml soldato_anticarro): olive fatigues, an olive helmet, a plate vest over the
    jacket, a pack with two spare rockets whose bare-steel warheads stand up beside the head, the role's mark from the
    side and from above (L9). Numbers read off the calco's sections (S.measure, 2026-12-19); the head and the helmet are
    the machine gunner's (the same skeleton, the calco's helmet 2 cm lower)."""
    legs(S)
    # boots: the calco's sole y -0.144..0.13, the shaft to 0.32 (y -0.026..0.145), the feet at x 0.156
    boots(S, [(0.13, 0.0), (-0.145, 0.0), (-0.15, 0.06), (-0.07, 0.11), (-0.04, 0.32), (0.145, 0.32), (0.14, 0.12)],
          0.155, 0.07)
    # the trunk: the jacket's skirt flares to 0.20 at 0.82, the waist 0.17 at 1.0, the chest 0.20 under the vest
    stack('TORSO', [(0.80, 0.196, -0.128, 0.15), (0.90, 0.186, -0.121, 0.155), (1.02, 0.172, -0.12, 0.15),
                    (1.22, 0.19, -0.12, 0.15), (1.34, 0.205, -0.10, 0.145), (1.43, 0.16, -0.065, 0.11)], 'uniform')
    stack('BELT', [(0.93, 0.19, -0.127, 0.16), (0.98, 0.186, -0.13, 0.16)], 'webbing')
    # the plate vest: the calco's front at y -0.132 from 0.98 to 1.26, falling back to -0.07 at the collar
    stack('VEST', [(0.985, 0.18, -0.137, 0.163), (1.12, 0.188, -0.137, 0.165), (1.26, 0.20, -0.133, 0.165),
                   (1.36, 0.20, -0.105, 0.157), (1.42, 0.17, -0.08, 0.13)], 'uniform2')
    arms(S)
    hands(S)
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    stack('HELMET', [(1.585, 0.152, -0.158, 0.172), (1.62, 0.147, -0.15, 0.165), (1.70, 0.134, -0.14, 0.155),
                     (1.765, 0.106, -0.112, 0.13), (1.80, 0.05, -0.05, 0.07)], 'uniform2')
    # the pack: the calco's 0.30 across, y 0.17..0.31, z 1.03..1.42, its flap over the top
    prism_x('PACK', [(0.15, 1.01), (0.305, 1.03), (0.32, 1.30), (0.31, 1.42), (0.15, 1.42)], 0.0, 0.15, 'webbing')
    prism_x('FLAP', [(0.145, 1.30), (0.325, 1.27), (0.33, 1.43), (0.145, 1.43)], 0.0, 0.135, 'uniform2')
    # the straps from the pack over the shoulders down to the vest
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.16, 1.38), (0.13 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.09, 1.40), (0.14 * sx, -0.14, 1.30)],
              0.045, 0.012, 'webbing', normal=(0, 0, 1))
    # two spare rockets, the calco's x +-0.11 at y 0.216, out of the pack's top; their warheads 0.12 wide and up to
    # 1.92 so the filter keeps two light points beside the helmet, from the side and from above
    for sx in (1, -1):
        rocket("ROCKET." + ("L" if sx > 0 else "R"), 0.12 * sx, 0.225, 1.36, 1.92, r=0.06)


def armbands(S, key='white', ts=(0.28, 0.52), k=1.1):
    """A band round each upper arm (the medic's), a little proud of the sleeve, measured on the calco's arm."""
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > 0.16]
        sh, el = S.B['upperarm.' + side][0], S.B['forearm.' + side][0]
        loft('ARMBAND.' + side, S.bone_rings([sh, el], ts, (0, 1, 0), k=k, follow=0.8, rmax=0.11, P=P), key)


@role
def build_medico(S):
    """The medic (catalogo.toml soldato_medico): olive fatigues under a plate vest as the anti-tank man's, a white helmet,
    a white band round each upper arm, a white medical pack with a red cross on its back and on its top, seen from the
    side and from above (L9). Numbers read off the calco's sections (S.measure, 2026-12-19); head and helmet sizes as
    the machine gunner's (the calco's helmet 0.29 across, its top at 1.79)."""
    legs(S)
    # boots: the calco's sole y -0.15..0.13, the shaft to 0.32 (y -0.034..0.143), the feet at x 0.155
    boots(S, [(0.13, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.075, 0.11), (-0.045, 0.32), (0.145, 0.32), (0.14, 0.12)],
          0.155, 0.07)
    stack('TORSO', [(0.80, 0.198, -0.14, 0.15), (0.90, 0.19, -0.133, 0.16), (1.02, 0.172, -0.13, 0.15),
                    (1.22, 0.19, -0.125, 0.15), (1.34, 0.205, -0.105, 0.145), (1.43, 0.16, -0.065, 0.11)], 'uniform')
    stack('BELT', [(0.93, 0.19, -0.137, 0.16), (0.98, 0.186, -0.14, 0.16)], 'webbing')
    # the plate vest: the calco's front at y -0.145 from 1.0 to 1.24, back to -0.10 at 1.36
    stack('VEST', [(0.985, 0.18, -0.15, 0.163), (1.12, 0.188, -0.15, 0.165), (1.25, 0.20, -0.14, 0.165),
                   (1.36, 0.20, -0.108, 0.157), (1.42, 0.17, -0.08, 0.13)], 'uniform2')
    arms(S)
    armbands(S)
    hands(S)
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    stack('HELMET', [(1.585, 0.152, -0.158, 0.172), (1.62, 0.147, -0.15, 0.165), (1.70, 0.134, -0.14, 0.155),
                     (1.765, 0.106, -0.112, 0.13), (1.80, 0.05, -0.05, 0.07)], 'white')
    # the medical pack: the calco's 0.33 across, y 0.15..0.33, z 1.02..1.46
    prism_x('PACK', [(0.15, 1.02), (0.32, 1.04), (0.33, 1.40), (0.31, 1.46), (0.15, 1.46)], 0.0, 0.16, 'white')
    # the red cross on its back (0.22 across, arms 0.075 wide) and on its top, where the camera looks down
    box('CROSS_V', (-0.0375, 0.33, 1.13), (0.0375, 0.34, 1.35), 'red')
    box('CROSS_H', (-0.11, 0.33, 1.2025), (0.11, 0.34, 1.2775), 'red')
    box('CROSS_TV', (-0.035, 0.165, 1.46), (0.035, 0.305, 1.47), 'red')
    box('CROSS_TH', (-0.1, 0.2, 1.46), (0.1, 0.27, 1.47), 'red')
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.16, 1.38), (0.13 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.10, 1.40), (0.14 * sx, -0.155, 1.30)],
              0.045, 0.012, 'webbing', normal=(0, 0, 1))

@role
def build_geniere(S):
    """The engineer (catalogo.toml soldato_geniere): olive fatigues under the plate vest, a light bare-steel helmet with
    a welding visor raised on its front, a big light bare-steel tool box on the back as a pack, a short shovel strapped
    across it (a darker steel blade, a wooden haft), seen from the side and from above (L9). Numbers read off the calco's
    sections (S.measure, 2026-12-19): the visor stands out to y -0.205 at 1.64..1.74, the box 0.33 across, y 0.15..0.35,
    z 1.0..1.46."""
    legs(S)
    boots(S, [(0.13, 0.0), (-0.145, 0.0), (-0.15, 0.06), (-0.07, 0.11), (-0.04, 0.32), (0.145, 0.32), (0.14, 0.12)],
          0.155, 0.07)
    stack('TORSO', [(0.80, 0.196, -0.13, 0.15), (0.90, 0.188, -0.125, 0.155), (1.02, 0.172, -0.125, 0.15),
                    (1.22, 0.19, -0.122, 0.15), (1.34, 0.205, -0.10, 0.145), (1.43, 0.16, -0.065, 0.11)], 'uniform')
    stack('BELT', [(0.93, 0.19, -0.132, 0.16), (0.98, 0.186, -0.135, 0.16)], 'webbing')
    stack('VEST', [(0.985, 0.18, -0.142, 0.163), (1.12, 0.188, -0.142, 0.165), (1.25, 0.20, -0.132, 0.165),
                   (1.36, 0.20, -0.08, 0.157), (1.42, 0.17, -0.065, 0.13)], 'uniform2')
    arms(S)
    hands(S)
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    stack('HELMET', [(1.585, 0.152, -0.158, 0.172), (1.62, 0.147, -0.15, 0.165), (1.70, 0.134, -0.14, 0.155),
                     (1.765, 0.106, -0.112, 0.13), (1.80, 0.05, -0.05, 0.07)], 'bare')
    # the welding visor raised on the helmet's front: a dark plate tipped up, its window a dark glass strip
    prism_x('VISOR', [(-0.14, 1.63), (-0.20, 1.655), (-0.215, 1.745), (-0.15, 1.75)], 0.0, 0.1, 'gunmetal')
    prism_x('VISOR_GLASS', [(-0.203, 1.675), (-0.218, 1.677), (-0.226, 1.725), (-0.211, 1.723)], 0.0, 0.06, 'glass')
    # the tool box on the back
    prism_x('PACK', [(0.15, 1.00), (0.335, 1.00), (0.35, 1.06), (0.35, 1.46), (0.15, 1.46)], 0.0, 0.165, 'bare')
    # the shovel across the box's back: the blade low on his right, the haft up past the box's top on his left, its
    # grip over the box where the camera looks down (L9); the box's dark carrying handle beside it
    box('SHOVEL_GRIP', (0.07, 0.35, 1.475), (0.16, 0.38, 1.51), 'wood')
    strap('SHOVEL_HAFT', [(0.115, 0.364, 1.49), (-0.02, 0.364, 1.29)], 0.034, 0.024, 'wood', normal=(0, 1, 0))
    prism_y('SHOVEL_BLADE', [(-0.005, 1.325), (0.035, 1.295), (-0.04, 1.16), (-0.095, 1.13), (-0.11, 1.19),
                             (-0.06, 1.27)], 0.36, 0.008, 'steel')
    box('HANDLE', (-0.09, 0.225, 1.46), (0.05, 0.265, 1.485), 'gunmetal')
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.16, 1.38), (0.13 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.09, 1.40), (0.14 * sx, -0.145, 1.30)],
              0.045, 0.012, 'webbing', normal=(0, 0, 1))

def fringe(name, c, u, v, ru, rv, down, n, length, w, key, out=0.035, t=0.008, phase=0.0):
    """A ghillie suit's ragged fringe: n thin triangular tabs round the ring (centre c, axes u, v, radii ru, rv), each
    hanging `length` along `down` and leaning `out` away from the ring, `w` wide at its root; lengths vary by a fixed
    pattern so the edge is ragged (one object)."""
    o, me = new_obj(name)
    bm = bmesh.new()
    c, u, v, down = (np.asarray(x, float) for x in (c, u, v, down))
    for k in range(n):
        a = 2 * math.pi * (k + phase) / n
        p = c + u * ru * math.cos(a) + v * rv * math.sin(a)
        nrm = u * math.cos(a) / max(ru, 1e-3) + v * math.sin(a) / max(rv, 1e-3); nrm /= np.linalg.norm(nrm)
        tan = np.cross(down, nrm); tan /= np.linalg.norm(tan)
        L = length * (0.7, 1.0, 0.85, 1.15, 0.75)[k % 5]
        tip = p + down * L + nrm * out
        tri = [p - tan * w / 2, p + tan * w / 2, tip + tan * w * 0.1]
        A = [bm.verts.new(tuple(q - nrm * t / 2)) for q in tri]
        B = [bm.verts.new(tuple(q + nrm * t / 2)) for q in tri]
        bm.faces.new(A); bm.faces.new(list(reversed(B)))
        for i in range(3):
            j = (i + 1) % 3
            bm.faces.new([A[i], A[j], B[j], B[i]])
    return finish(o, me, bm, key)


def limb_fringe(S, name, bone, ts, radius, length, n, key, w=0.05):
    """Fringes round a limb at fractions ts down the bone (both sides), hanging toward the bone's end."""
    for side in ('L', 'R'):
        h, tl = S.B[bone + '.' + side]
        d = (tl - h) / np.linalg.norm(tl - h)
        u = np.cross(d, EZ if abs(d[2]) < 0.9 else EX); u /= np.linalg.norm(u); v = np.cross(d, u)
        for i, tt in enumerate(ts):
            fringe('%s%d.%s' % (name, i, side), h + (tl - h) * tt, u, v, radius, radius,
                   d * 0.6 + np.array([0, 0, -0.4]), n, length, w, key, out=0.02, phase=0.5 * i)


@role
def build_cecchino(S):
    """The sniper (catalogo.toml soldato_cecchino): a straw-coloured ghillie suit (canvas, the palette's lightest
    straw; the hood and some fringes khaki) with a hood, big ragged
    fringes on the shoulders, the back, the hips, the arms and the legs that break the outline, a few large olive
    patches (on the shoulders, seen from above, L9), olive boots. Numbers read off the calco's sections (S.measure,
    2026-12-19): the suit 0.46 across at the chest and deep to y 0.23 at the back, the hood hanging back to y 0.2."""
    legs(S, key='canvas', k=1.06)
    boots(S, [(0.13, 0.0), (-0.155, 0.0), (-0.16, 0.06), (-0.075, 0.11), (-0.05, 0.32), (0.155, 0.32), (0.14, 0.12)],
          0.155, 0.075, key='ghillie2')
    stack('TORSO', [(0.76, 0.222, -0.15, 0.2), (0.90, 0.214, -0.15, 0.209), (1.05, 0.212, -0.145, 0.222),
                    (1.22, 0.216, -0.147, 0.228), (1.34, 0.216, -0.11, 0.215), (1.44, 0.18, -0.077, 0.18)], 'canvas')
    arms(S, key='canvas', k=1.12)
    hands(S)
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    # the hood: open in front of the face (its front at y -0.085 where the face stands out to -0.11), its peak over
    # the brow, hanging back to y 0.2
    stack('HOOD', [(1.43, 0.18, -0.07, 0.19), (1.50, 0.165, -0.085, 0.205), (1.60, 0.155, -0.088, 0.195),
                   (1.67, 0.142, -0.12, 0.172), (1.73, 0.118, -0.125, 0.15), (1.79, 0.045, -0.05, 0.07)], 'khaki')
    # the olive patches: on each shoulder's top (seen from above), on the chest, the back and the knees
    for sx, side in ((1, 'L'), (-1, 'R')):
        box('PATCH_SH.' + side, (min(0.11 * sx, 0.21 * sx), -0.07, 1.40), (max(0.11 * sx, 0.21 * sx), 0.10, 1.452),
            'uniform2')
        box('PATCH_KNEE.' + side, (min(0.07 * sx, 0.17 * sx), -0.105, 0.47), (max(0.07 * sx, 0.17 * sx), -0.085, 0.58),
            'uniform2')
    box('PATCH_CHEST', (0.03, -0.158, 1.10), (0.15, -0.146, 1.22), 'uniform2')
    box('PATCH_BACK', (-0.06, 0.224, 1.12), (0.13, 0.236, 1.30), 'uniform2')
    # the ragged fringes: at the jacket's hem, round the waist, the yoke over the shoulders and the hood's edge
    fringe('FRINGE_HEM', (0, 0.025, 0.80), EX, EY, 0.232, 0.19, (0, 0, -1), 16, 0.09, 0.06, 'khaki')
    fringe('FRINGE_MID', (0, 0.035, 1.06), EX, EY, 0.225, 0.195, (0, 0, -1), 14, 0.08, 0.06, 'ghillie', phase=0.5)
    fringe('FRINGE_TOP', (0, 0.05, 1.36), EX, EY, 0.225, 0.175, (0, 0, -1), 16, 0.10, 0.07, 'khaki', out=0.045)
    fringe('FRINGE_HOOD', (0, 0.06, 1.62), EX, EY, 0.158, 0.15, (0, 0, -1), 10, 0.07, 0.05, 'ghillie', out=0.03,
           phase=0.3)
    limb_fringe(S, 'FRINGE_ARM', 'upperarm', (0.35, 0.8), 0.07, 0.08, 6, 'khaki')
    limb_fringe(S, 'FRINGE_FARM', 'forearm', (0.45,), 0.06, 0.07, 6, 'ghillie')
    limb_fringe(S, 'FRINGE_LEG', 'thigh', (0.45, 0.95), 0.095, 0.08, 7, 'khaki')

@role
def build_esploratore(S):
    """The scout (catalogo.toml soldato_esploratore): olive fatigues, a wide-brimmed khaki boonie hat (a big flat disc
    seen from above, L9), a khaki light vest over the shoulders, a small low olive pack, gunmetal binoculars on the
    chest. Numbers read off the calco's sections (S.measure, 2026-12-19): the brim 0.39 across at 1.61, the crown to
    1.79, the binoculars out to y -0.20 at 1.14..1.30, the pack y 0.15..0.33, z 1.07..1.44."""
    legs(S)
    boots(S, [(0.13, 0.0), (-0.145, 0.0), (-0.15, 0.06), (-0.07, 0.11), (-0.04, 0.32), (0.145, 0.32), (0.14, 0.12)],
          0.155, 0.07)
    stack('TORSO', [(0.80, 0.196, -0.125, 0.15), (0.90, 0.186, -0.12, 0.155), (1.02, 0.172, -0.118, 0.15),
                    (1.22, 0.19, -0.118, 0.15), (1.34, 0.205, -0.10, 0.145), (1.43, 0.16, -0.065, 0.11)], 'uniform')
    stack('BELT', [(0.93, 0.19, -0.127, 0.16), (0.98, 0.186, -0.13, 0.16)], 'webbing')
    # the light vest: open at the collar, the calco's front at y -0.125 from 1.0 to 1.30
    stack('VEST', [(1.00, 0.18, -0.132, 0.162), (1.14, 0.188, -0.132, 0.165), (1.27, 0.20, -0.126, 0.165),
                   (1.36, 0.20, -0.10, 0.157), (1.42, 0.17, -0.075, 0.13)], 'khaki')
    arms(S)
    hands(S)
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    # the boonie hat: the brim sloping down to its edge, the crown, an olive band
    stack('HAT_BRIM', [(1.585, 0.20, -0.205, 0.195), (1.62, 0.155, -0.16, 0.15)], 'khaki', n=12)
    stack('HAT', [(1.60, 0.118, -0.125, 0.115), (1.72, 0.11, -0.115, 0.11), (1.775, 0.09, -0.095, 0.09),
                  (1.795, 0.05, -0.055, 0.05)], 'khaki')
    stack('HAT_BAND', [(1.625, 0.121, -0.128, 0.118), (1.655, 0.119, -0.126, 0.116)], 'uniform2')
    # the binoculars hanging on the chest: two barrels and their bridge
    for sx in (1, -1):
        stack('BINO.' + ('L' if sx > 0 else 'R'), [(1.14, 0.034, -0.2, -0.135, 0.05 * sx),
                                                   (1.27, 0.03, -0.192, -0.135, 0.05 * sx)], 'gunmetal')
    box('BINO_BRIDGE', (-0.03, -0.185, 1.20), (0.03, -0.145, 1.25), 'gunmetal')
    strap('BINO_STRAP', [(-0.07, -0.16, 1.26), (-0.09, -0.11, 1.40), (0.0, -0.06, 1.445), (0.09, -0.11, 1.40),
                         (0.07, -0.16, 1.26)], 0.018, 0.006, 'webbing', normal=(0, -1, 0))
    # the small low pack
    prism_x('PACK', [(0.15, 1.07), (0.32, 1.09), (0.335, 1.33), (0.31, 1.43), (0.15, 1.43)], 0.0, 0.15, 'uniform2')
    prism_x('FLAP', [(0.145, 1.31), (0.338, 1.28), (0.342, 1.44), (0.145, 1.44)], 0.0, 0.135, 'webbing')
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.16, 1.38), (0.13 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.09, 1.40), (0.14 * sx, -0.135, 1.30)],
              0.045, 0.012, 'webbing', normal=(0, 0, 1))

@role
def build_recluta(S):
    """The recruit (catalogo.toml soldato_recluta): mismatched fatigues, the jacket a light faded grey (bare, the
    palette's lightest grey) worn loose to the hips, olive trousers, a flat olive field cap with a short peak, his hair
    showing under it; no helmet, no pack, no vest: the thinnest silhouette of all. Numbers read off the calco's
    sections (S.measure, 2026-12-19): the jacket 0.42 across at its hem (0.84), the cap's crown 0.22 across, flat at
    1.79, its peak out to y -0.176 at 1.645."""
    legs(S)
    boots(S, [(0.13, 0.0), (-0.145, 0.0), (-0.15, 0.06), (-0.07, 0.11), (-0.04, 0.32), (0.145, 0.32), (0.14, 0.12)],
          0.155, 0.07)
    stack('TORSO', [(0.80, 0.205, -0.135, 0.18), (0.90, 0.198, -0.131, 0.177), (1.02, 0.183, -0.13, 0.166),
                    (1.20, 0.192, -0.126, 0.172), (1.32, 0.205, -0.098, 0.168), (1.43, 0.16, -0.055, 0.12)], 'bare')
    # the olive undershirt's collar showing at the jacket's open neck
    prism_y('COLLAR', [(-0.05, 1.36), (0.05, 1.36), (0.035, 1.43), (-0.035, 1.43)], -0.075, 0.012, 'uniform2')
    arms(S, key='bare')
    hands(S)
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    # the hair under the cap at the back and sides
    stack('HAIR', [(1.56, 0.088, -0.03, 0.10), (1.65, 0.098, -0.06, 0.112)], 'boot')
    # the field cap: a flat-topped crown, a short olive peak
    stack('CAP', [(1.635, 0.11, -0.11, 0.135), (1.72, 0.108, -0.105, 0.14), (1.79, 0.103, -0.095, 0.13)], 'uniform')
    prism_x('CAP_PEAK', [(-0.10, 1.64), (-0.178, 1.632), (-0.178, 1.646), (-0.10, 1.666)], 0.0, 0.09, 'uniform2')

if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = Soldier(r).load()
            ROLES[r](S)
            S.export()
