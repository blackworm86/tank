"""The Horde's structures (catalogo.toml orda_gabbia, orda_posto_radio, orda_deposito, orda_palo_radio,
orda_antenna_ponte, orda_tenda, orda_impalcatura), modelled by hand on the Studio's construction sheets
references/concepts/<id>/<id>-c01.png (2026-12-22, steps 111-117), at the game's measures; no Meshy.

Each structure has two models, both polygonal and destroyed whole (no voxels): the whole one, assets/models/<id>.glb,
and its second state, assets/models/<id>_<state>.glb: the cage open (`aperta`), the mast and the antenna fallen
(`abbattuto`), the rest destroyed (`distrutto`). Each is one mesh of at most eight palette colours VC.<key> and at
most 1200 triangles (design/pipeline-modelli.md, the budget's «Struttura dell'Orda»); poles, bars and lattice members
are at least 18 cm thick (rule L1), so they hold under the pixel filter. Frame: Blender's, front -Y, up +Z, metres,
the origin on the ground in the middle of the footprint.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_strutture.py -- <id ...|all> [export]
"""
import os, sys, math, random
import importlib
import bpy, bmesh
from mathutils import Vector, Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import forme  # noqa: E402
importlib.reload(forme)
from forme import Model, tris, ROOT  # noqa: E402

L1 = 0.18          # the thinnest member the pixel filter keeps (rule L1)


class Kit:
    """One model's pieces: boxes and beams named <prefix>.<n>, so the two states of a structure live side by side."""

    def __init__(self, name):
        self.name = name
        self.m = Model('STRUTTURA_' + name)
        self.n = 0
        self.xf = Matrix.Identity(4)      # where the next pieces go (a wreck's tilt, a fallen mast's lie)
        self.group = None                 # the part the next pieces join (None: the model's own mesh)
        self.groups = {}                  # piece name -> its part

    def _id(self):
        self.n += 1
        return '%s.%03d' % (self.name, self.n)

    def solid(self, pts, key):
        return self.note(self.m.solid(self._id(), [self.xf @ Vector(p) for p in pts], key))

    def note(self, o):
        """Mark a piece made outside `solid` (a drum, a face) as part of the current group."""
        self.groups[o.name] = self.group
        return o

    def box(self, x0, x1, y0, y1, z0, z1, key):
        return self.solid([(x, y, z) for x in (x0, x1) for y in (y0, y1) for z in (z0, z1)], key)

    def cbox(self, c, size, key, rz=0.0, rx=0.0, ry=0.0):
        """A box of `size` round `c`, turned `ry` about Y, then `rx` about X, then `rz` about Z (degrees)."""
        sx, sy, sz = (s / 2 for s in size)
        mt = (Matrix.Translation(c) @ Matrix.Rotation(math.radians(rz), 4, 'Z') @ Matrix.Rotation(math.radians(rx), 4, 'X')
              @ Matrix.Rotation(math.radians(ry), 4, 'Y'))
        return self.solid([mt @ Vector((x, y, z)) for x in (-sx, sx) for y in (-sy, sy) for z in (-sz, sz)], key)

    def beam(self, a, b, w, key, h=None, roll=0.0, sides=4):
        """A member from `a` to `b`, `w` wide and `h` deep (square with no `h`); round with more `sides`."""
        a, b = Vector(a), Vector(b)
        d = (b - a).normalized()
        ref = Vector((0, 0, 1)) if abs(d.z) < 0.95 else Vector((1, 0, 0))
        s = d.cross(ref).normalized()
        u = s.cross(d).normalized()
        if roll:
            q = Matrix.Rotation(math.radians(roll), 3, d)
            s, u = q @ s, q @ u
        h = w if h is None else h
        if sides == 4:
            pts = [p + s * (i * w / 2) + u * (j * h / 2) for p in (a, b) for i in (-1, 1) for j in (-1, 1)]
        else:
            pts = [p + s * (w / 2 * math.cos(2 * math.pi * k / sides)) + u * (h / 2 * math.sin(2 * math.pi * k / sides))
                   for p in (a, b) for k in range(sides)]
        return self.solid(pts, key)

    def drum(self, c, r, h, key, axis='Z', sides=8, rz=0.0, tilt=0.0):
        """A drum (a cylinder) of radius `r`, `h` long, round `c`: standing, or lying along X, turned `rz` about Z."""
        o = self.m.cyl(self._id(), (0, 0, 0), r, h, key, axis=axis, sides=sides)
        o.data.transform(self.xf @ Matrix.Translation(c) @ Matrix.Rotation(math.radians(rz), 4, 'Z')
                         @ Matrix.Rotation(math.radians(tilt), 4, 'Y'))
        return self.note(o)

    def tris(self):
        return tris(self.m.objs)

    def colours(self):
        return sorted({o.data.materials[0].name for o in self.m.objs if o.type == 'MESH'})

    def finish(self):
        """The pieces joined, one colour a material: the model's own into one mesh named after it, each group's
        (`self.group` when they were made: a flag's cloths) into one mesh named after its group. The model's own first."""
        parts = {}
        for o in [o for o in self.m.objs if o.type == 'MESH']:
            parts.setdefault(self.groups.get(o.name), []).append(o)
        out = []
        for g in [None] + sorted(k for k in parts if k is not None):
            if g in parts:
                out.append(self._join(parts[g], self.name if g is None else g))
        self.m.objs = out
        return out[0]

    def _join(self, meshes, name):
        slots, bm = {}, bmesh.new()
        for o in meshes:
            part = bmesh.new()
            part.from_mesh(o.data)
            part.transform(o.matrix_world)
            for f in part.faces:
                f.material_index = slots.setdefault(o.data.materials[f.material_index].name, len(slots))
            tmp = bpy.data.meshes.new('_tmp')
            part.to_mesh(tmp); part.free()
            bm.from_mesh(tmp)
            bpy.data.meshes.remove(tmp)
        for o in meshes:
            me = o.data
            bpy.data.objects.remove(o, do_unlink=True)
            bpy.data.meshes.remove(me)
        old = bpy.data.objects.get(name)
        if old is not None:
            bpy.data.objects.remove(old, do_unlink=True)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me); bm.free()
        for nm in slots:
            me.materials.append(bpy.data.materials[nm])
        one = bpy.data.objects.new(name, me)
        self.m.c.objects.link(one)
        return one

    def export(self, path):
        lc = next(c for c in bpy.context.view_layer.layer_collection.children if c.collection == self.m.c)
        bpy.context.view_layer.active_layer_collection = lc
        bpy.ops.export_scene.gltf(filepath=path, use_active_collection=True, export_apply=True, export_yup=True,
                                  export_cameras=False, export_lights=False)


def banded_post(k, x, y, z0, z1, w, base, band, step=0.55, bw=0.2, first=0.35):
    """A square post `w` wide from `z0` to `z1` in `base` with hand-painted bands of `band` every `step` metres."""
    k.box(x - w / 2, x + w / 2, y - w / 2, y + w / 2, z0, z1, base)
    z = z0 + first
    while z + bw < z1 - 0.1:
        e = 0.015
        k.box(x - w / 2 - e, x + w / 2 + e, y - w / 2 - e, y + w / 2 + e, z, z + bw, band)
        z += step


# ---------------------------------------------------------------------------------------------------------------- cage

CAGE = 5.0          # side, metres
CAGE_H = 2.5        # the top rail's top


