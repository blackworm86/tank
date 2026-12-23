"""The factions' men by hand, each over his own Meshy model (2026-12-23): what the faction scripts share
(mercanti_soldati.py, coloni_soldati.py, culto_soldati.py, ratti_soldati.py, disertori_soldati.py). The way is our
soldiers' (soldati.py, design/pipeline-modelli.md 6.1); the calco is traced more closely: a ring round the body is cast
on Meshy's surface (`Uomo.ring`), not two half widths read off it, and each side of a ring may have its own palette key
(`skin`), so a striped coat is one closed piece whose bands run on from the shoulders to the hem.

    U = Uomo('mercanti_guardia', 'assets/models/soldier_rifle.glb').load()
`height` is the calco's whole height in metres: 1.79 for a man in a soldier's hat or helmet, more under a tall hat or a
hood, so that the hands, the shoulders and the feet come where the skeleton has them.

    <blender> -b --factory-startup -P mano_src/uomini.py -- misura <id> <skeleton .glb> <height> <z ...>
prints the calco's sections: the radius and the texture's colour every 15 degrees."""
import os, sys, math
import numpy as np
import bpy, bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import soldati as SD                                               # noqa: E402
from soldati import EX, EY, EZ, new_obj, loft, stack               # noqa: E402

C = SD.C
FACTION = ['mercanti']


def finish(o, me, bm, key):
    """soldati.finish with the faction's palette; `key` one palette key, or the piece's list of keys (the faces'
    material_index already set)."""
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    for k in ([key] if isinstance(key, str) else key):
        me.materials.append(C.colour_mat(k, FACTION[0]))
    return o


def use(faction, *modules):
    """Every piece from here on in `faction`'s palette, whichever module builds it."""
    FACTION[0] = faction
    for m in (SD,) + modules:
        m.finish = finish


class Uomo(SD.Soldier):
    """A faction man: his own calco in references/meshy/<id>/, the game's skeleton, the pieces (collection SOLDATO)."""

    def __init__(self, ident, skeleton, height=1.79):
        super().__init__(ident, skeleton)
        self.id = ident
        self.R = dict(self.R, misura={'altezza': height}, scala_su='altezza')

    def load(self):
        super().load()
        me = self.calco.data
        me.calc_loop_triangles()
        self.T = np.array([tuple(t.vertices) for t in me.loop_triangles])
        self.V = np.array([tuple(v.co) for v in me.vertices])
        self.tree = BVHTree.FromPolygons([tuple(v) for v in self.V], [tuple(t) for t in self.T.tolist()])
        self.tuv = self.img = None
        nodes = [n for sl in self.calco.material_slots if sl.material and sl.material.use_nodes
                 for n in sl.material.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image]
        if nodes and me.uv_layers:
            uv = me.uv_layers.active.data
            self.tuv = np.array([[tuple(uv[i].uv) for i in t.loops] for t in me.loop_triangles])
            im = nodes[0].image
            self.img = np.array(im.pixels[:]).reshape(im.size[1], im.size[0], 4)[:, :, :3]
        return self

    def hits(self, o, d, rmax):
        """The calco's surface along a ray from o: [(distance, triangle)] up to rmax, nearest first."""
        o, d = Vector(o), Vector(d).normalized()
        out, t0 = [], 0.0
        while t0 < rmax:
            p, _, i, t = self.tree.ray_cast(o + d * t0, d, rmax - t0)
            if p is None:
                break
            out.append((t0 + t, i)); t0 += t + 1e-4
        return out

    def colour(self, p, tri):
        """The texture's colour (sRGB, 0..255) at p on triangle tri."""
        if self.img is None:
            return (0, 0, 0)
        a, b, c = self.V[self.T[tri]]
        m = np.array([b - a, c - a]).T
        w = np.linalg.lstsq(m, np.array(p) - a, rcond=None)[0]
        uv = self.tuv[tri]; q = uv[0] * (1 - w.sum()) + uv[1] * w[0] + uv[2] * w[1]
        h, wd = self.img.shape[:2]
        return tuple(int(round(255 * x)) for x in self.img[int(q[1] % 1 * h) % h, int(q[0] % 1 * wd) % wd])

    def ring(self, z, n=12, c=(0.0, 0.02), xm=0.22, yf=-0.30, yb=0.30, angles=None, sym=True, grow=0.0, last=True):
        """A horizontal ring on the calco's surface at z: from (c, z) out every way, the last surface inside the box
        |x - cx| <= xm, yf <= y <= yb (the box's own edge where there is none: a merged arm, a pack cut off). `sym`: the
        two sides' mean, so a leaning Meshy body comes out straight; 'R': his right side alone, mirrored
        (a bag hangs on the other). Points anticlockwise from +x, angles in degrees
        (default the n sides' corners, half a side off the axes)."""
        ang = [360.0 * (k + 0.5) / n for k in range(n)] if angles is None else list(angles)

        def cast(a):
            dx, dy = math.cos(math.radians(a)), math.sin(math.radians(a))
            lim = min(xm / abs(dx) if abs(dx) > 1e-6 else 9, ((yb - c[1]) if dy > 0 else (c[1] - yf)) / abs(dy) if abs(dy) > 1e-6 else 9)
            h = [t for t, _ in self.hits((c[0], c[1], z), (dx, dy, 0), lim)]
            return (h[-1] if last else h[0]) if h else lim
        out = []
        for a in ang:
            m = 180.0 - a
            r = (cast(a if math.cos(math.radians(a)) < 0 else m) if sym == 'R' else (cast(a) + cast(m)) / 2 if sym else cast(a))
            r += grow
            out.append((c[0] + r * math.cos(math.radians(a)), c[1] + r * math.sin(math.radians(a)), z))
        return out


