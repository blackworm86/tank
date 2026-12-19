"""The polygonal projectiles, by hand (2026-12-19), after the weapons' effect sheets of Studio phase 9 (m32-m52):
the bodies of the rounds, rockets and missiles that fly slowly enough to be seen. The glow, the flame and the smoke
are never polygons: the game draws them with plumes at the FX.tail empty (production/piano-armi.md).

Frame: the nose to -Y (the way it flies), up +Z, the origin in the middle of its length, metres. FX.tail sits on the
axis at the tail, its -Y pointing back along the path; the wire-guided missile also has FX.wire there.

Drawn larger than life, as the sheets draw them: a real 75 mm round is under half a pixel block (B = 0.18 m) and
would vanish in the pixel filter, so every body is at least 1.2 blocks across and its fins or bands reach 2 blocks
(rule L3). The game draws them at scale 1.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/proiettili.py -- export <id ...|all>"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
from forme import Model, tris, export, ROOT


def fins(m, name, n, y0, y1, r0, span, key, sweep=0.0, t=0.035, turn=45.0):
    """`n` fins round the body: each a flat trapezoid, its root from y0 to y1 on the body's radius r0, its tip `span`
    further out and `sweep` shorter at the front. Turned `turn` degrees so that they read as an X from above."""
    for i in range(n):
        a = math.radians(turn + 360.0 * i / n)
        c, s = math.cos(a), math.sin(a)
        px, pz = -s * t / 2, c * t / 2
        pts = []
        for rr, ya, yb in ((r0 * 0.9, y0, y1), (r0 + span, y0 + sweep, y1)):
            for y in (ya, yb):
                for k in (1, -1):
                    pts.append((rr * c + k * px, y, rr * s + k * pz))
        m.solid('%s%d' % (name, i), pts, key)


def band(m, name, y, r, w, key, sides):
    """A ring of width `w` round the body at `y`, radius `r`: a short lathe, its facets in step with the body's."""
    m.lathe(name, [(y - w / 2, r), (y + w / 2, r)], key, sides=sides)


def tail(m, y, wire=False):
    """The tail's effect points: FX.tail on the axis, pointing back; FX.wire beside it on the wire-guided missile."""
    m.empty('FX.tail', (0.0, y, 0.0), rot=(0, 0, 180))
    if wire:
        m.empty('FX.wire', (0.0, y, 0.0), rot=(0, 0, 180))


def granata(m):
    """The 40 mm grenade of the grenade launcher and the Gatling (m35): a short olive egg, its yellow band, the brass
    driving band, a flat base. 0.24 m across."""
    m.lathe('BODY_shell', [(-0.20, 0.03), (-0.18, 0.08), (-0.14, 0.11), (-0.08, 0.12), (0.12, 0.12), (0.16, 0.11),
                           (0.16, 0.06)], 'paint', sides=10)
    band(m, 'BODY_band', -0.04, 0.125, 0.06, 'yel', 10)
    band(m, 'BODY_drive', 0.10, 0.128, 0.04, 'brass', 10)
    tail(m, 0.16)


def cannone(m):
    """The tank gun's round (75 mm, 105 mm, the twin and the drum, m33-m34): an olive ogive with a yellow band, a
    brass driving band, a steel fuze. 0.22 m across, 0.6 m long."""
    m.lathe('BODY_shell', [(-0.30, 0.025), (-0.26, 0.05), (-0.18, 0.09), (-0.08, 0.11), (0.26, 0.11), (0.30, 0.10),
                           (0.30, 0.05)], 'paint', sides=10)
    m.lathe('BODY_fuze', [(-0.32, 0.015), (-0.29, 0.03), (-0.25, 0.04)], 'steel', sides=8)
    band(m, 'BODY_band', -0.02, 0.113, 0.07, 'yel', 10)
    band(m, 'BODY_drive', 0.20, 0.117, 0.05, 'brass', 10)
    tail(m, 0.30)


def freccia(m):
    """The dart of the 120 mm and the high-velocity gun (m38, m41): a long steel rod with a sharp tip and four tail
    fins; the rod 0.16 m across, the fins 0.40 m."""
    m.lathe('BODY_rod', [(-0.50, 0.012), (-0.40, 0.06), (-0.32, 0.08), (0.44, 0.08), (0.48, 0.06)], 'steel', sides=8)
    band(m, 'BODY_band', -0.20, 0.085, 0.05, 'gunmetal', 8)
    fins(m, 'BODY_fin', 4, 0.22, 0.46, 0.08, 0.13, 'gunmetal', sweep=0.10, t=0.03)
    tail(m, 0.48)


