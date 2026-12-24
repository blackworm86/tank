# Rustline Commander, models pipeline (design/pipeline-modelli.md, sections 6 and 9.3): a Meshy soldier made into the
# game's soldier, in Blender, from its recipe (ricette/<id>.toml). It keeps the game's own skeleton and clips, read from
# the soldier the recipe names (`scheletro`, today's soldier_rifle.glb), so every soldier moves the same.
#   1. the weapon: from its own Meshy model if the recipe names one (`arma`, meshy_weapon: placed on today's rifle,
#      130 triangles, palette colours, on hand.R), else today's rifle; the far LODs keep today's rifle pieces;
#   2. the Meshy body ("palette", the director's choice of 2026-12-18): welded, scaled to the model's height, feet on
#      the ground, collapsed in two passes (head, then the rest: collapse_soldier), palette colours from its texture
#      (costruisci.paint "sposta"), the texture dropped, flat faces;
#   3. weights: the body was drawn in the mannequin's A-pose (the rest pose's arms swung out 16 degrees, manichino.py),
#      so a copy of the skeleton takes that rest pose, the body takes automatic weights from it, is posed back to the
#      game's rest pose and bound to the game's skeleton; then the recipe's `parti` (the helmet from the head bone);
#   4. LOD1 and LOD2 as voxel remeshes with the near body's colours and weights (section 10: 1200, 500, 180 triangles
#      with the weapon);
#   5. export assets/models/<id>.glb: the skeleton, BODY, BODY_LOD1, BODY_LOD2 (the names soldier_model.rs looks for),
#      the clips as NLA tracks (as soldier.py exports them), the root's extras; a sheet of six poses in out/modelli/<id>/.
# The "intero" way keeps Meshy's mesh and texture whole: for comparisons only (too dark and heavy under the filter).
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/soldato.py -- <recipe.toml>
import bpy, bmesh, sys, os, math, json, tomllib
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import costruisci as C                                             # noqa: E402

ARM_OUT_DEG = 16.0                 # as manichino.py: the A-pose's arms, out from the rest pose's
WEAPON_MATS = ('VC.gunmetal', 'VC.stock', 'VC.rust')             # the old soldier's rifle
LOD_TRIS = (1200, 500, 180)        # with the weapon (the palette way); today's soldier is 1487, 574, 208. 800 left
                                   # Meshy's body a melted 560 (no boots, no hands): the collapse's floor for it
LOD_INTERO = (None, 1500, 600)     # the whole way: Meshy's own mesh near, then about a half and a fifth of it
MODEL_SCALE = 1.43                 # the game draws soldiers this much bigger (section 2): B on the model is B / 1.43
POSES = [('idle', 0.0), ('walk', 0.25), ('aim', 0.5), ('crouch_walk', 0.25), ('prone', 0.0), ('death_1', 1.0)]


def tri_count(o):
    return sum(len(p.vertices) - 2 for p in o.data.polygons)


def deselect():
    for o in bpy.context.view_layer.objects:
        o.select_set(False)


def take_faces(src, test, name):
    """The faces of `src` whose material passes `test`, as a new object `name` (weights, parent, modifiers kept)."""
    o = src.copy(); o.data = src.data.copy(); o.name = name
    bpy.context.scene.collection.objects.link(o)
    bm = bmesh.new(); bm.from_mesh(o.data)
    mats = o.data.materials
    # only the faces held by the right hand: the old soldier's gunmetal buckle stays behind
    hand = o.vertex_groups.get('hand.R')
    dl = bm.verts.layers.deform.active
    held = lambda f: hand is not None and dl is not None and all(v[dl].get(hand.index, 0.0) > 0.5 for v in f.verts)
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if not (test(mats[f.material_index].name) and held(f))], context='FACES')
    C.drop_loose(bm); bm.to_mesh(o.data); bm.free()
    return o


def a_pose_copy(arm):
    """A copy of the skeleton whose rest pose has the arms swung out like the mannequin's."""
    b = arm.copy(); b.data = arm.data.copy(); b.name = 'A_POSE'; b.animation_data_clear()
    bpy.context.scene.collection.objects.link(b)
    deselect(); bpy.context.view_layer.objects.active = b; b.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    eb = b.data.edit_bones
    for side, sign in (('L', -1), ('R', 1)):                       # as manichino.py
        pivot = eb['upperarm.' + side].head.copy()
        rot = Matrix.Rotation(math.radians(ARM_OUT_DEG) * sign, 3, 'Y')
        for n in ('upperarm', 'forearm', 'hand'):
            e = eb[n + '.' + side]
            e.head = pivot + rot @ (e.head - pivot)
            e.tail = pivot + rot @ (e.tail - pivot)
    bpy.ops.object.mode_set(mode='OBJECT')
    return b


def bind(body, arm, auto=True):
    """Automatic weights in the A-pose (or, auto False, the body's own vertex groups), the body posed back to the
    game's rest pose, then bound to `arm`."""
    ap = a_pose_copy(arm)
    deselect(); body.select_set(True); ap.select_set(True); bpy.context.view_layer.objects.active = ap
    bpy.ops.object.parent_set(type='ARMATURE_AUTO' if auto else 'ARMATURE')
    groups = len(body.vertex_groups)
    # pose the A-pose copy as the game's rest pose (armature space), parents first
    bpy.ops.object.mode_set(mode='POSE')
    for pb in sorted(ap.pose.bones, key=lambda p: len(p.parent_recursive)):
        pb.matrix = arm.data.bones[pb.name].matrix_local.copy()
        bpy.context.view_layer.update()
    bpy.ops.object.mode_set(mode='OBJECT')
    deselect(); body.select_set(True); bpy.context.view_layer.objects.active = body
    mod = next(m for m in body.modifiers if m.type == 'ARMATURE')
    bpy.ops.object.modifier_apply(modifier=mod.name)
    mw = body.matrix_world.copy(); body.parent = None; body.matrix_world = mw
    bpy.data.objects.remove(ap, do_unlink=True)
    body.parent = arm; body.matrix_parent_inverse = arm.matrix_world.inverted()
    m = body.modifiers.new('Armature', 'ARMATURE'); m.object = arm
    return groups


def collapse_to(o, target, passes=8):
    """Collapse passes until `o` has at most `target` triangles or stops shrinking. The triangles left."""
    n = tri_count(o)
    for _ in range(passes):
        if n <= target:
            break
        d = o.modifiers.new('dec', 'DECIMATE'); d.ratio = target / n
        deselect(); o.select_set(True); bpy.context.view_layer.objects.active = o
        bpy.ops.object.modifier_apply(modifier=d.name)
        m = tri_count(o)
        if m >= n * 0.98:
            break
        n = m
    return n


HEAD_TRIS = 160                    # the head and helmet after the collapse: a round dome, not a pyramid (rule L4)


def collapse_soldier(o, target, arm, head_tris):
    """Meshy's body collapsed in two passes: the head alone (above the neck bone) to `head_tris`, then the rest with the
    head held. One pass shares the triangles by area, and the small head is left a pyramid of some 30 faces.
    The head's and the whole's triangles."""
    neck = arm.data.bones['neck'].head_local.z + 0.02
    g = o.vertex_groups.new(name='_TESTA')
    g.add([v.index for v in o.data.vertices if v.co.z > neck], 1.0, 'REPLACE')
    def head():
        return sum(len(p.vertices) - 2 for p in o.data.polygons if p.center.z > neck)
    for invert, goal in ((False, None), (True, target)):
        n = tri_count(o)
        cut = head() - head_tris if goal is None else n - goal
        if cut <= 0:
            continue
        d = o.modifiers.new('dec', 'DECIMATE'); d.ratio = max(0.01, 1 - cut / n)
        d.vertex_group = '_TESTA'; d.invert_vertex_group = invert
        deselect(); o.select_set(True); bpy.context.view_layer.objects.active = o
        bpy.ops.object.modifier_apply(modifier=d.name)
    o.vertex_groups.remove(o.vertex_groups['_TESTA'])          # the group's handle goes stale after an apply
    return [head(), tri_count(o)]