def gabbia(k, open_=False):
    """The prisoners' cage (step 115): 5 by 5 m and 2.5 m high; red posts with yellow bands at the corners, a bottom
    and a top rail, four upright bars a side about a metre apart and three across the top, no floor: under the pixel
    filter (a cell is 0.18 m at the game's start distance) each gap is four cells and more, so the ground and the
    prisoners show through it. The door 1.2 m wide in the middle of the front, painted yellow so it reads from far, its
    hinges on the left, shut with a chain and a padlock; a scrap sign on the front and one on the right. Open: the door
    swung out past square, the opening clear, the chain cut and hanging, the padlock on the ground."""
    h = CAGE / 2
    pc = h - 0.16                                    # the corner posts' centres
    t = L1
    for sx in (-1, 1):
        for sy in (-1, 1):
            banded_post(k, sx * pc, sy * pc, 0.0, CAGE_H + 0.06, 0.3, 'rred', 'ryel', step=0.95, bw=0.24, first=0.55)
            k.box(sx * pc - 0.19, sx * pc + 0.19, sy * pc - 0.19, sy * pc + 0.19, CAGE_H + 0.06, CAGE_H + 0.14, 'rgrey')
    for z0, z1 in ((0.04, 0.2), (CAGE_H - 0.18, CAGE_H)):
        for sy in (-1, 1):
            k.box(-pc + 0.15, pc - 0.15, sy * pc - t / 2, sy * pc + t / 2, z0, z1, 'steel')
        for sx in (-1, 1):
            k.box(sx * pc - t / 2, sx * pc + t / 2, -pc + 0.15, pc - 0.15, z0, z1, 'steel')
    zb0, zb1 = 0.2, CAGE_H - 0.18
    for x in (-1.6, 1.6):                                                        # the front's bars beside the door
        k.box(x - t / 2, x + t / 2, -pc - t / 2, -pc + t / 2, zb0, zb1, 'steel')
    side = (-1.4, -0.47, 0.47, 1.4)
    for i, v in enumerate(side):
        k.box(v - t / 2, v + t / 2, pc - t / 2, pc + t / 2, zb0, zb1, 'rust' if i == 1 else 'steel')       # back
        k.box(-pc - t / 2, -pc + t / 2, v - t / 2, v + t / 2, zb0, zb1, 'rust' if i == 2 else 'steel')     # left
        k.box(pc - t / 2, pc + t / 2, v - t / 2, v + t / 2, zb0, zb1, 'steel')                             # right
    for x in (-1.2, 0.0, 1.2):                                                   # three bars across the top
        k.box(x - t / 2, x + t / 2, -pc, pc, CAGE_H, CAGE_H + 0.12, 'rust' if x == 0.0 else 'steel')
    # the door frame, a post each side of the opening and a lintel
    for x in (-0.69, 0.69):
        k.box(x - t / 2, x + t / 2, -pc - t / 2, -pc + t / 2, zb0, zb1, 'gunmetal')
    door(k, -0.6, -pc, 110.0 if open_ else 0.0)
    if not open_:
        for i, (x, z) in enumerate([(0.12, 1.32), (0.3, 1.24), (0.48, 1.2), (0.64, 1.26)]):
            k.cbox((x, -pc - 0.16, z), (0.17, 0.07, 0.11), 'gunmetal', ry=25 if i % 2 else -25)
        k.box(0.56, 0.82, -pc - 0.27, -pc - 0.13, 0.94, 1.18, 'gunmetal')
    else:
        for i, z in enumerate([1.15, 0.95, 0.75, 0.55, 0.35]):
            k.cbox((0.8, -pc - 0.14, z), (0.09, 0.07, 0.18), 'gunmetal', ry=12 if i % 2 else -12)
        k.cbox((1.0, -pc - 0.6, 0.09), (0.26, 0.15, 0.18), 'gunmetal', rz=30)
    # the scrap signs: on the front's left and on the right side, hung from the top rail
    k.cbox((-1.6, -pc - 0.16, 1.85), (0.95, 0.05, 0.55), 'rgrey', ry=-4)
    for x in (-1.95, -1.25):
        k.box(x - 0.04, x + 0.04, -pc - 0.17, -pc - 0.12, 2.1, CAGE_H - 0.1, 'gunmetal')
    k.cbox((pc + 0.16, -0.93, 1.85), (0.05, 0.85, 0.5), 'rgrey', rx=3)


def door(k, hinge_x, y, swing):
    """The cage's barred door, 1.2 m wide and painted yellow, its hinges at `hinge_x` on the front line `y`, swung
    `swing` degrees out."""
    w, z0, z1, t = 1.2, 0.14, 2.2, 0.16
    rot = Matrix.Translation((hinge_x, y, 0)) @ Matrix.Rotation(math.radians(-swing), 4, 'Z')
    def piece(x0, x1, z_0, z_1, key, dy=0.0, depth=t):
        c = rot @ Vector(((x0 + x1) / 2, dy, (z_0 + z_1) / 2))
        k.cbox(c, (x1 - x0, depth, z_1 - z_0), key, rz=-swing)
    piece(0.0, t, z0, z1, 'ryel')                        # the stiles
    piece(w - t, w, z0, z1, 'ryel')
    piece(0.0, w, z0, z0 + t, 'ryel')                    # bottom, middle and top rails
    piece(0.0, w, 1.1, 1.1 + 0.14, 'ryel')
    piece(0.0, w, z1 - t, z1, 'ryel')
    piece(0.52, 0.52 + L1, z0, z1, 'ryel')               # its one bar
    for z in (0.45, 1.8):                                # the big hinges, on the frame's side
        piece(-0.12, 0.08, z, z + 0.24, 'gunmetal', dy=-0.04, depth=0.2)


# ----------------------------------------------------------------------------------------------------------- radio post

def whip(k, x, y, z0, z1, bands=True):
    """The red and yellow whip antenna, a thick pipe from `z0` to `z1` (a straight one; the wreck bends its own)."""
    k.beam((x, y, z0), (x, y, z1), L1, 'rred', sides=6)
    if bands:
        z = z0 + 0.35
        while z + 0.22 < z1:
            k.beam((x, y, z), (x, y, z + 0.22), L1 + 0.04, 'ryel', sides=6)
            z += 0.6


def trailer(k, broken=False):
    """The posto radio's two-wheeled trailer of welded scrap: its bed 3 m wide and 2.85 m long, 0.86 m high, painted
    grey with red, yellow and rust patches; the axle under its middle, the drawbar and the jockey wheel in front.
    `broken`: the right wheel off and lying by it (the bed tilted by the caller)."""
    k.box(-1.5, 1.5, -1.4, 1.45, 0.45, 0.86, 'rgrey')
    e = 0.02
    for (x0, x1, y0, y1, z0, z1, key) in [(-1.5 - e, -1.5 + 0.01, -1.1, -0.2, 0.5, 0.8, 'rred'),
                                         (-1.5 - e, -1.5 + 0.01, 0.4, 1.1, 0.52, 0.78, 'ryel'),
                                         (1.5 - 0.01, 1.5 + e, -1.3, -0.5, 0.52, 0.84, 'ryel'),
                                         (1.5 - 0.01, 1.5 + e, 0.2, 1.3, 0.48, 0.8, 'rred'),
                                         (-1.2, -0.2, -1.4 - e, -1.4 + 0.01, 0.5, 0.82, 'rust'),
                                         (0.5, 1.3, -1.4 - e, -1.4 + 0.01, 0.5, 0.8, 'rred'),
                                         (-0.8, 0.6, 1.45 - 0.01, 1.45 + e, 0.5, 0.8, 'rust')]:
        k.box(x0, x1, y0, y1, z0, z1, key)
    for x in (-0.9, 0.9):                                                  # the chassis rails
        k.box(x - 0.1, x + 0.1, -1.35, 1.4, 0.3, 0.45, 'gunmetal')
    k.box(-1.62, 1.62, 0.12, 0.32, 0.32, 0.5, 'gunmetal')                   # the axle
    for sx in (-1, 1):
        if broken and sx > 0:
            tilt, k.xf = k.xf, Matrix.Identity(4)                       # the wheel off lies flat on the ground
            k.drum((2.05, 0.55, 0.16), 0.42, 0.3, 'rubber', axis='Z', sides=10, tilt=8)
            k.drum((2.05, 0.55, 0.33), 0.2, 0.1, 'gunmetal', axis='Z', sides=8, tilt=8)
            k.xf = tilt
            continue
        k.drum((sx * 1.66, 0.22, 0.42), 0.42, 0.3, 'rubber', axis='X', sides=10)
        k.drum((sx * 1.83, 0.22, 0.42), 0.2, 0.06, 'gunmetal', axis='X', sides=8)
        k.box(sx * 1.48, sx * 1.86, -0.3, 0.74, 0.86, 0.94, 'rgrey')        # the mudguard
    # the drawbar, its eye and the jockey wheel
    k.beam((-0.75, -1.38, 0.5), (0.0, -2.3, 0.5), L1, 'gunmetal')
    k.beam((0.75, -1.38, 0.5), (0.0, -2.3, 0.5), L1, 'gunmetal')
    k.box(-0.16, 0.16, -2.55, -2.28, 0.44, 0.56, 'gunmetal')
    k.box(-0.08, 0.08, -2.0, -1.84, 0.12, 0.62, 'gunmetal')
    k.drum((0.0, -1.92, 0.1), 0.1, 0.1, 'rubber', axis='X', sides=6)


