"""Our half-track, by hand (2026-12-21), on the director's construction sheet
references/concepts/alleato_semicingolato/alleato_semicingolato-c01.png (catalogo.toml alleato_semicingolato, step
m107): big steering tyres under a long sloped bonnet, an armoured cab with a sloped windscreen and a ring mount for a
heavy machine gun on its roof, then an open armoured troop bay over the tracks, benches down its sides.

Measured on the sheet's side and top views against its 0-6 m bar, which gives the catalogue's 6.2 m; the width is
brought from the sheet's 2.47 m to 2.36 m. The bay's floor and the riders' seats stay where config/game.toml
[infantry.ride] puts them (floor 0.78 m, seats 0.62 m off the middle, 0.4 to 1.8 m behind it). The origin is on the
ground at the middle of the length. The sheet's camouflage and fine detail are left out (rules L3, L8).

Out: assets/models/alleato_semicingolato.glb with the vehicle contract (src/presentation/vehicle_model.rs,
transport_view.rs): HULL (an empty, its extras: budget, collision, running), the pieces under it, TYRE.L.01/R.01
(steering), the tracks' WHEEL.L/R.01-04, SPROCKET.L/R and IDLER.L/R under the HULL and TRACK.SHOE at the root (the
game lays the shoes round them), TURRET on the ring with GUN on the cradle and FX.muzzle, FX.exhaust.
Frame: Blender's, front -Y, x the half-track's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_semicingolato.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, patches, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'alleato_semicingolato.glb')
LEN = 6.2                        # the catalogue's length, metres
HALF_W = 1.18                    # over the tracks and the tyres (2.36 m)
TYRE_R, TYRE_W, TYRE_X, TYRE_D = 0.55, 0.36, 1.00, 0.90
TRAVEL = 0.10                    # the springs' travel in the game (the motion check moves them 15 cm)
# the tracks: four road wheels, the toothed sprocket in front, the idler behind, measured on the side view
WHEEL_R, WHEEL_DS, TRACK_X, TRACK_W, THICK, SHOE = 0.26, (3.79, 4.28, 4.77, 5.26), 0.98, 0.40, 0.06, 0.20
SPROCKET = (3.24, 0.64, 0.28)    # from the front, up, radius
IDLER = (5.76, 0.64, 0.25)
FLOOR_H = 0.78                   # the bay's floor (config/game.toml [infantry.ride.floor_m] htrack)
BELLY = 0.50                     # the hull's underside
OVER = 1.13                      # the upper hull's underside, over the tracks
CAB = (1.85, 3.10)               # the cab, from the front
ROOF = 2.35
BAY_TOP = 2.00
RING_D, RING_R = 2.70, 0.40      # the gun's ring on the cab's roof
FLOOR = ROOF + 0.025             # the turret's floor (rule M3)
TRUNNION = 2.84


def Y(d):
    """Blender's y of a point `d` metres behind the front end."""
    return d - LEN / 2


def P(x, d, h):
    return Vector((x, Y(d), h))


def Z(d):
    """The game's z (forward) of a point `d` metres behind the front end."""
    return LEN / 2 - d


m = Model('ALLEATO_SEMICINGOLATO')


def arch(name, d0, x0, x1, profile, key='paint', t=0.07):
    """A wing over a tyre as plates along `profile` ((from d0, top height), front to back), `t` thick: an arch is not
    convex, so one hull of its points would fill it."""
    top = [(d0 + a, h) for a, h in profile]
    for k, (u, v) in enumerate(zip(top, top[1:])):
        m.solid('%s.%d' % (name, k), [P(x, d, h - dz) for x in (x0, x1) for d, h in (u, v) for dz in (0.0, t)], key)


# ---- the steering tyres ----------------------------------------------------------------------------------------------
for side, sx in (('L', 1), ('R', -1)):
    c = (sx * TYRE_X, Y(TYRE_D), TYRE_R)
    m.cyl('TYRE_%s01_rubber' % side, c, TYRE_R, TYRE_W, 'rubber', axis='X', sides=14)
    m.cyl('TYRE_%s01_hub' % side, c, 0.30, TYRE_W + 0.01, 'wheel', axis='X', sides=8)

