"""The soldiers' clips from motion capture (director 2026-12-19: «Mixamo»), held on their own weapon, with the checks.

Used by soldato.py when a soldier's recipe has `animazioni`:
  animazioni = { cartella = "references/anim/mixamo", clip = { idle = "fuciliere_fermo.fbx", walk = "...", ... } }
1. `retarget`: a Mixamo clip (FBX, its own skeleton in a T-pose, 30 fps) brought onto the game's skeleton (the
   contract's 17 bones, arms down), bone by bone in the world: each bone takes the turn of its Mixamo bone from that
   bone's rest, laid on the two rests' difference, so it points where the actor's bone points; the hips' height
   scaled by the two skeletons' hips heights; sampled at the game's 24 frames a second. The fingers are dropped.
2. `hold`: the weapon (rigid on hand.R, its grip in the palm, place_weapon) held at every frame. In the aim and fire
   clips it is laid on the line of the shot, level and straight ahead, its stock on the right shoulder, and both arms
   reach it by two-bone IK (elbows where the actor's are); in the other clips it goes where the actor's right hand
   takes it, and the left arm reaches its handguard. The palms land on the recipe's `presa` points.
3. The checks, which stop the build: each palm on its grip point (`GRIP_TOL_M`), the barrel on the line of the shot
   in the aim and fire clips (`AIM_TOL_DEG`), the gun never upside down (soldato.upright_report).
The raw Mixamo files stay out of git (Adobe's terms allow them in a sold game, not handed on as they are)."""
import os
import numpy as np
import bpy
from mathutils import Matrix, Vector

FPS = 24                                   # the game's clips (tools/asset-pipeline/soldier.py FPS)
PALM = 0.55                                # the palm's middle along the hand bone, from the wrist (share of its length)
GRIP_TOL_M = 0.015
AIM_TOL_DEG = 3.0
AIM_FORWARD = np.array([0.0, -1.0, 0.0])   # the model's forward in Blender (-y)
AIM_CLIPS = ('aim', 'crouch_aim', 'fire', 'prone')
FREE_LEFT = ('reload', 'hit', 'death_1', 'death_2', 'death_3', 'throw', 'crawl')   # the left hand leaves the gun (crawling, it pulls)
SHOULDER_OFFSET = Vector((0.0, -0.035, -0.035))     # the stock's heel from the shoulder joint: a little forward and down
BLADE_STEP_DEG, BLADE_MAX_DEG = 5.0, 50.0
CARRY_MAX_DEG = 60.0                                # the most the gun turns about the right palm for the left hand           # the shoulders turned (left one forward) until the left hand reaches

# the contract's bones from Mixamo's (mixamorig:<name>); Spine1 and the shoulders are carried by their neighbours
MIXAMO = {'hips': 'Hips', 'spine': 'Spine', 'chest': 'Spine2', 'neck': 'Neck', 'head': 'Head',
          'upperarm.L': 'LeftArm', 'forearm.L': 'LeftForeArm', 'hand.L': 'LeftHand',
          'upperarm.R': 'RightArm', 'forearm.R': 'RightForeArm', 'hand.R': 'RightHand',
          'thigh.L': 'LeftUpLeg', 'shin.L': 'LeftLeg', 'foot.L': 'LeftFoot',
          'thigh.R': 'RightUpLeg', 'shin.R': 'RightLeg', 'foot.R': 'RightFoot'}
ORDER = ['hips', 'spine', 'chest', 'neck', 'head', 'upperarm.L', 'forearm.L', 'hand.L', 'upperarm.R', 'forearm.R',
         'hand.R', 'thigh.L', 'shin.L', 'foot.L', 'thigh.R', 'shin.R', 'foot.R']


# ---- small helpers ----------------------------------------------------------------------------------------------------
def rot_between(a, b):
    """The shortest rotation (3x3 Matrix) taking vector a onto vector b."""
    a = Vector(a).normalized(); b = Vector(b).normalized()
    return a.rotation_difference(b).to_matrix()