# points evenly over a triangle, as (u, v) along two of its sides
LOOK_POINTS = [((i + 1 / 3) / 6, (j + 1 / 3) / 6) for i in range(6) for j in range(6 - i)]


EVEN = False                       # the recipe's `tinte`: even_colours on the far bodies (stripes, an apron, sticks of
                                   # dynamite: many small colours that a few big faces' majorities lose)


def even_colours(faces, votes):
    """The faces' majorities changed where it costs least, until each colour covers about the area it has under the
    whole far body: in a hundred faces a white robe with black bands comes out all white."""
    have, want = {}, {}
    for p, w in zip(faces, votes):
        s = sum(w.values())
        have[p.material_index] = have.get(p.material_index, 0.0) + s
        for k, v in w.items():
            want[k] = want.get(k, 0.0) + v
    off = {k: have.get(k, 0.0) - want.get(k, 0.0) for k in {*have, *want}}
    while True:
        best = None
        for i, (p, w) in enumerate(zip(faces, votes)):
            c = p.material_index; s = sum(w.values())
            for k in sorted(w):
                if k == c or abs(off[c] - s) + abs(off[k] + s) >= abs(off[c]) + abs(off[k]) - 1e-9:
                    continue
                cost = (w.get(c, 0.0) - w[k]) / s
                if cost < 0.7 and (best is None or cost < best[0]):
                    best = cost, i, k, s
        if best is None:
            return
        _, i, k, s = best
        off[faces[i].material_index] -= s; off[k] += s; faces[i].material_index = k


def copy_look(dst, src):
    """Each face of `dst` takes the material that `src` has under most of it (LOOK_POINTS spread over the face, each on
    src's nearest face; the centre alone gave a sniper's whole far hood the colour of the face inside it); its vertices
    take src's weights (nearest face, interpolated). `src` is a plain mesh in the same frame and pose."""
    from mathutils.bvhtree import BVHTree
    tree = BVHTree.FromObject(src, bpy.context.evaluated_depsgraph_get())
    dst.data.materials.clear()
    for m in src.data.materials:
        dst.data.materials.append(m)
    sp = src.data.polygons
    votes = [{} for _ in dst.data.polygons]
    dst.data.calc_loop_triangles()
    for tri in dst.data.loop_triangles:
        a, b, c = (dst.data.vertices[i].co for i in tri.vertices)
        for u, v in LOOK_POINTS:
            hit = tree.find_nearest(a + (b - a) * u + (c - a) * v)
            if hit[2] is not None:
                k = sp[hit[2]].material_index; w = votes[tri.polygon_index]; w[k] = w.get(k, 0.0) + tri.area
    for p, w in zip(dst.data.polygons, votes):
        p.material_index = max(sorted(w), key=w.get) if w else 0
    if EVEN:
        even_colours(dst.data.polygons, votes)
    for g in src.vertex_groups:
        dst.vertex_groups.new(name=g.name)
    t = dst.modifiers.new('wt', 'DATA_TRANSFER'); t.object = src
    t.use_vert_data = True; t.data_types_verts = {'VGROUP_WEIGHTS'}; t.vert_mapping = 'POLYINTERP_NEAREST'
    t.layers_vgroup_select_src = 'ALL'; t.layers_vgroup_select_dst = 'NAME'
    deselect(); dst.select_set(True); bpy.context.view_layer.objects.active = dst
    bpy.ops.object.modifier_apply(modifier=t.name)


VOXEL = 0.02                       # the LODs' remesh, metres: under a sixth of the model's block (B / 1.43)
                                   # (the recipe's `maglia` where a small thing is lost by it: a bag, a thin gun belt)
VOXEL_ALL = True                   # every LOD from the voxel remesh: Meshy's own mesh collapses into lumps (a pointed
                                   # helmet, a split face) well before 800 triangles


def volume(o):
    """The closed mesh's volume."""
    import bmesh
    bm = bmesh.new(); bm.from_mesh(o.data); v = bm.calc_volume(signed=False); bm.free()
    return v


SHEETS = False                     # the recipe's `lamine`: thicken_open before the far bodies' remesh (a poncho; a ghillie's
                                   # fringes only grow lumps by it)
SPLINTER = 0.01                    # an island of the remesh under this share of the largest one's volume is dropped


def islands(bm):
    """The mesh's faces in groups that share edges."""
    left = set(bm.faces); out = []
    while left:
        todo = [left.pop()]; isle = []
        while todo:
            f = todo.pop(); isle.append(f)
            for e in f.edges:
                for g in e.link_faces:
                    if g in left:
                        left.discard(g); todo.append(g)
        out.append(isle)
    return out


def thicken_open(o):
    """The pieces that are open sheets (a cape, a hood) given two and a half voxels of thickness: the voxel remesh finds
    no inside in a sheet, and leaves holes and splinters where it was."""
    import bmesh
    bm = bmesh.new(); bm.from_mesh(o.data)
    for isle in islands(bm):
        if any(len(e.link_faces) == 1 for f in isle for e in f.edges):
            bmesh.ops.solidify(bm, geom=isle, thickness=2.5 * VOXEL)
    bm.to_mesh(o.data); bm.free(); o.data.update()


def shell_only(o):
    """The voxel remesh without the hollows inside it (islands turned inside out: the space between a head and its hood)
    and without its splinters (a cape's thin edges): nobody sees them, and they took the collapse's triangles from the
    legs. How many islands went."""
    import bmesh
    bm = bmesh.new(); bm.from_mesh(o.data); isles = []
    for isle in islands(bm):
        v = 0.0
        for f in isle:
            a = f.verts[0].co
            for b, c in zip(f.verts[1:-1], f.verts[2:]):
                v += a.dot(b.co.cross(c.co)) / 6
        isles.append((v, isle))
    big = max(v for v, _ in isles)
    gone = [i for v, i in isles if v < big * SPLINTER]
    bmesh.ops.delete(bm, geom=[f for i in gone for f in i], context='FACES')
    bm.to_mesh(o.data); bm.free(); o.data.update()
    return len(gone)


def refill(o, full):
    """The volume a collapse took back from its corners cut off: every vertex out along its normal, by the lost volume
    over the area. Without it a man of 160 triangles is a tenth narrower than the near one."""
    lost = full - volume(o)
    if lost > 0:
        d = lost / sum(p.area for p in o.data.polygons)
        n = [v.normal.copy() for v in o.data.vertices]
        for v, m in zip(o.data.vertices, n):
            v.co += m * d
        o.data.update()


LEG_OUT_DEG = 16                   # how far each thigh opens for the far bodies' remesh; the arms go level


