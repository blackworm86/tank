"""The Horde's foot raiders by hand over their Meshy models (2026-12-21), the way our soldiers are made (soldati.py,
design/pipeline-modelli.md 6.1): Meshy's model in references/meshy/orda_<role>/ is the tracing (calco), scaled to
1.79 m and grounded; the game's skeleton in the mannequin's A-pose gives the limbs' lines; every piece is measured on
the calco and coloured with the Horde's palette keys (VC.<key>, faction orda), flat, in the game's frame (front -Y).
The sheet (references/concepts/orda_<role>/) only checks. Piece names are soldato.py PIECE_BONES prefixes.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/predoni.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/orda_<role>.glb; soldato.py then binds it (recipe ricette/orda_<role>.toml).
    ... -- misura <role> <z ...>     prints the calco's trunk sections at those heights."""
import os, sys, math
import numpy as np
import bmesh

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import soldati as SD                                               # noqa: E402
from soldati import (EX, EY, EZ, legs, arms, hands, boots, stack, prism_x, prism_y, box, strap, loft,  # noqa: E402
                     new_obj, col, clear)

C = SD.C
FACTION = 'orda'


def finish(o, me, bm, key):
    """soldati.finish with the Horde's palette (soldati's pieces call it through the module)."""
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    me.materials.append(C.colour_mat(key, FACTION))
    return o


SD.finish = finish


class Raider(SD.Soldier):
    """A raider role: its calco in references/meshy/orda_<role>/, the game's skeleton, the pieces (collection SOLDATO)."""

    def __init__(self, role, skeleton='assets/models/soldier_rifle.glb'):
        super().__init__(role, skeleton)
        self.id = 'orda_' + role


ROLES = {}


def role(fn):
    ROLES[fn.__name__.replace('build_', '')] = fn
    return fn


