"""The Horde's armoured truck, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_camion/orda_camion-c01.png (catalogo.toml orda_camion, step m102): a rusted three-axle
cargo truck, red and yellow over grey, its bed walled up with steel plates, two exhaust stacks behind the cab, a
spiked plough in front.

Measured on the sheet's side and top views against its 0-7 m bar (7.05 m with the plough, 2.5 m over the tyres). The
origin is on the ground at the middle of the length (3.5 m from the rear). The sheet draws no gun, but the game's
truck fires one (data/base/units.toml unit.truck, weapon horde_r_mount): a machine gun with a yellow shield on a
ring over the cab's roof, its trunnions high enough (3.2 m) that the barrel clears the stacks at every heading and
elevation. The bed is open on top: the six men it carries (truck_men) ride there.

Out: assets/models/orda_camion.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (extras:
budget, collision, running), TYRE.L/R.01 (front), .02 and .03 (the rear pair), TURRET (the ring and pedestal) with
GUN on the trunnions, FX.muzzle, FX.exhaust. Frame: Blender's, front -Y, x the truck's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_camion.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'orda_camion.glb')
R0 = 3.5
TYRE_R, TYRE_W, TYRE_X = 0.50, 0.38, 1.05
AXLES = (('01', 5.63), ('02', 2.25), ('03', 1.08))
TRAVEL = 0.10
CAB = 0.82                       # the cab's and hood's half width, clear of the tyres' inner faces (0.86)
OUTER = 1.10                     # the fenders' and the bed's outer half width
ARCH_TOP = TYRE_R * 2 + TRAVEL + 0.025         # a fender's underside over its tyre
BED = 1.20                       # the bed's underside, over the rear tyres at full travel
FLOOR = 1.30                     # the bed floor's top
WALL = 2.62                      # the plate walls' top
ROOF = 2.65
MOUNT_R, TRUNNION = 4.50, 3.20
STACK_X, STACK_R, STACK_TOP = 0.95, 3.87, 2.95


def Y(r):
    return -(r - R0)


def P(x, r, h):
    return Vector((x, Y(r), h))


m = Model('ORDA_CAMION')


def both(name, x0, x1, r0, r1, z0, z1, key):
    """A box on both sides, from x0 to x1 out of the middle."""
    for s in (1, -1):
        m.box('%s.%d' % (name, s), *sorted((s * x0, s * x1)), Y(r1), Y(r0), z0, z1, key)


# ---- tyres --------------------------------------------------------------------------------------------------------
for tag, r in AXLES:
    for sd, sx in (('L', 1), ('R', -1)):
        c = (sx * TYRE_X, Y(r), TYRE_R)
        m.cyl('TYRE_%s%s_rubber' % (sd, tag), c, TYRE_R, TYRE_W, 'rubber', axis='X', sides=12)
        m.cyl('TYRE_%s%s_hub' % (sd, tag), c, 0.27, TYRE_W + 0.01, 'steel', axis='X', sides=8)

# ---- chassis, fuel tanks, the step under the cab --------------------------------------------------------------------
m.box('HULL_chassis', -0.50, 0.50, Y(6.35), Y(0.10), 0.75, BED, 'gunmetal')
for s in (1, -1):
    m.cyl('HULL_tank.%d' % s, tuple(P(s * 0.66, 3.50, 0.74)), 0.22, 0.86, 'steel', axis='Y', sides=8)
both('HULL_step', 0.50, CAB, 4.05, 4.92, 0.55, 1.00, 'gunmetal')

# ---- the bed: its floor, the low sides, the plate walls in red, yellow and grey --------------------------------------
m.box('HULL_bed', -OUTER, OUTER, Y(3.70), Y(0.00), BED, FLOOR, 'rbrown')
both('HULL_bedside', OUTER - 0.08, OUTER, 0.00, 3.70, FLOOR, 1.96, 'rred2')
m.box('HULL_tailboard', -OUTER, OUTER, Y(0.08), Y(0.00), FLOOR, 1.96, 'rred2')
m.box('HULL_headboard', -OUTER, OUTER, Y(3.70), Y(3.62), FLOOR, WALL, 'plate')
for i, (r0, r1, key) in enumerate(((0.05, 1.00, 'ryel'), (1.00, 1.85, 'rred'), (1.85, 2.70, 'plate'), (2.70, 3.62, 'ryel'))):
    both('HULL_wall%d' % i, OUTER - 0.12, OUTER - 0.05, r0, r1, 1.96, WALL - (0.04 if i % 2 else 0.0), key)
m.box('HULL_tailwall', -1.00, 1.00, Y(0.14), Y(0.08), 1.96, 2.45, 'plate')
both('HULL_stake', OUTER - 0.05, OUTER + 0.02, 3.62, 3.70, 1.96, 2.78, 'steel')

# ---- the cab: body, windscreen, side slats ---------------------------------------------------------------------------
m.solid('HULL_cab', [P(x, r, h) for x, r, h in
                     ((CAB, 3.95, 1.00), (-CAB, 3.95, 1.00), (CAB, 4.98, 1.00), (-CAB, 4.98, 1.00),
                      (CAB, 3.95, ROOF), (-CAB, 3.95, ROOF), (CAB, 4.80, ROOF), (-CAB, 4.80, ROOF))], 'rred')
m.solid('HULL_screen', [P(x, r, h) for x, r, h in
                        ((0.70, 4.81, 2.55), (-0.70, 4.81, 2.55), (0.70, 4.96, 2.00), (-0.70, 4.96, 2.00),
                         (0.70, 4.84, 2.55), (-0.70, 4.84, 2.55), (0.70, 4.99, 2.00), (-0.70, 4.99, 2.00))], 'plate')
both('HULL_slats', CAB, CAB + 0.02, 4.15, 4.62, 1.95, 2.45, 'gunmetal')
both('HULL_filter', CAB, CAB + 0.20, 4.82, 4.98, 1.40, 1.95, 'steel')

# ---- the hood and the fenders over the front tyres -----------------------------------------------------------------
FW = (5.63 - TYRE_R - 0.03, 5.63 + TYRE_R + 0.03)
m.solid('HULL_hood', [P(x, r, h) for x in (CAB, -CAB) for r, h in ((4.98, 1.00), (4.98, 1.93), (6.41, 1.00), (6.41, 1.84))], 'rred2')
both('HULL_fender_a', CAB, OUTER, 4.98, FW[0], 0.95, 1.45, 'rred')
both('HULL_fender', CAB, OUTER, FW[0], FW[1], ARCH_TOP, 1.45, 'rred')
both('HULL_fender_b', CAB, OUTER, FW[1], 6.38, 0.95, 1.45, 'ryel')
m.box('HULL_grille', -0.62, 0.62, Y(6.45), Y(6.41), 1.05, 1.78, 'gunmetal')
both('HULL_lamp', 0.66, 0.80, 6.41, 6.46, 1.20, 1.36, 'bare')

# ---- stacks, bumpers, the plough and its spikes ---------------------------------------------------------------------
for s in (1, -1):
    m.cyl('HULL_stack.%d' % s, tuple(P(s * STACK_X, STACK_R, (1.10 + STACK_TOP) / 2)), 0.07, STACK_TOP - 1.10, 'gunmetal', sides=8)
    m.cyl('HULL_shield.%d' % s, tuple(P(s * STACK_X, STACK_R, 1.85)), 0.11, 0.95, 'steel', sides=8)
m.box('HULL_bumper', -OUTER, OUTER, Y(6.56), Y(6.40), 0.75, 1.00, 'steel')
m.solid('HULL_plough', [P(x, r, h) for x in (1.17, -1.17) for r, h in ((6.56, 1.30), (6.64, 1.30), (6.98, 0.40), (7.06, 0.40))], 'steel')
for i, (x, h) in enumerate(((0.75, 0.80), (0.25, 0.80), (-0.25, 0.80), (-0.75, 0.80), (1.05, 1.05), (-1.05, 1.05))):
    rr = 6.98 - (h - 0.40) / 0.90 * 0.42 + 0.06
    m.solid('HULL_spike.%d' % i, [tuple(P(x + dx, rr, h + dz)) for dx in (-0.06, 0.06) for dz in (-0.06, 0.06)]
            + [tuple(P(x, rr + 0.38, h))], 'bare')
m.box('HULL_rearbumper', -1.00, 1.00, Y(0.00), Y(-0.08), 0.85, 1.05, 'steel')
both('HULL_taillight', 0.70, 0.90, -0.10, -0.08, 1.08, 1.18, 'rred')

# ---- the gun: TURRET (ring, pedestal), GUN (receiver, barrel, brake, shield, ammo can) ------------------------------
m.cyl('TURRET_ring', tuple(P(0, MOUNT_R, ROOF + 0.055)), 0.34, 0.06, 'gunmetal', sides=10)
m.box('TURRET_pedestal', -0.10, 0.10, Y(MOUNT_R + 0.10), Y(MOUNT_R - 0.10), ROOF + 0.08, TRUNNION - 0.25, 'gunmetal')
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
    hull['budget'] = 2000
    hull['collision'] = {'radius': 3.6}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': [{'x': TYRE_X, 'y': TYRE_R, 'z': r - R0, 'r': TYRE_R, 'w': TYRE_W}
                                                              for _, r in AXLES]})
    out = [hull]
    for tag, r in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), Vector((sx * TYRE_X, Y(r), TYRE_R)), hull)
            t['steer'] = 0; t['r'] = TYRE_R
            out.append(t)
    turret = empty('TURRET', P(0, MOUNT_R, ROOF), hull)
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
    out.append(empty('FX.exhaust', P(STACK_X, STACK_R, STACK_TOP), hull))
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
    print('CAMION', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