def use_clip(arm, act):
    ad = arm.animation_data or arm.animation_data_create()
    for tr in ad.nla_tracks:
        tr.mute = True
    ad.action = act
    return ad


def rest(arm):
    if arm.animation_data:
        arm.animation_data.action = None
    for b in arm.pose.bones:
        b.location = (0, 0, 0); b.rotation_quaternion = (1, 0, 0, 0); b.scale = (1, 1, 1)
    bpy.context.view_layer.update()


def frames(act):
    f0, f1 = act.frame_range
    return list(range(int(round(f0)), int(round(f1)) + 1))


def palm_local(arm, side):
    b = arm.data.bones['hand.' + side]
    return Vector((0.0, b.length * PALM, 0.0))


def palm_world(arm, side):
    """The palm's middle in the armature's space, at the pose now."""
    pb = arm.pose.bones['hand.' + side]
    return pb.matrix @ palm_local(arm, side)


def key(arm, names, f):
    for n in names:
        pb = arm.pose.bones[n]
        pb.keyframe_insert('rotation_quaternion', frame=f)
        if n == 'hips':
            pb.keyframe_insert('location', frame=f)


# ---- 1. retarget ------------------------------------------------------------------------------------------------------
def retarget(arm, fbx, name, in_place=True):
    """The Mixamo clip in `fbx` as the action `name` on `arm` (replacing one of that name), at FPS frames a second.
    Returns the action and its length in frames."""
    keep = set(bpy.data.objects); acts = set(bpy.data.actions)
    bpy.ops.import_scene.fbx(filepath=fbx, automatic_bone_orientation=False)
    src = next(o for o in bpy.data.objects if o not in keep and o.type == 'ARMATURE')
    new_acts = [a for a in bpy.data.actions if a not in acts]
    sact = src.animation_data.action if src.animation_data and src.animation_data.action else new_acts[0]
    pre = next(b.name[:-len('Hips')] for b in src.data.bones if b.name.endswith('Hips'))
    sc = bpy.context.scene
    # the two rests, in the world
    rest(arm)
    O0 = {n: (arm.matrix_world @ arm.data.bones[n].matrix_local).to_3x3() for n in ORDER}
    src_ad = src.animation_data or src.animation_data_create()
    src_ad.action = None
    for b in src.pose.bones:
        b.location = (0, 0, 0); b.rotation_quaternion = (1, 0, 0, 0); b.rotation_euler = (0, 0, 0); b.scale = (1, 1, 1)
    bpy.context.view_layer.update()
    M0 = {n: (src.matrix_world @ src.pose.bones[pre + m].matrix).to_3x3() for n, m in MIXAMO.items()}
    hip0 = (src.matrix_world @ src.pose.bones[pre + 'Hips'].matrix).translation.copy()
    our_hip0 = (arm.matrix_world @ arm.data.bones['hips'].matrix_local).translation.copy()
    k = our_hip0.z / hip0.z
    # each bone: our orientation = the actor's now x the actor's rest inverse x (our rest turned so its bone lies
    # along the actor's rest bone)
    Cb = {}
    for n in ORDER:
        ours_y = O0[n].col[1]; theirs_y = M0[n].col[1]
        Cb[n] = M0[n].inverted() @ rot_between(ours_y, theirs_y) @ O0[n]
    src_ad.action = sact
    sf0, sf1 = sact.frame_range
    src_fps = sc.render.fps / sc.render.fps_base
    n_frames = int(round((sf1 - sf0) / src_fps * FPS))
    if name in bpy.data.actions:
        bpy.data.actions.remove(bpy.data.actions[name])
    act = bpy.data.actions.new(name)
    use_clip(arm, act)
    for f in range(n_frames + 1):
        t = sf0 + f / FPS * src_fps
        sc.frame_set(int(t), subframe=t - int(t)); bpy.context.view_layer.update()
        S = {n: (src.matrix_world @ src.pose.bones[pre + m].matrix) for n, m in MIXAMO.items()}
        hip = S['hips'].translation
        for n in ORDER:
            Rw = S[n].to_3x3() @ Cb[n]                       # world orientation wanted
            pb = arm.pose.bones[n]
            Mw = Rw.to_4x4()
            if n == 'hips':
                p = Vector(((0.0 if in_place else hip.x - hip0.x) * k, (0.0 if in_place else hip.y - hip0.y) * k, hip.z * k))
                p.x += our_hip0.x; p.y += our_hip0.y
                Mw.translation = p
            else:
                Mw.translation = (arm.matrix_world @ pb.matrix).translation
            pb.matrix = arm.matrix_world.inverted() @ Mw
            bpy.context.view_layer.update()
        key(arm, ORDER, f + 1)
        if f == 0:
            travel0 = hip.copy()
    travel = (hip - travel0) * k                                    # the actor's walk in the clip, at our size
    act.frame_range = (1, n_frames + 1)
    act['viaggio'] = (-travel.y) / max(n_frames / FPS, 1e-6)       # m/s along the front (-y), 0 in place
    # the actor's skeleton and its action leave
    for o in [o for o in bpy.data.objects if o not in keep]:
        bpy.data.objects.remove(o, do_unlink=True)
    for a in new_acts:
        if a.name in bpy.data.actions:
            bpy.data.actions.remove(a)
    rest(arm)
    return act, n_frames + 1


