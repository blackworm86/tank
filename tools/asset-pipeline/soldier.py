# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, Contratti: Soldati), phase 4 for the soldiers.
#   blender -b --factory-startup -P tools/asset-pipeline/soldier.py -- <spec.json> [...]
# The shared skeleton with the contract's bone names, the spec's parts in one skinned mesh (lofted sections with their
# weights blended across the joints, rigid kit bound to a bone or a blend), its LODs (BODY_LOD1, BODY_LOD2) from the
# same parts, the weapon in the right hand, and the animations computed here, frame by frame: a small
# rig in code (a two-bone IK puts the hands on the gun and the feet on the ground, the torso and the head turn by
# angles) gives each bone's pose, and that pose is keyed. The animations are one glTF animation each, by the contract's
# names; their loop flag and ground speed go in the SOLDIER node's extras (anims). Exports <game>/assets/models/<id>.glb,
# and keeps the .blend, a preview, each LOD, a frame sheet of every animation in tools/asset-pipeline/out/, and the
# silhouettes and flat-colour views in the concept's stance for concept_measure.py --compare (out/concept/).
#
# Frames: the spec and the rig work in the game's frame (metres, y up, the figure facing +z, his left on +x); Blender's
# is x, -z, y (C below); the glTF exporter brings it back.
import bpy, bmesh, sys, os, json, math
from mathutils import Matrix, Vector, Quaternion

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
GAME = os.path.join(ROOT, 'prototypes', 'rustline-commander')
OUT = os.path.join(HERE, 'out')
C = Matrix.Rotation(math.radians(90), 4, 'X')
CI = C.inverted()
FPS = 24

# ---- The skeleton (contract): name, head, tail (game frame, rest pose), parent, the bone's Z axis hint ---------------
FWD, UP = (0, 0, 1), (0, 1, 0)
LEFT_BONES = [
    ('upperarm.L', (0.2, 1.42, 0), (0.225, 1.13, 0), 'chest', FWD),
    ('forearm.L', (0.225, 1.13, 0), (0.245, 0.84, 0), 'upperarm.L', FWD),
    ('hand.L', (0.245, 0.84, 0), (0.25, 0.73, 0), 'forearm.L', FWD),
    ('thigh.L', (0.1, 0.92, 0), (0.1, 0.5, 0.01), 'hips', FWD),
    ('shin.L', (0.1, 0.5, 0.01), (0.1, 0.1, -0.01), 'thigh.L', FWD),
    ('foot.L', (0.1, 0.1, -0.01), (0.1, 0.03, 0.17), 'shin.L', UP),
]
def other(n): return n[:-2] + ('.R' if n.endswith('.L') else '.L') if n[-2:] in ('.L', '.R') else n
BONES = [
    ('hips', (0, 0.95, 0), (0, 1.07, 0), None, FWD),
    ('spine', (0, 1.07, 0), (0, 1.22, 0), 'hips', FWD),
    ('chest', (0, 1.22, 0), (0, 1.45, 0), 'spine', FWD),
    ('neck', (0, 1.45, 0), (0, 1.56, 0), 'chest', FWD),
    ('head', (0, 1.56, 0), (0, 1.8, 0), 'neck', FWD),
] + LEFT_BONES + [(other(n), (-h[0], h[1], h[2]), (-t[0], t[1], t[2]), other(p), z) for n, h, t, p, z in LEFT_BONES]
ORDER = [b[0] for b in BONES]  # parents before children


def g2b(v): return C.to_3x3() @ Vector(v)


def frame(Y, Zhint, at=(0, 0, 0)):
    """A 4x4 frame (game coords) with its Y along Y and its Z as near Zhint as the Y allows; X = Y x Z."""
    Y = Vector(Y).normalized(); Zh = Vector(Zhint)
    Z = (Zh - Y * Zh.dot(Y))
    if Z.length < 1e-6: Z = Vector((0, 0, 1)) - Y * Y.z
    Z.normalize(); X = Y.cross(Z)
    M = Matrix((X, Y, Z)).transposed().to_4x4(); M.translation = Vector(at); return M


def frame_xy(Y, Xhint, at=(0, 0, 0)):
    """As frame(), with the X axis as near Xhint as the Y allows; Z = X x Y."""
    Y = Vector(Y).normalized(); Xh = Vector(Xhint)
    X = (Xh - Y * Xh.dot(Y)).normalized(); Z = X.cross(Y)
    M = Matrix((X, Y, Z)).transposed().to_4x4(); M.translation = Vector(at); return M


def rotw(ypr):
    """A world rotation from yaw (about y, + turns the front to his left), pitch (about x, + tips forward / the muzzle
    down) and roll (about z), in degrees, applied in that order: yaw @ pitch @ roll."""
    y, p, r = (math.radians(a) for a in ypr)
    return Matrix.Rotation(y, 4, 'Y') @ Matrix.Rotation(p, 4, 'X') @ Matrix.Rotation(r, 4, 'Z')


def rotl(bts):
    """A bone's local rotation: bend about its X (+ the tip forward), twist about its Y (+ to his left), side about Z."""
    b, t, s = (math.radians(a) for a in bts)
    return Matrix.Rotation(t, 4, 'Y') @ Matrix.Rotation(b, 4, 'X') @ Matrix.Rotation(s, 4, 'Z')


def T(v): return Matrix.Translation(Vector(v))


def rot_only(M): R = M.copy(); R.translation = Vector((0, 0, 0)); return R


# The hands on the gun, as hand-bone frames in the gun's frame (origin the pistol grip, +z the muzzle, +y up): the
# right hand's fingers down and forward round the grip, the palm to the side; the left under the handguard, palm up.
GRIP_R = frame((0, -0.894, 0.447), (0, 0.447, 0.894), (-0.012, 0.045, -0.055))
MUZZLE = (0, 0.07, 0.72)  # in the gun's frame (the AK's muzzle brake); build() sets it and GRIP_L from the spec's weapon
GRIP_L = frame_xy((-0.45, 0.25, 0.85), (0, -1, 0), (0.035, -0.035, 0.2))

# ---- Geometry: the spec's parts, in the game's frame -----------------------------------------------------------------
def solid(rings, cap0=True, cap1=True):
    """A closed solid from rings of points (each ring the same count): quads between rings, n-gons at the ends."""
    V = [p for r in rings for p in r]; n = len(rings[0]); F = []
    for k in range(len(rings) - 1):
        for i in range(n): F.append([k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i])
    if cap0: F.append(list(range(n))[::-1])
    if cap1: F.append([(len(rings) - 1) * n + i for i in range(n)])
    return V, F


def section(M, w, d): return [M @ Vector((sx * w / 2, 0, sz * d / 2)) for sx, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1))]


