"""The Free Peoples' men by hand (2026-12-23), each over his own Meshy model (references/meshy/coloni_<role>/, uomini.py;
design/pipeline-modelli.md 6.1): the militiaman, the lookout, the healer; their sheets
(references/concepts/coloni_<role>/) only check. The factions' palette keys (faction fazioni) and the neutral ones, flat,
the game's frame (front -Y); piece names are soldato.py PIECE_BONES prefixes; walnut brown is the palette's `boot`.

The poncho is four things: the trunk, a wide short sleeve over each arm (ARM.<side>.cape), and two cloths hanging before
and behind the legs (PONCHO), open at the sides as on the sheets, their folds read off the calco. The mark at play
distance (design/fazioni.md 3.1): a wide ultramarine trapezoid, its hem banded in pale periwinkle.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/coloni_soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/coloni_<role>.glb; soldato.py then binds it (ricette/coloni_<role>.toml)."""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
import soldati as SD                                               # noqa: E402
import uomini as U                                                 # noqa: E402
from soldati import hands, prism_x, box, strap, clear              # noqa: E402

U.use('fazioni')
SKELETON = {'miliziano': 'assets/models/soldier_recruit.glb', 'vedetta': 'assets/models/soldier_sniper.glb',
            'guaritore': 'assets/models/soldier_medic.glb'}
BLU, ORLO, NOCE = 'fblu', 'fpervinca', 'boot'
ROLES = {}


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


def lower(S):
    """The walnut trousers gathered over walnut boots with a dark sole, the seat."""
    U.trousers(S, NOCE, (0.88, 0.70, 0.52, 0.41, 0.34))
    U.boots(S, lambda r, k: 'rubber' if r == 4 else NOCE, top=0.345)
    U.seat(NOCE)


def trunk(S, zs=(0.96, 1.08, 1.20, 1.31, 1.39, 1.435), yb=0.24, yf=-0.20):
    """The poncho's trunk between the arms, on the calco."""
    xm = (0.20, 0.195, 0.195, 0.20, 0.185, 0.13)
    U.skin('TORSO', [S.ring(z, n=12, xm=x, yf=yf, yb=yb) for z, x in zip(zs, xm)], BLU)


def bag_strap(S, path, key=NOCE, w=0.05):
    """The bag's strap from the right shoulder across the chest: [(x, z)] on the calco's front."""
    P = [(-0.115, 0.05, 1.462), (-0.125, -0.045, 1.44)]
    P += [(x, U.side_y(S, abs(x), z, sides=(-1,)) - 0.012, z) for x, z in path]
    strap('STRAP.bag', P, w, 0.016, key)


