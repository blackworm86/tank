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
                     new_obj, col, clear, fringe, limb_fringe)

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


def off_nape(scarf):
    """The red scarf stood 2.6 cm further out from the neck's middle round the nape and the sides, where it lay on the
    skin and the skin came through (up to 4 mm, 2026-12-23); its front stays."""
    for v in scarf.data.vertices:
        if v.co.y > -0.03:
            k = 1 + 0.026 / max(0.05, math.hypot(v.co.x, v.co.y)); v.co.x *= k; v.co.y *= k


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
    off_nape(stack('HOOD', [(1.375, 0.135, -0.155, 0.10), (1.45, 0.075, -0.115, 0.068), (1.50, 0.078, -0.122, 0.07),
                            (1.555, 0.092, -0.127, 0.085), (1.59, 0.097, -0.122, 0.095)], 'hshirt'))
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


def neck(S, key='skin'):
    """The neck alone, under a helmet or a cap that hides the head (our soldiers' head rings below the helmet)."""
    stack('HEAD', [(1.42, 0.055, -0.05, 0.06), (1.52, 0.08, -0.105, 0.075), (1.60, 0.096, -0.114, 0.095),
                   (1.66, 0.094, -0.108, 0.098)], key)


def bare_head(S, top=1.75):
    """The rifleman's skull, its crown at `top`."""
    k = top - 1.75
    stack('HEAD', [(1.42, 0.055, -0.05, 0.06), (1.52, 0.08, -0.105, 0.075), (1.60, 0.10, -0.118, 0.10),
                   (1.65 + k, 0.104, -0.113, 0.106), (1.70 + k, 0.09, -0.097, 0.092), (1.735 + k, 0.055, -0.058, 0.058),
                   (1.75 + k, 0.02, -0.02, 0.02)], 'skin')


def bandana(S):
    """The rifleman's red bandana over the nose, narrow at the neck, its point on the chest."""
    off_nape(stack('HOOD', [(1.375, 0.135, -0.155, 0.10), (1.45, 0.075, -0.115, 0.068), (1.50, 0.078, -0.122, 0.07),
                            (1.555, 0.092, -0.127, 0.085), (1.59, 0.097, -0.122, 0.095)], 'hshirt'))


def front_panel(name, rows, key, t=0.012):
    """A thin panel on the chest following its front: rows [(z, half_w, y_front)] (an open jacket's shirt, a plate)."""
    loft(name, [(np.array([0.0, yf - t / 2, z]), EX, EY, w * math.sqrt(2), t / 2 * math.sqrt(2))
                for z, w, yf in rows], key, n=4)


def spike(name, base, d, L, r=0.03, key='bare'):
    """A cone from `base` along d, L long (a pad's spike)."""
    b = np.array(base, float); d = np.array(d, float) / np.linalg.norm(d)
    u = np.cross(d, EZ if abs(d[2]) < 0.9 else EX); u /= np.linalg.norm(u); v = np.cross(d, u)
    loft(name, [(b - d * 0.02, u, v, r, r), (b + d * L, u, v, 0.004, 0.004)], key, n=6)


def pad(side, rows, key='steel'):
    """A scrap shoulder pad: a dome of rings (z, half_x, y_front, y_back, x_centre)."""
    stack('PATCH_SH.' + side, rows, key)


PAD_R = ((1.24, 0.095, -0.10, 0.17, -0.225), (1.36, 0.10, -0.115, 0.19, -0.215), (1.44, 0.08, -0.09, 0.16, -0.195),
         (1.48, 0.04, -0.05, 0.10, -0.17))


def mirror(rows):
    return tuple((z, hx, yf, yb, -x0) for z, hx, yf, yb, x0 in rows)


def rocket_h(name, x, y, z0, z1, r=0.045, tube='steel', head='rust'):
    """A spare rocket standing in a sack (soldati.rocket in the Horde's colours): a steel tube with four fins, a
    rust-red warhead to a point at z1 (catalogo: «testate rosso ruggine»)."""
    zt = z0 + (z1 - z0) * 0.5
    stack(name + '_TUBE', [(z0, r * 0.55, y - r * 0.55, y + r * 0.55, x), (zt, r * 0.55, y - r * 0.55, y + r * 0.55, x)],
          tube)
    for k, (dx, dy) in enumerate(((1, 0), (0, 1), (-1, 0), (0, -1))):
        a, b = r * 0.5, r * 1.2
        prof = [(0, z0), (b, z0), (b * 0.5, z0 + 0.08), (0, z0 + 0.10)]
        if dx:
            prism_y('%s_FIN%d' % (name, k), [(x + dx * (a + p), q) for p, q in prof], y, 0.004, tube)
        else:
            prism_x('%s_FIN%d' % (name, k), [(y + dy * (a + p), q) for p, q in prof], x, 0.004, tube)
    h = z1 - zt
    stack(name + '_HEAD', [(zt, r * 0.75, y - r * 0.75, y + r * 0.75, x), (zt + h * 0.3, r, y - r, y + r, x),
                           (zt + h * 0.7, r * 0.7, y - r * 0.7, y + r * 0.7, x), (z1, 0.004, y - 0.004, y + 0.004, x)],
          head)


def straps(S, yf, key='leather'):
    for sx in (1, -1):
        strap('STRAP.' + ('L' if sx > 0 else 'R'), [(0.12 * sx, 0.16, 1.38), (0.13 * sx, 0.05, 1.445),
                                                     (0.13 * sx, -0.09, 1.40), (0.14 * sx, yf, 1.30)],
              0.045, 0.012, key, normal=(0, 0, 1))


