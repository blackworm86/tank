"""The Desert Rats' covert operative by hand (2026-12-23), over the director's Meshy model
(references/meshy/ratti_mimetico/, uomini.py; design/ratti-nuove-unita.md 2, design/pipeline-modelli.md 6.1). The
calco gives the proportions; where it is worse than the sheet (references/concepts/ratti_mimetico/) the sheet holds:
- the eyepiece is a real tube, short and fat, out of the hood over the RIGHT eye, with its pink lens;
- the panels are flat, big, sharp scales, each its own grey, in tiers whose lower edges end in clean points (`tier`);
- three greys well apart (#7C7F84, #A3A6A8, #55585C) in a mosaic, pink only on the hood's border, the shoulders, the
  box's lid and the wrist computer's screen (on the LEFT forearm).

The cape is thin tiers over the body: `CAPE` pieces follow the chest, the spine, the hips and the nearer thigh, the
scales on the shoulders the upper arms (soldato.py PIECE_BONES).

    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_mimetico.py -- export
writes tools/asset-pipeline/modelli/mano/ratti_mimetico.glb; soldato.py then binds it (ricette/ratti_mimetico.toml)."""
import os, sys, math

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import bmesh
import soldati as SD                                               # noqa: E402
import uomini as U                                                 # noqa: E402
from soldati import EX, EY, EZ, hands, prism_x, box, strap, loft, new_obj, clear  # noqa: E402

U.use('fazioni')
ROSA, GRIGIO, CHIARO, SCURO = 'frosa', 'fgrigio', 'fgrigiochiaro', 'fgrigioscuro'
NERO, METALLO = 'fcatrame', 'gunmetal'
SKELETON = 'assets/models/soldier_sniper.glb'


def tier(name, rows, tips, keys, c=(0.0, 0.02), t=0.012, inside=NERO):
    """One layer of scales: `rows` lines of n + 1 points from the top down, `tips` the n points the columns end in, `keys`
    the n columns' colours; a dark lining `t` nearer the axis through c. Each column is one flat scale: a strip and its
    point."""
    keys = list(keys); mats = [*dict.fromkeys(keys), inside]
    o, me = new_obj(name); bm = bmesh.new()

    def inner(p):
        d = np.array([p[0] - c[0], p[1] - c[1], 0.0]); d /= max(np.linalg.norm(d), 1e-6)
        return np.array(p) - d * t
    for f, flip in ((np.array, False), (inner, True)):
        for k, key in enumerate(keys):
            m = mats.index(inside if flip else key)
            col = [(bm.verts.new(tuple(f(r[k]))), bm.verts.new(tuple(f(r[k + 1])))) for r in rows]
            tip = bm.verts.new(tuple(f(tips[k])))
            faces = [[a, b, d, e] for (a, b), (e, d) in zip(col, col[1:])] + [[col[-1][0], col[-1][1], tip]]
            for vs in faces:
                bm.faces.new(vs[::-1] if flip else vs).material_index = m
    # the faces as they are wound: `finish` would turn an open layer's normals as it likes
    bm.normal_update()
    want = sum((np.dot(np.array(q.calc_center_median()) - np.array([c[0], c[1], q.calc_center_median().z]), np.array(q.normal)) > 0) == (q.material_index != len(mats) - 1) for q in bm.faces)
    if want * 2 < len(bm.faces):
        bmesh.ops.reverse_faces(bm, faces=bm.faces[:])
    bm.to_mesh(me); bm.free()
    for k in mats:
        me.materials.append(SD.C.colour_mat(k, 'fazioni'))
    return o


def arc(angles, rx, ry, z, yc=0.02):
    """Points at `angles` (degrees from +x; 90 the back) on an oval at height z (one z, or one for each)."""
    zs = z if isinstance(z, (list, tuple)) else [z] * len(angles)
    return [(rx * math.cos(math.radians(a)), yc + ry * math.sin(math.radians(a)), q) for a, q in zip(angles, zs)]