def obice(m):
    """The howitzer's heavy shell (m42): a fat dark-olive ogive, a steel fuze, the yellow band, a wide brass driving
    band and a boat-tail. 0.32 m across, 0.9 m long."""
    m.lathe('BODY_shell', [(-0.38, 0.04), (-0.32, 0.08), (-0.22, 0.13), (-0.10, 0.16), (0.30, 0.16), (0.40, 0.13),
                           (0.42, 0.11)], 'paint2', sides=12)
    m.lathe('BODY_fuze', [(-0.45, 0.02), (-0.42, 0.04), (-0.37, 0.05)], 'steel', sides=8)
    band(m, 'BODY_band', -0.08, 0.163, 0.08, 'yel', 12)
    band(m, 'BODY_drive', 0.26, 0.168, 0.08, 'brass', 12)
    tail(m, 0.42)


def mortaio(m):
    """The mortar bomb (m43): an olive teardrop with a yellow band, the tail boom and four fins in a gunmetal ring.
    0.30 m across, 0.7 m long."""
    m.lathe('BODY_bomb', [(-0.33, 0.03), (-0.29, 0.09), (-0.20, 0.14), (-0.08, 0.15), (0.04, 0.13), (0.12, 0.07),
                          (0.14, 0.05)], 'paint', sides=10)
    m.lathe('BODY_fuze', [(-0.36, 0.015), (-0.33, 0.035)], 'steel', sides=8)
    band(m, 'BODY_band', -0.12, 0.152, 0.05, 'yel', 10)
    m.lathe('BODY_boom', [(0.12, 0.045), (0.35, 0.045)], 'gunmetal', sides=8)
    fins(m, 'BODY_fin', 4, 0.20, 0.35, 0.045, 0.10, 'gunmetal', t=0.03)
    tail(m, 0.35)


def razzo(m):
    """The shaped-charge rocket of the rocket launcher (m36): a pale grey-white body with its ogive nose, a grey
    band, the gunmetal motor and nozzle, four grey fins swept back. 0.24 m across, 1.0 m long."""
    m.lathe('BODY_nose', [(-0.50, 0.03), (-0.45, 0.08), (-0.36, 0.115), (-0.28, 0.12)], 'white', sides=10)
    m.lathe('BODY_tube', [(-0.28, 0.12), (0.30, 0.12)], 'white', sides=10)
    band(m, 'BODY_band', -0.20, 0.124, 0.06, 'grey', 10)
    m.lathe('BODY_motor', [(0.30, 0.11), (0.42, 0.10), (0.46, 0.08), (0.50, 0.09)], 'gunmetal', sides=10)
    fins(m, 'BODY_fin', 4, 0.20, 0.44, 0.12, 0.13, 'grey', sweep=0.10)
    tail(m, 0.50)


def razzo_mlrs(m):
    """The salvo rocket of the multiple launcher (m45): slimmer and longer, pale white, a red nose band, a gunmetal
    motor and four thin fins. 0.20 m across, 1.1 m long."""
    m.lathe('BODY_nose', [(-0.55, 0.02), (-0.48, 0.07), (-0.40, 0.10)], 'white', sides=10)
    m.lathe('BODY_tube', [(-0.40, 0.10), (0.36, 0.10)], 'white', sides=10)
    band(m, 'BODY_band', -0.34, 0.104, 0.07, 'red', 10)
    m.lathe('BODY_motor', [(0.36, 0.095), (0.50, 0.09), (0.55, 0.07)], 'gunmetal', sides=10)
    fins(m, 'BODY_fin', 4, 0.30, 0.52, 0.10, 0.11, 'grey', sweep=0.08, t=0.03)
    tail(m, 0.55)


def atgm(m):
    """The wire-guided anti-tank missile (m46): a pale white body with a blunt glowing nose (the game glows it), four
    wide grey wings at the middle, four small tail fins, the gunmetal motor and the wire spool at the tail. 0.26 m
    across, 1.2 m long."""
    m.lathe('BODY_nose', [(-0.60, 0.06), (-0.57, 0.10), (-0.50, 0.13)], 'white', sides=10)
    m.lathe('BODY_tube', [(-0.50, 0.13), (0.38, 0.13)], 'white', sides=10)
    band(m, 'BODY_band', -0.40, 0.134, 0.05, 'grey', 10)
    fins(m, 'BODY_wing', 4, -0.16, 0.12, 0.13, 0.17, 'grey', sweep=0.12)
    fins(m, 'BODY_fin', 4, 0.36, 0.52, 0.11, 0.09, 'grey', sweep=0.06, t=0.03, turn=0.0)
    m.lathe('BODY_motor', [(0.38, 0.12), (0.52, 0.11), (0.56, 0.09)], 'gunmetal', sides=10)
    band(m, 'BODY_spool', 0.58, 0.06, 0.05, 'brass', 8)
    tail(m, 0.60, wire=True)