@role
def build_fuciliere(S):
    """The Horde rifleman (catalogo.toml orda_fuciliere), the other raiders' model: red shirt and trousers, a brown
    leather jacket open on the chest, rusty shoulder pads with steel spikes on both shoulders, a red bandana over the
    face, a shaved head with a tall yellow mohawk (the role's mark seen from above, L9), brown boots. Numbers read off
    the calco's sections (misura, 2026-12-21). Colours for the filter (first try in the game, 2026-12-21): the
    sheet's brown jacket made the Horde's rusty red leather (rred2, L* 40), so from above the man reads red, the
    faction's colour, not brown; the pads grey scrap plate (steel) with light spikes (bare), so they break the outline
    in a colour of their own. Numbers: the calco's sections (misura, 2026-12-21): the calco's body matches our rifleman's within 1 cm (neck 1.50 against
    1.51), the mohawk standing where our helmet does, to 1.81."""
    legs(S, key='hpants')
    # boots: the calco's sole y -0.15..0.135, the shaft only to 0.23 (y -0.045..0.135), the feet at x 0.145
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.23), (0.135, 0.23), (0.135, 0.12)],
          0.145, 0.068)
    stack('BELT', [(0.895, 0.188, -0.128, 0.165), (0.94, 0.188, -0.13, 0.168)], 'leather')
    box('BELT.buckle',(-0.035, -0.142, 0.898), (0.035, -0.126, 0.937), 'grey')
    # the leather jacket: its hem band at 0.88..0.93 over the belt's sides, the chest 0.20 across, deep to the back's
    # 0.19 at 1.2 (the calco measured inside |x| < 0.22, where the arms start at 1.10)
    stack('TORSO', [(0.875, 0.197, -0.136, 0.178), (0.93, 0.192, -0.131, 0.174), (1.05, 0.186, -0.129, 0.172),
                    (1.20, 0.20, -0.137, 0.19), (1.32, 0.21, -0.112, 0.186), (1.43, 0.16, -0.08, 0.14)], 'rred2')
    # the red shirt where the jacket hangs open: a band on the chest from the belt to the collar, widening upward as
    # the lapels part (front view: 0.10 across at the waist, 0.20 at the collar)
    loft('PATCH_CHEST', [(np.array([0.0, yf - 0.004, z]), EX, EY, w * math.sqrt(2), 0.006 * math.sqrt(2))
                         for z, w, yf in ((0.94, 0.05, -0.131), (1.05, 0.055, -0.129), (1.20, 0.07, -0.137),
                                          (1.32, 0.09, -0.112), (1.40, 0.10, -0.088))], 'hshirt', n=4)
    arms(S, key='rred2')
    hands(S)
    # the shaved head, bare to its crown at 1.735 (our soldiers' head under the helmet, closed at the top)
    # (first look, 2026-12-21: a skull no wider than the bandana read as one long capsule; the skull now stands out
    # over the bandana's top, and the bandana narrows at the neck to the calco's 0.077 at 1.50, between the chest and
    # the jaw)
    stack('HEAD', [(1.42, 0.055, -0.05, 0.06), (1.52, 0.08, -0.105, 0.075), (1.60, 0.10, -0.118, 0.10),
                   (1.65, 0.104, -0.113, 0.106), (1.70, 0.09, -0.097, 0.092), (1.735, 0.055, -0.058, 0.058),
                   (1.75, 0.02, -0.02, 0.02)], 'skin')
    # the red bandana over the neck, the mouth and the nose to 1.60, hanging in a point onto the chest over the collar
    # (the calco's front at y -0.15 at 1.40): a cone, not a tube as wide as the head
    stack('HOOD', [(1.375, 0.135, -0.155, 0.10), (1.45, 0.075, -0.115, 0.068), (1.50, 0.078, -0.122, 0.07),
                   (1.555, 0.092, -0.127, 0.085), (1.59, 0.097, -0.122, 0.095)], 'hshirt')
    # the mohawk: a fan of spikes along the skull's middle from the brow (y -0.17) over the crown (1.815) to the nape
    # (y 0.145); 11 cm across where the calco's is 5, so the filter keeps a yellow line from above (L9)
    prism_x('HAIR', [(-0.085, 1.69), (-0.17, 1.745), (-0.11, 1.752), (-0.10, 1.80), (-0.055, 1.772), (-0.02, 1.815),
                     (0.02, 1.782), (0.06, 1.80), (0.075, 1.757), (0.125, 1.757), (0.105, 1.712), (0.145, 1.66),
                     (0.115, 1.645), (0.10, 1.62), (0.085, 1.69), (0.05, 1.725), (0.0, 1.737), (-0.05, 1.725)],
            0.0, 0.055, 'rgiallo')
    # the rusty shoulder pads: the right one big (front view x -0.12..-0.30, z 1.24..1.48, over the back to y 0.19),
    # five steel spikes breaking his outline (catalogo: «piastra a spuntoni su una spalla»); the left one smaller, bare
    pads = {'R': ((1.24, 0.095, -0.10, 0.17, -0.225), (1.36, 0.10, -0.115, 0.19, -0.215),
                  (1.44, 0.08, -0.09, 0.16, -0.195), (1.48, 0.04, -0.05, 0.10, -0.17)),
            'L': ((1.27, 0.085, -0.095, 0.155, 0.21), (1.37, 0.09, -0.105, 0.17, 0.20),
                  (1.44, 0.07, -0.085, 0.145, 0.185), (1.47, 0.035, -0.045, 0.09, 0.165))}
    for side, rows in pads.items():
        stack('PATCH_SH.' + side, rows, 'steel')
    for k, (b, d, L) in enumerate((((-0.29, -0.02, 1.42), (-0.6, 0.0, 0.8), 0.11), ((-0.31, 0.03, 1.34), (-1.0, 0.0, 0.15), 0.11),
                                   ((-0.29, -0.06, 1.29), (-0.9, -0.3, -0.25), 0.09), ((-0.25, 0.10, 1.44), (-0.4, 0.4, 0.8), 0.10),
                                   ((-0.30, 0.11, 1.33), (-0.8, 0.55, 0.0), 0.09))):
        b = np.array(b); d = np.array(d) / np.linalg.norm(d)
        u = np.cross(d, EZ if abs(d[2]) < 0.9 else EX); u /= np.linalg.norm(u); v = np.cross(d, u)
        loft('PATCH_SH.R.spike%d' % k, [(b - d * 0.02, u, v, 0.03, 0.03), (b + d * L, u, v, 0.004, 0.004)], 'bare', n=6)


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            clear()
            S = Raider(r).load()
            ROLES[r](S)
            S.export()
    elif args and args[0] == 'misura':
        clear()
        S = Raider(args[1]).load()
        S.measure([float(z) for z in args[2:]])
