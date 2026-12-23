"""The Merchants' men by hand (2026-12-23), each over his own Meshy model (references/meshy/mercanti_<role>/, uomini.py;
design/pipeline-modelli.md 6.1): the caravan guard, the machine gunner, the trader; their sheets
(references/concepts/mercanti_<role>/) only check. The Merchants' palette keys (faction mercanti) and the neutral ones,
flat, the game's frame (front -Y); piece names are soldato.py PIECE_BONES prefixes.

The long coat is one closed trunk and two open skirts hanging from the waist, one a leg, split at the middle of the back:
in front the trousers show, as on the sheets. The stripes are sides of the rings themselves, their corner angles read
off the calco's texture: from each front edge purple, white, purple over the side, white, purple, white in the middle
of the back. Seen from above the guards are a wide dark hat with a white band, the trader a tall hat and a wide white
satchel.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/mercanti_<role>.glb; soldato.py then binds it (ricette/mercanti_<role>.toml)."""
import os, sys, math
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import soldati as SD                                               # noqa: E402
import uomini as U                                                 # noqa: E402
from soldati import EX, EZ, hands, prism_x, box, strap, loft, clear  # noqa: E402

U.use('mercanti')
SKELETON = {'guardia': 'assets/models/soldier_rifle.glb', 'mitragliere': 'assets/models/soldier_mg.glb',
            'mercante': 'assets/models/soldier_recruit.glb'}
HEIGHT = {'guardia': 1.79, 'mitragliere': 1.79, 'mercante': 1.86}          # the trader's tall hat stands over the others'
# the coat's purple (and the hats'), its white, the plum of trousers, boots and vest: lighter than the sheets', so the
# men read at 84 m under the filter (the director, 2026-12-23: «Versione 2»)
P, W, PLUM = 'mviola', 'mtela', 'mprugna'
ROLES = {}


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


# the corners of the coat's rings, the left half: from +x round to the back, and from the front edge round to +x
# (the white stripes wider than the calco's, to read at 84 m under the filter: the director, 2026-12-23)
SKIRT = ((0, 15, 48, 66), (293, 311, 342))
CHEST = ((8, 28, 54, 70), (293, 311, 354))


def coat(S, stripes=True, front='rubber', hem=0.46, cut=0.53, vent=0.0, yf=-0.13):
    """The trunk of the coat and its two skirts on the calco. `front`: the key of what shows between the coat's edges;
    `cut` the
    height the hem's ring is read at, over the calco's own ragged edge; `vent`: how far (m) the back seam opens at the hem; `yf` how far forward the trunk goes under a plate."""
    half = [P, W, P, W] if stripes else [P] * 4                       # from +x to the middle of the back
    fore = [P, W, P] if stripes else [P] * 3                          # from the front edge to +x
    keys = half + half[::-1] + fore[::-1] + [front, front] + fore
    lo, hi = U.mirrored(*SKIRT), U.mirrored(*CHEST)
    rings = [S.ring(0.96, angles=lo, xm=0.20, yf=yf, yb=0.15), S.ring(1.08, angles=lo, xm=0.187, yf=yf, yb=0.14),
             S.ring(1.20, angles=lo, xm=0.195, yf=yf, yb=0.145), S.ring(1.30, angles=hi, xm=0.21, yf=yf + 0.01, yb=0.145),
             S.ring(1.38, angles=hi, xm=0.195, yf=yf + 0.035, yb=0.14), S.ring(1.44, angles=hi, xm=0.145, yf=-0.07, yb=0.11)]
    U.skin('TORSO', rings, keys)
    ang = [306, *SKIRT[1][1:], *SKIRT[0], 90]
    rows = []
    for z, edge in ((0.985, 292), (0.80, 295), (0.66, 300), (hem, 305)):
        q = S.ring(max(z, cut), angles=ang, xm=0.265, yf=-0.24, yb=0.24, grow=0.014 if z < 0.9 else 0.008)
        ex, ey = q[0][0], q[0][1]
        q[0] = ((0.02 - ey) * math.tan(math.radians(edge - 270)), ey, 0)
        q[-1] = (vent * max(0.0, (0.72 - z) / (0.72 - hem)), q[-2][1] + 0.008 if vent else q[-1][1], 0)
        # the hem hangs lower in front than behind
        dz = 0.022 if z == hem else 0.0
        rows.append([(x, y, z + dz * (1 + math.sin(math.radians(a)))) for (x, y, _), a in zip(q, ang)])
    for side, sx in (('L', 1), ('R', -1)):
        U.sheet('COATTAIL.' + side, [[(x * sx, y, z) for x, y, z in r] for r in rows], fore + half,
                inside=PLUM, t=0.026)
    # the trousers' seat and belly between the skirts
    U.seat(PLUM)