def radio_set(k, burst=False):
    """The big boxy radio set of bolted scrap plates on the bed's rear half, facing the operator's table: three big
    dials and a row of chunky knobs on its face, a handle each side. `burst`: blown open and blackened, its lid off."""
    x0, x1, y0, y1, z0, z1 = 0.15, 1.3, 0.15, 0.75, 0.86, 1.68
    if not burst:
        k.box(x0, x1, y0, y1, z0, z1, 'rgrey')
        k.box(x0 + 0.06, x1 - 0.06, y0 - 0.03, y0, z0 + 0.06, z1 - 0.06, 'gunmetal')           # the face
        for x in (0.38, 0.72, 1.06):
            k.drum((x, y0 - 0.06, 1.42), 0.12, 0.07, 'canvas', axis='Y', sides=8)
        for x in (0.33, 0.55, 0.77, 0.99):
            k.box(x - 0.05, x + 0.05, y0 - 0.12, y0 - 0.03, 1.08, 1.18, 'rred' if x < 0.5 else 'ryel')
        for x in (x0 - 0.06, x1 + 0.06):
            k.box(x - 0.04, x + 0.04, 0.3, 0.6, 1.3, 1.5, 'gunmetal')
        k.box(x0 - 0.02, x1 + 0.02, y0 - 0.02, y1 + 0.02, z1, z1 + 0.06, 'rust')                  # the lid
    else:
        k.box(x0, x1, y0 + 0.15, y1, z0, z0 + 0.45, 'rubber')                                   # the burnt shell
        k.cbox((0.35, 0.45, 1.45), (0.1, 0.6, 0.6), 'rubber', ry=-25)                          # its sides blown out
        k.cbox((1.12, 0.45, 1.4), (0.1, 0.6, 0.55), 'gunmetal', ry=30)
        k.cbox((0.6, 0.02, 1.0), (0.9, 0.08, 0.55), 'gunmetal', rx=-55)                        # the face fallen forward
        k.cbox((0.75, 1.2, 1.12), (1.1, 0.06, 0.6), 'rust', rx=40, rz=10)                       # the lid off
        k.drum((0.4, -0.25, 0.93), 0.12, 0.07, 'canvas', axis='Z', sides=8)                    # a dial on the bed


def posto_radio(k, broken=False):
    """The Horde warlord's field radio post (step 111): a two-wheeled scrap trailer carrying the radio set, two big
    batteries and a petrol generator on its rear half, the operator's folding table and stool on its front half under
    a canvas awning on four thick posts, and a red and yellow whip antenna; within 6 by 3.8 m, 2.2 m high but the
    antenna. Destroyed: the right wheel off, the trailer tilted down on that side, the set burst open and blackened,
    the awning torn down, the antenna bent."""
    if broken:
        # the bed tips about its left wheel's foot until its right edge meets the ground
        k.xf = Matrix.Translation((-1.66, 0, 0)) @ Matrix.Rotation(math.radians(9), 4, 'Y') @ Matrix.Translation((1.66, 0, 0))
    trailer(k, broken)
    radio_set(k, broken)
    if not broken:
        for x in (0.25, 0.65):                                                   # the two batteries
            k.box(x - 0.17, x + 0.17, 0.95, 1.3, 0.86, 1.16, 'gunmetal')
            k.box(x - 0.1, x - 0.02, 1.08, 1.16, 1.16, 1.21, 'rred')
        k.box(0.85, 1.4, 0.88, 1.38, 0.86, 1.3, 'rred')                          # the generator, red on a dark frame
        k.box(0.8, 1.45, 0.86, 1.4, 0.86, 0.94, 'gunmetal')
        k.drum((1.32, 1.13, 1.08), 0.14, 0.12, 'gunmetal', axis='X', sides=6)
        # the awning: four thick posts, two beams, the canvas sagging between them
        for x in (-1.36, 1.36):
            for y in (-1.3, 0.02):
                k.box(x - 0.09, x + 0.09, y - 0.09, y + 0.09, 0.86, 2.2, 'rbrown')
        for y in (-1.3, 0.02):
            k.box(-1.46, 1.46, y - 0.08, y + 0.08, 2.04, 2.2, 'rbrown')
        k.box(-1.48, 1.48, -1.42, 0.14, 2.14, 2.2, 'canvas')
        k.cbox((0, -1.42, 2.05), (2.96, 0.04, 0.24), 'canvas', rx=-8)
        k.cbox((0, 0.14, 2.06), (2.96, 0.04, 0.22), 'canvas', rx=8)
        # the folding table and the stool
        k.box(-1.15, -0.1, -1.05, -0.45, 1.58, 1.64, 'rbrown')
        for x in (-1.0, -0.25):
            k.cbox((x, -0.75, 1.22), (0.06, 0.5, 0.72), 'gunmetal')
        k.box(-0.8, -0.45, -0.35, -0.05, 1.3, 1.36, 'rbrown')
        k.box(-0.66, -0.59, -0.24, -0.16, 0.86, 1.3, 'gunmetal')
        whip(k, 1.18, 1.28, 1.3, 3.3)
        k.box(1.08, 1.28, 1.18, 1.38, 1.3, 1.45, 'gunmetal')
    else:
        k.box(0.1, 0.5, 0.95, 1.3, 0.86, 1.06, 'rubber')                          # a burnt battery
        k.cbox((1.1, 1.13, 1.05), (0.55, 0.5, 0.38), 'rubber', rz=18)            # the generator, burnt
        k.cbox((-1.36, -1.3, 1.4), (0.18, 0.18, 1.1), 'rbrown', ry=-28)           # a post left standing, leaning
        k.cbox((-1.36, 0.02, 1.25), (0.18, 0.18, 0.8), 'rbrown', ry=-10)         # one snapped
        k.cbox((-0.55, -0.7, 1.25), (1.0, 0.6, 0.06), 'rbrown', ry=70)           # the table toppled
        whip(k, 1.18, 1.28, 1.3, 2.1, bands=False)                               # the antenna's stump, then bent
        k.beam((1.18, 1.28, 2.1), (2.1, 1.9, 1.3), L1, 'rred', sides=6)
        k.beam((1.45, 1.46, 1.86), (1.67, 1.61, 1.67), L1 + 0.04, 'ryel', sides=6)
        k.xf = Matrix.Identity(4)
        # the awning torn down: the canvas hanging over the left side to the ground, two posts on the ground
        k.cbox((-1.95, -0.65, 0.55), (0.05, 1.6, 1.25), 'canvas', ry=-24)
        k.cbox((-1.3, -1.9, 0.05), (1.6, 0.7, 0.05), 'canvas', rz=12)
        k.beam((-0.6, -2.6, 0.09), (1.05, -2.05, 0.09), L1, 'rbrown')
        k.beam((1.9, -0.9, 0.09), (2.35, 0.6, 0.09), L1, 'rbrown')
        k.cbox((0.6, -2.0, 0.04), (0.5, 0.4, 0.06), 'rgrey', rz=35)             # scrap blown off
        k.cbox((2.3, 1.6, 0.04), (0.45, 0.35, 0.06), 'rust', rz=-20)


