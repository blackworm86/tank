"""The Merchants' men by hand (2026-12-22, steps 120-122), on our soldiers' Meshy models as calchi, the way the Horde's
raiders are made (predoni.py, design/pipeline-modelli.md 6.1): the caravan guard on the rifleman's calco, the machine
gunner on the machine gunner's, the trader on the recruit's; their sheets (references/concepts/mercanti_<role>/) give
the clothes, the calco the body. Every piece in the Merchants' palette keys (VC.<key>, faction mercanti) and the
neutral ones, flat, in the game's frame (front -Y); piece names are soldato.py PIECE_BONES prefixes.

The long coats' stripes: six purple and six white round the body, broad and few (the one pattern the sheets allow),
each stripe its own piece of a twelve-sided loft, so the filter keeps them as bands (2 pixel blocks wide at 84 m). The
guard's and the machine gunner's wide flat hats are discs 46 cm across, the mark from above (L9); the trader's mark is
his tall hat and the big white satchel on his back.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/mercanti_<role>.glb; soldato.py then binds it (ricette/mercanti_<role>.toml)."""
import os, sys, math
import numpy as np
import bmesh

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import soldati as SD                                               # noqa: E402
import predoni as PR                                               # noqa: E402
from soldati import (EX, EY, EZ, legs, arms, hands, boots, stack, prism_x, box, strap, loft, new_obj, clear)  # noqa: E402
from predoni import front_panel, bare_head                         # noqa: E402

C = SD.C
FACTION = 'mercanti'
CALCO = {'guardia': 'fuciliere', 'mitragliere': 'mitragliere', 'mercante': 'recluta'}
SKELETON = {'guardia': 'assets/models/soldier_rifle.glb', 'mitragliere': 'assets/models/soldier_mg.glb',
            'mercante': 'assets/models/soldier_recruit.glb'}


def finish(o, me, bm, key):
    """soldati.finish with the Merchants' palette (the pieces call it through the module)."""
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat(key, FACTION))
    return o


SD.finish = finish
PR.finish = finish


class Merchant(SD.Soldier):
    """A Merchant role on one of our soldiers' calchi (references/meshy/soldato_<calco>/)."""

    def __init__(self, role):
        super().__init__(CALCO[role], SKELETON[role])
        self.calco_id = self.id                                    # soldato_<calco>: where its Meshy model is
        self.id = 'mercanti_' + role

    def meshy_path(self):
        saved, self.id = self.id, self.calco_id
        try:
            return super().meshy_path()
        finally:
            self.id = saved


ROLES = {}


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


def striped(name, rows, keys=('mviola', 'mtela'), n=12):
    """A trunk-like loft of horizontal `n`-sided rings, rows [(z, half_x, y_front, y_back[, x0])] as soldati.stack, cut
    into vertical stripes: each side of the rings its own piece (`name`.s<k>), the keys taking turns round the body."""
    K = 1.0 / math.cos(math.pi / n)
    rings = []
    for r in rows:
        z, xh, yf, yb = r[:4]
        x0 = r[4] if len(r) > 4 else 0.0
        c = np.array([x0, (yf + yb) / 2, z])
        rings.append([tuple(c + EX * xh * K * math.cos(2 * math.pi * k / n) + EY * (yb - yf) / 2 * K * math.sin(2 * math.pi * k / n))
                      for k in range(n)])
    for k in range(n):
        o, me = new_obj('%s.s%02d' % (name, k))
        bm = bmesh.new()
        cols = [[bm.verts.new(r[k]), bm.verts.new(r[(k + 1) % n])] for r in rings]
        for a, b in zip(cols, cols[1:]):
            bm.faces.new([a[0], a[1], b[1], b[0]])
        top = bm.verts.new(tuple(np.mean(rings[-1], axis=0)))
        bot = bm.verts.new(tuple(np.mean(rings[0], axis=0)))
        bm.faces.new([cols[-1][0], cols[-1][1], top])
        bm.faces.new([cols[0][1], cols[0][0], bot])
        finish(o, me, bm, keys[k % len(keys)])


def wide_hat(crown_top=1.84, brim=0.23):
    """The guards' hat: a flat round brim a disc 46 cm across at the brow, a low crown, a white band round it; purple,
    not the sheet's dark plum, which the filter lost on the dark body (first look at 35 m, 2026-12-22)."""
    stack('HAT_BRIM', [(1.665, brim, -brim, brim), (1.69, brim, -brim, brim)], 'mviola', n=12)
    stack('HAT', [(1.68, 0.112, -0.118, 0.118), (crown_top - 0.03, 0.104, -0.11, 0.11), (crown_top, 0.085, -0.09, 0.09)],
          'mviola', n=10)
    stack('HAT_BAND', [(1.69, 0.117, -0.123, 0.123), (1.735, 0.113, -0.119, 0.119)], 'mtela', n=10)


