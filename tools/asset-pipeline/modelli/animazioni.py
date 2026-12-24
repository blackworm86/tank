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
PALM_M = 0.075        # the palm's middle along the hand bone, from the wrist (m): the middle of the body's own mitt, which
                      # reaches 0-0.15 m down a hand bone 0.29 m long (director 2026-12-19, «Correggi le mani»: at 55% of
                      # the bone the fists floated 10 cm past the forearm)
PALM_TO_GRIP_M = 0.028  # the right palm's middle from the grip's middle, toward the gun's right: half a grip and the palm
WRIST_GAP_M = 0.003   # the hand's head on the forearm's tail
WRIST_MAX_DEG = 60.0  # the hand's bend from the forearm's line (flexion, extension and deviation together)
ELBOW_MAX_DEG = 155.0 # the elbow's bend
SWIVEL_STEP_DEG = 10.0
GRIP_TOL_M = 0.015
AIM_TOL_DEG = 3.0
AIM_FORWARD = np.array([0.0, -1.0, 0.0])   # the model's forward in Blender (-y)
AIM_CLIPS = ('aim', 'crouch_aim', 'fire', 'prone')
CARRY_CLIPS = ('idle', 'walk', 'run', 'crouch', 'crouch_walk')     # the gun carried, not aimed
FREE_RIGHT = ('hit', 'death_1', 'death_2', 'death_3')   # hit or falling, the right hand keeps the gun as it goes, the wrist straight
FREE_LEFT = ('reload', 'hit', 'death_1', 'death_2', 'death_3', 'throw', 'crawl')   # the left hand leaves the gun (crawling, it pulls)


HAND_MADE = ('guida', 'resa')   # clips made by hand (clip_mano.py) with their own hands: the gun is not held in them


def free_left(gun):
    """The clips whose left hand leaves the gun: FREE_LEFT, the hand-made clips and the recipe's own `sinistra_libera`
    (a bomber running with his switch in one fist)."""
    return set(FREE_LEFT) | set(HAND_MADE) | set(gun.get('sinistra_libera') or ())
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
    return Vector((0.0, PALM_M, 0.0))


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
    # the FBX importer set the scene to the file's rate (Mixamo's 30): back to the game's, or the glTF export times our
    # FPS-frame keys at 30 a second and every clip plays 1.25 times too fast against its `anims` numbers
    sc.render.fps, sc.render.fps_base = FPS, 1.0
    rest(arm)
    return act, n_frames + 1


LOOPED = ('idle', 'walk', 'run', 'crouch', 'crouch_walk', 'prone', 'crawl', 'aim', 'crouch_aim', 'guida', 'resa')


YUP = Matrix(((1.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.0, -1.0, 0.0)))      # Blender's z up to the file's y up


def clip_meta(arm, name):
    """The clip's numbers in the SOLDIER node's `anims` extra, as tools/asset-pipeline/soldier.py writes them: loop,
    the ground speed it was made for (the actor's walk; in place, the planted foot's slide back), frames, fps, the hips'
    turn at its start (degrees, + to his left) and their mean tilt (degrees, + forward): the game turns the torso by the
    two clips' difference when it plays one clip's legs under another's torso. `hips`: their mean rotation as the file
    keeps it (x, y, z, w), which that torso was made on: with it the game sets the gun level exactly."""
    sc = bpy.context.scene
    act = bpy.data.actions[name]
    use_clip(arm, act)
    fr = frames(act)
    H0 = arm.data.bones['hips'].matrix_local.to_3x3()
    yaws, pitches, slide, turns = [], [], [], []
    prev = None
    for f in fr:
        sc.frame_set(f); bpy.context.view_layer.update()
        R = arm.pose.bones['hips'].matrix.to_3x3() @ H0.inverted()
        q = (YUP @ arm.pose.bones['hips'].matrix.to_3x3()).to_quaternion()
        turns.append(q if not turns or q.dot(turns[0]) >= 0 else -q)
        fw = R @ Vector((0.0, -1.0, 0.0)); up = R @ Vector((0.0, 0.0, 1.0))
        yaws.append(float(np.degrees(np.arctan2(fw.x, -fw.y))))
        fh = Vector((fw.x, fw.y, 0.0)).normalized()
        pitches.append(float(np.degrees(np.arctan2(up.dot(fh), up.z))))       # + forward, as soldier.py
        feet = [arm.pose.bones[n].tail.copy() for n in ('foot.L', 'foot.R')]
        if prev is not None:
            low = min(range(2), key=lambda i: feet[i].z)
            slide.append((feet[low].y - prev[low].y) * FPS)       # a planted foot slides back (+y) as fast as he walks
        prev = feet
    rest(arm)
    mean = turns[0].copy()
    for q in turns[1:]:
        mean = mean + q
    n = mean.magnitude
    speed = float(act.get('viaggio', 0.0))
    if name in ('walk', 'run', 'crouch_walk', 'crawl') and speed < 0.2 and slide:
        speed = float(np.median([v for v in slide if v > 0] or [0.0]))
    return {'loop': name in LOOPED, 'speed': round(speed if name in ('walk', 'run', 'crouch_walk', 'crawl') else 0.0, 3),
            'frames': len(fr) - 1 if name in LOOPED else len(fr), 'fps': FPS, 'hips_yaw': round(yaws[0], 2),
            'hips_pitch': round(sum(pitches) / len(pitches), 2),
            'hips': [round(c / n, 5) for c in (mean.x, mean.y, mean.z, mean.w)]}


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