def ring(M, r, n, ph=0.5): return [M @ Vector((r * math.cos(2 * math.pi * (i + ph) / n), 0, r * math.sin(2 * math.pi * (i + ph) / n))) for i in range(n)]


def axis_frame(a, b):
    a, b = Vector(a), Vector(b); Y = b - a
    hint = FWD if abs(Y.normalized().z) < 0.9 else UP
    return frame(Y, hint, a), frame(Y, hint, b)


def superring(M, w, d, n, e, jag=0.0):
    """A ring of n points round the section w x d (along the frame's X and Z), a superellipse: e 1 an ellipse, below
    1 squarer (fuller corners); jag pushes every other point out by that share (a ragged edge, the ghillie's)."""
    pts = []
    for i in range(n):
        a = 2 * math.pi * (i + 0.5) / n; c, s = math.cos(a), math.sin(a); j = 1 + (jag if i % 2 else 0)
        pts.append(M @ Vector((math.copysign(abs(c) ** e, c) * w / 2 * j, 0, math.copysign(abs(s) ** e, s) * d / 2 * j)))
    return pts


def weights_of(w): return {w: 1.0} if isinstance(w, str) else dict(w)


def loft_geo(p):
    """A loft: rings (centre, w, d, weights) joined in order; each ring square to the path there. The weights blend
    the bones across a joint, so the skin bends instead of breaking. mats[k] dresses the segment after ring k."""
    R = p['rings']; n = p.get('n', 8); e = p.get('sq', 0.6)
    cs = [Vector(r[0]) for r in R]; rings = []; W = []
    for i, r in enumerate(R):
        t = cs[min(i + 1, len(cs) - 1)] - cs[max(i - 1, 0)]
        hint = FWD if abs(t.normalized().z) < 0.9 else UP
        rings.append(superring(frame(t, hint, cs[i]), r[1], r[2], n, e, p.get('jag', 0.0))); W += [weights_of(r[3])] * n
    c0, c1 = p.get('caps', (True, True))
    V, F = solid(rings, c0, c1)
    mats = p.get('mats') or [p['mat']] * (len(R) - 1)
    M = [mats[k] for k in range(len(R) - 1) for _ in range(n)]
    if c0: M.append(mats[0])
    if c1: M.append(mats[-1])
    return V, F, W, M


def part_geo(p):
    """(vertices, faces, per-vertex weights, per-face material) of a spec part, in the game's frame."""
    k = p['kind']
    if k == 'loft': return loft_geo(p)
    if k == 'box':
        M = T(p['at']) @ rotw(p.get('rot', (0, 0, 0)))
        w, h, d = p['size']
        V, F = solid([section(M @ T((0, -h / 2, 0)), w, d), section(M @ T((0, h / 2, 0)), w, d)])
    elif k == 'fbox':
        Ma, Mb = axis_frame(p['a'], p['b'])
        V, F = solid([section(Ma, p['wa'], p['da']), section(Mb, p['wb'], p['db'])])
    elif k == 'cyl':
        Ma, Mb = axis_frame(p['a'], p['b'])
        V, F = solid([ring(Ma, p['r'], p['n']), ring(Mb, p['r2'], p['n'])])
    elif k == 'dome':
        at = Vector(p['at']); n = p['n']
        V, F = solid([ring(T(at), p['r'], n), ring(T(at + Vector((0, p['h'], 0))), p['r'] * 0.72, n)])
    else: raise KeyError(k)
    return V, F, [weights_of(p.get('wt') or p['bone'])] * len(V), [p['mat']] * len(F)


def mirrored(p):
    q = json.loads(json.dumps(p))
    if 'bone' in q: q['bone'] = other(p['bone'])
    if isinstance(q.get('wt'), dict): q['wt'] = {other(b): w for b, w in q['wt'].items()}
    for key in ('at', 'a', 'b'):
        if key in q: q[key][0] = -q[key][0]
    if 'rot' in q: q['rot'][1] = -q['rot'][1]; q['rot'][2] = -q['rot'][2]
    for r in q.get('rings', []):
        r[0][0] = -r[0][0]; r[3] = other(r[3]) if isinstance(r[3], str) else {other(b): w for b, w in r[3].items()}
    return q


def palette(path, extra_keys):
    pal = json.load(open(path, encoding='utf-8'))['colours']
    for key in extra_keys:
        h = int(pal[key].lstrip('#'), 16)
        rgb = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in (((h >> s) & 255) / 255 for s in (16, 8, 0))]
        m = bpy.data.materials.new('VC.' + key); m.diffuse_color = (*rgb, 1.0); m.use_nodes = True
        bsdf = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
        bsdf.inputs['Base Color'].default_value = (*rgb, 1.0); bsdf.inputs['Roughness'].default_value = 0.9


