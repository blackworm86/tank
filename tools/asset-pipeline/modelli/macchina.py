# Rustline Commander, models pipeline: a walk-in machine with its pilot (class `esoscheletro`, design/ratti-nuove-unita.md
# 2) made into a soldier of the game, from its recipe (ricette/<id>.toml). soldato.py's way, for a body of steel:
#   1. the game's skeleton (the recipe's `scheletro`, the same bone names) with its joints moved to the machine's
#      (`giunti`, metres on the calco), so the clips of our soldiers play on its proportions;
#   2. the pieces drawn by hand (`mano`), each held whole by the bone its name says (R_<bone>[.L|.R].<piece>); the
#      pilot is strapped to the chest and the hips;
#   3. the clips: the recipe's `passi` are the machine's own, made here (`own_clips`: a man's rifle clips do not give a
#      weapon carried on the hip), the others' legs from Mixamo files (animazioni.retarget); then the weapon held on the
#      right hip, both grippers on it, turning with the chest, in every clip but the deaths (`carry`); and the hips
#      raised or lowered so the feet stand on the ground (`ground`);
#   4. the checks: no foot under the ground, no arm, weapon or thigh through the cage or the pilot (`clashes`);
#   5. LODs, export, poses sheet: soldato.py's own.
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/macchina.py -- <recipe.toml>
import bpy, sys, os, math, json, tomllib
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import costruisci as C                                             # noqa: E402
import soldato as S                                                # noqa: E402
import animazioni as AN                                            # noqa: E402

FALLS = ('death_1', 'death_2', 'death_3')
AIMS = ('aim', 'crouch_aim', 'fire')
V3 = lambda p: Vector(tuple(p))


# ---- the skeleton ----------------------------------------------------------------------------------------------------
def reshape(arm, J):
    """The skeleton's joints put where the machine has them. `J`: metres on the calco, the left side, in the A-pose it
    is drawn in (the arms swung out ARM_OUT_DEG from the rest pose's, as every calco's)."""
    S.deselect(); bpy.context.view_layer.objects.active = arm; arm.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    eb = arm.data.edit_bones
    for b in eb:
        b.use_connect = False

    def put(n, a, b):
        eb[n].head, eb[n].tail = V3(a), V3(b)
    put('hips', J['bacino'], np.array(J['bacino']) + [0, 0, 0.15])
    put('spine', J['vita'], J['petto']); put('chest', J['petto'], J['collo'])
    put('neck', J['collo'], J['testa']); put('head', J['testa'], np.array(J['testa']) + [0, 0, 0.2])
    for side, s in (('L', 1), ('R', -1)):
        M = np.array([s, 1, 1])
        sp = V3(np.array(J['spalla']) * M); rot = Matrix.Rotation(math.radians(S.ARM_OUT_DEG) * s, 3, 'Y')
        q = [sp + rot @ (V3(np.array(J[k]) * M) - sp) for k in ('gomito', 'polso', 'pinza')]   # back to the rest pose
        put('upperarm.' + side, sp, q[0]); put('forearm.' + side, q[0], q[1]); put('hand.' + side, q[1], q[2])
        an, kn, ca = (np.array(J[k]) * M for k in ('anca', 'ginocchio', 'caviglia'))
        put('thigh.' + side, an, kn); put('shin.' + side, kn, ca); put('foot.' + side, ca, ca + np.array([0, -0.427, -0.171]))
    bpy.ops.object.mode_set(mode='OBJECT')
    bpy.context.view_layer.update()


# ---- the pieces ------------------------------------------------------------------------------------------------------
def bone_of(name):
    """(bones, weights) of a piece from its name."""
    b = name.split('.')
    if b[0].startswith('R_'):
        n = b[0][2:]
        return [n + '.' + b[1] if len(b) > 2 and b[1] in 'LR' and n not in ('chest', 'hips', 'spine') else n]
    return ['hips', 'chest']                                       # the pilot's belt: half each


def load_pieces(path):
    keep = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, path))
    out = []
    for o in [o for o in bpy.data.objects if o not in keep and o.type == 'MESH']:
        o.data.transform(o.matrix_world); o.parent = None; o.matrix_world = Matrix.Identity(4)
        V = np.array([tuple(v.co) for v in o.data.vertices]); bones = bone_of(o.name)
        zs = V[:, 2]; up = (zs - zs.min()) / max(1e-6, zs.max() - zs.min())
        W = [np.ones(len(V))] if len(bones) == 1 else [1 - up, up]
        for n, w in zip(bones, W):
            g = o.vertex_groups.new(name=n)
            for i, x in enumerate(w):
                if x > 0:
                    g.add([i], float(x), 'REPLACE')
        out.append({'o': o, 'name': o.name, 'V': np.c_[V, np.ones(len(V))], 'F': [tuple(p.vertices) for p in o.data.polygons], 'bones': bones, 'W': W})
    return out


def pose_now(arm):
    return {b.name: np.array(b.matrix) for b in arm.pose.bones}


class Body:
    """The pieces as arrays, to be posed without the modifiers (the ground and the clashes, every frame)."""
    def __init__(self, arm, pieces):
        ap = S.a_pose_copy(arm)
        self.inv = {b.name: np.linalg.inv(np.array(b.matrix_local)) for b in ap.data.bones}
        bpy.data.objects.remove(ap, do_unlink=True)
        self.pieces = pieces

    def posed(self, P, test=lambda p: True):
        for p in self.pieces:
            if test(p):
                yield p, sum(((P[b] @ self.inv[b] @ p['V'].T).T[:, :3] * w[:, None]) for b, w in zip(p['bones'], p['W']))