@role
def build_miliziano(S):
    """The militiaman: the poncho to mid-thigh, a broad periwinkle band above its hem, its hood lying on the nape, a
    walnut flat cap with a short peak, khaki shirt sleeves, a walnut bag at the left hip."""
    lower(S)
    trunk(S)
    keys = lambda r, k: (BLU, BLU, ORLO, BLU)[r]
    U.drape(S, 'PONCHO.front', [(1.02, 0.19, 0, 1.02), (0.88, 0.215, 0, 0.88), (0.785, 0.238, 0, 0.785), (0.70, 0.25, 0, 0.70),
                                (0.628, 0.258, 0, 0.66)], keys)
    U.drape(S, 'PONCHO.back', [(1.02, 0.19, 0, 1.02), (0.88, 0.215, 0, 0.88), (0.785, 0.238, 0, 0.785), (0.70, 0.25, 0, 0.70),
                               (0.628, 0.258, 0, 0.66)], keys, back=True)
    U.cape(S, [(0.09, 1.455), (0.225, 1.405), (0.40, 1.105)], [(0.13, 1.12), (0.18, 1.04), (0.24, 0.935)], (0.10, 0.105), BLU)
    U.sleeve(S, 'canvas', ts=(0.72, 0.85, 1.0), inner=((0.45, 0.02), (0.58, 0.045)))
    hands(S)
    U.head(S, hair=NOCE)
    # the hood lying round the neck and on the nape, open in a V over the shirt
    U.skin('HOOD', [U.oval(1.375, 0.12, 0.105, 0.03, 10, 0.3), U.oval(1.425, 0.15, 0.13, 0.045, 10, 0.3),
                    U.oval(1.465, 0.135, 0.12, 0.045, 10, 0.3), U.oval(1.455, 0.08, 0.08, 0.02, 10, 0.3)], BLU)
    U.on_front(S, 'COLLAR.shirt', [(-0.034, 1.425), (0.034, 1.425), (0.0, 1.365)], 'canvas', out=0.03, t=0.03)
    # the flat cap on the calco: its band, the crown wide and soft, the peak
    U.skin('CAP', [U.oval(1.635, 0.105, 0.122, 0.005, 10, -0.05), S.ring(1.675, n=10, c=(0, 0.0), grow=0.006),
                   S.ring(1.72, n=10, c=(0, 0.0), grow=0.004), S.ring(1.76, n=10, c=(0, 0.0)),
                   U.oval(1.787, 0.045, 0.05, 0.0, 10)], NOCE)
    prism_x('CAP_PEAK', [(-0.09, 1.65), (-0.205, 1.638), (-0.207, 1.652), (-0.10, 1.685)], 0.0, 0.082, NOCE)
    prism_x('AMMO', [(-0.105, 0.745), (0.13, 0.745), (0.13, 0.96), (-0.105, 0.96)], 0.248, 0.042, NOCE)
    prism_x('AMMO.flap', [(-0.115, 0.86), (0.14, 0.86), (0.14, 0.973), (-0.115, 0.973)], 0.252, 0.048, NOCE)
    bag_strap(S, [(-0.11, 1.36), (-0.03, 1.24), (0.06, 1.12), (0.14, 1.01), (0.185, 0.95)])


@role
def build_vedetta(S):
    """The lookout: a shorter poncho whose hem hangs to a point, edged like its sleeves in periwinkle, bare forearms, a
    walnut kerchief knotted behind, the long spyglass case slung across the back."""
    lower(S)
    trunk(S)
    keys = lambda r, k: (BLU, BLU, ORLO)[r]
    rows = [(1.02, 0.19, 0, 1.02), (0.92, 0.225, 0.02, 0.92), (0.855, 0.245, 0.09, 0.84), (0.785, 0.26, 0.10, 0.80)]
    U.drape(S, 'PONCHO.front', rows, keys)
    U.drape(S, 'PONCHO.back', rows, keys, back=True)
    U.cape(S, [(0.09, 1.445), (0.225, 1.41), (0.407, 1.145)], [(0.13, 1.12), (0.18, 1.05), (0.24, 0.957)], (0.10, 0.11), BLU, hem=ORLO, band=0.22)
    U.sleeve(S, 'skin', ts=(0.72, 0.85, 1.0), k=0.9, inner=((0.45, 0.02), (0.58, 0.045)))
    hands(S)
    U.head(S, hair=NOCE, z=(1.525, 1.56, 1.60, 1.65), top=1.70)
    U.skin('HAT', [S.ring(1.652, n=10, c=(0, 0.0), xm=0.12, yb=0.13, grow=0.007), S.ring(1.70, n=10, c=(0, 0.0), xm=0.12, yb=0.13, grow=0.004),
                   S.ring(1.75, n=10, c=(0, 0.0), xm=0.12, yb=0.13), U.oval(1.787, 0.05, 0.06, 0.0, 10)], NOCE)
    prism_x('HAT.knot', [(0.10, 1.60), (0.155, 1.605), (0.16, 1.645), (0.10, 1.665)], 0.0, 0.028, NOCE)
    for sx in (1, -1):
        SD.prism('HAT.tail%d' % sx, [(0.012 * sx, 0.135, 1.63), (0.05 * sx, 0.135, 1.615), (0.075 * sx, 0.165, 1.47), (0.04 * sx, 0.17, 1.465)],
                 [(0.012 * sx, 0.155, 1.63), (0.05 * sx, 0.155, 1.615), (0.075 * sx, 0.18, 1.47), (0.04 * sx, 0.185, 1.465)], NOCE)
    # the case, light wood at both ends
    a, b = np.array([-0.228, 0.232, 1.545]), np.array([0.208, 0.222, 0.945])
    d = (b - a) / np.linalg.norm(b - a); u = np.cross(d, SD.EY); u /= np.linalg.norm(u); v = np.cross(d, u)
    rings = []
    for q, r in ((0.0, 0.052), (0.075, 0.052), (0.08, 0.045), (0.92, 0.041), (0.925, 0.047), (1.0, 0.047)):
        w = 2 * np.pi * (np.arange(8) + 0.5) / 8
        rings.append([tuple(a + (b - a) * q + (u * np.cos(k) + v * np.sin(k)) * r * SD.K8) for k in w])
    U.skin('PACK', rings, lambda r, k: 'flegno' if r in (0, 4) else NOCE)
    bag_strap(S, [(-0.115, 1.38), (-0.04, 1.27), (0.05, 1.16), (0.13, 1.07), (0.185, 1.02)])


