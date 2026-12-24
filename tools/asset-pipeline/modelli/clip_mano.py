"""Clips made by hand in Blender on the game's skeleton, where Mixamo has none (director 2026-12-21; design/pipeline-
modelli.md 6.1). Used by soldato.py when a recipe has `clip_mano`:
  [clip_mano.guida]                     # the biker astride his bike, in a loop
  mezzo = "assets/models/orda_moto.glb" # the bike: its empties RIDE.seat, RIDE.grip.L, RIDE.peg.L give the points
  sella = [0.0, 0.18, 0.85]             # ... or by hand: the saddle's top where he sits (the bike's frame = the
  manopole = [0.455, -0.56, 1.17]       #     rider's, Blender's, -y forward), the left grip (the right mirrored in x),
  pedane = [0.25, 0.0, 0.32]            #     the left footpeg's top (mirrored)
  [clip_mano.resa]                      # a raider who surrenders, his weapon dropped (the game hides it), in a loop
  mani = [0.36, -0.03, 1.82]            # the left palm's middle over his head (the right one mirrored in x)
  spalle = [0.075, -0.025]              # optional: the shoulders drawn in toward the neck and up (m; - down), as a man's
                                        #     are when he raises his arms: without pads the sleeve would part from the chest
The bike's points are its model's empties (assets/models/orda_moto.glb, named with the vehicles' session): the rider's
model is put at the bike's origin, so the clip sits him on the saddle with his hands on the grips and his feet on the
pegs.
Each frame is posed from the rest: the hips on the saddle and the torso leaned forward, with a small sway and a breath;
then the arms and the legs reach their points by two-bone IK (animazioni.place_hand, two_bone), so hands and feet stay
planted on the rigid bike while the body moves."""
import numpy as np
import bpy
from mathutils import Matrix, Vector

import animazioni as AN

SECS = 2.0                 # the loop's length: one sway left and right, two breaths
HIP_ABOVE_SEAT_M = 0.085   # the hips bone's head over the saddle's top (the buttocks between)
ANKLE_ABOVE_PEG_M = 0.075  # the ankle over the peg's top: the boot's sole on the peg
ANKLE_BACK_M = 0.06        # ... and behind it: the ball of the foot on the peg
LEAN_DEG = (14.0, 12.0, 10.0)   # the hips, the spine and the chest leaned forward over the bars
SWAY_DEG = 2.5             # the hips' roll either side
BREATH_DEG = 1.5           # the chest's lift with each breath
HEAD_UP_DEG = 26.0         # the head lifted back from the lean: he looks down the road


def _world_rest(arm, n):
    return arm.matrix_world @ arm.data.bones[n].matrix_local


def _set_world(arm, n, rot, at=None):
    """Bone `n` turned to `rot` (world 3x3); its head at `at` (world) when given, else where its parent puts it."""
    pb = arm.pose.bones[n]
    M = rot.to_4x4()
    M.translation = at if at is not None else (arm.matrix_world @ pb.matrix).translation
    pb.matrix = arm.matrix_world.inverted() @ M
    bpy.context.view_layer.update()


def _rx(deg):
    return Matrix.Rotation(np.radians(deg), 3, 'X')     # + leans the top toward -y (forward)


def _ry(deg):
    return Matrix.Rotation(np.radians(deg), 3, 'Y')     # a roll about the forward line


def ankle_at(peg, sx):
    return Vector((peg.x * sx, peg.y + ANKLE_BACK_M, peg.z + ANKLE_ABOVE_PEG_M))


def palm_at(grip, sx):
    return Vector((grip.x * sx, grip.y, grip.z + 0.02))


RIDE_POINTS = {'sella': 'RIDE.seat', 'manopole': 'RIDE.grip.L', 'pedane': 'RIDE.peg.L'}


def ride_points(spec):
    """The bike's points: its model's RIDE.* empties when `mezzo` names it (read, then the bike taken out again),
    else the numbers written in the recipe. Blender's frame, the rider's."""
    import os
    if not spec.get('mezzo'):
        return {k: Vector(spec[k]) for k in RIDE_POINTS}
    keep = set(bpy.data.objects)
    root = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
    bpy.ops.import_scene.gltf(filepath=os.path.join(root, spec['mezzo']))
    new = [o for o in bpy.data.objects if o not in keep]
    at = {o.name: o.matrix_world.translation.copy() for o in new}
    for o in new:
        bpy.data.objects.remove(o, do_unlink=True)
    missing = [n for n in RIDE_POINTS.values() if n not in at]
    if missing:
        raise RuntimeError('il mezzo %s non ha i punti %s' % (spec['mezzo'], missing))
    return {k: at[n] for k, n in RIDE_POINTS.items()}