# --------------------------------------------------------------------------------------------------------------- depot

def crate(k, x0, x1, y0, y1, z0, z1, rz=0.0):
    """A wooden crate with a darker band of planks round its lid."""
    c, s = ((x0 + x1) / 2, (y0 + y1) / 2), (x1 - x0, y1 - y0)
    k.cbox((c[0], c[1], (z0 + z1) / 2), (s[0], s[1], z1 - z0), 'rope', rz=rz)
    k.cbox((c[0], c[1], z1 - 0.07), (s[0] + 0.03, s[1] + 0.03, 0.1), 'rbrown', rz=rz)


def deposito(k, broken=False):
    """The Horde's supply dump (step 112), 6 by 3.8 m: on the left a sagging patched tarpaulin 2.6 m high on four thick
    timber posts with knee braces, over piled crates, green ammunition boxes and a rack of jerrycans; on the right in
    the open the oil drums, red, yellow and bare rusted metal, standing two high and lying, and more crates.
    Destroyed: the drums burst, scattered and blackened, the crates smashed to planks, the rack fallen, the tarpaulin
    burnt to a few rags on its posts."""
    px, py, top = (-2.85, 0.75), (-1.6, 1.6), 2.6
    soot = 'rubber' if broken else 'gunmetal'
    for x in px:
        for y in py:
            k.box(x - 0.1, x + 0.1, y - 0.1, y + 0.1, 0.0, top, soot if broken and x > 0 and y > 0 else 'rbrown')
    for y in py:                                           # the beams along, and the knee braces under them
        if broken and y > 0:
            k.beam((px[0], y, top - 0.12), (px[1] - 1.4, y, 1.2), L1, 'rbrown')      # one beam burnt through, hanging
        else:
            k.box(px[0] - 0.16, px[1] + 0.16, y - 0.09, y + 0.09, top - 0.22, top - 0.04, 'rbrown')
        for x, sx in ((px[0], 1), (px[1], -1)):
            k.beam((x, y, top - 0.75), (x + sx * 0.6, y, top - 0.15), 0.14, 'rbrown')
    for x in px:
        k.box(x - 0.09, x + 0.09, py[0] - 0.16, py[1] + 0.16, top - 0.2, top - 0.06, 'rbrown')
    if not broken:
        # the tarpaulin: olive, sagging toward its middle, red and yellow patches, its edges hanging
        cx, w = (px[0] + px[1]) / 2, px[1] - px[0] + 0.5
        k.cbox((cx, -0.95, top - 0.08), (w, 1.9, 0.05), 'verde', rx=-5)
        k.cbox((cx, 0.95, top - 0.08), (w, 1.9, 0.05), 'verde', rx=5)
        for (x, y, sx, sy, key) in [(-2.2, -1.0, 1.4, 1.1, 'rred'), (-0.6, -0.9, 1.3, 1.2, 'ryel'),
                                    (-1.4, 0.9, 1.5, 1.1, 'ryel'), (0.2, 1.0, 1.0, 1.0, 'rred'),
                                    (-1.3, 0.0, 1.0, 0.8, 'rgrey')]:
            k.cbox((x, y, top - 0.04 - 0.004 * abs(y)), (sx, sy, 0.04), key, rx=-5 if y < 0 else 5)
        for y in (py[0] - 0.22, py[1] + 0.22):
            k.cbox((cx, y, top - 0.28), (w - 0.1, 0.04, 0.42), 'verde')
        # under it: crates two high, ammunition boxes, the rack of jerrycans
        crate(k, -2.6, -1.8, -1.25, -0.65, 0.0, 0.55)
        crate(k, -2.55, -1.85, -1.2, -0.7, 0.55, 1.08, rz=4)
        crate(k, -2.6, -1.8, -0.45, 0.15, 0.0, 0.55)
        for z in (0.0, 0.32, 0.64):
            k.box(-1.6, -0.95, -1.3, -0.95, z, z + 0.3, 'verde')
        k.box(-1.6, -0.95, -0.85, -0.5, 0.0, 0.3, 'verde')
        for x in (-0.75, 0.35):
            k.box(x - 0.03, x + 0.03, 0.6, 1.1, 0.0, 1.35, soot)
        for z in (0.05, 0.68, 1.28):
            k.box(-0.75, 0.35, 0.6, 1.1, z, z + 0.05, soot)
        for z in (0.1, 0.73):
            for x in (-0.58, -0.3, -0.02, 0.24):
                k.box(x - 0.1, x + 0.1, 0.66, 1.0, z, z + 0.42, 'verde')
        # in the open: the drums, standing two high and lying, and crates
        for (x, y, z, key) in [(1.25, -1.05, 0.0, 'rred'), (1.88, -1.05, 0.0, 'ryel'), (2.51, -1.05, 0.0, 'rred'),
                               (1.3, -0.42, 0.0, 'rgrey'), (1.93, -0.42, 0.0, 'rust'), (2.56, -0.42, 0.0, 'ryel'),
                               (1.25, -1.05, 0.9, 'rred'), (1.9, -1.0, 0.9, 'rgrey')]:
            k.drum((x, y, z + 0.45), 0.3, 0.9, key, sides=8)
        k.drum((2.25, 0.3, 0.3), 0.3, 0.9, 'ryel', axis='X', sides=8, rz=10)
        k.drum((2.45, 0.92, 0.3), 0.3, 0.9, 'rust', axis='X', sides=8, rz=-6)
        crate(k, 1.05, 1.85, 0.6, 1.4, 0.0, 0.6)
        crate(k, 1.1, 1.8, 0.65, 1.35, 0.6, 1.15, rz=-5)
        crate(k, 2.0, 2.8, 1.25, 1.75, 0.0, 0.5, rz=8)
    else:
        # rags of the tarpaulin on the posts and beams
        for (x, y, z, sx, sz, rx, key) in [(-2.5, -1.6, 2.2, 0.8, 0.6, 8, 'verde'), (0.3, -1.62, 2.15, 0.7, 0.7, -6, 'rred'),
                                          (-2.85, 0.4, 2.25, 0.05, 0.5, 0, 'verde'), (-1.2, -1.6, 2.35, 0.6, 0.35, 4, 'ryel')]:
            k.cbox((x, y, z), (sx, 0.05 if sx > 0.1 else 0.7, sz), key, rx=rx)
        # the crates smashed to planks, two still half standing
        k.box(-2.6, -1.8, -1.25, -0.65, 0.0, 0.3, 'rubber')
        k.cbox((-2.1, -0.2, 0.2), (0.75, 0.55, 0.4), 'rope', rz=25, ry=12)
        for i, (x, y, rz) in enumerate([(-1.7, -1.6, 20), (-1.2, -0.4, 75), (-0.6, -1.3, -30), (-2.0, 0.6, 50),
                                         (-0.9, 0.2, 5), (-1.6, -1.0, -60), (-0.3, -0.6, 110)]):
            k.cbox((x, y, 0.03 + 0.02 * (i % 3)), (0.9, 0.18, 0.05), 'rope' if i % 2 else 'rbrown', rz=rz)
        k.box(-1.6, -0.95, -1.3, -0.95, 0.0, 0.3, 'verde')
        # the rack fallen on its back, two cans by it
        k.cbox((-0.2, 0.85, 0.12), (1.1, 1.35, 0.06), 'rubber', rx=6)
        k.cbox((-0.9, 0.1, 0.12), (0.2, 0.42, 0.34), 'verde', rx=90, rz=30)
        k.cbox((0.6, 0.0, 0.12), (0.2, 0.42, 0.34), 'verde', rx=90, rz=-60)
        # the drums burst, blown over and blackened
        for (x, y, rz, key) in [(1.4, -1.2, 15, 'rubber'), (2.4, -0.8, -40, 'rred'), (1.7, 0.4, 80, 'rubber'),
                                (2.6, 1.2, 30, 'ryel'), (0.9, 1.4, -10, 'rust')]:
            k.drum((x, y, 0.3), 0.3, 0.9, key, axis='X', sides=8, rz=rz)
        k.drum((1.95, -1.3, 0.25), 0.33, 0.5, 'rubber', sides=8)          # a burst one, torn down to its foot
        k.drum((2.2, -0.2, 0.3), 0.3, 0.6, 'rgrey', sides=8)
        k.cbox((1.6, 1.0, 0.02), (1.4, 1.0, 0.04), 'rubber', rz=20)       # the burnt patch
        k.cbox((-1.4, -0.6, 0.015), (1.6, 1.3, 0.03), 'rubber', rz=-10)