# ---- the weapon and the carry ------------------------------------------------------------------------------------------
def weapon_mesh(R, report):
    """The recipe's `arma` at its own size, in the frame (barrel, down, the gun's left) with its origin at the right
    gripper: its recipe's `prese` are the middles of the rear grip (`destra`) and of the handle (`sinistra`) the
    grippers close on, in the weapon's own frame. Returns it, the left gripper's place and the muzzle's."""
    with open(os.path.join(C.ROOT, 'tools/asset-pipeline/modelli/ricette', R['arma'] + '.toml'), 'rb') as f:
        W = tomllib.load(f)
    o = S.hand_made(W['mano'], R['fazione'], W.get('colori'))
    f, d = np.array(W['canna'], float), np.array(W['sotto'], float)
    B = Matrix([list(f), list(d), list(np.cross(f, d))])           # rows: the gun's axes
    g, l = (np.array(W['prese'][k], float) for k in ('destra', 'sinistra'))
    o.data.transform(B.to_4x4() @ Matrix.Translation(V3(-g)))
    Q = np.array([tuple(v.co) for v in o.data.vertices]); mz = Q[Q[:, 0] > Q[:, 0].max() - 0.01].mean(0)
    report['arma'] = {'id': W['id'], 'lunghezza_m': round(float(np.ptp(Q[:, 0])), 3), 'triangoli': S.tri_count(o)}
    return o, B @ V3(l - g), V3(mz)


def two(Sh, target, l1, l2, pole):
    """The elbow of a two-bone arm from Sh to target, on the pole's side; and how much of its reach it uses."""
    d = target - Sh; D = d.length; use = D / (l1 + l2); D = min(D, (l1 + l2) * 0.9995); n = d.normalized()
    ca = (l1 * l1 + D * D - l2 * l2) / (2 * l1 * D); p = pole - n * pole.dot(n); p.normalize()
    return Sh + n * l1 * ca + p * l1 * math.sqrt(max(0.0, 1 - ca * ca)), Sh + n * D, use


def straight_hand(arm, side, E, tip, medial):
    """The hand's turn with its wrist straight on the line from the elbow E, its palm toward `medial`."""
    return AN.hand_rot(arm, side, tip - E, medial)


def euler_of(D):
    """Yaw (+ to its left), pitch (+ forward), roll of a turn D (3x3) of a body facing -y, radians."""
    f = D @ Vector((0, -1, 0)); u = D @ Vector((0, 0, 1))
    yaw = math.atan2(f.x, -f.y); pitch = math.atan2(-f.z, math.hypot(f.x, f.y))
    lv = Matrix.Rotation(-yaw, 3, 'Z') @ u
    return yaw, pitch, math.atan2(lv.x, math.hypot(lv.y, lv.z))


def turn(yaw, pitch, roll=0.0):
    return Matrix.Rotation(yaw, 3, 'Z') @ Matrix.Rotation(pitch, 3, 'X') @ Matrix.Rotation(roll, 3, 'Y')


def flat_feet(arm, rest0, share):
    """The feet kept nearer flat than the clip's: `share` of its pitch and roll. A man rolls over his toes; this foot
    is a plate 66 cm long, and would lift the whole machine."""
    for side in 'LR':
        b = arm.pose.bones['foot.' + side]; r0 = rest0['foot.' + side].to_3x3()
        y, p, r = euler_of(b.matrix.to_3x3() @ r0.inverted())
        m = (turn(y, p * share, r * share) @ r0).to_4x4(); m.translation = b.matrix.translation.copy(); b.matrix = m
        b.scale = (1, 1, 1)
    bpy.context.view_layer.update()


def hip_limit(arm, rest0, most, open_deg=0.0, ahead=None):
    """The thighs turned outward by `open_deg`, clear of the weapon between them, and none raised past `most` degrees
    from the chest's down: its plate would meet the cage's waist bar. The shin keeps the clip's own lean.
    `ahead`: a thigh lifted forward (a knee up, crouching) points this many degrees out from dead ahead instead: between
    the weapon and the gripper on its side."""
    down = (arm.pose.bones['chest'].matrix.to_3x3() @ rest0['chest'].to_3x3().inverted()) @ Vector((0, 0, -1))
    for side in 'LR':
        b = arm.pose.bones['thigh.' + side]; sh = arm.pose.bones['shin.' + side]; ft = arm.pose.bones['foot.' + side]
        d = b.tail - b.head; open_now = open_deg
        if ahead is not None and -d.y > 0.5 * d.length:
            open_now = ahead - math.degrees(math.atan2(d.x if side == 'L' else -d.x, -d.y))
        if open_now:
            h = b.head.copy()
            b.matrix = Matrix.Translation(h) @ Matrix.Rotation(math.radians(open_now if side == 'L' else -open_now), 4, Vector((0, 0, 1))) @ Matrix.Translation(-h) @ b.matrix.copy()
            b.scale = (1, 1, 1); bpy.context.view_layer.update()
        d = (b.tail - b.head).normalized(); a = math.degrees(down.angle(d, 0.0))
        if a > most:
            keep = [(q, q.matrix.to_3x3().copy()) for q in (sh, ft)]
            h = b.head.copy(); ax = d.cross(down).normalized()
            b.matrix = Matrix.Translation(h) @ Matrix.Rotation(math.radians(a - most), 4, ax) @ Matrix.Translation(-h) @ b.matrix.copy()
            b.scale = (1, 1, 1); bpy.context.view_layer.update()
            for q, m in keep:
                m = m.to_4x4(); m.translation = q.matrix.translation.copy(); q.matrix = m; q.scale = (1, 1, 1)
                bpy.context.view_layer.update()


def gun_axes(D):
    """The weapon's axes (columns: barrel, down, left) for a body turned by D, the barrel straight ahead of it."""
    return Matrix((D @ Vector((0, -1, 0)), D @ Vector((0, 0, -1)), D @ Vector((1, 0, 0)))).transposed()


# ---- the machine's own clips -------------------------------------------------------------------------------------------
def smooth(x):
    x = min(1.0, max(0.0, x)); return x * x * (3 - 2 * x)


def hermite(s, a, b, va, vb):
    """From a to b with the speeds va, vb (per unit of s) at the ends."""
    return (2 * s ** 3 - 3 * s * s + 1) * a + (s ** 3 - 2 * s * s + s) * va + (3 * s * s - 2 * s ** 3) * b + (s ** 3 - s * s) * vb