def seeker(m):
    """The seeking missile (m47): pale white, its red-amber seeker dome at the nose, four small canards behind it,
    a grey band, four tail fins and the gunmetal nozzle. 0.26 m across, 1.1 m long."""
    m.lathe('BODY_dome', [(-0.55, 0.03), (-0.53, 0.08), (-0.48, 0.12), (-0.44, 0.13)], 'red', sides=10)
    m.lathe('BODY_tube', [(-0.44, 0.13), (0.36, 0.13)], 'white', sides=10)
    fins(m, 'BODY_canard', 4, -0.34, -0.22, 0.13, 0.07, 'grey', sweep=0.04, t=0.03)
    band(m, 'BODY_band', 0.02, 0.134, 0.06, 'grey', 10)
    fins(m, 'BODY_fin', 4, 0.20, 0.46, 0.13, 0.14, 'grey', sweep=0.10)
    m.lathe('BODY_motor', [(0.36, 0.12), (0.50, 0.10), (0.55, 0.08)], 'gunmetal', sides=10)
    tail(m, 0.55)


def rail(m):
    """The railgun's slug (m48): a steel octagonal dart, its sharp tip, the two copper armature bands that the rails
    push (rust-copper), and a gunmetal base. The blue halo is the game's. 0.24 m across, 0.8 m long."""
    m.lathe('BODY_slug', [(-0.40, 0.015), (-0.30, 0.08), (-0.22, 0.11), (0.34, 0.11), (0.40, 0.09)], 'steel', sides=8)
    for i, y in enumerate((-0.08, 0.16)):
        band(m, 'BODY_armature%d' % i, y, 0.12, 0.08, 'rust', 8)
    band(m, 'BODY_base', 0.38, 0.10, 0.04, 'gunmetal', 8)
    tail(m, 0.40)


def mine(m):
    """The mine layer's canister (m44): an olive drum of five mines, darker caps, a yellow band and two brass rings;
    it bursts over the ground. 0.34 m across, 0.8 m long."""
    m.lathe('BODY_drum', [(-0.40, 0.12), (-0.37, 0.16), (-0.34, 0.17), (0.34, 0.17), (0.37, 0.16), (0.40, 0.12)],
            'paint', sides=12)
    band(m, 'BODY_capf', -0.38, 0.165, 0.05, 'paint2', 12)
    band(m, 'BODY_capb', 0.38, 0.165, 0.05, 'paint2', 12)
    band(m, 'BODY_band', 0.0, 0.175, 0.08, 'yel', 12)
    for i, y in enumerate((-0.22, 0.22)):
        band(m, 'BODY_ring%d' % i, y, 0.175, 0.04, 'brass', 12)
    tail(m, 0.40)


def gas(m):
    """The gas cannon's round, loot of the Horde (m52): a scrap-grey canister shell with two yellow bands, a rust
    brown nose cap and a crimped base. 0.26 m across, 0.65 m long."""
    m.lathe('BODY_shell', [(-0.32, 0.05), (-0.28, 0.10), (-0.20, 0.13), (0.28, 0.13), (0.32, 0.11), (0.33, 0.07)],
            'rgrey', sides=10)
    m.lathe('BODY_cap', [(-0.34, 0.02), (-0.31, 0.06), (-0.27, 0.09)], 'rbrown', sides=10)
    for i, y in enumerate((-0.10, 0.12)):
        band(m, 'BODY_band%d' % i, y, 0.133, 0.07, 'ryel', 10)
    tail(m, 0.33)


BUILD = {'granata': granata, 'cannone': cannone, 'freccia': freccia, 'obice': obice, 'mortaio': mortaio,
         'razzo': razzo, 'razzo_mlrs': razzo_mlrs, 'atgm': atgm, 'seeker': seeker, 'rail': rail, 'mine': mine,
         'gas': gas}

if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        m = Model('PROJ_' + i)
        BUILD[i](m)
        print('PROJ', i, len([o for o in m.objs if o.type == 'MESH']), 'pezzi,', tris(m.objs), 'triangoli')
        if 'export' in args:
            export(m, os.path.join(ROOT, 'assets', 'models', 'proj_%s.glb' % i))