@role
def build_straccione(S):
    """The rabble (catalogo.toml orda_straccione): the thinnest raider, bareheaded with long dark hair, bare arms, a
    ragged red tunic with brown rags hanging from a brown sash, torn red trousers, wrapped feet; nothing on his back,
    a red band on his left arm. Numbers read off the calco's sections (misura, 2026-12-21): the tunic 0.35 across at
    the waist, the hair to 1.80 and down the nape to 1.45."""
    legs(S, key='hpants')
    boots(S, [(0.125, 0.0), (-0.145, 0.0), (-0.15, 0.05), (-0.06, 0.09), (-0.04, 0.22), (0.125, 0.22), (0.125, 0.1)],
          0.145, 0.064, key='leather')
    stack('TORSO', [(0.78, 0.205, -0.122, 0.17), (0.90, 0.19, -0.119, 0.175), (1.00, 0.172, -0.12, 0.164),
                    (1.10, 0.175, -0.13, 0.165), (1.22, 0.185, -0.133, 0.18), (1.33, 0.19, -0.115, 0.178),
                    (1.43, 0.15, -0.07, 0.13)], 'hshirt')
    stack('BELT', [(0.95, 0.182, -0.128, 0.175), (1.03, 0.176, -0.128, 0.17)], 'rbrown')
    # the brown rags hanging from the sash to the knees' top, and a ragged edge at the tunic's chest
    SD.fringe('FRINGE_HEM', (0, 0.02, 0.96), EX, EY, 0.19, 0.16, (0, 0, -1), 14, 0.17, 0.07, 'cloth', out=0.02)
    SD.fringe('FRINGE_MID', (0, 0.02, 1.16), EX, EY, 0.185, 0.157, (0, 0, -1), 12, 0.07, 0.06, 'hshirt', out=0.015,
              phase=0.5)
    arms(S, key='skin', k=0.95)
    hands(S)
    # the red band round the left upper arm
    P = S.P[S.P[:, 0] > 0.16]
    sh, el = S.B['upperarm.L'][0], S.B['forearm.L'][0]
    loft('ARMBAND.L', S.bone_rings([sh, el], (0.55, 0.72), (0, 1, 0), k=1.15, follow=0.8, rmax=0.11, P=P), 'hshirt')
    bare_head(S)
    # the long hair: a cap over the skull from the brow, a mane down the nape to the shoulders, locks by the cheeks
    stack('HAIR', [(1.655, 0.112, -0.124, 0.118), (1.73, 0.104, -0.108, 0.112), (1.785, 0.065, -0.066, 0.078),
                   (1.80, 0.022, -0.02, 0.035)], 'leather')
    box('HAIR.back', (-0.1, 0.02, 1.45), (0.1, 0.13, 1.68), 'leather')
    for sx in (1, -1):
        box('HAIR.' + ('L' if sx > 0 else 'R'), (min(0.07 * sx, 0.115 * sx), -0.085, 1.50),
            (max(0.07 * sx, 0.115 * sx), 0.06, 1.68), 'leather')


@role
def build_mitragliere(S):
    """The Horde machine gunner (catalogo.toml orda_mitragliere): the biggest raider, a long red coat to 0.80, a
    welded grey bucket helmet with a dark slit, a yellow scrap plate on the chest (his mark from the front and above),
    grey spiked pads on both shoulders, a rusty ammunition crate on his back. Numbers read off the calco's sections
    (misura, 2026-12-21): the coat 0.42 across at its hem, the helmet 0.27 across from 1.53 to 1.80, the crate
    x +-0.15, y 0.18..0.33, z 0.98..1.48."""
    legs(S, key='hpants', k=1.05)
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.23), (0.135, 0.23), (0.135, 0.12)],
          0.15, 0.07)
    stack('TORSO', [(0.80, 0.21, -0.154, 0.185), (0.90, 0.203, -0.143, 0.186), (1.00, 0.19, -0.139, 0.165),
                    (1.12, 0.20, -0.14, 0.17), (1.25, 0.215, -0.14, 0.175), (1.35, 0.22, -0.12, 0.17),
                    (1.45, 0.17, -0.09, 0.14)], 'hshirt')
    stack('BELT', [(0.915, 0.205, -0.147, 0.188), (0.96, 0.197, -0.143, 0.18)], 'leather')
    box('BELT.buckle', (-0.035, -0.16, 0.918), (0.035, -0.142, 0.957), 'grey')
    # the yellow plate: the calco's front out to y -0.175, 0.30 across at 1.05, 0.34 at 1.38
    front_panel('VEST', [(1.03, 0.145, -0.152), (1.20, 0.17, -0.165), (1.32, 0.17, -0.152), (1.40, 0.15, -0.128)],
                'rgiallo', t=0.03)
    arms(S, key='hshirt', k=1.05)
    hands(S)
    neck(S)
    # the bucket helmet, the slit across the eyes
    stack('HELMET', [(1.53, 0.13, -0.155, 0.14), (1.62, 0.135, -0.16, 0.15), (1.72, 0.125, -0.145, 0.14),
                     (1.77, 0.10, -0.11, 0.11), (1.80, 0.05, -0.05, 0.06)], 'steel')
    box('VISOR', (-0.095, -0.172, 1.61), (0.095, -0.15, 1.64), 'rubber')
    pad('R', PAD_R); pad('L', mirror(PAD_R))
    for sx, side in ((1, 'L'), (-1, 'R')):
        spike('PATCH_SH.%s.spike0' % side, (0.25 * sx, 0.02, 1.45), (0.45 * sx, 0.0, 0.9), 0.10)
        spike('PATCH_SH.%s.spike1' % side, (0.31 * sx, 0.04, 1.36), (1.0 * sx, 0.0, 0.25), 0.09)
    box('CRATE', (-0.15, 0.18, 0.98), (0.15, 0.33, 1.48), 'rust')
    straps(S, -0.13)