# ---- The rig in code: a pose (dict) -> each bone's frame in the game ------------------------------------------------
class Rig:
    def __init__(self, arm):
        self.arm = arm
        self.Mbl = {b.name: b.matrix_local.copy() for b in arm.data.bones}   # rest, Blender's armature space
        self.R = {n: CI @ M for n, M in self.Mbl.items()}                     # rest, game frame
        self.parent = {n: p for n, h, t, p, z in BONES}
        self.len = {n: (Vector(t) - Vector(h)).length for n, h, t, p, z in BONES}

    def child(self, G, par, ch, local=None):
        M = G[par] @ self.R[par].inverted() @ self.R[ch]
        return M @ rotl(local) if local else M

    def two_bone(self, A, Tgt, pole, l1, l2, zsign):
        d = Tgt - A; dist = max(abs(l1 - l2) + 1e-3, min(d.length, (l1 + l2) * 0.9995)); u = d.normalized()
        a = (l1 * l1 - l2 * l2 + dist * dist) / (2 * dist); h = math.sqrt(max(0.0, l1 * l1 - a * a))
        v = Vector(pole) - u * Vector(pole).dot(u)
        if v.length < 1e-6: v = Vector((0, 1, 0)) - u * u.y
        v.normalize()
        E = A + u * a + v * h; Tc = A + u * dist
        return frame(E - A, v * zsign, A), frame(Tc - E, v * zsign, E), Tc

    def solve(self, P):
        G = {}
        pos, ypr = P['hips']
        G['hips'] = T(pos) @ rotw(ypr) @ rot_only(self.R['hips'])
        G['spine'] = self.child(G, 'hips', 'spine', P['spine'])
        G['chest'] = self.child(G, 'spine', 'chest', P['chest'])
        G['neck'] = self.child(G, 'chest', 'neck', P['neck'])
        G['head'] = self.child(G, 'neck', 'head', P['head'])
        # the gun: in the chest's rest space (it moves with him) or the world's
        gpos, gypr = P['gun']
        gun = T(gpos) @ rotw(gypr)
        if P.get('gs', 'chest') == 'chest': gun = G['chest'] @ self.R['chest'].inverted() @ gun
        space = G['chest'] @ self.R['chest'].inverted()
        hand = {'R': gun @ GRIP_R, 'L': gun @ GRIP_L}
        w = P.get('handLw', 0.0)
        if w > 0:  # the left hand off the gun (reloading, falling): its own frame in the chest's space
            fpos, fypr = P['handL']
            free = space @ T(fpos) @ rotw(fypr) @ rot_only(self.R['hand.L'])
            hand['L'] = blend(hand['L'], free, w)
        for s, hw in (P.get('handW') or {}).items():  # a hand on a fixed point (the rider's grips, iteration 186): world frame
            if hw: hpos, hypr = hw; hand[s] = T(hpos) @ rotw(hypr) @ rot_only(self.R['hand.' + s])
        Xc, Yc, Zc = (rot_only(G['chest']) @ Vector(v) for v in ((1, 0, 0), (0, 1, 0), (0, 0, 1)))
        for s, sx in (('L', 1), ('R', -1)):
            ua, fa, hd = f'upperarm.{s}', f'forearm.{s}', f'hand.{s}'
            A = self.child(G, 'chest', ua).translation
            pole = P.get('elbow' + s) or (-Zc * 0.35 - Yc * 0.6 + Xc * sx * 0.6)
            G[ua], G[fa], wrist = self.two_bone(A, hand[s].translation, Vector(pole), self.len[ua], self.len[fa], -1)
            G[hd] = T(wrist) @ rot_only(hand[s])
        Xh, Zh = (rot_only(G['hips']) @ Vector(v) for v in ((1, 0, 0), (0, 0, 1)))
        for s, sx in (('L', 1), ('R', -1)):
            th, sh, ft = f'thigh.{s}', f'shin.{s}', f'foot.{s}'
            fpos, fyaw, fpitch = P['foot' + s]
            A = self.child(G, 'hips', th).translation
            pole = P.get('knee' + s) or (Zh + Xh * sx * P.get('kneeOut', 0.12))
            G[th], G[sh], ankle = self.two_bone(A, Vector(fpos), Vector(pole), self.len[th], self.len[sh], 1)
            G[ft] = T(ankle) @ rotw((fyaw, fpitch, 0)) @ rot_only(self.R[ft])
        return G, gun

    def basis(self, G):
        """Each bone's local transform (location, quaternion) from its frame: Blender's pose = C @ frame."""
        out = {}
        for n in ORDER:
            P = C @ G[n]; par = self.parent[n]
            if par is None: B = self.Mbl[n].inverted() @ P
            else: B = (self.Mbl[par].inverted() @ self.Mbl[n]).inverted() @ (C @ G[par]).inverted() @ P
            loc, q, _ = B.decompose(); out[n] = (loc, q)
        return out


def blend(A, B, w):
    la, qa, _ = A.decompose(); lb, qb, _ = B.decompose()
    M = qa.slerp(qb, w).to_matrix().to_4x4(); M.translation = la.lerp(lb, w); return M


# ---- The animations (contract names), as poses over normalised time t in [0, 1) ---------------------------------------
def lerp(a, b, w):
    if isinstance(a, (int, float)): return a + (b - a) * w
    if a is None or b is None: return a if w < 0.5 else b
    if isinstance(a, str): return a if w < 0.5 else b
    return type(a)(lerp(x, y, w) for x, y in zip(a, b)) if not isinstance(a, dict) else {k: lerp(a[k], b[k], w) for k in a}


def pose(base=None, **kw):
    P = dict(base or BASE); P.update(kw); return P


def keyed(keys):
    """Poses at times, eased in between (smoothstep)."""
    def f(t):
        for (t0, p0), (t1, p1) in zip(keys, keys[1:]):
            if t <= t1:
                u = 0 if t1 == t0 else (t - t0) / (t1 - t0); u = u * u * (3 - 2 * u)
                return lerp(p0, p1, u)
        return keys[-1][1]
    return f


def off(P, **d):
    """P with offsets added: hips_y, hips_z, gun (dx, dy, dz, dyaw, dpitch, droll), chest/spine/head (b, t, s)."""
    Q = dict(P)
    (x, y, z), r = Q['hips']; Q['hips'] = ((x + d.get('hx', 0), y + d.get('hy', 0), z + d.get('hz', 0)), tuple(a + b for a, b in zip(r, d.get('hr', (0, 0, 0)))))
    if 'gun' in d:
        g = d['gun']; (x, y, z), r = Q['gun']; Q['gun'] = ((x + g[0], y + g[1], z + g[2]), (r[0] + g[3], r[1] + g[4], r[2] + g[5]))
    for k in ('spine', 'chest', 'neck', 'head'):
        if k in d: Q[k] = tuple(a + b for a, b in zip(Q[k], d[k]))
    return Q


BASE = dict(  # standing at the low ready: the gun across the body, the muzzle down to his left front
    hips=((0, 0.945, 0), (-12, 3, 0)), spine=(3, 4, 0), chest=(2, 6, 0), neck=(0, 0, 0), head=(-6, 0, 0),
    gun=((-0.07, 1.12, 0.3), (38, 16, -18)), gs='chest',
    footL=((0.13, 0.1, 0.07), 10, 0), footR=((-0.12, 0.1, -0.06), -18, 0), handLw=0.0, handL=((0.2, 1.0, 0.1), (0, 0, 0)))
# iteration 170 (the director: "non allineano l'arma in modo corretto, la tengono bassa"): the rifle shouldered, the
# grip 8 cm higher and the gun pitched up 11 degrees against the chest's lean, so it lies level at the eye's height
AIM = pose(hips=((0, 0.935, 0), (-32, 3, 0)), spine=(3, 10, 0), chest=(7, 12, 0), neck=(6, 4, 0), head=(14, 6, -8),
           gun=((-0.075, 1.44, 0.29), (10, -11, 0)), footL=((0.13, 0.1, 0.16), -8, 0), footR=((-0.13, 0.1, -0.13), -48, 0))
CROUCH = pose(hips=((0, 0.6, -0.06), (-22, 22, 0)), spine=(6, 6, 0), chest=(6, 8, 0), neck=(-8, 2, 0), head=(-16, 4, -6),
              gun=((-0.075, 1.36, 0.31), (14, 0, 0)), footL=((0.15, 0.1, 0.26), -6, 0), footR=((-0.16, 0.1, -0.24), -32, 0))