# ---------------------------------------------------------------------------------------------------- mast and antenna

def lie(at, angle, axis='Y', twist=0.0, turn=0.0):
    """Where a fallen piece goes: turned `twist` about its own Z, tipped `angle` degrees about `axis` round the
    point `at`, then turned `turn` about the vertical there."""
    at = Vector(at)
    return (Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn), 4, 'Z') @ Matrix.Rotation(math.radians(angle), 4, axis)
            @ Matrix.Rotation(math.radians(twist), 4, 'Z') @ Matrix.Translation(-at))


MAST_H = 12.0


def mast_pole(k, z0, z1):
    """The base mast's pole between heights `z0` and `z1`: welded pipe sections narrowing up, a collar at each weld,
    red and yellow bands painted round it; its cross arms, their antenna rods and the raider pennant above z 9."""
    sections = [(0.6, 4.2, 0.16, 'rgrey'), (4.2, 7.8, 0.135, 'rust'), (7.8, 11.3, 0.11, 'rgrey')]
    for a, b, r, key in sections:
        lo, hi = max(a, z0), min(b, z1)
        if hi - lo > 0.05:
            k.beam((0, 0, lo), (0, 0, hi), 2 * r, key, sides=8)
        if z0 < b < z1 and b < 11:
            k.beam((0, 0, b - 0.08), (0, 0, b + 0.08), 2 * r + 0.08, 'gunmetal', sides=8)
    for a, b, r, key in [(3.0, 3.9, 0.17, 'rred'), (3.9, 4.15, 0.17, 'ryel'), (4.6, 6.0, 0.145, 'rred'),
                         (6.0, 6.3, 0.145, 'ryel'), (8.4, 8.7, 0.12, 'ryel'), (8.7, 9.5, 0.12, 'rred')]:
        if z0 <= a and b <= z1:
            k.beam((0, 0, a), (0, 0, b), 2 * r, key, sides=8)
    if z1 >= MAST_H:
        for z in (10.2, 10.9):
            k.box(-1.0, 1.0, -0.08, 0.08, z, z + 0.16, 'gunmetal')
            for x in (-0.9, -0.45, 0.45, 0.9):
                k.box(x - 0.06, x + 0.06, -0.06, 0.06, z - 0.32, z + 0.48, 'rgrey')
            for sx in (-1, 1):
                k.beam((0, 0, z - 0.55), (sx * 0.6, 0, z + 0.02), 0.1, 'gunmetal')
        k.beam((0, 0, 11.3), (0, 0, MAST_H), 0.12, 'gunmetal', sides=6)              # the pennant's staff
        k.cbox((0.42, 0, 11.68), (0.75, 0.04, 0.42), 'rred', rz=8)
        k.cbox((1.05, 0, 11.62), (0.6, 0.04, 0.34), 'rred', rz=-14)
        k.cbox((0.62, 0, 11.68), (0.32, 0.05, 0.22), 'ryel', rz=8)


def mast_foot(k, snapped=False):
    """The mast's concrete block and the four thick struts holding the pole's foot, from the footprint's corners."""
    k.box(-0.6, 0.6, -0.6, 0.6, 0.0, 0.6, 'grey')
    for sx in (-1, 1):
        for sy in (-1, 1):
            k.beam((sx * 0.92, sy * 0.92, 0.05), (sx * 0.17, sy * 0.17, 2.55), L1, 'rust')
            k.box(sx * 0.92 - 0.14, sx * 0.92 + 0.14, sy * 0.92 - 0.14, sy * 0.92 + 0.14, 0.0, 0.06, 'gunmetal')
            k.cbox((sx * 0.2, sy * 0.2, 2.45), (0.1, 0.3, 0.4), 'gunmetal', rz=45 if sx * sy > 0 else -45)


def palo_radio(k, fallen=False):
    """The Horde base's radio mast (step 113): 12 m of welded pipe 32 cm thick at the foot and 22 at the top on a
    concrete block 1.2 m wide, four thick struts at its foot, two cross arms 2 m wide with antenna rods near the top, a
    red and yellow pennant on top, bands painted round it; footprint 2 by 2 m. Fallen: snapped just above its struts,
    the pole lying on the ground toward +X, its cross arms bent."""
    mast_foot(k)
    if not fallen:
        mast_pole(k, 0.6, MAST_H)
        return
    mast_pole(k, 0.6, 2.9)
    k.cbox((0.05, 0, 3.0), (0.3, 0.3, 0.2), 'rgrey', ry=30)                        # the torn end
    # the pole lying on toward +X, its arms' side flat on the ground, its foot by the stump
    k.xf = Matrix.Translation((-2.3, 0.15, 0.17)) @ lie((0, 0, 0), 90, twist=90)
    mast_pole(k, 2.95, MAST_H - 0.02)
    # the cross arms bent on the ground, the pennant in the dirt
    k.xf = Matrix.Identity(4)
    for x in (7.9, 8.6):
        k.beam((x - 0.35, -1.0, 0.09), (x + 0.2, 1.0, 0.3), 0.16, 'gunmetal')
        k.beam((x + 0.15, 0.9, 0.25), (x + 0.55, 1.25, 0.65), 0.12, 'rgrey')
    k.cbox((10.0, 0.3, 0.03), (0.8, 0.5, 0.04), 'rred', rz=20)                       # the pennant in the dirt


ANT_H = 20.0
ANT_FOOT, ANT_TOP = 2.8, 0.6   # the lattice's side at the foot and at 18 m: a taper that reads from far


