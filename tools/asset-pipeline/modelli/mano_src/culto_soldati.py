"""The Rust Cult's men by hand (2026-12-23), each over his own Meshy model (references/meshy/culto_<role>/, uomini.py;
design/pipeline-modelli.md 6.1): the zealot, the prophet, the rust bearer, the flame; their sheets
(references/concepts/culto_<role>/) only check. The factions' palette keys (faction fazioni) and the neutral ones, flat,
the game's frame (front -Y); piece names are soldato.py PIECE_BONES prefixes.

The tunic is the trunk (TORSO) and one closed skirt that follows both legs (TUNIC to the shins, PONCHO to the knees); its
black stripes are rows, or sides, of the same rings. The mark at play distance (design/fazioni.md): bone white cloth
striped in black under a low rust hood, on the prophet a white one and the toothed wheel over the shoulders. No flame is modelled.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/culto_soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/culto_<role>.glb; soldato.py then binds it (ricette/culto_<role>.toml)."""
import os, sys, math

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import soldati as SD                                               # noqa: E402
import uomini as U                                                 # noqa: E402
from soldati import EX, EZ, hands, prism_x, box, strap, loft, clear  # noqa: E402

U.use('fazioni')
SKELETON = {'zelota': 'assets/models/soldier_medic.glb', 'profeta': 'assets/models/soldier_medic.glb',
            'portatore': 'assets/models/soldier_medic.glb', 'fiamma': 'assets/models/soldier_rifle.glb'}
# the calco's whole height: under its pointed hoods the shoulders and the eyes come at our soldiers' height
HEIGHT = {'zelota': 1.89, 'profeta': 1.79, 'portatore': 1.88, 'fiamma': 1.89}
OSSO, PECE = 'fosso', 'fpece'
ROLES = {}


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


def trunk(S, rows, angles=None, keys=None, yf=-0.19, yb=0.17):
    """The tunic's trunk: rows [(z, half width kept)], `keys` as U.skin's."""
    U.skin('TORSO', [S.ring(z, n=12, angles=angles, xm=x, yf=yf, yb=yb) for z, x in rows], keys or OSSO)


def skirt(S, name, zs, keys, angles=None, xm=0.31, grow=0.0):
    """The tunic's skirt from the belt down, his right side of the calco mirrored (a bag hangs on the left); a height may be
    (z, the height its ring is read at), over the calco's ragged hem."""
    rings = []
    for z in zs:
        z, read = z if isinstance(z, tuple) else (z, z)
        r = S.ring(read, n=14, angles=angles, xm=0.205 if z > 0.88 else xm, yf=-0.24, yb=0.22, sym='R', grow=grow)
        rings.append([(x, y, z) for x, y, _ in r])
    U.skin(name, rings, keys)


def shins(S, z, key, top=0.52, r=0.052):
    """The leg inside a long tunic, from where the calco shows it up."""
    q = S.P[(np.abs(S.P[:, 2] - z) < 0.015) & (S.P[:, 0] > 0.01) & (S.P[:, 0] < 0.3)]
    x, y = (q[:, 0].min() + q[:, 0].max()) / 2, (q[:, 1].min() + q[:, 1].max()) / 2
    for side, sx in (('L', 1), ('R', -1)):
        U.skin('LEG.' + side, [U.oval(z - 0.01, r, r, y, 8, x0=x * sx), U.oval(top, r, r, y - 0.02, 8, x0=(x - 0.02) * sx)], key)


def rope(S, name, z, h, key, grow=0.012):
    """A belt round the waist, standing out of the cloth."""
    r = S.ring((z + h / 2), n=12, xm=0.19, yf=-0.17, yb=0.14, sym='R', grow=grow)
    U.skin(name, [[(x, y, z) for x, y, _ in r], [(x, y, z + h) for x, y, _ in r]], key)