def mids(angles):
    return [(a + b) / 2 for a, b in zip(angles, angles[1:])]


def hood(open_arch, border, crown, back, tone):
    """The big angular hood as a tunnel of arches from the opening back: each arch half of its points (x, y, z) from the
    chin's side up to the top middle, mirrored; the first band is the pink border; the lining dark; the nape closed."""
    whole = lambda h: [np.array(p) for p in h] + [np.array((-x, y, z)) for x, y, z in reversed(h[:-1])]
    A = [whole(h) for h in (open_arch, border, crown, back)]
    lining = [p * np.array([0.90, 1, 1]) + np.array([0, 0.055, -0.010]) for p in A[0]]
    o, me = new_obj('HOOD'); bm = bmesh.new(); mats = [ROSA, GRIGIO, CHIARO, SCURO, NERO]
    V = [[bm.verts.new(tuple(p)) for p in a] for a in A]; L = [bm.verts.new(tuple(p)) for p in lining]
    n = len(V[0])
    for i, (a, b) in enumerate(zip(V, V[1:])):
        for k in range(n - 1):
            bm.faces.new([a[k], a[k + 1], b[k + 1], b[k]]).material_index = mats.index(ROSA if i == 0 else tone[i - 1][k])
    for k in range(n - 1):
        bm.faces.new([V[0][k + 1], V[0][k], L[k], L[k + 1]]).material_index = mats.index(NERO)
    nape = bm.verts.new(tuple(np.mean([np.array(v.co) for v in V[-1]], axis=0) + np.array([0, 0.012, 0])))
    for k in range(n):
        bm.faces.new([V[-1][k], V[-1][(k + 1) % n], nape]).material_index = mats.index(tone[-1][k])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    for k in mats:
        me.materials.append(SD.C.colour_mat(k, 'fazioni'))


def shoulder(S, side, name, t0, t1, t2, r0, r1, keys, phi=(-105, -52, 0, 52, 105)):
    """A tier of scales round the outside of the upper arm, from t0 to t1 down it, the points at t2."""
    sx = 1 if side == 'L' else -1
    a, b = S.B['upperarm.' + side]
    d = (b - a) / np.linalg.norm(b - a); out = np.cross(d, EY) * -sx
    out = out if out[0] * sx > 0 else -out
    at = lambda t, r, p: a + (b - a) * t + out * r * math.cos(math.radians(p)) + EY * r * math.sin(math.radians(p))
    ph = phi if sx > 0 else phi[::-1]
    m = a + (b - a) * 0.4
    return tier('PATCH_SH.%s.%s' % (side, name), [[at(t0, r0, p) for p in ph], [at(t1, r1, p) for p in ph]],
                [at(t2, r1 + 0.012, p) for p in mids(ph)], keys, c=(m[0] - sx * 0.05, m[1]), inside=SCURO)


def on_forearm(S, name, side, t0, t1, half, r0, r1, key):
    """A flat box on the outside of the forearm, from t0 to t1 down it, `half` metres to each side, from r0 to r1 out."""
    sx = 1 if side == 'L' else -1
    a, b = S.B['forearm.' + side]
    d = (b - a) / np.linalg.norm(b - a); out = np.cross(d, EY) * -sx
    out = out if out[0] * sx > 0 else -out
    P = lambda t, r, y: tuple(a + (b - a) * t + out * r + EY * y)
    U.skin(name, [[P(t, r0, -half), P(t, r1, -half), P(t, r1, half), P(t, r0, half)] for t in (t0, t1)], key)