SOLE = {'toe': 0.44, 'heel': 0.225, 'ankle': 0.215}                # the foot's plate from its ankle, metres (ratti_armatura.py)


def step(p, G):
    """The foot at phase p (0: it lands) of a stride `G`: the ankle ahead of the hip (metres, forward), its height, the
    foot's pitch (degrees, + the heel up). On the ground it slides back at the walk's speed, comes down on its heel and
    leaves by its toe, the plate's edge staying on the ground."""
    d, A = G['appoggio'], G['passo_m'] / 2; v = 2 * A / d

    def on(p):
        ph = -G['tallone'] * (1 - smooth(p / 0.10)) + G['punta'] * smooth((p - 0.62 * d) / (0.38 * d))
        r = math.radians(abs(ph)); y = A - v * p; h = SOLE['ankle']
        k = SOLE['toe'] if ph > 0 else SOLE['heel']; sg = 1 if ph > 0 else -1
        # the ankle turns about the edge that stays down
        return y + sg * (k - k * math.cos(r) + h * math.sin(r)), h * math.cos(r) + k * math.sin(r), ph
    if p <= d:
        return on(p)
    s = (p - d) / (1 - d); e = 1e-3; a, b = on(d), on(0.0)
    va = (a[0] - on(d - e)[0]) / e * (1 - d); vb = (on(e)[0] - b[0]) / e * (1 - d)
    y = hermite(s, a[0], b[0], va, vb)
    # lifted early, behind the body, so the knee comes through low under the weapon; the toe hangs, then the plate levels
    z = a[1] + (b[1] - a[1]) * smooth(s) + G['alza_m'] * math.sin(math.pi * s ** 0.72) ** 1.4
    ph = a[2] + (b[2] - a[2]) * smooth(s * 1.15) + G.get('pende', 0.0) * math.sin(math.pi * min(1.0, s * 1.5)) ** 2
    return y, z, ph


def leg(arm, rest0, side, ankle, toe_out, pitch, knee_out):
    """The leg on `side` with its ankle at `ankle` (armature space), the foot turned out and pitched (degrees), the knee
    ahead and `knee_out` (degrees) outward. Returns the share of its reach used."""
    s = 1 if side == 'L' else -1; pb = arm.pose.bones
    th, sh, ft = (pb[n + side] for n in ('thigh.', 'shin.', 'foot.'))
    H = th.head.copy(); l1, l2 = th.length, sh.length
    a = math.radians(knee_out) * s; pole = Vector((math.sin(a), -math.cos(a), 0.12))
    K, A, use = two(H, ankle, l1, l2, pole)

    def frame(d, p):
        d = d.normalized(); p = (p - d * p.dot(d)).normalized(); return Matrix((d, p, d.cross(p))).transposed()
    for b, at, d in ((th, H, K - H), (sh, K, A - K)):
        r0 = rest0[b.name].to_3x3(); m = (frame(d, pole) @ frame(r0.col[1], Vector((0, -1, 0))).transposed() @ r0).to_4x4()
        m.translation = at; b.matrix = m; b.scale = (1, 1, 1); bpy.context.view_layer.update()
    m = (Matrix.Rotation(math.radians(toe_out) * s, 3, 'Z') @ Matrix.Rotation(math.radians(pitch), 3, 'X') @ rest0['foot.' + side].to_3x3()).to_4x4()
    m.translation = A; ft.matrix = m; ft.scale = (1, 1, 1); bpy.context.view_layer.update()
    return use


def own_clips(arm, R, report):
    """The recipe's `passi`, made here on the same bones: `fermo` (idle, aim: the feet planted, it breathes and leans
    from one leg to the other), `colpo` (fire: aim's own stance, the kick through the hips, the chest and the weapon),
    `passo` (walk, run). The chest gets the small moves only; `carry` adds the stance's turn and lean."""
    rest0 = {b.name: b.matrix_local.copy() for b in arm.data.bones}; sc = bpy.context.scene; rep = {}
    hip0 = rest0['hips'].translation.copy(); J = {s: rest0['thigh.' + s].translation - hip0 for s in 'LR'}
    for n, G in R['passi'].items():
        old = bpy.data.actions.get(n)
        if old:
            bpy.data.actions.remove(old)
        act = bpy.data.actions.new(n); act.use_fake_user = True; ad = arm.animation_data or arm.animation_data_create(); ad.action = act
        if hasattr(act, 'slots'):
            ad.action_slot = act.slots.new('OBJECT', arm.name) if not act.slots else act.slots[0]
        N = G['fotogrammi']; most = 0.0
        for f in range(N + 1 if G['modo'] != 'colpo' else N):
            t = f / N; w = 2 * math.pi * t; sin, cos = math.sin, math.cos
            for b in arm.pose.bones:
                b.matrix_basis = Matrix.Identity(4)
            hp = G['anche']; yaw, pitch, roll, dx, dy, dz = math.radians(hp[1]), math.radians(hp[2]), 0.0, hp[3], hp[4], hp[0]; cy = cp = cr = 0.0
            if G['modo'] == 'passo':
                # two steps a stride: the hips lowest just after each landing (heavy), over the foot that carries, turned
                # with the leg that goes ahead; the chest answers each landing with a nod
                k = G['peso']; land = 4 * math.pi * (t - G['cede'])
                dz += -k[0] * 0.5 * (1 + cos(land)); dx += k[1] * sin(w + 0.6); yaw += math.radians(k[2]) * -cos(w); roll += math.radians(k[3]) * sin(w + 0.6)
                cp = math.radians(k[4]) * cos(land); cr = -roll * 0.6
            elif G['modo'] == 'fermo':
                k = G['respiro']; dz += k[0] * sin(2 * w); dx += k[1] * sin(w); cp = math.radians(k[2]) * sin(2 * w + 0.7); cy = math.radians(k[3]) * sin(w + 0.4)
            else:
                e = 0.0 if f == 0 else math.exp(-(f - 1) / AN.FPS / G['torna_s'])
                e *= math.cos(min(math.pi, (f - 1) / AN.FPS * 9.0)) if f > 1 else 1.0
                k = G['rinculo']; dy += k[0] * e; dz += k[1] * e; cp = math.radians(k[2]) * e; cy = math.radians(k[3]) * e; yaw += cy * 0.35
            hips = (turn(yaw, pitch, roll) @ rest0['hips'].to_3x3()).to_4x4(); hips.translation = hip0 + Vector((dx, dy, dz))
            arm.pose.bones['hips'].matrix = hips; arm.pose.bones['hips'].scale = (1, 1, 1); bpy.context.view_layer.update()
            c = arm.pose.bones['chest']; bpy.context.view_layer.update()
            m = (turn(cy, cp, cr) @ rest0['chest'].to_3x3()).to_4x4(); m.translation = c.matrix.translation.copy(); c.matrix = m; c.scale = (1, 1, 1)
            for side, s in (('L', 1), ('R', -1)):
                if G['modo'] == 'passo':
                    y, z, ph = step((t + (0.0 if side == 'L' else 0.5)) % 1.0, G)
                    a = Vector((G['largo'] * s, hip0.y - y + G.get('avanti', 0.0), z)); out = G['punte']
                else:
                    x, y, out = G['piedi'][side]; a = Vector((x, y, SOLE['ankle'])); ph = 0.0
                most = max(most, leg(arm, rest0, side, a, out, ph, G['ginocchia']))
            AN.key(arm, AN.ORDER, f)
        if G['modo'] == 'passo':
            act['viaggio'] = G['passo_m'] / G['appoggio'] / N * AN.FPS
        rep[n] = [N, round(most, 3)]
        if most > 1.0:
            raise RuntimeError('le gambe non arrivano a terra nella clip %s: %.3f' % (n, most))
    AN.rest(arm); report['passi'] = rep