# ---- the tracks' wheels: road wheels, sprocket, idler (each its own piece, named for the contract below) -----------------
for side, sx in (('L', 1), ('R', -1)):
    for i, d in enumerate(WHEEL_DS):
        m.cyl('WHEELP_%s%02d' % (side, i + 1), (sx * TRACK_X, Y(d), WHEEL_R + THICK), WHEEL_R, TRACK_W * 0.8, 'wheel', axis='X', sides=10)
    for nm, (d, h, r) in (('SPROCKETP', SPROCKET), ('IDLERP', IDLER)):
        m.cyl('%s_%s' % (nm, side), (sx * TRACK_X, Y(d), h), r, TRACK_W * 0.7, 'paint2', axis='X', sides=10)

# ---- the bonnet: the engine narrow between the tyres (they steer 35 degrees), the bonnet wide over them ------------------
m.box('HULL_bumper', -1.10, 1.10, Y(0.0), Y(0.14), 0.62, 0.86, 'paint2')
m.box('HULL_engine', -0.50, 0.50, Y(0.18), Y(CAB[0]), BELLY + 0.05, 1.14, 'paint2')
m.box('HULL_grille', -0.44, 0.44, Y(0.14), Y(0.18), 0.66, 1.10, 'gunmetal')
m.solid('HULL_bonnet', [P(x, d, h) for x in (0.78, -0.78) for d, h in
                        ((0.18, 1.14), (0.43, 1.59), (CAB[0], 1.79), (CAB[0], 1.14))], 'paint')
for s in (1, -1):
    arch('HULL_wing.%d' % s, 0.28, s * 0.80, s * HALF_W, ((0.0, 1.06), (0.24, 1.36), (1.00, 1.36), (1.24, 1.06)))
    m.cyl('HULL_lamp.%d' % s, tuple(P(s * 0.62, 0.30, 1.30)), 0.10, 0.08, 'plate', axis='Y', sides=8)

# ---- the cab: armoured, its windscreen sloped back, the ring on its roof ---------------------------------------------------
m.solid('HULL_cab', [P(x, d, h) for x in (0.95, -0.95) for d, h in
                     ((CAB[0], 1.13), (CAB[0], 1.95), (2.15, ROOF), (CAB[1], ROOF), (CAB[1], 1.13))], 'paint')
m.box('HULL_cab_low', -0.95, 0.95, Y(CAB[0]), Y(2.85), BELLY + 0.08, 1.13, 'paint')
slope = Vector((0.0, -0.8, 0.6))                         # the windscreen's outward normal (Blender's frame)
m.solid('HULL_screen', [P(x, CAB[0] + 0.3 * t, 1.95 + 0.4 * t) + slope * o for x in (0.75, -0.75)
                        for t in (0.15, 0.80) for o in (0.0, 0.02)], 'glass')
for s in (1, -1):
    m.box('HULL_window.%d' % s, *sorted((s * 0.95, s * 0.97)), Y(2.25), Y(2.80), 1.92, 2.18, 'glass')

# ---- the hull between the tracks, the bay: its floor, the shelves over the tracks, its armoured sides and back -----------
m.box('HULL_under_cab', -0.70, 0.70, Y(1.50), Y(CAB[1]), BELLY, 1.13, 'paint2')
m.box('HULL_floor', -0.70, 0.70, Y(CAB[1]), Y(6.17), BELLY, FLOOR_H, 'paint2')
for s in (1, -1):
    m.box('HULL_well.%d' % s, *sorted((s * 0.62, s * 0.70)), Y(CAB[1]), Y(6.09), FLOOR_H, 1.13, 'paint2')
    m.box('HULL_shelf.%d' % s, *sorted((s * 0.70, s * 1.10)), Y(CAB[1]), Y(6.17), OVER, OVER + 0.07, 'paint')
    m.box('HULL_side.%d' % s, *sorted((s * 1.10, s * HALF_W)), Y(CAB[1]), Y(6.17), OVER, BAY_TOP, 'paint')
    m.box('HULL_bench.%d' % s, *sorted((s * 0.36, s * 0.62)), Y(3.25), Y(5.95), FLOOR_H, 1.18, 'canvas')
m.box('HULL_back', -HALF_W, HALF_W, Y(6.09), Y(6.17), OVER, BAY_TOP, 'paint')
m.box('HULL_back_low', -0.70, 0.70, Y(6.09), Y(6.17), BELLY, OVER, 'paint2')

