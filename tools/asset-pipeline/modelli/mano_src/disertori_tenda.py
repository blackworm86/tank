"""The Deserters' black army tent, by hand (2026-12-22, step 133; catalogo.toml disertori_tenda), on the Studio's sheet
references/concepts/disertori_tenda/disertori_tenda-c01.png, with the Horde structures' kit (orda_strutture.Kit); no
Meshy.

Measured on the sheet against its 0-5 m bar: a square military tent 5 m long and 4 m wide, its straight walls 1.6 m
high, its ridge at 2.6 m along the length; heavy charcoal canvas with slate-blue seams along the eaves, the ridge and
the corners; one big chalk-white X across the whole roof, a stroke from each corner over the ridge to the opposite
one, 0.45 m wide, so that from above the tent says «Deserters»; thick wooden poles, the front flap rolled up over a
dark doorway, two windows on the back wall; guy ropes to chunky stakes 1 m out; two black ammunition crates and a
folding stool by the door.
Destroyed (`_distrutta`): collapsed flat over its poles, one pole snapped and sticking up, burnt holes in the canvas,
the white X still showing in pieces, the crates knocked over.

One mesh of the palette's colours each, at most 1200 triangles (a structure's budget); poles and ropes at least as
thick as the Horde's tent's. Frame: Blender's, front -Y, up +Z, metres, the origin on the ground in the middle.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/disertori_tenda.py -- export"""
import os, sys, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib
import orda_strutture as OS
importlib.reload(OS)
from mathutils import Vector

L1 = OS.L1
LEN, WID, EAVE, RIDGE = 5.0, 4.0, 1.6, 2.6
X_W = 0.45                       # the white X's strokes


def roof_pt(x, t, sy, off=0.0):
    """A point on the roof's slope `sy` (-1 the front, +1 the back): `x` along the ridge, `t` metres down from it,
    `off` out of the canvas."""
    run, rise = WID / 2, RIDGE - EAVE
    L = math.hypot(run, rise)
    c, s = run / L, rise / L
    return Vector((x, sy * t * c, RIDGE - t * s)) + Vector((0, sy * s, c)) * off


def slope_len():
    return math.hypot(WID / 2, RIDGE - EAVE)


def stroke(k, sy, x_low, key='fgesso'):
    """One stroke of the X on slope `sy`: from the ridge's middle (x 0) down to the eave at `x_low`, a flat band 3 cm
    thick on the canvas."""
    Ls = slope_len()
    pts = []
    for t in (0.0, Ls):
        x = x_low * t / Ls
        for dx in (-X_W / 2, X_W / 2):
            for off in (0.015, 0.045):
                pts.append(tuple(roof_pt(x + dx, t, sy, off)))
    k.solid(pts, key)


