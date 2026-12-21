"""The Horde's dog (catalogo.toml orda_cane), by hand over its Meshy model (2026-12-21), on the body bones of Rigify's
wolf metarig, with its clips keyed by hand (design/pipeline-modelli.md 6.3).

- The calco: references/meshy/orda_cane/orda_cane-m01.glb (gitignored), scaled to 1.45 m from nose to tail tip
  (catalogo: «about 1.1 m long and 0.7 m high at the shoulder», the tail held straight out), grounded, front -Y.
- The skeleton: the wolf metarig's body bones, their names and parents as Rigify gives them (spine.004 the root at
  the pelvis, spine.003..spine the tail, spine.005..spine.008 the back to the chest, spine.009..spine.011 the neck and
  the head, face, jaw, the ears, shoulder / front_thigh / front_shin / front_foot / front_toe and thigh / shin / foot /
  toe on each side), each joint put on the calco (its fingers, face and lips left out: they would not show).
- The body: 8-sided lofts along the bones whose rings are the calco's sections, in the Horde's palette (VC.<key>):
  fur, the red spiked collar, the red rag on the back, the dark nose; each piece weighted to its bones.
- The clips (24 a second), keyed by hand on the bones: idle (still, breathing, the tail wagging), walk (a trot),
  run (a gallop), aim (a growl, low, the head down), fire (the bite: a lunge and a snap), hit, death_1 and death_2
  (falling on either side), death_3 (thrown back by a blast); crouch, crouch_walk and crouch_aim the low stalk.
- The export: as the soldiers' models (soldato.py), so the game plays it as one (src/presentation/soldier_model.rs):
  the armature node SOLDIER with the clips' numbers in its `anims` extra, the mesh BODY, the clips as NLA tracks.

    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/cane.py -- export
writes assets/models/orda_cane.glb."""
import os, sys, math, json
import numpy as np
import bpy, bmesh
from mathutils import Matrix, Vector, Quaternion

HERE = os.path.dirname(os.path.abspath(__file__))
MODELLI = os.path.dirname(HERE)
sys.path.insert(0, MODELLI)
import costruisci as C                                             # noqa: E402

ROOT = C.ROOT
CALCO = os.path.join(ROOT, 'references', 'meshy', 'orda_cane', 'orda_cane-m01.glb')
OUT = os.path.join(ROOT, 'assets', 'models', 'orda_cane.glb')
LENGTH_M = 1.45                    # nose to tail tip
FPS = 24
FUR = 'skin'  # the calco's warm brown, lighter: L55 against the rag's hshirt L36 (rule L6, 15 apart)
EX, EY, EZ = np.array([1., 0, 0]), np.array([0, 1., 0]), np.array([0, 0, 1.])