@role
def build_lanciarazzi(S):
    """The Horde rocketeer (catalogo.toml orda_lanciarazzi): red shirt and trousers under an open sleeveless leather
    vest (the Horde's rusty red leather, pipeline 6.2), a leather flying cap with goggles over a red bandana, a grey
    pad on the left shoulder, a big brown sack on his back with three rockets standing out of it over his head, their
    warheads rust red (his mark from the side and from above). Numbers read off the calco's sections (misura,
    2026-12-21): the sack y 0.10..0.37, z 0.88..1.42; the rockets to 1.80 at x -0.13, 0, 0.13."""
    legs(S, key='hpants')
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.23), (0.135, 0.23), (0.135, 0.12)],
          0.145, 0.068)
    stack('BELT', [(0.895, 0.188, -0.128, 0.16), (0.94, 0.188, -0.13, 0.162)], 'leather')
    box('BELT.buckle', (-0.035, -0.142, 0.898), (0.035, -0.126, 0.937), 'grey')
    stack('TORSO', [(0.875, 0.195, -0.133, 0.165), (1.00, 0.19, -0.13, 0.163), (1.12, 0.196, -0.134, 0.17),
                    (1.25, 0.20, -0.134, 0.175), (1.36, 0.205, -0.10, 0.165), (1.43, 0.16, -0.078, 0.13)], 'rred2')
    front_panel('PATCH_CHEST', [(0.94, 0.06, -0.13), (1.12, 0.07, -0.134), (1.25, 0.085, -0.134), (1.36, 0.10, -0.10),
                                (1.42, 0.10, -0.082)], 'hshirt')
    arms(S, key='hshirt')
    hands(S)
    bare_head(S)
    bandana(S)
    # the flying cap over the skull from the brow, its goggles pushed up on it
    stack('CAP', [(1.63, 0.108, -0.124, 0.115), (1.70, 0.102, -0.11, 0.11), (1.75, 0.072, -0.078, 0.085),
                  (1.775, 0.03, -0.03, 0.04)], 'leather')
    box('VISOR', (-0.11, -0.132, 1.64), (0.11, -0.112, 1.67), 'leather')
    for sx in (1, -1):
        box('VISOR_GLASS.' + ('L' if sx > 0 else 'R'), (min(0.012 * sx, 0.078 * sx), -0.145, 1.628),
            (max(0.012 * sx, 0.078 * sx), -0.125, 1.682), 'lens')
    pad('L', ((1.27, 0.085, -0.095, 0.155, 0.21), (1.37, 0.09, -0.105, 0.17, 0.20), (1.44, 0.07, -0.085, 0.145, 0.185),
              (1.47, 0.035, -0.045, 0.09, 0.165)))
    # the sack dark brown as the calco's (rbrown: the palette's cloth read pale grey under the light)
    prism_x('PACK', [(0.12, 0.90), (0.30, 0.88), (0.37, 1.00), (0.365, 1.30), (0.32, 1.42), (0.13, 1.42)], 0.0, 0.15,
            'rbrown')
    straps(S, -0.13)
    for name, x, y, z1 in (('ROCKET.L', 0.12, 0.25, 1.79), ('ROCKET.M', 0.0, 0.30, 1.82), ('ROCKET.R', -0.12, 0.25, 1.79)):
        rocket_h(name, x, y, 1.28, z1)


def recolour(names, key):
    """Pieces already built in another palette key (the hands' mitts as gloves)."""
    import bpy
    for n in names:
        o = bpy.data.objects.get(n)
        if o is not None:
            o.data.materials.clear(); o.data.materials.append(C.colour_mat(key, FACTION))


def gloves(S, key='leather', ts=(0.72, 1.0), k=1.2):
    """Gauntlet cuffs over the sleeves' ends and the mitts in the same leather (the Horde's big work gloves)."""
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > 0.16]
        sh, el, wr = S.B['upperarm.' + side][0], S.B['forearm.' + side][0], S.B['forearm.' + side][1]
        loft('ARM.%s.cuff' % side, S.bone_rings([el, wr], ts, (0, 1, 0), k=k, follow=0.8, rmax=0.11, P=P), key)
    recolour(['HAND.L', 'HAND.R'], key)


def knee_pads(S, key='steel'):
    for sx, side in ((1, 'L'), (-1, 'R')):
        box('PATCH_KNEE.' + side, (min(0.065 * sx, 0.175 * sx), -0.115, 0.46), (max(0.065 * sx, 0.175 * sx), -0.08, 0.60),
            key)