def mirrored(right, f, back=90.0, front=270.0):
    """The corner angles of a ring from its left half (x > 0): `right` from +x round toward the back, `f` from the front
    round to +x; the other half mirrored. The coat's stripes run between these corners."""
    return ([*right, back] + [180.0 - a for a in reversed(right)] + [(180.0 - a) % 360 for a in reversed(f)] + [front] + list(f))


def front_y(S, x, z, y0=-0.6):
    """The calco's front at (x, z): y of its first surface seen from the front, the two sides' mean."""
    h = [q[0][0] + y0 for q in (S.hits((sx * x, y0, z), (0, 1, 0), 1.0) for sx in (1, -1)) if q]
    return sum(h) / len(h) if h else 0.0


def on_front(S, name, outline, key, out=0.012, t=0.02):
    """A flat cut of cloth laid on the calco's front: outline [(x, z)], its face `out` proud of the surface there."""
    A = [(x, front_y(S, abs(x), z) - out, z) for x, z in outline]
    return SD.prism(name, A, [(x, y + t, z) for x, y, z in A], key)


def side_y(S, x, z, back=False, sides=(1, -1)):
    """The calco's surface at (x, z) seen from the front, or from behind: y, the mean of the given sides; None where there
    is nothing."""
    y0, d = (0.8, -1) if back else (-0.8, 1)
    h = [y0 + d * q[0][0] for q in (S.hits((sx * x, y0, z), (0, d, 0), 1.6) for sx in sides) if q]
    return sum(h) / len(h) if h else None


def seat(key, z=(0.79, 0.88, 0.985)):
    """The trousers' seat and belly, where a coat or a poncho hangs open over them."""
    skin('BELT.seat', [oval(z[0], 0.12, 0.085, 0.01, n=10), oval(z[1], 0.165, 0.118, -0.008, n=10),
                       oval(z[2], 0.155, 0.112, -0.014, n=10)], key)


def drape(S, name, rows, keys, back=False, sides=(-1,), fold=(1.0, 0.66, 0.33, 0.0), t=0.02, inside=None, out=0.0,
          deep=0.10):
    """A cloth panel hanging free in front, or behind: rows from the top down [(z, half width, drop, z read)]: `drop` how
    much lower its middle hangs, `z read` the height the calco's folds are read at (above its ragged edge). `sides`: the
    side of the calco to read (the one with no bag on it), `deep` the least distance from the body's middle."""
    F = [-f for f in fold[:-1]] + [f for f in reversed(fold)]
    s = 1 if back else -1
    out_rows = []
    for z, half, drop, zr in rows:
        y, last = {}, None
        for f in reversed(fold):
            q = side_y(S, f * half * 0.96, zr, back, sides)
            q = last if q is None else q
            last = s * max(deep, s * q, s * last - 0.06 if last is not None else deep); y[f] = last + s * out
        out_rows.append([(f * half, y[abs(f)], z - drop * (1 - abs(f))) for f in F])
    return sheet(name, out_rows, keys, t=t, c=(0.0, -s * 1.5), inside=inside)