# The wolf metarig's body bones: parent, head, tail (metres, front -Y), put on the calco's side and front views.
BONES = {
    'spine.004': (None, (0, 0.33, 0.58), (0, 0.20, 0.60)),
    'spine.003': ('spine.004', (0, 0.33, 0.58), (0, 0.45, 0.60)),
    'spine.002': ('spine.003', (0, 0.45, 0.60), (0, 0.56, 0.61)),
    'spine.001': ('spine.002', (0, 0.56, 0.61), (0, 0.66, 0.615)),
    'spine': ('spine.001', (0, 0.66, 0.615), (0, 0.74, 0.625)),
    'spine.005': ('spine.004', (0, 0.20, 0.60), (0, 0.08, 0.60)),
    'spine.006': ('spine.005', (0, 0.08, 0.60), (0, -0.04, 0.605)),
    'spine.007': ('spine.006', (0, -0.04, 0.605), (0, -0.14, 0.615)),
    'spine.008': ('spine.007', (0, -0.14, 0.615), (0, -0.30, 0.64)),
    'spine.009': ('spine.008', (0, -0.30, 0.64), (0, -0.37, 0.68)),
    'spine.010': ('spine.009', (0, -0.37, 0.68), (0, -0.43, 0.73)),
    'spine.011': ('spine.010', (0, -0.43, 0.73), (0, -0.60, 0.79)),
    'face': ('spine.011', (0, -0.50, 0.76), (0, -0.50, 0.84)),
    'jaw': ('face', (0, -0.47, 0.70), (0, -0.66, 0.69)),
}
for _s, _x in (('L', 1), ('R', -1)):
    BONES.update({
        'ear.' + _s: ('face', (0.06 * _x, -0.44, 0.84), (0.08 * _x, -0.44, 1.0)),
        'shoulder.' + _s: ('spine.008', (0.05 * _x, -0.20, 0.62), (0.12 * _x, -0.26, 0.45)),
        'front_thigh.' + _s: ('shoulder.' + _s, (0.12 * _x, -0.26, 0.45), (0.13 * _x, -0.21, 0.29)),
        'front_shin.' + _s: ('front_thigh.' + _s, (0.13 * _x, -0.21, 0.29), (0.13 * _x, -0.22, 0.09)),
        'front_foot.' + _s: ('front_shin.' + _s, (0.13 * _x, -0.22, 0.09), (0.13 * _x, -0.25, 0.03)),
        'front_toe.' + _s: ('front_foot.' + _s, (0.13 * _x, -0.25, 0.03), (0.13 * _x, -0.31, 0.0)),
        'thigh.' + _s: ('spine.005', (0.13 * _x, 0.27, 0.55), (0.14 * _x, 0.20, 0.34)),
        'shin.' + _s: ('thigh.' + _s, (0.14 * _x, 0.20, 0.34), (0.135 * _x, 0.39, 0.15)),
        'foot.' + _s: ('shin.' + _s, (0.135 * _x, 0.39, 0.15), (0.13 * _x, 0.37, 0.03)),
        'toe.' + _s: ('foot.' + _s, (0.13 * _x, 0.37, 0.03), (0.13 * _x, 0.31, 0.0)),
    })


def deselect():
    for x in bpy.context.view_layer.objects:
        if x is not None:
            x.select_set(False)


# ---- the calco ------------------------------------------------------------------------------------------------------
def clear():
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o, do_unlink=True)
    for blocks in (bpy.data.meshes, bpy.data.armatures, bpy.data.actions, bpy.data.materials):
        for b in list(blocks):
            if b.users == 0:
                blocks.remove(b)


def load_calco():
    """The calco scaled to LENGTH_M along y, centred on x and y, grounded; its surface points."""
    keep = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=CALCO)
    o = [x for x in bpy.data.objects if x not in keep and x.type == 'MESH'][0]
    deselect()
    o.select_set(True); bpy.context.view_layer.objects.active = o
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM'); bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    V = np.array([tuple(v.co) for v in o.data.vertices])
    lo, hi = V.min(0), V.max(0)
    k = LENGTH_M / (hi[1] - lo[1])
    for v in o.data.vertices:
        v.co = Vector(((v.co.x - (lo[0] + hi[0]) / 2) * k, (v.co.y - (lo[1] + hi[1]) / 2) * k, (v.co.z - lo[2]) * k))
    o.name = 'CALCO'
    me = o.data; me.calc_loop_triangles()
    V = np.array([tuple(v.co) for v in me.vertices]); T = np.array([tuple(t.vertices) for t in me.loop_triangles])
    A = V[T]
    area = np.linalg.norm(np.cross(A[:, 1] - A[:, 0], A[:, 2] - A[:, 0]), axis=1) / 2
    rng = np.random.default_rng(1); n = 200000
    idx = rng.choice(len(T), n, p=area / area.sum()); r1 = np.sqrt(rng.random(n)); r2 = rng.random(n)
    P = A[idx, 0] * (1 - r1)[:, None] + A[idx, 1] * (r1 * (1 - r2))[:, None] + A[idx, 2] * (r1 * r2)[:, None]
    return o, P


def section(P, p, d, u, slab=0.012, rmax=0.3):
    """The calco's section at p square to d: centre offset along u and v = d x u, half extents along u and v."""
    d = d / np.linalg.norm(d); u = u - d * np.dot(u, d); u /= np.linalg.norm(u); v = np.cross(d, u)
    q = P - p
    m = (np.abs(q @ d) < slab) & (np.linalg.norm(q - np.outer(q @ d, d), axis=1) < rmax)
    if m.sum() < 6:
        return None
    a, b = q[m] @ u, q[m] @ v
    return (a.min() + a.max()) / 2, (b.min() + b.max()) / 2, (a.max() - a.min()) / 2, (b.max() - b.min()) / 2, u, v