@role
def build_guaritore(S):
    """The healer, unarmed: a plain blue poncho hanging to a point, a big white cross on its back, a periwinkle scarf
    wrapped as a turban and round the neck, khaki sleeves, walnut gloves, a big walnut bag at the left hip."""
    lower(S)
    trunk(S)
    rows = [(1.02, 0.19, 0, 1.02), (0.85, 0.205, 0.02, 0.85), (0.69, 0.222, 0.08, 0.72)]
    U.drape(S, 'PONCHO.front', rows, BLU)
    U.drape(S, 'PONCHO.back', rows, BLU, back=True)
    U.cape(S, [(0.09, 1.455), (0.215, 1.405), (0.352, 1.16)], [(0.13, 1.13), (0.17, 1.06), (0.205, 0.972)], (0.10, 0.105), BLU)
    U.sleeve(S, 'canvas', ts=(0.66, 0.82, 1.0), inner=((0.4, 0.02), (0.52, 0.045)))
    hands(S)
    U.recolour('HAND', NOCE)
    U.head(S, z=(1.505, 1.535, 1.575, 1.61), top=1.64)
    U.paint_back(('TORSO', 'PONCHO.back', 'ARM.L.cape', 'ARM.R.cape'), [((-0.05, 1.04), (0.05, 1.33)), ((-0.14, 1.135), (0.14, 1.235))], 'fgesso')
    # the scarf: the folds round the neck, the cloth down the sides of the face, the turban
    U.skin('HOOD', [U.oval(1.36, 0.115, 0.115, -0.005, 10, 0.25), U.oval(1.395, 0.163, 0.15, 0.01, 10, 0.25),
                    U.oval(1.45, 0.155, 0.14, 0.02, 10, 0.25), U.oval(1.495, 0.105, 0.10, 0.02, 10, 0.2)], ORLO)
    ang = [-48, -15, 20, 55, 90, 125, 160, 195, 228]
    U.sheet('HAT.sides', [S.ring(z, angles=ang, c=(0, 0.0), xm=0.13, yb=0.16, grow=0.014) for z in (1.47, 1.545, 1.60, 1.67)], ORLO)
    U.skin('HAT', [S.ring(1.632, n=10, c=(0, 0.0), xm=0.135, yb=0.16, grow=0.02), S.ring(1.69, n=10, c=(0, 0.0), grow=0.016),
                   S.ring(1.735, n=10, c=(0, 0.0), grow=0.002), U.oval(1.787, 0.045, 0.055, 0.0, 10)], ORLO)
    prism_x('AMMO', [(-0.125, 0.70), (0.155, 0.70), (0.155, 0.935), (-0.125, 0.935)], 0.262, 0.05, NOCE)
    prism_x('AMMO.flap', [(-0.137, 0.84), (0.167, 0.84), (0.167, 0.95), (-0.137, 0.95)], 0.266, 0.056, NOCE)
    box('AMMO.buckle', (0.31, 0.0, 0.80), (0.33, 0.04, 0.865), 'steel')
    bag_strap(S, [(-0.115, 1.36), (-0.03, 1.24), (0.06, 1.12), (0.14, 1.01), (0.19, 0.93)])


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = U.Uomo('coloni_' + r, SKELETON[r]).load()
            ROLES[r](S)
            S.export()
