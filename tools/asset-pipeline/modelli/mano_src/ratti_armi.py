"""The weapons of the Desert Rats' two super specialists (design/ratti-nuove-unita.md 2), by hand on their sheets
(references/concepts/armafanti_ratti_plasma, armafanti_ratti_railgun) the way of armifanti.py: few flat pieces read by
their outline. The sheets draw both longer than the catalogue's figure: here the catalogue's length holds.

- plasma, 2.0 m: the powered armour's, carried on the hip under the right arm (the director, 2026-12-23). A narrow rear
  that passes between the cage and the right forearm, no shoulder stock; a rear grip under it for the right gripper;
  a thick round handle straight out to the LEFT of the barrel, right before the pink chamber, for the left one, with
  which the weapon is swung. Where the grippers hold is the recipe's `prese`.
- railgun, 1.8 m: the covert operative's, two flat thick rails one above the other with the empty gap between them (the
  side view; the top view of the sheet draws them side by side and is wrong), a plain fat scope, the bipod in one piece.

u from the butt toward the muzzle, v up from the middle line, metres; the model has the barrel along x, the muzzle
toward -x, down -z, the weapon's left toward -y.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_armi.py -- export <plasma|railgun|all>"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from armifanti import Gun                                           # noqa: E402
from forme import Model, tris, export, ROOT                         # noqa: E402

M, G, R, B = 'gunmetal', 'fgrigio', 'frosa', 'fcatrame'

# the plasma gun's two holds, the middle of each: u, v, across (minus: to its left), metres. The rear grip leans, its top
# forward, square to a forearm that comes down to it; the handle lies level, at a right angle to the barrel.
GRIP = (0.40, -0.225, 0.115)
GRIP_LEAN = 0.42            # u for each metre up
HANDLE = (1.045, 0.0, -0.435)


def plasma(g):
    """The plasma machine gun: the narrow rear, the grip under it, the short casing with the slanted pink stripe, the power
    cell under it, the round pink chamber, the collar with the handle to the left, the dark barrel and its rings. 2.0 m."""
    g.box('rear', 0.0, 0.13, -0.075, 0.07, 0.11, M)
    g.part('receiver', [(0.12, -0.06), (0.12, 0.06), (0.46, 0.075), (0.56, 0.115), (0.56, -0.10), (0.47, -0.065)], 0.10, G)
    g.part('body', [(0.54, -0.11), (0.54, 0.10), (0.58, 0.135), (0.78, 0.135), (0.78, -0.13), (0.58, -0.13)], 0.24, G)
    g.part('stripe', [(0.55, 0.128), (0.66, 0.142), (0.76, -0.137), (0.64, -0.137)], 0.254, R)
    g.box('cell', 0.60, 0.80, -0.235, -0.12, 0.23, M)
    g.box('cell_band', 0.65, 0.75, -0.245, -0.115, 0.242, G)
    g.box('rail', 0.56, 0.76, 0.13, 0.165, 0.11, M)
    g.lathe_x('chamber', [(0.77, 0.10), (0.81, 0.14), (0.95, 0.14), (0.99, 0.10)], 0.0, R, sides=8)
    g.box('under', 0.76, 1.24, -0.205, -0.14, 0.08, G)
    # the collar the handle is fixed to, a strong block round the barrel
    g.box('collar', 0.98, 1.11, -0.15, 0.125, 0.19, M)
    u, v, y = GRIP
    for tag, w, r, key in (('grip', 0.16, 0.034, M),):
        g.part(tag, [(u + (z - v) * GRIP_LEAN + du, z) for du, z in ((-r, v - w), (r, v - w), (r, -0.05), (-r, -0.05))], 0.062, key, y=y)
    g.box('grip_foot', u - 0.16 * GRIP_LEAN - 0.045, u - 0.16 * GRIP_LEAN + 0.045, v - 0.185, v - 0.155, 0.08, M, y=y)
    g.box('grip_root', u - 0.02, u + 0.13, -0.085, -0.045, y + 0.05, M, y=y / 2)
    u, v, y = HANDLE
    g.m.cyl(g.name('handle_root'), (g.L / 2 - u, -0.115, v), 0.058, 0.07, M, axis='Y', sides=8)
    g.m.cyl(g.name('handle'), (g.L / 2 - u, (-0.10 - 0.59) / 2, v), 0.036, 0.49, B, axis='Y', sides=8)
    g.m.cyl(g.name('handle_end'), (g.L / 2 - u, -0.605, v), 0.058, 0.045, M, axis='Y', sides=8)
    g.tube('barrel', 1.10, 1.92, 0.0, 0.078, M)
    for i, u in enumerate((1.23, 1.47, 1.71)):
        g.tube('ring_%d' % i, u, u + 0.10, 0.0, 0.14, M, sides=8)
    g.tube('mouth', 1.90, 2.0, 0.0, 0.058, B)


def railgun(g):
    """The precision railgun: the shoulder stock, the casing with the pink cell on its sides, the grip and the small
    magazine, one fat scope, the two flat rails with the gap between them, the squared muzzle, the bipod folded. 1.8 m."""
    g.part('stock', [(0.0, 0.045), (0.24, 0.04), (0.36, 0.03), (0.36, -0.035), (0.26, -0.035), (0.14, -0.13), (0.0, -0.15)], 0.055, G)
    g.box('butt', 0.0, 0.035, -0.16, 0.055, 0.065, M)
    g.part('body', [(0.33, -0.036), (0.33, 0.055), (0.38, 0.085), (0.88, 0.085), (0.88, -0.10), (0.57, -0.10), (0.50, -0.036)], 0.085, G)
    g.box('cell', 0.56, 0.82, -0.045, 0.05, 0.13, R)
    g.part('grip', [(0.405, -0.03), (0.45, -0.03), (0.425, -0.20), (0.38, -0.20)], 0.045, M)
    g.box('magazine', 0.60, 0.74, -0.165, -0.09, 0.06, M)
    g.tube('scope', 0.46, 0.94, 0.16, 0.05, M)
    g.box('mount', 0.58, 0.78, 0.08, 0.12, 0.04, M)
    for tag, v in (('up', 0.075), ('down', -0.075)):
        lo, hi = v - 0.0375, v + 0.0375
        g.box('sleeve_' + tag, 0.86, 1.14, lo - 0.008, hi + 0.008, 0.095, G)
        g.box('rail_' + tag, 1.13, 1.68, lo, hi, 0.075, M)
    g.box('muzzle', 1.66, 1.80, -0.125, 0.125, 0.10, M)
    g.part('bipod', [(1.20, -0.11), (1.28, -0.11), (1.60, -0.155), (1.60, -0.18), (1.20, -0.15)], 0.11, M)


BUILD = {'plasma': (plasma, 2.0), 'railgun': (railgun, 1.8)}

if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        m = Model('ARMAFANTI_ratti_' + i)
        f, L = BUILD[i]
        f(Gun(m, L))
        print('ARMAFANTI', i, len(m.objs), 'pezzi,', tris(m.objs), 'triangoli')
        if 'export' in args:
            export(m, os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'armafanti_ratti_%s.glb' % i))