LOOPED = ('idle', 'walk', 'run', 'crouch', 'crouch_walk', 'prone', 'crawl', 'aim', 'crouch_aim')


def clip_meta(arm, name):
    """The clip's numbers in the SOLDIER node's `anims` extra, as tools/asset-pipeline/soldier.py writes them: loop,
    the ground speed it was made for (the actor's walk; in place, the planted foot's slide back), frames, fps, the hips'
    turn at its start (degrees, + to his left) and their mean tilt (degrees, + forward): the game turns the torso by the
    two clips' difference when it plays one clip's legs under another's torso."""
    sc = bpy.context.scene
    act = bpy.data.actions[name]
    use_clip(arm, act)
    fr = frames(act)
    H0 = arm.data.bones['hips'].matrix_local.to_3x3()
    yaws, pitches, slide = [], [], []
    prev = None
    for f in fr:
        sc.frame_set(f); bpy.context.view_layer.update()
        R = arm.pose.bones['hips'].matrix.to_3x3() @ H0.inverted()
        fw = R @ Vector((0.0, -1.0, 0.0)); up = R @ Vector((0.0, 0.0, 1.0))
        yaws.append(float(np.degrees(np.arctan2(fw.x, -fw.y))))
        fh = Vector((fw.x, fw.y, 0.0)).normalized()
        pitches.append(float(np.degrees(np.arctan2(-up.dot(fh), up.z))))
        feet = [arm.pose.bones[n].tail.copy() for n in ('foot.L', 'foot.R')]
        if prev is not None:
            low = min(range(2), key=lambda i: feet[i].z)
            slide.append((feet[low].y - prev[low].y) * FPS)       # a planted foot slides back (+y) as fast as he walks
        prev = feet
    rest(arm)
    speed = float(act.get('viaggio', 0.0))
    if name in ('walk', 'run', 'crouch_walk', 'crawl') and speed < 0.2 and slide:
        speed = float(np.median([v for v in slide if v > 0] or [0.0]))
    return {'loop': name in LOOPED, 'speed': round(speed if name in ('walk', 'run', 'crouch_walk', 'crawl') else 0.0, 3),
            'frames': len(fr) - 1 if name in LOOPED else len(fr), 'fps': FPS, 'hips_yaw': round(yaws[0], 2),
            'hips_pitch': round(sum(pitches) / len(pitches), 2)}


