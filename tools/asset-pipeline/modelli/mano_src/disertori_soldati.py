"""The Deserters by hand (2026-12-23): no models of their own (the director: «puoi usare i modelli del giocatore o
dell'Orda e dipingerli di nero con la X bianca»). Each is a finished hand body, our rifleman, machine gunner, anti-tank
soldier or the Horde's rifleman (mano/<source>.glb), in the Deserters' palette keys (faction fazioni): charcoal black,
a little lighter for the uniform than for the helmet, the straps and the boots, and their sign laid on the
body: broad chalk white bands crossed in an X on the chest, over the shoulders, on the back or the pack, on the pack's
top and on the helmet (the raider's shoulder plates), so it reads from the game's camera too.

Headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/disertori_soldati.py -- export <role ...>
writes tools/asset-pipeline/modelli/mano/disertori_<role>.glb; soldato.py then binds it (ricette/disertori_<role>.toml)."""
import os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy                                                         # noqa: E402
import numpy as np
from mathutils import Vector                                       # noqa: E402
from mathutils.bvhtree import BVHTree                              # noqa: E402
import soldati as SD                                               # noqa: E402
import costruisci as C                                             # noqa: E402
import uomini as U                                                 # noqa: E402

U.use('fazioni')
# two blacks, so the outline is not one block: the uniform a little lighter than the helmet, the straps and the boots
NERO, DIVISA, GESSO = 'fcarbone', 'fcarbone2', 'fgesso'
NOSTRI = {'uniform': DIVISA, 'uniform2': DIVISA, 'helmet': NERO, 'webbing': NERO, 'boot': NERO, 'HELMET': NERO}
# role: (source body, {its colour, or a piece's name: the new key}, pieces left out)
ROLES = {
    'fuciliere': ('soldato_fuciliere', NOSTRI, ()),
    'mitragliere': ('soldato_mitragliere', dict(NOSTRI, CRATE=NERO, AMMO=NERO), ('BANDOLIER',)),
    'anticarro': ('soldato_anticarro', dict(NOSTRI, bare='steel'), ()),
    'predone': ('orda_fuciliere', {'hshirt': NERO, 'hpants': DIVISA, 'rred2': DIVISA, 'steel': NERO, 'leather': NERO,
                                   'grey': 'steel', 'HOOD': NERO, 'HAIR': 'rubber', 'boot': NERO}, ('.spike',)),
}


class Disertore:
    def __init__(self, role):
        self.id = 'disertori_' + role
        self.source, self.keys, self.out = ROLES[role]

    def load(self):
        bpy.ops.import_scene.gltf(filepath=os.path.join(SD.MODELLI, 'mano', self.source + '.glb'))
        home = SD.col('SOLDATO')
        for o in [o for o in bpy.data.objects if o.type == 'MESH']:
            if any(x in o.name if x[0] == '.' else o.name.split('.')[0] == x for x in self.out):
                bpy.data.objects.remove(o, do_unlink=True)
                continue
            for c in list(o.users_collection):
                c.objects.unlink(o)
            home.objects.link(o)
            o.data.transform(o.matrix_world); o.matrix_world.identity()
            for i, m in enumerate(o.data.materials):
                k = m.name.split('.')[1]
                o.data.materials[i] = C.colour_mat(self.keys.get(o.name.split('.')[0], self.keys.get(k, k)), 'fazioni')
        scarf = bpy.data.objects.get('HOOD')
        if scarf:                                                      # round the back of the neck too: it cut into the head
            for v in scarf.data.vertices:
                if v.co.y > -0.03:
                    k = 1 + 0.026 / max(0.05, (v.co.x ** 2 + v.co.y ** 2) ** 0.5); v.co.x *= k; v.co.y *= k
        hair = bpy.data.objects.get('HAIR')
        if hair:                                                       # the crest cut short
            z = min(v.co.z for v in hair.data.vertices)
            for v in hair.data.vertices:
                v.co.z = z + (v.co.z - z) * 0.72; v.co.x *= 1.25
        self.tree = self.surface()
        return self

    def surface(self, only=None):
        """What the bands lie on: the trunk, the plates, the pack; not the head, the limbs, the rockets; or the piece `only`."""
        V, F = [], []
        for o in SD.col('SOLDATO').objects:
            if only:
                if o.name != only:
                    continue
            elif o.name.split('.')[0].split('_')[0] in ('HEAD', 'HELMET', 'HAIR', 'HOOD', 'HAND', 'LEG', 'BOOT', 'AMMO', 'ROCKET', 'ARM', 'PATCH'):
                if o.name != 'PATCH_CHEST':
                    continue
            n = len(V); V += [tuple(v.co) for v in o.data.vertices]; F += [[n + i for i in p.vertices] for p in o.data.polygons]
        return BVHTree.FromPolygons([Vector(v) for v in V], F)

    def band(self, name, a, b, width, way, n=7, t=0.014, on=None, fall=0.0):
        """A band from a to b laid on the body: a and b in the plane across `way`, the direction it is laid along ('y+' on
        the front, 'y-' on the back, 'z-' from above): (x, z) or (x, y). Each row lies flat on
        the highest point under it. `on` one
        piece to lie on (a helmet), whose sides fall as much as `fall`."""
        a, b = np.array(a, float), np.array(b, float)
        d = (b - a) / np.linalg.norm(b - a); s = np.array([-d[1], d[0]]) * width / 2
        deep = []
        tree = self.surface(on) if on else self.tree
        P = [[a + (b - a) * i / (n - 1) + s * k for k in (-1, 0, 1)] for i in range(n)]
        for r in P:
            for x, w in r:
                o, v = {'y+': ((x, -1, w), (0, 1, 0)), 'y-': ((x, 1, w), (0, -1, 0)), 'z-': ((x, w, 2), (0, 0, -1))}[way]
                h = tree.ray_cast(Vector(o), Vector(v))[0]
                deep.append(np.nan if h is None else (h.z if way == 'z-' else h.y))
        D = np.array(deep).reshape(n, 3); up = -1 if way == 'y+' else 1
        out = np.nanmax if up > 0 else np.nanmin                       # flat across, at its outermost: no ragged edges
        with np.errstate(all='ignore'):
            R = np.array([out(d) if not np.isnan(d).all() else np.nan for d in D])
        top = np.nanmedian(R)
        keep = [i for i in range(n) if abs(R[i] - top) < (fall or (0.07 if way == 'z-' else 0.11))]         # a row fallen past the body's edge is left out
        D[:] = R[:, None]
        rings = []
        for i in keep:
            at = lambda k, off: (P[i][k][0], P[i][k][1], D[i][k] + up * off) if way == 'z-' else (P[i][k][0], D[i][k] + up * off, P[i][k][1])
            rings.append([at(0, t), at(1, t), at(2, t), at(2, -0.02), at(0, -0.02)])
        U.skin(name, rings, GESSO)

    def export(self):
        return SD.Soldier.export(self)

    def tris(self):
        return SD.Soldier.tris(self)


