"""The Desert Rats' powered armour by hand (2026-12-23), over the director's Meshy model of it (references/meshy/arrivi/
SoldatoPotenziato.glb, scaled to 2.7 m: 1.70 m wide, 1.10 m deep; design/pipeline-modelli.md 6.1) and its sheet
(references/concepts/ratti_armatura/): a heavy open walk-in machine with its pilot standing inside. Metres of the real
machine, feet on the ground, front -y; every number is read off the calco's measured views. Where Meshy closed or fused
something the sheet rules: the cage is open between its bars, the pilot apart from it, the pistons free behind the
shins, the two grippers open and empty.

Everything is steel, so nothing bends: each piece is held by one bone, named in the piece (R_<bone>[.L|.R].<piece>,
soldato.py piece_weights); the pilot is strapped in and moves with the machine (chest and hips), only the belt between
them gives. The bars are 8.5 cm thick, two blocks of the filter's at 35 m.

    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_armatura.py -- export
writes tools/asset-pipeline/modelli/mano/ratti_armatura.glb; soldato.py binds it (ricette/ratti_armatura.toml: the
skeleton's joints moved to the machine's, `giunti`)."""
import os, sys, math

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import bmesh
import soldati as SD                                               # noqa: E402
import uomini as U                                                 # noqa: E402
from soldati import EX, EY, EZ, new_obj, clear                     # noqa: E402

U.use('fazioni')
ROSA, GRIGIO, CATRAME, ACCIAIO, STELO, PELLE = 'frosa', 'fgrigio', 'fcatrame', 'gunmetal', 'fcerchio', 'skin'
K8 = 1 / math.cos(math.pi / 8)

# the machine's joints on the calco (metres, the left side; the A-pose it is drawn in): ricette/ratti_armatura.toml `giunti`
SPALLA, GOMITO, POLSO = np.array([0.405, 0.02, 2.07]), np.array([0.565, 0.03, 1.70]), np.array([0.715, -0.14, 1.235])


def solid(name, rings, keys, lo=None, hi=None):
    """uomini.skin with the two caps' own keys (None: no cap)."""
    n = len(rings[0]); mats = []
    at = keys if callable(keys) else (lambda r, k: keys if isinstance(keys, str) else keys[k])
    o, me = new_obj(name); bm = bmesh.new()
    R = [[bm.verts.new(tuple(p)) for p in r] for r in rings]

    def face(vs, key):
        if key not in mats:
            mats.append(key)
        bm.faces.new(vs).material_index = mats.index(key)
    for i, (a, b) in enumerate(zip(R, R[1:])):
        for k in range(n):
            face([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]], at(i, k))
    if lo:
        face(list(reversed(R[0])), lo)
    if hi:
        face(R[-1], hi)
    return U.finish(o, me, bm, mats)


def side(prof, x0, x1, s=1):
    """A side profile [(y, z)] as the two rings of a prism between x0 and x1 (s: -1 the right side)."""
    return [[(s * x, y, z) for y, z in prof] for x in (x0, x1)]


def slab(name, prof, x0, x1, key, s=1, lo=True, hi=True):
    return solid(name, side(prof, x0, x1, s), key, key if lo else None, key if hi else None)


def disc(name, c, ax, r, h0, h1, key, face=None, n=8, bevel=0.0):
    """A motor joint: an n-sided drum of radius r along `ax` from h0 to h1, its outer face `face`, its rim bevelled."""
    ax = np.array(ax, float); ax /= np.linalg.norm(ax)
    u = np.cross(ax, EZ if abs(ax[2]) < 0.9 else EY); u /= np.linalg.norm(u); v = np.cross(ax, u)
    k = 1 / math.cos(math.pi / n)

    def rg(h, q):
        return [np.array(c, float) + ax * h + (u * math.cos(2 * math.pi * (i + .5) / n) + v * math.sin(2 * math.pi * (i + .5) / n)) * q * k for i in range(n)]
    rings = [rg(h0, r), rg(h1, r)] if not bevel else [rg(h0, r), rg(h1 - bevel, r), rg(h1, r - bevel)]
    return solid(name, rings, key, key, face or key)