# iteration 170: kneeling behind cover with a target, the rifle shouldered: the crouch's legs, the torso nearly upright and
# the gun level at the eye (the crouch holds it low across the body, 30 degrees down)
CROUCH_AIM = pose(CROUCH, hips=((0, 0.6, -0.06), (-24, 10, 0)), spine=(3, 4, 0), chest=(7, 8, 0), neck=(6, 4, 0), head=(14, 4, -8),
                  gun=((-0.075, 1.44, 0.29), (10, -13, 0)))
PRONE = pose(hips=((0, 0.16, -0.12), (0, 87, 0)), spine=(-10, 0, 0), chest=(-16, 2, 0), neck=(-24, 0, 0), head=(-30, 0, 0),
             gun=((-0.08, 0.3, 0.72), (0, -2, 0)), gs='world', elbowL=(0.6, -1, 0.1), elbowR=(-0.6, -1, 0.1),
             footL=((0.22, 0.17, -0.84), 18, 80), footR=((-0.2, 0.17, -0.86), -18, 80))


def walk_cycle(stride, beta, lift, h0, bob, base, gun_bob=0.012, lean=0.0, sway=4.0):
    """A walk or run in place: each foot on the ground for beta of the cycle, moving back the stride's part, then
    swinging forward lifted; the hips drop at each heel strike, the pelvis turns with the swinging leg."""
    L = stride * beta
    def foot(ph, x, yaw):
        if ph < beta:
            s = ph / beta; z = L / 2 - L * s
            pitch = -14 * max(0.0, 1 - s * 6) + 24 * max(0.0, (s - 0.75) / 0.25)
            y = 0.1 + 0.15 * math.sin(math.radians(max(0.0, pitch)))
        else:
            s = (ph - beta) / (1 - beta); z = -L / 2 + L * (1 - math.cos(math.pi * s)) / 2
            y = 0.1 + lift * math.sin(math.pi * s) + 0.03 * (1 - s); pitch = 30 * (1 - s) - 14 * s
        return ((x, y, z), yaw, pitch)
    def f(t):
        P = dict(base)
        c2 = math.cos(4 * math.pi * t); s1 = math.sin(2 * math.pi * t)
        P['hips'] = ((0, h0 - bob * c2, 0), (sway * s1, lean, -2.5 * s1))
        P['spine'] = (base['spine'][0], -sway * 0.5 * s1, base['spine'][2])
        P['chest'] = (base['chest'][0], base['chest'][1] - sway * 0.6 * s1, 1.5 * s1)
        P['footL'] = foot(t % 1.0, 0.11, 4); P['footR'] = foot((t + 0.5) % 1.0, -0.11, -4)
        (gx, gy, gz), gr = base['gun']; P['gun'] = ((gx, gy + gun_bob * c2, gz), gr)
        return P
    return f


WALK = pose(spine=(4, 2, 0), chest=(2, 4, 0), gun=((-0.07, 1.12, 0.3), (38, 18, -18)))
RUN = pose(spine=(6, 0, 0), chest=(6, 2, 0), neck=(-6, 0, 0), head=(-10, 0, 0), gun=((-0.03, 1.2, 0.25), (72, -38, -10)))
CWALK = pose(CROUCH, spine=(8, 4, 0), chest=(6, 8, 0), gun=((-0.075, 1.32, 0.31), (14, -6, 0)))


def crawl(t):
    P = dict(PRONE); s = math.sin(2 * math.pi * t); c = math.cos(2 * math.pi * t)
    P['hips'] = ((0.03 * s, 0.16, -0.12), (6 * s, 87, 7 * s))
    pull = lambda ph: max(0.0, math.sin(2 * math.pi * ph))
    for side, x, ph in (('L', 0.22, t), ('R', -0.2, t + 0.5)):
        k = pull(ph); P['foot' + side] = ((x + math.copysign(0.2, x) * k, 0.17 + 0.03 * k, -0.86 + 0.3 * k), math.copysign(18 + 30 * k, x), 80 - 10 * k)
    P['gun'] = ((-0.08, 0.3 + 0.02 * abs(c), 0.72 + 0.05 * c), (0, -2, 0))
    P['chest'] = (-16, 2 - 6 * s, 0)
    return P


def ready(P): return dict(P)


RELOAD_GUN = ((-0.05, 1.22, 0.24), (12, 22, -38))
MAG = (0.0, 1.1, 0.4)
RELOAD = keyed([
    (0.0, AIM),
    (0.12, pose(AIM, gun=RELOAD_GUN)),
    (0.24, pose(AIM, gun=RELOAD_GUN, handLw=1.0, handL=(MAG, (40, -100, 0)))),
    (0.42, pose(AIM, gun=RELOAD_GUN, handLw=1.0, handL=((0.14, 1.03, 0.14), (0, -15, 0)))),
    (0.6, pose(AIM, gun=RELOAD_GUN, handLw=1.0, handL=((0.04, 1.05, 0.38), (40, -100, 0)))),
    (0.68, pose(AIM, gun=RELOAD_GUN, handLw=1.0, handL=(MAG, (40, -100, 0)))),
    (0.76, pose(AIM, gun=((-0.05, 1.24, 0.25), (12, 18, -30)), handLw=1.0, handL=(MAG, (40, -100, 0)))),
    (0.9, pose(AIM, handLw=0.0, handL=(MAG, (40, -100, 0)))),
    (1.0, AIM)])

FIRE = keyed([(0.0, AIM), (0.15, off(AIM, gun=(0, 0.012, -0.04, 0, -7, 0), chest=(-3, 0, 0), head=(-2, 0, 0), hz=-0.01)), (1.0, AIM)])
HIT = keyed([(0.0, BASE), (0.22, off(BASE, hz=-0.07, hy=-0.03, hr=(6, -6, 4), spine=(-8, 0, 4), chest=(-12, -6, 6), head=(-18, 8, 10), gun=(0, 0.05, -0.04, 0, -25, 0))), (1.0, BASE)])
DEATH1 = keyed([
    (0.0, BASE),
    (0.18, off(BASE, hy=-0.12, hz=-0.06, chest=(-18, -5, 6), head=(-25, 10, 0), gun=(0.04, -0.05, 0, 0, 20, 0))),
    (0.5, pose(BASE, hips=((0, 0.5, -0.38), (8, -42, 6)), spine=(-10, 0, 0), chest=(-10, -6, 4), head=(-20, 10, 0),
               gun=((-0.3, 1.0, 0.1), (20, 60, -40)), handLw=1.0, handL=((0.42, 1.25, 0.1), (0, 0, 70)),
               footL=((0.15, 0.1, 0.12), 14, -10), footR=((-0.14, 0.1, 0.0), -20, -10))),
    (0.78, pose(BASE, hips=((0.02, 0.14, -0.72), (10, -86, 8)), spine=(-4, 0, 0), chest=(-6, -4, 6), neck=(10, 20, 0), head=(14, 30, 0),
                gun=((-0.45, 1.22, 0.0), (10, 90, 0)), handLw=1.0, handL=((0.55, 1.42, 0.05), (0, 0, 100)),
                footL=((0.2, 0.12, 0.2), 30, -70), footR=((-0.16, 0.12, 0.14), -40, -70))),
    (0.86, pose(BASE, hips=((0.02, 0.16, -0.72), (10, -84, 8)), spine=(-4, 0, 0), chest=(-6, -4, 6), neck=(10, 20, 0), head=(14, 30, 0),
                gun=((-0.45, 1.22, 0.0), (10, 90, 0)), handLw=1.0, handL=((0.55, 1.42, 0.05), (0, 0, 100)),
                footL=((0.2, 0.12, 0.2), 30, -70), footR=((-0.16, 0.12, 0.14), -40, -70))),
    (1.0, pose(BASE, hips=((0.02, 0.14, -0.72), (10, -86, 8)), spine=(-4, 0, 0), chest=(-6, -4, 6), neck=(10, 20, 0), head=(14, 30, 0),
               gun=((-0.45, 1.22, 0.0), (10, 90, 0)), handLw=1.0, handL=((0.55, 1.42, 0.05), (0, 0, 100)),
               footL=((0.2, 0.12, 0.2), 30, -70), footR=((-0.16, 0.12, 0.14), -40, -70)))])