@role
def build_lanciafiamme(S):
    """The Horde flamethrower man (catalogo.toml orda_lanciafiamme): red shirt and trousers, a long leather apron from
    the chest to the knees in the Horde's rusty red leather (pipeline 6.2: from above the man reads red), a black
    rubber gas mask over the whole head with two grey eyepieces and one steel filter at the mouth, a little to his
    left (the raiders' asymmetry), grey scrap pads on both shoulders, the right one bigger, steel knee pads, big
    leather gloves, two fat steel fuel tanks side by side on the back with one red band round them (his mark from
    above and from behind), a black hose from under the tanks round his right side to the hip. Numbers read off the
    calco's sections (misura, 2026-12-21): the apron's front at y -0.118 from 0.60 to 1.10; the tanks y 0.20..0.372,
    x +-0.087, z 0.86..1.50, their valves to 1.55; the filter out to y -0.213 at 1.54."""
    legs(S, key='hpants')
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.23), (0.135, 0.23), (0.135, 0.12)],
          0.145, 0.068)
    knee_pads(S)
    stack('TORSO', [(0.875, 0.195, -0.112, 0.165), (1.00, 0.19, -0.11, 0.163), (1.12, 0.196, -0.115, 0.17),
                    (1.25, 0.20, -0.112, 0.175), (1.36, 0.205, -0.095, 0.165), (1.43, 0.16, -0.075, 0.13)], 'hshirt')
    stack('BELT', [(0.93, 0.192, -0.118, 0.168), (0.97, 0.19, -0.117, 0.166)], 'leather')
    # the apron: the bib over the chest, the skirt hanging in front of the thighs to 0.60, its sides past the hips
    front_panel('VEST', [(0.95, 0.19, -0.118), (1.10, 0.175, -0.123), (1.25, 0.15, -0.12), (1.38, 0.12, -0.10)],
                'rred2', t=0.016)
    front_panel('PATCH_CHEST', [(0.60, 0.205, -0.124), (0.75, 0.205, -0.122), (0.95, 0.195, -0.121)], 'rred2', t=0.016)
    arms(S, key='hshirt')
    hands(S)
    gloves(S)
    pad('R', PAD_R); pad('L', ((1.27, 0.085, -0.095, 0.155, 0.21), (1.37, 0.09, -0.105, 0.17, 0.20),
                               (1.44, 0.07, -0.085, 0.145, 0.185), (1.47, 0.035, -0.045, 0.09, 0.165)))
    # the gas mask: the rifleman's skull in black rubber to the crown, a snout to the filter
    stack('HEAD', [(1.42, 0.06, -0.06, 0.065), (1.50, 0.085, -0.115, 0.08), (1.60, 0.104, -0.125, 0.104),
                   (1.65, 0.106, -0.118, 0.108), (1.70, 0.092, -0.10, 0.094), (1.74, 0.058, -0.06, 0.06),
                   (1.755, 0.02, -0.02, 0.02)], 'rubber')
    for sx in (1, -1):
        box('VISOR_GLASS.' + ('L' if sx > 0 else 'R'), (min(0.018 * sx, 0.075 * sx), -0.132, 1.60),
            (max(0.018 * sx, 0.075 * sx), -0.112, 1.655), 'grey')
    loft('VISOR', [(np.array([0.015, -0.10, 1.535]), EX, EZ, 0.05, 0.045), (np.array([0.015, -0.17, 1.535]), EX, EZ, 0.04, 0.038)],
         'rubber', n=6)
    loft('VISOR.filter', [(np.array([0.015, -0.165, 1.535]), EX, EZ, 0.05, 0.05), (np.array([0.015, -0.215, 1.535]), EX, EZ, 0.05, 0.05)],
         'steel', n=6)
    # the two tanks, the red band round both, their valves: the tanks in the sheet's mid grey steel (L* 45), so the
    # dark red band (rred, L* 31) reads against them from behind
    for sx, side in ((1, 'L'), (-1, 'R')):
        x = 0.087 * sx
        stack('TANK.' + side, [(0.86, 0.05, 0.236, 0.336, x), (0.90, 0.084, 0.202, 0.370, x), (1.44, 0.084, 0.202, 0.370, x),
                               (1.50, 0.045, 0.24, 0.33, x)], 'steel')
        stack('TANK_BAND.' + side, [(1.15, 0.09, 0.196, 0.376, x), (1.23, 0.09, 0.196, 0.376, x)], 'rred')
        stack('TANK_TOP.' + side, [(1.49, 0.02, 0.265, 0.305, x), (1.55, 0.02, 0.265, 0.305, x)], 'gunmetal')
    straps(S, -0.12)
    # the hose from under the right tank round the right hip to the front
    strap('HOSE', [(-0.087, 0.285, 0.87), (-0.15, 0.25, 0.82), (-0.215, 0.13, 0.84), (-0.225, 0.0, 0.88),
                   (-0.20, -0.10, 0.92)], 0.035, 0.035, 'rubber', normal=(0, 0, 1))