def bar(name, pts, w, key=ACCIAIO, t=None, caps=(True, True), nrm=EX):
    """A square bar of width w along a polyline lying in the plane square to `nrm`, its corners mitred."""
    t = t or w; P = [np.array(p, float) for p in pts]; rings = []
    for i, p in enumerate(P):
        d0 = P[i] - P[i - 1] if i else P[1] - P[0]
        d1 = P[i + 1] - P[i] if i < len(P) - 1 else d0
        d0 = d0 / np.linalg.norm(d0); d1 = d1 / np.linalg.norm(d1)
        d = d0 + d1; d /= np.linalg.norm(d)
        m = np.cross(nrm, d); m /= np.linalg.norm(m); q = w / 2 / max(0.5, float(d @ d0))
        n = np.array(nrm, float) * t / 2
        rings.append([p + m * q + n, p + m * q - n, p - m * q - n, p - m * q + n])
    return solid(name, rings, key, key if caps[0] else None, key if caps[1] else None)


# ---- the cage, the frame and the pack, on the chest -----------------------------------------------------------------
def cage():
    W, X = 0.085, 0.218
    for s, sd in ((1, 'L'), (-1, 'R')):
        x = s * X
        # the hoop: up from the waist bar, over the head, down behind it to the pack
        bar('R_chest.hoop' + sd, [(x, -0.475, 1.685), (x, -0.515, 2.10), (x, -0.325, 2.60), (x, -0.255, 2.657), (x, 0.085, 2.657),
                                  (x, 0.185, 2.33)], W, caps=(True, False))
        bar('R_chest.strut' + sd, [(x, -0.50, 2.10), (x, -0.13, 2.285), (x, 0.20, 2.31)], 0.075, caps=(False, False))
        bar('R_chest.rail' + sd, [(s * 0.225, -0.46, 1.68), (s * 0.30, -0.02, 1.70)], 0.075, t=0.075, nrm=EX)
        # the side plates over the pilot's waist
        solid('R_chest.flap' + sd, [[(s * 0.275, -0.10, 1.70), (s * 0.355, -0.08, 1.69), (s * 0.355, 0.12, 1.69), (s * 0.275, 0.17, 1.70)],
                                    [(s * 0.275, -0.07, 1.55), (s * 0.325, -0.06, 1.53), (s * 0.325, 0.10, 1.53), (s * 0.275, 0.13, 1.55)]], GRIGIO, GRIGIO, GRIGIO)
    a, b = -X + W / 2 - 0.01, X - W / 2 + 0.01
    for n, y, z, w in (('front', -0.515, 2.10, 0.075), ('waist', -0.475, 1.685, 0.085), ('brow', -0.29, 2.64, 0.075), ('back', 0.095, 2.645, 0.075)):
        bar('R_chest.bar_' + n, [(a, y, z), (b, y, z)], w, nrm=EY, caps=(False, False))


def frame():
    # the steel spine between the pilot's back and the pack, and the big drums the arms hang from
    slab('R_chest.spine', [(0.12, 1.66), (0.27, 1.70), (0.27, 2.33), (0.10, 2.31), (0.10, 2.16)], -0.285, 0.285, ACCIAIO)
    for s, sd in ((1, 'L'), (-1, 'R')):
        disc('R_chest.drum' + sd, (0, 0.02, 2.06), (s, 0, 0), 0.215, 0.235, 0.335, ACCIAIO, bevel=0.03)
        slab('R_chest.arm_root' + sd, [(-0.09, 1.955), (0.14, 1.955), (0.14, 2.165), (-0.09, 2.165)], 0.325, 0.36, ACCIAIO, s, lo=False)