D2_KNEEL = pose(BASE, hips=((0, 0.56, 0.06), (4, 18, -4)), spine=(10, 0, 0), chest=(12, 0, 4), neck=(10, 0, 0), head=(20, 0, 0),
                gun=((-0.12, 0.95, 0.3), (10, 60, -20)), footL=((0.13, 0.14, -0.38), 8, 82), footR=((-0.13, 0.14, -0.36), -8, 82))
D2_DOWN = pose(BASE, hips=((0.02, 0.15, 0.26), (8, 86, -6)), spine=(4, 4, 0), chest=(6, 6, 0), neck=(-10, 40, 0), head=(-20, 40, 0),
               gun=((-0.34, 1.08, 0.22), (10, -70, 20)), handLw=1.0, handL=((0.5, 1.5, -0.06), (0, 0, 95)),
               footL=((0.16, 0.16, -0.58), 20, 80), footR=((-0.14, 0.16, -0.6), -14, 80))
DEATH2 = keyed([(0.0, BASE), (0.12, off(BASE, hz=0.04, chest=(14, 0, 0), head=(12, 0, 0))), (0.42, D2_KNEEL), (0.8, D2_DOWN),
                (0.88, off(D2_DOWN, hy=0.02)), (1.0, D2_DOWN)])


def loop(f): return f


ANIMS = {  # name: (frames, loop, ground speed m/s, pose(t))
    'idle': (48, True, 0.0, lambda t: off(BASE, chest=(1.5 * math.sin(2 * math.pi * t), 0, 0), hy=-0.004 * math.sin(2 * math.pi * t))),
    'walk': (22, True, 1.15 * 24 / 22, walk_cycle(1.15, 0.6, 0.09, 0.895, 0.022, WALK)),
    'run': (16, True, 2.3 * 24 / 16, walk_cycle(2.3, 0.36, 0.2, 0.895, 0.04, RUN, gun_bob=0.02, lean=12, sway=7)),
    'crouch': (40, True, 0.0, lambda t: off(CROUCH, chest=(1.2 * math.sin(2 * math.pi * t), 0, 0))),
    # iteration 167: the stealthy gait moves at 2.8-4.3 m/s, so the crouched walk is a long-strided crouched jog (2 m a
    # cycle at 3 m/s) and the legs keep pace at 0.9-1.4 times its speed instead of sliding
    'crouch_walk': (16, True, 2.0 * 24 / 16, walk_cycle(2.0, 0.42, 0.14, 0.72, 0.03, CWALK, gun_bob=0.018, lean=22, sway=5)),
    'prone': (40, True, 0.0, lambda t: off(PRONE, chest=(1.0 * math.sin(2 * math.pi * t), 0, 0))),
    'crawl': (40, True, 0.5, crawl),
    'aim': (24, True, 0.0, lambda t: off(AIM, chest=(0.6 * math.sin(2 * math.pi * t), 0, 0))),
    'crouch_aim': (24, True, 0.0, lambda t: off(CROUCH_AIM, chest=(0.5 * math.sin(2 * math.pi * t), 0, 0))),
    'fire': (6, False, 0.0, FIRE),
    'reload': (60, False, 0.0, RELOAD),
    'hit': (12, False, 0.0, HIT),
    'death_1': (40, False, 0.0, DEATH1),
    'death_2': (44, False, 0.0, DEATH2),
}