# ---- the carry on the hip ------------------------------------------------------------------------------------------------
def grip_hand(arm, side, S0, q, lens, pole, bar, most, straight=0.0):
    """The arm on `side` from the shoulder S0 to a gripper closed at q on a bar along `bar`: the hand as square to the bar
    as a wrist bent at most `most` degrees lets it. Returns the elbow, the wrist, the hand's turn, the reach used, the
    wrist's bend and how far from square it holds (degrees)."""
    h = (q - S0).normalized(); E = W = None
    for _ in range(12):
        W = q - h * lens[2]; E, W, use = two(S0, W, lens[0], lens[1], pole); fa = (W - E).normalized()
        sq = (fa - bar * fa.dot(bar)).normalized(); a = fa.angle(sq, 0.0)
        k = min(1.0, math.radians(most) / a) if a > 1e-4 else 1.0
        g = fa.to_4d().to_3d().lerp(sq, 0.0)
        ax = fa.cross(sq); g = (Matrix.Rotation(a * k, 3, ax.normalized()) @ fa) if ax.length > 1e-5 else sq
        h = (h + g).normalized()
    W = q - h * lens[2]; E, W, use = two(S0, W, lens[0], lens[1], pole); fa = (W - E).normalized()
    pn = h.cross(bar).normalized()
    if pn.z > 0:
        pn = -pn                                                    # the palm down on the handle
    return E, W, AN.hand_rot(arm, side, h, pn), use, math.degrees(fa.angle(h, 0.0)), 90 - math.degrees(math.acos(min(1, abs(h.dot(bar)))))