def cap(rows, **kw):
    """The rust hood of the zealot, the bearer and the flame: low, its limp point fallen down behind the head. (Not the
    sheets' tall white pointed hood, which reads as the Ku Klux Klan's: the director chose this one, 2026-12-23.)"""
    U.hood(rows, [(1.715, 0.09, 0.115, 0.012, -0.08), (1.748, 0.05, 0.07, 0.025, 0.0)], 'rust', **kw)
    way = [(0.045, 1.70, 0.072), (0.115, 1.722, 0.058), (0.172, 1.69, 0.046), (0.20, 1.625, 0.034), (0.205, 1.555, 0.012)]
    rings = []
    for i, (y, z, r) in enumerate(way):
        a, b = way[max(i - 1, 0)], way[min(i + 1, len(way) - 1)]
        d = np.array([0, b[0] - a[0], b[1] - a[1]]); d /= np.linalg.norm(d)
        rings.append((np.array([0, y, z]), EX, np.cross(EX, d), r, r * 0.8))
    loft('HOOD.tip', rings, 'rust', n=8)


@role
def build_zelota(S):
    """The zealot: the tunic to the shins with three broad black stripes, a rope belt with two hanging ends, a rust bag
    of bottles at the left hip, a low rust hood over a cape, a rust cloth over the mouth, wrapped shins, bare feet."""
    shins(S, 0.28, OSSO, top=0.40, r=0.045)  # short inside the tunic: no knee through it in a long stride
    U.boots(S, lambda r, k: OSSO if r < 2 else 'skin', top=0.28)
    trunk(S, [(0.97, 0.19), (1.04, 0.19), (1.105, 0.19), (1.22, 0.195), (1.32, 0.205), (1.40, 0.17), (1.44, 0.11)],
          keys=lambda r, k: PECE if r == 2 else OSSO)
    skirt(S, 'TUNIC', (1.0, 0.93, 0.845, 0.71, 0.575, 0.445, (0.315, 0.385)), lambda r, k: PECE if r in (2, 4) else OSSO)
    rope(S, 'BELT.rope', 0.965, 0.05, 'rust', grow=0.016)
    for x, z in ((-0.045, 0.73), (0.045, 0.70)):
        strap('PONCHO.rope%d' % (x > 0), [(x * 0.4, -0.185, 0.985), (x, -0.182, 0.86), (x, -0.182, z)], 0.026, 0.02, 'rust')
    U.sleeve(S, OSSO, ts=(0.0, 0.1, 0.3, 0.5, 0.58, 0.78, 0.95), rmax=0.13)
    hands(S)
    U.mantle('COLLAR.mantle', [(1.385, 0.225, 0.165, 0.005, 0.075), (1.43, 0.215, 0.155, 0.005, 0.045),
                               (1.475, 0.13, 0.115, 0.01, 0.02)], OSSO)
    U.head(S, mask=lambda z, back: 'rust' if z < 1.60 else None)
    cap([(1.45, 0.125, 0.122, 0.012, 0.1), (1.50, 0.142, 0.135, 0.01, 0.0), (1.585, 0.134, 0.146, 0.002, -0.1),
            (1.665, 0.108, 0.146, -0.012, -0.22)], inside=PECE)
    # the bag, fat at the bottom, three bottles in its mouth
    U.skin('AMMO.bag', [U.oval(0.715, 0.045, 0.075, -0.02, 8, x0=0.235), U.oval(0.765, 0.068, 0.125, -0.02, 8, x0=0.24),
                        U.oval(0.86, 0.05, 0.095, -0.02, 8, x0=0.225), U.oval(0.885, 0.05, 0.095, -0.02, 8, x0=0.222)], 'rust')
    for k, y in enumerate((-0.075, -0.012, 0.05)):
        U.skin('AMMO.bottle%d' % k, [U.oval(0.86, 0.026, 0.026, y, 6, x0=0.225), U.oval(0.925, 0.026, 0.026, y, 6, x0=0.225),
                                     U.oval(0.965, 0.011, 0.011, y, 6, x0=0.225), U.oval(0.99, 0.013, 0.013, y, 6, x0=0.225)],
               lambda r, k: 'canvas' if r == 2 else 'glass')
    strap('BELT.bag', [(0.10, -0.165, 0.995), (0.165, -0.13, 0.94), (0.205, -0.09, 0.87)], 0.03, 0.014, 'rust')


