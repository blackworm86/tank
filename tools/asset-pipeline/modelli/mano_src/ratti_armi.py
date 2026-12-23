"""The weapons of the Desert Rats' super specialists (design/ratti-nuove-unita.md 2), by hand on their sheets
(references/concepts/armafanti_ratti_plasma, armafanti_ratti_railgun) the way of armifanti.py: few flat pieces read by
their outline. The sheets draw both longer than the catalogue's figure: here the catalogue's length holds.

- railgun, 1.8 m: the covert operative's, two flat thick rails one above the other with the empty gap between them (the
  side view; the top view of the sheet draws them side by side and is wrong), a plain fat scope, the bipod in one piece.

u from the butt toward the muzzle, v up from the middle line, metres; the model has the barrel along x, the muzzle
toward -x, down -z, the weapon's left toward -y.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/ratti_armi.py -- export <railgun|all>"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from armifanti import Gun                                           # noqa: E402
from forme import Model, tris, export, ROOT                         # noqa: E402

M, G, R, B = 'gunmetal', 'fgrigio', 'frosa', 'fcatrame'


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


BUILD = {'railgun': (railgun, 1.8)}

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