def spread_bones(arm):
    """Each bone's matrix (world, rest pose to spread pose) with the arms level and the legs apart, so that a voxel
    remesh finds air between hand and thigh. `arm` itself is not touched."""
    b = arm.copy(); b.data = arm.data.copy(); b.animation_data_clear()
    bpy.context.scene.collection.objects.link(b)
    for pb in b.pose.bones:
        pb.matrix_basis = Matrix()
    bpy.context.view_layer.update()
    W = b.matrix_world.copy()

    def turn(bone, angle):                                         # about the fore-aft axis, through the bone's head
        pb = b.pose.bones[bone]; h = W @ pb.head
        pb.matrix = W.inverted() @ Matrix.Translation(h) @ Matrix.Rotation(angle, 4, 'Y') @ Matrix.Translation(-h) @ W @ pb.matrix
        bpy.context.view_layer.update()
    for side in 'LR':
        u, f = b.pose.bones['upperarm.' + side], b.pose.bones['forearm.' + side]
        out = 1 if (W @ u.head).x > 0 else -1
        d = W.to_3x3() @ (f.tail - u.head)
        turn('upperarm.' + side, -out * math.atan2(-d.z, abs(d.x)))
        turn('thigh.' + side, -out * math.radians(LEG_OUT_DEG))
    M = {pb.name: W @ pb.matrix @ pb.bone.matrix_local.inverted() @ W.inverted() for pb in b.pose.bones}
    data = b.data; bpy.data.objects.remove(b, do_unlink=True); bpy.data.armatures.remove(data)
    return M


def skin_by(o, M, back=False):
    """The mesh's vertices moved by the bones' matrices `M` with their own weights, as the game skins them; `back`
    undoes the same move exactly."""
    names = [g.name for g in o.vertex_groups]; W = o.matrix_world.copy(); I = W.inverted()
    for v in o.data.vertices:
        S, t = Matrix.Diagonal((0, 0, 0, 0)), 0.0
        for g in v.groups:
            if names[g.group] in M:
                S = S + M[names[g.group]] * g.weight; t += g.weight
        if t > 0:
            S = S * (1 / t)
            v.co = I @ ((S.inverted() if back else S) @ (W @ v.co))
    o.data.update()


def decimated(src, arm, name, target):
    """A copy of the full bound body reduced to `target` triangles, bound again to `arm`. The collapse keeps the
    weights with the vertices; where Meshy's thin parts (fingers, straps) stop it well over the target, the shape is
    remeshed in voxels, reduced, and takes the colours and weights of the full body (copy_look). The remesh is made with
    the arms level and the legs apart (spread_bones), then taken back to the rest pose: in the rest pose the voxels
    welded the hands to the thighs, and every far man who raised his arms drew them out like wings (2026-12-24)."""
    o = src.copy(); o.data = src.data.copy(); o.name = name
    bpy.context.scene.collection.objects.link(o)
    o.modifiers.clear()
    deselect(); o.select_set(True)
    if VOXEL_ALL or C.reduce(o, target) > target * 1.1:
        plain = src.copy(); plain.data = src.data.copy(); plain.modifiers.clear(); plain.parent = None
        bpy.context.scene.collection.objects.link(plain)
        plain.matrix_world = src.matrix_world.copy()
        spread = spread_bones(arm); skin_by(plain, spread)
        bpy.data.objects.remove(o, do_unlink=True)
        o = plain.copy(); o.data = plain.data.copy(); o.name = name; o.vertex_groups.clear()
        bpy.context.scene.collection.objects.link(o)
        if SHEETS:
            thicken_open(o)
        r = o.modifiers.new('vox', 'REMESH'); r.mode = 'VOXEL'; r.voxel_size = VOXEL
        deselect(); o.select_set(True); bpy.context.view_layer.objects.active = o
        bpy.ops.object.modifier_apply(modifier=r.name)
        shell_only(o)
        full = volume(o)
        collapse_to(o, target)
        refill(o, full)
        copy_look(o, plain); skin_by(o, spread, back=True)
        bpy.data.objects.remove(plain, do_unlink=True)
    C.flat(o)
    m = o.modifiers.new('Armature', 'ARMATURE'); m.object = arm
    return o


def paint_parts(body, R):
    """The recipe's `parti` (bone = colour): the faces held mostly by that bone take that colour, the skin kept. Parts
    Meshy paints in the uniform's tone but the filter must tell apart (the helmet over the face, rule L4). How many
    faces each part took."""
    out = {}
    me = body.data
    for bone, key in R.get('parti', {}).items():
        g = body.vertex_groups.get(bone)
        if g is None:
            continue
        mat = C.colour_mat(key, R['fazione'], R.get('colori'))
        if mat.name not in [m.name for m in me.materials]:
            me.materials.append(mat)
        mi = [m.name for m in me.materials].index(mat.name)
        w = [0.0] * len(me.vertices)
        for v in me.vertices:
            for ge in v.groups:
                if ge.group == g.index:
                    w[v.index] = ge.weight
        n = 0
        for p in me.polygons:
            if me.materials[p.material_index].name == 'VC.skin':
                continue
            if sum(w[i] for i in p.vertices) / len(p.vertices) > 0.5:
                p.material_index = mi; n += 1
        out[bone] = [key, n]
    return out


def axis_frame(pts, tip):
    """A rifle's frame from its points: the long axis (principal component) signed toward `tip`, the 'down' direction
    (where the magazine and grip hang: the points' mean off the axis line, square to it), the middle of its extent."""
    c = pts.mean(0)
    _, _, vt = np.linalg.svd(pts - c, full_matrices=False)
    f = vt[0] if np.dot(tip - c, vt[0]) > 0 else -vt[0]
    t = (pts - c) @ f
    mid = c + f * (t.min() + t.max()) / 2
    off = pts - (mid + np.outer((pts - mid) @ f, f))
    d = off.mean(0); d -= f * np.dot(d, f)
    return f, d / np.linalg.norm(d), mid, t.max() - t.min()


# a reload rolls the gun on its side to change the magazine (the Mixamo clip, 2026-12-19): its underside may rise a
# little past level, never toward upside down
UPRIGHT_SLACK = {'reload': 0.35}
UPRIGHT_CLIPS = ('idle', 'walk', 'run', 'crouch', 'crouch_walk', 'aim', 'crouch_aim', 'fire', 'reload', 'prone')


def hand_rotation(arm, clip, t=0.5, bone='hand.R'):
    """The rotation (3x3, world) that takes the hand bone from the rest pose to `clip` at fraction t of its frames."""
    act = bpy.data.actions.get(clip)
    if act is None:
        return None
    ad = arm.animation_data or arm.animation_data_create()
    keep = ad.action
    mutes = [(tr, tr.mute) for tr in ad.nla_tracks]
    for tr, _ in mutes:
        tr.mute = True
    ad.action = act
    f0, f1 = act.frame_range
    bpy.context.scene.frame_set(int(round(f0 + (f1 - f0) * t)))
    bpy.context.view_layer.update()
    pb = arm.pose.bones[bone]
    d = arm.matrix_world.to_3x3() @ (pb.matrix.to_3x3() @ pb.bone.matrix_local.to_3x3().inverted()) @ arm.matrix_world.to_3x3().inverted()
    ad.action = keep
    for tr, m in mutes:
        tr.mute = m
    for b in arm.pose.bones:
        b.location = (0, 0, 0); b.rotation_quaternion = (1, 0, 0, 0); b.scale = (1, 1, 1)
    bpy.context.view_layer.update()
    return np.array(d)


def aim_down(arm, f_o, d_o):
    """The weapon's 'down' in the rest pose, taken from the aim clip (director 2026-12-19: the machine gun was held
    upside down, its bipod up): the direction square to the barrel that the aim pose turns straight toward the ground.
    Today's weapon's own 'down' (its points' mean off the axis) flips when only some of its pieces are read."""
    R = hand_rotation(arm, 'aim')
    if R is None:
        return d_o
    f_aim = R @ f_o
    down = np.array([0.0, 0.0, -1.0]) - f_aim * np.dot(np.array([0.0, 0.0, -1.0]), f_aim)
    down /= np.linalg.norm(down)
    d = R.T @ down
    return d - f_o * np.dot(d, f_o)