def _rest3(arm, n):
    return arm.data.bones[n].matrix_local.to_3x3()


def flex_axis(arm, side):
    """The upper arm's own direction (bone space) its forearm bends toward: forward at rest, the arms down."""
    U = _rest3(arm, 'upperarm.' + side)
    y = U.col[1].normalized(); f = Vector((0.0, -1.0, 0.0)); f = (f - y * f.dot(y)).normalized()
    return U.inverted() @ f


def implied_forearm(arm, side, rot):
    """The forearm's direction a hand turned to `rot` sits on with a straight wrist (armature space)."""
    rel = _rest3(arm, 'forearm.' + side).inverted() @ _rest3(arm, 'hand.' + side)
    return (rot @ rel.inverted() @ Vector((0.0, 1.0, 0.0))).normalized()


def elbow_for(arm, side, wrist, rot):
    """The elbow for a wrist at `wrist` and a hand turned to `rot`: on the circle the two bones allow, the point that
    keeps the wrist straightest (its bend from the hand's own forearm line), staying near where the clip had it and
    never above the shoulder or behind the back."""
    ua, fa = arm.pose.bones['upperarm.' + side], arm.pose.bones['forearm.' + side]
    S = ua.head.copy(); l1, l2 = ua.length, fa.length
    d = wrist - S; dist = max(1e-4, min(d.length, l1 + l2 - 1e-4)); dn = d.normalized()
    ca = max(-1.0, min(1.0, (l1 * l1 + dist * dist - l2 * l2) / (2 * l1 * dist)))
    C = S + dn * (l1 * ca); r = l1 * (1 - ca * ca) ** 0.5
    p = fa.head - C; p = p - dn * p.dot(dn)
    if p.length < 1e-6:
        p = Vector((0, 0, -1)) - dn * (-dn.z)
    u1 = p.normalized(); u2 = dn.cross(u1)
    W = S + dn * dist
    want = implied_forearm(arm, side, rot)
    best = None
    for k in range(int(360 / SWIVEL_STEP_DEG)):
        a = np.radians(k * SWIVEL_STEP_DEG)
        E = C + (u1 * np.cos(a) + u2 * np.sin(a)) * r
        bend = np.degrees((W - E).angle(want, 0.0))
        away = min(k, int(360 / SWIVEL_STEP_DEG) - k) * SWIVEL_STEP_DEG
        pen = max(0.0, E.z - (S.z + 0.05)) * 800 + max(0.0, E.y - (S.y + 0.12)) * 800
        score = bend + 0.1 * away + pen
        if best is None or score < best[0]:
            best = (score, E)
    return best[1], W


