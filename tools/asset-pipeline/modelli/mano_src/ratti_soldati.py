"""The Desert Rats' men by hand (2026-12-23), over the director's one Meshy model of them, the technician
(references/meshy/ratti_tecnico/, uomini.py; design/pipeline-modelli.md 6.1): the technician is retraced from it, the
reader and the warden are the same man with their own sheets' things on (references/concepts/ratti_<role>/): the long
cape, the high collar and the archive case; the light plates and the short cape. The factions' palette keys (faction
fazioni), flat, the game's frame (front -Y); piece names are soldato.py PIECE_BONES prefixes.

Their mark at play distance (design/fazioni.md 3.5): the big smooth pink helmet with its black visor, the pink lid of
the battery pack, the pink rank patch; on the reader the black cape hemmed in pink, on the warden two pink shoulder plates.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/ratti_<role>.glb; soldato.py then binds it (ricette/ratti_<role>.toml)."""
import os, sys, math

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import soldati as SD                                               # noqa: E402
import uomini as U                                                 # noqa: E402
from soldati import EY, EZ, hands, prism_x, box, strap, loft, clear  # noqa: E402

U.use('fazioni')
SKELETON = {'tecnico': 'assets/models/soldier_scout.glb', 'lettore': 'assets/models/soldier_medic.glb',
            'guardiano': 'assets/models/soldier_mg.glb'}
ROSA, GRIGIO, CATRAME, SCURO = 'frosa', 'fgrigio', 'fcatrame', 'gunmetal'
ROLES = {}


class Ratto(U.Uomo):
    """Any of the three, on the technician's calco (1.82 m to the top of the big helmet)."""

    def __init__(self, role):
        super().__init__('ratti_tecnico', SKELETON[role], 1.82)
        self.out = 'ratti_' + role

    def export(self):
        calco, self.id = self.id, self.out
        try:
            return super().export()
        finally:
            self.id = calco


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


def suit(S, wide=0.0):
    """The technician: the grey one-piece suit gathered over black boots, its dark belt, black gloves; `wide` metres
    broader in the trunk (the warden)."""
    U.trousers(S, GRIGIO, ((0.88, 0.004), 0.70, 0.52, 0.38, 0.30, 0.245, (0.215, 0.006), (0.18, -0.01)))
    U.boots(S, CATRAME, top=0.195, zs=(0.13, 0.085, 0.045))
    rows = [(0.845, 0.225), (0.92, 0.215), (0.995, 0.19), (1.035, 0.19), (1.18, 0.195), (1.31, 0.205), (1.395, 0.19), (1.45, 0.12)]
    U.skin('TORSO', [S.ring(z, n=12, xm=x, yf=-0.16, yb=0.15 if z > 1.0 else 0.17, grow=wide if z < 1.42 else 0.0) for z, x in rows],
           lambda r, k: SCURO if r == 2 else GRIGIO)
    U.sleeve(S, GRIGIO, ts=(0.0, 0.1, 0.3, 0.5, 0.58, 0.8, 0.97))
    hands(S)
    U.recolour('HAND', CATRAME)
    U.skin('COLLAR.suit', [U.oval(1.42, 0.098, 0.088, 0.02, 10), U.oval(1.495, 0.08, 0.078, 0.02, 10)], GRIGIO)


def helmet(S, visor=(1.612, 1.69)):
    """The big smooth helmet on the calco, over a black neck: the chin guard, the black visor strip across the front, the
    dome; a round boss over each ear."""
    U.skin('HEAD', [U.oval(1.44, 0.066, 0.066, 0.015, 8), U.oval(1.56, 0.075, 0.08, 0.01, 8)], CATRAME)
    c = (0.0, -0.01)
    R = [S.ring(z, n=12, c=c, xm=0.2) for z in (1.56, 1.60, 1.65, 1.70, 1.75, 1.785)]
    # the chin bar comes forward and down, the nape is cut higher
    tip = lambda y, front, back: front + (back - front) * min(1.0, max(0.0, (y + 0.14) / 0.24))
    chin = [(x * 0.80, y * 0.90, tip(y, 1.532, 1.572)) for x, y, _ in R[1]]
    at = lambda z: [tuple(np.array(p) + (np.array(q) - np.array(p)) * t) for p, q in zip(*at_pair(R, z)) for t in [at_t(R, z)]]
    rows = [chin, [(x * 0.97, y, tip(y, 1.558, 1.592)) for x, y, _ in R[1]], at(visor[0]), at((visor[0] + visor[1]) / 2), at(visor[1]), R[4], R[5],
            U.oval(1.82, 0.04, 0.05, 0.012, 12)]
    U.skin('HELMET', rows, lambda r, k: CATRAME if r in (2, 3) and k in (6, 7, 8, 9, 10) else ROSA)
    for side, sx in (('L', 1), ('R', -1)):
        loft('HELMET.%s.boss' % side, [(np.array([sx * 0.11, 0.025, 1.645]), EY, EZ, 0.036, 0.036),
                                       (np.array([sx * 0.15, 0.025, 1.645]), EY, EZ, 0.034, 0.034)], ROSA, n=8)