def collar(S, key=P, shirt='rubber', z=(1.405, 1.485)):
    """The coat's turned-up collar round the neck, open in front, and the shirt's neck inside it."""
    ang = [-52, -20, 20, 55, 90, 125, 160, 200, 232]
    lo = [(0.142 * math.cos(math.radians(a)), 0.02 + 0.118 * math.sin(math.radians(a)), z[0]) for a in ang]
    hi = [(0.092 * math.cos(math.radians(a)), 0.012 + 0.092 * math.sin(math.radians(a)),
           z[1] - 0.03 * max(0.0, -math.sin(math.radians(a)))) for a in ang]
    U.sheet('COLLAR.coat', [lo, hi], key, t=0.012)
    U.skin('COLLAR.shirt', [U.oval(1.37, 0.085, 0.07, -0.02, n=8), U.oval(1.455, 0.066, 0.062, 0.0, n=8)], shirt)


def coat_sleeves(S, stripes=True, shirt=None):
    """Sleeves on the calco's arms, a broad white stripe down the front and the back, a plain turned cuff; `shirt` the key of
    the shirt's edge under the cuff."""
    def keys(side):
        def at(r, k):
            if shirt and r == 7:
                return shirt
            return W if stripes and k in (2, 3, 6, 7) and r < 5 else P
        return at
    U.sleeve(S, keys, ts=(0.0, 0.1, 0.3, 0.5, 0.58, 0.80, 0.82, 0.95, 1.0) if shirt else
             (0.0, 0.1, 0.3, 0.5, 0.58, 0.80, 0.82, 1.0))


def face(S):
    U.head(S, hair='boot')


def wide_hat(S):
    """The guards' hat: a flat brim 58 cm across, tipped back as the calco's, a low crown, a white band."""
    z, s, yc, rx, ry = U.brim(S, 1.56, 0.24)
    n = 14
    U.skin('HAT_BRIM', [U.oval(z + 0.004, 0.10, 0.115, 0.0, n, s), U.oval(z - 0.008, rx, ry, yc, n, s),
                        U.oval(z + 0.008, rx, ry, yc, n, s), U.oval(z + 0.03, 0.12, 0.14, -0.005, n, s)], P)
    c = [(z + 0.012, 0.124, 0.147), (z + 0.072, 0.104, 0.126), (z + 0.118, 0.088, 0.106), (z + 0.135, 0.06, 0.075)]
    U.skin('HAT', [U.oval(q, a, b, -0.005, 10, s * k) for (q, a, b), k in zip(c, (1, 0.8, 0.3, 0.1))],
           lambda r, k: W if r <= 1 else P)


def pack(S, w=0.15, y=(0.13, 0.295), z=(1.04, 1.41), key='mferro', flap=0.52):
    """The back pack with its flap, sizes off the calco."""
    y0, y1 = y; a, b = z
    prism_x('PACK', [(y0, a + 0.01), (y1 - 0.03, a), (y1, a + 0.04), (y1 - 0.006, b - 0.06), (y1 - 0.04, b), (y0, b)], 0.0, w, key)
    f = a + (b - a) * flap
    prism_x('FLAP', [(y1 - 0.02, f + 0.012), (y1 + 0.024, f), (y1 + 0.018, b - 0.055), (y1 - 0.04, b + 0.012), (y0, b + 0.012),
                     (y0, b - 0.02)], 0.0, w * 0.93, key)