def set_arm(arm, side, E, W, rot):
    """The arm on `side` laid on the elbow E and wrist W, the hand turned to `rot`: the upper arm rolled so its elbow
    bends forward on its own hinge, the forearm rolled so the hand carries no twist of its own (the forearm turns,
    the wrist only bends)."""
    ua, fa, hd = (arm.pose.bones[n + side] for n in ('upperarm.', 'forearm.', 'hand.'))
    for pb in (ua, fa, hd):                 # a bone's scale is never keyed: a drift left here would grow frame by frame
        pb.scale = (1.0, 1.0, 1.0)
    bpy.context.view_layer.update()
    S = ua.head.copy()
    R = rot_between(ua.tail - ua.head, E - S).to_4x4()
    ua.matrix = Matrix.Translation(S) @ R @ Matrix.Translation(-S) @ ua.matrix.copy()
    bpy.context.view_layer.update()
    u = (E - S).normalized(); want = (W - E) - u * (W - E).dot(u)
    if want.length > 1e-4:
        got = ua.matrix.to_3x3() @ flex_axis(arm, side); got = got - u * got.dot(u)
        ang = got.normalized().angle(want.normalized(), 0.0)
        if got.cross(want).dot(u) < 0:
            ang = -ang
        Rr = Matrix.Rotation(ang, 4, u)
        ua.matrix = Matrix.Translation(S) @ Rr @ Matrix.Translation(-S) @ ua.matrix.copy()
        bpy.context.view_layer.update()
    h = fa.head.copy()
    R2 = rot_between(fa.tail - fa.head, W - h).to_4x4()
    fa.matrix = Matrix.Translation(h) @ R2 @ Matrix.Translation(-h) @ fa.matrix.copy()
    bpy.context.view_layer.update()
    rel = _rest3(arm, 'forearm.' + side).inverted() @ _rest3(arm, 'hand.' + side)
    F = fa.matrix.to_3x3()
    Q = F.inverted() @ rot @ rel.inverted()                         # the hand's turn left over, in the forearm's frame
    best = min(range(72), key=lambda k: (Matrix.Rotation(-np.radians(5 * k), 3, 'Y') @ Q).to_quaternion().angle)
    ax = (W - h).normalized()
    Rt = Matrix.Rotation(np.radians(5 * best), 4, ax)
    fa.matrix = Matrix.Translation(h) @ Rt @ Matrix.Translation(-h) @ fa.matrix.copy()
    bpy.context.view_layer.update()
    M = rot.to_4x4(); M.translation = hd.head.copy()
    hd.matrix = M
    for pb in (ua, fa, hd):
        pb.scale = (1.0, 1.0, 1.0); pb.location = (0.0, 0.0, 0.0)
    bpy.context.view_layer.update()


def place_hand(arm, side, rot, palm_at):
    """The arm on `side` reaching so the hand, turned to `rot` (armature space 3x3), has its palm at `palm_at`."""
    wrist = palm_at - rot @ palm_local(arm, side)
    E, W = elbow_for(arm, side, wrist, rot)
    set_arm(arm, side, E, W, rot)


def free_hand(arm, side):
    """A hand off the gun (reloading, falling, crawling): the arm where the clip has it, the wrist straight, a fist."""
    fa, hd = arm.pose.bones['forearm.' + side], arm.pose.bones['hand.' + side]
    rel = _rest3(arm, 'forearm.' + side).inverted() @ _rest3(arm, 'hand.' + side)
    set_arm(arm, side, fa.head.copy(), fa.tail.copy(), fa.matrix.to_3x3() @ rel)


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
        # the fingers round a front grip turned down from the barrel's line as the right hand's, or by the gun's own
        # `dita_sinistra` (presa; negative: up, the wrist under the grip, as on a launcher held on the shoulder)
        a = np.radians(gun.get('dita_sinistra') if gun.get('dita_sinistra') is not None else KNUCKLE_DEG)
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
    for pb in (ch, nk):
        pb.scale = (1.0, 1.0, 1.0)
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