def build(S):
    # ---- the suit: trousers with a dark band at the knee and lighter shin guards, square knee pads, soft dark boots
    U.trousers(S, lambda r, k: METALLO if r == 2 else SCURO if (k in (0, 3, 6)) == (r < 2) else GRIGIO,
               ((0.87, 0.004), 0.70, 0.555, 0.50, 0.42, 0.28, 0.085))
    U.boots(S, NERO, top=0.10, zs=(0.045,))
    for side, sx in (('L', 1), ('R', -1)):
        prism_x('PATCH_KNEE.%s.pad' % side, [(-0.075, 0.455), (-0.118, 0.475), (-0.118, 0.565), (-0.085, 0.60), (-0.05, 0.53)], sx * 0.092, 0.055, CHIARO)
    U.skin('TORSO', [U.oval(z, rx, ry, 0.01, 6) for z, rx, ry in ((0.83, 0.155, 0.112), (0.975, 0.152, 0.108), (1.025, 0.152, 0.108),
                                                                  (1.37, 0.18, 0.115), (1.45, 0.09, 0.085))],
           lambda r, k: METALLO if r == 1 else SCURO if (r + k) % 3 == 0 else GRIGIO)
    box('BELT.buckle', (-0.04, -0.118, 0.965), (0.04, -0.09, 1.035), CHIARO)
    U.sleeve(S, lambda side: (lambda r, k: METALLO if r == 1 else (GRIGIO if k % 3 else SCURO) if r < 1 else (CHIARO if k in (0, 1, 2) else GRIGIO)),
             ts=(0.0, 0.48, 0.58, 0.78, 0.97))
    hands(S, rings=((0.0, 0.045, 0.038), (0.07, 0.056, 0.036), (0.15, 0.04, 0.026)))
    U.recolour('HAND', NERO)
    # the computer on the LEFT forearm
    on_forearm(S, 'FRINGE_FARM0.L.computer', 'L', 0.42, 0.86, 0.047, 0.03, 0.068, NERO)
    on_forearm(S, 'FRINGE_FARM0.L.screen', 'L', 0.49, 0.79, 0.032, 0.06, 0.074, ROSA)

    # ---- the head: a grey wrap over the mouth, the eyes' strip bare, the eyepiece's flat band, the hood over it
    U.skin('HEAD', [U.oval(1.45, 0.080, 0.092, -0.008, 8), U.oval(1.585, 0.092, 0.114, -0.014, 8),
                    U.oval(1.642, 0.092, 0.112, -0.014, 8), U.oval(1.69, 0.078, 0.090, -0.01, 8)],
           lambda r, k: SCURO if r == 0 else 'skin' if r == 1 else NERO)
    loft('VISOR.tube', [(np.array([-0.037, y, 1.612]), EX, EZ, r, r) for y, r in ((-0.095, 0.042), (-0.178, 0.042))], NERO, n=6)
    loft('VISOR_GLASS', [(np.array([-0.037, y, 1.612]), EX, EZ, 0.031, 0.031) for y in (-0.17, -0.186)], ROSA, n=6)
    hood([(0.045, -0.062, 1.405), (0.142, -0.082, 1.478), (0.130, -0.112, 1.60), (0.084, -0.135, 1.692), (0.0, -0.150, 1.735)],
         [(0.066, -0.015, 1.392), (0.163, -0.035, 1.470), (0.150, -0.068, 1.608), (0.098, -0.092, 1.712), (0.0, -0.105, 1.764)],
         [(0.085, 0.050, 1.402), (0.168, 0.055, 1.472), (0.156, 0.035, 1.625), (0.102, 0.020, 1.742), (0.0, 0.015, 1.79)],
         [(0.060, 0.150, 1.425), (0.115, 0.182, 1.485), (0.108, 0.172, 1.625), (0.068, 0.142, 1.722), (0.0, 0.128, 1.762)],
         [[GRIGIO, CHIARO, GRIGIO, SCURO, GRIGIO, CHIARO, SCURO, GRIGIO], [SCURO, GRIGIO, SCURO, CHIARO, SCURO, GRIGIO, CHIARO, SCURO], [GRIGIO, GRIGIO, SCURO, GRIGIO, GRIGIO, SCURO, GRIGIO, GRIGIO, CHIARO]])

    # ---- the cape: a yoke on the shoulders, a pink band across each, then the tiers of scales
    U.skin('COLLAR.yoke', [U.oval(1.345, 0.215, 0.150, 0.02, 6), U.oval(1.435, 0.175, 0.125, 0.02, 6), U.oval(1.485, 0.10, 0.10, 0.02, 6)],
           lambda r, k: (GRIGIO, CHIARO, GRIGIO, SCURO)[(k + 2 * r) % 4])
    for side, sx in (('L', 1), ('R', -1)):
        strap('STRAP.%s.pink' % side, [(0.158 * sx, -0.128, 1.335), (0.183 * sx, -0.070, 1.425), (0.190 * sx, 0.02, 1.452), (0.183 * sx, 0.110, 1.425),
                                       (0.158 * sx, 0.168, 1.335)], 0.092, 0.020, ROSA, normal=(0.45 * sx, 0, 1))
        shoulder(S, side, 'low', 0.24, 0.50, 0.70, 0.085, 0.112, (CHIARO, SCURO, CHIARO), (-95, -32, 32, 95))
        shoulder(S, side, 'high', -0.10, 0.22, 0.42, 0.070, 0.122, (SCURO, GRIGIO, CHIARO, GRIGIO))
        # the front: two tiers of scales on the chest that meet in the middle, and two long ones down to the thigh that
        # leave the belly, the belt and the legs free
        way = lambda f: [180 - a for a in f] if sx < 0 else f
        f = way([-66, -40, -12])
        tier('CAPE.%s.long' % side, [arc(f, 0.195, 0.138, 1.18), arc(f, 0.245, 0.185, 0.84)], arc(mids(f), 0.270, 0.205, [0.71, 0.75]), (CHIARO, GRIGIO))
        f = way([-89, -58, -33, -12])
        tier('CAPE.%s.belly' % side, [arc(f, 0.205, 0.146, 1.24), arc(f, 0.228, 0.160, 1.10)], arc(mids(f), 0.236, 0.166, [1.02, 1.00, 1.02]), (GRIGIO, SCURO, CHIARO))
        f = way([-89, -52, -14])
        tier('CAPE.%s.chest' % side, [arc(f, 0.215, 0.156, 1.37), arc(f, 0.236, 0.172, 1.23)], arc(mids(f), 0.242, 0.178, [1.14, 1.14]), (CHIARO, SCURO) if sx > 0 else (GRIGIO, CHIARO))
    b = [14, 48, 77, 103, 132, 166]
    tier('CAPE.back', [arc(b, 0.205, 0.148, 1.20), arc(b, 0.245, 0.170, 0.98), arc(b, 0.285, 0.200, [0.80, 0.75, 0.68, 0.68, 0.75, 0.80])],
         arc(mids(b), 0.30, 0.215, [0.68, 0.58, 0.47, 0.58, 0.68]), (SCURO, CHIARO, GRIGIO, SCURO, GRIGIO))
    b = [30, 74, 106, 150]
    tier('CAPE.high', [arc(b, 0.212, 0.152, 1.37), arc(b, 0.245, 0.180, 1.06)], arc(mids(b), 0.262, 0.196, [0.95, 0.86, 0.95]), (SCURO, CHIARO, GRIGIO))

    # ---- the generator on the back, its pink lid folded over it
    prism_x('PACK', [(0.165, 1.13), (0.222, 1.13), (0.232, 1.15), (0.232, 1.385), (0.165, 1.385)], 0.0, 0.092, GRIGIO)
    prism_x('FLAP', [(0.155, 1.38), (0.155, 1.422), (0.222, 1.422), (0.246, 1.395), (0.246, 1.30), (0.232, 1.30), (0.232, 1.38)], 0.0, 0.098, ROSA)


if __name__ == '__main__' and '--' in sys.argv and 'export' in sys.argv:
    clear()
    S = U.Uomo('ratti_mimetico', SKELETON, 1.79).load()
    build(S)
    S.export()