# ---- 2. hold ----------------------------------------------------------------------------------------------------------
def two_bone(arm, upper, lower, target, pole_hint=None):
    """The upper and lower bones turned (each the least turn) so the lower bone's tail reaches `target` (armature
    space), the elbow on the side it is now."""
    ua, fa = arm.pose.bones[upper], arm.pose.bones[lower]
    S = ua.head.copy(); l1 = ua.length; l2 = fa.length
    d = target - S; dist = max(1e-4, min(d.length, l1 + l2 - 1e-4)); dn = d.normalized()
    p = (fa.head - S) if pole_hint is None else pole_hint
    pp = p - dn * p.dot(dn)
    if pp.length < 1e-6:
        pp = Vector((0, 0, -1)) - dn * (-dn.z)
    pp.normalize()
    ca = (l1 * l1 + dist * dist - l2 * l2) / (2 * l1 * dist); ca = max(-1.0, min(1.0, ca))
    E = S + dn * (l1 * ca) + pp * (l1 * (1 - ca * ca) ** 0.5)
    R = rot_between(ua.tail - ua.head, E - S).to_4x4()
    ua.matrix = Matrix.Translation(S) @ R @ Matrix.Translation(-S) @ ua.matrix.copy()
    bpy.context.view_layer.update()
    W = S + dn * dist
    R2 = rot_between(fa.tail - fa.head, W - fa.head).to_4x4()
    h = fa.head.copy()
    fa.matrix = Matrix.Translation(h) @ R2 @ Matrix.Translation(-h) @ fa.matrix.copy()
    bpy.context.view_layer.update()


def place_hand(arm, side, rot, palm_at):
    """The arm on `side` reaching so the hand, turned to `rot` (armature space 3x3), has its palm at `palm_at`."""
    wrist = palm_at - rot @ palm_local(arm, side)
    hd = arm.pose.bones['hand.' + side]
    for _ in range(4):                       # the hand's head may sit off the forearm's tail: aim again by the miss
        two_bone(arm, 'upperarm.' + side, 'forearm.' + side, wrist)
        M = rot.to_4x4(); M.translation = hd.head.copy()
        hd.matrix = M
        bpy.context.view_layer.update()
        miss = palm_at - palm_world(arm, side)
        if miss.length < 1e-4:
            break
        wrist = wrist + miss


KNUCKLE_DEG = 30.0       # the right hand's knuckles turned down round the grip from the barrel's line
FINGERS_FWD = 0.6        # the left fingers under the handguard: across the gun, this much forward


def palm_axis(arm, side):
    """The hand bone's own axis (bone space) the palm faces along: the one that points to the body's middle at rest
    (the arms hang down, palms in)."""
    M = arm.data.bones['hand.' + side].matrix_local.to_3x3()
    medial = Vector((-1.0 if side == 'L' else 1.0, 0.0, 0.0))
    best = max(((M.col[i].dot(medial), i) for i in (0, 2)), key=lambda c: abs(c[0]))
    v = Vector((0.0, 0.0, 0.0)); v[best[1]] = 1.0 if best[0] > 0 else -1.0
    return v


def hand_rot(arm, side, fingers, palm_n):
    """The hand's turn (armature space 3x3) with its fingers (the bone's +y) along `fingers` and its palm facing
    `palm_n`."""
    Yl = Vector((0.0, 1.0, 0.0)); Pl = palm_axis(arm, side); Tl = Yl.cross(Pl)
    Yt = Vector(fingers).normalized(); Pt = Vector(palm_n) - Yt * Vector(palm_n).dot(Yt); Pt.normalize(); Tt = Yt.cross(Pt)
    return Matrix((Yt, Pt, Tt)).transposed() @ Matrix((Yl, Pl, Tl)).transposed().inverted()


def new_rest(arm):
    """The gun's rest frame held as a hand holds a pistol grip (director 2026-12-19: «la mano destra penetra
    l'arma»): the palm against the grip's right side, the knuckles KNUCKLE_DEG below the barrel's line, the grip down
    across the hand. Returns the axes (barrel, down, the gun's left) as a 3x3 (columns) and the palm's point, in the
    armature's space at rest."""
    rest(arm)
    H = arm.data.bones['hand.R'].matrix_local.to_3x3()
    Y = H @ Vector((0.0, 1.0, 0.0)); P = (H @ palm_axis(arm, 'R')).normalized()
    Wv = P.cross(Y)
    a = np.radians(KNUCKLE_DEG)
    f0 = Y * np.cos(a) - Wv * np.sin(a); d0 = Y * np.sin(a) + Wv * np.cos(a)
    return Matrix((f0, d0, P)).transposed(), palm_world(arm, 'R')


