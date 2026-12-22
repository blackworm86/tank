"""The Merchants' road-train shop, by hand (2026-12-22, step 118; catalogo.toml mercanti_autotreno), on the Studio's
construction sheet references/concepts/mercanti_autotreno/mercanti_autotreno-c01.png: an armoured purple tractor unit
with a plough, six wheels and a machine gun behind a round shield on the cab's roof, pulling on one drawbar a two-axle
shop trailer under a purple and white striped awning; no Meshy.

Measured on the sheet's side, top and end views against its 0-14 m bar: the tractor 6.8 m from the plough's tip to
the coupling, 3.05 m to the cab's roof; the trailer's box 6.2 m long and 2.7 m wide, the awning's ridge at 3.45 m;
the drawbar 0.85 m in front of the box; 14 m in all. Paint: the Merchants' purple, canvas white and dark plum, steel
kept clean, never olive, red or yellow.

Two models, parted as the sheet parts them (the game hitches them, F4):
- assets/models/mercanti_motrice.glb, and _distrutta (burnt black, the tyres gone to the rims, the roof gun bent):
  HULL (extras: budget, collision, running) with TYRE.L/R.01 (front, steering), .02, .03, TURRET (the ring, the
  pedestal, the round shield) with GUN on the trunnions, ANT.1, FX.muzzle, FX.exhaust and FX.hitch, the coupling's
  pin the trailer's drawbar eye hangs on;
- assets/models/mercanti_rimorchio.glb on the road, _negozio parked as a shop (both side panels folded down level as
  counters 1.1 m high on two legs each, crates on them and on shelves inside, the awning's edge let down over them),
  and _distrutto (burnt, the awning gone to rags on bare bows, the tyres to the rims): HULL with TYRE.L/R.01 and .02
  and TIMONE, the drawbar, its pivot on the front axle, so the game can swing it to the tractor's FX.hitch.
Each piece's origin on the ground in the middle of its length; Blender's frame, front -Y, x the vehicle's left,
metres. Under 2000 triangles the tractor and 1500 the trailer (the boss class, 3500 in all), at most eight palette
colours each.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/mercanti_autotreno.py -- [export]"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy, bmesh
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

L1 = 0.18
TRAVEL = 0.10

# ---- the tractor's measures: s metres back from the plough's tip ----------------------------------------------------
T_LEN = 6.8
T_TYRE_R, T_TYRE_W, T_TYRE_X = 0.62, 0.45, 1.02
T_AXLES = (('01', 1.25), ('02', 4.35), ('03', 5.55))
CAB_X, CAB_S0, CAB_S1, ROOF = 1.20, 1.80, 4.60, 3.05
MOUNT_S, TRUNNION = 3.10, 3.62
HITCH = (6.92, 0.88)                      # the coupling's pin: s, height

# ---- the trailer's: s metres back from the box's front -------------------------------------------------------------
R_LEN = 6.2
R_TYRE_R, R_TYRE_W, R_TYRE_X = 0.58, 0.45, 1.10
R_AXLES = (('01', 0.85), ('02', 4.80))
BOX_X, BOX_Z0, BOX_Z1 = 1.35, 1.10, 2.95
EAVE_X, EAVE_Z, RIDGE_Z = 1.47, 3.05, 3.45
PANEL = (1.30, 4.90, 1.15, 2.55)          # the side panel, the counter when down: s0, s1, z0 (its hinge), z1
STRIPES = 8


class Build:
    """One model's pieces in its Model, placed by (x, s, z): s along the length from the front, the origin in the
    middle of `length`; `burnt` paints them as a wreck."""

    def __init__(self, name, length, burnt=False, drop=0.0):
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o, do_unlink=True)
        self.m = Model('MERCANTI_' + name.upper())
        self.name, self.length, self.burnt, self.drop = name, length, burnt, drop
        self.n = 0

    def Y(self, s):
        return s - self.length / 2

    def P(self, x, s, z):
        return Vector((x, self.Y(s), z))

    def key(self, k):
        if not self.burnt:
            return k
        return {'mviola': 'rubber', 'mporpora': 'gunmetal', 'mtela': 'canvas2', 'glass': 'rubber', 'wood': 'rubber',
                'steel': 'gunmetal'}.get(k, k)

    def _name(self, part):
        self.n += 1
        return '%s_%03d' % (part, self.n)

    def dz(self, part):
        """How far a wreck sits lower: all of it but the rims, which stay on the ground."""
        return 0.0 if part.startswith('TYRE') else self.drop

    def solid(self, part, pts, k):
        return self.m.solid(self._name(part), [self.P(x, s, z - self.dz(part)) for x, s, z in pts], self.key(k))

    def box(self, part, x0, x1, s0, s1, z0, z1, k):
        return self.solid(part, [(x, s, z) for x in (x0, x1) for s in (s0, s1) for z in (z0, z1)], k)

    def both(self, part, x0, x1, s0, s1, z0, z1, k):
        for sx in (1, -1):
            self.box(part, *sorted((sx * x0, sx * x1)), s0, s1, z0, z1, k)

    def cyl(self, part, x, s, z, r, depth, k, axis='X', sides=10):
        dz = self.dz(part)
        return self.m.cyl(self._name(part), tuple(self.P(x, s, z - dz)), r, depth, self.key(k), axis=axis, sides=sides)

    def beam(self, part, a, b, w, k, sides=4):
        """A member from `a` to `b` (x, s, z), `w` thick."""
        a, b = self.P(*a), self.P(*b)
        a.z -= self.dz(part); b.z -= self.dz(part)
        d = (b - a).normalized()
        ref = Vector((0, 0, 1)) if abs(d.z) < 0.95 else Vector((1, 0, 0))
        u = d.cross(ref).normalized(); v = u.cross(d).normalized()
        pts = [p + u * (w / 2 * math.cos(2 * math.pi * (i + 0.5) / sides)) + v * (w / 2 * math.sin(2 * math.pi * (i + 0.5) / sides))
               for p in (a, b) for i in range(sides)]
        return self.m.solid(self._name(part), pts, self.key(k))

    def coin(self, part, x, s, z, r, side):
        """The Merchants' sign, a white coin with a purple heart, on the face at `x` looking out to `side` (+1 left)."""
        self.cyl(part, x + side * 0.015, s, z, r, 0.03, 'mtela', sides=12)
        self.cyl(part, x + side * 0.035, s, z, r * 0.38, 0.02, 'mviola', sides=8)

    def tyre(self, tag, sd, sx, s, r, w, x):
        if self.burnt:                                     # the tyre burnt away: the bare rim
            self.m.cyl(self._name('TYRE_%s%s' % (sd, tag)), tuple(self.P(sx * x, s, r * 0.66)), r * 0.66, w * 0.7, 'rust',
                       axis='X', sides=8)
        else:
            self.cyl('TYRE_%s%s' % (sd, tag), sx * x, s, r, r, w, 'rubber', sides=10)
            self.cyl('TYRE_%s%s' % (sd, tag), sx * x, s, r, r * 0.55, w + 0.01, 'steel', sides=6)

    # ---- the contract -------------------------------------------------------------------------------------------
    def join(self, prefix, name, pivot, parent):
        """The pieces named <prefix>_* joined into one mesh `name`, a material slot a colour, its origin at `pivot`
        (world), a child of `parent`."""
        parts = [o for o in self.m.c.objects if o.type == 'MESH' and o.name.startswith(prefix + '_')]
        slots, bm = {}, bmesh.new()
        for o in parts:
            part = bmesh.new()
            part.from_mesh(o.data)
            part.transform(Matrix.Translation(-pivot) @ o.matrix_world)
            for f in part.faces:
                f.material_index = slots.setdefault(o.data.materials[f.material_index].name, len(slots))
            tmp = bpy.data.meshes.new('_tmp')
            part.to_mesh(tmp); part.free()
            bm.from_mesh(tmp)
            bpy.data.meshes.remove(tmp)
        for o in parts:
            me = o.data
            bpy.data.objects.remove(o, do_unlink=True)
            bpy.data.meshes.remove(me)
        me = bpy.data.meshes.new(name)
        bm.to_mesh(me); bm.free()
        for nm in slots:
            me.materials.append(bpy.data.materials[nm])
        o = bpy.data.objects.new(name, me)
        self.m.c.objects.link(o)
        o.location = pivot
        bpy.context.view_layer.update()
        o.parent = parent; o.matrix_parent_inverse = parent.matrix_world.inverted()
        return o

    def empty(self, name, at, parent):
        e = bpy.data.objects.new(name, None); self.m.c.objects.link(e)
        e.location = at
        if parent is not None:
            bpy.context.view_layer.update()
            e.parent = parent; e.matrix_parent_inverse = parent.matrix_world.inverted()
        return e

    def export(self, objs, budget):
        bpy.context.view_layer.update()
        path = os.path.join(ROOT, 'assets', 'models', self.name + '.glb')
        if EXPORT:
            lc = next(c for c in bpy.context.view_layer.layer_collection.children if c.collection == self.m.c)
            bpy.context.view_layer.active_layer_collection = lc
            bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_active_collection=True, export_apply=True,
                                      export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
        meshes = [o for o in objs if o.type == 'MESH']
        cols = sorted({ms.material.name for o in meshes for ms in o.material_slots if ms.material})
        print('AUTOTRENO', self.name, tris(meshes), 'triangoli su', budget, ',', len(cols), 'colori', cols, ',',
              len(meshes), 'pezzi', sorted(o.name for o in objs))