@role
def build_mortaista(S):
    """The Horde mortarman (catalogo.toml orda_mortaista), stocky: red shirt and trousers, a long leather apron in the
    Horde's rusty red leather, a grey welded helmet with one tall spike on top and two short ones on its sides, a red
    scarf over the lower face, grey pads on both shoulders (the right one bigger), steel bracers and knee pads, leather
    gloves, the big round steel base plate of his mortar strapped on his back like a shell with its boss in the middle
    (his mark from behind and from above), a canvas sack of bombs at his left hip. Numbers read off the calco's
    sections (2026-12-21): the plate x +-0.255, z 0.90..1.42, y 0.20 at its rim to 0.285 at the boss; the sack x
    0.20..0.33, z 0.61..1.05; the apron's front at y -0.128 from 0.60 to 0.90; the spike to 1.79."""
    legs(S, key='hpants', k=1.04)
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.23), (0.135, 0.23), (0.135, 0.12)],
          0.15, 0.07)
    knee_pads(S)
    stack('TORSO', [(0.875, 0.20, -0.118, 0.17), (1.00, 0.20, -0.118, 0.17), (1.12, 0.205, -0.12, 0.175),
                    (1.25, 0.21, -0.112, 0.18), (1.36, 0.21, -0.095, 0.17), (1.43, 0.16, -0.075, 0.13)], 'hshirt')
    stack('BELT', [(0.95, 0.2, -0.132, 0.172), (0.99, 0.2, -0.13, 0.17)], 'leather')
    box('BELT.buckle', (-0.035, -0.146, 0.952), (0.035, -0.13, 0.988), 'grey')
    front_panel('VEST', [(0.97, 0.20, -0.13), (1.10, 0.18, -0.127), (1.25, 0.15, -0.119), (1.38, 0.12, -0.097)],
                'rred2', t=0.016)
    front_panel('PATCH_CHEST', [(0.60, 0.21, -0.13), (0.80, 0.21, -0.131), (0.97, 0.20, -0.131)], 'rred2', t=0.016)
    arms(S, key='hshirt', k=1.04)
    hands(S)
    gloves(S)
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > 0.16]
        el, wr = S.B['forearm.' + side]
        loft('ARM.%s.bracer' % side, S.bone_rings([el, wr], (0.3, 0.7), (0, 1, 0), k=1.25, follow=0.8, rmax=0.11, P=P),
             'steel')
    pad('R', PAD_R); pad('L', ((1.27, 0.085, -0.095, 0.155, 0.21), (1.37, 0.09, -0.105, 0.17, 0.20),
                               (1.44, 0.07, -0.085, 0.145, 0.185), (1.47, 0.035, -0.045, 0.09, 0.165)))
    neck(S)
    # the red scarf to the nose's bridge (1.565), the eyes bare between it and the helmet's brim (1.615), as the sheet's
    off_nape(stack('HOOD', [(1.375, 0.135, -0.155, 0.10), (1.45, 0.075, -0.115, 0.068), (1.50, 0.078, -0.122, 0.07),
                            (1.565, 0.092, -0.125, 0.088)], 'hshirt'))
    # the welded helmet down to the brow, its spikes
    stack('HELMET', [(1.615, 0.13, -0.135, 0.14), (1.635, 0.125, -0.13, 0.135), (1.67, 0.112, -0.114, 0.125),
                     (1.70, 0.085, -0.086, 0.095), (1.715, 0.03, -0.03, 0.035)], 'steel')
    spike('HELMET.spike0', (0.0, 0.0, 1.70), (0, 0, 1), 0.09, r=0.032)
    for sx in (1, -1):
        spike('HELMET.spike%d' % (1 if sx > 0 else 2), (0.105 * sx, 0.0, 1.655), (sx, 0.0, 0.6), 0.06, r=0.022)
    # the base plate on his back, a shallow dome, its boss
    loft('PACK', [(np.array([0.0, 0.205, 1.16]), EX, EZ, 0.26, 0.26), (np.array([0.0, 0.25, 1.16]), EX, EZ, 0.21, 0.21),
                  (np.array([0.0, 0.28, 1.16]), EX, EZ, 0.08, 0.08)], 'steel', n=12)
    loft('PACK.boss', [(np.array([0.0, 0.27, 1.16]), EX, EZ, 0.06, 0.06), (np.array([0.0, 0.305, 1.16]), EX, EZ, 0.06, 0.06)],
         'gunmetal', n=6)
    straps(S, -0.12)
    # the bomb sack at the left hip on its strap
    stack('AMMO', [(0.62, 0.045, -0.04, 0.10, 0.265), (0.70, 0.07, -0.07, 0.12, 0.27), (0.86, 0.065, -0.06, 0.11, 0.265),
                   (0.95, 0.035, -0.025, 0.06, 0.255)], 'canvas')


@role
def build_cecchino(S):
    """The Horde sniper (catalogo.toml orda_cecchino), wiry: a big cloak of stitched sacking (rope, the palette's
    brown: from above a brown hooded blob, the catalogue's mark) over red sleeves and trousers, its shoulders falling
    over the upper arms to the elbows, its ragged hem below the knees' top, darker sacking patches stitched on, a big
    pointed hood up, a red scarf over the lower face, feet wrapped in sacking. Numbers read off the calco's sections
    (misura, 2026-12-21): the cloak hanging out to y -0.20 in front from 0.65 to 1.05, to 0.19 behind, 0.44 across at
    the hem; the hood's brim at y -0.20 at 1.70, its point to 1.80."""
    legs(S, key='hpants')
    boots(S, [(0.125, 0.0), (-0.145, 0.0), (-0.15, 0.05), (-0.065, 0.10), (-0.045, 0.30), (0.125, 0.30), (0.125, 0.12)],
          0.145, 0.07, key='rope')
    stack('TORSO', [(0.58, 0.215, -0.185, 0.175), (0.75, 0.222, -0.198, 0.18), (0.95, 0.228, -0.194, 0.165),
                    (1.15, 0.235, -0.185, 0.158), (1.30, 0.245, -0.172, 0.172), (1.40, 0.215, -0.145, 0.165),
                    (1.46, 0.12, -0.095, 0.12)], 'rope')
    fringe('FRINGE_HEM', (0, -0.005, 0.60), EX, EY, 0.215, 0.18, (0, 0, -1), 14, 0.11, 0.075, 'rope', out=0.015)
    arms(S, key='hshirt')
    hands(S)
    # the cloak's shoulders falling over the upper arms, ragged at the elbow
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > 0.16]
        sh, el = S.B['upperarm.' + side][0], S.B['forearm.' + side][0]
        loft('PATCH_SH.' + side, S.bone_rings([sh, el], (0.0, 0.35, 0.7), (0, 1, 0), k=1.45, follow=0.8, rmax=0.13, P=P),
             'rope')
    limb_fringe(S, 'FRINGE_ARM', 'upperarm', (0.72,), 0.085, 0.08, 7, 'rope')
    box('PATCH_CHEST', (-0.16, -0.203, 0.80), (-0.04, -0.19, 0.92), 'cloth')
    box('PATCH_BACK', (0.02, 0.172, 0.70), (0.15, 0.185, 0.84), 'cloth')
    stack('HEAD', [(1.40, 0.055, -0.05, 0.06), (1.47, 0.062, -0.07, 0.06), (1.52, 0.08, -0.105, 0.075),
                   (1.60, 0.092, -0.112, 0.09), (1.67, 0.085, -0.10, 0.09)], 'skin')
    # the red scarf over the mouth and nose, under the hood's brim
    stack('VISOR', [(1.45, 0.085, -0.125, 0.06), (1.52, 0.09, -0.135, 0.07), (1.585, 0.094, -0.132, 0.08)], 'hshirt')
    # the pointed hood: open over the face (its front behind the face's -0.11 down to the eyes, as our sniper's), its
    # brim out over the brow, its point up and back to 1.80
    stack('HOOD', [(1.43, 0.19, -0.07, 0.19), (1.50, 0.168, -0.085, 0.20), (1.60, 0.155, -0.09, 0.19),
                   (1.67, 0.142, -0.13, 0.172), (1.72, 0.115, -0.15, 0.155), (1.77, 0.06, -0.06, 0.13),
                   (1.80, 0.015, 0.04, 0.09)], 'rope')
    fringe('FRINGE_HOOD', (0, 0.05, 1.45), EX, EY, 0.19, 0.17, (0, 0, -1), 10, 0.06, 0.06, 'rope', out=0.02, phase=0.3)


