"""Our jeep, by hand (2026-12-21), on the director's construction sheet
references/concepts/alleato_jeep/alleato_jeep-c01.png (catalogo.toml alleato_jeep, step m106): an open 4x4, a flat
hood with the windscreen folded down on it, round wings over big tyres, two front seats, a heavy machine gun on a post
behind them, side benches in the open back, the spare wheel on the tail.

Measured on the sheet's side and top views (its bar gives 4.24 m) and scaled to the catalogue's 3.6 m (x 0.849): the
tyres come out at 0.36 m on a 2.2 m wheelbase and the post 0.7 m behind the middle, as the old model had them
(unit_jeep.glb), so the riders' seats and floor stay where config/game.toml [infantry.ride] puts them (floor 0.53 m,
front seats at the middle, back seats 1.15 m behind it). The origin is on the ground at the middle of the length. The
sheet's camouflage and fine detail are left out (rules L3, L8): olive with a few big patches of darker olive and rust.

Out: assets/models/alleato_jeep.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (an empty, its
extras: budget, collision, running), the pieces under it, TYRE.L.01/R.01 (front, steering), TYRE.L.02/R.02 (rear)
round their axles, TURRET on the post with GUN on the pintle and FX.muzzle at the barrel's mouth, FX.exhaust.
Frame: Blender's, front -Y, x the jeep's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_jeep.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, patches, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'alleato_jeep.glb')
LEN = 3.6                        # the catalogue's length, metres
TYRE_R, TYRE_W, TYRE_X = 0.36, 0.28, 0.72
FRONT_D, REAR_D = 0.58, 2.78     # the axles' distance from the front end
TRAVEL = 0.10                    # the springs' travel the motion check moves the tyres by
FLOOR_H = 0.53                   # the tub's floor (config/game.toml [infantry.ride.floor_m] jeep)
TUB_TOP = 1.02                   # the open back's sides
HOOD_TOP = 1.07
MOUNT_D = 2.50                   # the gun's post, from the front
FLOOR = FLOOR_H + 0.025          # the turret's floor, over the tub's floor (rule M3)
TRUNNION = 1.68                  # the gun's elevation axis
POST = 0.16                      # the post, thick enough to read (rule L1)


def Y(d):
    """Blender's y of a point `d` metres behind the front end."""
    return d - LEN / 2


def P(x, d, h):
    return Vector((x, Y(d), h))


m = Model('ALLEATO_JEEP')

# ---- the tyres: dark rubber round an olive hub ------------------------------------------------------------------------
for tag, d in (('01', FRONT_D), ('02', REAR_D)):
    for side, sx in (('L', 1), ('R', -1)):
        c = (sx * TYRE_X, Y(d), TYRE_R)
        m.cyl('TYRE_%s%s_rubber' % (side, tag), c, TYRE_R, TYRE_W, 'rubber', axis='X', sides=12)
        m.cyl('TYRE_%s%s_hub' % (side, tag), c, 0.21, TYRE_W + 0.01, 'wheel', axis='X', sides=8)

# ---- the chassis, the bumpers ------------------------------------------------------------------------------------------
m.box('HULL_chassis', -0.34, 0.34, Y(0.10), Y(3.40), 0.36, 0.48, 'paint2')
m.box('HULL_bumper_front', -0.80, 0.80, Y(0.0), Y(0.13), 0.34, 0.52, 'paint2')
m.box('HULL_bumper_rear', -0.74, 0.74, Y(3.30), Y(3.42), 0.36, 0.50, 'paint2')

# ---- the bonnet: the engine's block narrow between the front tyres (they steer 35 degrees), the bonnet's top as wide
# as the body over them, a little higher at the windscreen; the grille on the block's face ---------------------------------
m.box('HULL_engine', -0.36, 0.36, Y(0.17), Y(1.36), 0.48, 0.92, 'paint2')
m.solid('HULL_bonnet', [P(x, d, h) for x in (0.60, -0.60) for d, h in ((0.17, 0.92), (0.17, 1.02), (1.36, 0.92), (1.36, HOOD_TOP))], 'paint')
m.box('HULL_grille', -0.34, 0.34, Y(0.13), Y(0.18), 0.52, 0.90, 'gunmetal')
for s in (1, -1):
    m.cyl('HULL_lamp.%d' % s, tuple(P(s * 0.50, 0.15, 0.86)), 0.09, 0.06, 'plate', axis='Y', sides=8)

# ---- the wings: plates over the tyres, high enough for the springs' 15 cm, their ends sloping down ------------------------
WING = ((0.0, 0.80), (0.24, 0.97), (0.86, 0.97), (1.06, 0.80))     # (from the axle's front reach, top height)


def wing(name, d0, x0, x1):
    """A wing as three plates, its front slope, its flat top and its back slope: an arch is not convex, so one hull of
    its points would fill it down to its ends."""
    top = [(d0 + a, h) for a, h in WING]
    for k, (u, v) in enumerate(zip(top, top[1:])):
        m.solid('%s.%d' % (name, k), [P(x, d, h - dz) for x in (x0, x1) for d, h in (u, v) for dz in (0.0, 0.06)], 'paint')


for sx in (1, -1):
    wing('HULL_wing_front.%d' % sx, 0.10, sx * 0.56, sx * 0.90)
    wing('HULL_wing_rear.%d' % sx, 2.26, sx * 0.54, sx * 0.90)

