"""The Horde's technical, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_tecnica/orda_tecnica-c01.png (catalogo.toml orda_tecnica, step m101): a rusted pickup
turned gun truck, red with yellow, steel plates with slits over the windows, a roll bar behind the cab, a bull bar
with spikes, a heavy machine gun with a yellow shield on a pedestal in the bed.

Measured on the sheet's side, top and front views at the sheet's own scale (5.2 m, as the catalogue). The origin is on
the ground at the middle of the length (2.6 m from the rear). The sheet draws the gun facing back; here it faces
forward, as every turret at rest. Its trunnions stand higher than drawn (2.35 m), so the barrel clears the cab's roof
at every heading and elevation; the shield rides on the gun (GUN), clear of the pedestal (TURRET). The wheel wells are
open: the body's outer side steps up over each tyre.

Out: assets/models/orda_tecnica.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (extras:
budget, collision, running), TYRE.L/R.01 (front) and .02 (rear), TURRET (the turntable and pedestal) with GUN on the
trunnions, FX.muzzle, FX.exhaust. Frame: Blender's, front -Y, x the truck's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_tecnica.py -- export"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'orda_tecnica.glb')
R0 = 2.6
TYRE_R, TYRE_W, TYRE_X = 0.47, 0.38, 0.96
FRONT_R, REAR_R = 3.99, 1.04
TRAVEL = 0.05
IN = 0.74                        # the body's inner half width, clear of the tyres' inner faces
OUTER = 0.88                     # the body's outer half width
ARCH_TOP = TYRE_R * 2 + TRAVEL + 0.025         # the outer side's underside over a tyre
MOUNT_R, BED = 1.30, 1.04        # the gun's turntable along the truck, the bed floor's top (over the tyres)
FLOOR = BED + 0.025
TRUNNION = 2.35


def Y(r):
    return -(r - R0)


def P(x, r, h):
    return Vector((x, Y(r), h))


m = Model('ORDA_TECNICA')


def tube(name, a, b, key='steel', t=0.10):
    d = (b - a); n = d.normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    return m.solid(name, [tuple(p + (su * u + sv * v) * t / 2) for p in (a, b) for su in (-1, 1) for sv in (-1, 1)], key)


def side(name, r0, r1, z0, z1, key):
    """The body's outer strip on both sides, between IN and OUTER."""
    for s in (1, -1):
        m.box('%s.%d' % (name, s), *sorted((s * IN, s * OUTER)), Y(r1), Y(r0), z0, z1, key)


# ---- tyres --------------------------------------------------------------------------------------------------------
for tag, r in (('01', FRONT_R), ('02', REAR_R)):
    for sd, sx in (('L', 1), ('R', -1)):
        c = (sx * TYRE_X, Y(r), TYRE_R)
        m.cyl('TYRE_%s%s_rubber' % (sd, tag), c, TYRE_R, TYRE_W, 'rubber', axis='X', sides=12)
        m.cyl('TYRE_%s%s_hub' % (sd, tag), c, 0.25, TYRE_W + 0.01, 'steel', axis='X', sides=8)

# ---- the body between the tyres: chassis, bed, cab and hood's lower part ------------------------------------------------
m.box('HULL_chassis', -0.55, 0.55, Y(4.80), Y(0.0), 0.45, 0.55, 'gunmetal')
m.box('HULL_bedlow', -IN, IN, Y(2.08), Y(0.06), 0.55, BED - 0.02, 'rred')
m.box('HULL_bedfloor', -0.80, 0.80, Y(2.00), Y(0.14), BED - 0.02, BED, 'rbrown')
m.box('HULL_front', -IN, IN, Y(4.63), Y(2.10), 0.55, 1.40, 'rred')
# the outer strips, stepped up over the wheel wells
RW, FW = (REAR_R - TYRE_R - 0.03, REAR_R + TYRE_R + 0.03), (FRONT_R - TYRE_R - 0.03, FRONT_R + TYRE_R + 0.03)
side('HULL_bedside_a', 0.06, RW[0], 0.60, BED, 'rred')
side('HULL_bedside_b', RW[1], 2.08, 0.60, BED, 'rred')
side('HULL_cabside_a', 2.10, FW[0], 0.55, 1.40, 'rred')
side('HULL_cabside_b', FW[1], 4.63, 0.55, 1.40, 'rred')
side('HULL_arch_r', RW[0], RW[1], ARCH_TOP, BED, 'rred')
side('HULL_arch_f', FW[0], FW[1], ARCH_TOP, 1.40, 'rred')
# the bed's walls and tailgate
for s in (1, -1):
    m.box('HULL_bedwall.%d' % s, *sorted((s * 0.80, s * OUTER)), Y(2.08), Y(0.06), BED, 1.43, 'rred2')
m.box('HULL_tailgate', -0.80, 0.80, Y(0.14), Y(0.06), BED, 1.43, 'rred2')
m.box('HULL_bedfront', -0.80, 0.80, Y(2.08), Y(2.00), BED, 1.43, 'rred2')

# ---- the cab: its greenhouse with steel plates and slits, the hood ------------------------------------------------------
m.solid('HULL_cab', [P(x, r, h) for x, r, h in
                     ((0.86, 2.12, 1.40), (-0.86, 2.12, 1.40), (0.86, 3.55, 1.40), (-0.86, 3.55, 1.40),
                      (0.76, 2.12, 2.01), (-0.76, 2.12, 2.01), (0.76, 3.15, 2.01), (-0.76, 3.15, 2.01))], 'rred')