def coat_tails(rows, keys=('mviola', 'mtela')):
    """The coat's skirt to the knees cut in two, one round each thigh (so the legs carry it, as the Horde biker's):
    rows [(z, half_x, y_front, y_back, x_centre)] for the left tail, mirrored for the right."""
    for side, sx in (('L', 1), ('R', -1)):
        striped('COATTAIL.' + side, [(z, xh, yf, yb, x0 * sx) for z, xh, yf, yb, x0 in rows], keys, n=8)


@role
def build_guardia(S):
    """The caravan guard (catalogo.toml mercanti_guardia) on the rifleman's calco: a striped duster to the knees, open
    over a plain flat steel plate on the chest, the wide flat hat, dark plum trousers and boots, a small steel box pack.
    The trunk's numbers are the rifleman's (predoni.build_fuciliere: the calco's sections), a centimetre out for the
    coat's cloth; the tails the biker's."""
    legs(S, key='mporpora')
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.30), (0.135, 0.30), (0.135, 0.12)],
          0.145, 0.07, key='mporpora')
    striped('TORSO', [(0.86, 0.207, -0.146, 0.188), (0.93, 0.202, -0.141, 0.184), (1.05, 0.196, -0.139, 0.182),
                      (1.20, 0.21, -0.147, 0.20), (1.32, 0.22, -0.122, 0.196), (1.43, 0.165, -0.09, 0.15)])
    coat_tails([(0.92, 0.106, -0.158, 0.176, 0.112), (0.75, 0.108, -0.168, 0.184, 0.128),
                (0.58, 0.11, -0.17, 0.188, 0.135), (0.47, 0.112, -0.17, 0.19, 0.138)])
    stack('BELT', [(0.915, 0.212, -0.152, 0.19), (0.955, 0.212, -0.152, 0.19)], 'mporpora')
    # the steel plate on the chest: flat, polished, out over the coat's front
    front_panel('VEST', [(1.02, 0.13, -0.158), (1.16, 0.15, -0.165), (1.30, 0.145, -0.148), (1.39, 0.12, -0.12)],
                'steel', t=0.03)
    arms(S, key='mviola', k=1.06)
    hands(S)
    bare_head(S, top=1.73)
    stack('HAIR', [(1.58, 0.092, -0.02, 0.105), (1.67, 0.1, -0.06, 0.112)], 'boot')
    wide_hat()
    prism_x('PACK', [(0.17, 1.04), (0.31, 1.06), (0.31, 1.36), (0.17, 1.38)], 0.0, 0.13, 'steel')
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.18, 1.37), (0.13 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.10, 1.40)], 0.045, 0.012, 'mporpora', normal=(0, 0, 1))


@role
def build_mitragliere(S):
    """The Merchants' machine gunner (catalogo.toml mercanti_mitragliere) on our machine gunner's calco, broad and
    heavy: the striped duster open over a thick padded dark plum vest that widens the body, the guards' wide hat, a
    big steel ammunition bag on the right hip, a big steel box pack on the back. Trunk numbers: our machine gunner's
    (soldati.build_mitragliere, the calco's sections), the coat over them."""
    legs(S, key='mporpora', k=1.05)
    boots(S, [(0.145, 0.0), (-0.155, 0.0), (-0.16, 0.06), (-0.075, 0.11), (-0.05, 0.30), (0.15, 0.30), (0.15, 0.12)],
          0.15, 0.07, key='mporpora')
    striped('TORSO', [(0.80, 0.205, -0.145, 0.16), (0.92, 0.20, -0.14, 0.16), (1.05, 0.20, -0.155, 0.17),
                      (1.22, 0.215, -0.165, 0.175), (1.34, 0.225, -0.145, 0.16), (1.43, 0.17, -0.085, 0.12)])
    coat_tails([(0.86, 0.11, -0.15, 0.168, 0.112), (0.72, 0.112, -0.16, 0.178, 0.128),
                (0.58, 0.114, -0.164, 0.184, 0.136), (0.47, 0.116, -0.164, 0.186, 0.14)])
    # the padded vest: thick, wide, where the coat hangs open on the chest and the belly
    front_panel('VEST', [(0.90, 0.15, -0.165), (1.05, 0.17, -0.18), (1.22, 0.18, -0.19), (1.34, 0.17, -0.17),
                         (1.41, 0.13, -0.13)], 'mporpora', t=0.05)
    stack('BELT', [(0.93, 0.208, -0.17, 0.168), (0.99, 0.207, -0.172, 0.172)], 'mporpora')
    arms(S, key='mviola', k=1.06)
    hands(S)
    bare_head(S, top=1.73)
    stack('HAIR', [(1.58, 0.092, -0.02, 0.105), (1.67, 0.1, -0.06, 0.112)], 'boot')
    wide_hat()
    box('AMMO', (-0.34, -0.10, 0.74), (-0.20, 0.20, 1.00), 'steel')
    prism_x('PACK', [(0.13, 1.00), (0.32, 1.03), (0.335, 1.33), (0.30, 1.44), (0.13, 1.44)], 0.0, 0.165, 'steel')
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.16, 1.40), (0.13 * sx, 0.05, 1.455),
                                                     (0.13 * sx, -0.11, 1.41)], 0.05, 0.012, 'mporpora', normal=(0, 0, 1))