def pack():
    """The square power pack: a pink lid over its top and shoulders, one big tar crescent on its back."""
    def rg(z, x, y0, y1, c):
        return [(-x, y0, z), (-x, y1 - c, z), (-x + c, y1, z), (x - c, y1, z), (x, y1 - c, z), (x, y0, z)]
    rows = [rg(1.62, 0.235, 0.24, 0.47, 0.03), rg(1.70, 0.288, 0.23, 0.53, 0.045), rg(2.15, 0.288, 0.255, 0.545, 0.045),
            rg(2.29, 0.288, 0.26, 0.545, 0.045), rg(2.37, 0.25, 0.27, 0.46, 0.03)]
    solid('R_chest.pack', rows, lambda r, k: ROSA if (r >= 2 and k in (1, 2, 3)) or (r == 3 and k in (1, 2, 3)) else GRIGIO, GRIGIO, ROSA)
    # the crescent: the outer arc and the inner one, open toward the pack's right
    cz, cx, r0 = 1.915, 0.01, 0.158
    out = [(cx + r0 * math.cos(a), cz + r0 * math.sin(a)) for a in np.linspace(math.radians(-135), math.radians(135), 10)]
    inn = [(cx - 0.065 + 0.121 * math.cos(a), cz + 0.121 * math.sin(a)) for a in np.linspace(math.radians(96), math.radians(-96), 7)]
    P = out + inn
    solid('R_chest.moon', [[(x, 0.535, z) for x, z in P], [(x, 0.562, z) for x, z in P]], CATRAME, None, CATRAME)
    for s, sd in ((1, 'L'), (-1, 'R')):
        for m, (y0, y1, z0, z1) in enumerate(((0.31, 0.455, 1.715, 1.915), (0.31, 0.455, 2.0, 2.10))):
            slab('R_chest.vent%d%s' % (m, sd), [(y0, z0), (y1, z0), (y1, z1), (y0, z1)], 0.28, 0.30, ACCIAIO, s, lo=False)


# ---- the pilot --------------------------------------------------------------------------------------------------------
def pilot():
    ov = lambda z, x, y0, y1, n=10: U.oval(z, x, (y1 - y0) / 2, (y0 + y1) / 2, n)
    solid('R_chest.suit', [ov(1.545, 0.262, -0.31, 0.17), ov(1.66, 0.268, -0.305, 0.19), ov(1.90, 0.262, -0.315, 0.19), ov(2.04, 0.24, -0.265, 0.17),
                           ov(2.145, 0.135, -0.205, 0.10)], GRIGIO, None, GRIGIO)
    solid('R_chest.collar', [ov(2.11, 0.125, -0.21, 0.08, 8), ov(2.26, 0.108, -0.215, 0.07, 8)], CATRAME)
    # the belt gives between the chest and the hips
    solid('SUIT', [ov(1.47, 0.245, -0.285, 0.16), ov(1.56, 0.25, -0.295, 0.165)], CATRAME)
    solid('R_hips.seat', [ov(1.505, 0.25, -0.29, 0.165), ov(1.35, 0.262, -0.28, 0.185), ov(1.22, 0.235, -0.255, 0.15), ov(1.13, 0.10, -0.15, 0.06)],
          GRIGIO, None, GRIGIO)
    # the helmet: a smooth pink dome open on the face, a tar rim round it; a plain face
    n = 12
    rows = [(2.275, 0.125, 0.125), (2.36, 0.163, 0.175), (2.45, 0.168, 0.19), (2.54, 0.125, 0.155), (2.592, 0.05, 0.07)]
    R = [U.oval(z, rx, ry, -0.115, n) for z, rx, ry in rows]
    solid('R_chest.helmet', R, lambda r, k: CATRAME if r <= 1 and k in (7, 8, 9) else ROSA, CATRAME, ROSA)
    solid('R_chest.face', [[(-0.062, -0.265, 2.225), (0.062, -0.265, 2.225), (0.075, -0.19, 2.235), (-0.075, -0.19, 2.235)],
                           [(-0.098, -0.30, 2.31), (0.098, -0.30, 2.31), (0.115, -0.20, 2.31), (-0.115, -0.20, 2.31)],
                           [(-0.10, -0.305, 2.415), (0.10, -0.305, 2.415), (0.115, -0.20, 2.42), (-0.115, -0.20, 2.42)]], PELLE, PELLE, PELLE)
    solid('R_chest.brow', [[(-0.125, -0.325, 2.405), (0.125, -0.325, 2.405), (0.16, -0.17, 2.41), (-0.16, -0.17, 2.41)],
                           [(-0.115, -0.31, 2.455), (0.115, -0.31, 2.455), (0.155, -0.17, 2.455), (-0.155, -0.17, 2.455)]], CATRAME, CATRAME, CATRAME)
    for sg, sd in ((1, 'L'), (-1, 'R')):                           # the rim down the cheeks to the chin
        solid('R_chest.rim' + sd, [[(sg * x, y, 2.215) for x, y in ((0.055, -0.245), (0.10, -0.225), (0.105, -0.16), (0.06, -0.17))],
                                   [(sg * x, y, 2.30) for x, y in ((0.094, -0.265), (0.138, -0.24), (0.15, -0.16), (0.10, -0.17))],
                                   [(sg * x, y, 2.42) for x, y in ((0.096, -0.27), (0.143, -0.245), (0.155, -0.16), (0.10, -0.17))]], CATRAME, CATRAME)
    solid('R_chest.chin', [[(-0.065, -0.29, 2.20), (0.065, -0.29, 2.20), (0.07, -0.18, 2.20), (-0.07, -0.18, 2.20)],
                           [(-0.068, -0.295, 2.235), (0.068, -0.295, 2.235), (0.07, -0.18, 2.235), (-0.07, -0.18, 2.235)]], CATRAME, CATRAME, CATRAME)