@role
def build_profeta(S):
    """The prophet, unarmed: the tunic to the feet, one black band down its front and one above its hem, the low hood,
    the great rusted wheel strapped upright on his back, a necklace of bolts, bare feet. No beard: the men have none in
    play."""
    shins(S, 0.145, 'skin', top=0.32, r=0.045)
    U.boots(S, 'skin', top=0.145, zs=(0.115, 0.085, 0.045))
    # the ring's corners: the front band is the two sides either side of the middle
    ang = [15, 45, 75, 105, 135, 165, 195, 222, 249, 270, 291, 318, 345]
    band = lambda k: k in (8, 9)
    trunk(S, [(0.985, 0.19), (1.08, 0.19), (1.20, 0.195), (1.32, 0.205), (1.40, 0.17), (1.435, 0.11)], ang,
          lambda r, k: PECE if band(k) else OSSO, yb=0.15)
    skirt(S, 'TUNIC', (1.0, 0.80, 0.56, 0.33, 0.235, (0.16, 0.20)), lambda r, k: PECE if r == 3 or band(k) and r < 3 else OSSO, ang)
    rope(S, 'BELT.cord', 0.975, 0.026, 'boot', grow=0.01)
    U.sleeve(S, OSSO, ts=(0.0, 0.1, 0.3, 0.5, 0.58, 0.78, 0.95), rmax=0.13)
    hands(S)
    U.head(S)
    U.hood([(1.415, 0.145, 0.13, 0.0, 0.25), (1.475, 0.138, 0.14, 0.005, 0.1), (1.56, 0.138, 0.15, 0.002, -0.05),
            (1.655, 0.118, 0.146, -0.012, -0.18)],
           [(1.715, 0.085, 0.112, 0.0, -0.1), (1.765, 0.035, 0.05, 0.01, 0.0)], OSSO, inside=PECE)
    wheel(np.array([0.0, 0.205, 1.287]))
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.10 * sx, 0.185, 1.42), (0.112 * sx, 0.06, 1.462), (0.12 * sx, -0.05, 1.42)],
              0.035, 0.014, 'rust', normal=(0, 0, 1))
    # the necklace: a cord from the shoulders to the chest, heavy bolts on it
    P = [(x, U.front_y(S, abs(x), z, -0.8) - 0.004, z) for x, z in ((-0.135, 1.385), (-0.105, 1.32), (0.0, 1.275), (0.105, 1.32), (0.135, 1.385))]
    strap('PATCH_CHEST.cord', P, 0.022, 0.02, 'rust')
    for k, (x, y, z) in enumerate(P):
        box('PATCH_CHEST.bolt%d' % k, (x - 0.024, y - 0.026, z - 0.03), (x + 0.024, y + 0.014, z + 0.024), 'rust')