@role
def build_mercante(S):
    """The trader (catalogo.toml mercanti_mercante) on the recruit's calco, unarmed: a long purple frock coat to the
    knees over a white waistcoat, a big brass coin on a chain on his chest, a tall dark plum stovepipe hat, dark plum
    trousers and brown polished boots, a big flat white canvas satchel on his back (his mark from above and behind).
    Trunk numbers: the recruit's (soldati.build_recluta, the calco's sections)."""
    legs(S, key='mporpora')
    boots(S, [(0.13, 0.0), (-0.145, 0.0), (-0.15, 0.06), (-0.07, 0.11), (-0.04, 0.24), (0.145, 0.24), (0.14, 0.12)],
          0.155, 0.07, key='boot')
    stack('TORSO', [(0.84, 0.212, -0.142, 0.188), (0.92, 0.205, -0.138, 0.185), (1.02, 0.19, -0.137, 0.174),
                    (1.20, 0.20, -0.133, 0.18), (1.32, 0.212, -0.105, 0.176), (1.43, 0.165, -0.062, 0.127)], 'mviola')
    for side, sx in (('L', 1), ('R', -1)):
        stack('COATTAIL.' + side, [(0.90, 0.108, -0.15, 0.19, 0.115 * sx), (0.72, 0.11, -0.16, 0.20, 0.13 * sx),
                                   (0.55, 0.112, -0.162, 0.205, 0.137 * sx), (0.46, 0.114, -0.162, 0.207, 0.14 * sx)],
              'mviola')
    # the white waistcoat where the coat is open, the lapels turned back over it
    front_panel('PATCH_CHEST', [(0.90, 0.07, -0.148), (1.02, 0.085, -0.146), (1.20, 0.095, -0.142),
                                (1.32, 0.09, -0.114), (1.38, 0.07, -0.09)], 'mtela', t=0.014)
    for sx in (1, -1):
        box('COLLAR.' + ('L' if sx > 0 else 'R'), (min(0.08 * sx, 0.15 * sx), -0.15, 1.22),
            (max(0.08 * sx, 0.15 * sx), -0.135, 1.40), 'mviola')
    # the brass coin on its chain: a disc 13 cm across on the waistcoat, the chain round the neck
    loft('PATCH_CHEST.coin', [(np.array([0.0, -0.152, 1.17]), EX, EZ, 0.068, 0.068),
                              (np.array([0.0, -0.172, 1.17]), EX, EZ, 0.068, 0.068)], 'brass', n=10)
    for sx in (1, -1):
        strap('STRAP.chain' + ('L' if sx > 0 else 'R'), [(0.0, -0.165, 1.235), (0.05 * sx, -0.135, 1.33),
                                                         (0.075 * sx, -0.07, 1.42)], 0.025, 0.01, 'brass', normal=(0, -1, 0))
    arms(S, key='mviola', k=1.04)
    hands(S)
    bare_head(S, top=1.73)
    stack('HAIR', [(1.58, 0.092, -0.02, 0.105), (1.67, 0.1, -0.06, 0.112)], 'boot')
    # the stovepipe hat: a narrow brim at the brow, the crown 25 cm tall, a purple band
    stack('HAT_BRIM', [(1.665, 0.15, -0.16, 0.15), (1.685, 0.15, -0.16, 0.15)], 'mporpora', n=10)
    stack('HAT', [(1.675, 0.104, -0.112, 0.11), (1.93, 0.104, -0.112, 0.11)], 'mporpora', n=10)
    stack('HAT_BAND', [(1.685, 0.109, -0.117, 0.115), (1.73, 0.109, -0.117, 0.115)], 'mviola', n=10)
    # the big flat white satchel on his back on two white straps: from above a white rectangle 0.56 by 0.2
    prism_x('PACK', [(0.15, 0.96), (0.35, 0.98), (0.36, 1.40), (0.15, 1.44)], 0.0, 0.28, 'mtela')
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.11 * sx, 0.17, 1.40), (0.12 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.10, 1.38)], 0.045, 0.012, 'mtela', normal=(0, 0, 1))


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = Merchant(r).load()
            ROLES[r](S)
            S.export()