def left_pose(arm, gun):
    """The left hand's pose (armature space 4x4) with the gun at rest: under the handguard, palm up, fingers across
    toward the gun's right side and forward; on a front grip (`sinistra_pugno`), a fist round it as the right hand's."""
    f0, d0, l0 = gun['barrel'], gun['down'], gun['barrel'].cross(gun['down'])
    if gun.get('pugno'):
        a = np.radians(KNUCKLE_DEG)
        R = hand_rot(arm, 'L', f0 * np.cos(a) + d0 * np.sin(a), -l0)
    else:
        R = hand_rot(arm, 'L', -l0 + f0 * FINGERS_FWD, -d0)
    Q = R.to_4x4(); Q.translation = gun['sinistra'] - R @ palm_local(arm, 'L')
    return Q


def left_reaches(arm, D, gun):
    ua, fa = arm.pose.bones['upperarm.L'], arm.pose.bones['forearm.L']
    w = (D @ gun['QL']).translation
    return (w - ua.head).length <= (ua.length + fa.length) * 0.995


def turn_chest(arm, axis, deg):
    """The chest turned `deg` round `axis` (armature space) about its head; the neck turned back so the head keeps
    its look."""
    ch, nk = arm.pose.bones['chest'], arm.pose.bones['neck']
    neck = nk.matrix.to_3x3().copy()
    h = ch.head.copy()
    R = Matrix.Rotation(np.radians(deg), 4, Vector(axis))
    ch.matrix = Matrix.Translation(h) @ R @ Matrix.Translation(-h) @ ch.matrix.copy()
    bpy.context.view_layer.update()
    N = neck.to_4x4(); N.translation = nk.matrix.translation.copy()
    nk.matrix = N
    bpy.context.view_layer.update()


def densify(arm):
    """Every clip keyed on every bone at every frame, as it plays now: a key `hold` puts at one frame then cannot
    change how the frames around it play (an old clip keys some bones only at its poses)."""
    sc = bpy.context.scene
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        use_clip(arm, act)
        poses = []
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update()
            poses.append((f, {b.name: (b.rotation_quaternion.copy(), b.location.copy()) for b in arm.pose.bones}))
        for f, P in poses:
            for b in arm.pose.bones:
                b.rotation_quaternion, b.location = P[b.name]
                b.keyframe_insert('rotation_quaternion', frame=f)
                b.keyframe_insert('location', frame=f)
    rest(arm)