@role
def build_kamikaze(S):
    """The Horde bomber (catalogo.toml orda_kamikaze): a torn red short-sleeved shirt with a ragged hem, torn red
    trousers, bare forearms, a bare head of wild black hair, dark boots; two broad belts of bright yellow charges
    strapped round the chest and the belly, front and back, under dark leather straps, with loose wires (the biggest
    yellow of the Horde: his mark from every side and from above). Numbers read off the calco's sections (misura,
    2026-12-21): the charges out to y -0.18 in front and 0.275 behind, the upper belt 1.14..1.32, the lower 0.93..1.08;
    the hair to 1.80."""
    legs(S, key='hpants')
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.27), (0.135, 0.27), (0.135, 0.12)],
          0.145, 0.07, key='boot')
    limb_fringe(S, 'FRINGE_LEG', 'thigh', (0.95,), 0.085, 0.06, 7, 'hpants')
    stack('TORSO', [(0.84, 0.19, -0.115, 0.15), (0.95, 0.185, -0.11, 0.15), (1.10, 0.19, -0.115, 0.16),
                    (1.25, 0.20, -0.11, 0.17), (1.36, 0.205, -0.09, 0.16), (1.43, 0.16, -0.07, 0.13)], 'hshirt')
    fringe('FRINGE_HEM', (0, 0.015, 0.86), EX, EY, 0.19, 0.135, (0, 0, -1), 12, 0.07, 0.06, 'hshirt', out=0.015)
    arms(S, key='skin')
    hands(S)
    # the short torn sleeves over the upper arms
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > 0.16]
        sh, el = S.B['upperarm.' + side][0], S.B['forearm.' + side][0]
        loft('ARMBAND.' + side, S.bone_rings([sh, el], (0.05, 0.3, 0.5), (0, 1, 0), k=1.12, follow=0.8, rmax=0.11, P=P),
             'hshirt')
    limb_fringe(S, 'FRINGE_ARM', 'upperarm', (0.5,), 0.07, 0.05, 6, 'hshirt')
    # the charges: two belts of yellow sticks round the trunk, front and back, each under a dark strap
    stack('BANDOLIER', [(1.14, 0.205, -0.168, 0.262), (1.32, 0.205, -0.158, 0.272)], 'rgiallo')
    stack('VEST', [(0.93, 0.205, -0.178, 0.238), (1.08, 0.21, -0.182, 0.24)], 'rgiallo')
    stack('BANDOLIER.strap', [(1.215, 0.212, -0.174, 0.279), (1.245, 0.212, -0.172, 0.28)], 'leather')
    stack('VEST.strap', [(0.995, 0.217, -0.189, 0.247), (1.025, 0.217, -0.19, 0.247)], 'leather')
    # the sticks' joints: dark grooves down the front belts, so the yellow reads as bundles
    for x in (-0.12, -0.04, 0.04, 0.12):
        box('BANDOLIER.g%d' % int(100 * x + 50), (x - 0.006, -0.172, 1.15), (x + 0.006, -0.16, 1.31), 'leather')
        box('VEST.g%d' % int(100 * x + 50), (x - 0.006, -0.186, 0.94), (x + 0.006, -0.174, 1.07), 'leather')
    # the loose wires from the belts up over the shoulders
    strap('STRAP.L', [(0.10, -0.17, 1.30), (0.14, -0.12, 1.40), (0.13, 0.05, 1.45), (0.10, 0.25, 1.31)], 0.014, 0.014,
          'rblue', normal=(0, 0, 1))
    strap('STRAP.R', [(-0.06, -0.185, 1.08), (-0.16, -0.17, 1.20), (-0.15, -0.11, 1.38), (-0.12, 0.05, 1.44),
                      (-0.09, 0.26, 1.30)], 0.014, 0.014, 'rred', normal=(0, 0, 1))
    bare_head(S)
    # the wild black hair: a puffed cap a little wider than the skull, its edge a ragged fringe of locks hanging over
    # the brow, the ears and the nape (a stiff brim or spikes read as a helmet)
    stack('HAIR', [(1.67, 0.126, -0.128, 0.13), (1.74, 0.118, -0.116, 0.126), (1.79, 0.08, -0.076, 0.09),
                   (1.815, 0.03, -0.025, 0.04)], 'rubber')
    fringe('HAIR.locks', (0, 0.002, 1.725), EX, EY, 0.124, 0.127, (0, 0, -1), 16, 0.075, 0.05, 'rubber', out=0.018)