def guida(arm, spec, name='guida'):
    """The riding loop as the action `name` on `arm` (replacing one of that name). Returns its frames."""
    pts = ride_points(spec)
    seat, grip, peg = pts['sella'], pts['manopole'], pts['pedane']
    sides = (('L', 1.0), ('R', -1.0))
    if name in bpy.data.actions:
        bpy.data.actions.remove(bpy.data.actions[name])
    act = bpy.data.actions.new(name)
    n = int(round(SECS * AN.FPS))
    inv = arm.matrix_world.inverted(); inv3 = inv.to_3x3(); W3 = arm.matrix_world.to_3x3()
    O = {b: _world_rest(arm, b).to_3x3() for b in AN.ORDER}
    lean = sum(LEAN_DEG)
    for f in range(n + 1):
        ph = 2 * np.pi * f / n
        AN.rest(arm); AN.use_clip(arm, act)
        sway = SWAY_DEG * np.sin(ph); breath = BREATH_DEG * np.sin(2 * ph)
        hips_at = seat + Vector((0.0, 0.0, HIP_ABOVE_SEAT_M + 0.004 * np.sin(2 * ph)))
        R = _ry(sway) @ _rx(LEAN_DEG[0])
        _set_world(arm, 'hips', R @ O['hips'], hips_at)
        R = R @ _rx(LEAN_DEG[1]); _set_world(arm, 'spine', R @ O['spine'])
        R = R @ _rx(LEAN_DEG[2] - breath); _set_world(arm, 'chest', R @ O['chest'])
        _set_world(arm, 'neck', _ry(-sway * 0.5) @ _rx(lean - HEAD_UP_DEG * 0.4) @ O['neck'])
        _set_world(arm, 'head', _ry(-sway) @ _rx(lean - HEAD_UP_DEG) @ O['head'])
        # the legs: the ankles on the pegs, the knees out and forward round the tank, the feet level along the bike
        for s, sx in sides:
            AN.two_bone(arm, 'thigh.' + s, 'shin.' + s, inv @ ankle_at(peg, sx), inv3 @ Vector((0.55 * sx, -1.0, 0.25)))
            fb = arm.pose.bones['foot.' + s]
            cur = (W3 @ (fb.tail - fb.head)).normalized()
            want = Vector((0.12 * sx, -1.0, -0.25)).normalized()
            _set_world(arm, 'foot.' + s, AN.rot_between(cur, want) @ (W3 @ fb.matrix.to_3x3()))
        # the hands on the grips: palms down over the bar, the fingers forward and round it
        for s, sx in sides:
            rot = AN.hand_rot(arm, s, inv3 @ Vector((0.25 * sx, -1.0, -0.35)), inv3 @ Vector((-0.25 * sx, 0.15, -1.0)))
            AN.place_hand(arm, s, rot, inv @ palm_at(grip, sx))
        AN.key(arm, AN.ORDER, f + 1)
    act.frame_range = (1, n + 1)
    act['viaggio'] = 0.0
    AN.rest(arm)
    return n + 1


def reach_report(arm, spec, name='guida'):
    """The worst distance (m) of each palm from its grip and each ankle from its peg over the clip."""
    sc = bpy.context.scene
    act = bpy.data.actions[name]; AN.use_clip(arm, act)
    pts = ride_points(spec); grip, peg = pts['manopole'], pts['pedane']
    worst = {'mani': 0.0, 'piedi': 0.0}
    for f in AN.frames(act):
        sc.frame_set(f); bpy.context.view_layer.update()
        for s, sx in (('L', 1.0), ('R', -1.0)):
            palm = arm.matrix_world @ AN.palm_world(arm, s)
            worst['mani'] = max(worst['mani'], (palm - palm_at(grip, sx)).length)
            ank = arm.matrix_world @ arm.pose.bones['foot.' + s].head
            worst['piedi'] = max(worst['piedi'], (ank - ankle_at(peg, sx)).length)
    AN.rest(arm)
    return {k: round(v, 3) for k, v in worst.items()}


RESA_SECS = 3.0           # the surrender's loop: one shift of his weight to each foot, two breaths
RESA_SHIFT_M = 0.025      # the hips' slide toward the foot that takes his weight
RESA_SINK_M = 0.012       # the hips a little under their rest height, so the legs are not locked straight