def lattice(k, z0, z1):
    """The relay's three-sided lattice tower between heights `z0` and `z1`: three legs ANT_FOOT apart at the foot and
    ANT_TOP at 18 m, a ring of members every 2 m and one diagonal a face in each bay, zig-zagging; red and yellow
    bands painted on the legs; a scrap ladder up the front."""
    def corner(i, z):
        r = (ANT_FOOT + (ANT_TOP - ANT_FOOT) * z / 18.0) / math.sqrt(3)   # the legs' circle at height z
        a = math.radians(-90 + 120 * i)
        return Vector((r * math.cos(a), r * math.sin(a), z))
    bands = [(0.0, 4.4, 'rgrey'), (4.4, 6.0, 'rred'), (6.0, 6.8, 'ryel'), (6.8, 11.0, 'rgrey'), (11.0, 12.8, 'rred'),
             (12.8, 13.6, 'ryel'), (13.6, 18.0, 'rgrey')]
    for i in range(3):
        for a, b, key in bands:
            lo, hi = max(a, z0), min(b, z1)
            if hi - lo > 0.05:
                k.beam(corner(i, lo), corner(i, hi), 0.24, key)
    z = 2.0
    while z <= 18.0:
        if z0 <= z <= z1:
            for i in range(3):
                k.beam(corner(i, z), corner((i + 1) % 3, z), L1, 'rust' if int(z) % 4 else 'gunmetal')
        if z0 <= z - 2.0 and z <= z1:
            for i in range(3):
                flip = int(z / 2) % 2
                a, b = (i, (i + 1) % 3) if flip else ((i + 1) % 3, i)
                k.beam(corner(a, z - 2.0), corner(b, z), L1, 'rust')
        z += 2.0
    # the ladder up the front face, two rails just off it
    lo, hi = max(0.2, z0), min(17.8, z1)
    if hi - lo > 0.5:
        p0, p1 = corner(0, lo), corner(0, hi)
        k.beam(p0 + Vector((0, -0.25, 0)), p1 + Vector((0, -0.25, 0)), 0.5, 'gunmetal', h=0.06)


def lattice_head(k):
    """The relay tower's crown from 18 m, made big so it reads from far beside the base's mast, as the sheet draws it:
    a three-sided platform 2.4 m across, a short post, four cross arms 4 m long with thick dipole rods 1.5 m tall, the
    scrap dish 1.8 m across facing out, the red lamp box on top."""
    r = 1.4
    k.solid([(r * math.cos(math.radians(-90 + 120 * i)), r * math.sin(math.radians(-90 + 120 * i)), z)
             for i in range(3) for z in (17.95, 18.14)], 'rgrey')
    k.beam((0, 0, 18.1), (0, 0, 19.6), 0.3, 'rgrey', sides=6)
    for z, ang in ((18.6, 0), (18.6, 90), (19.15, 45), (19.15, 135)):
        d = Vector((math.cos(math.radians(ang)), math.sin(math.radians(ang)), 0))
        k.beam(Vector((0, 0, z)) - d * 2.0, Vector((0, 0, z)) + d * 2.0, 0.2, 'gunmetal')
        for s in ((-1, 1) if z < 19 else (1,)):
            p = Vector((0, 0, z)) + d * s * 1.85
            k.beam(p - Vector((0, 0, 0.65)), p + Vector((0, 0, 0.85)), 0.2, 'rgrey')
    k.drum((0.0, -0.95, 18.95), 0.9, 0.16, 'rgrey', axis='Y', sides=8)
    k.box(-0.1, 0.1, -0.9, -0.5, 18.85, 19.05, 'gunmetal')
    k.box(-0.28, 0.28, -0.28, 0.28, 19.6, 20.0, 'rred')


def antenna_ponte(k, fallen=False):
    """The Horde's radio relay antenna (step 114), 20 m, the tallest thing on the battlefield: a three-sided lattice
    tower of welded scrap tubes, 2.8 m wide at the foot and 0.6 m at 18 m (wider than the game's 2 by 2 m cell so the
    taper reads from far, as the sheet draws it), on three concrete feet; a ladder up its
    front; at the top four cross arms with thick dipole rods, a small dish and a red lamp box; red and yellow bands
    painted on the legs. Fallen: buckled at a third of its height and lying on the ground toward
    +X, its top part twisted; the feet left where they stood."""
    for i in range(3):
        a = math.radians(-90 + 120 * i)
        r = ANT_FOOT / math.sqrt(3)
        k.box(r * math.cos(a) - 0.3, r * math.cos(a) + 0.3, r * math.sin(a) - 0.3, r * math.sin(a) + 0.3, 0.0, 0.35, 'grey')
    if not fallen:
        lattice(k, 0.0, ANT_H)
        lattice_head(k)
        return
    # the lower third lying from its feet, a little off the ground on its legs
    k.xf = Matrix.Translation((1.7, 0.0, 0.93)) @ lie((0, 0, 0), 90, twist=30)
    lattice(k, 0.35, 6.0)
    # the rest bent away at the buckle and twisted, lying on
    k.xf = Matrix.Translation((7.85, 0.35, 1.95)) @ Matrix.Rotation(math.radians(9), 4, 'Z') @ lie((0, 0, 0), 90, twist=75) @ Matrix.Translation((0, 0, -6.0))
    lattice(k, 6.0, 18.0)
    lattice_head(k)


# ---------------------------------------------------------------------------------------------------------------- tent

TENT_L, TENT_W, TENT_H, TENT_EAVE = 6.0, 3.0, 2.6, 1.5