# =================================================================================================== the tractor
def motrice(burnt=False):
    b = Build('mercanti_motrice' + ('_distrutta' if burnt else ''), T_LEN, burnt, drop=0.21 if burnt else 0.0)
    H = 'HULL'
    for tag, s in T_AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            b.tyre(tag, sd, sx, s, T_TYRE_R, T_TYRE_W, T_TYRE_X)
    arch = T_TYRE_R * 2 + TRAVEL + 0.025
    # chassis, the boxes between the axles, the fenders
    b.box(H, -0.50, 0.50, 0.85, 6.95, 0.72, 1.06, 'mporpora')
    b.both(H, 0.50, 1.12, 2.05, 3.75, 0.55, 1.06, 'mporpora')
    b.both(H, 0.62, 1.30, 0.52, 1.95, arch, arch + 0.12, 'mviola')
    b.both(H, 0.62, 1.30, 3.62, 6.15, arch, arch + 0.12, 'mporpora')
    # the plough: a steel V, its point forward, on two arms to the bumper
    for sx in (1, -1):
        b.solid(H, [(sx * x, s + ds, z) for x, s in ((0.0, 0.02), (1.45, 0.42)) for ds in (0.0, 0.13)
                    for z in (0.28, 0.98)] + [(0.0, 0.17, 1.06), (sx * 1.45, 0.57, 1.06)], 'steel')
        b.beam(H, (sx * 0.55, 0.38, 0.75), (sx * 0.55, 0.70, 0.82), 0.16, 'gunmetal')
    b.box(H, -1.22, 1.22, 0.62, 0.84, 0.62, 1.02, 'steel')
    # the hood, the grille and its slots, the lamps
    b.solid(H, [(x, s, z) for x in (0.96, -0.96) for s, z in ((0.80, 1.02), (0.80, 1.86), (1.82, 1.02), (1.82, 1.98))], 'mviola')
    b.box(H, -0.72, 0.72, 0.76, 0.81, 1.12, 1.80, 'steel')
    for z in (1.28, 1.50):
        b.box(H, -0.60, 0.60, 0.74, 0.77, z, z + 0.10, 'mporpora')
    b.both(H, 0.76, 0.92, 0.75, 0.80, 1.58, 1.74, 'mtela')
    # the cab: an armoured box, its front leaning back, slit windows, the coin on the doors
    b.solid(H, [(x, s, z) for x in (CAB_X, -CAB_X) for s, z in ((CAB_S0, 1.04), (CAB_S0 + 0.22, ROOF), (CAB_S1, 1.04), (CAB_S1, ROOF))], 'mviola')
    for sx in (1, -1):
        b.solid(H, [(sx * x, s, z) for x in (0.12, 0.98) for s, z in ((CAB_S0 + 0.13, 2.42), (CAB_S0 + 0.19, 2.80),
                                                                       (CAB_S0 + 0.08, 2.42), (CAB_S0 + 0.14, 2.80))], 'glass')
        b.box(H, *sorted((sx * CAB_X, sx * (CAB_X + 0.03))), 2.10, 3.00, 2.42, 2.78, 'glass')
        b.box(H, *sorted((sx * CAB_X, sx * (CAB_X + 0.03))), 3.30, 4.10, 2.48, 2.72, 'glass')
        b.box(H, *sorted((sx * (CAB_X - 0.02), sx * (CAB_X + 0.05))), 2.00, 3.10, 2.30, 2.40, 'mporpora')
        b.coin(H, sx * CAB_X, 2.58, 1.72, 0.30, sx)
    b.box(H, -CAB_X - 0.02, CAB_X + 0.02, 2.55, 4.20, ROOF, ROOF + 0.08, 'mporpora')
    # the deck behind the cab, two crates and a barrel lying across it, the coupling
    b.box(H, -1.15, 1.15, CAB_S1, 6.80, 1.06, 1.52, 'mviola')
    b.box(H, -1.17, 1.17, CAB_S1, 6.80, 1.42, 1.54, 'mporpora')
    b.box(H, 0.15, 0.95, 4.72, 5.32, 1.54, 2.06, 'wood')
    b.box(H, -0.90, -0.20, 4.78, 5.30, 1.54, 1.96, 'wood')
    b.cyl(H, 0.0, 6.15, 1.86, 0.32, 1.70, 'wood', sides=8)
    b.box(H, -0.30, 0.30, 6.72, 7.00, 0.74, 1.00, 'gunmetal')
    # the exhaust stack behind the cab
    b.cyl(H, -0.95, 4.72, 2.35, 0.11, 2.30, 'gunmetal', axis='Z', sides=6)
    # the machine gun: TURRET (ring, pedestal, round shield), GUN (receiver, barrel, ammo box)
    b.cyl('TURRET', 0.0, MOUNT_S, ROOF + 0.13, 0.46, 0.10, 'gunmetal', axis='Z', sides=10)
    b.box('TURRET', -0.10, 0.10, MOUNT_S - 0.10, MOUNT_S + 0.10, ROOF + 0.18, TRUNNION - 0.16, 'gunmetal')
    if burnt:                                      # the shield bent back, the barrel bent down
        b.solid('TURRET', [(x, s, z) for x in (-0.42, 0.42) for s, z in ((MOUNT_S - 0.30, 3.35), (MOUNT_S - 0.15, 3.85),
                                                                         (MOUNT_S - 0.36, 3.35), (MOUNT_S - 0.21, 3.85))], 'gunmetal')
        b.box('GUN', -0.11, 0.11, MOUNT_S - 0.35, MOUNT_S + 0.30, TRUNNION - 0.12, TRUNNION + 0.12, 'gunmetal')
        b.beam('GUN', (0.0, MOUNT_S - 0.35, TRUNNION), (0.0, MOUNT_S - 0.95, TRUNNION - 0.05), L1 * 0.7, 'gunmetal', sides=6)
        b.beam('GUN', (0.0, MOUNT_S - 0.95, TRUNNION - 0.05), (0.18, MOUNT_S - 1.35, TRUNNION - 0.45), L1 * 0.7, 'gunmetal', sides=6)
    else:
        b.cyl('TURRET', 0.0, MOUNT_S - 0.33, 3.58, 0.44, 0.06, 'mporpora', axis='Y', sides=12)
        b.box('GUN', -0.11, 0.11, MOUNT_S - 0.40, MOUNT_S + 0.32, TRUNNION - 0.12, TRUNNION + 0.12, 'gunmetal')
        b.cyl('GUN', 0.0, MOUNT_S - 1.05, TRUNNION, L1 * 0.36, 1.30, 'gunmetal', axis='Y', sides=6)
        b.cyl('GUN', 0.0, MOUNT_S - 1.68, TRUNNION, 0.085, 0.12, 'gunmetal', axis='Y', sides=6)
    b.box('GUN', 0.11, 0.27, MOUNT_S - 0.14, MOUNT_S + 0.14, TRUNNION - 0.10, TRUNNION + 0.08, 'mporpora')
    # the whip antenna on the cab's back, one block thick (L1); a stump on the wreck
    b.cyl('ANT', 0.92, 4.35, ROOF + (0.25 if burnt else 0.55), L1 / 2, 0.50 if burnt else 1.10, 'gunmetal', axis='Z', sides=6)

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = 2000
    hull['collision'] = {'radius': 3.6}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': [
        {'x': T_TYRE_X, 'y': T_TYRE_R, 'z': -b.Y(s), 'r': T_TYRE_R, 'w': T_TYRE_W} for _, s in T_AXLES]})
    out = [hull]
    rz = T_TYRE_R * 0.66 if burnt else T_TYRE_R
    for tag, s in T_AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * T_TYRE_X, s, rz), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = rz
            out.append(t)
    turret = b.empty('TURRET', b.P(0, MOUNT_S, ROOF + 0.08 - b.drop), hull)
    gun = b.empty('GUN', b.P(0, MOUNT_S, TRUNNION - b.drop), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    out.append(b.join('ANT', 'ANT.1', b.P(0.92, 4.35, ROOF - b.drop), hull))
    out.append(b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull))
    out.append(b.join('TURRET', 'TURRET_body', turret.matrix_world.translation.copy(), turret))
    out.append(b.join('GUN', 'GUN_body', gun.matrix_world.translation.copy(), gun))
    out.append(b.empty('FX.muzzle', b.P(0, MOUNT_S - 1.75, TRUNNION - b.drop), gun))
    out.append(b.empty('FX.exhaust', b.P(-0.95, 4.72, 3.50 - b.drop), hull))
    out.append(b.empty('FX.hitch', b.P(0, HITCH[0], HITCH[1] - b.drop), hull))
    b.export(out, 2000)