def wheel(c, teeth=18, r_out=0.325, r_root=0.283, r_in=0.228, t=0.034):
    """The toothed wheel upright on the back: rim, teeth, six spokes, the hub and its nut, one piece on the chest."""
    import bmesh
    o, me = SD.new_obj('PACK.wheel')
    bm = bmesh.new()
    P = lambda a, r, y: bm.verts.new((c[0] + r * math.cos(a), c[1] + y, c[2] + r * math.sin(a)))
    n = teeth
    A = [math.pi / 2 + 2 * math.pi * (k + 0.5) / n for k in range(n)]
    ring = [[P(a, r, y) for a in A] for r, y in ((r_in, -t), (r_root, -t), (r_root, t), (r_in, t))]
    for i in range(4):
        p, q = ring[i], ring[(i + 1) % 4]
        for k in range(n):
            j = (k + 1) % n
            bm.faces.new([p[k], p[j], q[j], q[k]])
    for k in range(n):                                                 # a tooth in the middle of each side of the rim
        a = math.pi / 2 + 2 * math.pi * k / n; d0, d1 = 0.105, 0.075
        lo = [P(a + s * d0, r_root * 0.985, y) for s, y in ((-1, -t), (1, -t), (1, t), (-1, t))]
        hi = [P(a + s * d1, r_out, y) for s, y in ((-1, -t), (1, -t), (1, t), (-1, t))]
        bm.faces.new(hi)
        for i in range(4):
            bm.faces.new([lo[i], lo[(i + 1) % 4], hi[(i + 1) % 4], hi[i]])
    for k in range(6):
        a = math.pi / 2 + math.pi * k / 3; u = np.array([math.cos(a), 0, math.sin(a)]); v = np.array([-math.sin(a), 0, math.cos(a)])
        e = [[bm.verts.new(tuple(c + u * r + v * s * 0.028 + np.array([0, y, 0]))) for s, y in ((-1, -0.016), (1, -0.016), (1, 0.016), (-1, 0.016))]
             for r in (0.07, r_in + 0.012)]
        for i in range(4):
            bm.faces.new([e[0][i], e[0][(i + 1) % 4], e[1][(i + 1) % 4], e[1][i]])
    U.finish(o, me, bm, 'rust')
    loft('PACK.hub', [(c + np.array([0, -t, 0]), EX, EZ, 0.10, 0.10), (c + np.array([0, t + 0.012, 0]), EX, EZ, 0.10, 0.10)], 'rust', n=10)
    loft('PACK.nut', [(c + np.array([0, t, 0]), EX, EZ, 0.046, 0.046), (c + np.array([0, t + 0.045, 0]), EX, EZ, 0.046, 0.046)], 'gunmetal', n=6)


@role
def build_portatore(S):
    """The rust bearer: a short-sleeved tunic to the knees, two black stripes on its skirt, a low rust hood, a rust cloth
    over the mouth; rust charges in two belts round the chest and the waist, dark straps, bare arms, brown boots."""
    U.trousers(S, 'rubber', ((0.55, -0.055), 0.42, 0.335))
    U.boots(S, 'boot', top=0.335)
    trunk(S, [(0.90, 0.19), (1.09, 0.19), (1.15, 0.19), (1.25, 0.195), (1.33, 0.205), (1.41, 0.17), (1.45, 0.11)],
          keys=lambda r, k: PECE if r == 1 else OSSO, yf=-0.13, yb=0.14)
    skirt(S, 'PONCHO', (0.905, 0.83, 0.75, 0.665, 0.58, (0.45, 0.52)), lambda r, k: PECE if r in (1, 3) else OSSO)
    U.cape(S, [(0.10, 1.45), (0.215, 1.42), (0.335, 1.205)], [(0.14, 1.23), (0.175, 1.23), (0.225, 1.15)], (0.085, 0.078), OSSO)
    U.sleeve(S, 'skin', ts=(0.6, 0.8, 1.0), k=0.95, inner=((0.35, 0.03), (0.46, 0.05)))
    hands(S)
    U.mantle('COLLAR.mantle', [(1.42, 0.135, 0.125, 0.01, 0.05), (1.46, 0.14, 0.125, 0.01, 0.03), (1.49, 0.11, 0.10, 0.01, 0.0)], OSSO)
    U.head(S, mask=lambda z, back: 'rust' if z < 1.60 else None)
    cap([(1.475, 0.128, 0.122, 0.012, 0.1), (1.53, 0.132, 0.13, 0.008, 0.0), (1.60, 0.13, 0.144, 0.002, -0.1),
            (1.67, 0.112, 0.138, -0.004, -0.15)], inside=PECE, open_deg=46)
    # the charges: bricks standing round the body, the calco's own (angle from +x round to the back, bottom, top, width)
    up, low = (1.155, 1.355), (0.905, 1.12)
    B = [(231, *up, 0.05), (251, *up, 0.05), (289, *up, 0.05), (309, *up, 0.05), (52, *up, 0.052), (71, *up, 0.052),
         (109, *up, 0.052), (128, *up, 0.052), (200, *low, 0.05), (222, *low, 0.052), (241, *low, 0.052), (258, *low, 0.05),
         (281, 0.95, 1.09, 0.10), (305, *low, 0.052), (322, *low, 0.052), (342, *low, 0.05), (20, *low, 0.052), (55, *low, 0.055),
         (72, *low, 0.055), (122, *low, 0.055), (160, *low, 0.052)]
    for k, (a, z0, z1, wd) in enumerate(B):
        charge('VEST.charge%d' % k if z0 > 1.1 else 'BELT.charge%d' % k, a, z0, z1, wd)
    for name, z, h, rx, ry, yc in (('VEST.band', 1.235, 0.05, 0.198, 0.208, 0.018), ('BELT.band', 0.99, 0.055, 0.232, 0.202, 0.0)):
        U.skin(name, [U.oval(q, rx * SD.K8 * 0.985, ry * SD.K8 * 0.985, yc, 12) for q in (z, z + h)], 'rubber')
    for side, sx in (('L', 1), ('R', -1)):
        strap('STRAP.' + side, [(0.125 * sx, 0.175, 1.33), (0.125 * sx, 0.12, 1.425), (0.122 * sx, 0.03, 1.47), (0.122 * sx, -0.06, 1.43),
                                (0.12 * sx, -0.145, 1.33)], 0.045, 0.016, 'rubber', normal=(0, 0, 1))