def cape(S, top, low, hy, key, hem=None, band=0.2, n=8):
    """The wide short sleeve a poncho makes over each arm: `top` its upper edge, `low` its lower one, each a line of (x, z)
    from the neck to the opening, a ring at each point; `hy` its half depths there; `hem` the key of a band over the last `band` of it."""
    top, low = [tuple(p) for p in top], [tuple(p) for p in low]
    lerp = lambda p, q, t: tuple(np.array(p) + (np.array(q) - np.array(p)) * t)
    ts = [i / (len(top) - 1) for i in range(len(top))]
    if hem:
        top.insert(-1, lerp(top[-2], top[-1], 1 - band)); low.insert(-1, lerp(low[-2], low[-1], 1 - band))
        ts.insert(-1, ts[-2] + (1 - ts[-2]) * (1 - band))
    for side, sx in (('L', 1), ('R', -1)):
        rings = []
        for q, a, b in zip(ts, top, low):
            a, b = np.array(a), np.array(b)
            c, h = (a + b) / 2, (a - b) / 2 * SD.K8
            y = (hy[0] + (hy[1] - hy[0]) * q) * SD.K8
            rings.append([(sx * (c[0] + h[0] * math.sin(w)), 0.02 + y * math.cos(w), c[1] + h[1] * math.sin(w))
                          for w in (2 * math.pi * (k + 0.5) / n for k in range(n))])
        skin('ARM.%s.cape' % side, rings, (lambda r, k: hem if hem and r == len(ts) - 2 else key))


def recolour(prefix, key):
    """Pieces built by soldati.py in a fixed colour, in another palette key (gloves for bare hands)."""
    for o in SD.col('SOLDATO').objects:
        if o.name.split('.')[0] == prefix:
            o.data.materials.clear(); o.data.materials.append(C.colour_mat(key, FACTION[0]))


def paint_back(names, boxes, key):
    """A mark painted on the back of the pieces `names`: their faces cut along the edges of each box ((x0, z0), (x1, z1))
    and those inside, turned backward, given the colour `key`; it moves with the cloth, being the cloth."""
    for n in names:
        o = bpy.data.objects[n]; me = o.data
        bm = bmesh.new(); bm.from_mesh(me)
        for (x0, z0), (x1, z1) in boxes:
            for co, no in (((x0, 0, 0), (1, 0, 0)), ((x1, 0, 0), (1, 0, 0)), ((0, 0, z0), (0, 0, 1)), ((0, 0, z1), (0, 0, 1))):
                fs = [f for f in bm.faces if f.normal.y > 0.2 and min(v.co.x for v in f.verts) < x1 and max(v.co.x for v in f.verts) > x0
                      and min(v.co.z for v in f.verts) < z1 and max(v.co.z for v in f.verts) > z0]
                bmesh.ops.bisect_plane(bm, geom=list({*fs, *(e for f in fs for e in f.edges), *(v for f in fs for v in f.verts)}),
                                       plane_co=co, plane_no=no, dist=1e-4)
        me.materials.append(C.colour_mat(key, FACTION[0])); i = len(me.materials) - 1
        for f in bm.faces:
            c = f.calc_center_median()
            if f.normal.y > 0.2 and any(x0 < c.x < x1 and z0 < c.z < z1 for (x0, z0), (x1, z1) in boxes):
                f.material_index = i
        bm.to_mesh(me); bm.free()


def hood(rows, crown, key, open_deg=54.0, n=12, inside=None, name='HOOD'):
    """A cloth hood round a bare head: `rows` its open part from the shoulders up to the brow, `crown` the closed part over
    it to the point, each (z, rx, ry, yc, slope): an oval tipped along y by the slope. The opening is `open_deg` each side of
    the front; `inside` the lining's key (the face in shadow)."""
    def pt(r, a):
        z, rx, ry, yc, sl = r
        y = yc + ry * math.sin(math.radians(a))
        return (rx * math.cos(math.radians(a)), y, z + sl * y)
    ang = [-90.0 + open_deg + (360.0 - 2 * open_deg) * k / (n - 2) for k in range(n - 1)]
    sheet(name, [[pt(r, a) for a in ang] for r in rows], key, t=0.016, c=(0.0, 0.0), inside=inside)
    full = ang + [270.0]                                               # the brow's point in the middle of the front
    skin(name + '.top', [[pt(r, a) for a in full] for r in [rows[-1]] + list(crown)], key)