def rings(P, pts, ts, u0, k=1.0, follow=0.6, rmax=0.3, minr=0.015, maxr=None):
    """Rings along the polyline pts at parameters ts: the centre pulled toward the section's centre by `follow`, the
    radii the section's times k."""
    pts = [np.array(p, float) for p in pts]
    L = np.cumsum([0] + [np.linalg.norm(b - a) for a, b in zip(pts, pts[1:])]); L /= L[-1]
    out = []
    for t in ts:
        i = min(np.searchsorted(L, t, side='right') - 1, len(pts) - 2)
        f = (t - L[i]) / (L[i + 1] - L[i]); p = pts[i] + (pts[i + 1] - pts[i]) * f
        s = section(P, p, pts[i + 1] - pts[i], np.array(u0, float), rmax=rmax)
        if s is None:
            print('CANE no section at', np.round(p, 3)); continue
        cu, cv, ru, rv, u, v = s
        ru, rv = max(ru * k, minr), max(rv * k, minr)
        if maxr:
            ru, rv = min(ru, maxr), min(rv, maxr)
        out.append((p + (u * cu + v * cv) * follow, u, v, ru, rv))
    return out


# ---- pieces -----------------------------------------------------------------------------------------------------------
PIECES = {}                      # name -> the bones it is weighted to


def new_piece(name, bones):
    me = bpy.data.meshes.new(name); o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o)
    PIECES[name] = bones
    return o, me


def finish(me, bm, key):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat(key, 'orda'))


def loft(name, rs, key, bones, n=8):
    o, me = new_piece(name, bones)
    bm = bmesh.new(); R = []
    kk = 1 / math.cos(math.pi / n)
    for c, u, v, ru, rv in rs:
        R.append([bm.verts.new(tuple(np.asarray(c) + u * ru * kk * math.cos(2 * math.pi * (k + 0.5) / n)
                                     + v * rv * kk * math.sin(2 * math.pi * (k + 0.5) / n))) for k in range(n)])
    for a, b in zip(R, R[1:]):
        for k in range(n):
            bm.faces.new([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]])
    bm.faces.new(list(reversed(R[0]))); bm.faces.new(R[-1])
    finish(me, bm, key)
    return o


def solid(name, pts, faces, key, bones):
    o, me = new_piece(name, bones)
    bm = bmesh.new(); vs = [bm.verts.new(p) for p in pts]
    for f in faces:
        bm.faces.new([vs[i] for i in f])
    finish(me, bm, key)
    return o


def box(name, lo, hi, key, bones):
    (x0, y0, z0), (x1, y1, z1) = lo, hi
    pts = [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)]
    return solid(name, pts, [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)], key, bones)


def cone(name, base, d, L, r, key, bones, n=5):
    b = np.array(base, float); d = np.array(d, float) / np.linalg.norm(d)
    u = np.cross(d, EZ if abs(d[2]) < 0.9 else EX); u /= np.linalg.norm(u); v = np.cross(d, u)
    return loft(name, [(b - d * 0.01, u, v, r, r), (b + d * L, u, v, 0.003, 0.003)], key, bones, n=n)