def resa(arm, spec, name='resa'):
    """The surrender's loop as the action `name` on `arm`: standing on his own two feet (planted where they stand at
    rest), his hands raised over his head with the palms open toward his foe, a breath in his chest and his weight
    shifting from one foot to the other, the head bowed a little. Returns its frames."""
    hand = Vector(spec['mani']); shrug = spec.get('spalle')
    sides = (('L', 1.0), ('R', -1.0))
    if name in bpy.data.actions:
        bpy.data.actions.remove(bpy.data.actions[name])
    act = bpy.data.actions.new(name)
    n = int(round(RESA_SECS * AN.FPS))
    inv = arm.matrix_world.inverted(); inv3 = inv.to_3x3()
    AN.rest(arm)
    O = {b: _world_rest(arm, b).to_3x3() for b in AN.ORDER}
    hips0 = _world_rest(arm, 'hips').translation.copy()
    ankles = {s: (arm.matrix_world @ arm.pose.bones['foot.' + s].head).copy() for s, _ in sides}
    for f in range(n + 1):
        ph = 2 * np.pi * f / n
        AN.rest(arm); AN.use_clip(arm, act)
        shift = RESA_SHIFT_M * np.sin(ph); breath = BREATH_DEG * np.sin(2 * ph)
        at = hips0 + Vector((shift, 0.0, -RESA_SINK_M - 0.006 * abs(np.sin(ph))))
        R = _ry(-shift / RESA_SHIFT_M * 2.0)
        _set_world(arm, 'hips', R @ O['hips'], at)
        R = R @ _ry(shift / RESA_SHIFT_M * 1.5); _set_world(arm, 'spine', R @ O['spine'])
        R = R @ _rx(-2.0 - breath); _set_world(arm, 'chest', R @ O['chest'])
        _set_world(arm, 'neck', _rx(4.0) @ O['neck'])
        _set_world(arm, 'head', _rx(9.0) @ O['head'])
        for s, sx in sides:
            AN.two_bone(arm, 'thigh.' + s, 'shin.' + s, inv @ ankles[s], inv3 @ Vector((0.0, -1.0, 0.0)))
            fb = arm.pose.bones['foot.' + s]
            _set_world(arm, 'foot.' + s, O['foot.' + s])
        moved = {}
        for s, sx in sides:
            if shrug:
                pb = arm.pose.bones['upperarm.' + s]; pb.location = (0, 0, 0); bpy.context.view_layer.update()
                M = (arm.matrix_world @ pb.matrix).copy()
                _set_world(arm, pb.name, M.to_3x3().normalized(), M.translation + Vector((-shrug[0] * sx, 0.0, shrug[1])))
                moved[s] = pb.location.copy()                        # set_arm puts it back to 0
            # the palms toward his foe (forward, -y), the fingers up
            rot = AN.hand_rot(arm, s, inv3 @ Vector((0.15 * sx, -0.1, 1.0)), inv3 @ Vector((0.0, -1.0, 0.1)))
            up = Vector((0.0, 0.0, 0.01 * np.sin(2 * ph)))
            AN.place_hand(arm, s, rot, inv @ (Vector((hand.x * sx, hand.y, hand.z)) + up))
        AN.key(arm, AN.ORDER, f + 1)
        for s, at in moved.items():
            pb = arm.pose.bones['upperarm.' + s]; pb.location = at; pb.keyframe_insert('location', frame=f + 1)
    act.frame_range = (1, n + 1)
    act['viaggio'] = 0.0
    AN.rest(arm)
    return n + 1


def resa_report(arm, spec, name='resa'):
    """The worst distance (m) of each palm from its raised point and each ankle from where it stands at rest."""
    sc = bpy.context.scene
    AN.rest(arm)
    ankles = {s: (arm.matrix_world @ arm.pose.bones['foot.' + s].head).copy() for s in 'LR'}
    act = bpy.data.actions[name]; AN.use_clip(arm, act)
    hand = Vector(spec['mani'])
    worst = {'mani': 0.0, 'piedi': 0.0}
    for f in AN.frames(act):
        sc.frame_set(f); bpy.context.view_layer.update()
        for s, sx in (('L', 1.0), ('R', -1.0)):
            palm = arm.matrix_world @ AN.palm_world(arm, s)
            worst['mani'] = max(worst['mani'], abs((palm - Vector((hand.x * sx, hand.y, hand.z))).length))
            ank = arm.matrix_world @ arm.pose.bones['foot.' + s].head
            worst['piedi'] = max(worst['piedi'], (ank - ankles[s]).length)
    AN.rest(arm)
    return {k: round(v, 3) for k, v in worst.items()}


def still_shoulders(arm, name):
    """The shoulders kept at their place in every clip but `name`: the export plays the clips one after the other, and one
    that never says where they are would keep the last one's (`spalle`)."""
    for act in [a for a in bpy.data.actions if a.name != name]:
        AN.rest(arm); AN.use_clip(arm, act)
        for s in 'LR':
            pb = arm.pose.bones['upperarm.' + s]; pb.location = (0, 0, 0)
            pb.keyframe_insert('location', frame=int(act.frame_range[0]))
    AN.rest(arm)


MAKERS = {'guida': guida, 'resa': resa}
REPORTS = {'guida': reach_report, 'resa': resa_report}
TOLS = {'guida': AN.GRIP_TOL_M, 'resa': AN.GRIP_TOL_M + 0.012}     # the resa's hands bob 1 cm with his breath


def make_all(R, arm, report):
    """Every clip of the recipe's `clip_mano`, made and checked: an error when a hand or a foot misses its point by
    more than its tolerance (TOLS). Returns {name: frames}."""
    done = {}
    for name, spec in (R.get('clip_mano') or {}).items():
        done[name] = MAKERS[name](arm, spec, name)
        if spec.get('spalle'):
            still_shoulders(arm, name)
        rep = REPORTS[name](arm, spec, name)
        report.setdefault('clip_mano', {})[name] = rep
        if max(rep.values()) > TOLS[name]:
            raise RuntimeError('clip %s: mani o piedi fuori dal loro punto (m): %s' % (name, rep))
    return done