def build(S, role):
    """The sign: an X on the chest, the two bands on over the shoulders, an X on the back (the pack, where there is one)."""
    w = 0.088
    (x0, z0), (x1, z1) = ((0.112, 1.36), (0.12, 1.045)) if role == 'fuciliere' else ((0.135, 1.405), (0.165, 1.02))  # his chest plate
    for k, sx in (('0', 1), ('1', -1)):
        S.band('VEST.croce' + k, (x0 * sx, z0), (-x1 * sx, z1), w, 'y+')
        S.band('STRAP.%s.croce' % ('L' if sx > 0 else 'R'), (0.125 * sx, -0.085), (0.125 * sx, 0.125), w, 'z-', n=5)
    if role == 'predone':
        for side in ('L', 'R'):                                        # no helmet: the sign on his shoulder plates
            q = np.array([tuple(v.co) for v in bpy.data.objects['PATCH_SH.' + side].data.vertices])
            (xa, ya, _), (xb, yb, _) = q.min(0) + 0.045, q.max(0) - 0.045
            for k, (a, b) in enumerate((((xa, ya), (xb, yb)), ((xb, ya), (xa, yb)))):
                S.band('PATCH_SH.%s.croce%d' % (side, k), a, b, 0.055, 'z-', n=7, on='PATCH_SH.' + side, fall=0.12)
        for k, sx in (('0', 1), ('1', -1)):
            S.band('PATCH_BACK.croce' + k, (0.135 * sx, 1.405), (-0.165 * sx, 0.99), w, 'y-')
        return
    for k, sx in (('0', 1), ('1', -1)):                                # on the helmet: what the game's camera sees first
        S.band('HELMET.croce' + k, (0.086 * sx, -0.088), (-0.086 * sx, 0.105), 0.062, 'z-', n=9, on='HELMET', fall=0.15)
    x, lo, hi, y0, y1 = {'fuciliere': (0.115, 1.045, 1.375, 0.15, 0.285), 'mitragliere': (0.115, 1.03, 1.535, 0.175, 0.295),
                         'anticarro': (0.105, 1.045, 1.40, 0.175, 0.305)}[role]
    for k, sx in (('0', 1), ('1', -1)):
        S.band('PACK.croce' + k, (x * sx, hi), (-x * sx, lo), 0.075, 'y-', n=5)
        S.band('PACK.cima' + k, (x * sx, y0), (-x * sx, y1), 0.06, 'z-', n=3)


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'export':
        for r in args[1:]:
            SD.clear()
            S = Disertore(r).load()
            build(S, r)
            S.export()
