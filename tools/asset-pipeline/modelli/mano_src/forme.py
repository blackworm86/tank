"""Shapes for the hand-made models (design/pipeline-modelli.md 9): the pieces a hull is built from in Blender, named
HULL_*, TURRET_*, GUN_*, MANT_* with palette materials VC.<key>, in the placed model's frame (Blender's: front -Y,
up +Z, metres). Each hull has its own script beside this one (scafo_leggero.py, scafo_apc.py, scafo_mbt.py) that
builds it into a collection and exports it to mano/<id>.glb, live in the director's Blender or headless:
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/<id>.py -- export

Sloped armour comes from `solid`: the convex hull of the corner points, its coplanar triangles merged back into flat
faces, so a glacis or a turret's cheek is one plate at the angle the sheet draws. `camo` lays the camouflage and the
rust in cells of 2 x 2 pixel blocks (B = 0.18 m at the normal zoom, rule L3), so it reads in the pixel filter and does
not flicker; the cells' edges are the only extra triangles it costs."""
import bpy, bmesh, math, os, random, tomllib
from mathutils import Vector, Matrix

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..', '..'))
PALETTE = tomllib.load(open(os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'palette.toml'), 'rb'))['colore']
B = 0.1784                     # one pixel block at the normal zoom (blocchi.py)