def rider_anims(R):
    """The rider's animations (iteration 186, the director: a rider that fits the bike and throws the incendiary bottle
    with his LEFT hand). R is the spec's 'rider': the bike's seat, grips and pegs in the bike's frame (metres, y up,
    +z forward; the rider's model sits in that frame, so the game hangs him on the bike with no offset), and 'release',
    the share of the throw at which the bottle leaves the left hand. Every pose holds the hips on the seat, the hands
    on the grips (handW) and the feet on the pegs; the throw frees the left hand along its arc while the right stays
    on the throttle."""
    sx, sy, sz = R['seat']; gl, gr = Vector(R['grip_l']), Vector(R['grip_r']); pl, pr = R['peg_l'], R['peg_r']
    wrist = lambda g: (g.x - math.copysign(0.02, g.x), g.y + 0.02, g.z - 0.06)  # the wrist just behind the grip
    GRIPS = {'L': (wrist(gl), (0, -75, 0)), 'R': (wrist(gr), (0, -75, 0))}
    ankle = lambda p: ((p[0] - math.copysign(0.02, p[0]), p[1] + 0.09, p[2] - 0.06), math.copysign(6, p[0]), 0)
    RIDE = pose(BASE, hips=((sx, sy + 0.11, sz + 0.15), (0, 18, 0)), spine=(4, 0, 0), chest=(2, 0, 0), neck=(-10, 0, 0), head=(-10, 0, 0),
                handW=GRIPS, footL=ankle(pl), footR=ankle(pr), kneeL=(0.5, 0.1, 1.0), kneeR=(-0.5, 0.1, 1.0),
                elbowL=(0.9, -0.3, -0.3), elbowR=(-0.9, -0.3, -0.3))
    free = lambda pos, ypr: {'L': (pos, ypr), 'R': GRIPS['R']}
    rel = R.get('release', 0.45)
    THROW = keyed([
        (0.0, RIDE),
        (rel * 0.3, pose(RIDE, handW=free((0.1, 1.26, 0.1), (0, 10, 60)), chest=(6, 8, 0), head=(-12, 10, 0))),      # the bottle from the bandolier
        (rel * 0.72, pose(RIDE, handW=free((0.34, 1.78, -0.3), (0, 150, 0)), hips=((sx, sy + 0.12, sz + 0.06), (6, 14, 0)),
                          spine=(2, 10, 0), chest=(-2, 24, 0), neck=(-10, -12, 0), head=(-10, -14, 0), elbowL=(0.6, -0.6, -0.8))),  # wound up
        (rel, pose(RIDE, handW=free((0.24, 1.62, 0.55), (0, -40, 0)), hips=((sx, sy + 0.11, sz + 0.12), (-4, 28, 0)),
                   spine=(8, -6, 0), chest=(10, -18, 0), head=(-18, 6, 0), elbowL=(0.6, 0.4, -0.4))),                       # thrown: it leaves the hand
        (rel + 0.18, pose(RIDE, handW=free((0.14, 1.3, 0.55), (0, -80, 0)), chest=(8, -10, 0))),                               # following through
        (0.86, RIDE), (1.0, RIDE)])
    HITR = keyed([(0.0, RIDE), (0.22, off(RIDE, hz=-0.06, hy=0.02, hr=(6, -10, 4), spine=(-8, 0, 4), chest=(-12, -6, 6), head=(-18, 8, 10))), (1.0, RIDE)])
    sw = lambda pos, ypr: {'L': (pos, ypr), 'R': ((-pos[0],) + tuple(pos[1:]), ypr)}
    FALL = keyed([
        (0.0, RIDE),
        (0.18, pose(RIDE, hips=((sx + 0.05, sy + 0.25, sz - 0.15), (12, -10, 18)), spine=(-14, 0, 6), chest=(-16, 6, 8), head=(-24, 10, 0),
                    handW=sw((0.4, 1.7, 0.1), (0, 160, 0)))),
        (0.5, pose(RIDE, hips=((sx + 0.5, 0.75, sz - 0.9), (30, -50, 50)), spine=(-10, 0, 8), chest=(-10, 6, 8), head=(-20, 14, 0),
                   handW=sw((0.9, 1.0, -0.6), (0, 120, 60)), footL=((0.5, 1.0, sz - 0.2), 20, 40), footR=((0.1, 0.9, sz - 0.1), -10, 40))),
        (0.8, pose(RIDE, hips=((sx + 0.9, 0.16, sz - 1.5), (40, -86, 10)), spine=(-4, 0, 0), chest=(-6, -4, 6), neck=(10, 20, 0), head=(14, 30, 0),
                   handW=sw((1.5, 0.12, -1.3), (0, 90, 90)), footL=((1.1, 0.12, sz - 0.6), 30, -70), footR=((0.7, 0.12, sz - 0.7), -40, -70))),
        (1.0, pose(RIDE, hips=((sx + 0.9, 0.14, sz - 1.5), (40, -86, 10)), spine=(-4, 0, 0), chest=(-6, -4, 6), neck=(10, 20, 0), head=(14, 30, 0),
                   handW=sw((1.5, 0.12, -1.3), (0, 90, 90)), footL=((1.1, 0.12, sz - 0.6), 30, -70), footR=((0.7, 0.12, sz - 0.7), -40, -70)))])
    ride = lambda t: off(RIDE, chest=(1.5 * math.sin(2 * math.pi * t), 0, 0), hy=0.008 * math.sin(4 * math.pi * t))
    return RIDE, {  # 'idle' is the ride too: whatever asks a soldier's idle gets him seated
        'ride': (24, True, 0.0, ride), 'idle': (24, True, 0.0, ride),
        'throw_l': (30, False, 0.0, THROW), 'hit': (12, False, 0.0, HITR), 'death_1': (40, False, 0.0, FALL)}