def tenda(k, broken=False):
    hl, hw = LEN / 2, WID / 2
    stakes = [(x, sy * (hw + 1.0)) for x in (-hl, 0.0, hl) for sy in (-1, 1)] + [(sx * (hl + 0.9), 0.0) for sx in (-1, 1)]
    for x, y in stakes:
        k.box(x - 0.09, x + 0.09, y - 0.09, y + 0.09, 0.0, 0.34, 'rope')
    if not broken:
        # the canvas: the walls and the pitched roof in one prism along the length
        prof = [(-hw, 0.0), (hw, 0.0), (hw, EAVE), (0.0, RIDGE), (-hw, EAVE)]
        k.solid([(x, y, z) for x in (-hl, hl) for y, z in prof], 'fcarbone')
        # the slate-blue seams: the eaves, the ridge, the gables' edges, the walls' corners
        for sy in (-1, 1):
            k.beam((-hl - 0.03, sy * (hw + 0.02), EAVE), (hl + 0.03, sy * (hw + 0.02), EAVE), 0.12, 'fardesia')
            for sx in (-1, 1):
                k.beam((sx * (hl + 0.02), sy * hw, EAVE), (sx * (hl + 0.02), 0.0, RIDGE), 0.1, 'fardesia')
                k.box(sx * hl - 0.05, sx * hl + 0.05, sy * hw - 0.05, sy * hw + 0.05, 0.0, EAVE, 'fardesia')
        k.beam((-hl - 0.05, 0.0, RIDGE + 0.02), (hl + 0.05, 0.0, RIDGE + 0.02), 0.14, 'fardesia')
        # the white X: a stroke from each corner up to the ridge's middle and down to the opposite corner
        for sy in (-1, 1):
            for x_low in (-hl + X_W / 2, hl - X_W / 2):
                stroke(k, sy, x_low)
        # the door in the middle of the front, the flap rolled up over it; two windows on the back wall
        k.box(-0.65, 0.65, -hw - 0.03, -hw + 0.3, 0.0, 1.5, 'rubber')
        k.beam((-0.8, -hw - 0.12, 1.6), (0.8, -hw - 0.12, 1.6), 0.24, 'fcarbone', sides=6)
        for x in (-1.2, 1.2):
            k.box(x - 0.42, x + 0.42, hw - 0.02, hw + 0.03, 0.85, 1.3, 'fardesia')
            k.box(x - 0.34, x + 0.34, hw, hw + 0.05, 0.92, 1.23, 'rubber')
        # the poles: at the door's sides and under the ridge's ends, standing out of the canvas
        for x in (-0.8, 0.8):
            k.box(x - 0.09, x + 0.09, -hw - 0.16, -hw + 0.02, 0.0, EAVE + 0.12, 'rope')
        for sx in (-1, 1):
            k.box(sx * (hl + 0.06) - 0.09, sx * (hl + 0.06) + 0.09, -0.09, 0.09, 0.0, RIDGE + 0.2, 'rope')
        # the guy ropes: the eaves' corners and middles, and the ridge's ends, to the stakes
        for x, y in stakes:
            a = (x, math.copysign(hw + 0.05, y), EAVE + 0.05) if y else (math.copysign(hl + 0.06, x), 0.0, RIDGE + 0.1)
            k.beam(a, (x, y, 0.3), 0.1, 'rope')
        # by the door: two black ammunition crates stacked, a folding stool
        k.box(-1.95, -1.25, -hw - 0.75, -hw - 0.25, 0.0, 0.42, 'fcarbone')
        k.cbox((-1.6, -hw - 0.5, 0.6), (0.6, 0.42, 0.36), 'fcarbone', rz=8)
        k.box(-1.92, -1.28, -hw - 0.27, -hw - 0.23, 0.12, 0.3, 'fardesia')                 # a crate's slate band
        for d in (-1, 1):
            k.beam((1.35, -hw - 0.55 + d * 0.18, 0.0), (1.35, -hw - 0.55 - d * 0.18, 0.45), 0.06, 'gunmetal')
            k.beam((1.75, -hw - 0.55 + d * 0.18, 0.0), (1.75, -hw - 0.55 - d * 0.18, 0.45), 0.06, 'gunmetal')
        k.box(1.3, 1.8, -hw - 0.72, -hw - 0.38, 0.45, 0.5, 'gunmetal')
    else:
        # the canvas collapsed over its poles: a low heap, higher where the right ridge pole still props it
        k.solid([(-hl - 0.1, -hw - 0.2, 0.0), (-hl - 0.1, hw + 0.2, 0.0), (-hl + 0.3, 0.1, 0.55), (0.3, -0.3, 0.7),
                 (0.3, hw + 0.1, 0.2), (0.3, -hw - 0.2, 0.15)], 'fcarbone')
        k.solid([(0.1, -hw - 0.2, 0.0), (0.1, hw + 0.2, 0.0), (0.4, -0.2, 0.7), (hl + 0.1, -hw - 0.1, 0.0),
                 (hl + 0.1, hw + 0.1, 0.0), (hl - 0.2, 0.0, 1.15), (1.4, 0.3, 0.6)], 'fcarbone')
        # the white X in pieces, lying on the heap; burnt holes
        for (x, y, z, sx, sy, rz, ry, key) in [(-1.6, -0.6, 0.42, 1.3, X_W, 38, 8, 'fgesso'),
                                               (-1.4, 0.7, 0.40, 1.0, X_W, -40, -6, 'fgesso'),
                                               (1.5, 0.6, 0.66, 1.2, X_W, 36, 12, 'fgesso'),
                                               (1.2, -0.9, 0.42, 0.9, X_W, -34, 0, 'fgesso'),
                                               (-0.5, 0.2, 0.62, 0.9, 0.7, 10, 0, 'rubber'),
                                               (0.9, -0.2, 0.68, 0.8, 0.6, -25, 0, 'rubber'),
                                               (2.1, 1.1, 0.35, 0.7, 0.5, 15, 0, 'rubber'),
                                               (-2.2, -1.2, 0.2, 0.6, 0.5, 0, 0, 'rubber')]:
            # over the heap's top (first look, 2026-12-22: at the heap's height the white pieces sank into it)
            k.cbox((x, y, z + (0.2 if key == 'fgesso' else 0.12)), (sx, sy, 0.05), key, rz=rz, ry=ry)
        k.beam((-hl - 0.1, -hw - 0.15, 0.06), (hl + 0.1, -hw - 0.15, 0.06), 0.12, 'fardesia')
        # the snapped door pole sticking up, its top part on the ground; the left ridge pole fallen
        k.beam((-0.8, -hw - 0.1, 0.0), (-0.6, -hw - 0.25, 1.05), L1, 'rope')
        k.beam((-0.4, -hw - 0.5, 0.09), (0.6, -hw - 1.1, 0.09), L1, 'rope')
        k.beam((hl + 0.06, 0.0, 0.0), (hl - 0.15, 0.05, 1.25), L1, 'rope')
        k.beam((-hl + 0.2, 0.0, 0.09), (-hl - 0.6, 2.2, 0.09), L1, 'rope')
        for x, y in stakes[::2]:
            k.beam((x, y, 0.05), (x * 0.85, y * 0.6, 0.05), 0.1, 'rope')
        # the crates knocked over, the stool flat
        k.cbox((-1.7, -hw - 0.7, 0.21), (0.7, 0.5, 0.42), 'fcarbone', rz=25)
        k.cbox((-0.9, -hw - 1.2, 0.18), (0.6, 0.42, 0.36), 'fcarbone', rz=-50, ry=90)
        k.cbox((1.6, -hw - 0.6, 0.04), (0.5, 0.34, 0.06), 'gunmetal', rz=30)


BUILD = {'disertori_tenda': (tenda, 'distrutta')}


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for i, (fn, state) in BUILD.items():
        for second in (False, True):
            k = OS.Kit(i + ('_' + state if second else ''))
            fn(k, second)
            n, cols = k.tris(), k.colours()
            one = k.finish()
            print('STRUTTURA', one.name, n, 'triangoli,', len(cols), 'colori', cols, 'misure',
                  [round(v, 2) for v in one.dimensions])
            if 'export' in args:
                k.export(os.path.join(OS.ROOT, 'assets', 'models', one.name + '.glb'))