def at_pair(R, z):
    i = max(0, min(len(R) - 2, sum(r[0][2] <= z for r in R) - 1))
    return R[i], R[i + 1]


def at_t(R, z):
    a, b = at_pair(R, z)
    return (z - a[0][2]) / (b[0][2] - a[0][2])


def on_arm(S, name, side, t0, t1, y0, y1, r0, key, t=0.022, bevel=0.0, over=0.0):
    """A flat patch or plate on the outer side of the upper arm, from t0 to t1 down it, from y0 to y1 across, its face r0
    out of the bone; `bevel` how far its front and back edges bend in, `over` how far its top
    bends in over the shoulder."""
    sx = 1 if side == 'L' else -1
    a, b = S.B['upperarm.' + side]
    d = (b - a) / np.linalg.norm(b - a); out = np.cross(d, EY) * -sx
    out = out if out[0] * sx > 0 else -out
    ys = [y0, y1] if not bevel else [y0, y0 + (y1 - y0) * 0.28, y1 - (y1 - y0) * 0.28, y1]
    rings = []
    for q, lift in ([(t0 - 0.16, -over)] if over else []) + [(t0, 0.0), (t1, 0.004)]:
        p = a + (b - a) * q
        face = [p + out * (r0 + lift - (bevel if bevel and i in (0, len(ys) - 1) else 0.0)) + EY * y for i, y in enumerate(ys)]
        back = [p + out * (r0 + lift - bevel - t) + EY * y for y in (ys[-1], ys[0])]
        rings.append([tuple(v) for v in face + back])
    U.skin(name, rings, key)


def cape(S, rows, key, hem=None, t=0.02):
    """A cape down the back, square to the shoulders: rows [(z, half width, y at its edges, y at its middle)]; `hem` the
    key of the last row."""
    F = (-1.0, -0.72, -0.38, 0.0, 0.38, 0.72, 1.0)
    pts = [[(f * h, ym + (ye - ym) * abs(f) ** 2.2 + (0.012 if i % 2 else 0.0) * (r > 0), z) for i, f in enumerate(F)]
           for r, (z, h, ye, ym) in enumerate(rows)]
    U.sheet('CAPE', pts, lambda r, k: hem if hem and r == len(rows) - 2 else key, t=t, c=(0.0, -2.0))


@role
def build_tecnico(S):
    """The technician: the suit, the helmet, the square battery pack with its pink lid on dark straps, one square pink
    rank patch on the left shoulder."""
    suit(S)
    helmet(S)
    prism_x('PACK', [(0.198, 1.085), (0.336, 1.085), (0.354, 1.105), (0.354, 1.462), (0.198, 1.462)], 0.0, 0.15, GRIGIO)
    box('PACK.plate', (-0.10, 0.12, 1.13), (0.10, 0.205, 1.41), SCURO)
    prism_x('FLAP', [(0.19, 1.455), (0.36, 1.455), (0.36, 1.33), (0.376, 1.33), (0.376, 1.455), (0.355, 1.483), (0.19, 1.483)], 0.0, 0.154, ROSA)
    for side, sx in (('L', 1), ('R', -1)):
        y = lambda x, z: U.side_y(S, x, z) - 0.006
        strap('STRAP.' + side, [(0.12 * sx, 0.205, 1.40), (0.128 * sx, 0.06, 1.462), (0.13 * sx, -0.03, 1.44), (0.135 * sx, y(0.135, 1.36), 1.36)],
              0.046, 0.016, SCURO, normal=(0, 0, 1))
        strap('STRAP.%s.front' % side, [(0.135 * sx, y(0.135, 1.37), 1.37), (0.148 * sx, y(0.148, 1.24), 1.24), (0.182 * sx, -0.045, 1.15),
                                        (0.196 * sx, 0.04, 1.12)], 0.042, 0.016, SCURO, normal=(0.5 * sx, -1, 0))
    on_arm(S, 'ARMBAND.L.rank', 'L', 0.24, 0.62, -0.055, 0.055, 0.070, ROSA)