def upright_report(arm, d_o, f_o):
    """How far the weapon's 'down' points at the ground in each clip (world z of the unit vector, -1 straight down), at
    five moments; an error if it points up in a clip where the gun is held (UPRIGHT_CLIPS)."""
    rep, bad = {}, []
    for clip in UPRIGHT_CLIPS:
        zs = []
        for t in (0.0, 0.25, 0.5, 0.75, 1.0):
            R = hand_rotation(arm, clip, t)
            if R is None:
                continue
            zs.append(float((R @ d_o)[2]))
        if zs:
            rep[clip] = [round(min(zs), 2), round(max(zs), 2)]
            if max(zs) > UPRIGHT_SLACK.get(clip, 0.0):
                bad.append(clip)
    if bad:
        raise RuntimeError('arma capovolta nelle clip %s: il sotto dell arma punta in alto (%s)' % (bad, rep))
    return rep


def palette_mats(o, faction, allowed=None, swap=None):
    """A hand-made mesh's materials (VC.<key>, maybe VC.<key>.001 after an import) put back on the palette's own
    VC.<key> materials; `swap` {key: other key} for a weapon another faction made (a recipe's `arma_colori`)."""
    for sl in o.material_slots:
        if sl.material and sl.material.name.startswith('VC.'):
            key = sl.material.name.split('.')[1]
            sl.material = C.colour_mat((swap or {}).get(key, key), faction, allowed)


# A hand-made body's pieces (their object names, PIECE[.side]) and the bones that may hold them. Bone heat fails on a
# body of separate closed pieces (it leaves the whole body unweighted), so each piece is weighted by distance to its
# own bones (piece_weights).
PIECE_BONES = {'LEG': ('thigh', 'shin'), 'BOOT': ('shin', 'foot'), 'ARM': ('upperarm', 'forearm'), 'HAND': ('hand',),
               'TORSO': ('hips', 'spine', 'chest'), 'BELT': ('hips', 'spine'), 'VEST': ('spine', 'chest'),
               'PACK': ('chest',), 'HEAD': ('neck', 'head'), 'HELMET': ('head',),
               # the roles' own pieces (mano_src/soldati.py)
               'AMMO': ('hips',), 'BANDOLIER': ('spine', 'chest'), 'CRATE': ('chest',),
               'FLAP': ('chest',), 'STRAP': ('spine', 'chest'), 'ROCKET': ('chest',), 'ARMBAND': ('upperarm',),
               'CROSS_V': ('chest',), 'CROSS_H': ('chest',), 'CROSS_TV': ('chest',), 'CROSS_TH': ('chest',),
               'VISOR': ('head',), 'VISOR_GLASS': ('head',), 'SHOVEL_GRIP': ('chest',), 'SHOVEL_HAFT': ('chest',),
               'SHOVEL_BLADE': ('chest',), 'HANDLE': ('chest',),
               'HOOD': ('neck', 'head'), 'PATCH_SH': ('chest', 'upperarm'), 'PATCH_KNEE': ('thigh', 'shin'),
               'PATCH_CHEST': ('chest',), 'PATCH_BACK': ('chest',), 'FRINGE_HEM': ('hips', 'spine'),
               'FRINGE_MID': ('spine', 'chest'), 'FRINGE_TOP': ('chest',), 'FRINGE_HOOD': ('neck', 'head'),
               'FRINGE_ARM0': ('upperarm',), 'FRINGE_ARM1': ('upperarm', 'forearm'), 'FRINGE_FARM0': ('forearm',),
               'FRINGE_LEG0': ('thigh',), 'FRINGE_LEG1': ('thigh', 'shin'),
               'HAT_BRIM': ('head',), 'HAT': ('head',), 'HAT_BAND': ('head',), 'BINO': ('chest',),
               'BINO_BRIDGE': ('chest',), 'BINO_STRAP': ('chest', 'neck'),
               'COLLAR': ('chest', 'neck'), 'HAIR': ('head',), 'CAP': ('head',), 'CAP_PEAK': ('head',),
               'TANK': ('chest',), 'TANK_BAND': ('chest',), 'TANK_TOP': ('chest',), 'HOSE': ('spine', 'hips'),
               'COATTAIL': ('hips', 'thigh'),
               # a cloth hanging before or behind both legs (a poncho, an apron): mano_src/uomini.py drape
               'PONCHO': ('spine', 'hips', 'thigh.L', 'thigh.R'),
               # a closed tunic to the shins (mano_src/culto_soldati.py)
               'TUNIC': ('hips', 'thigh.L', 'thigh.R', 'shin.L', 'shin.R'),
               # a cape down the back (mano_src/ratti_soldati.py)
               'CAPE': ('chest', 'spine', 'hips', 'thigh.L', 'thigh.R')}


def piece_weights(meshes, arm):
    """Each vertex of each piece weighted to the piece's bones (PIECE_BONES) by inverse distance to the bone segments of
    the A-pose skeleton, to the fourth power: whole inside a bone's length, blended near a joint."""
    ap = a_pose_copy(arm)
    seg = {b.name: (np.array(b.head_local), np.array(b.tail_local)) for b in ap.data.bones}
    bpy.data.objects.remove(ap, do_unlink=True)
    for o in meshes:
        bits = o.name.split('.')
        side = '.' + bits[1] if len(bits) > 1 and bits[1] in ('L', 'R') else ''
        names = [n + side if n + side in seg else n for n in PIECE_BONES[bits[0]]]
        P = np.array([tuple(o.matrix_world @ v.co) for v in o.data.vertices])
        W = []
        for n in names:
            a, b = seg[n]
            t = np.clip((P - a) @ (b - a) / np.dot(b - a, b - a), 0, 1)
            d = np.linalg.norm(P - (a + np.outer(t, b - a)), axis=1)
            W.append(1 / (d + 0.01) ** 4)
        W = np.array(W); W /= W.sum(0)
        W[W < 0.05] = 0; W /= W.sum(0)
        for n, w in zip(names, W):
            g = o.vertex_groups.get(n) or o.vertex_groups.new(name=n)
            for i in np.nonzero(w)[0]:
                g.add([int(i)], float(w[i]), 'REPLACE')


def hand_made(path, faction, allowed=None, arm=None, swap=None):
    """A mesh retopologised by hand over Meshy's model (`mano` in a recipe, design/pipeline-modelli.md 9.3): imported,
    joined, its palette materials kept, flat. It is already at the budget: no collapse, no painting. With `arm`, a
    body of named pieces: each piece weighted to its bones before the join (piece_weights)."""
    keep = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, path))
    new = [o for o in bpy.data.objects if o not in keep]
    meshes = [o for o in new if o.type == 'MESH']
    if arm is not None:
        piece_weights(meshes, arm)
    others = [o.name for o in new if o.type != 'MESH']
    deselect()
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM'); bpy.ops.object.join()
    o = bpy.context.active_object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for n in others:
        if n in bpy.data.objects:
            bpy.data.objects.remove(bpy.data.objects[n], do_unlink=True)
    palette_mats(o, faction, allowed, swap)
    C.flat(o)
    return o