# ---- the legs -----------------------------------------------------------------------------------------------------------
def leg(s, sd):
    P = lambda x, y, z: (s * x, y, z)
    B = lambda bone, n: 'R_%s.%s.%s' % (bone, sd, n)
    disc(B('thigh', 'hip'), (0, -0.06, 1.315), (s, 0, 0), 0.135, 0.25, 0.385, ACCIAIO, bevel=0.03)

    # the thigh: a plate in front, wrapped round both sides, dark steel behind; its top cut down toward the crotch
    def rg(xi, xo, yf, yb, zi, zo, c=0.035, m=-0.05):
        z = lambda x: zi + (zo - zi) * (x - xi) / (xo - xi)
        return [P(x, y, z(x)) for x, y in ((xi - 0.004, m), (xi, yf + c), (xi + c, yf), (xo - c, yf), (xo, yf + c), (xo + 0.004, m), (xo, yb), (xi, yb))]
    solid(B('thigh', 'box'), [rg(0.045, 0.372, -0.255, 0.125, 1.13, 1.27), rg(0.095, 0.385, -0.27, 0.085, 0.945, 0.93), rg(0.125, 0.36, -0.22, 0.02, 0.86, 0.855, 0.02)],
          lambda r, k: GRIGIO if k <= 4 else ACCIAIO, ACCIAIO, ACCIAIO)

    # the knee's drum, its light hub outside, the plate before it
    disc(B('shin', 'knee'), (0, -0.11, 0.775), (s, 0, 0), 0.108, 0.065, 0.425, ACCIAIO)
    disc(B('shin', 'hub'), (0, -0.11, 0.775), (s, 0, 0), 0.06, 0.42, 0.44, GRIGIO, n=6)
    slab(B('shin', 'cap'), [(-0.295, 0.865), (-0.345, 0.745), (-0.27, 0.60), (-0.20, 0.71)], 0.13, 0.35, GRIGIO, s)

    # the shin: two side plates and the front one round a dark well, the piston standing free behind it
    def sh(xi, xo, yf, yb, z, c=0.03, w=0.05):
        return [P(x, y, z) for x, y in ((xi, yb), (xi, yf + c), (xi + c, yf), (xo - c, yf), (xo, yf + c), (xo, yb), (xo - w, yb), (xo - w - 0.01, yb - 0.085),
                                        (xi + w + 0.01, yb - 0.085), (xi + w, yb))]
    solid(B('shin', 'box'), [sh(0.105, 0.405, -0.215, 0.03, 0.71), sh(0.105, 0.405, -0.16, 0.10, 0.49), sh(0.115, 0.40, -0.105, 0.085, 0.265)],
          lambda r, k: ACCIAIO if k in (6, 7, 8) else GRIGIO, ACCIAIO, ACCIAIO)
    x = s * 0.255
    pist = lambda n, a, b, r, key, k: solid(B('shin', n), [[np.array(c) + (EX * math.cos(2 * math.pi * (i + .5) / k) + np.cross((np.array(b) - a) / np.linalg.norm(np.array(b) - a), EX) * math.sin(2 * math.pi * (i + .5) / k)) * r for i in range(k)] for c in (a, b)], key, key, key)
    pist('cylinder', np.array([x, 0.075, 0.745]), np.array([x, 0.155, 0.47]), 0.062, ACCIAIO, 6)
    pist('rod', np.array([x, 0.15, 0.49]), np.array([x, 0.218, 0.25]), 0.04, STELO, 5)

    # the ankle's drum, the pilot's boot on its plate, the heavy flat foot and the heel the piston stands on
    disc(B('foot', 'ankle'), (0, 0.045, 0.215), (s, 0, 0), 0.072, 0.10, 0.44, ACCIAIO)
    disc(B('foot', 'hub'), (0, 0.045, 0.215), (s, 0, 0), 0.045, 0.435, 0.455, GRIGIO, n=6)
    slab(B('foot', 'step'), [(-0.335, 0.205), (0.0, 0.205), (0.0, 0.262), (-0.325, 0.262)], 0.125, 0.41, ACCIAIO, s)
    solid(B('foot', 'boot'), [[P(0.185, -0.235, 0.255), P(0.33, -0.235, 0.255), P(0.33, -0.05, 0.255), P(0.185, -0.05, 0.255)],
                              [P(0.20, -0.17, 0.355), P(0.315, -0.17, 0.355), P(0.315, -0.05, 0.38), P(0.20, -0.05, 0.38)]], CATRAME, None, CATRAME)

    def ft(xi, xo, yf, yb, z, c):
        return [P(x, y, z) for x, y in ((xi, yf + c), (xi + c, yf), (xo - c, yf), (xo, yf + c), (xo, yb - c), (xo - c, yb), (xi + c, yb), (xi, yb - c))]
    solid(B('foot', 'sole'), [ft(0.10, 0.475, -0.395, 0.27, 0.0, 0.08), ft(0.10, 0.475, -0.395, 0.27, 0.07, 0.08), ft(0.17, 0.41, -0.15, 0.11, 0.19, 0.03)],
          lambda r, k: ACCIAIO if r == 0 else GRIGIO, ACCIAIO, GRIGIO)
    slab(B('foot', 'heel'), [(0.08, 0.16), (0.16, 0.165), (0.27, 0.215), (0.27, 0.30), (0.215, 0.315), (0.08, 0.25)], 0.205, 0.305, ACCIAIO, s)