def carry(arm, R, left, report):
    """The weapon on the right hip in every clip but the falls (`falls`). The chest is turned and leant as the recipe's
    `busto` says, with a share of the clip's own moves; the weapon rides on it, so the machine swings it by turning its
    chest: its barrel is where `canna` says, dead ahead and level in the aim clips. The right gripper is fixed to it (it
    rides on hand.R), the left one comes across to the handle. Returns the weapon's rest frame (4x4, armature space) and
    the right hand's in the weapon's."""
    P = R['porto']; sc = bpy.context.scene; own = R['passi']
    AN.densify(arm)
    rest0 = {b.name: b.matrix_local.copy() for b in arm.data.bones}
    ch0 = rest0['chest']; L = {s: [arm.data.bones[n + s].length for n in ('upperarm.', 'forearm.', 'hand.')] for s in 'LR'}
    sh0 = {s: arm.data.bones['upperarm.' + s].head_local.copy() for s in 'LR'}
    grip0 = V3(P['impugnatura']); pick = lambda k, n: P[k].get(n, P[k]['_'])
    # the right gripper's hold: in the weapon's own axes (barrel, down, left) the hand's line; its palm to the weapon's left
    hl = V3(P['mano_destra']).normalized()
    B0 = gun_axes(Matrix.Identity(3)); H = AN.hand_rot(arm, 'R', B0 @ hl, B0 @ Vector((0, 0, 1)))
    QR = (B0.transposed() @ H).to_4x4(); QR.translation = -hl * L['R'][2]
    rep = {}
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        if act.name == 'resa':                                      # its weapon is on the ground (`raised`)
            continue
        AN.use_clip(arm, act); n = act.name; fr = AN.frames(act); worst = [0.0] * 5; pb = arm.pose.bones
        pole = {s: V3(pick('gomiti', n)[s]).normalized() for s in 'LR'}
        mean = [0.0, 0.0, 0.0]
        if n not in FALLS and n not in own:                         # a borrowed clip's own turn and lean are a rifleman's
            tot = []
            for f in fr:
                sc.frame_set(f); bpy.context.view_layer.update(); tot.append(euler_of(pb['chest'].matrix.to_3x3() @ ch0.to_3x3().inverted()))
            mean = np.array(tot).mean(0)
        for f in fr:
            sc.frame_set(f); bpy.context.view_layer.update()
            k = 1.0 if n in own else P['bacino'].get(n, 1.0)
            if k != 1.0:                                            # a man stands side on to shoot; the machine squarer
                h = pb['hips'].matrix.copy(); yw = euler_of(h.to_3x3() @ rest0['hips'].to_3x3().inverted())[0]
                m = Matrix.Rotation(-yw * (1 - k), 4, 'Z') @ h; m.translation = h.translation; pb['hips'].matrix = m; pb['hips'].scale = (1, 1, 1)
                bpy.context.view_layer.update()
            if n not in own:
                flat_feet(arm, rest0, P['piede'].get(n, P['piede']['_']))
            if n in FALLS:                                          # the chest nearer the hips: the belt gives little
                Hd = pb['hips'].matrix.to_3x3() @ rest0['hips'].to_3x3().inverted(); Cd = pb['chest'].matrix.to_3x3() @ ch0.to_3x3().inverted()
                for b, k in (('spine', 0.25), ('chest', 0.5)):
                    m = (Hd.to_quaternion().slerp(Cd.to_quaternion(), k).to_matrix() @ rest0[b].to_3x3()).to_4x4(); m.translation = pb[b].matrix.translation.copy()
                    pb[b].matrix = m; pb[b].scale = (1, 1, 1); bpy.context.view_layer.update()
                for b in ('neck', 'head'):
                    pb[b].rotation_quaternion = (1, 0, 0, 0)
                hip_limit(arm, rest0, P['anca_max_deg'] - 8)
                AN.key(arm, AN.ORDER, f); continue
            t = (f - fr[0]) / max(1, fr[-1] - fr[0])
            hip_turn = pb['hips'].matrix.to_3x3() @ rest0['hips'].to_3x3().inverted()
            y, p, r = np.array(euler_of(pb['chest'].matrix.to_3x3() @ ch0.to_3x3().inverted())) - mean
            K = pick('busto', n)
            # aiming in a borrowed clip the machine braces its chest: the actor's sway would take the barrel off the shot
            k = 1.0 if n in own else 0.0 if n in AIMS else P['quota']
            Dn = turn(math.radians(K[0]), math.radians(K[1])); D = turn(math.radians(K[0]) + y * k, math.radians(K[1]) + p * k, r * k)
            # the spine half way between the hips and the chest
            half = hip_turn.to_quaternion().slerp(D.to_quaternion(), 0.5).to_matrix()
            for b, dd in (('spine', half), ('chest', D)):
                m = (dd @ rest0[b].to_3x3()).to_4x4(); m.translation = pb[b].matrix.translation.copy()
                pb[b].matrix = m; pb[b].scale = (1, 1, 1); bpy.context.view_layer.update()
            if n not in own:
                hip_limit(arm, rest0, P['anca_max_deg'], pick('cosce_aperte', n), P['ginocchio_avanti'].get(n))
            # the pilot looks where the barrel points
            for b, q in (('neck', 0.5), ('head', 1.0)):
                look = D.to_quaternion().slerp(turn(math.radians(P['canna'].get(n, P['canna']['_'])[0]), math.radians(K[1]) * 0.35).to_quaternion(), P['sguardo'] * q).to_matrix()
                m = (look @ rest0[b].to_3x3()).to_4x4(); m.translation = pb[b].matrix.translation.copy(); pb[b].matrix = m; pb[b].scale = (1, 1, 1); bpy.context.view_layer.update()
            X = pb['chest'].matrix @ ch0.inverted(); X.translation = X.translation
            cn = pick('canna', n); move = D @ Dn.inverted()
            swing = math.sin(math.pi * min(1, t * 1.15)) if n == 'reload' else 0.0
            G = (move @ gun_axes(turn(math.radians(cn[0]), math.radians(cn[1] - P['ricarica_alza_deg'] * swing)))).to_4x4()
            G.translation = X @ (grip0 + V3(P['alza'].get(n, [0, 0, 0])))
            if n == 'fire':                                         # the weapon slides back in the grippers' hold too
                G.translation += move @ Vector((0, own[n]['arma_m'] * (0.0 if f == fr[0] else math.exp(-(f - fr[0] - 1) / AN.FPS / own[n]['torna_s'])), 0))
            hd = G @ QR
            E, W, use = two(X @ sh0['R'], hd.translation, L['R'][0], L['R'][1], D @ pole['R'])
            AN.set_arm(arm, 'R', E, W, hd.to_3x3())
            bend = math.degrees((W - E).angle(hd.to_3x3() @ Vector((0, 1, 0)), 0.0))
            # the left one across to the handle; reloading, off it by `ricarica` (barrel, down, left), to the cell and back
            q = G @ (left + V3(P['ricarica']) * smooth(swing * 1.2))
            El, Wl, rl, ul, bl, sq = grip_hand(arm, 'L', X @ sh0['L'], q, L['L'], D @ pole['L'], (G.to_3x3() @ Vector((0, 0, 1))).normalized(), P['polso_max_deg'])
            AN.set_arm(arm, 'L', El, Wl, rl)
            worst = [max(a, b) for a, b in zip(worst, (use, ul, bend, bl, sq))]
            for b in pb:
                b.scale = (1, 1, 1)
            AN.key(arm, AN.ORDER, f)
        if n not in FALLS:
            rep[n] = [round(v, 3 if i < 2 else 1) for i, v in enumerate(worst)]
    AN.rest(arm)
    # the right and left reach used (1: straight), the wrists' bends, how far from square the left one holds the handle
    report['porto'] = rep
    bad = [k for k, v in rep.items() if max(v[:2]) > 1.0]
    if bad:
        print('PORTO', rep); raise RuntimeError('una pinza non arriva all arma nelle clip %s' % bad)
    return rest0['hand.R'] @ QR.inverted(), QR