def meshy_weapon(W, old, arm, fx, faction, own=None, palm=None):
    """The hand weapon from Meshy (recipe W, ricette/<arma>.toml), one per LOD: placed on today's rifle `old` (its
    length, its barrel toward the muzzle point `fx`, its magazine down), collapsed to W['triangoli'][0], painted in
    the palette, every vertex held by hand.R; the far LODs are the same weapon in a few boxes (far_weapon). With `mano` in the recipe the
    hand-made mesh (in Meshy's frame) takes the place of Meshy's, as it is."""
    if W.get('mano'):
        return place_weapon(W, hand_made(W['mano'], faction, W.get('colori'), swap=W.get('scambi')), old, arm, fx, faction, False, own, palm)
    keep = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, W['meshy']))
    new = [o for o in bpy.data.objects if o not in keep]
    # Meshy's file may carry a stray untextured cube: only the textured meshes are the weapon
    meshes = [o for o in new if o.type == 'MESH' and any(sl.material and sl.material.use_nodes and any(
        n.type == 'TEX_IMAGE' for n in sl.material.node_tree.nodes) for sl in o.material_slots)]
    deselect()
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM'); bpy.ops.object.join()
    src = bpy.context.active_object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in new:
        if o is not src and o.name in bpy.data.objects:
            bpy.data.objects.remove(o, do_unlink=True)
    C.clean(src, 0.005)
    return place_weapon(W, src, old, arm, fx, faction, True)


def place_weapon(W, src, old, arm, fx, faction, collapse, own=None, palm=None):
    """The weapon mesh `src` (in Meshy's frame: W['canna'], W['sotto']) laid on today's rifle `old`, then (collapse)
    reduced to W['triangoli'][0] and painted from its texture, held by hand.R.
    With `own` (metres, the soldier recipe's `arma_avanti`) the weapon keeps its own length, as drawn on its sheet, and
    its muzzle goes to today's muzzle point moved `own` along the barrel (the grip under the hand): the report's
    'bocca' is the new muzzle point, where FX.muzzle goes.
    With `palm` (the right palm at rest, animazioni.py) and the recipe's `presa`, the weapon's grip point goes into the
    palm instead, its axes as today's rifle's; the report's 'presa' is its rest frame for animazioni.hold, and the
    upright check waits until the clips are held."""
    # today's rifle's frame, and Meshy's from the recipe
    op = np.array([tuple(old[0].matrix_world @ v.co) for v in old[0].data.vertices])
    f_o, d_o, m_o, len_o = axis_frame(op, np.array(tuple(fx)))
    d_o = aim_down(arm, f_o, d_o)
    d_o /= np.linalg.norm(d_o)
    sp = np.array([tuple(v.co) for v in src.data.vertices])
    f_n = np.array(W['canna'], float); d_n = np.array(W['sotto'], float)
    t = sp @ f_n; m_n = sp.mean(0) + f_n * ((t.min() + t.max()) / 2 - sp.mean(0) @ f_n)
    s = len_o / (t.max() - t.min())
    A = np.stack([f_n, d_n, np.cross(f_n, d_n)], 1); B = np.stack([f_o, d_o, np.cross(f_o, d_o)], 1)
    rot = B @ A.T
    if palm is not None and W.get('presa'):
        # held as a hand holds a grip (animazioni.new_rest), its grip point in the palm; today's rifle's frame kept as
        # the gun's pose in the old clips ('old')
        import animazioni as AN
        sc_ = 1.0 if own is not None else s
        Rn, palm0 = AN.new_rest(arm)                                # armature space
        Aw = arm.matrix_world; Aw3 = Aw.to_3x3(); Ai = Aw.inverted()
        Rc = Matrix([list(r) for r in A])                           # Meshy's axes (barrel, down, across) as columns
        rot_new = (Aw3 @ Rn) @ Rc.transposed()                      # the mesh is in world space
        g = Vector(tuple(W['presa']['destra']))
        # the palm against the grip's right side: the grip's middle on the gun's left of the palm (the forearm then
        # runs along the stock's right side, where a shooter's arm is, not inside the stock)
        grip0 = palm0 + Rn.col[2] * AN.PALM_TO_GRIP_M
        M = Matrix.Translation(Aw @ grip0) @ rot_new.to_4x4() @ Matrix.Scale(sc_, 4) @ Matrix.Translation(-g)
        tip_n = m_n + f_n * (t.max() - t.min()) / 2
        if own is None:
            M_old = Matrix.Translation(Vector(m_o)) @ Matrix([list(r) + [0] for r in rot] + [[0, 0, 0, 1]]) @ Matrix.Scale(s, 4) @ Matrix.Translation(Vector(-m_n))
        else:
            fxa = np.array(tuple(fx)); line = m_o + f_o * np.dot(fxa - m_o, f_o)
            M_old = Matrix.Translation(Vector(line + f_o * own)) @ Matrix([list(r) + [0] for r in rot] + [[0, 0, 0, 1]]) @ Matrix.Translation(Vector(-tip_n))
        old_pose = (Ai.to_3x3() @ Matrix([list(r) for r in B])).to_4x4(); old_pose.translation = Ai @ (M_old @ g)
        new_pose = Rn.to_4x4(); new_pose.translation = grip0.copy()      # the grip's middle, as old_pose's
        pts = {k: (Ai @ (M @ Vector(tuple(W['presa'][k]))) if k in W['presa'] else None) for k in ('destra', 'sinistra', 'calcio')}
        pts['impugnatura'] = pts['destra']                          # the grip's middle, where the right fist closes
        pts['destra'] = pts['destra'] - Rn.col[2] * AN.PALM_TO_GRIP_M   # the right palm, on its right side
        if W['presa'].get('sinistra_pugno'):
            # a front grip held in a fist as the right: its middle where the fist closes, the left palm on its left side
            pts['impugnatura_sinistra'] = pts['sinistra']
            pts['sinistra'] = pts['sinistra'] + Rn.col[2] * AN.PALM_TO_GRIP_M
        report = {'lunghezza_m': round(float((t.max() - t.min()) * sc_), 3), 'scala': round(float(sc_), 4),
                  'bocca': [round(float(x), 4) for x in (M @ Vector(tuple(tip_n)))],
                  'presa': {'barrel': Rn.col[0].copy(), 'down': Rn.col[1].copy(), 'new': new_pose, 'old': old_pose,
                            'pugno': bool(W['presa'].get('sinistra_pugno')),
                            'spalla': Vector(tuple(W['presa']['spalla'])) if 'spalla' in W['presa'] else None,
                            'dita_sinistra': W['presa'].get('dita_sinistra'), 'porto': W['presa'].get('porto'), **pts}}
        f_o = np.array(tuple(Rn.col[0])); d_o = np.array(tuple(Rn.col[1]))
    elif own is None:
        M = Matrix.Translation(Vector(m_o)) @ Matrix([list(r) + [0] for r in rot] + [[0, 0, 0, 1]]) @ Matrix.Scale(s, 4) @ Matrix.Translation(Vector(-m_n))
        report = {'lunghezza_m': round(float(len_o), 3), 'scala': round(float(s), 4)}
    else:
        # its own length: the muzzle end of its axis line onto today's muzzle point, moved `own` along the barrel; the
        # axis line through today's weapon's middle, so the gun keeps today's height and side in the hand
        tip_n = m_n + f_n * (t.max() - t.min()) / 2
        fxa = np.array(tuple(fx))
        line = m_o + f_o * np.dot(fxa - m_o, f_o)                 # today's muzzle point brought onto today's axis
        tip_o = line + f_o * own
        M = Matrix.Translation(Vector(tip_o)) @ Matrix([list(r) + [0] for r in rot] + [[0, 0, 0, 1]]) @ Matrix.Translation(Vector(-tip_n))
        report = {'lunghezza_m': round(float(t.max() - t.min()), 3), 'scala': 1.0, 'lunghezza_oggi_m': round(float(len_o), 3),
                  'bocca': [round(float(x), 4) for x in tip_o]}
    src.data.transform(M)
    # the check that stops a weapon mounted upside down: its 'down' toward the ground in every clip it is held in
    if 'presa' not in report:
        report['sotto_z'] = upright_report(arm, d_o, f_o)
    report['_assi'] = (f_o, d_o)
    out = []
    for i, target in enumerate(W['triangoli'][:1]):
        o = src.copy(); o.data = src.data.copy(); o.name = 'ARMA_N%d' % i
        bpy.context.scene.collection.objects.link(o)
        rep = {}
        if collapse:
            collapse_to(o, target)
            C.paint(o, faction, 1e-6, rep, W.get('colori'), W.get('tono', 'sposta'))
        else:
            rep['colori'] = sorted({m.name for m in o.data.materials})
        while o.data.uv_layers:
            o.data.uv_layers.remove(o.data.uv_layers[0])
        C.flat(o)
        g = o.vertex_groups.new(name='hand.R'); g.add(list(range(len(o.data.vertices))), 1.0, 'REPLACE')
        o.parent = arm; o.matrix_parent_inverse = arm.matrix_world.inverted()
        m = o.modifiers.new('Armature', 'ARMATURE'); m.object = arm
        out.append(o)
        report['lod%d' % i] = [tri_count(o), rep.get('colori')]
    bpy.data.objects.remove(src, do_unlink=True)
    bpy.data.objects.remove(old[0], do_unlink=True)
    if 'presa' not in report:
        report['lod_lontani'] = 'fucile di oggi'
        return out + list(old[1:]), report
    # the far LODs: this same weapon in a few boxes. Until 2026-12-24 they were today's rifle's own pieces, left as the
    # old hand held it: from 55 m on, every man's weapon pointed 33 degrees up when he aimed
    B3 = (arm.matrix_world.to_3x3() @ Matrix((report['presa']['barrel'], report['presa']['down'],
                                              report['presa']['barrel'].cross(report['presa']['down']))).transposed())
    for o in old[1:]:
        out.append(far_weapon(out[0], arm, B3, max(2, round(tri_count(o) / 12)), o.name))
        bpy.data.objects.remove(o, do_unlink=True)
    report['lod_lontani'] = [tri_count(o) for o in out[1:]]
    return out, report