@role
def build_motociclista(S):
    """The Horde biker (catalogo.toml orda_motociclista), drawn to sit his bike: a long brown leather duster open at
    the front over a red shirt and red trousers, its tails to the knees cut in two (each tail rides its own thigh, so
    astride the saddle the coat lies along his legs instead of through the bike), a round brown leather riding helmet
    with big goggles pushed up on it, a red scarf over the lower face, leather gauntlets, heavy boots, a big spiked
    scrap plate on the left shoulder only. Numbers read off the calco's sections (misura, 2026-12-21): the coat out to
    y -0.175 in front and 0.185 behind at 0.50, the helmet to 1.79, the goggles out to y -0.19 at 1.65."""
    legs(S, key='hpants')
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.30), (0.135, 0.30), (0.135, 0.12)],
          0.145, 0.072)
    # the coat's body from the waist up, the red shirt where it hangs open on the chest
    stack('TORSO', [(0.86, 0.205, -0.15, 0.17), (0.95, 0.205, -0.16, 0.17), (1.10, 0.20, -0.165, 0.165),
                    (1.25, 0.21, -0.165, 0.17), (1.36, 0.21, -0.145, 0.16), (1.44, 0.16, -0.10, 0.13)], 'stock')
    front_panel('PATCH_CHEST', [(0.90, 0.045, -0.16), (1.10, 0.06, -0.165), (1.25, 0.08, -0.165), (1.38, 0.10, -0.14)],
                'hshirt', t=0.012)
    stack('BELT', [(0.93, 0.208, -0.168, 0.172), (0.97, 0.208, -0.17, 0.172)], 'rbrown')
    box('BELT.buckle', (-0.035, -0.184, 0.932), (0.035, -0.168, 0.968), 'grey')
    # the coat's tails, one round each thigh from the waist to the knee, open at the front between them
    for side, sx in (('L', 1), ('R', -1)):
        stack('COATTAIL.' + side, [(0.92, 0.105, -0.162, 0.172, 0.112 * sx), (0.75, 0.106, -0.172, 0.182, 0.128 * sx),
                                   (0.58, 0.108, -0.172, 0.186, 0.135 * sx), (0.46, 0.11, -0.17, 0.188, 0.138 * sx)],
              'stock')
    # the lapels turned back over the chest
    for sx in (1, -1):
        box('COLLAR.' + ('L' if sx > 0 else 'R'), (min(0.06 * sx, 0.13 * sx), -0.168, 1.24),
            (max(0.06 * sx, 0.13 * sx), -0.152, 1.42), 'stock')
    arms(S, key='stock')
    hands(S)
    gloves(S, key='rbrown')
    # the spiked scrap plate on the left shoulder only, five spikes out from it
    pad('L', mirror(PAD_R))
    for k, (b, d, L) in enumerate((((0.29, -0.02, 1.42), (0.6, 0.0, 0.8), 0.11), ((0.31, 0.03, 1.34), (1.0, 0.0, 0.15), 0.11),
                                   ((0.29, -0.06, 1.29), (0.9, -0.3, -0.25), 0.09), ((0.25, 0.10, 1.44), (0.4, 0.4, 0.8), 0.10),
                                   ((0.30, 0.11, 1.33), (0.8, 0.55, 0.0), 0.09))):
        spike('PATCH_SH.L.spike%d' % k, b, d, L, r=0.03, key='bare')
    neck(S)
    # the red scarf over the mouth and the nose, hanging onto the chest
    off_nape(stack('HOOD', [(1.375, 0.135, -0.165, 0.10), (1.45, 0.08, -0.125, 0.07), (1.50, 0.082, -0.13, 0.072),
                            (1.585, 0.096, -0.13, 0.09)], 'hshirt'))
    # the round leather helmet from the brow, its ear flaps
    stack('HELMET', [(1.595, 0.118, -0.128, 0.125), (1.65, 0.124, -0.13, 0.13), (1.71, 0.114, -0.112, 0.12),
                     (1.76, 0.08, -0.075, 0.085), (1.79, 0.03, -0.025, 0.03)], 'rbrown')
    for sx in (1, -1):
        box('HELMET.flap' + ('L' if sx > 0 else 'R'), (min(0.10 * sx, 0.126 * sx), -0.04, 1.52),
            (max(0.10 * sx, 0.126 * sx), 0.05, 1.62), 'rbrown')
    # the goggles pushed up on the helmet: a dark strap round it and two big round lenses in grey rims over the brow
    stack('VISOR', [(1.655, 0.128, -0.134, 0.134), (1.685, 0.126, -0.132, 0.132)], 'rubber')
    for sx in (1, -1):
        loft('VISOR_GLASS.' + ('L' if sx > 0 else 'R'),
             [(np.array([0.05 * sx, -0.13, 1.672]), EX, EZ, 0.042, 0.038), (np.array([0.05 * sx, -0.165, 1.672]), EX, EZ, 0.042, 0.038),
              (np.array([0.05 * sx, -0.172, 1.672]), EX, EZ, 0.03, 0.027)], 'grey', n=8)
        loft('VISOR_GLASS.lens' + ('L' if sx > 0 else 'R'),
             [(np.array([0.05 * sx, -0.166, 1.672]), EX, EZ, 0.031, 0.028), (np.array([0.05 * sx, -0.174, 1.672]), EX, EZ, 0.031, 0.028)],
             'glass', n=8)