def falls(arm, R, QR, left):
    """The arms in the falls, once the body lies where it lies: the power goes, they drop from the weapon to its sides;
    the weapon stays in the right gripper, level, its barrel ahead, and comes to rest on the ground."""
    P = R['porto']; sc = bpy.context.scene; b0 = arm.data.bones; ch0 = b0['chest'].matrix_local; grip0 = V3(P['impugnatura']); low = math.radians(P['canna']['_'][1])
    L = {s: [b0[n + s].length for n in ('upperarm.', 'forearm.', 'hand.')] for s in 'LR'}; sh0 = {s: b0['upperarm.' + s].head_local for s in 'LR'}
    el = {s: V3(P['gomiti']['_'][s]).normalized() for s in 'LR'}
    for n in FALLS:
        act = bpy.data.actions[n]; AN.use_clip(arm, act); fr = AN.frames(act)
        for f in fr:
            sc.frame_set(f); bpy.context.view_layer.update(); pb = arm.pose.bones
            X = pb['chest'].matrix.copy() @ ch0.inverted(); D = X.to_3x3(); go = min(1.0, (f - fr[0]) / 14.0); go = go * go * (3 - 2 * go)
            yaw = euler_of(pb['hips'].matrix.to_3x3() @ b0['hips'].matrix_local.to_3x3().inverted())[0]
            G = gun_axes(turn(yaw * go, low * (1 - go))).to_4x4()
            over = min(1.0, math.degrees((D @ Vector((0, 0, 1))).angle(Vector((0, 0, 1)), 0.0)) / 65.0); over = over * over * (3 - 2 * over) * go

            def drop(q, z, c=X @ Vector((0, 0, 1.75))):
                # as the body goes over the gripper sinks to the ground: beside a body on its back or its face, before
                # one on its side, never through it
                w = Vector((q.x - c.x, q.y - c.y)); a = D @ Vector((0, -1, 0)); g = w + Vector((a.x, a.y)) * 1.3
                g = c.xy + g.normalized() * max(0.95, w.length); g = Vector((q.x, q.y)).lerp(g, over)
                return Vector((g.x, g.y, max(z, q.z + (z - q.z) * over)))
            G.translation = drop(X @ grip0.lerp(Vector((-0.80, -0.16, 1.12)), go), 0.17)
            hd = G @ QR
            E, W, _ = two(X @ sh0['R'], hd.translation, L['R'][0], L['R'][1], D @ el['R']); AN.set_arm(arm, 'R', E, W, hd.to_3x3())
            q = X @ (grip0 + gun_axes(Matrix.Identity(3)) @ left).lerp(Vector((0.80, -0.16, 1.05)), go); q = drop(q, 0.13)
            El, tl, _ = two(X @ sh0['L'], q, L['L'][0], L['L'][1] + L['L'][2], D @ el['L'].lerp(Vector((0.6, 0.8, -0.1)), go).normalized())
            rl = straight_hand(arm, 'L', El, tl, D @ Vector((-1, 0, 0))); AN.set_arm(arm, 'L', El, tl - rl @ Vector((0, L['L'][2], 0)), rl)
            for b in pb:
                b.scale = (1, 1, 1)
            AN.key(arm, [x for x in AN.ORDER if 'arm' in x or 'hand' in x], f)
    AN.rest(arm)


def raised(arm, R, report):
    """The surrender (`passi.resa`, the feet planted, its weapon dropped): both grippers up as high as the shoulders let
    them, open toward its foe, clear of the helmet, the shoulder plates and the pack. The recipe's `resa`: `mani`, the
    left gripper's tip and `gomito`, where its elbow goes, on the chest at rest (metres; the right mirrored in x);
    `dita`, the hand's own line; `sguardo`, how far the pilot's head bows (degrees)."""
    P = R.get('resa')
    if not P:
        return
    sc = bpy.context.scene; b0 = arm.data.bones; ch0 = b0['chest'].matrix_local; act = bpy.data.actions['resa']; AN.use_clip(arm, act)
    pb = arm.pose.bones; most = bend = 0.0; fr = AN.frames(act)
    for f in fr:
        sc.frame_set(f); bpy.context.view_layer.update()
        X = pb['chest'].matrix.copy() @ ch0.inverted(); D = X.to_3x3()
        for b, k in (('neck', 0.4), ('head', 1.0)):
            m = (D @ turn(0.0, math.radians(P['sguardo'] * k)) @ b0[b].matrix_local.to_3x3()).to_4x4()
            m.translation = pb[b].matrix.translation.copy(); pb[b].matrix = m; pb[b].scale = (1, 1, 1); bpy.context.view_layer.update()
        lift = 0.012 * math.sin(4 * math.pi * (f - fr[0]) / (fr[-1] - fr[0]))
        for s, sx in (('L', 1), ('R', -1)):
            M = Vector((sx, 1, 1)); at = lambda k: V3([a * b for a, b in zip(P[k], M)])
            L = [b0[n + s].length for n in ('upperarm.', 'forearm.', 'hand.')]; S0 = X @ b0['upperarm.' + s].head_local
            line = (D @ at('dita')).normalized(); tip = X @ (at('mani') + Vector((0, 0, lift)))
            E, W, use = two(S0, tip - line * L[2], L[0], L[1], (X @ at('gomito') - S0).normalized())
            AN.set_arm(arm, s, E, W, AN.hand_rot(arm, s, line, D @ Vector((0, -1, 0))))
            most = max(most, use); bend = max(bend, math.degrees((W - E).angle(line, 0.0)))
        for b in pb:
            b.scale = (1, 1, 1)
        AN.key(arm, [x for x in AN.ORDER if 'arm' in x or 'hand' in x or x in ('neck', 'head')], f)
    AN.rest(arm); report['resa'] = {'braccio_teso': round(most, 3), 'polso_deg': round(bend, 1)}
    if most > 1.0:
        raise RuntimeError('le braccia non arrivano dove la resa le vuole: %.3f' % most)