for s in (1, -1):
    m.box('HULL_window.%d' % s, *sorted((s * 0.78, s * 0.85)), Y(3.10), Y(2.45), 1.52, 1.88, 'plate')
    m.box('HULL_slit.%d' % s, *sorted((s * 0.84, s * 0.855)), Y(2.95), Y(2.60), 1.68, 1.74, 'gunmetal')
WS = math.degrees(math.atan2(3.55 - 3.15, 2.01 - 1.45))
m.slab('HULL_screen', P(0.0, 3.36, 1.74), (1.30, 0.05, 0.58), 'plate', rx=WS)
m.solid('HULL_hood', [P(x, r, h) for x in (0.86, -0.86) for r, h in ((3.55, 1.40), (3.55, 1.48), (4.10, 1.40), (4.10, 1.47))], 'rred2')
m.solid('HULL_hoodfront', [P(x, r, h) for x, r, h in ((0.86, 4.10, 1.40), (-0.86, 4.10, 1.40), (0.86, 4.10, 1.47), (-0.86, 4.10, 1.47),
                                                       (0.84, 4.63, 1.40), (-0.84, 4.63, 1.40), (0.84, 4.63, 1.43), (-0.84, 4.63, 1.43))], 'ryel')
m.box('HULL_grille', -0.70, 0.70, Y(4.66), Y(4.62), 0.80, 1.36, 'gunmetal')

# ---- the roll bar, the bull bar with its spikes, the rear bumper --------------------------------------------------------
for s in (1, -1):
    tube('HULL_rollbar.%d' % s, P(s * 0.70, 2.02, 1.43), P(s * 0.70, 2.02, 1.95))
    tube('HULL_bullbar.%d' % s, P(s * 0.45, 4.72, 0.60), P(s * 0.45, 4.72, 1.30))
tube('HULL_rollbar_top', P(0.75, 2.02, 1.95), P(-0.75, 2.02, 1.95))
tube('HULL_bullbar_top', P(0.50, 4.72, 1.22), P(-0.50, 4.72, 1.22))
m.box('HULL_bumper', -1.00, 1.00, Y(4.82), Y(4.66), 0.55, 0.80, 'steel')
for i, x in enumerate((-0.75, -0.30, 0.30, 0.75)):
    m.solid('HULL_spike.%d' % i, [tuple(P(x + dx, 4.82, 0.67 + dz)) for dx in (-0.06, 0.06) for dz in (-0.06, 0.06)]
            + [tuple(P(x, 5.15, 0.67))], 'bare')
m.box('HULL_rearbumper', -0.90, 0.90, Y(0.06), Y(-0.04), 0.50, 0.62, 'steel')

# ---- the gun: TURRET (turntable, pedestal), GUN (receiver, barrel, brake, shield, ammo can) -----------------------------
m.cyl('TURRET_table', tuple(P(0, MOUNT_R, FLOOR + 0.02)), 0.30, 0.04, 'gunmetal', sides=10)
m.box('TURRET_pedestal', -0.10, 0.10, Y(MOUNT_R + 0.10), Y(MOUNT_R - 0.10), FLOOR + 0.04, TRUNNION - 0.25, 'gunmetal')
m.box('GUN_receiver', -0.11, 0.11, Y(MOUNT_R + 0.30), Y(MOUNT_R - 0.35), TRUNNION - 0.12, TRUNNION + 0.12, 'gunmetal')
m.cyl('GUN_barrel', tuple(P(0, MOUNT_R + 0.925, TRUNNION)), 0.06, 1.25, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_brake', tuple(P(0, MOUNT_R + 1.50, TRUNNION)), 0.08, 0.10, 'gunmetal', axis='Y', sides=8)
for s in (1, -1):
    m.box('GUN_shield.%d' % s, *sorted((s * 0.14, s * 0.45)), Y(MOUNT_R + 0.25), Y(MOUNT_R + 0.20), TRUNNION - 0.25, TRUNNION + 0.30, 'ryel')
m.box('GUN_ammo', 0.11, 0.25, Y(MOUNT_R + 0.15), Y(MOUNT_R - 0.12), TRUNNION - 0.09, TRUNNION + 0.09, 'rbrown')


# ---- the contract ---------------------------------------------------------------------------------------------------
def deselect():
    for o in bpy.context.view_layer.objects:
        o.select_set(False)


def join(prefix, name, pivot, parent):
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
    o.parent = parent; o.matrix_parent_inverse = parent.matrix_world.inverted()
    return o


def empty(name, at, parent):
    e = bpy.data.objects.new(name, None); m.c.objects.link(e)
    e.location = at
    if parent is not None:
        bpy.context.view_layer.update()
        e.parent = parent; e.matrix_parent_inverse = parent.matrix_world.inverted()
    return e


def contract():
    hull = empty('HULL', Vector((0, 0, 0)), None)
    tyres = [{'x': TYRE_X, 'y': TYRE_R, 'z': FRONT_R - R0, 'r': TYRE_R, 'w': TYRE_W},
             {'x': TYRE_X, 'y': TYRE_R, 'z': REAR_R - R0, 'r': TYRE_R, 'w': TYRE_W}]
    hull['budget'] = 1500
    hull['collision'] = {'radius': 2.8}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for tag, r in (('01', FRONT_R), ('02', REAR_R)):
        for sd, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), Vector((sx * TYRE_X, Y(r), TYRE_R)), hull)
            t['steer'] = 0; t['r'] = TYRE_R
            out.append(t)
    turret = empty('TURRET', P(0, MOUNT_R, FLOOR), hull)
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
    out.append(empty('FX.muzzle', P(0, MOUNT_R + 1.56, TRUNNION), gun))
    out.append(empty('FX.exhaust', P(-0.70, 0.10, 0.50), hull))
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
    print('TECNICA', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