# ---- the machine gun: TURRET (the ring and its cradle's post), GUN (receiver, barrel, flash hider, ammo box) --------------
m.cyl('TURRET_ring', tuple(P(0, RING_D, FLOOR + 0.05)), RING_R, 0.10, 'paint2', sides=12)
m.box('TURRET_post', -0.09, 0.09, Y(RING_D - 0.09), Y(RING_D + 0.09), FLOOR + 0.10, TRUNNION - 0.25, 'gunmetal')
m.box('GUN_receiver', -0.12, 0.12, Y(RING_D - 0.32), Y(RING_D + 0.28), TRUNNION - 0.12, TRUNNION + 0.12, 'gunmetal')
m.cyl('GUN_barrel', tuple(P(0, RING_D - 0.82, TRUNNION + 0.02)), 0.08, 1.00, 'gunmetal', axis='Y', sides=8)
m.cyl('GUN_hider', tuple(P(0, RING_D - 1.36, TRUNNION + 0.02)), 0.10, 0.12, 'gunmetal', axis='Y', sides=8)
m.box('GUN_ammo', 0.12, 0.30, Y(RING_D - 0.10), Y(RING_D + 0.14), TRUNNION - 0.14, TRUNNION + 0.06, 'paint2')

# ---- the patches: darker olive and rust, big enough to read (rule L3) ----------------------------------------------------
paint = [o for o in m.c.objects if o.name.startswith('HULL_') and o.data.materials[0].name == 'VC.paint']
m.camo(paint, patches(31, 30, (-1.2, Y(0.1), 0.6), (1.2, Y(6.1), 2.4), ['paint2', 'paint2', 'rust'], r=(0.30, 0.50)))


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
    tyres = [{'x': TYRE_X, 'y': TYRE_R, 'z': Z(TYRE_D), 'r': TYRE_R, 'w': TYRE_W, 'steer': True}]
    hull['budget'] = 2000
    hull['collision'] = {'radius': 3.2}
    hull['running'] = json.dumps({'wheelR': WHEEL_R, 'trackX': TRACK_X, 'sprocket': [Z(SPROCKET[0]), SPROCKET[1], SPROCKET[2]],
                                  'idler': [Z(IDLER[0]), IDLER[1], IDLER[2]], 'shoe': SHOE, 'thick': THICK,
                                  'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for side, sx in (('L', 1), ('R', -1)):
        t = join('TYRE_%s01' % side, 'TYRE.%s.01' % side, Vector((sx * TYRE_X, Y(TYRE_D), TYRE_R)), hull)
        t['steer'] = 1; t['r'] = TYRE_R
        out.append(t)
        for i, d in enumerate(WHEEL_DS):
            out.append(join('WHEELP_%s%02d' % (side, i + 1), 'WHEEL.%s.%02d' % (side, i + 1),
                            Vector((sx * TRACK_X, Y(d), WHEEL_R + THICK)), hull))
        for nm, (d, h, r) in (('SPROCKET', SPROCKET), ('IDLER', IDLER)):
            out.append(join('%sP_%s' % (nm, side), '%s.%s' % (nm, side), Vector((sx * TRACK_X, Y(d), h)), hull))
    bpy.context.view_layer.update()
    turret = empty('TURRET', P(0, RING_D, FLOOR), hull)
    bpy.context.view_layer.update()
    gun = empty('GUN', P(0, RING_D, TRUNNION), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    for o in list(m.c.objects):
        if o.type != 'MESH':
            continue
        owner = turret if o.name.startswith('TURRET_') else gun if o.name.startswith('GUN_') else hull if o.name.startswith('HULL_') else None
        if owner is not None:
            o.parent = owner; o.matrix_parent_inverse = owner.matrix_world.inverted()
            out.append(o)
    # one track shoe at the root: the game lays it round the wheels (vehicle_model.rs lay_shoes)
    shoe = m.box('TRACK.SHOE', -TRACK_W / 2, TRACK_W / 2, -SHOE * 0.45, SHOE * 0.45, -THICK / 2, THICK / 2, 'track')
    shoe.name = shoe.data.name = 'TRACK.SHOE'
    out.append(shoe)
    out.append(empty('FX.muzzle', P(0, RING_D - 1.44, TRUNNION + 0.02), gun))
    out.append(empty('FX.exhaust', P(-0.80, 1.70, 1.80), hull))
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
    meshes = [o for o in objs if o.type == 'MESH' and o.name != 'TRACK.SHOE']
    print('SEMICINGOLATO', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