# ---- the ground and the clashes ----------------------------------------------------------------------------------------
def ground(arm, body, report):
    """The hips raised or lowered, frame by frame, so the lowest point stands on the ground: a foot in the clips he
    stands or walks in, any part in the falls; a running or thrown machine is only kept from going under."""
    sc = bpy.context.scene; rep = {}
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        AN.use_clip(arm, act); fr = AN.frames(act); lows = []
        for f in fr:
            sc.frame_set(f); bpy.context.view_layer.update()
            arms = lambda p: act.name not in FALLS or not p['bones'][0].startswith(('upperarm', 'forearm', 'hand'))
            lows.append(min(float(V[:, 2].min()) for _, V in body.posed(pose_now(arm), arms)))
        dz = np.array([-z if (z < 0 or act.name not in FALLS + ('run',)) else 0.0 for z in lows])
        if act.name == 'death_3':                                  # a blast lifts a machine this heavy half as high
            dz = np.array([-z * 0.5 if z > 0 else d for z, d in zip(lows, dz)])
        if act.name in FALLS:                                      # one smooth rise and settling, never under
            k = np.ones(5) / 5; dz = np.maximum(dz, np.convolve(np.pad(dz, 2, mode='edge'), k, 'valid'))
        for f, d in zip(fr, dz):
            sc.frame_set(f); bpy.context.view_layer.update()
            h = arm.pose.bones['hips']; m = h.matrix.copy(); m.translation.z += float(d); h.matrix = m
            h.scale = (1, 1, 1); h.keyframe_insert('location', frame=f)
        rep[act.name] = [round(min(lows), 3), round(max(lows), 3), round(float(dz.max()), 3)]
    AN.rest(arm); report['terra'] = rep                             # the lowest point before, min and max; the most raised


def bar_faces(gun, holds):
    """The faces of the loose pieces of the weapon the two grippers close on: those whose middle is at a hold."""
    V = np.array([tuple(v.co) for v in gun.data.vertices]); par = list(range(len(V))); seen = {}

    def root(i):
        while par[i] != i:
            par[i] = par[par[i]]; i = par[i]
        return i
    for i, v in enumerate(V):
        par[root(i)] = root(seen.setdefault(tuple(np.round(v, 4)), i))
    F = [tuple(p.vertices) for p in gun.data.polygons]
    for f in F:
        for i in f[1:]:
            par[root(i)] = root(f[0])
    out = set()
    for r in {root(i) for i in range(len(V))}:
        q = V[[i for i in range(len(V)) if root(i) == r]]
        if any(((q.min(0) - 0.01 <= h) & (h <= q.max(0) + 0.01)).all() for h in holds):
            out |= {f for f in F if root(f[0]) == r}
    return out


def clashes(arm, body, gun, report, bars=frozenset()):
    """Every third frame of every clip: which pieces that move cut the cage or the pilot, and in how many frames."""
    sc = bpy.context.scene; rep = {}
    still = lambda p: p['bones'][0] in ('chest',) and any(k in p['name'] for k in ('hoop', 'strut', 'rail', 'bar_', 'suit', 'helmet', 'face', 'rim', 'chin', 'collar'))
    moves = lambda p: p['bones'][0].startswith(('forearm', 'hand', 'thigh', 'shin'))
    tree = lambda V, F: BVHTree.FromPolygons([tuple(v) for v in V], F)
    g0 = np.c_[np.array([tuple(v.co) for v in gun.data.vertices]), np.ones(len(gun.data.vertices))]; gF = [tuple(p.vertices) for p in gun.data.polygons]
    gH = [f for f in gF if tuple(f) not in bars]                     # what no gripper may touch: all but the two bars they hold
    hr = np.linalg.inv(np.array(arm.data.bones['hand.R'].matrix_local))
    for act in sorted(bpy.data.actions, key=lambda a: a.name):
        AN.use_clip(arm, act); fr = AN.frames(act); hits = {}
        for f in fr[::3]:
            sc.frame_set(f); bpy.context.view_layer.update(); P = pose_now(arm)
            A = [(p['name'], tree(V, p['F'])) for p, V in body.posed(P, still)]
            B = [(p['name'], tree(V, p['F'])) for p, V in body.posed(P, moves)] + [('ARMA', tree((P['hand.R'] @ hr @ g0.T).T[:, :3], gF))]
            T = [(p['name'], tree(V, p['F'])) for p, V in body.posed(P, lambda p: p['bones'][0].startswith(('thigh', 'shin')))]
            for nb, tb in B:
                for na, ta in A:
                    if tb.overlap(ta):
                        k = nb.replace('R_', '') + ' > ' + na.replace('R_', ''); hits[k] = hits.get(k, 0) + 1
            gt = B[-1][1]; gh = tree((P['hand.R'] @ hr @ g0.T).T[:, :3], gH)
            for nb, tb in B[:-1] + [(p['name'], tree(V, p['F'])) for p, V in body.posed(P, lambda p: p['bones'][0].startswith(('upperarm', 'foot', 'hips')) or 'pack' in p['name'] or 'flap' in p['name'])]:
                if not nb.startswith(('R_thigh', 'R_shin')) and tb.overlap(gh if nb.startswith('R_hand') else gt):
                    k = 'ARMA > ' + nb.replace('R_', ''); hits[k] = hits.get(k, 0) + 1
            for nb, tb in B:
                if nb == 'ARMA' or nb.startswith(('R_hand', 'R_forearm')):
                    for na, ta in T:
                        if tb.overlap(ta):
                            k = nb.replace('R_', '') + ' > ' + na.replace('R_', ''); hits[k] = hits.get(k, 0) + 1
        if hits:
            rep[act.name] = {'fotogrammi': len(fr[::3]), **dict(sorted(hits.items(), key=lambda t: -t[1])[:8])}
    AN.rest(arm); report['urti'] = rep