@role
def build_geniere(S):
    """The Horde engineer (catalogo.toml orda_geniere, design/ia-generale.md 2.9: mines, a barrier, charges), drawn
    lopsided as the sheet: red shirt and trousers, a heavy tool apron from the chest to above the knees in the Horde's
    rusty red leather (pipeline 6.2: from above he reads red), a brown leather flying cap with ear flaps and welding
    goggles pushed up on it, a red scarf over the lower face, one grey scrap plate on the right shoulder and one on the
    right knee, brown work gloves and boots; on his back a big pale wooden crate under leather straps with a flat round
    grey anti-tank mine on each side and a coil of grey wire on top (his mark from behind, from the side and from
    above). Numbers read off the calco's sections (2026-12-21): the crate x +-0.20, y 0.19..0.49 (against his back), z 1.005..1.49; the
    mines out to x +-0.27, their centres y 0.355, z 1.23; the coil to 1.57; the apron's front at y -0.125 from 0.58 to
    1.20; the cap from the brow at 1.62 to the crown at 1.79, its goggles out to y -0.15 at 1.68."""
    legs(S, key='hpants')
    boots(S, [(0.135, 0.0), (-0.15, 0.0), (-0.155, 0.06), (-0.07, 0.10), (-0.045, 0.30), (0.135, 0.30), (0.135, 0.12)],
          0.145, 0.07, key='rbrown')
    # the scrap plate on the right knee only (the sheet's asymmetry)
    box('PATCH_KNEE.R', (-0.175, -0.118, 0.43), (-0.06, -0.082, 0.56), 'steel')
    stack('TORSO', [(0.875, 0.195, -0.112, 0.165), (1.00, 0.19, -0.11, 0.163), (1.12, 0.196, -0.115, 0.17),
                    (1.25, 0.20, -0.112, 0.18), (1.36, 0.205, -0.092, 0.17), (1.43, 0.16, -0.075, 0.13)], 'hshirt')
    stack('BELT', [(0.93, 0.192, -0.12, 0.168), (0.97, 0.19, -0.12, 0.166)], 'leather')
    box('BELT.buckle', (-0.035, -0.136, 0.932), (0.035, -0.12, 0.968), 'grey')
    # the apron: the bib over the chest, the skirt hanging in front of the thighs to 0.58, its sides past the hips
    front_panel('VEST', [(0.95, 0.19, -0.124), (1.10, 0.17, -0.128), (1.25, 0.145, -0.124), (1.38, 0.115, -0.096)],
                'rred2', t=0.016)
    front_panel('PATCH_CHEST', [(0.58, 0.21, -0.128), (0.75, 0.21, -0.127), (0.95, 0.196, -0.126)], 'rred2', t=0.016)
    # its pocket: a darker leather patch across the skirt
    front_panel('PATCH_CHEST.pocket', [(0.74, 0.15, -0.137), (0.86, 0.15, -0.137)], 'leather', t=0.008)
    arms(S, key='hshirt')
    hands(S)
    gloves(S, key='rbrown')
    pad('R', PAD_R)
    neck(S)
    # the red scarf over the mouth and the nose, hanging onto the chest; the eyes bare between it and the cap's brow,
    # as the sheet's
    off_nape(stack('HOOD', [(1.375, 0.135, -0.155, 0.10), (1.45, 0.078, -0.115, 0.07), (1.50, 0.08, -0.12, 0.072),
                            (1.565, 0.094, -0.12, 0.088)], 'hshirt'))
    # the leather flying cap from the brow, its ear flaps down to the jaw
    stack('CAP', [(1.62, 0.118, -0.112, 0.14), (1.66, 0.122, -0.118, 0.15), (1.71, 0.112, -0.114, 0.146),
                  (1.755, 0.085, -0.092, 0.12), (1.785, 0.04, -0.03, 0.07)], 'rbrown')
    for sx in (1, -1):
        box('CAP.flap' + ('L' if sx > 0 else 'R'), (min(0.098 * sx, 0.124 * sx), -0.045, 1.50),
            (max(0.098 * sx, 0.124 * sx), 0.06, 1.63), 'rbrown')
    # the welding goggles pushed up on the cap: a dark strap round it, two round grey eyecups with dark lenses
    stack('VISOR', [(1.665, 0.126, -0.124, 0.154), (1.695, 0.124, -0.122, 0.152)], 'rubber')
    for sx in (1, -1):
        loft('VISOR_GLASS.' + ('L' if sx > 0 else 'R'),
             [(np.array([0.048 * sx, -0.115, 1.682]), EX, EZ, 0.038, 0.034), (np.array([0.048 * sx, -0.148, 1.682]), EX, EZ, 0.038, 0.034),
              (np.array([0.048 * sx, -0.154, 1.682]), EX, EZ, 0.028, 0.025)], 'grey', n=8)
        loft('VISOR_GLASS.lens' + ('L' if sx > 0 else 'R'),
             [(np.array([0.048 * sx, -0.149, 1.682]), EX, EZ, 0.029, 0.026), (np.array([0.048 * sx, -0.157, 1.682]), EX, EZ, 0.029, 0.026)],
             'glass', n=8)
    # the crate on his back, against it (first look: 0.215 left a gap behind the shoulders), pale wood, its dark frame boards on the back face, under the shoulder straps
    box('CRATE', (-0.20, 0.19, 1.005), (0.20, 0.49, 1.49), 'canvas')
    for k, (x0, z0, x1, z1) in enumerate(((-0.20, 1.005, 0.20, 1.05), (-0.20, 1.445, 0.20, 1.49), (-0.20, 1.005, -0.16, 1.49),
                                         (0.16, 1.005, 0.20, 1.49), (-0.07, 1.05, -0.055, 1.445), (0.055, 1.05, 0.07, 1.445))):
        box('CRATE.board%d' % k, (x0, 0.49, z0), (x1, 0.502, z1), 'rope')
    straps(S, -0.12)
    # the two flat round anti-tank mines strapped on the crate's sides, their grey bosses out
    for sx, side in ((1, 'L'), (-1, 'R')):
        c = np.array([0.20 * sx, 0.355, 1.23])
        loft('PACK.mine.' + side, [(c, EY, EZ, 0.095, 0.095), (c + EX * sx * 0.05, EY, EZ, 0.095, 0.095),
                                   (c + EX * sx * 0.062, EY, EZ, 0.07, 0.07)], 'steel', n=8)
        loft('PACK.boss.' + side, [(c + EX * sx * 0.058, EY, EZ, 0.032, 0.032), (c + EX * sx * 0.075, EY, EZ, 0.026, 0.026)],
             'gunmetal', n=6)
        box('PACK.band.' + side, (min(0.20 * sx, 0.255 * sx), 0.34, 1.005), (max(0.20 * sx, 0.255 * sx), 0.37, 1.49), 'leather')
    # the coil of wire on the crate's top, its dark middle
    stack('PACK.coil', [(1.49, 0.145, 0.19, 0.49, 0.0), (1.57, 0.145, 0.19, 0.49, 0.0)], 'grey')
    stack('PACK.hole', [(1.565, 0.06, 0.29, 0.40, 0.0), (1.574, 0.06, 0.29, 0.40, 0.0)], 'rubber')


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
