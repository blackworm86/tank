"""The Horde's buggy, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_buggy/orda_buggy-c01.png (catalogo.toml orda_buggy, step m100): an open dune buggy, a red tub
with a red and yellow hood, a thick pipe roll cage, the engine bare at the back with two exhaust pipes, two brown
seats, four big tyres on bare arms, a spiked bumper, a heavy machine gun on a post on the cage's top.

Measured on the sheet's side, top and front views, scaled from its 4.18 m to the catalogue's 3.8 m (x 0.909). The
origin is on the ground at the middle of the length (1.9 m from the rear). The machine gun turns on a post standing on
the cage's cross bar, its floor 2.5 cm over the bar (rule M3), and elevates on its yoke; its receiver is short behind
the trunnions so that it clears the cage at every elevation (check_moto.py).

Out: assets/models/orda_buggy.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (an empty, its
extras: budget, collision, running), the pieces under it, TYRE.L.01/R.01 (front), TYRE.L.02/R.02 (rear) round their
axles, TURRET on the post with GUN on the pintle and FX.muzzle at the barrel's mouth, FX.exhaust at the pipes.
Frame: Blender's, front -Y, x the buggy's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_buggy.py -- export"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'orda_buggy.glb')
R0 = 1.9                         # the origin's distance from the rear end, metres
TYRE_R, TYRE_W, TYRE_X = 0.40, 0.36, 0.85
FRONT_R, REAR_R = 2.99, 0.62     # the axles' distance from the rear end
TRAVEL = 0.10                    # the springs' travel the motion check moves the tyres by
MOUNT_R, BAR_TOP = 1.74, 1.57    # the gun's post: its place along the buggy, the cross bar's top under it
FLOOR = BAR_TOP + 0.025          # the turret's floor (rule M3)
TRUNNION = 1.85                  # the gun's elevation axis: high enough for the receiver to clear the post
CAGE_T = 0.10                    # the roll cage's tubes, thick enough to read (rule L1)


def Y(r):
    return -(r - R0)


def P(x, r, h):
    return Vector((x, Y(r), h))


m = Model('ORDA_BUGGY')


def tube(name, a, b, key='steel', t=CAGE_T):
    """A square tube `t` thick from `a` to `b` (points as P())."""
    d = (b - a); n = d.normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    pts = [p + (su * u + sv * v) * t / 2 for p in (a, b) for su in (-1, 1) for sv in (-1, 1)]
    return m.solid(name, [tuple(p) for p in pts], key)


# ---- the tyres: dark rubber round a grey hub -----------------------------------------------------------------------
for tag, r in (('01', FRONT_R), ('02', REAR_R)):
    for side, sx in (('L', 1), ('R', -1)):
        c = (sx * TYRE_X, Y(r), TYRE_R)
        m.cyl('TYRE_%s%s_rubber' % (side, tag), c, TYRE_R, TYRE_W, 'rubber', axis='X', sides=12)
        m.cyl('TYRE_%s%s_hub' % (side, tag), c, 0.22, TYRE_W + 0.01, 'steel', axis='X', sides=8)
        # the bare suspension arm from the tub to the hub, clear of the tyre's inner face
        m.box('HULL_arm%s.%s' % (tag, side), *sorted((sx * 0.45, sx * 0.62)), Y(r + 0.12), Y(r - 0.12), 0.36, 0.46, 'steel')

# ---- the tub, the hood, the seats ------------------------------------------------------------------------------------
m.box('HULL_tub', -0.55, 0.55, Y(3.05), Y(1.25), 0.42, 0.80, 'rred')
m.solid('HULL_hood', [P(x, r, h) for x in (0.55, -0.55) for r, h in ((2.35, 0.80), (2.35, 1.00), (2.75, 0.80), (2.75, 0.98))]
        + [P(x, 2.75, h) for x in (0.53, -0.53) for h in (0.80, 0.98)], 'rred2')
m.solid('HULL_nose', [P(x, 2.75, h) for x in (0.53, -0.53) for h in (0.80, 0.98)]
        + [P(x, 3.05, h) for x in (0.50, -0.50) for h in (0.80, 0.94)], 'ryel')
for s in (1, -1):
    m.box('HULL_side.%d' % s, *sorted((s * 0.47, s * 0.55)), Y(1.75), Y(1.25), 0.80, 1.00, 'ryel')
    m.box('HULL_seat.%d' % s, *sorted((s * 0.08, s * 0.44)), Y(1.95), Y(1.55), 0.80, 0.88, 'rbrown')
    m.slab('HULL_back.%d' % s, P(s * 0.26, 1.52, 1.00), (0.34, 0.08, 0.40), 'rbrown', rx=-12)

# ---- the engine at the back, its air box, the two exhaust pipes --------------------------------------------------------
m.box('HULL_engine', -0.38, 0.38, Y(1.10), Y(0.25), 0.50, 1.05, 'steel')
m.box('HULL_airbox', -0.16, 0.16, Y(1.05), Y(0.62), 1.05, 1.20, 'plate')
for s in (1, -1):
    tube('HULL_exhaust.%d' % s, P(s * 0.25, 0.45, 0.95), P(s * 0.25, -0.05, 1.10), 'plate', 0.12)

# ---- the roll cage --------------------------------------------------------------------------------------------------
for s in (1, -1):
    tube('HULL_rail.%d' % s, P(s * 0.47, 1.05, 1.50), P(s * 0.47, 1.92, 1.50))
    tube('HULL_pillar.%d' % s, P(s * 0.47, 1.92, 1.50), P(s * 0.52, 2.42, 0.98))
    tube('HULL_hoop.%d' % s, P(s * 0.47, 1.05, 1.50), P(s * 0.52, 1.25, 0.80))
    tube('HULL_stay.%d' % s, P(s * 0.47, 1.05, 1.50), P(s * 0.45, 0.05, 0.95))
    tube('HULL_loop.%d' % s, P(s * 0.45, 0.05, 0.95), P(s * 0.45, 0.05, 0.55))
    m.box('HULL_nerf.%d' % s, *sorted((s * 0.60, s * 0.70)), Y(2.15), Y(1.15), 0.60, 0.70, 'steel')
for name, r in (('front', 1.92), ('rear', 1.05)):
    tube('HULL_cross_' + name, P(0.52, r, 1.50), P(-0.52, r, 1.50))
tube('HULL_cross_mount', P(0.52, MOUNT_R, BAR_TOP - CAGE_T / 2), P(-0.52, MOUNT_R, BAR_TOP - CAGE_T / 2))
tube('HULL_cross_back', P(0.50, 0.05, 0.75), P(-0.50, 0.05, 0.75))

# ---- the spiked bumper ----------------------------------------------------------------------------------------------
m.box('HULL_bumper', -0.85, 0.85, Y(3.58), Y(3.45), 0.40, 0.56, 'steel')
for i, x in enumerate((-0.45, -0.15, 0.15, 0.45)):
    m.solid('HULL_spike.%d' % i, [tuple(P(x + dx, 3.58, 0.48 + dz)) for dx in (-0.05, 0.05) for dz in (-0.05, 0.05)]
            + [tuple(P(x, 3.84, 0.48))], 'bare')

# ---- the machine gun: TURRET (the post and its yoke), GUN (receiver, barrel, ammo can) ---------------------------------
m.cyl('TURRET_base', tuple(P(0, MOUNT_R, FLOOR + 0.015)), 0.10, 0.03, 'gunmetal', sides=8)
# a plain pintle: the gun's receiver clears the post's top by 2 cm or more at every elevation (no yoke: its arms met the receiver)
m.box('TURRET_post', -0.06, 0.06, Y(MOUNT_R + 0.06), Y(MOUNT_R - 0.06), FLOOR + 0.03, TRUNNION - 0.20, 'gunmetal')
m.box('GUN_receiver', -0.11, 0.11, Y(MOUNT_R + 0.35), Y(MOUNT_R - 0.15), TRUNNION - 0.11, TRUNNION + 0.11, 'gunmetal')
m.cyl('GUN_barrel', tuple(P(0, MOUNT_R + 0.70, TRUNNION)), 0.05, 0.70, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_brake', tuple(P(0, MOUNT_R + 1.00, TRUNNION)), 0.07, 0.10, 'gunmetal', axis='Y', sides=8)
m.box('GUN_ammo', 0.11, 0.25, Y(MOUNT_R + 0.20), Y(MOUNT_R - 0.05), TRUNNION - 0.08, TRUNNION + 0.08, 'rbrown')


# ---- the contract ---------------------------------------------------------------------------------------------------
def deselect():
    for o in bpy.context.view_layer.objects:
        o.select_set(False)


def join(prefix, name, pivot, parent):
    """The pieces whose names start with `prefix` joined into one object `name` round `pivot`, under `parent`."""
    parts = [o for o in m.c.objects if o.name.startswith(prefix)]
    deselect()
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    o = bpy.context.active_object
    o.data.transform(Matrix.Translation(-pivot)); o.location = pivot
    o.name = o.data.name = name
    if parent is not None:
        o.parent = parent; o.matrix_parent_inverse = parent.matrix_world.inverted()
    return o


def empty(name, at, parent):
    e = bpy.data.objects.new(name, None); m.c.objects.link(e)
    e.location = at
    if parent is not None:
        e.parent = parent; e.matrix_parent_inverse = parent.matrix_world.inverted()
    return e


def contract():
    hull = empty('HULL', Vector((0, 0, 0)), None)
    tyres = [{'x': TYRE_X, 'y': TYRE_R, 'z': FRONT_R - R0, 'r': TYRE_R, 'w': TYRE_W},
             {'x': TYRE_X, 'y': TYRE_R, 'z': REAR_R - R0, 'r': TYRE_R, 'w': TYRE_W}]
    hull['budget'] = 1500
    hull['collision'] = {'radius': 2.2}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for tag, r in (('01', FRONT_R), ('02', REAR_R)):
        for side, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (side, tag), 'TYRE.%s.%s' % (side, tag), Vector((sx * TYRE_X, Y(r), TYRE_R)), hull)
            t['steer'] = 0; t['r'] = TYRE_R
            out.append(t)
    bpy.context.view_layer.update()
    turret = empty('TURRET', P(0, MOUNT_R, FLOOR), hull)
    bpy.context.view_layer.update()
    gun = empty('GUN', P(0, MOUNT_R, TRUNNION), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    for o in list(m.c.objects):
        if o.type != 'MESH':
            continue
        owner = turret if o.name.startswith('TURRET_') else gun if o.name.startswith('GUN_') else hull if o.name.startswith('HULL_') else None
        if owner is not None:
            o.parent = owner; o.matrix_parent_inverse = owner.matrix_world.inverted()
            out.append(o)
    out.append(empty('FX.muzzle', P(0, MOUNT_R + 1.05, TRUNNION), gun))
    out.append(empty('FX.exhaust', P(0.25, -0.05, 1.10), hull))
    return out


def main():
    objs = contract()
    bpy.context.view_layer.update()
    deselect()
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
    meshes = [o for o in objs if o.type == 'MESH']
    print('BUGGY', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