def hold(arm, gun, mocap=()):
    """Every clip's frames with the weapon held (see the module's notes). `gun` (place_weapon's 'presa'): the gun's
    rest frame in the armature's space ('barrel', 'down', the points 'destra', 'sinistra', 'calcio' or None, 'new'
    and 'old': the gun's rest pose held as now and as today's rifle was). In a clip from motion capture (`mocap`) the
    gun goes where the actor's right hand takes it; in the old clips, where today's rifle was in them."""
    sc = bpy.context.scene
    densify(arm)
    hand_r0 = arm.data.bones['hand.R'].matrix_local.copy()          # the rest hand, which carries the gun
    gun['QL'] = left_pose(arm, gun)
    f0, d0 = gun['barrel'], gun['down']
    G0 = Matrix((f0, d0, f0.cross(d0))).transposed()                # the gun's rest axes as columns
    old_to_new = gun['old'] @ gun['new'].inverted()
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        use_clip(arm, act)
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update()
            Wi = arm.matrix_world.inverted().to_3x3()
            hand_move = arm.pose.bones['hand.R'].matrix @ hand_r0.inverted()
            if act.name in AIM_CLIPS and gun.get('calcio') is not None:
                # the gun on the line of the shot, its stock's heel at the right shoulder; the shoulders turned, the
                # left one forward as a shooter stands, until the left hand reaches the handguard
                fw = Wi @ Vector(tuple(AIM_FORWARD)); dw = Wi @ Vector((0, 0, -1))
                R = Matrix((fw, dw, fw.cross(dw))).transposed() @ G0.inverted()
                blade = 0.0
                while True:
                    shoulder = arm.pose.bones['upperarm.R'].head + Wi @ SHOULDER_OFFSET
                    D = R.to_4x4(); D.translation = shoulder - R @ gun['calcio']   # the gun's move from rest
                    if act.name in FREE_LEFT or left_reaches(arm, D, gun) or blade >= BLADE_MAX_DEG:
                        break
                    turn_chest(arm, Wi @ Vector((0, 0, 1)), -BLADE_STEP_DEG)
                    blade += BLADE_STEP_DEG
            else:
                # the gun where the actor's right hand takes it, or where today's rifle was in an old clip; if the
                # left hand cannot reach its handguard, the gun turned about the right palm toward the left shoulder
                # (carried across the body) until it can
                D = hand_move if act.name in mocap else hand_move @ old_to_new
                if act.name not in FREE_LEFT and not left_reaches(arm, D, gun):
                    P = D @ gun['destra']
                    for _ in range(int(CARRY_MAX_DEG / BLADE_STEP_DEG)):
                        tgt = D @ gun['sinistra']; sh = arm.pose.bones['upperarm.L'].head
                        ax = (tgt - P).cross(sh - P)
                        if ax.length < 1e-6:
                            break
                        Rp = Matrix.Rotation(np.radians(BLADE_STEP_DEG), 4, ax.normalized())
                        D = Matrix.Translation(P) @ Rp @ Matrix.Translation(-P) @ D
                        if left_reaches(arm, D, gun):
                            break
                    # still short (a deep crouch): the left shoulder brought forward as in the aim clips
                    blade = 0.0
                    while not left_reaches(arm, D, gun) and blade < BLADE_MAX_DEG:
                        turn_chest(arm, Wi @ Vector((0, 0, 1)), -BLADE_STEP_DEG)
                        blade += BLADE_STEP_DEG
            place_hand(arm, 'R', (D @ hand_r0).to_3x3(), D @ gun['destra'])
            if act.name not in FREE_LEFT:
                place_hand(arm, 'L', (D @ gun['QL']).to_3x3(), D @ gun['sinistra'])
            key(arm, ['chest', 'neck', 'upperarm.R', 'forearm.R', 'hand.R', 'upperarm.L', 'forearm.L', 'hand.L'], f)
    rest(arm)


# ---- the fists, shaped round the gun ----------------------------------------------------------------------------------
def _prism(bm, pts, ax_u, ax_v, ax_w, w0, w1, at):
    """A prism of the outline pts (u, v) from w0 to w1 along ax_w, at `at` (all armature space)."""
    import bmesh
    a = [bm.verts.new(at + ax_u * u + ax_v * v + ax_w * w0) for u, v in pts]
    b = [bm.verts.new(at + ax_u * u + ax_v * v + ax_w * w1) for u, v in pts]
    n = len(pts)
    bm.faces.new(list(reversed(a))); bm.faces.new(b)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new([a[i], a[j], b[j], b[i]])