def mat(key):
    """The palette material VC.<key> (the build script swaps it for the faction's own)."""
    name = 'VC.' + key
    m = bpy.data.materials.get(name)
    if m is None:
        m = bpy.data.materials.new(name)
        hx = PALETTE[key]['hex']
        c = [int(hx[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        c = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c] + [1.0]
        m.diffuse_color = c
        m.use_nodes = True
        bsdf = next(n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
        bsdf.inputs['Base Color'].default_value = c
        bsdf.inputs['Roughness'].default_value = 0.85
    return m


class Model:
    """The pieces of one model, in their own collection (emptied first)."""

    def __init__(self, collection):
        c = bpy.data.collections.get(collection)
        if c is None:
            c = bpy.data.collections.new(collection)
            bpy.context.scene.collection.children.link(c)
        for o in list(c.objects):
            bpy.data.objects.remove(o, do_unlink=True)
        self.c, self.objs = c, []

    def add(self, name, bm, key):
        old = bpy.data.objects.get(name)
        if old is not None:
            bpy.data.objects.remove(old, do_unlink=True)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me); bm.free()
        me.materials.append(mat(key))
        o = bpy.data.objects.new(name, me)
        self.c.objects.link(o); self.objs.append(o)
        return o

    def solid(self, name, points, key, mirror=False):
        """The convex hull of `points` (x, y, z); with `mirror` each point also at -x. Flat faces, sharp edges."""
        pts = list(points) + ([(-x, y, z) for x, y, z in points] if mirror else [])
        bm = bmesh.new()
        for p in pts:
            bm.verts.new(p)
        bmesh.ops.convex_hull(bm, input=bm.verts[:])
        bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.5), verts=bm.verts[:], edges=bm.edges[:])
        loose = [v for v in bm.verts if not v.link_faces]
        if loose:
            bmesh.ops.delete(bm, geom=loose, context='VERTS')
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        return self.add(name, bm, key)

    def box(self, name, x0, x1, y0, y1, z0, z1, key):
        return self.solid(name, [(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)], key)

    def slab(self, name, centre, size, key, rx=0.0, rz=0.0):
        """A box of `size` (x, y, z) round `centre`, turned `rx` degrees about X (to lie on a glacis) then `rz` about Z."""
        sx, sy, sz = (s / 2 for s in size)
        m = Matrix.Translation(centre) @ Matrix.Rotation(math.radians(rz), 4, 'Z') @ Matrix.Rotation(math.radians(rx), 4, 'X')
        return self.solid(name, [m @ Vector((x, y, z)) for x in (-sx, sx) for y in (-sy, sy) for z in (-sz, sz)], key)

    def cyl(self, name, centre, r, depth, key, axis='Z', sides=10, r1=None):
        """A cylinder (a cone with `r1`) of `depth` along `axis` round `centre`."""
        bm = bmesh.new()
        bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=r, radius2=r if r1 is None else r1, depth=depth)
        rot = {'Z': Matrix.Identity(4), 'X': Matrix.Rotation(math.pi / 2, 4, 'Y'), 'Y': Matrix.Rotation(math.pi / 2, 4, 'X')}[axis]
        bmesh.ops.transform(bm, matrix=Matrix.Translation(centre) @ rot, verts=bm.verts)
        return self.add(name, bm, key)

    def lathe(self, name, profile, key, centre=(0.0, 0.0), sides=12):
        """A body of revolution along Y (a barrel, a sleeve, a muzzle brake) round the line x, z = `centre`: `profile`
        is (y, r) stations in order; two stations at the same y make a step. Ends closed."""
        bm = bmesh.new()
        rings = []
        for y, r in profile:
            rings.append([bm.verts.new((centre[0] + r * math.cos(2 * math.pi * i / sides), y,
                                        centre[1] + r * math.sin(2 * math.pi * i / sides))) for i in range(sides)])
        for a, b in zip(rings, rings[1:]):
            for i in range(sides):
                j = (i + 1) % sides
                bm.faces.new((a[i], a[j], b[j], b[i]))
        bm.faces.new(rings[0][::-1]); bm.faces.new(rings[-1])
        bmesh.ops.remove_doubles(bm, verts=bm.verts[:], dist=1e-5)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
        return self.add(name, bm, key)

    def empty(self, name, at, rot=(0.0, 0.0, 0.0)):
        """A named empty (an effect's point, FX.* or PILOT) at `at`, turned `rot` degrees (X, Y, Z); exported with the
        pieces. Its -Y is the way the effect goes out, as the model's front."""
        old = bpy.data.objects.get(name)
        if old is not None:
            bpy.data.objects.remove(old, do_unlink=True)
        o = bpy.data.objects.new(name, None)
        o.location = at; o.rotation_euler = [math.radians(a) for a in rot]
        o.empty_display_size = 0.1
        self.c.objects.link(o); self.objs.append(o)
        return o

    def camo(self, objs, patches, base='paint', cell=2 * B):
        """The camouflage: the faces of `base` colour cut into cells of `cell` metres along X, Y and Z, and each cell
        whose middle lies in a patch takes that patch's colour. `patches`: (key, centre, radius), metres."""
        keys = []
        for k, _, _ in patches:
            if k not in keys:
                keys.append(k)
        for o in objs:
            if not o.data.materials or o.data.materials[0].name != 'VC.' + base:
                continue
            for k in keys:
                if ('VC.' + k) not in [m.name for m in o.data.materials]:
                    o.data.materials.append(mat(k))
            slot = {m.name: i for i, m in enumerate(o.data.materials)}
            bm = bmesh.new(); bm.from_mesh(o.data)
            lo = Vector([min(v.co[i] for v in bm.verts) for i in range(3)])
            hi = Vector([max(v.co[i] for v in bm.verts) for i in range(3)])
            for axis in range(3):
                n = Vector((0, 0, 0)); n[axis] = 1.0
                t = math.floor(lo[axis] / cell) * cell + cell
                while t < hi[axis] - 1e-4:
                    geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
                    p = Vector((0, 0, 0)); p[axis] = t
                    bmesh.ops.bisect_plane(bm, geom=geom, plane_co=p, plane_no=n)
                    t += cell
            for f in bm.faces:
                c = o.matrix_world @ f.calc_center_median()
                for k, at, r in patches:
                    if (c - Vector(at)).length < r:
                        f.material_index = slot['VC.' + k]
                        break
            # merge back what one colour holds in one plane, so only the patches' edges cost triangles
            bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(0.5), verts=bm.verts[:], edges=bm.edges[:],
                                     delimit={'MATERIAL'})
            bm.to_mesh(o.data); bm.free()


def patches(seed, n, lo, hi, keys, r=(0.45, 0.8)):
    """`n` camouflage patches of the colours `keys`, scattered in the box lo..hi by `seed` (always the same)."""
    rnd = random.Random(seed)
    return [(keys[i % len(keys)], tuple(rnd.uniform(lo[j], hi[j]) for j in range(3)), rnd.uniform(*r)) for i in range(n)]


def tris(objs):
    return sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in objs if o.type == 'MESH')


def export(model, path):
    """The pieces to `path` (.glb), selected alone, modifiers applied, +Y up as glTF wants."""
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    for o in model.objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = model.objs[0]
    bpy.ops.export_scene.gltf(filepath=path, use_selection=True, export_apply=True, export_yup=True)