def kick_at(gun, name, f, f0=1):
    """The recoil's share (0..1) at frame f of clip `name`, from the soldier's recipe `rinculo` (gun['rinculo']: clip,
    secondi, gradi, indietro_m): nothing on the first frame, the whole kick on the next (the shot), then back to
    nothing by an exponential return with a 70 ms time constant, cut to 0 at 80% of the clip. 0 in other clips."""
    rec = gun.get('rinculo')
    if not rec or rec.get('clip') != name:
        return 0.0
    t = (f - f0) / FPS
    if t < 0.5 / FPS or t > 0.8 * rec.get('secondi', 0.5):
        return 0.0
    return float(np.exp(-max(0.0, t - 1.0 / FPS) / 0.07))


def carry_down(arm, gun, act):
    """How far (radians) the gun and the arms are turned down about the right shoulder in a clip where a gun without a
    stock is carried, not aimed: so much that the barrel, at its highest in the clip, stays at the weapon's own `porto`
    (presa: degrees from level, negative down). The actors carry a pistol up before their eyes, 30 to 40 degrees above
    level, and in play it read as a man aiming at the sky (director 2026-12-24)."""
    if gun.get('porto') is None or act.name not in CARRY_CLIPS:
        return 0.0
    sc = bpy.context.scene; hand_r0 = arm.data.bones['hand.R'].matrix_local; top = -90.0
    for f in frames(act):
        sc.frame_set(f); bpy.context.view_layer.update()
        b = arm.matrix_world.to_3x3() @ ((arm.pose.bones['hand.R'].matrix @ hand_r0.inverted()).to_3x3() @ gun['barrel'])
        top = max(top, float(np.degrees(np.arcsin(max(-1.0, min(1.0, b.normalized().z))))))
    return float(np.radians(max(0.0, top - gun['porto'])))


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
        if act.name in HAND_MADE:
            continue                                                # his hands as the clip has them; the gun rides hand.R
        use_clip(arm, act)
        low = carry_down(arm, gun, act) if act.name in mocap else 0.0
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update()
            Wi = arm.matrix_world.inverted().to_3x3()
            hand_move = arm.pose.bones['hand.R'].matrix @ hand_r0.inverted()
            if low > 0.0:
                fw = hand_move.to_3x3() @ gun['barrel']; S = arm.pose.bones['upperarm.R'].head.copy()
                ax = (Wi @ Vector((0, 0, 1))).cross(fw).normalized()
                hand_move = Matrix.Translation(S) @ Matrix.Rotation(low, 4, ax) @ Matrix.Translation(-S) @ hand_move
            if act.name in AIM_CLIPS and gun.get('calcio') is not None:
                # the gun on the line of the shot, its stock's heel at the right shoulder; the shoulders turned, the
                # left one forward as a shooter stands, until the left hand reaches the handguard
                fw = Wi @ Vector(tuple(AIM_FORWARD)); dw = Wi @ Vector((0, 0, -1))
                R = Matrix((fw, dw, fw.cross(dw))).transposed() @ G0.inverted()
                blade = 0.0
                while True:
                    # a launcher's `spalla` (presa): its tube laid on top of the shoulder, not a stock in its pocket
                    off = gun.get('spalla') or SHOULDER_OFFSET
                    shoulder = arm.pose.bones['upperarm.R'].head + Wi @ off
                    D = R.to_4x4(); D.translation = shoulder - R @ gun['calcio']   # the gun's move from rest
                    if act.name in free_left(gun) or left_reaches(arm, D, gun) or blade >= BLADE_MAX_DEG:
                        break
                    turn_chest(arm, Wi @ Vector((0, 0, 1)), -BLADE_STEP_DEG)
                    blade += BLADE_STEP_DEG
            elif act.name in AIM_CLIPS and act.name in mocap:
                # a gun without a stock (a pistol): on the line of the shot, its grip where the actor's hand holds it
                fw = Wi @ Vector(tuple(AIM_FORWARD)); dw = Wi @ Vector((0, 0, -1))
                R = Matrix((fw, dw, fw.cross(dw))).transposed() @ G0.inverted()
                D = R.to_4x4(); D.translation = hand_move @ gun['destra'] - R @ gun['destra']
            else:
                # the gun where the actor's right hand takes it, or where today's rifle was in an old clip; if the
                # left hand cannot reach its handguard, the gun turned about the right palm toward the left shoulder
                # (carried across the body) until it can
                D = hand_move if act.name in mocap else hand_move @ old_to_new
                if act.name not in free_left(gun) and not left_reaches(arm, D, gun):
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
            k = kick_at(gun, act.name, f, frames(act)[0])
            if k > 0.0:
                # the shot's kick (the recipe's `rinculo`): the muzzle up about the grip and the gun back, both hands
                # and arms going with it, then back (a fire clip made from the aim, director 2026-12-19)
                rec = gun['rinculo']
                fw = (D.to_3x3() @ gun['barrel']).normalized()
                ax = fw.cross(Wi @ Vector((0, 0, 1))).normalized()
                P = D @ gun['destra']
                Rk = Matrix.Rotation(np.radians(rec.get('gradi', 12.0)) * k, 4, ax)
                D = Matrix.Translation(P - fw * rec.get('indietro_m', 0.03) * k) @ Rk @ Matrix.Translation(-P) @ D
            if act.name in FREE_RIGHT:
                free_hand(arm, 'R')
            else:
                place_hand(arm, 'R', (D @ hand_r0).to_3x3(), D @ gun['destra'])
            if act.name not in free_left(gun):
                place_hand(arm, 'L', (D @ gun['QL']).to_3x3(), D @ gun['sinistra'])
            else:
                free_hand(arm, 'L')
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
    """A rectangular tube along ax_w (h0 to h1): outer and inner half-sizes (u, v), the hole for the grip. Returns the
    corners of the hole's plug, half way down it, its two sides apart (`_plug` makes their faces)."""
    def ring(hu, hv, w):
        return [bm.verts.new(at + ax_u * su * hu + ax_v * sv * hv + ax_w * w) for su, sv in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    o0, o1 = ring(*outer, h0), ring(*outer, h1); i0, i1 = ring(*inner, h0), ring(*inner, h1)
    for k in range(4):
        j = (k + 1) % 4
        bm.faces.new([o0[k], o0[j], o1[j], o1[k]])
        bm.faces.new([i0[j], i0[k], i1[k], i1[j]])
        bm.faces.new([o0[j], o0[k], i0[k], i0[j]])
        bm.faces.new([o1[k], o1[j], i1[j], i1[k]])
    mid, up = (h0 + h1) / 2, ax_u.cross(ax_v).dot(ax_w) > 0
    low, high = ring(*inner, mid - 0.001), ring(*inner, mid + 0.001)
    return [low[::-1], high] if up else [low, high[::-1]]


def _plug(bm, sides):
    """The skin across a ring fist's hole: round the grip nobody sees it, but a dead man's weapon leaves his hand (the
    director, 2026-12-23) and one saw through the empty fist. Each side one quad, turned out of the fist."""
    for q in sides:
        bm.faces.new(q)


def _near(weapon, at, ax_f, ax_l, ax_d, reach=0.035):
    """The gun's half-width (along ax_l) and its lowest point (along ax_d) within `reach` along ax_f of `at`."""
    V = [weapon.matrix_world @ v.co for v in weapon.data.vertices]
    q = [v - at for v in V if abs((v - at).dot(ax_f)) < reach]
    if not q:
        return 0.03, 0.0
    return max(abs(v.dot(ax_l)) for v in q), max(v.dot(ax_d) for v in q if abs(v.dot(ax_l)) < 0.05)


def _above(weapon, at, ax_l, ax_d, most):
    """How far a fist may rise over the grip point `at` before it meets the gun's body (a launcher's tube over its
    front grip): the distance up (against ax_d) to the gun's faces less 3 mm, at most `most`."""
    from mathutils.bvhtree import BVHTree
    V = [weapon.matrix_world @ v.co for v in weapon.data.vertices]
    tree = BVHTree.FromPolygons(V, [list(p.vertices) for p in weapon.data.polygons])
    best = most
    for k in (-1, 0, 1):                          # the middle and the fist's two sides across the gun
        hit = tree.ray_cast(at + ax_l * 0.03 * k, -ax_d, most + 0.01)
        if hit[0] is not None:
            best = min(best, hit[3] - 0.003)
    return max(best, 0.01)


def _under(weapon, at, ax_l, ax_d):
    """Under the handguard at `at` (inside it): the half-width across (ax_l) and the depth to its underside (ax_d),
    by rays from `at` through the gun's own faces, so a bipod or a drum further down does not push the cup off the
    palm. The cup's floor sits 2 mm under the underside."""
    from mathutils.bvhtree import BVHTree
    V = [weapon.matrix_world @ v.co for v in weapon.data.vertices]
    tree = BVHTree.FromPolygons(V, [list(p.vertices) for p in weapon.data.polygons])
    hit = tree.ray_cast(at, ax_d, 0.06)
    down = hit[3] if hit[0] is not None else 0.0
    mid = at + ax_d * max(0.0, down - 0.008)
    side = [tree.ray_cast(mid, ax_l * k, 0.06) for k in (1, -1)]
    hw = max((h[3] for h in side if h[0] is not None), default=0.0)
    if hw < 0.008:
        hw = _near(weapon, at, ax_d.cross(ax_l), ax_l, ax_d, 0.03)[0]
    return hw, down + 0.002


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
    g = gun.get('impugnatura', gun['destra'])
    hw, _ = _near(weapon, g, f0, l0, d0, 0.03)
    plugs = _tube(bm, f0, l0, d0, (0.042, max(hw, 0.017) + 0.014), (0.03, max(hw, 0.017) + 0.002), -0.045, 0.045,
                  g - l0 * 0.004)
    nr = len(bm.verts)
    # the left, in the gun's rest frame first
    if gun.get('pugno'):
        gl = gun.get('impugnatura_sinistra', gun['sinistra'])
        hw, _ = _near(weapon, gl, f0, l0, d0, 0.03)
        plugs += _tube(bm, f0, l0, d0, (0.042, max(hw, 0.017) + 0.014), (0.03, max(hw, 0.017) + 0.002),
                       -_above(weapon, gl, l0, d0, 0.045), 0.045, gl + l0 * 0.004)
    else:
        hw, b = _under(weapon, gun['sinistra'], l0, d0)
        t = 0.013
        U = [(-(hw + t), b - 0.022), (-(hw + 0.002), b - 0.022), (-(hw + 0.002), b), (hw + 0.002, b),
             (hw + 0.002, b - 0.018), (hw + t, b - 0.018), (hw + t, b + 0.026), (-(hw + t), b + 0.026)]
        _prism(bm, U, l0, d0, f0, -0.042, 0.042, gun['sinistra'])
    # the left moved into its hand's rest place
    QLi = gun['QL'].inverted(); HL0 = arm.data.bones['hand.L'].matrix_local
    for v in list(bm.verts)[nr:]:
        v.co = HL0 @ (QLi @ v.co)
    # the back of each hand, from the wrist (under the sleeve's end) to the fist: the fists close round the gun, the
    # wrist sits PALM_M behind the palm, and without it a fist floats off its forearm (director 2026-12-19)
    sides = {}
    for side in 'RL':
        H = arm.data.bones['hand.' + side].matrix_local
        pa = palm_axis(arm, side); wa = Vector((0.0, 1.0, 0.0)).cross(pa)
        n0 = len(bm.verts)
        corners = [bm.verts.new(H @ (Vector((0.0, y, 0.0)) + pa * t + wa * w))
                   for y in (-0.015, PALM_M) for t in (-0.032, -0.006) for w in (-0.034, 0.034)]
        for q in ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)):
            bm.faces.new([corners[i] for i in q])
        sides[side] = list(range(n0, len(bm.verts)))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    _plug(bm, plugs)
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat('skin', faction))
    gR = o.vertex_groups.new(name='hand.R'); gL = o.vertex_groups.new(name='hand.L')
    gR.add(list(range(nr)) + sides['R'], 1.0, 'REPLACE')
    gL.add([i for i in range(nr, len(me.vertices)) if i not in sides['R']], 1.0, 'REPLACE')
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
    worst, side = 0.0, {'R': 0.0, 'L': 0.0}
    faces = [0] * len(pugni.data.vertices)
    for p in pugni.data.polygons:
        for i in p.vertices:
            faces[i] += 1
    for v in pugni.data.vertices:
        if faces[v.index] == 1:                                    # a plug's corner (`_plug`): the grip goes through it
            continue
        right = any(g.group == gR and g.weight > 0.5 for g in v.groups)
        p = v.co if right else QL @ (HL0i @ v.co)
        loc, n, _, dist = tree.find_nearest(p)
        if loc is not None and (p - loc).dot(n) < 0:
            worst = max(worst, dist)
            k = 'R' if right else 'L'; side[k] = max(side[k], dist)
    if worst > tol:
        raise RuntimeError('pugno dentro l arma: %.1f mm sotto la superficie (destro %.1f, sinistro %.1f)'
                           % (worst * 1000, side['R'] * 1000, side['L'] * 1000))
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
            if act.name not in free_left(gun):
                wl = max(wl, (palm_world(arm, 'L') - D @ gun['sinistra']).length)
        rep[act.name] = [round(wr, 3), round(wl, 3)]
        if max(wr, wl) > GRIP_TOL_M:
            bad.append(act.name)
    rest(arm)
    if bad:
        raise RuntimeError('mani fuori dall arma nelle clip %s (destra, sinistra, metri: %s)' % (bad, rep))
    return rep