# ---- the arms ----------------------------------------------------------------------------------------------------------
def arm(s, sd):
    M = np.array([s, 1, 1.]); B = lambda bone, n: 'R_%s.%s.%s' % (bone, sd, n)
    out = np.array([math.cos(math.radians(22)), 0, math.sin(math.radians(22))])   # square to the arm, away from the body

    def rect(p, d, ru0, ru1, rv0, rv1, c=0.03):
        """A box section at p square to d: u away from the body, v back; the corners cut."""
        d = d / np.linalg.norm(d); v = EY - d * d[1]; v /= np.linalg.norm(v); u = np.cross(v, d); u = u if u[0] > 0 else -u
        return [(p + u * a + v * b) * M for a, b in ((-ru0, -rv0 + c), (-ru0 + c, -rv0), (ru1 - c, -rv0), (ru1, -rv0 + c), (ru1, rv1), (-ru0, rv1))]
    # the shoulder's motor, its light hub to the front, and the upper arm: a plate before, dark steel behind
    d = GOMITO - SPALLA
    disc(B('upperarm', 'motor'), SPALLA * M, (0, -1, 0), 0.105, -0.12, 0.10, ACCIAIO)
    disc(B('upperarm', 'hub'), SPALLA * M, (0, -1, 0), 0.055, 0.10, 0.125, GRIGIO, n=6)
    solid(B('upperarm', 'box'), [rect(SPALLA + d * t, d, *q) for t, q in ((0.10, (0.085, 0.09, 0.09, 0.11)), (0.80, (0.10, 0.105, 0.095, 0.115)))],
          lambda r, k: GRIGIO if k <= 2 else ACCIAIO, ACCIAIO, ACCIAIO)
    # the armour plate hung outside the shoulder, pink on its upper face
    pl = lambda z, xi, xo, y0, y1, zi=None: [np.array(p) * M for p in ((xi, y0, zi or z), (xo, y0, z), (xo, y1, z), (xi, y1, zi or z))]
    solid(B('upperarm', 'plate'), [pl(2.31, 0.425, 0.50, -0.055, 0.125, 2.28), pl(2.165, 0.485, 0.62, -0.085, 0.165, 2.12), pl(1.895, 0.555, 0.685, -0.08, 0.17)],
          lambda r, k: ROSA if r == 0 and k == 1 else GRIGIO, GRIGIO, GRIGIO)
    # the elbow's drum across the arm, the forearm's armoured box and the tail plate behind it
    disc(B('forearm', 'elbow'), GOMITO * M, out * M, 0.108, -0.145, 0.14, ACCIAIO)
    disc(B('forearm', 'hub'), GOMITO * M, out * M, 0.06, 0.135, 0.155, GRIGIO, n=6)
    e = POLSO - GOMITO
    solid(B('forearm', 'box'), [rect(GOMITO + e * t, e, *q) for t, q in ((0.16, (0.115, 0.115, 0.125, 0.115)), (1.0, (0.10, 0.105, 0.10, 0.095)))],
          GRIGIO, ACCIAIO, ACCIAIO)
    solid(B('forearm', 'tail'), [[np.array(p) * M for p in ((0.53, 0.13, z0), (0.66, 0.13, z0), (0.66, y, z), (0.53, y, z))] for z0, y, z in ((1.60, 0.21, 1.745), (1.44, 0.16, 1.50))],
          GRIGIO, GRIGIO, GRIGIO)
    # the wrist and the gripper: one jaw outside with its steel guard, one inside, both blunt, open and empty
    disc(B('hand', 'wrist'), POLSO * M, e * M, 0.07, -0.02, 0.06, ACCIAIO, n=6)

    def jaw(name, pts, w, key):
        rings = []
        for (x, y, z, h), nx in pts:
            u = np.array([math.cos(math.radians(nx)), 0, math.sin(math.radians(nx))])
            c = np.array([x, y, z]); rings.append([(c + a) * M for a in (-u * h - EY * w, u * h - EY * w, u * h + EY * w, -u * h + EY * w)])
        return solid(B('hand', name), rings, key, key, key)
    jaw('guard', (((0.735, -0.155, 1.215, 0.055), 35), ((0.815, -0.195, 1.085, 0.05), 28)), 0.095, GRIGIO)
    jaw('jaw_out', (((0.80, -0.195, 1.10, 0.042), 25), ((0.812, -0.215, 1.0, 0.042), 0), ((0.775, -0.225, 0.91, 0.036), -30)), 0.095, ACCIAIO)
    jaw('jaw_in', (((0.70, -0.165, 1.215, 0.05), 0), ((0.635, -0.185, 1.11, 0.042), -20), ((0.64, -0.21, 0.985, 0.034), 15)), 0.065, ACCIAIO)


if __name__ == '__main__' and '--' in sys.argv:
    clear()
    cage(); frame(); pack(); pilot()
    for s, sd in ((1, 'L'), (-1, 'R')):
        leg(s, sd); arm(s, sd)
    S = U.Uomo.__new__(U.Uomo); S.id = 'ratti_armatura'
    S.export()