def charge(name, deg, z0, z1, wd, thick=0.055, rx=0.225, ry=0.20, yc=0.005):
    """One brick of explosive standing on the belt's oval, its broad side outward."""
    a = math.radians(deg)
    if z0 > 1.1:
        rx, ry, yc = 0.19, 0.205, 0.02
    p = np.array([rx * math.cos(a), yc + ry * math.sin(a)]); d = np.array([math.cos(a) / rx, math.sin(a) / ry]); d /= np.linalg.norm(d)
    u = np.array([-d[1], d[0]])
    q = [p + u * wd / 2, p - u * wd / 2, p - u * wd / 2 - d * thick, p + u * wd / 2 - d * thick]
    SD.prism(name, [(x, y, z0) for x, y in q], [(x, y, z1) for x, y in q], 'rust')


@role
def build_fiamma(S):
    """The flame: the tunic to the knees with black bands down its front and back, a scorched leather apron, a low rust
    hood round a black gas mask, two fat rust tanks and their hose, leather gauntlets and boots."""
    U.trousers(S, 'canvas2', ((0.50, -0.045), (0.44, -0.012), 0.335))
    U.boots(S, 'boot', top=0.335)
    ang = U.mirrored((0, 23, 46, 64), (296, 314, 337))
    bands = lambda k: k in (2, 5) or k in (10, 13)
    trunk(S, [(0.96, 0.19), (1.08, 0.187), (1.20, 0.19), (1.31, 0.205), (1.40, 0.17), (1.44, 0.11)], ang,
          lambda r, k: OSSO, yf=-0.125, yb=0.12)
    skirt(S, 'PONCHO', (0.985, 0.80, 0.62, (0.455, 0.60)), lambda r, k: PECE if bands(k) else OSSO, ang)
    # the apron: the bib on the chest, the belt, the cloth before the legs
    U.panel('VEST.bib', [(1.0, 0.15, -0.158), (1.10, 0.158, -0.162), (1.22, 0.148, -0.158), (1.35, 0.108, -0.125)], 'boot', bulge=0.04, t=0.03)
    U.drape(S, 'PONCHO.apron', [(1.0, 0.165, 0, 1.0), (0.85, 0.185, 0, 0.85), (0.62, 0.20, 0, 0.66)], 'boot', out=0.012, deep=0.09)
    rope(S, 'BELT.b', 0.985, 0.04, 'rubber', grow=0.014)
    for side, sx in (('L', 1), ('R', -1)):
        strap('STRAP.' + side, [(0.088 * sx, 0.12, 1.36), (0.105 * sx, 0.06, 1.455), (0.10 * sx, -0.05, 1.435), (0.082 * sx, -0.128, 1.345)],
              0.042, 0.016, 'boot', normal=(0, 0, 1))
    # the sleeves into broad gauntlets
    U.sleeve(S, lambda side: (lambda r, k: 'boot' if r >= 4 else OSSO), ts=(0.0, 0.1, 0.3, 0.52, 0.74, 0.76, 1.0), rmax=0.115)
    hands(S)
    U.recolour('HAND', 'boot')
    U.head(S, z=(1.505, 1.545, 1.60, 1.665), top=1.70, mask=lambda z, back: 'rubber' if z > 1.47 else None)
    for sx in (1, -1):                                                 # the lenses and the big round filter
        y = U.front_y(S, 0.045, 1.64, -0.8)
        loft('VISOR.' + ('L' if sx > 0 else 'R'), [(np.array([0.045 * sx, y - 0.012, 1.64]), EX, EZ, 0.034, 0.034),
                                                    (np.array([0.045 * sx, y + 0.03, 1.64]), EX, EZ, 0.034, 0.034)], 'steel', n=6)
    d = np.array([0, -1.0, -0.42]); d /= np.linalg.norm(d); v = np.cross(EX, d)
    c = np.array([0, -0.135, 1.555])
    loft('VISOR.filter', [(c + d * t, EX, v, r, r) for t, r in ((0.0, 0.034), (0.05, 0.036), (0.052, 0.054), (0.115, 0.054))], 'gunmetal', n=8)
    cap([(1.445, 0.125, 0.12, 0.015, 0.2), (1.50, 0.14, 0.132, 0.012, 0.05), (1.59, 0.14, 0.148, 0.006, -0.1),
            (1.675, 0.122, 0.146, -0.004, -0.22)], inside=PECE, open_deg=52)
    for side, sx in (('L', 1), ('R', -1)):
        r = lambda z, a: U.oval(z, a * SD.K8, a * SD.K8, 0.235, 8, x0=0.1 * sx)
        U.skin('TANK.' + side, [r(0.985, 0.045), r(1.02, 0.09), r(1.445, 0.09), r(1.485, 0.05)], 'rust')
        U.skin('TANK_TOP.' + side, [r(1.48, 0.028), r(1.53, 0.028)], 'steel')
    for k, (z, h) in enumerate(((1.10, 0.04), (1.265, 0.065))):
        for side, sx in (('L', 1), ('R', -1)):
            r = lambda q: U.oval(q, 0.095 * SD.K8, 0.095 * SD.K8, 0.235, 8, x0=0.1 * sx)
            U.skin('TANK_BAND.%s.%d' % (side, k), [r(z), r(z + h)], 'steel', caps=(False, False))
    P = [np.array(p) for p in ((-0.10, 0.235, 1.0), (-0.10, 0.235, 0.90), (-0.15, 0.225, 0.835), (-0.225, 0.17, 0.85), (-0.235, 0.09, 0.95))]
    rings = []
    for i, p in enumerate(P):
        q = P[min(i + 1, 4)] - P[max(i - 1, 0)]; q /= np.linalg.norm(q); u = np.cross(q, np.array([0.5, -0.8, 0.1])); u /= np.linalg.norm(u)
        rings.append((p, u, np.cross(q, u), 0.022, 0.022))
    loft('HOSE', rings, 'rubber', n=6)


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = U.Uomo('culto_' + r, SKELETON[r], HEIGHT[r]).load()
            ROLES[r](S)
            S.export()