def shoulder_straps(S, x=0.12, key=PLUM, w=0.04, down=1.34):
    for side, sx in (('L', 1), ('R', -1)):
        strap('STRAP.' + side, [(x * sx, 0.15, 1.39), (x * sx, 0.06, 1.452), (x * sx, -0.03, 1.445),
                                (x * sx, U.front_y(S, x, down) + 0.0, down)], w, 0.014, key, normal=(0, 0, 1))


def belt(S, front_z=(0.925, 0.965)):
    """The belt over the trousers, its flat grey buckle, seen between the coat's edges."""
    a, b = front_z
    U.skin('BELT.b', [U.oval(a, 0.16, 0.121, -0.013, n=10), U.oval(b, 0.16, 0.121, -0.013, n=10)], 'rubber')
    box('BELT.k', (-0.032, -0.145, a - 0.004), (0.032, -0.125, b + 0.004), 'mferro')


@role
def build_guardia(S):
    """The caravan guard: the striped coat to the knees open over plum trousers, one big flat grey steel plate from
    the collar to the belt held by a dark strap round the ribs, a grey pack, the wide flat hat."""
    U.trousers(S, PLUM, ((0.86, -0.04), (0.70, -0.058), (0.60, -0.02), 0.50, 0.41, 0.33, 0.285))
    U.boots(S, PLUM)
    coat(S)
    collar(S)
    belt(S)
    ring = [(x * 1.03, y * 1.03, z) for x, y, z in S.ring(1.075, n=12, xm=0.187, yf=-0.13, yb=0.14)]
    U.skin('BELT.rib', [ring, [(x, y, 1.115) for x, y, _ in ring]], 'rubber')
    U.panel('VEST', [(0.975, 0.105, -0.166), (1.02, 0.152, -0.168), (1.17, 0.162, -0.163), (1.30, 0.142, -0.143),
                     (1.375, 0.112, -0.115)], 'mferro', bulge=0.038, t=0.03)
    coat_sleeves(S)
    hands(S)
    face(S)
    wide_hat(S)
    pack(S)


@role
def build_mitragliere(S):
    """The machine gunner: the guard's coat and hat, a thick padded plum vest that widens him in place of the
    plate, dark straps and belt, a grey ammunition pouch at the right hip."""
    U.trousers(S, PLUM, ((0.86, -0.04), (0.70, -0.058), (0.60, -0.02), 0.50, 0.41, 0.33, 0.285))
    U.boots(S, PLUM)
    coat(S)
    collar(S)
    belt(S)
    ring = S.ring(1.0, n=12, xm=0.18, yf=-0.13, yb=0.14, grow=0.024)
    U.skin('BELT.coat', [[(x, y, 0.975) for x, y, _ in ring], [(x, y, 1.015) for x, y, _ in ring]], PLUM)
    U.panel('VEST', [(0.955, 0.13, -0.196), (1.0, 0.192, -0.204), (1.18, 0.20, -0.196), (1.29, 0.165, -0.168),
                     (1.405, 0.128, -0.125)], PLUM, bulge=0.055, t=0.055)
    for side, sx in (('L', 1), ('R', -1)):                             # the vest's side tabs round to the back
        prism_x('VEST.%s' % side, [(-0.09, 1.075), (0.11, 1.075), (0.11, 1.14), (-0.09, 1.14)], 0.186 * sx, 0.014, PLUM)
    coat_sleeves(S)
    hands(S)
    face(S)
    wide_hat(S)
    shoulder_straps(S)
    pack(S, w=0.15)
    # the pouch at his right hip: the calco's x -0.20..-0.29, y -0.13..0.03, z 0.79..1.0, its flap
    prism_x('AMMO', [(-0.125, 0.80), (0.035, 0.80), (0.035, 0.985), (-0.125, 0.985)], -0.243, 0.042, 'mferro')
    prism_x('AMMO.flap', [(-0.137, 0.90), (0.045, 0.90), (0.045, 0.998), (-0.137, 0.998)], -0.245, 0.048, 'mferro')