# ---- Build ----------------------------------------------------------------------------------------------------------
def lod_parts(parts, level):
    """The parts for LOD level 1 (about a third of the triangles) or 2 (about a tenth): a part whose 'lod' is at or
    below the level is left out (the small kit first); a loft keeps fewer rings (level 1: every other one where it has
    six or more; level 2: the ends, and the middle where it has five or more) and fewer sides (level 1: 5 for 8 or
    more, else 4; level 2: 4); 'cap2' closes a loft's end at level 2, where what it ran into is gone."""
    out = []
    for p in parts:
        if p.get('lod', 9) <= level: continue
        if p['kind'] != 'loft': out.append(p); continue
        q = json.loads(json.dumps(p)); R = q['rings']; mats = q.get('mats') or [q['mat']] * (len(R) - 1)
        if level == 1: keep = sorted({0, len(R) - 1, *range(0, len(R), 2)}) if len(R) >= 6 else list(range(len(R)))
        else: keep = sorted({0, len(R) // 2, len(R) - 1}) if len(R) >= 5 else [0, len(R) - 1]
        q['rings'] = [R[i] for i in keep]; q['mats'] = [mats[i] for i in keep[:-1]]
        n = q.get('n', 8)
        q['n'] = (5 if n >= 8 else 4) if level == 1 else 4
        if level == 2 and p.get('cap2'): q['caps'] = [q['caps'][0], True]
        out.append(q)
    return out


def make_body(sc, arm, name, parts, keys, gun_rest, mesh_name):
    """One skinned mesh of the parts: each vertex in its bones' groups by the part's weights (a rigid part: one bone,
    whole; a loft: blended across its joints); the gun's parts go from the grip into the right hand. Returns the object,
    its triangles and the gun's vertex indices."""
    bm = bmesh.new(); vw = []; gun_v = []; mat_index = {k: i for i, k in enumerate(keys)}
    for p in parts:
        V, F, Wt, Mt = part_geo(p)
        if p.get('bone') == 'gun': V = [gun_rest @ v for v in V]; Wt = [{'hand.R': 1.0}] * len(V)
        vs = [bm.verts.new(g2b(v)) for v in V]
        fs = [bm.faces.new([vs[i] for i in f]) for f in F]
        for f, m in zip(fs, Mt): f.material_index = mat_index[m]
        bmesh.ops.recalc_face_normals(bm, faces=fs)
        vw.extend(Wt)
        if p.get('bone') == 'gun': gun_v.extend(range(len(vw) - len(V), len(vw)))
    me = bpy.data.meshes.new(mesh_name); bm.to_mesh(me); bm.free()
    for k in keys: me.materials.append(bpy.data.materials['VC.' + k])
    body = bpy.data.objects.new(name, me); sc.collection.objects.link(body); body.parent = arm
    vg = {}
    for i, w in enumerate(vw):
        tot = sum(w.values())
        for b, x in w.items():
            if b not in vg: vg[b] = body.vertex_groups.new(name=b)
            vg[b].add([i], x / tot, 'REPLACE')
    body.modifiers.new('rig', 'ARMATURE').object = arm
    return body, sum(len(p.vertices) - 2 for p in me.polygons), gun_v


def build(spec_path):
    spec = json.load(open(spec_path, encoding='utf-8')); sid = spec['id']
    global GRIP_L, MUZZLE  # where this soldier's weapon is held by the left hand, and its muzzle (soldier_kit.py WEAPONS)
    GRIP_L = frame_xy((-0.45, 0.25, 0.85), (0, -1, 0), tuple(spec.get('grip_l', (0.035, -0.035, 0.2))))
    MUZZLE = tuple(spec.get('muzzle', (0, 0.07, 0.72)))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene; sc.render.fps = FPS
    parts = []
    for p in spec['parts']:
        parts.append(p)
        if p.get('mirror'): parts.append(mirrored(p))
    keys = sorted({m for p in parts for m in [p['mat']] + (p.get('mats') or [])})
    palette(os.path.join(os.path.dirname(spec_path), 'palette.json'), keys)

    # the skeleton
    ad = bpy.data.armatures.new('RIG'); arm = bpy.data.objects.new('SOLDIER', ad); sc.collection.objects.link(arm)
    bpy.context.view_layer.objects.active = arm; bpy.ops.object.mode_set(mode='EDIT')
    for n, h, t, par, z in BONES:
        eb = ad.edit_bones.new(n); eb.head = g2b(h); eb.tail = g2b(t); eb.align_roll(g2b(z))
        if par: eb.parent = ad.edit_bones[par]
        eb.use_connect = False
    bpy.ops.object.mode_set(mode='OBJECT')
    rig = Rig(arm)

    # the body, and its LODs (BODY_LOD1, BODY_LOD2: the same parts simplified, lod_parts) on the same skeleton
    gun_rest = rig.R['hand.R'] @ GRIP_R.inverted()
    body, tris, gun_v = make_body(sc, arm, 'BODY', parts, keys, gun_rest, sid)
    lods = [tris]
    for level in (1, 2):
        _, t, _ = make_body(sc, arm, f'BODY_LOD{level}', lod_parts(parts, level), keys, gun_rest, f'{sid}_lod{level}')
        lods.append(t)
    # FX.muzzle: the muzzle's point, on the right hand's bone (the game puts the flash and the tracer there)
    fx = bpy.data.objects.new('FX.muzzle', None); sc.collection.objects.link(fx); fx.empty_display_size = 0.05
    fx.parent = arm; fx.parent_type = 'BONE'; fx.parent_bone = 'hand.R'
    bpy.context.view_layer.update(); fx.matrix_world = C @ gun_rest @ T(MUZZLE)

    # the animations: one action each, every frame keyed from the rig, pushed to an NLA track of the same name
    arm.animation_data_create()
    for pb in arm.pose.bones: pb.rotation_mode = 'QUATERNION'
    info = {}
    rider_pose, anims = rider_anims(spec['rider']) if spec.get('rider') else (None, ANIMS)
    for name, (frames, looped, speed, fn) in anims.items():
        act = bpy.data.actions.new(name); arm.animation_data.action = act
        prev = {}
        n_keys = frames + 1 if looped else frames
        for f in range(n_keys):
            t = (f / frames) if looped else (f / max(1, frames - 1))
            G, _ = rig.solve(fn(t % 1.0 if looped and f < frames else (0.0 if looped else t)))
            B = rig.basis(G)
            for bn, (loc, q) in B.items():
                if bn in prev and prev[bn].dot(q) < 0: q.negate()
                prev[bn] = q
                pb = arm.pose.bones[bn]; pb.location = loc; pb.rotation_quaternion = q
                pb.keyframe_insert('location', frame=f + 1, group=bn); pb.keyframe_insert('rotation_quaternion', frame=f + 1, group=bn)
        tr = arm.animation_data.nla_tracks.new(); tr.name = name
        st = tr.strips.new(name, 1, act); st.name = name
        arm.animation_data.action = None
        info[name] = {'loop': looped, 'speed': round(speed, 3), 'frames': frames, 'fps': FPS, 'hips_yaw': round(fn(0.0)['hips'][1][0], 2), 'hips_pitch': round(sum(fn(k / 8)['hips'][1][1] for k in range(8)) / 8, 2)}  # the game turns the torso by the difference when it plays one clip's legs under another's torso
        if name == 'throw_l': info[name]['release'] = spec['rider'].get('release', 0.45)  # the bottle leaves the left hand here
    for pb in arm.pose.bones: pb.location = (0, 0, 0); pb.rotation_quaternion = (1, 0, 0, 0)
    arm['anims'] = json.dumps(info); arm['height'] = spec.get('height', 1.8); arm['budget'] = spec['budget']; arm['tris'] = tris; arm['lods'] = json.dumps(lods)

    os.makedirs(OUT, exist_ok=True); os.makedirs(os.path.join(GAME, 'assets', 'models'), exist_ok=True)
    glb = os.path.join(GAME, 'assets', 'models', sid + '.glb')
    bpy.ops.export_scene.gltf(filepath=glb, export_format='GLB', export_apply=False, export_extras=True, export_yup=True,
                              export_cameras=False, export_lights=False, export_skins=True, export_animations=True,
                              export_animation_mode='NLA_TRACKS', export_force_sampling=True)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, sid + '.blend'))
    sheet(sid, arm, info)
    if spec.get('concept_views'): silhouettes(sid, arm, body, rig, gun_v, spec.get('stance', {}), rider_pose)
    rep = {'id': sid, 'tris': tris, 'lods': lods, 'anims': info, 'warnings': [], 'spec': os.path.relpath(spec_path, ROOT).replace('\\', '/')}
    json.dump(rep, open(os.path.join(OUT, sid + '.report.json'), 'w'), indent=1)
    print('BUILD', json.dumps(rep))