def tenda(k, broken=False):
    """A Horde quarters tent (step 116): a ridge tent of patched canvas in faded blood red with dirty yellow, grey and
    rust-brown patches, 6 m long, 3 m wide, its walls 1.5 m high and its ridge at 2.6 m, on thick timber poles; the
    door in the middle of the front, its flap rolled up over the dark inside; guy ropes to chunky stakes 1 m out
    (thicker than ropes are, so the pixel filter keeps them); bedrolls, a crate and a pot on a tripod by the door.
    Destroyed: fallen flat over its poles, one pole snapped and sticking up, burnt holes in the canvas, the ropes
    slack, the crate smashed, the pot knocked over."""
    hl, hw = TENT_L / 2, TENT_W / 2
    stakes = [(x, sy * (hw + 1.0)) for x in (-2.9, 0.0, 2.9) for sy in (-1, 1)] + [(sx * (hl + 0.9), 0.0) for sx in (-1, 1)]
    for x, y in stakes:
        k.box(x - 0.08, x + 0.08, y - 0.08, y + 0.08, 0.0, 0.32, 'rbrown')
    if not broken:
        prof = [(-hw, 0.0), (hw, 0.0), (hw, TENT_EAVE), (0.0, TENT_H), (-hw, TENT_EAVE)]
        k.solid([(x, y, z) for x in (-hl, hl) for y, z in prof], 'rred')
        slope = math.degrees(math.atan2(TENT_H - TENT_EAVE, hw))
        def roof_patch(x, sy, d, w, l, key):
            """A patch on the roof's slope `sy`, `d` metres down from the ridge."""
            run = math.cos(math.radians(slope))
            y, z = sy * d * run, TENT_H - d * math.sin(math.radians(slope))
            k.cbox((x, y + sy * 0.03, z + 0.03), (l, w * run + 0.01, 0.04), key, rx=sy * slope)
        for (x, sy, d, w, l, key) in [(-1.8, -1, 0.7, 0.8, 1.1, 'ryel'), (0.9, -1, 1.1, 0.7, 0.9, 'rgrey'),
                                      (2.2, -1, 0.5, 0.6, 0.8, 'ryel'), (-0.6, 1, 0.9, 0.9, 1.2, 'rbrown'),
                                      (1.7, 1, 0.6, 0.6, 0.9, 'ryel')]:
            roof_patch(x, sy, d, w, l, key)
        for (x, y, z, sx, sz, key) in [(-2.2, -hw - 0.02, 0.8, 0.7, 0.6, 'rgrey'), (2.1, -hw - 0.02, 1.0, 0.9, 0.5, 'ryel'),
                                       (-1.1, hw + 0.02, 0.6, 0.8, 0.6, 'ryel')]:
            k.box(x - sx / 2, x + sx / 2, y - 0.02, y + 0.02, z - sz / 2, z + sz / 2, key)
        k.box(hl - 0.02, hl + 0.03, -0.9, -0.1, 0.5, 1.2, 'rgrey')                     # a patch on the right end
        # the door: the dark inside, the flap rolled up over it
        k.box(-0.6, 0.6, -hw - 0.03, -hw + 0.3, 0.0, 1.55, 'rubber')
        k.beam((-0.75, -hw - 0.12, 1.66), (0.75, -hw - 0.12, 1.66), 0.22, 'rred', sides=6)
        # the poles: at the corners and the middle of each long side, and the ridge's two, standing out of the canvas
        for x in (-hl - 0.06, 0.0, hl + 0.06):
            for sy in (-1, 1):
                if x == 0.0 and sy < 0:
                    continue
                k.box(x - 0.09, x + 0.09, sy * (hw + 0.06) - 0.09, sy * (hw + 0.06) + 0.09, 0.0, TENT_EAVE + 0.12, 'rbrown')
        for x in (-0.75, 0.75):
            k.box(x - 0.09, x + 0.09, -hw - 0.15, -hw + 0.03, 0.0, TENT_EAVE + 0.12, 'rbrown')
        for sx in (-1, 1):
            k.box(sx * (hl + 0.06) - 0.09, sx * (hl + 0.06) + 0.09, -0.09, 0.09, 0.0, TENT_H + 0.18, 'rbrown')
        # the guy ropes, eaves and ridge ends to the stakes
        for x, y in stakes:
            if y:
                a = (x, math.copysign(hw + 0.06, y), TENT_EAVE + 0.05)
            else:
                a = (math.copysign(hl + 0.06, x), 0.0, TENT_H + 0.1)
            k.beam(a, (x, y, 0.28), 0.1, 'rope')
        # by the door: two bedrolls, a crate, the pot on its tripod
        k.beam((-2.3, -hw - 0.45, 0.14), (-1.4, -hw - 0.45, 0.14), 0.28, 'canvas', sides=6)
        k.beam((-1.2, -hw - 0.5, 0.14), (-0.5, -hw - 0.75, 0.14), 0.28, 'canvas', sides=6)
        k.cbox((1.2, -hw - 0.5, 0.3), (0.8, 0.55, 0.6), 'rope', rz=-6)
        top = Vector((2.35, -hw - 0.75, 1.15))
        for a in (0, 120, 240):
            d = Vector((math.cos(math.radians(a + 20)), math.sin(math.radians(a + 20)), 0)) * 0.55
            k.beam(top + Vector((d.x, d.y, -1.15)), top, 0.1, 'rbrown')
        k.drum((2.35, -hw - 0.75, 0.55), 0.24, 0.32, 'gunmetal', sides=6)
        k.box(2.17, 2.53, -hw - 0.93, -hw - 0.57, 0.0, 0.08, 'rgrey')                # the fire's stones
    else:
        # the canvas fallen over its poles: a long low heap, higher where the left ridge pole still props it
        k.solid([(-hl - 0.1, -hw - 0.2, 0.0), (-hl - 0.1, hw + 0.2, 0.0), (-hl + 0.2, 0.0, 1.05), (-0.6, -0.4, 0.75),
                 (-0.5, hw, 0.2), (-0.5, -hw - 0.1, 0.15)], 'rred')
        k.solid([(-0.7, -hw - 0.1, 0.0), (-0.7, hw + 0.2, 0.0), (-0.5, 0.0, 0.7), (hl + 0.1, -hw - 0.2, 0.0),
                 (hl + 0.1, hw + 0.1, 0.0), (1.8, 0.2, 0.45), (hl - 0.3, -0.2, 0.3)], 'rred')
        for (x, y, z, sx, sy, rz, ry, key) in [(-1.7, -0.7, 0.68, 0.9, 0.7, 10, 18, 'rubber'), (1.2, 0.5, 0.42, 0.8, 0.6, -20, 0, 'rubber'),
                                               (2.4, -1.0, 0.22, 0.7, 0.5, 30, 0, 'rubber'), (-2.4, 0.9, 0.5, 0.8, 0.6, 0, 25, 'ryel'),
                                               (0.4, -1.2, 0.35, 1.0, 0.6, 5, 0, 'ryel'), (-0.9, 0.9, 0.45, 0.9, 0.7, -10, 0, 'rgrey')]:
            k.cbox((x, y, z), (sx, sy, 0.05), key, rz=rz, ry=ry)
        # the snapped pole sticking up out of it, its top part on the ground; the right ridge pole fallen
        k.beam((0.0, hw + 0.06, 0.0), (0.25, hw + 0.2, 1.1), L1, 'rbrown')
        k.beam((0.4, hw + 0.4, 0.09), (1.7, hw + 0.9, 0.09), L1, 'rbrown')
        k.beam((hl - 0.2, 0.0, 0.09), (hl + 0.6, -2.4, 0.09), L1, 'rbrown')
        k.beam((-hl - 0.06, 0.0, 0.0), (-hl + 0.25, 0.0, 1.1), L1, 'rbrown')
        # the ropes slack on the ground, the crate smashed, the pot knocked over, a burnt bedroll
        for x, y in stakes[::2]:
            k.beam((x, y, 0.05), (x * 0.85, y * 0.6, 0.05), 0.1, 'rope')
        for i, (x, y, rz) in enumerate([(1.1, -hw - 0.6, 20), (1.6, -hw - 0.3, 80), (0.8, -hw - 1.0, -30)]):
            k.cbox((x, y, 0.03), (0.75, 0.18, 0.05), 'rope', rz=rz)
        k.drum((2.5, -hw - 0.6, 0.22), 0.22, 0.32, 'gunmetal', axis='X', sides=6, rz=40)
        k.beam((-2.2, -hw - 0.4, 0.13), (-1.3, -hw - 0.6, 0.13), 0.26, 'rubber', sides=6)


# ------------------------------------------------------------------------------------------------------------ scaffold

def scaffold_frame(k, ladder=True):
    """The scaffold itself, 5.75 m long, 1 m deep and 3 m high along the back of the footprint, where the half-built
    wall stands (the wall is not part of it): three timber posts each side, the plank deck at 2 m and half a deck at
    1 m, X braces of scrap pipe across the front bays, two guard rails of pipe, a ladder up the right bay."""
    x0, x1, yf, yb = -4.0, 1.75, 1.6, 2.6
    posts = (x0 + 0.1, (x0 + x1) / 2, x1 - 0.1)
    for x in posts:
        for y in (yf, yb):
            k.box(x - 0.09, x + 0.09, y - 0.09, y + 0.09, 0.0, 3.0, 'rbrown')
            k.box(x - 0.1, x + 0.1, y - 0.1, y + 0.1, 0.6, 0.85, 'rred')            # a red-painted band
        k.box(x - 0.09, x + 0.09, yf, yb, 1.86, 2.0, 'rbrown')                       # the transoms
    for y in (yf, yb):
        k.box(x0, x1, y - 0.09, y + 0.09, 1.86, 2.0, 'rbrown')                       # the ledgers
        k.box(x0, x1, y - 0.07, y + 0.07, 0.3, 0.44, 'rgrey')
    for j in range(4):                                                               # the deck's rough planks
        y = yf + 0.05 + j * 0.24
        k.box(x0 - 0.05 + 0.04 * (j % 2), x1 + 0.05 - 0.04 * (j % 2), y, y + 0.22, 2.0, 2.07, 'rope')
    for j in range(4):                                                               # half a deck at 1 m, left bay
        y = yf + 0.05 + j * 0.24
        k.box(x0 + 0.05, posts[1] - 0.05, y, y + 0.22, 1.0, 1.06, 'rope')
    k.box(x0, posts[1], yf - 0.07, yf + 0.07, 0.94, 1.0, 'rgrey')
    for a, b in ((posts[0], posts[1]), (posts[1], posts[2])):                       # the X braces of pipe
        k.beam((a, yf - 0.12, 0.45), (b, yf - 0.12, 1.85), 0.12, 'rgrey', sides=6)
        k.beam((a, yf - 0.12, 1.85), (b, yf - 0.12, 0.45), 0.12, 'rgrey', sides=6)
    for z in (2.5, 2.9):                                                             # the guard rails
        k.beam((x0, yf - 0.1, z), (x1, yf - 0.1, z), 0.12, 'rgrey', sides=6)
    k.beam((x0 + 0.1, yf - 0.1, 2.5), (x0 + 0.1, yb + 0.1, 2.5), 0.12, 'rgrey', sides=6)
    for dx in (-0.22, 0.22) if ladder else ():                                       # the ladder up the right bay
        k.beam((1.05 + dx, yf - 0.55, 0.0), (1.05 + dx, yf - 0.12, 2.6), 0.1, 'rbrown')
    for t in (0.2, 0.4, 0.6, 0.8) if ladder else ():
        k.box(0.85, 1.25, yf - 0.55 + 0.43 * t - 0.04, yf - 0.55 + 0.43 * t + 0.04, 2.6 * t - 0.04, 2.6 * t + 0.04, 'rbrown')