def mantle(name, rows, key, n=12):
    """A cape lying on the shoulders: rows [(z at the sides, rx, ry, yc, how much lower in front and behind)]."""
    out = []
    for z, rx, ry, yc, drop in rows:
        w = [2 * math.pi * (k + 0.5) / n for k in range(n)]
        out.append([(rx * math.cos(q), yc + ry * math.sin(q), z - drop * abs(math.sin(q)) ** 1.5) for q in w])
    skin(name, out, key)


def trousers(S, key, zs, n=8, rmax=0.125, grow=0.0, name='LEG'):
    """The legs on the calco's own trousers, inside a coat's skirt too: at each z the first surface met from the leg's
    middle, the two legs' mean, centred again on what was found; a height given as (z, grow) is widened by grow (< 0 where
    the calco's leg is merged with the coat over it). `key` one key or a function (row, side)."""
    th, sh = S.B['thigh.L'], S.B['shin.L']
    rings, above = [], [rmax] * n
    for z in zs:
        z, more = z if isinstance(z, tuple) else (z, 0.0)
        a, b = (th if z > sh[0][2] else sh)
        t = (a[2] - z) / (a[2] - b[2]); c = a + (b - a) * t
        cx, cy = c[0], c[1]
        for _ in range(3):
            pts, now = [], []
            for k in range(n):
                w = 2 * math.pi * (k + 0.5) / n; dx, dy = math.cos(w), math.sin(w)
                lim = min(rmax, (cx - 0.006) / -dx) if dx < -1e-6 else rmax
                r = []
                for sx in (1, -1):
                    h = S.hits((cx * sx, cy, z), (dx * sx, dy, 0), lim)
                    if h:
                        r.append(h[0][0])
                r = min(lim, sum(r) / len(r) if r else above[k])
                now.append(r)
                pts.append((cx + (r + grow + more) * dx, cy + (r + grow + more) * dy, z))
            q = np.array(pts)
            cx, cy = (q[:, 0].min() + q[:, 0].max()) / 2, (q[:, 1].min() + q[:, 1].max()) / 2
        rings.append(pts); above = now
    for side, sx in (('L', 1), ('R', -1)):
        skin(name + '.' + side, [[(x * sx, y, z) for x, y, z in r] for r in rings], key)


def boots(S, key, top=0.30, shoe=False, name='BOOT', zs=(0.20, 0.13, 0.085, 0.045)):
    """The boots on the calco: at each height an eight-sided ring with the calco's own width and length there, the two
    feet's mean: the shaft from `top`, the ankle, the foot and its sole; `shoe` no shaft."""
    rings = []
    for z in ((0.115,) + tuple(q for q in zs if q < 0.1) if shoe else (top,) + tuple(zs)) + (0.0,):
        b = []
        for sx in (1, -1):
            q = S.P[(np.abs(S.P[:, 2] - max(z, 0.02)) < 0.012) & (S.P[:, 0] * sx > 0.01) & (np.abs(S.P[:, 0]) < 0.3)]
            x = q[:, 0] * sx
            b.append((x.min(), x.max(), q[:, 1].min(), q[:, 1].max()))
        x0, x1, y0, y1 = np.mean(b, axis=0)
        rings.append(oval(z, (x1 - x0) / 2 * SD.K8, (y1 - y0) / 2 * SD.K8, (y0 + y1) / 2, 8, x0=(x0 + x1) / 2))
    for side, sx in (('L', 1), ('R', -1)):
        skin(name + '.' + side, [[(x * sx, y, z) for x, y, z in r] for r in rings], key)


def brim(S, z0, r0):
    """A hat's brim on the calco, its rim the points over z0 farther than r0 from the head's axis: (z at the axis, its
    slope along y, the rim's middle y, half width, half depth)."""
    q = S.V[(S.V[:, 2] > z0) & (np.hypot(S.V[:, 0], S.V[:, 1]) > r0)]
    b, a = np.polyfit(q[:, 1], q[:, 2], 1)
    yc = (q[:, 1].min() + q[:, 1].max()) / 2
    print('brim z %.3f slope %.3f yc %.3f half %.3f x %.3f' % (a, b, yc, (q[:, 0].max() - q[:, 0].min()) / 2, (q[:, 1].max() - q[:, 1].min()) / 2))
    return a, b, yc, (q[:, 0].max() - q[:, 0].min()) / 2, (q[:, 1].max() - q[:, 1].min()) / 2