FAR_SLICES = 16                    # the weapon cut in this many slices along its barrel, before they are merged in boxes


def far_weapon(near, arm, axes, boxes, name):
    """`near`, a placed weapon, in `boxes` boxes along its own axes (`axes`, world: the barrel, down, across): its pieces
    cut in slices along the barrel, then the two whose box adds the least empty volume merged, again and again. Each box
    has the colour of most of its surface. Held by hand.R."""
    me = near.data; Ai = axes.transposed(); mw = near.matrix_world
    P = np.array([tuple(Ai @ (mw @ v.co)) for v in me.vertices])
    me.calc_loop_triangles()
    lead = list(range(len(P)))                                      # the pieces: vertices joined by faces, or by place

    def root(i):
        while lead[i] != i:
            i = lead[i]
        return i
    at = {}
    for i, p in enumerate(P):
        k = tuple(np.round(p, 5)); lead[root(i)] = root(at.setdefault(k, i))
    for f in me.polygons:
        for i in f.vertices[1:]:
            lead[root(i)] = root(f.vertices[0])
    x0, x1 = P[:, 0].min(), P[:, 0].max(); step = (x1 - x0) / FAR_SLICES
    cell = {}
    for t in me.loop_triangles:
        a, b, c = P[list(t.vertices)]
        n = max(2, int(np.ceil(max(np.linalg.norm(b - a), np.linalg.norm(c - a), np.linalg.norm(c - b)) / 0.01)))
        col = me.polygons[t.polygon_index].material_index
        for i in range(n + 1):
            for j in range(n + 1 - i):
                q = a + (b - a) * i / n + (c - a) * j / n
                k = (root(t.vertices[0]), min(FAR_SLICES - 1, int((q[0] - x0) / step)))
                lo, hi, area = cell.setdefault(k, (q.copy(), q.copy(), {}))
                np.minimum(lo, q, out=lo); np.maximum(hi, q, out=hi)
                area[col] = area.get(col, 0.0) + t.area / n ** 2
    parts = [cell[k] for k in sorted(cell)]

    def volume_of(p):
        return float(np.prod(np.maximum(p[1] - p[0], 0.004)))

    def merged(p, q):
        area = dict(p[2])
        for k, v in q[2].items():
            area[k] = area.get(k, 0.0) + v
        return np.minimum(p[0], q[0]), np.maximum(p[1], q[1]), area
    while len(parts) > boxes:
        i, j = min(((i, j) for i in range(len(parts)) for j in range(i)),
                   key=lambda k: volume_of(merged(parts[k[0]], parts[k[1]])) - volume_of(parts[k[0]]) - volume_of(parts[k[1]]))
        m = merged(parts[i], parts[j]); parts = [p for k, p in enumerate(parts) if k not in (i, j)] + [m]
    V, F, M = [], [], []
    for lo, hi, area in parts:
        n = len(V)
        V += [tuple(axes @ Vector((x, y, z))) for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])]
        F += [tuple(n + i for i in f) for f in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))]
        M += [max(sorted(area), key=area.get)] * 6
    far = bpy.data.meshes.new(name); far.from_pydata(V, [], F)
    for m in me.materials:
        far.materials.append(m)
    far.polygons.foreach_set('material_index', M); far.update()
    o = bpy.data.objects.new(name, far); bpy.context.scene.collection.objects.link(o)
    import bmesh
    bm = bmesh.new(); bm.from_mesh(far); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bmesh.ops.triangulate(bm, faces=bm.faces); bm.to_mesh(far); bm.free()
    o.vertex_groups.new(name='hand.R').add(list(range(len(far.vertices))), 1.0, 'REPLACE')
    o.parent = arm; o.matrix_parent_inverse = arm.matrix_world.inverted()
    o.modifiers.new('Armature', 'ARMATURE').object = arm
    return o


def hand_key(body):
    """The palette key of the body's mitts (the faces held wholly by a hand bone): 'skin' for bare hands, the glove's
    key for a gloved man (mano_src/predoni.py gloves); None without mitts."""
    gi = {body.vertex_groups[n].index for n in ('hand.L', 'hand.R') if n in body.vertex_groups}
    me = body.data
    hand_v = {v.index for v in me.vertices if any(g.group in gi and g.weight > 0.99 for g in v.groups)}
    count = {}
    for f in me.polygons:
        if all(i in hand_v for i in f.vertices) and f.material_index < len(me.materials):
            m = me.materials[f.material_index].name
            count[m] = count.get(m, 0) + 1
    if not count:
        return None
    return max(count, key=count.get).split('.', 1)[-1]


def glove_fists(weapon, key, faction, allowed=None):
    """The fists (their own mesh in the palette's skin, animazioni.fists) in the glove's colour: every skin slot there
    is the fists'."""
    mats = weapon.data.materials
    for i, m in enumerate(mats):
        if m is not None and m.name == 'VC.skin':
            mats[i] = C.colour_mat(key, faction, allowed)