# ---- the sheet of poses ------------------------------------------------------------------------------------------------
def poses(arm, path):
    """Every clip at two or three moments, from the front left and from the right side, for the eye."""
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.background_type = 'VIEWPORT'; sc.display.shading.background_color = (.62, .66, .70)
    sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'MATERIAL'; sc.view_settings.view_transform = 'Standard'
    for m in bpy.data.materials:
        n = next((n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'), None) if m.use_nodes else None
        if n:
            m.diffuse_color = n.inputs['Base Color'].default_value
    w, h = 330, 330; sc.render.resolution_x, sc.render.resolution_y = w, h
    cam = bpy.data.cameras.new('CP'); cam.type = 'ORTHO'; cam.ortho_scale = 4.3
    co = bpy.data.objects.new('CP', cam); sc.collection.objects.link(co); sc.camera = co; co.rotation_mode = 'QUATERNION'
    fl = bpy.data.meshes.new('T'); fl.from_pydata([(-9, -9, 0), (9, -9, 0), (9, 9, 0), (-9, 9, 0)], [], [(0, 1, 2, 3)])
    sc.collection.objects.link(bpy.data.objects.new('T', fl))
    for o in bpy.data.objects:
        if o.name.startswith(('BODY_LOD', 'ARMA_LOD')):
            o.hide_render = True
    shots = [(n, t) for n in ('idle', 'walk', 'run', 'crouch', 'crouch_walk', 'aim', 'crouch_aim', 'fire', 'reload', 'hit') for t in (0.1, 0.6)] + \
            [(n, t) for n in FALLS for t in (0.15, 0.3, 0.5, 1.0)]
    rows = []
    for name, t in shots:
        act = bpy.data.actions.get(name)
        if not act:
            continue
        arm.animation_data.action = act; a, b = act.frame_range; sc.frame_set(int(round(a + (b - a) * t)))
        for loc in ((-3.2, -5.0, 2.6), (6, 0.001, 1.2)):
            hp = arm.pose.bones['hips'].head; at = Vector((hp.x, hp.y - 0.4, 1.3)); co.location = at + Vector(loc)
            co.rotation_quaternion = (at - co.location).to_track_quat('-Z', 'Y')
            f = path.replace('.png', '_t.png'); sc.render.filepath = f; bpy.ops.render.render(write_still=True)
            im = bpy.data.images.load(f, check_existing=False); rows.append(np.array(im.pixels[:], dtype=np.float32).reshape(h, w, 4)); bpy.data.images.remove(im)
    arm.animation_data.action = None
    n = 8; rows += [np.ones((h, w, 4), np.float32)] * (-len(rows) % n)
    big = np.concatenate([np.concatenate(rows[i:i + n], 1) for i in range(0, len(rows), n)][::-1], 0)
    out = bpy.data.images.new('sheet', big.shape[1], big.shape[0]); out.pixels[:] = big.ravel(); out.filepath_raw = path; out.file_format = 'PNG'; out.save()


def main():
    with open(os.path.abspath(sys.argv[-1]), 'rb') as f:
        R = tomllib.load(f)
    aid = R['id']; out_dir = os.path.join(C.ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', aid); os.makedirs(out_dir, exist_ok=True)
    report = {'id': aid, 'ricetta_v': R.get('v', 1)}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, R['scheletro']))
    arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
    for n in ('BODY', 'BODY_LOD1', 'BODY_LOD2'):
        bpy.data.objects.remove(bpy.data.objects[n], do_unlink=True)
    if arm.animation_data:
        for tr in list(arm.animation_data.nla_tracks):
            arm.animation_data.nla_tracks.remove(tr)
        arm.animation_data.action = None
    AN.rest(arm); reshape(arm, R['giunti'])
    clips = R['animazioni']['clip']
    AN.clips_from(R, C.ROOT, arm, report); own_clips(arm, R, report)
    clips = {**clips, **R['passi']}
    for a in list(bpy.data.actions):
        if a.name not in clips:
            bpy.data.actions.remove(a)
    pieces = load_pieces(R['mano']); body3 = Body(arm, pieces)
    gun, left, tip = weapon_mesh(R, report)
    rest_gun, QR = carry(arm, R, left, report)
    gun.data.transform(rest_gun)
    ground(arm, body3, report); falls(arm, R, QR, left); raised(arm, R, report); clashes(arm, body3, gun, report, bar_faces(gun, [np.array(rest_gun @ h) for h in (Vector((0, 0, 0)), left)]))
    arm['anims'] = json.dumps({n: AN.clip_meta(arm, n) for n in clips}); report['numeri'] = json.loads(arm['anims'])
    # the muzzle, and the two grippers' own points: x the barrel, y down, at the closed jaws
    e = bpy.data.objects['FX.muzzle']; m = e.matrix_world.copy(); m.translation = arm.matrix_world @ (rest_gun @ tip); e.matrix_world = m
    for side in 'RL':
        q = bpy.data.objects.new('FX.pinza_' + side, None); bpy.context.scene.collection.objects.link(q)
        q.parent = arm; q.parent_type = 'BONE'; q.parent_bone = 'hand.' + side
        b = arm.data.bones['hand.' + side]; w = (rest_gun.copy() if side == 'R' else b.matrix_local.copy()); w.translation = b.tail_local
        bpy.context.view_layer.update(); q.matrix_world = arm.matrix_world @ w
    # the body: its pieces joined, their colours, posed from the A-pose to the rest pose, bound
    S.deselect()
    for p in pieces:
        p['o'].select_set(True)
    bpy.context.view_layer.objects.active = pieces[0]['o']; bpy.ops.object.join(); body = bpy.context.active_object; body.name = 'BODY'
    S.palette_mats(body, R['fazione'], R.get('colori'))
    report['triangoli_corpo'] = S.tri_count(body); report['gruppi_pesi'] = S.bind(body, arm, auto=False)
    S.LOD_TRIS = tuple(R['triangoli']); S.VOXEL = 0.03
    guns = [gun]
    for i, t in ((1, 60), (2, 24)):
        g = gun.copy(); g.data = gun.data.copy(); g.name = 'ARMA_N%d' % i; bpy.context.scene.collection.objects.link(g); S.collapse_to(g, t); guns.append(g)
    for g in guns:
        g.vertex_groups.clear(); g.vertex_groups.new(name='hand.R').add(list(range(len(g.data.vertices))), 1.0, 'REPLACE')
        g.modifiers.new('Armature', 'ARMATURE').object = arm
    lods = [body] + [S.decimated(body, arm, n, t - S.tri_count(g)) for n, t, g in zip(('BODY_LOD1', 'BODY_LOD2'), S.LOD_TRIS[1:], guns[1:])]
    report['triangoli_arma'] = [S.tri_count(g) for g in guns]
    S.poses_sheet = poses
    S.finish(R, aid, arm, lods, guns, report, out_dir)


if __name__ == '__main__':
    main()