def oval(z, rx, ry, yc=0.0, n=12, slope=0.0, x0=0.0):
    """A horizontal oval ring of n corners, tipped along y by `slope` (z the height at y 0): hats, brims, collars."""
    out = []
    for k in range(n):
        w = 2 * math.pi * (k + 0.5) / n
        y = yc + ry * math.sin(w)
        out.append((x0 + rx * math.cos(w), y, z + slope * y))
    return out


def skin(name, rings, keys, caps=(True, True), closed=True):
    """Rings of points (the same number each) joined into a tube; `keys` one key, or one for each side of the ring (side
    k between corner k and k + 1), or a function (row, side) -> key. `closed` False leaves the last side open."""
    n = len(rings[0]); sides = n if closed else n - 1
    at = keys if callable(keys) else (lambda r, k: keys if isinstance(keys, str) else keys[k])
    mats = []
    o, me = new_obj(name)
    bm = bmesh.new()
    R = [[bm.verts.new(tuple(p)) for p in r] for r in rings]

    def face(vs, key):
        if key not in mats:
            mats.append(key)
        bm.faces.new(vs).material_index = mats.index(key)
    for i, (a, b) in enumerate(zip(R, R[1:])):
        for k in range(sides):
            face([a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]], at(i, k))
    if closed and caps[0]:
        face(list(reversed(R[0])), at(0, 0))
    if closed and caps[1]:
        face(R[-1], at(len(R) - 2, 0))
    return finish(o, me, bm, mats)


def sheet(name, rows, keys, t=0.014, c=(0.0, 0.02), inside=None):
    """A hanging cloth, open: rows of points along its width (a coat's skirt from the front edge round to the back), a
    skin `t` thick inward of them, toward the axis through c. `keys` as in `skin`, one for each step of the row; `inside`
    the lining's key (default the same as outside)."""
    n = len(rows[0]); steps = n - 1
    at = keys if callable(keys) else (lambda r, k: keys if isinstance(keys, str) else keys[k])
    mats = []
    o, me = new_obj(name)
    bm = bmesh.new()

    def inner(p):
        d = np.array([p[0] - c[0], p[1] - c[1], 0.0]); d /= max(np.linalg.norm(d), 1e-6)
        return tuple(np.array(p) - d * t)
    A = [[bm.verts.new(tuple(p)) for p in r] for r in rows]
    Bv = [[bm.verts.new(inner(p)) for p in r] for r in rows]

    def face(vs, key):
        if key not in mats:
            mats.append(key)
        bm.faces.new(vs).material_index = mats.index(key)
    for i in range(len(rows) - 1):
        for k in range(steps):
            face([A[i][k], A[i][k + 1], A[i + 1][k + 1], A[i + 1][k]], at(i, k))
            face([Bv[i][k + 1], Bv[i][k], Bv[i + 1][k], Bv[i + 1][k + 1]], inside or at(i, k))
        face([A[i][0], A[i + 1][0], Bv[i + 1][0], Bv[i][0]], at(i, 0))
        face([A[i + 1][-1], A[i][-1], Bv[i][-1], Bv[i + 1][-1]], inside or at(i, steps - 1))
    for k in range(steps):
        face([A[0][k + 1], A[0][k], Bv[0][k], Bv[0][k + 1]], at(0, k))
        face([A[-1][k], A[-1][k + 1], Bv[-1][k + 1], Bv[-1][k]], at(len(rows) - 2, k))
    return finish(o, me, bm, mats)