# =================================================================================================== the trailer
def rimorchio(state='marcia'):
    burnt, shop = state == 'distrutto', state == 'negozio'
    b = Build('mercanti_rimorchio' + ('' if state == 'marcia' else '_' + state), R_LEN, burnt, drop=0.18 if burnt else 0.0)
    H = 'HULL'
    for tag, s in R_AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            b.tyre(tag, sd, sx, s, R_TYRE_R, R_TYRE_W, R_TYRE_X)
    arch = R_TYRE_R * 2 + TRAVEL + 0.025
    # the frame: two beams, the toolboxes between the axles, the mudguards, the rear bumper
    b.both(H, 0.40, 0.62, 0.05, 6.15, 0.74, BOX_Z0, 'gunmetal')
    b.both(H, 1.00, 1.30, 1.65, 4.00, 0.58, BOX_Z0, 'steel')
    for _, s in R_AXLES:
        b.both(H, 0.78, 1.40, s - 0.72, s + 0.72, arch, arch + 0.08, 'mporpora')
    b.box(H, -1.30, 1.30, 6.15, 6.30, 0.70, 0.95, 'steel')
    # the box: floor rail, ends, roof rail; whole sides on the road, cut round the counters as a shop
    b.box(H, -BOX_X - 0.03, BOX_X + 0.03, 0.0, R_LEN, BOX_Z0, BOX_Z0 + 0.12, 'mporpora')
    if burnt:                                # the roof gone: only its two side rails, sagging
        b.both(H, BOX_X - 0.12, BOX_X + 0.03, 0.0, R_LEN, 2.15, 2.30, 'mporpora')
    else:
        b.box(H, -BOX_X - 0.03, BOX_X + 0.03, 0.0, R_LEN, BOX_Z1 - 0.10, BOX_Z1, 'mporpora')
    top = 2.25 if burnt else BOX_Z1 - 0.10
    if shop:
        b.box(H, -BOX_X, BOX_X, 0.0, PANEL[0], BOX_Z0 + 0.12, top, 'mviola')
        b.box(H, -BOX_X, BOX_X, PANEL[1], R_LEN, BOX_Z0 + 0.12, top, 'mviola')
        b.box(H, -BOX_X, BOX_X, PANEL[0], PANEL[1], PANEL[3], top, 'mviola')
        b.box(H, -0.85, 0.85, PANEL[0], PANEL[1], BOX_Z0 + 0.12, PANEL[3], 'mporpora')    # the dark inside
        for sx in (1, -1):
            b.box(H, *sorted((sx * 0.85, sx * 1.30)), PANEL[0] + 0.1, PANEL[1] - 0.1, 1.86, 1.92, 'wood')   # a shelf
            for s0 in (1.55, 2.95):
                b.box(H, *sorted((sx * 0.92, sx * 1.28)), s0, s0 + 0.55, 1.92, 2.30, 'wood')
            # the counter: the panel folded down level on its hinge, two legs, crates on it
            x0, x1 = sx * BOX_X, sx * (BOX_X + PANEL[3] - PANEL[2])
            b.box(H, *sorted((x0, x1)), PANEL[0], PANEL[1], 1.05, 1.13, 'mviola')
            b.box(H, *sorted((x1 - sx * 0.08, x1)), PANEL[0], PANEL[1], 1.02, 1.15, 'mporpora')
            for s in (PANEL[0] + 0.25, PANEL[1] - 0.25):
                b.box(H, *sorted((x1 - sx * 0.30, x1 - sx * 0.12)), s - 0.09, s + 0.09, 0.0, 1.05, 'steel')
            for s0, w, h in ((1.60, 0.62, 0.48), (2.45, 0.48, 0.36), (3.75, 0.66, 0.52)):
                b.box(H, *sorted((sx * 1.55, sx * (1.55 + w))), s0, s0 + w, 1.13, 1.13 + h, 'wood')
    else:
        b.box(H, -BOX_X, BOX_X, 0.0, R_LEN, BOX_Z0 + 0.12, top, 'mviola')
        if not burnt:                        # the side panels shut, framed in plum, their hinges at the foot
            for sx in (1, -1):
                xo = sx * (BOX_X + 0.04)
                b.box(H, *sorted((sx * BOX_X, xo)), PANEL[0], PANEL[1], PANEL[2], PANEL[3], 'mviola')
                for z0, z1 in ((PANEL[2], PANEL[2] + 0.08), (PANEL[3] - 0.08, PANEL[3])):
                    b.box(H, *sorted((sx * BOX_X, xo + sx * 0.02)), PANEL[0], PANEL[1], z0, z1, 'mporpora')
                for s0 in (PANEL[0], PANEL[1] - 0.08):
                    b.box(H, *sorted((sx * BOX_X, xo + sx * 0.02)), s0, s0 + 0.08, PANEL[2], PANEL[3], 'mporpora')
    if not burnt:
        for sx in (1, -1):
            b.coin(H, sx * BOX_X, 5.55, 2.05, 0.42, sx)
        b.box(H, -0.02, 0.02, R_LEN, R_LEN + 0.03, BOX_Z0 + 0.25, BOX_Z1 - 0.2, 'mporpora')        # the rear doors' seam
        b.both(H, 0.95, 1.15, R_LEN, R_LEN + 0.04, 0.98, 1.10, 'mtela')                           # the tail lamps
        # the awning: a low gable roof in purple and white stripes across, its edges hanging in scallops
        w = (R_LEN + 0.16) / STRIPES
        for i in range(STRIPES):
            s0, s1 = -0.08 + i * w, -0.08 + (i + 1) * w
            k = 'mviola' if i % 2 == 0 else 'mtela'
            b.solid(H, [(x, s, z) for s in (s0, s1) for x, z in ((EAVE_X, EAVE_Z), (-EAVE_X, EAVE_Z), (0.0, RIDGE_Z),
                                                                  (EAVE_X, EAVE_Z - 0.06), (-EAVE_X, EAVE_Z - 0.06),
                                                                  (0.0, RIDGE_Z - 0.06))], k)
            for sx in (1, -1):
                if shop and s1 > PANEL[0] and s0 < PANEL[1]:     # the edge let down over the counter as a canopy
                    xo = sx * (BOX_X + PANEL[3] - PANEL[2] + 0.15)
                    b.solid(H, [(x, s, z) for s in (s0, s1) for x, z in ((sx * EAVE_X, EAVE_Z), (sx * EAVE_X, EAVE_Z - 0.06),
                                                                          (xo, 2.62), (xo, 2.56))], k)
                    b.solid(H, [(xo, s0, 2.56), (xo, s1, 2.56), (xo + sx * 0.03, s0, 2.56), (xo + sx * 0.03, s1, 2.56),
                                (xo, s0, 2.36), (xo, s1, 2.36), (xo, (s0 + s1) / 2, 2.24), (xo + sx * 0.03, (s0 + s1) / 2, 2.24)], k)
                else:
                    xo = sx * EAVE_X
                    b.solid(H, [(xo, s0, EAVE_Z), (xo, s1, EAVE_Z), (xo + sx * 0.03, s0, EAVE_Z), (xo + sx * 0.03, s1, EAVE_Z),
                                (xo, s0, 2.80), (xo, s1, 2.80), (xo, (s0 + s1) / 2, 2.68), (xo + sx * 0.03, (s0 + s1) / 2, 2.68)], k)
        for s0, s1 in ((-0.08, -0.11), (R_LEN + 0.08, R_LEN + 0.11)):                # the gable ends, hanging
            for j in range(4):
                x0, x1 = -EAVE_X + j * EAVE_X / 2, -EAVE_X + (j + 1) * EAVE_X / 2
                zt = lambda x: EAVE_Z + (RIDGE_Z - EAVE_Z) * (1 - abs(x) / EAVE_X)
                b.solid(H, [(x, s, z) for x in (x0, x1) for s in (s0, s1) for z in (zt(x), 2.80)]
                        + [((x0 + x1) / 2, s, 2.68) for s in (s0, s1)], 'mtela' if j % 2 == 0 else 'mviola')
    else:                                    # bare bows over the burnt box, a few rags of the awning on them
        for i in range(5):
            s = 0.3 + i * (R_LEN - 0.6) / 4
            for a, c in (((BOX_X, s, 2.2), (BOX_X, s, 3.05)), ((-BOX_X, s, 2.2), (-BOX_X, s, 3.05)),
                         ((BOX_X, s, 3.05), (0.0, s, 3.42)), ((-BOX_X, s, 3.05), (0.0, s, 3.42))):
                b.beam(H, a, c, L1 * 0.8, 'bare')
        for s0, x0, x1, z1 in ((1.0, 0.2, 1.3, 2.55), (2.6, -1.3, -0.4, 2.75), (4.3, 0.3, 1.2, 2.65)):
            b.solid(H, [(x, s, z) for x in (x0, x1) for s in (s0, s0 + 0.04) for z in (3.40 - abs(x) * 0.27, z1)]
                    + [((x0 + x1) / 2, s0, z1 - 0.25), ((x0 + x1) / 2, s0 + 0.04, z1 - 0.25)], 'mtela')
        for sx in (1, -1):
            b.box(H, *sorted((sx * BOX_X, sx * (BOX_X + 0.02))), 5.10, 5.70, 1.70, 2.15, 'mtela')       # the scorched coin
        b.box(H, -0.80, 0.10, 2.0, 2.6, BOX_Z0 + 0.12, 1.75, 'wood')
    # the drawbar: two arms from the front axle to the eye, its own piece
    for sx in (1, -1):
        b.beam('TIMONE', (sx * 0.50, R_AXLES[0][1], 0.80), (sx * 0.08, -0.78, HITCH[1]), 0.14, 'gunmetal')
    b.cyl('TIMONE', 0.0, -0.80, HITCH[1], 0.13, 0.08, 'steel', axis='Z', sides=8)

    hull = b.empty('HULL', Vector((0, 0, 0)), None)
    hull['budget'] = 1500
    hull['collision'] = {'radius': 3.4}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': [
        {'x': R_TYRE_X, 'y': R_TYRE_R, 'z': -b.Y(s), 'r': R_TYRE_R, 'w': R_TYRE_W} for _, s in R_AXLES]})
    out = [hull]
    rz = R_TYRE_R * 0.66 if burnt else R_TYRE_R
    for tag, s in R_AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = b.join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), b.P(sx * R_TYRE_X, s, rz), hull)
            t['steer'] = 0; t['r'] = rz
            out.append(t)
    out.append(b.join('TIMONE', 'TIMONE', b.P(0, R_AXLES[0][1], 0.80 - b.drop), hull))
    out.append(b.join('HULL', 'HULL_body', Vector((0, 0, 0)), hull))
    b.export(out, 1500)


EXPORT = '--' in sys.argv and 'export' in sys.argv[sys.argv.index('--') + 1:]
if __name__ == '__main__':
    motrice(False)
    motrice(True)
    for st in ('marcia', 'negozio', 'distrutto'):
        rimorchio(st)