def drop_hands(body):
    """The faces held wholly by a hand bone (the mitts), taken off the body; how many."""
    import bmesh
    gi = {body.vertex_groups[n].index for n in ('hand.L', 'hand.R') if n in body.vertex_groups}
    me = body.data
    hand_v = {v.index for v in me.vertices if any(g.group in gi and g.weight > 0.99 for g in v.groups)}
    bm = bmesh.new(); bm.from_mesh(me); bm.verts.ensure_lookup_table()
    faces = [f for f in bm.faces if all(v.index in hand_v for v in f.verts)]
    n = len(faces)
    bmesh.ops.delete(bm, geom=faces, context='FACES_ONLY')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bm.to_mesh(me); bm.free()
    return n


def join(into, other):
    deselect(); into.select_set(True); other.select_set(True); bpy.context.view_layer.objects.active = into
    bpy.ops.object.join()


def poses_sheet(arm, path):
    """Six poses side by side, from the front-left three-quarter: the weights' quick look."""
    sc = bpy.context.scene
    sc.render.engine = 'BLENDER_WORKBENCH'; sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'TEXTURE'
    sc.view_settings.view_transform = 'Standard'
    w, h = 360, 480
    sc.render.resolution_x, sc.render.resolution_y = w, h
    cam = bpy.data.cameras.new('CP'); cam.type = 'ORTHO'; cam.ortho_scale = 2.3
    co = bpy.data.objects.new('CP', cam); sc.collection.objects.link(co); sc.camera = co
    co.location = (-3.0, -3.0, 2.2); co.rotation_mode = 'QUATERNION'
    co.rotation_quaternion = (Vector((0, 0, 0.8)) - co.location).to_track_quat('-Z', 'Y')
    for o in bpy.data.objects:
        if o.name.startswith(('BODY_LOD', 'ARMA_LOD')):
            o.hide_render = True
    ad = arm.animation_data
    files = []
    for name, t in POSES:
        act = bpy.data.actions.get(name)
        if not act:
            continue
        ad.action = act
        fs, fe = act.frame_range
        sc.frame_set(int(round(fs + (fe - fs) * t)))
        f = path.replace('.png', '_%s.png' % name); sc.render.filepath = f
        bpy.ops.render.render(write_still=True); files.append(f)
    ad.action = None
    big = np.ones((h, w * len(files), 4), dtype=np.float32)
    for i, f in enumerate(files):
        im = bpy.data.images.load(f)
        big[:, i * w:(i + 1) * w, :] = np.array(im.pixels[:], dtype=np.float32).reshape(h, w, 4)
        bpy.data.images.remove(im)
    out = bpy.data.images.new('sheet', w * len(files), h)
    out.pixels[:] = big.ravel(); out.filepath_raw = path; out.file_format = 'PNG'; out.save()
    for f in files:
        os.remove(f)


def main():
    with open(os.path.abspath(sys.argv[-1]), 'rb') as f:
        R = tomllib.load(f)
    global SHEETS, EVEN, VOXEL
    SHEETS, EVEN, VOXEL = R.get('lamine', False), R.get('tinte', False), R.get('maglia', VOXEL)
    aid = R['id']
    out_dir = os.path.join(C.ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', aid); os.makedirs(out_dir, exist_ok=True)
    report = {'id': aid, 'ricetta_v': R.get('v', 1)}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    # the game's skeleton, clips and old rifle
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, R['scheletro']))
    arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
    old = [bpy.data.objects[n] for n in ('BODY', 'BODY_LOD1', 'BODY_LOD2')]
    weapon = [take_faces(o, lambda m: m in WEAPON_MATS, 'ARMA_%d' % i) for i, o in enumerate(old)]
    for o in old:
        bpy.data.objects.remove(o, do_unlink=True)
    if R.get('senza_arma'):
        # a man with empty hands (the biker on his grips): the skeleton's old rifle left out
        for o in weapon:
            o.data.clear_geometry()
    anim = R.get('animazioni') is not None
    if anim:
        # the clips from motion capture (animazioni.py): the recipe's Mixamo files in place of the clips of their names
        import animazioni as AN
        AN.clips_from(R, C.ROOT, arm, report)
    if R.get('clip_mano'):
        # clips made by hand on this skeleton where Mixamo has none (clip_mano.py: the biker's ride), with their numbers
        import animazioni as AN
        import clip_mano as CM
        made = CM.make_all(R, arm, report)
        info = json.loads(arm['anims']) if 'anims' in arm else {}
        for n in made:
            info[n] = AN.clip_meta(arm, n)
        arm['anims'] = json.dumps(info)
    if R.get('senza_clip'):
        # clips the game never plays, taken off the model (director 2026-12-19: «nel gioco nessun soldato striscia o si
        # sdraia»): the action, its track and its numbers in the `anims` extra
        info = json.loads(arm['anims']) if 'anims' in arm else {}
        for n in R['senza_clip']:
            if n in bpy.data.actions:
                bpy.data.actions.remove(bpy.data.actions[n])
            info.pop(n, None)
        if 'anims' in arm:
            arm['anims'] = json.dumps(info)
        report['clip_tolte'] = list(R['senza_clip'])
    if R.get('arma'):
        # the hand weapon from its own Meshy model, in place of today's rifle (read in the rest pose)
        if arm.animation_data:
            arm.animation_data.action = None
        for pb in arm.pose.bones:
            pb.location = (0, 0, 0); pb.rotation_quaternion = (1, 0, 0, 0); pb.scale = (1, 1, 1)
        bpy.context.view_layer.update()
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'ricette', R['arma'] + '.toml'), 'rb') as f:
            W = tomllib.load(f)
        if R.get('arma_colori'):                                     # another faction's weapon: its colours in this one's
            sw = R['arma_colori']; W = dict(W, scambi=sw, colori=[sw.get(k, k) for k in W.get('colori', [])] or None)
        fx = bpy.data.objects['FX.muzzle'].matrix_world.translation
        palm = (arm.matrix_world @ AN.palm_world(arm, 'R')) if anim else None
        weapon, report['arma'] = meshy_weapon(W, weapon, arm, fx, R['fazione'], R.get('arma_avanti'), palm)
        f_o, d_o = report['arma'].pop('_assi')
        if anim and 'presa' in report['arma']:
            # every clip held on the weapon's own grip points, then the checks: palms on the grips, the barrel on the
            # line of the shot, the gun never upside down
            gun = report['arma'].pop('presa')
            gun['rinculo'] = R.get('rinculo')                     # a fire clip made from the aim (animazioni.kick_at)
            gun['sinistra_libera'] = tuple(R.get('sinistra_libera', ()))  # clips with the left hand off the weapon
            report['canna'] = [round(float(x), 5) for x in (arm.matrix_world.to_3x3() @ gun['barrel'])]
            AN.hold(arm, gun, set(report.get('mixamo', {})))
            if report.get('mixamo'):
                # the Mixamo clips' numbers for the game (loop, speed, frames, the hips' turn and tilt), as soldier.py's
                info = json.loads(arm['anims'])
                for n in report['mixamo']:
                    info[n] = AN.clip_meta(arm, n)
                arm['anims'] = json.dumps(info)
                report['clip_mixamo'] = {n: info[n] for n in report['mixamo']}
            report['prese'] = AN.grip_report(arm, gun)
            report['polsi'] = AN.wrist_report(arm)
            report['mira'] = AN.aim_report(arm, gun)
            report['arma']['sotto_z'] = upright_report(arm, d_o, f_o)
            # the fists shaped round this gun, in place of the body's mitts (joined into the near body by finish: they
            # are his hands, and stay when the gun leaves them)
            pugni = AN.fists(arm, gun, weapon[0], R['fazione'])
            report['pugni_mm_dentro'] = AN.fist_report(arm, gun, weapon[0], pugni)
            report['pugni_triangoli'] = tri_count(pugni)
        if 'bocca' in report['arma']:
            # the shot leaves from the new muzzle: FX.muzzle moved there, its parent bone kept
            e = bpy.data.objects['FX.muzzle']
            mw = e.matrix_world.copy(); mw.translation = Vector(report['arma']['bocca']); e.matrix_world = mw
    w_tris = [tri_count(o) for o in weapon]
    report['triangoli_arma'] = w_tris
    if R.get('mano'):
        # the body retopologised by hand over Meshy's (2026-12-18): already in the game's frame and the mannequin's
        # A-pose, at its budget, in the palette's colours, the helmet its own piece. Only weights and the far LODs.
        body = hand_made(R['mano'], R['fazione'], R.get('colori'), arm)
        body.name = 'BODY'
        report['modo'] = 'mano'
        report['triangoli_corpo'] = tri_count(body)
        report['gruppi_pesi'] = bind(body, arm, auto=False)
        lods = [body] + [decimated(body, arm, n, t - w) for n, t, w in zip(('BODY_LOD1', 'BODY_LOD2'), LOD_TRIS[1:], w_tris[1:])]
        if anim and 'pugni_triangoli' in report:
            key = hand_key(body)
            if key and key != 'skin':                               # gloves: the fists in the gloves' colour
                glove_fists(bpy.data.objects['PUGNI'], key, R['fazione'], R.get('colori'))
                report['pugni_colore'] = key
            report['mani_tolte'] = drop_hands(body)                 # the near body's mitts: the fists take their place
        return finish(R, aid, arm, lods, weapon, report, out_dir)
    keep = set(bpy.data.objects)
    # the Meshy body
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, R['meshy']))
    new = [o for o in bpy.data.objects if o not in keep]
    meshes = [o for o in new if o.type == 'MESH']
    deselect()
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
    bpy.ops.object.join()
    body = bpy.context.active_object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in new:
        if o is not body and o.name in bpy.data.objects:
            bpy.data.objects.remove(o, do_unlink=True)
    body.name = 'BODY'
    report['scala'] = round(float(C.place(body, R)), 4)
    block = C.BLOCK / MODEL_SCALE
    report['facce_tolte'] = C.clean(body, block / 2)
    report['facce_meshy'] = len(body.data.polygons)
    if R.get('modo', 'intero') == 'intero':
        # Meshy's mesh and texture kept whole (director, 2026-12-18: the reduced, repainted soldier threw away what the
        # sheet and Meshy were paid for). Only the far LODs are reduced; the near one is Meshy's own.
        report['modo'] = 'intero'
        C.flat(body)
        report['gruppi_pesi'] = bind(body, arm)
        lods = [body]
        for n, t in (('BODY_LOD1', LOD_INTERO[1]), ('BODY_LOD2', LOD_INTERO[2])):
            o = body.copy(); o.data = body.data.copy(); o.name = n
            bpy.context.scene.collection.objects.link(o)
            o.modifiers.clear()
            collapse_to(o, t)
            m = o.modifiers.new('Armature', 'ARMATURE'); m.object = arm
            lods.append(o)
    else:
        # the palette way (director, 2026-12-18: Meshy's shape at 800 triangles, the palette's full colours; under the
        # filter 3108 and 800 triangles give the same blocks, and what reads is the contrast between the parts).
        # Meshy's own mesh is collapsed straight to the budget (no planar dissolve first: its long slivers collapse into
        # spikes), then painted face by face from its texture, so the colours follow the reduced faces.
        report['modo'] = 'palette'
        report['testa_corpo'] = collapse_soldier(body, LOD_TRIS[0] - w_tris[0], arm, R.get('testa_triangoli', HEAD_TRIS))
        C.paint(body, R['fazione'], block ** 2 * R.get('isole_k', 1.0), report, R.get('colori'), R.get('tono', 'sposta'))
        while body.data.uv_layers:                                  # the texture is read; the game draws none
            body.data.uv_layers.remove(body.data.uv_layers[0])
        C.flat(body)
        report['gruppi_pesi'] = bind(body, arm)
        report['parti'] = paint_parts(body, R)
        # the far LODs: Meshy's thin parts stop the collapse near 550 triangles, so they are voxel remeshes that take
        # this body's colours and weights (decimated)
        lods = [body] + [decimated(body, arm, n, t - w) for n, t, w in zip(('BODY_LOD1', 'BODY_LOD2'), LOD_TRIS[1:], w_tris[1:])]
    finish(R, aid, arm, lods, weapon, report, out_dir)