def mixer(k, x, y, tip=0.0):
    """The rusty cement mixer: its drum on a red frame with two wheels (`tip` degrees over on its side)."""
    k.cbox((x, y, 0.45), (0.9, 0.5, 0.08), 'rred', ry=tip)
    k.beam((x - 0.35, y, 0.45), (x - 0.35, y, 0.95), 0.1, 'rred')
    k.drum((x + 0.05, y, 0.95), 0.42, 0.75, 'rust', axis='X', sides=8, tilt=-35 + tip)
    k.drum((x + 0.45, y, 1.15), 0.25, 0.15, 'rust', axis='X', sides=8, tilt=-35 + tip)
    for sy in (-1, 1):
        k.drum((x - 0.2, y + sy * 0.33, 0.2), 0.2, 0.08, 'rubber', axis='Y', sides=8)


def impalcatura(k, broken=False):
    """The scaffold of a Horde building site with the engineers' gear (step 117), within 8 by 6 m: the scaffold along
    the back (scaffold_frame); in front of it the stack of grey concrete blocks 1.5 by 2 m and 1 m high, the rusty
    cement mixer, a wheelbarrow, a coil of wire, a shovel and a pick leaning on the scaffold. Destroyed: the scaffold
    fallen forward on its side, its poles and planks scattered, the blocks spilled, the mixer tipped over."""
    if not broken:
        scaffold_frame(k)
        k.box(2.2, 3.7, -0.6, 1.4, 0.0, 0.5, 'grey')                              # the concrete blocks
        k.box(2.25, 3.65, -0.55, 0.9, 0.5, 1.0, 'grey')
        for y in (-0.2, 0.45):
            k.box(2.2, 3.7, y - 0.02, y + 0.02, 0.0, 1.0, 'rgrey')
        mixer(k, -1.2, -0.3)
        # the wheelbarrow, its tray, wheel and handles
        k.solid([(-2.7, -0.75, 0.35), (-2.7, -0.15, 0.35), (-3.35, -0.8, 0.7), (-3.35, -0.1, 0.7),
                 (-2.0, -0.85, 0.7), (-2.0, -0.05, 0.7), (-2.4, -0.7, 0.25), (-2.4, -0.2, 0.25)], 'rgrey')
        k.drum((-1.75, -0.45, 0.2), 0.2, 0.1, 'rubber', axis='Y', sides=8)
        for y in (-0.75, -0.15):
            k.beam((-1.75, y, 0.2), (-3.6, y, 0.6), 0.08, 'rbrown')
        k.drum((0.4, -1.4, 0.08), 0.42, 0.16, 'rubber', sides=10)                # the coil of wire
        k.drum((0.4, -1.4, 0.17), 0.22, 0.02, 'grey', sides=8)
        # the shovel and the pick leaning on the right post
        k.beam((1.85, 1.0, 0.3), (1.75, 1.45, 1.5), 0.08, 'rbrown')
        k.cbox((1.88, 0.95, 0.18), (0.26, 0.05, 0.32), 'gunmetal', rx=-20)
        k.beam((2.05, 1.0, 0.0), (1.9, 1.48, 1.2), 0.08, 'rbrown')
        k.cbox((1.93, 1.4, 1.15), (0.6, 0.08, 0.08), 'gunmetal', ry=20)
    else:
        # the scaffold fallen forward: the frame lies on its face, tipped about its front foot
        k.xf = Matrix.Translation((0.0, 1.5, 0.12)) @ Matrix.Rotation(math.radians(84), 4, 'X') @ Matrix.Translation((0.0, -1.6, 0.0))
        scaffold_frame(k, ladder=False)
        k.xf = Matrix.Identity(4)
        for dy in (-0.22, 0.22):                                                     # the ladder thrown down
            k.beam((2.0, -2.2 + dy, 0.05), (4.4, -1.6 + dy, 0.05), 0.1, 'rbrown')
        for t in (0.3, 0.6):
            k.cbox((2.0 + 2.4 * t, -1.9 + 0.6 * t, 0.05), (0.08, 0.5, 0.08), 'rbrown', rz=14)
        for i, (x, y, rz) in enumerate([(-2.8, 1.8, 15), (-0.9, 2.3, -10), (0.8, 1.9, 30), (-1.8, 2.6, 80), (2.5, 2.3, -40)]):
            k.cbox((x, y, 0.04), (1.6, 0.22, 0.06), 'rope', rz=rz)
        # the blocks spilled, the mixer over on its side, the barrow upturned, the coil
        k.box(2.2, 3.7, -0.6, 1.4, 0.0, 0.5, 'grey')
        for (x, y, rz) in [(3.0, -1.1, 20), (2.1, -1.6, -35), (3.6, -1.8, 50), (1.6, -0.8, 10), (2.7, -2.3, -15)]:
            k.cbox((x, y, 0.13), (0.45, 0.25, 0.25), 'grey', rz=rz)
        mixer(k, -1.4, -1.4, tip=70)
        k.cbox((-3.0, -1.4, 0.18), (1.2, 0.7, 0.3), 'rgrey', rz=25)
        k.drum((-2.3, -2.0, 0.2), 0.2, 0.1, 'rubber', axis='Y', sides=8, rz=25)
        k.drum((0.6, -2.0, 0.08), 0.42, 0.16, 'rubber', sides=10)
        k.beam((-0.5, -2.6, 0.05), (0.7, -2.2, 0.05), 0.08, 'rbrown')
        k.cbox((-0.6, -2.62, 0.04), (0.26, 0.32, 0.05), 'gunmetal', rz=20)


BUILD = {
    'orda_gabbia': (gabbia, 'aperta'),
    'orda_posto_radio': (posto_radio, 'distrutto'),
    'orda_deposito': (deposito, 'distrutto'),
    'orda_palo_radio': (palo_radio, 'abbattuto'),
    'orda_antenna_ponte': (antenna_ponte, 'abbattuto'),
    'orda_tenda': (tenda, 'distrutto'),
    'orda_impalcatura': (impalcatura, 'distrutto'),
}


def build(i, second=False):
    fn, state = BUILD[i]
    k = Kit(i + ('_' + state if second else ''))
    if second:
        fn(k, True)
    else:
        fn(k)
    return k


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    ids = list(BUILD) if 'all' in args else [a for a in args if a in BUILD]
    for i in ids:
        for second in (False, True):
            k = build(i, second)
            n, cols = k.tris(), k.colours()
            one = k.finish()
            dims = [round(v, 2) for v in one.dimensions]
            print('STRUTTURA', one.name, n, 'triangoli,', len(cols), 'colori', cols, 'misure', dims)
            if 'export' in args:
                k.export(os.path.join(ROOT, 'assets', 'models', one.name + '.glb'))