def wrist_report(arm):
    """Every frame of every clip: each hand on its forearm's end (WRIST_GAP_M), its bend from the forearm's line within
    WRIST_MAX_DEG, the forearm carrying the hand's twist (none left at the wrist), each elbow bending forward on its own
    hinge and no further than ELBOW_MAX_DEG; an error otherwise. Returns the worst of each, per clip."""
    sc = bpy.context.scene
    rep, bad = {}, []
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        use_clip(arm, act)
        w = [0.0, 0.0, 0.0, 0.0]                                     # gap mm, wrist deg, twist deg, elbow deg
        back = False
        for f in frames(act):
            sc.frame_set(f); bpy.context.view_layer.update()
            for side in 'LR':
                ua, fa, hd = (arm.pose.bones[n + side] for n in ('upperarm.', 'forearm.', 'hand.'))
                rel = _rest3(arm, 'forearm.' + side).inverted() @ _rest3(arm, 'hand.' + side)
                Q = fa.matrix.to_3x3().inverted() @ hd.matrix.to_3x3() @ rel.inverted()
                q = Q.to_quaternion()
                tw = abs(np.degrees(2 * np.arctan2(q.y, q.w)))
                tw = min(tw, 360 - tw)
                bend = np.degrees((fa.tail - fa.head).angle(implied_forearm(arm, side, hd.matrix.to_3x3()), 0.0))
                u = (ua.tail - ua.head).normalized(); v = (fa.tail - fa.head).normalized()
                el = np.degrees(u.angle(v, 0.0))
                if el > 15:
                    hinge = ua.matrix.to_3x3() @ flex_axis(arm, side)
                    back = back or (v - u * v.dot(u)).normalized().dot(hinge) < 0.5
                w = [max(w[0], (hd.head - fa.tail).length * 1000), max(w[1], bend), max(w[2], tw), max(w[3], el)]
        rep[act.name] = [round(x, 1) for x in w] + (['gomito al contrario'] if back else [])
        if w[0] > WRIST_GAP_M * 1000 or w[1] > WRIST_MAX_DEG or w[2] > 30 or w[3] > ELBOW_MAX_DEG or back:
            bad.append(act.name)
    rest(arm)
    if bad:
        raise RuntimeError('mani staccate o polsi e gomiti impossibili nelle clip %s (polso mm, piega polso, torsione '
                           'polso, piega gomito: %s)' % (bad, {k: rep[k] for k in bad}))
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
            if kick_at(gun, name, f, frames(act)[0]) > 0.0:
                continue                                          # the shot's kick: the muzzle leaves the line on purpose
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
    rec = R.get('rinculo')
    if rec and rec.get('clip') in done:
        # a shot made from an aim clip (Mixamo has no pistol fire: director 2026-12-19): its first `secondi`, the kick
        # laid on by hold
        n = int(round(rec.get('secondi', 0.5) * FPS))
        bpy.data.actions[rec['clip']].frame_range = (1, 1 + n)
        done[rec['clip']] = n + 1
    report['mixamo'] = done
    return done