def _tube(bm, ax_u, ax_v, ax_w, outer, inner, h0, h1, at):
    """A rectangular tube along ax_w (h0 to h1): outer and inner half-sizes (u, v), the hole for the grip."""
    def ring(hu, hv, w):
        return [bm.verts.new(at + ax_u * su * hu + ax_v * sv * hv + ax_w * w) for su, sv in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    o0, o1 = ring(*outer, h0), ring(*outer, h1); i0, i1 = ring(*inner, h0), ring(*inner, h1)
    for k in range(4):
        j = (k + 1) % 4
        bm.faces.new([o0[k], o0[j], o1[j], o1[k]])
        bm.faces.new([i0[j], i0[k], i1[k], i1[j]])
        bm.faces.new([o0[j], o0[k], i0[k], i0[j]])
        bm.faces.new([o1[k], o1[j], i1[j], i1[k]])


def _near(weapon, at, ax_f, ax_l, ax_d, reach=0.035):
    """The gun's half-width (along ax_l) and its lowest point (along ax_d) within `reach` along ax_f of `at`."""
    V = [weapon.matrix_world @ v.co for v in weapon.data.vertices]
    q = [v - at for v in V if abs((v - at).dot(ax_f)) < reach]
    if not q:
        return 0.03, 0.0
    return max(abs(v.dot(ax_l)) for v in q), max(v.dot(ax_d) for v in q if abs(v.dot(ax_l)) < 0.05)


def fists(arm, gun, weapon, faction):
    """The two fists as one mesh (the palette's skin), shaped round the gun at rest and held rigid by their hands:
    the right a ring round the grip (the grip passes through it), the left a cup under the handguard (its fingers up
    the right side, its thumb up the left) or, on a front grip, a ring as the right's. The left is laid in its hand's
    rest place (the hand's rest x its pose at the gun, inverted), so it lands on the gun when the hand does."""
    import bmesh
    import costruisci as C
    f0, d0 = gun['barrel'], gun['down']; l0 = f0.cross(d0)
    me = bpy.data.meshes.new('PUGNI'); o = bpy.data.objects.new('PUGNI', me); bpy.context.scene.collection.objects.link(o)
    bm = bmesh.new()
    # the right: a ring round the grip, its back of the hand a little thicker on the gun's right side
    hw, _ = _near(weapon, gun['destra'], f0, l0, d0, 0.03)
    _tube(bm, f0, l0, d0, (0.042, max(hw, 0.017) + 0.014), (0.03, max(hw, 0.017) + 0.002), -0.045, 0.045,
          gun['destra'] - l0 * 0.004)
    nr = len(bm.verts)
    # the left, in the gun's rest frame first
    if gun.get('pugno'):
        hw, _ = _near(weapon, gun['sinistra'], f0, l0, d0, 0.03)
        _tube(bm, f0, l0, d0, (0.042, max(hw, 0.017) + 0.014), (0.03, max(hw, 0.017) + 0.002), -0.045, 0.045,
              gun['sinistra'] + l0 * 0.004)
    else:
        hw, low = _near(weapon, gun['sinistra'], f0, l0, d0)
        t = 0.013; b = low + 0.002
        U = [(-(hw + t), b - 0.055), (-(hw + 0.002), b - 0.055), (-(hw + 0.002), b), (hw + 0.002, b),
             (hw + 0.002, b - 0.04), (hw + t, b - 0.04), (hw + t, b + 0.024), (-(hw + t), b + 0.024)]
        _prism(bm, U, l0, d0, f0, -0.042, 0.042, gun['sinistra'])
    # the left moved into its hand's rest place
    QLi = gun['QL'].inverted(); HL0 = arm.data.bones['hand.L'].matrix_local
    for v in list(bm.verts)[nr:]:
        v.co = HL0 @ (QLi @ v.co)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat('skin', faction))
    gR = o.vertex_groups.new(name='hand.R'); gL = o.vertex_groups.new(name='hand.L')
    gR.add(list(range(nr)), 1.0, 'REPLACE'); gL.add(list(range(nr, len(me.vertices))), 1.0, 'REPLACE')
    o.parent = arm; o.matrix_parent_inverse = arm.matrix_world.inverted()
    m = o.modifiers.new('Armature', 'ARMATURE'); m.object = arm
    return o