def sleeve(S, keys, ts=(0.0, 0.1, 0.3, 0.5, 0.56, 0.75, 1.0), k=1.0, follow=0.9, xmin=0.15, rmax=0.115, name='ARM', inner=()):
    """The sleeves on the upper arm and the forearm, measured on the calco's arm; `keys(side)` gives the key of each of
    the eight sides: 0 back and outward of +x, 1 +x, 3 the front, 5 -x, 7 the back. The first ring is drawn in: the shoulder's
    round; the last comes to the hand's wrist. `inner` (t, radius): rings of a set size before `ts`, the arm hidden in a
    wide sleeve."""
    for side, sx in (('L', 1), ('R', -1)):
        P = S.P[S.P[:, 0] * sx > xmin]
        sh, el, wr = S.B['upperarm.' + side][0], S.B['forearm.' + side][0], S.B['forearm.' + side][1]
        R = S.bone_rings([sh, el, wr], ts, (0, 1, 0), k=k, follow=follow, rmax=rmax, P=P)
        if inner:
            L = [np.linalg.norm(el - sh), np.linalg.norm(wr - el)]; cut = L[0] / sum(L); u, v = R[0][1], R[0][2]
            R = [(sh + (el - sh) * t / cut if t < cut else el + (wr - el) * (t - cut) / (1 - cut), u, v, r, r) for t, r in inner] + R
        else:
            c, u, v, ru, rv = R[0]; R[0] = (c - np.array([0.012 * sx, 0, 0]), u, v, ru * 0.66, rv * 0.6)
        c, u, v, ru, rv = R[-1]; R[-1] = (np.array([0.384 * sx, 0.008, 0.868]), u, v, min(ru, 0.06), min(rv, 0.06))
        rings = [[tuple(np.asarray(c) + u * ru * SD.K8 * math.cos(2 * math.pi * (j + 0.5) / 8)
                        + v * rv * SD.K8 * math.sin(2 * math.pi * (j + 0.5) / 8)) for j in range(8)] for c, u, v, ru, rv in R]
        skin(name + '.' + side, rings, keys(side) if callable(keys) else keys)


def panel(name, rows, key, t=0.03, bulge=0.0):
    """A plate on the chest or the back: rows [(z, half_w, y)] of its outer face, five points across, its edges `bulge`
    back from the middle; `t` thick (t < 0: a plate on the back, its outer face toward +y)."""
    s = 1 if t > 0 else -1
    rings = []
    for z, w, y in rows:
        front = [(-w, y + s * bulge, z), (-w * 0.55, y + s * bulge * 0.25, z), (0.0, y, z), (w * 0.55, y + s * bulge * 0.25, z),
                 (w, y + s * bulge, z)]
        rings.append(front + [(w, y + s * bulge + t, z), (-w, y + s * bulge + t, z)])
    return skin(name, rings, key)


def head(S, z=(1.505, 1.535, 1.575, 1.625), top=1.66, n=10, c=(0.0, -0.01), hair=None, hair_z=1.54, neck=0.062, mask=None):
    """The bare head measured on the calco from the neck to the brow, its crown at `top` under the hat; no beard, no
    features but the calco's own nose and jaw. `hair`: the key of the hair on the back and the sides over hair_z; `mask`
    a function (height, behind) -> a cloth's key over the face there, or None."""
    rings = [S.ring(q, n=n, c=c, xm=0.115, yf=-0.15, yb=0.13) for q in z]
    rings.insert(0, oval(1.42, neck + 0.006, neck + 0.004, 0.012, n))
    z = (1.42,) + tuple(z)
    a = np.array(rings[-1]); m = a.mean(axis=0)
    rings.append([tuple(m + (p - m) * 0.62 + np.array([0, 0, top - z[-1]])) for p in a])
    mid = [360.0 * (k + 1) / n for k in range(n)]                       # a side's middle: 270 the front

    def key(r, k):
        zz = (z[r] + (z[r + 1] if r + 1 < len(z) else top)) / 2
        back = math.sin(math.radians(mid[k])) > -0.45
        if mask and mask(zz, back):
            return mask(zz, back)
        return hair if hair and back and zz > hair_z else 'skin'
    return skin('HEAD', rings, key)


def misura(S, zs, c=(0.0, 0.02)):
    """The calco's section at each z every 15 degrees: angle, last radius inside 0.45 m, colour."""
    for z in zs:
        print('--- z %.3f' % z)
        row = []
        for a in range(0, 360, 15):
            dx, dy = math.cos(math.radians(a)), math.sin(math.radians(a))
            h = S.hits((c[0], c[1], z), (dx, dy, 0), 0.45)
            row.append('%3d: ' % a + ' '.join('%.3f#%02x%02x%02x' % ((t,) + S.colour((c[0] + dx * t, c[1] + dy * t, z), i)) for t, i in h))
        print('\n'.join(row))


if __name__ == '__main__' and '--' in sys.argv:
    args = sys.argv[sys.argv.index('--') + 1:]
    if args and args[0] == 'misura':
        SD.clear()
        U = Uomo(args[1], args[2], float(args[3])).load()
        misura(U, [float(q) for q in args[4:]])