# ---- the windscreen, folded down on the bonnet ----------------------------------------------------------------------------
m.box('HULL_screen_frame', -0.60, 0.60, Y(0.80), Y(1.38), HOOD_TOP - 0.01, HOOD_TOP + 0.05, 'paint2')
m.box('HULL_screen_glass', -0.50, 0.50, Y(0.86), Y(1.32), HOOD_TOP + 0.05, HOOD_TOP + 0.06, 'glass')

# ---- the open tub: its floor, the low sides of the cab, the back's sides and tail ------------------------------------------
m.box('HULL_floor', -0.54, 0.54, Y(1.36), Y(3.36), 0.44, FLOOR_H, 'paint2')
for s in (1, -1):
    # the cab's low sides as wide as the body, between the wheels; the back's sides inside the rear tyres
    m.box('HULL_cab_side.%d' % s, *sorted((s * 0.62, s * 0.74)), Y(1.36), Y(2.30), 0.44, 0.66, 'paint')
    m.box('HULL_tub_side.%d' % s, *sorted((s * 0.46, s * 0.54)), Y(2.30), Y(3.36), 0.44, TUB_TOP, 'paint')
m.box('HULL_tail', -0.74, 0.74, Y(3.24), Y(3.36), 0.44, TUB_TOP, 'paint')
m.box('HULL_dash', -0.62, 0.62, Y(1.36), Y(1.46), FLOOR_H, 0.98, 'paint2')

# ---- the seats: two in front, a bench down each side of the back ------------------------------------------------------------
for s in (1, -1):
    m.box('HULL_seat.%d' % s, *sorted((s * 0.12, s * 0.52)), Y(1.66), Y(2.06), FLOOR_H, 0.76, 'canvas')
    m.slab('HULL_backrest.%d' % s, P(s * 0.32, 2.10, 0.98), (0.38, 0.10, 0.44), 'canvas', rx=10)
    m.box('HULL_bench.%d' % s, *sorted((s * 0.24, s * 0.46)), Y(2.40), Y(3.20), FLOOR_H, 0.74, 'canvas')

# ---- the spare wheel on the tail ----------------------------------------------------------------------------------------
m.cyl('HULL_spare', tuple(P(0, 3.47, 0.82)), 0.33, 0.20, 'rubber', axis='Y', sides=12)
m.cyl('HULL_spare_hub', tuple(P(0, 3.47, 0.82)), 0.19, 0.21, 'wheel', axis='Y', sides=8)

# ---- the machine gun: TURRET (its foot and post), GUN (receiver, barrel, flash hider, ammo box) ------------------------------
m.cyl('TURRET_base', tuple(P(0, MOUNT_D, FLOOR + 0.02)), 0.14, 0.04, 'gunmetal', sides=8)
m.box('TURRET_post', -POST / 2, POST / 2, Y(MOUNT_D - POST / 2), Y(MOUNT_D + POST / 2), FLOOR + 0.04, TRUNNION - 0.24, 'gunmetal')
m.box('GUN_receiver', -0.11, 0.11, Y(MOUNT_D - 0.30), Y(MOUNT_D + 0.25), TRUNNION - 0.11, TRUNNION + 0.11, 'gunmetal')
m.cyl('GUN_barrel', tuple(P(0, MOUNT_D - 0.72, TRUNNION + 0.02)), 0.07, 0.84, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_hider', tuple(P(0, MOUNT_D - 1.18, TRUNNION + 0.02)), 0.09, 0.10, 'gunmetal', axis='Y', sides=8)
m.box('GUN_ammo', 0.11, 0.27, Y(MOUNT_D - 0.10), Y(MOUNT_D + 0.12), TRUNNION - 0.12, TRUNNION + 0.06, 'paint2')

# ---- the patches: darker olive and rust, big enough to read (rule L3) ----------------------------------------------------------
paint = [o for o in m.c.objects if o.name.startswith('HULL_') and o.data.materials[0].name == 'VC.paint']
m.camo(paint, patches(23, 18, (-0.9, Y(0.1), 0.4), (0.9, Y(3.4), 1.1), ['paint2', 'paint2', 'rust'], r=(0.25, 0.42)))


# ---- the contract -------------------------------------------------------------------------------------------------------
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
    tyres = [{'x': TYRE_X, 'y': TYRE_R, 'z': LEN / 2 - FRONT_D, 'r': TYRE_R, 'w': TYRE_W, 'steer': True},
             {'x': TYRE_X, 'y': TYRE_R, 'z': LEN / 2 - REAR_D, 'r': TYRE_R, 'w': TYRE_W}]
    hull['budget'] = 1500
    hull['collision'] = {'radius': 1.9}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for tag, d in (('01', FRONT_D), ('02', REAR_D)):
        for side, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (side, tag), 'TYRE.%s.%s' % (side, tag), Vector((sx * TYRE_X, Y(d), TYRE_R)), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = TYRE_R
            out.append(t)
    bpy.context.view_layer.update()
    turret = empty('TURRET', P(0, MOUNT_D, FLOOR), hull)
    bpy.context.view_layer.update()
    gun = empty('GUN', P(0, MOUNT_D, TRUNNION), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    for o in list(m.c.objects):
        if o.type != 'MESH':
            continue
        owner = turret if o.name.startswith('TURRET_') else gun if o.name.startswith('GUN_') else hull if o.name.startswith('HULL_') else None
        if owner is not None:
            o.parent = owner; o.matrix_parent_inverse = owner.matrix_world.inverted()
            out.append(o)
    out.append(empty('FX.muzzle', P(0, MOUNT_D - 1.24, TRUNNION + 0.02), gun))
    out.append(empty('FX.exhaust', P(-0.55, 3.40, 0.42), hull))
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
    print('JEEP', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