@role
def build_mercante(S):
    """The trader, unarmed: a plain purple frock coat, open, its vent behind, over a white waistcoat ending in two points;
    a brass coin on a chain, a tall plum hat, white straps and a wide white satchel, brown shoes."""
    U.trousers(S, PLUM, ((0.86, -0.03), (0.68, -0.042), 0.50, 0.36, 0.22, 0.095))
    U.boots(S, 'boot', shoe=True)
    coat(S, stripes=False, front='mtela', hem=0.485, cut=0.60, vent=0.035, yf=-0.20)
    collar(S, shirt='mtela', z=(1.405, 1.478))
    U.on_front(S, 'BELT.points', [(-0.075, 1.0), (-0.068, 0.945), (-0.036, 0.905), (0.0, 0.94), (0.036, 0.905), (0.068, 0.945),
                                  (0.075, 1.0)], 'mtela', out=0.006, t=0.03)
    for side, sx in (('L', 1), ('R', -1)):                             # the lapels turned back over the coat
        U.on_front(S, 'COLLAR.' + side, [(0.052 * sx, 1.43), (0.098 * sx, 1.415), (0.128 * sx, 1.345), (0.104 * sx, 1.32),
                                         (0.062 * sx, 1.10)], P, out=0.014, t=0.03)
    # the coin 9 cm across on the waistcoat, its chain round the neck
    yc = U.front_y(S, 0.0, 1.24)
    loft('PATCH_CHEST.coin', [(np.array([0.0, yc - 0.028, 1.245]), EX, EZ, 0.047, 0.047),
                              (np.array([0.0, yc - 0.004, 1.245]), EX, EZ, 0.047, 0.047)], 'brass', n=10)
    for side, sx in (('L', 1), ('R', -1)):
        strap('PATCH_CHEST.chain' + side, [(0.0, yc - 0.016, 1.285), (0.042 * sx, U.front_y(S, 0.042, 1.345) - 0.012, 1.345),
                                           (0.066 * sx, -0.045, 1.435)], 0.024, 0.012, 'brass', normal=(0, -1, 0))
    coat_sleeves(S, stripes=False, shirt=W)
    hands(S)
    face(S)
    tall_hat(S)
    pack(S, w=0.195, y=(0.13, 0.29), z=(1.05, 1.39), key='mtela', flap=0.42)
    for side, sx in (('L', 1), ('R', -1)):
        strap('STRAP.' + side, [(0.115 * sx, 0.16, 1.38), (0.122 * sx, 0.06, 1.455), (0.13 * sx, -0.035, 1.445),
                                (0.138 * sx, U.front_y(S, 0.138, 1.35) - 0.006, 1.35)], 0.042, 0.014, W, normal=(0, 0, 1))
        strap('STRAP.%s.front' % side, [(0.138 * sx, U.front_y(S, 0.138, 1.36) - 0.006, 1.36),
                                        (0.15 * sx, U.front_y(S, 0.15, 1.24) - 0.006, 1.24), (0.172 * sx, -0.055, 1.13),
                                        (0.186 * sx, 0.01, 1.08)], 0.04, 0.014, W, normal=(0.45 * sx, -1, 0))


def tall_hat(S):
    """The trader's top hat: the brim's sides curled up, the crown a little wider at the top and tipped back."""
    n = 12
    z, s = 1.655, -0.05
    curl = lambda r: [(x, y, q + 0.45 * max(0.0, abs(x) - 0.09)) for x, y, q in r]
    U.skin('HAT_BRIM', [U.oval(z - 0.006, 0.10, 0.115, -0.005, n, s), curl(U.oval(z - 0.004, 0.146, 0.172, -0.008, n, s)),
                        curl(U.oval(z + 0.012, 0.146, 0.172, -0.008, n, s)), U.oval(z + 0.012, 0.112, 0.128, -0.008, n, s)],
           P)
    U.skin('HAT', [U.oval(z + 0.004, 0.108, 0.124, -0.008, n, s), U.oval(z + 0.06, 0.104, 0.12, -0.003, n, s),
                   U.oval(1.846, 0.113, 0.127, 0.012, n, -0.14)], P)


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = U.Uomo('mercanti_' + r, SKELETON[r], HEIGHT[r]).load()
            ROLES[r](S)
            S.export()