@role
def build_lettore(S):
    """The reader, unarmed: the technician without his pack, a long tar black cape hemmed in pink, its high stiff collar
    and its folds over the shoulders, three rank patches in a row, the flat archive case at the left hip."""
    suit(S)
    helmet(S)
    cape(S, [(1.455, 0.17, 0.115, 0.165), (1.39, 0.236, 0.125, 0.205), (1.15, 0.262, 0.15, 0.225), (0.80, 0.312, 0.165, 0.255),
             (0.335, 0.375, 0.19, 0.325), (0.215, 0.395, 0.195, 0.345)], CATRAME, hem=ROSA)
    ang = [-62, -35, -8, 25, 58, 90, 122, 155, 188, 215, 242]
    pt = lambda a, rx, ry, z, lift: (rx * math.cos(math.radians(a)), 0.02 + ry * math.sin(math.radians(a)), z + lift * abs(math.sin(math.radians(a))))
    U.sheet('COLLAR.cape', [[pt(a, 0.232, 0.14, 1.385, -0.03) for a in ang], [pt(a, 0.205, 0.13, 1.44, 0.0) for a in ang],
                            [pt(a, 0.105, 0.105, 1.478, 0.0) for a in ang]], CATRAME, t=0.016)
    ang = [-40, -12, 20, 55, 90, 125, 160, 192, 220]
    U.sheet('COLLAR.high', [[pt(a, 0.112, 0.11, 1.46, 0.0) for a in ang], [pt(a, 0.168, 0.182, 1.565, 0.012) for a in ang]], CATRAME, t=0.014)
    for k in range(3):
        on_arm(S, 'ARMBAND.L.rank%d' % k, 'L', 0.30, 0.56, -0.074 + 0.052 * k, -0.030 + 0.052 * k, 0.070, ROSA)
    prism_x('AMMO', [(-0.155, 0.705), (0.125, 0.705), (0.125, 0.97), (-0.155, 0.97)], 0.255, 0.034, GRIGIO)
    prism_x('AMMO.lid', [(-0.162, 0.945), (0.132, 0.945), (0.132, 0.992), (-0.162, 0.992)], 0.255, 0.038, GRIGIO)
    y = lambda x, z: U.side_y(S, abs(x), z) - 0.012
    strap('STRAP.case', [(-0.10, 0.03, 1.472), (-0.112, -0.05, 1.43)] + [(x, y(x, z), z) for x, z in ((-0.10, 1.36), (-0.02, 1.25), (0.08, 1.13), (0.155, 1.04))]
          + [(0.232, -0.10, 0.985)], 0.032, 0.014, SCURO)


@role
def build_guardiano(S):
    """The warden: the technician without his pack, broader, one flat grey plate on the chest, two square pink ones on the
    shoulders, a short dark cape to the waist."""
    suit(S, wide=0.012)
    helmet(S)
    U.panel('VEST', [(1.075, 0.135, -0.172), (1.13, 0.175, -0.178), (1.27, 0.182, -0.172), (1.37, 0.150, -0.140), (1.43, 0.105, -0.095)], GRIGIO, bulge=0.05, t=0.035)
    r = S.ring(1.15, n=12, xm=0.195, yf=-0.13, yb=0.14, grow=0.022)
    U.skin('BELT.plate', [[(x, y, 1.13) for x, y, _ in r], [(x, y, 1.18) for x, y, _ in r]], SCURO)
    cape(S, [(1.47, 0.165, 0.125, 0.18), (1.395, 0.212, 0.14, 0.215), (1.20, 0.222, 0.155, 0.212), (0.89, 0.255, 0.175, 0.23)], SCURO)
    ang = [-30, 0, 30, 60, 90, 120, 150, 180, 210]
    pt = lambda a, rx, ry, z: (rx * math.cos(math.radians(a)), 0.02 + ry * math.sin(math.radians(a)), z)
    U.sheet('COLLAR.cape', [[pt(a, 0.205, 0.14, 1.405) for a in ang], [pt(a, 0.17, 0.13, 1.462) for a in ang], [pt(a, 0.095, 0.095, 1.478) for a in ang]], SCURO, t=0.016)
    for side in ('L', 'R'):
        on_arm(S, 'ARMBAND.%s.plate' % side, side, 0.02, 0.56, -0.10, 0.10, 0.086, ROSA, t=0.024, bevel=0.032, over=0.05)


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = Ratto(r).load()
            ROLES[r](S)
            S.export()