def fist_report(arm, gun, weapon, pugni, tol=0.003):
    """No fist inside the gun: each fist vertex, with the gun at rest and the left fist at the gun, at least not
    deeper than `tol` under the gun's surface; an error otherwise."""
    from mathutils.bvhtree import BVHTree
    V = [weapon.matrix_world @ v.co for v in weapon.data.vertices]
    tree = BVHTree.FromPolygons(V, [list(p.vertices) for p in weapon.data.polygons])
    gR = pugni.vertex_groups['hand.R'].index
    QL = gun['QL']; HL0i = arm.data.bones['hand.L'].matrix_local.inverted()
    worst = 0.0
    for v in pugni.data.vertices:
        right = any(g.group == gR and g.weight > 0.5 for g in v.groups)
        p = v.co if right else QL @ (HL0i @ v.co)
        loc, n, _, dist = tree.find_nearest(p)
        if loc is not None and (p - loc).dot(n) < 0:
            worst = max(worst, dist)
    if worst > tol:
        raise RuntimeError('pugno dentro l arma: %.1f mm sotto la superficie' % (worst * 1000))
    return round(worst * 1000, 1)


# ---- 3. checks --------------------------------------------------------------------------------------------------------
def gun_now(arm):
    """The gun's move from rest at the pose now: the right hand's."""
    return arm.pose.bones['hand.R'].matrix @ arm.data.bones['hand.R'].matrix_local.inverted()


def grip_report(arm, gun):
    """The worst distance (m) of each palm from its grip point in every clip; an error past GRIP_TOL_M."""
    sc = bpy.context.scene
    rep, bad = {}, []
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        use_clip(arm, act)
        wr = wl = 0.0
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update()
            D = gun_now(arm)
            wr = max(wr, (palm_world(arm, 'R') - D @ gun['destra']).length)
            if act.name not in FREE_LEFT:
                wl = max(wl, (palm_world(arm, 'L') - D @ gun['sinistra']).length)
        rep[act.name] = [round(wr, 3), round(wl, 3)]
        if max(wr, wl) > GRIP_TOL_M:
            bad.append(act.name)
    rest(arm)
    if bad:
        raise RuntimeError('mani fuori dall arma nelle clip %s (destra, sinistra, metri: %s)' % (bad, rep))
    return rep


def aim_report(arm, gun):
    """The barrel's worst stray from the line of the shot (elevation, turn; degrees) in the aim and fire clips; an
    error past AIM_TOL_DEG."""
    sc = bpy.context.scene
    rep, bad = {}, []
    f0 = Vector(gun['barrel']).normalized()
    for name in AIM_CLIPS:
        act = bpy.data.actions.get(name)
        if act is None:
            continue
        use_clip(arm, act)
        el_w = az_w = 0.0
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update()
            b = arm.matrix_world.to_3x3() @ (gun_now(arm).to_3x3() @ f0)
            b.normalize()
            el = float(np.degrees(np.arcsin(max(-1.0, min(1.0, b.z)))))
            az = float(np.degrees(np.arctan2(b.x, -b.y)))
            el_w = el if abs(el) > abs(el_w) else el_w
            az_w = az if abs(az) > abs(az_w) else az_w
        rep[name] = [round(el_w, 1), round(az_w, 1)]
        if max(abs(el_w), abs(az_w)) > AIM_TOL_DEG:
            bad.append(name)
    rest(arm)
    if bad:
        raise RuntimeError('mira storta nelle clip %s: la canna esce dalla linea del tiro oltre %.0f gradi (%s)'
                           % (bad, AIM_TOL_DEG, rep))
    return rep


def clips_from(R, root, arm, report):
    """The recipe's Mixamo clips (R['animazioni']) brought onto `arm`, each replacing the clip of its name."""
    A = R.get('animazioni') or {}
    folder = os.path.join(root, A.get('cartella', 'references/anim/mixamo'))
    done = {}
    for name, f in (A.get('clip') or {}).items():
        path = os.path.join(folder, f)
        if not os.path.exists(path):
            raise RuntimeError('animazione mancante: %s (scaricala da Mixamo come dice la lista)' % path)
        _, n = retarget(arm, path, name, in_place=name in ('walk', 'run', 'crouch_walk', 'crawl'))
        done[name] = n
    report['mixamo'] = done
    return done