def finish(R, aid, arm, lods, weapon, report, out_dir):
    """The LODs joined with their weapons, parented, the clips as NLA tracks, exported; the poses sheet, the .blend and
    the report."""
    for o in lods:
        o.parent = arm; o.matrix_parent_inverse = arm.matrix_world.inverted()
    fists = bpy.data.objects.get('PUGNI')
    if fists is not None:
        join(lods[0], fists)                     # the fists are his hands: they stay with the body when the gun goes
    tris = []
    for o, wpn, n, an in zip(lods, weapon, ('BODY', 'BODY_LOD1', 'BODY_LOD2'), ('ARMA', 'ARMA_LOD1', 'ARMA_LOD2')):
        C.flat(o)
        o.name = n; o.data.name = aid + '_' + n.lower()
        tris.append(tri_count(o) + tri_count(wpn))
        if len(wpn.data.polygons):
            # the weapon a node of its own beside its body, held by hand.R: the game takes it out of the hands of a man
            # who surrenders (src/presentation/soldier_model.rs, the clip «resa»)
            wpn.parent = arm; wpn.matrix_parent_inverse = arm.matrix_world.inverted()
            C.flat(wpn)
            wpn.name = an; wpn.data.name = aid + '_' + an.lower()
        else:
            bpy.data.objects.remove(wpn, do_unlink=True)
    report['triangoli'] = tris
    # the clips as NLA tracks named as themselves, as soldier.py exports them
    ad = arm.animation_data or arm.animation_data_create()
    for tr in list(ad.nla_tracks):
        ad.nla_tracks.remove(tr)
    ad.action = None
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        tr = ad.nla_tracks.new(); tr.name = act.name
        st = tr.strips.new(act.name, int(act.frame_range[0]), act); st.name = act.name
    for pb in arm.pose.bones:
        pb.location = (0, 0, 0); pb.rotation_quaternion = (1, 0, 0, 0); pb.scale = (1, 1, 1)
    arm['budget'] = LOD_TRIS[0]; arm['tris'] = tris[0]; arm['lods'] = json.dumps(tris)
    report['clip'] = [t.name for t in ad.nla_tracks]
    dst = os.path.join(C.ROOT, R.get('uscita', 'assets/models/%s.glb' % aid))
    bpy.ops.export_scene.gltf(filepath=dst, export_format='GLB', export_apply=False, export_extras=True, export_yup=True,
                              export_cameras=False, export_lights=False, export_skins=True, export_animations=True,
                              export_animation_mode='NLA_TRACKS', export_force_sampling=True)
    for tr in ad.nla_tracks:
        tr.mute = True
    poses_sheet(arm, os.path.join(out_dir, 'pose.png'))
    for tr in ad.nla_tracks:
        tr.mute = False
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(out_dir, aid + '.blend'))
    report['glb'] = os.path.relpath(dst, C.ROOT).replace('\\', '/')
    with open(os.path.join(out_dir, 'costruisci.json'), 'w', encoding='utf-8') as f:
        json.dump(report, f, ensure_ascii=False, indent=1)
    print('SOLDATO', json.dumps(report, ensure_ascii=False))


if __name__ == '__main__':
    main()