def sheet(sid, arm, info):
    """The preview (idle, three quarters from the front left) and a frame sheet: 4 frames of every animation, each a
    small render in out/<id>.frames/<anim>_<k>.png (board.py and the eye put them together)."""
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'MATERIAL'; sc.display.shading.show_shadows = False
    sc.world = bpy.data.worlds.new('w'); sc.world.color = (0.75, 0.75, 0.72)
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    cam.data.lens = 50
    gnd = bpy.data.meshes.new('gnd'); bmg = bmesh.new(); bmesh.ops.create_grid(bmg, x_segments=1, y_segments=1, size=1.6); bmg.to_mesh(gnd); bmg.free()
    g = bpy.data.objects.new('gnd', gnd); sc.collection.objects.link(g)
    gm = bpy.data.materials.new('gnd'); gm.diffuse_color = (0.42, 0.38, 0.3, 1); gnd.materials.append(gm)
    def shoot(path, d=4.2, h=0.9, look=0.8, res=(960, 540)):
        sc.render.resolution_x, sc.render.resolution_y = res
        cam.location = C.to_3x3() @ Vector((d * 0.62, h + d * 0.18, d * 0.78))
        tgt = C.to_3x3() @ Vector((0, look, 0)); cam.rotation_euler = (tgt - cam.location).to_track_quat('-Z', 'Y').to_euler()
        sc.render.filepath = path; bpy.ops.render.render(write_still=True)
    def play(name, frame):
        arm.animation_data.action = bpy.data.actions[name]
        sl = bpy.data.actions[name].slots
        if len(sl): arm.animation_data.action_slot = sl[0]
        sc.frame_set(frame)
    meshes = [o for o in sc.objects if o.type == 'MESH' and o.name.startswith('BODY')]
    def only(name):
        for o in meshes: o.hide_render = o.name != name
    play('idle', 1)
    for o in meshes:  # each LOD alone, closer: <id>_lod1.png, <id>_lod2.png (BODY is the preview itself)
        if o.name != 'BODY': only(o.name); shoot(os.path.join(OUT, f"{sid}_{o.name[5:].lower()}.png"), d=3.6, h=0.6, look=0.9, res=(480, 540))
    only('BODY'); shoot(os.path.join(OUT, sid + '_lod0.png'), d=3.6, h=0.6, look=0.9, res=(480, 540))
    shoot(os.path.join(OUT, sid + '.png'), d=6.0, h=0.2, look=0.9)
    fd =os.path.join(OUT, sid + '.frames'); os.makedirs(fd, exist_ok=True)
    for name, I in info.items():
        n = I['frames']
        for k in range(4):
            play(name, 1 + round(k * (n - 1) / 3)); shoot(os.path.join(fd, f'{name}_{k}.png'), d=4.6, h=0.9, look=0.7, res=(300, 340))
    arm.animation_data.action = None


def silhouettes(sid, arm, body, rig, gun_v, stance, rider_pose=None):
    """The model's silhouettes for concept_measure.py --compare: the concept's stance (the arms out as in its A pose,
    the feet apart), the gun left out, orthographic and flat white on black, in the comparison frame (x -0.7 to 0.7 m,
    y 0 to 1.9 m, 200 px per metre): from the front (+z), his right side (-x) and the back (-z). stance: the spec's
    angles of the concept's pose, in degrees (arm: the upper arm out, elbow: the forearm further out, leg, foot), the
    rifleman's when absent."""
    st = dict(arm=18, elbow=12, leg=5, foot=-5); st.update(stance or {})
    sc = bpy.context.scene
    G = dict(rig.R)
    def swing(chain, axis, deg):
        P = G[chain[0]].translation.copy()
        Rm = T(P) @ Matrix.Rotation(math.radians(deg), 4, axis) @ T(-P)
        for b in chain: G[b] = Rm @ G[b]
    for s, sx in (('L', 1), ('R', -1)):                          # the concept's A pose, the elbows a little bent
        swing([f'upperarm.{s}', f'forearm.{s}', f'hand.{s}'], 'Z', st['arm'] * sx)
        swing([f'forearm.{s}', f'hand.{s}'], 'Z', st['elbow'] * sx)
        swing([f'thigh.{s}', f'shin.{s}', f'foot.{s}'], 'Z', st['leg'] * sx)
        swing([f'foot.{s}'], 'Z', st['foot'] * sx)
    if rider_pose: G, _ = rig.solve(rider_pose)  # the rider is drawn seated, as he rides: compared in that pose
    arm.animation_data.action = None
    for tr in arm.animation_data.nla_tracks: tr.mute = True       # the clips would pose him over the stance
    for bn, (loc, q) in rig.basis(G).items():
        pb = arm.pose.bones[bn]; pb.location = loc; pb.rotation_quaternion = q
    me = body.data.copy(); bm = bmesh.new(); bm.from_mesh(me); bm.verts.ensure_lookup_table()
    bmesh.ops.delete(bm, geom=[bm.verts[i] for i in gun_v], context='VERTS'); bm.to_mesh(me); bm.free()
    sil = body.copy(); sil.data = me; sc.collection.objects.link(sil)
    for o in sc.objects:
        if o.type == 'MESH': o.hide_render = o is not sil
    sc.render.engine = 'BLENDER_WORKBENCH'; sc.display.shading.light = 'FLAT'
    sc.display.shading.color_type = 'SINGLE'; sc.display.shading.single_color = (1, 1, 1)
    sc.view_settings.view_transform = 'Standard'; sc.world.color = (0, 0, 0)
    sc.render.resolution_x, sc.render.resolution_y = 280, 380; sc.render.resolution_percentage = 100
    cam = sc.camera; cam.data.type = 'ORTHO'; cam.data.ortho_scale = 1.9
    d = os.path.join(OUT, 'concept'); os.makedirs(d, exist_ok=True)
    for view, at in (('front', (0, 0.95, 6)), ('side', (-6, 0.95, 0)), ('back', (0, 0.95, -6))):
        cam.location = g2b(at); tgt = g2b((0, 0.95, 0))
        cam.rotation_euler = (tgt - cam.location).to_track_quat('-Z', 'Y').to_euler()
        sc.render.filepath = os.path.join(d, f'{sid}_{view}_model.png'); bpy.ops.render.render(write_still=True)
    # the same views in the flat colours, twice the size, and three quarters from the front left: for the eye, beside
    # the concept (concept_measure.py --compare puts them together)
    sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'MATERIAL'; sc.world.color = (0.8, 0.8, 0.78)
    sc.view_settings.view_transform = 'Standard'
    sc.render.resolution_x, sc.render.resolution_y = 560, 760
    for view, at in (('front', (0, 0.95, 6)), ('side', (-6, 0.95, 0)), ('back', (0, 0.95, -6)), ('threeq', (4.2, 2.2, 4.2))):
        cam.location = g2b(at); tgt = g2b((0, 0.95, 0))
        cam.rotation_euler = (tgt - cam.location).to_track_quat('-Z', 'Y').to_euler()
        sc.render.filepath = os.path.join(d, f'{sid}_{view}_look.png'); bpy.ops.render.render(write_still=True)
    for pb in arm.pose.bones: pb.location = (0, 0, 0); pb.rotation_quaternion = (1, 0, 0, 0)
    bpy.data.objects.remove(sil)
    for o in sc.objects: o.hide_render = False
    for tr in arm.animation_data.nla_tracks: tr.mute = False


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for p in argv: build(os.path.abspath(p))