def prism_y(name, prof, y0, y1, key, bones):
    """A front profile [(x, z)], closed, extruded along y from y0 to y1."""
    n = len(prof)
    pts = [(x, y0, z) for x, z in prof] + [(x, y1, z) for x, z in prof]
    faces = [tuple(range(n)), tuple(reversed(range(n, 2 * n)))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    return solid(name, pts, faces, key, bones)


def build(P):
    """The pieces, measured on the calco."""
    B = {k: (np.array(h, float), np.array(t, float)) for k, (_, h, t) in BONES.items()}
    # the trunk from the rump to the chest, above the belly (|x| < 0.22, z > 0.30: the legs below left out)
    Pt = P[(np.abs(P[:, 0]) < 0.22) & (P[:, 2] > 0.30) & (P[:, 1] > -0.40) & (P[:, 1] < 0.42)]
    loft('TRUNK', rings(Pt, [(0, 0.40, 0.50), (0, 0.20, 0.49), (0, 0.0, 0.48), (0, -0.20, 0.49), (0, -0.36, 0.52)],
                        (0.0, 0.08, 0.25, 0.45, 0.65, 0.85, 1.0), (1, 0, 0), follow=0.8, maxr=0.2),
         FUR, ['spine.004', 'spine.005', 'spine.006', 'spine.007', 'spine.008'])
    # the neck and the head to the nose, the ears and the collar's spikes left out of the sections
    Ph = P[(P[:, 1] < -0.26) & (P[:, 2] > 0.44) & (P[:, 2] < 0.86) & (np.abs(P[:, 0]) < 0.14)]
    loft('HEAD', rings(Ph, [(0, -0.30, 0.58), (0, -0.40, 0.67), (0, -0.48, 0.75), (0, -0.60, 0.76), (0, -0.735, 0.745)],
                       (0.0, 0.2, 0.4, 0.55, 0.7, 0.85, 0.97), (1, 0, 0), follow=0.8, maxr=0.13),
         FUR, ['spine.009', 'spine.010', 'spine.011'])
    box('NOSE', (-0.025, -0.755, 0.735), (0.025, -0.72, 0.775), 'rubber', ['spine.011'])
    # the ears: pyramids standing on the skull, their tips at 1.0
    for s, sx in (('L', 1), ('R', -1)):
        x0, x1, xt = 0.035 * sx, 0.115 * sx, 0.095 * sx
        solid('EAR.' + s, [(x0, -0.47, 0.83), (x1, -0.47, 0.83), (x1, -0.40, 0.83), (x0, -0.40, 0.83), (xt, -0.44, 1.0)],
              [(0, 1, 2, 3), (0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], FUR, ['ear.' + s])
    # the tail, straight out behind, thinning to its tip
    tail = [(0, 0.34, 0.58), (0, 0.45, 0.60), (0, 0.56, 0.61), (0, 0.66, 0.615), (0, 0.74, 0.625)]
    rs = []
    for i, (p, r) in enumerate(zip(tail, (0.045, 0.036, 0.028, 0.02, 0.008))):
        a = np.array(tail[max(i - 1, 0)], float); b = np.array(tail[min(i + 1, 4)], float)
        d = (b - a) / np.linalg.norm(b - a); u = np.cross(d, EZ); u /= np.linalg.norm(u); v = np.cross(d, u)
        rs.append((np.array(p, float), u, v, r, r))
    loft('TAIL', rs, FUR, ['spine.003', 'spine.002', 'spine.001', 'spine'], n=6)
    # the legs: each side's own half of the calco, below the trunk's middle
    for s, sx in (('L', 1), ('R', -1)):
        Pf = P[(P[:, 0] * sx > 0.04) & (P[:, 1] < -0.10) & (P[:, 1] > -0.40) & (P[:, 2] < 0.52)]
        sh, el, wr, pw = B['front_thigh.' + s][0], B['front_shin.' + s][0], B['front_foot.' + s][0], B['front_toe.' + s][0]
        loft('FLEG.' + s, rings(Pf, [sh + np.array([0, 0, 0.05]), el, wr, pw], (0.0, 0.25, 0.45, 0.65, 0.85, 1.0),
                                (1, 0, 0), follow=0.7, maxr=0.09, rmax=0.12),
             FUR, ['shoulder.' + s, 'front_thigh.' + s, 'front_shin.' + s, 'front_foot.' + s])
        box('FPAW.' + s, (0.13 * sx - 0.04, -0.32, 0.0), (0.13 * sx + 0.04, -0.20, 0.05), FUR, ['front_foot.' + s, 'front_toe.' + s])
        Pr = P[(P[:, 0] * sx > 0.04) & (P[:, 1] > 0.08) & (P[:, 1] < 0.48) & (P[:, 2] < 0.60)]
        hp, kn, hk, pw = B['thigh.' + s][0], B['shin.' + s][0], B['foot.' + s][0], B['toe.' + s][0]
        loft('HLEG.' + s, rings(Pr, [hp, kn, hk, pw], (0.05, 0.25, 0.45, 0.62, 0.8, 1.0), (1, 0, 0), follow=0.7,
                                maxr=0.12, rmax=0.16),
             FUR, ['thigh.' + s, 'shin.' + s, 'foot.' + s])
        box('HPAW.' + s, (0.13 * sx - 0.04, 0.29, 0.0), (0.13 * sx + 0.04, 0.41, 0.05), FUR, ['foot.' + s, 'toe.' + s])
    # the red collar round the neck, a little proud of it, its steel spikes out all round
    c, d = np.array([0, -0.33, 0.615]), np.array([0, -0.10, 0.09]); d /= np.linalg.norm(d)
    cu, cv, ru, rv, u, v = section(P[(P[:, 1] < -0.2) & (np.abs(P[:, 0]) < 0.14)], c, d, EX.copy(), rmax=0.16)
    cc = c + u * cu + v * cv
    loft('COLLAR', [(cc - d * 0.035, u, v, ru * 1.08, rv * 1.08), (cc + d * 0.035, u, v, ru * 1.08, rv * 1.08)], 'hshirt',
         ['spine.009'], n=10)
    for k in range(6):
        a = 2 * math.pi * (k + 0.5) / 6
        cone('COLLAR.spike%d' % k, cc + u * ru * 1.08 * math.cos(a) + v * rv * 1.08 * math.sin(a),
             u * math.cos(a) + v * math.sin(a), 0.06, 0.018, 'bare', ['spine.009'])
    # the red rag over the back, its sides hanging to 0.46 (the calco's y -0.17..0.13)
    Pb = P[(np.abs(P[:, 1] + 0.02) < 0.03) & (P[:, 2] > 0.30)]
    zt = Pb[:, 2].max(); hw = np.abs(Pb[(Pb[:, 2] > 0.46) & (Pb[:, 2] < 0.56)][:, 0]).max()
    t = 0.014
    outer = [(hw + t, 0.46), (hw + t, zt - 0.07), (hw * 0.55, zt + t), (-hw * 0.55, zt + t), (-hw - t, zt - 0.07), (-hw - t, 0.46)]
    inner = [(-hw, 0.46), (-hw, zt - 0.07), (-hw * 0.55, zt), (hw * 0.55, zt), (hw, zt - 0.07), (hw, 0.46)]
    prism_y('RAG', outer + inner, -0.17, 0.13, 'hshirt', ['spine.006', 'spine.007', 'spine.008'])
    print('CANE back top %.3f half width %.3f' % (zt, hw))


# ---- the skeleton and the skin --------------------------------------------------------------------------------------
def skeleton():
    ad = bpy.data.armatures.new('SOLDIER'); arm = bpy.data.objects.new('SOLDIER', ad)
    bpy.context.scene.collection.objects.link(arm)
    deselect()
    arm.select_set(True); bpy.context.view_layer.objects.active = arm
    bpy.ops.object.mode_set(mode='EDIT')
    for name, (_, h, t) in BONES.items():
        e = ad.edit_bones.new(name); e.head = h; e.tail = t
    for name, (p, _, _) in BONES.items():
        if p:
            ad.edit_bones[name].parent = ad.edit_bones[p]
    bpy.ops.object.mode_set(mode='OBJECT')
    for pb in arm.pose.bones:
        pb.rotation_mode = 'QUATERNION'
    return arm


def skin(arm):
    """Each piece weighted to its bones by inverse distance to their segments (the fourth power, as soldato.py's
    piece_weights), joined into BODY, bound to the skeleton."""
    seg = {b.name: (np.array(b.head_local), np.array(b.tail_local)) for b in arm.data.bones}
    objs = [bpy.data.objects[n] for n in PIECES]
    for o in objs:
        P = np.array([tuple(v.co) for v in o.data.vertices])
        W = []
        for n in PIECES[o.name]:
            a, b = seg[n]
            t = np.clip((P - a) @ (b - a) / np.dot(b - a, b - a), 0, 1)
            W.append(1 / (np.linalg.norm(P - (a + np.outer(t, b - a)), axis=1) + 0.01) ** 4)
        W = np.array(W); W /= W.sum(0); W[W < 0.05] = 0; W /= W.sum(0)
        for n, w in zip(PIECES[o.name], W):
            g = o.vertex_groups.get(n) or o.vertex_groups.new(name=n)
            for i in np.nonzero(w)[0]:
                g.add([int(i)], float(w[i]), 'REPLACE')
    deselect()
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.join()
    body = bpy.context.active_object; body.name = 'BODY'; body.data.name = 'orda_cane_body'
    for p in body.data.polygons:
        p.use_smooth = False
    body.parent = arm
    m = body.modifiers.new('Armature', 'ARMATURE'); m.object = arm
    return body


# ---- the clips --------------------------------------------------------------------------------------------------------
def q_world(arm, bone, rx=0.0, ry=0.0, rz=0.0):
    """The bone's pose rotation turning it rx, ry, rz degrees about the world's x, y, z (x: + swings a leg back and tips
    a forward-pointing bone down; y: + rolls the body onto its +x side; z: + turns to the left), in its rest frame."""
    M = arm.data.bones[bone].matrix_local.to_3x3()
    q = (Quaternion((0, 0, 1), math.radians(rz)) @ Quaternion((0, 1, 0), math.radians(ry))
         @ Quaternion((1, 0, 0), math.radians(rx)))
    return (M.inverted() @ q.to_matrix() @ M).to_quaternion()


def key_pose(arm, f, rot, loc=(0, 0, 0)):
    """One key at frame f: every bone at rest unless `rot` turns it ({bone: (rx, ry, rz)}), the root moved by `loc`."""
    for pb in arm.pose.bones:
        pb.rotation_quaternion = q_world(arm, pb.name, *rot.get(pb.name, (0, 0, 0)))
        pb.location = (0, 0, 0)
    arm.pose.bones['spine.004'].location = arm.data.bones['spine.004'].matrix_local.to_3x3().inverted() @ Vector(loc)
    for pb in arm.pose.bones:
        pb.keyframe_insert('rotation_quaternion', frame=f)
        pb.keyframe_insert('location', frame=f)


def add(d, bone, rx=0.0, ry=0.0, rz=0.0):
    a = d.get(bone, (0, 0, 0)); d[bone] = (a[0] + rx, a[1] + ry, a[2] + rz)


LEGS = {'FL': ('front_thigh.L', 'front_shin.L', 'front_foot.L'), 'FR': ('front_thigh.R', 'front_shin.R', 'front_foot.R'),
        'HL': ('thigh.L', 'shin.L', 'foot.L'), 'HR': ('thigh.R', 'shin.R', 'foot.R')}


def leg(d, which, ph, swing, fold):
    """A leg at phase ph of its stride: forward at 0, back at 0.5; folded while it travels forward."""
    up, lo, ft = LEGS[which]
    c, s = math.cos(2 * math.pi * ph), math.sin(2 * math.pi * ph)
    add(d, up, rx=-swing * c)
    f = fold * max(0.0, -s)                     # the leg comes forward in the half where sin < 0
    if which[0] == 'F':
        add(d, lo, rx=f); add(d, ft, rx=f * 0.6)
    else:
        add(d, up, rx=-f * 0.3); add(d, lo, rx=-f * 0.6); add(d, ft, rx=f)


def gait(n, phases, swing, fold, bob, flex=0.0, tail=10.0, low=0.0):
    keys = {}
    for f in range(n + 1):
        t = f / n
        d = {}
        for w, p in phases.items():
            leg(d, w, (t + p) % 1.0, swing, fold)
        add(d, 'spine.006', rx=flex * math.cos(2 * math.pi * t)); add(d, 'spine.008', rx=-flex * math.cos(2 * math.pi * t))
        add(d, 'spine.004', rx=flex * 0.6 * math.sin(2 * math.pi * t))
        add(d, 'spine.011', rx=-3 * math.cos(4 * math.pi * t) - flex * 0.5 * math.cos(2 * math.pi * t))
        add(d, 'spine.003', rz=tail * math.sin(2 * math.pi * t))
        if low:
            add(d, 'spine.009', rx=10); add(d, 'spine.011', rx=-8); add(d, 'spine.003', rx=10)
        keys[f + 1] = (d, (0, 0, -low - bob * (0.5 + 0.5 * math.cos(4 * math.pi * t))))
    return keys


def growl(n=24, tremble=1.0):
    keys = {}
    for f in range(n + 1):
        t = f / n
        d = {}
        add(d, 'spine.009', rx=16); add(d, 'spine.010', rx=6); add(d, 'spine.011', rx=-14 + tremble * math.sin(6 * math.pi * t))
        add(d, 'front_thigh.L', rx=-8); add(d, 'front_thigh.R', rx=-8); add(d, 'front_shin.L', rx=10); add(d, 'front_shin.R', rx=10)
        add(d, 'thigh.L', rx=6); add(d, 'thigh.R', rx=6); add(d, 'shin.L', rx=-8); add(d, 'shin.R', rx=-8)
        add(d, 'spine.003', rx=14); add(d, 'ear.L', rx=25); add(d, 'ear.R', rx=25)
        add(d, 'jaw', rx=6)
        keys[f + 1] = (d, (0, 0, -0.05))
    return keys


def idle(n=48):
    keys = {}
    for f in range(n + 1):
        t = f / n
        d = {}
        add(d, 'spine.008', rx=1.5 * math.sin(2 * math.pi * t))
        add(d, 'spine.011', rz=6 * math.sin(2 * math.pi * t), rx=2 * math.sin(4 * math.pi * t))
        add(d, 'spine.003', rz=16 * math.sin(4 * math.pi * t)); add(d, 'spine.002', rz=10 * math.sin(4 * math.pi * t - 0.6))
        keys[f + 1] = (d, (0, 0, -0.004 * (1 + math.sin(2 * math.pi * t))))
    return keys


def bite():
    """The lunge from the growl: forward and up, the jaw open, then the snap down (the shot frame, 8), and back."""
    g = growl(1, 0.0)[1][0]
    lunge = dict(g); add(lunge, 'spine.010', rx=-22); add(lunge, 'spine.011', rx=-8); add(lunge, 'jaw', rx=30)
    for b in ('front_thigh.L', 'front_thigh.R'):
        add(lunge, b, rx=-20)
    snap = dict(g); add(snap, 'spine.010', rx=6); add(snap, 'spine.011', rx=12); add(snap, 'jaw', rx=-4)
    for b in ('front_thigh.L', 'front_thigh.R'):
        add(snap, b, rx=-14)
    return {1: (g, (0, 0, -0.05)), 5: (lunge, (0, -0.16, 0.0)), 8: (snap, (0, -0.2, -0.04)), 15: (g, (0, 0, -0.05))}


def hit():
    d = {}; add(d, 'spine.008', rx=-8); add(d, 'spine.011', rz=18, rx=-10); add(d, 'spine.003', rx=20)
    return {1: ({}, (0, 0, 0)), 4: (d, (0, 0.07, 0.01)), 11: ({}, (0, 0, 0))}


def death(side, blast=False):
    """Falling onto one side (+1: its +x side), the legs gone limp; or thrown back by a blast."""
    limp = {}
    for s in ('L', 'R'):
        add(limp, 'front_thigh.' + s, rx=-18); add(limp, 'front_shin.' + s, rx=22)
        add(limp, 'thigh.' + s, rx=16); add(limp, 'shin.' + s, rx=-10)
    add(limp, 'spine.009', rx=-10); add(limp, 'spine.011', rx=10); add(limp, 'spine.003', rx=20)
    lie = dict(limp); add(lie, 'spine.004', ry=90 * side)
    for s in ('L', 'R'):  # the dead legs droop onto the ground instead of standing out level from the body
        add(lie, 'front_thigh.' + s, ry=-30 * side); add(lie, 'thigh.' + s, ry=-30 * side)
    half = {}; add(half, 'spine.004', ry=35 * side); add(half, 'spine.011', rx=-15)
    for s in ('L', 'R'):
        add(half, 'front_shin.' + s, rx=25)
    if blast:
        air = dict(limp); add(air, 'spine.004', ry=60 * side, rx=-25)
        return {1: ({}, (0, 0, 0)), 7: (air, (0, 0.35, 0.28)), 15: (lie, (0.17 * side, 0.6, -0.42)), 30: (lie, (0.17 * side, 0.6, -0.42))}
    return {1: ({}, (0, 0, 0)), 9: (half, (0.04 * side, 0, -0.12)), 18: (lie, (0.17 * side, 0, -0.42)), 30: (lie, (0.17 * side, 0, -0.42))}


TROT = {'FL': 0.0, 'HR': 0.0, 'FR': 0.5, 'HL': 0.5}
GALLOP = {'FL': 0.0, 'FR': 0.1, 'HL': 0.5, 'HR': 0.6}
LOOPED = ('idle', 'walk', 'run', 'aim', 'crouch', 'crouch_walk', 'crouch_aim')


def clips(arm):
    """Every clip keyed; its numbers (soldier_model.rs ClipMeta): loop, the ground speed it was made for (m/s), frames,
    fps, the bite's shot frame."""
    made = {
        'idle': (idle(), 0.0), 'walk': (gait(16, TROT, 22, 35, 0.012, tail=12), 2.5),
        'run': (gait(12, GALLOP, 34, 55, 0.04, flex=9, tail=4), 6.0), 'aim': (growl(), 0.0), 'fire': (bite(), 0.0),
        'hit': (hit(), 0.0), 'death_1': (death(1), 0.0), 'death_2': (death(-1), 0.0), 'death_3': (death(1, True), 0.0),
        'crouch': (growl(), 0.0), 'crouch_aim': (growl(), 0.0),
        'crouch_walk': (gait(20, TROT, 16, 30, 0.008, tail=4, low=0.05), 1.2),
    }
    ad = arm.animation_data_create()
    info = {}
    for name, (keys, speed) in made.items():
        act = bpy.data.actions.new(name); act.use_fake_user = True
        ad.action = act
        for f, (rot, loc) in sorted(keys.items()):
            key_pose(arm, f, rot, loc)
        info[name] = {'loop': name in LOOPED, 'speed': speed, 'frames': max(keys), 'fps': FPS}
        if name == 'fire':
            info[name]['shot'] = 8.0
    ad.action = None
    for pb in arm.pose.bones:
        pb.location = (0, 0, 0); pb.rotation_quaternion = (1, 0, 0, 0)
    arm['anims'] = json.dumps(info)
    return info


LOD_TRIS = (400, 200)  # the far bodies (soldier_model.rs BODY_LOD1, BODY_LOD2): the near 888 collapsed, weights kept


def lods(arm, body):
    """BODY_LOD1 and BODY_LOD2: copies of the near body collapsed to LOD_TRIS, each with its own armature modifier."""
    near = sum(len(p.vertices) - 2 for p in body.data.polygons)
    out = []
    for i, n in enumerate(LOD_TRIS, 1):
        o = body.copy(); o.data = body.data.copy(); o.name = 'BODY_LOD%d' % i; o.data.name = 'orda_cane_lod%d' % i
        bpy.context.scene.collection.objects.link(o)
        for m in list(o.modifiers):
            o.modifiers.remove(m)
        d = o.modifiers.new('Collapse', 'DECIMATE'); d.decimate_type = 'COLLAPSE'; d.ratio = n / near
        deselect(); o.select_set(True); bpy.context.view_layer.objects.active = o
        bpy.ops.object.modifier_apply(modifier=d.name)
        m = o.modifiers.new('Armature', 'ARMATURE'); m.object = arm
        out.append(o)
    return out


def muzzle(arm):
    """FX.muzzle at the nose's tip on the head bone: where the bite's «shot» starts (tests/soldier_muzzle.rs holds every
    role with a model to it, the dog too)."""
    e = bpy.data.objects.new('FX.muzzle', None); bpy.context.scene.collection.objects.link(e)
    e.parent = arm; e.parent_type = 'BONE'; e.parent_bone = 'spine.011'
    e.matrix_world = Matrix.Translation((0, -0.76, 0.75))
    return e


def export(arm, body, far=()):
    ad = arm.animation_data
    for tr in list(ad.nla_tracks):
        ad.nla_tracks.remove(tr)
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        tr = ad.nla_tracks.new(); tr.name = act.name
        st = tr.strips.new(act.name, int(act.frame_range[0]), act); st.name = act.name
    deselect()
    arm.select_set(True); body.select_set(True)
    for o in far:
        o.select_set(True)
    bpy.context.scene.render.fps = FPS
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=False,
                              export_extras=True, export_yup=True, export_cameras=False, export_lights=False,
                              export_skins=True, export_animations=True, export_animation_mode='NLA_TRACKS',
                              export_force_sampling=True)


def main():
    clear()
    calco, P = load_calco()
    build(P)
    bpy.data.objects.remove(calco, do_unlink=True)
    arm = skeleton()
    body = skin(arm)
    tris = sum(len(p.vertices) - 2 for p in body.data.polygons)
    info = clips(arm)
    arm['tris'] = tris
    far = lods(arm, body)
    export(arm, body, far + [muzzle(arm)])
    print('CANE LODs', [sum(len(p.vertices) - 2 for p in o.data.polygons) for o in far])
    print('CANE', tris, 'triangles, bones', len(arm.data.bones), 'clips', sorted(info), '->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
