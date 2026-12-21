"""Our cargo truck, by hand (2026-12-21), on the director's construction sheet
references/concepts/alleato_camion/alleato_camion-c01.png (catalogo.toml alleato_camion, step m110): a flat-nosed cab
over the engine with a flat windscreen in two panes, three axles with six big tyres (the front ones steer), the spare
wheel standing behind the cab, a long cargo bed with low sides under a canvas tilt stretched over hoops.

Measured on the sheet's side, top and front views (its bar gives 69.3 px a metre, the truck 7.84 m long) and scaled to
the catalogue's 7.0 m (x 0.893); the width brought to the catalogue's 2.5 m over the tilt (the sheet's 2.7 m, x 0.92).
The tyres are a little smaller than the sheet's (0.55 m, not 0.58) and the bed's floor a little higher (1.28 m under it,
not 1.16), so the springs' 15 cm of travel clears it (the motion check, check_moto.py). The origin is on the ground at the
middle of the length. The sheet's fine detail (ropes, door seams, wipers) is left out (rules L3, L8): olive with a few
big patches of darker olive and rust, the tilt a darker olive.

No unit uses it yet (catalogo.toml «uso»): it is the model only, with the vehicle contract
(src/presentation/vehicle_model.rs) so it can be linked as a transport later: HULL (an empty, its extras: budget,
collision, running), the pieces under it, TYRE.L/R.01 (front, steering), .02 and .03 (rear) round their axles,
FX.exhaust; no weapon, so no TURRET or GUN. Frame: Blender's, front -Y, x the truck's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/alleato_camion.py -- export"""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, patches, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'alleato_camion.glb')
LEN = 7.0                        # the catalogue's length, metres
HALF_W = 1.25                    # half the catalogue's 2.5 m, over the tilt
TYRE_R, TYRE_W, TYRE_X = 0.55, 0.40, 1.05
AXLES = (('01', 1.42), ('02', 4.42), ('03', 5.75))     # (tag, the axle's distance from the front end)
TRAVEL = 0.12                    # the springs' travel the running gear uses
CAB_D0, CAB_D1 = 0.14, 1.95      # the cab, from the front
CAB_FLOOR, CAB_ROOF = 1.38, 2.86
CAB_X = 1.18
BED_D0, BED_D1 = 2.55, 7.0       # the cargo bed
BED_FLOOR, BED_TOP = 1.34, 1.94
TILT_EAVE, TILT_TOP = 3.12, 3.34


def Y(d):
    """Blender's y of a point `d` metres behind the front end."""
    return d - LEN / 2


def P(x, d, h):
    return Vector((x, Y(d), h))


m = Model('ALLEATO_CAMION')

# ---- the tyres: dark rubber round an olive hub ------------------------------------------------------------------------
for tag, d in AXLES:
    for side, sx in (('L', 1), ('R', -1)):
        c = (sx * TYRE_X, Y(d), TYRE_R)
        m.cyl('TYRE_%s%s_rubber' % (side, tag), c, TYRE_R, TYRE_W, 'rubber', axis='X', sides=12)
        m.cyl('TYRE_%s%s_hub' % (side, tag), c, 0.30, TYRE_W + 0.01, 'wheel', axis='X', sides=8)

# ---- the chassis: two rails inside the tyres' sweep, the axles' beams, the bumpers ----------------------------------------
for s in (1, -1):
    m.box('HULL_rail.%d' % s, *sorted((s * 0.28, s * 0.42)), Y(0.20), Y(6.95), 0.90, 1.12, 'paint2')
m.box('HULL_engine', -0.38, 0.38, Y(0.40), Y(2.30), 0.78, CAB_FLOOR, 'paint2')
for tag, d in AXLES[1:]:
    m.box('HULL_axle.%s' % tag, -0.62, 0.62, Y(d - 0.10), Y(d + 0.10), TYRE_R - 0.08, TYRE_R + 0.08, 'gunmetal')
m.box('HULL_bumper_front', -1.20, 1.20, Y(0.0), Y(0.14), 0.80, 1.06, 'paint2')
m.box('HULL_bumper_rear', -1.10, 1.10, Y(6.90), Y(7.0), 0.86, 1.04, 'paint2')
m.box('HULL_hook', -0.08, 0.08, Y(6.98), Y(7.08), 0.88, 1.00, 'gunmetal')
for s in (1, -1):
    m.box('HULL_taillight.%d' % s, *sorted((s * 0.80, s * 1.00)), Y(6.99), Y(7.01), 0.92, 1.00, 'rred')

# ---- the cab: a box over the front tyres (their sweep, steering 35 degrees, stays under its floor), its front a little
# swept back at the roof; the grille and the lamps low on its face, the windscreen in two panes ----------------------------
m.solid('HULL_cab', [P(x, d, h) for x in (CAB_X, -CAB_X)
                     for d, h in ((CAB_D0, CAB_FLOOR), (CAB_D0, 2.62), (CAB_D0 + 0.10, CAB_ROOF), (CAB_D1, CAB_FLOOR), (CAB_D1, CAB_ROOF))], 'paint')
m.box('HULL_valance', -0.42, 0.42, Y(0.10), Y(0.40), 1.06, CAB_FLOOR, 'paint2')
m.box('HULL_grille', -0.55, 0.55, Y(CAB_D0 - 0.02), Y(CAB_D0 + 0.01), 1.46, 1.86, 'gunmetal')
for s in (1, -1):
    m.cyl('HULL_lamp.%d' % s, tuple(P(s * 0.86, CAB_D0 - 0.02, 1.58)), 0.10, 0.05, 'lens', axis='Y', sides=8)
    m.box('HULL_screen.%d' % s, *sorted((s * 0.08, s * 1.02)), Y(CAB_D0 - 0.015), Y(CAB_D0 + 0.01), 1.98, 2.58, 'glass')
    # the door's window and the small one behind it, the mirror out on its arm
    m.box('HULL_window.%d' % s, *sorted((s * CAB_X, s * (CAB_X + 0.015))), Y(0.55), Y(1.25), 2.00, 2.56, 'glass')
    m.box('HULL_window_back.%d' % s, *sorted((s * CAB_X, s * (CAB_X + 0.015))), Y(1.45), Y(1.80), 2.10, 2.50, 'glass')
    m.box('HULL_mirror_arm.%d' % s, *sorted((s * CAB_X, s * 1.32)), Y(0.26), Y(0.32), 2.30, 2.34, 'gunmetal')
    m.box('HULL_mirror.%d' % s, *sorted((s * 1.28, s * 1.36)), Y(0.24), Y(0.34), 2.08, 2.46, 'gunmetal')
    m.box('HULL_step.%d' % s, *sorted((s * 1.00, s * 1.16)), Y(CAB_D1 - 0.06), Y(CAB_D1 + 0.30), 1.20, 1.26, 'gunmetal')
m.box('HULL_hatch', -0.28, 0.28, Y(0.80), Y(1.32), CAB_ROOF, CAB_ROOF + 0.04, 'paint2')

# ---- behind the cab: the spare wheel standing up (its axle along the length) on the right, the toolbox on the left -------
m.cyl('HULL_spare', tuple(P(-0.58, 2.22, 1.88)), TYRE_R, 0.36, 'rubber', axis='Y', sides=12)
m.cyl('HULL_spare_hub', tuple(P(-0.58, 2.22, 1.88)), 0.30, 0.37, 'wheel', axis='Y', sides=8)
m.box('HULL_spare_frame', -0.62, 0.62, Y(2.00), Y(2.44), 1.12, 1.30, 'gunmetal')
m.box('HULL_toolbox', 0.20, 0.95, Y(2.02), Y(2.42), 1.30, 1.72, 'paint2')
m.box('HULL_fuel', 0.50, 1.10, Y(2.60), Y(3.38), 0.62, 1.10, 'grey')

# ---- the cargo bed: its floor over the rear tyres' travel, low sides and tailboard with their rails ----------------------
m.box('HULL_bed_floor', -HALF_W, HALF_W, Y(BED_D0), Y(BED_D1), BED_FLOOR - 0.06, BED_FLOOR, 'paint2')
for s in (1, -1):
    m.box('HULL_bed_side.%d' % s, *sorted((s * (HALF_W - 0.08), s * HALF_W)), Y(BED_D0), Y(BED_D1), BED_FLOOR, BED_TOP, 'paint')
    for h in (1.56, 1.78):
        m.box('HULL_bed_rail.%d.%d' % (s, int(h * 100)), *sorted((s * HALF_W, s * (HALF_W + 0.02))), Y(BED_D0), Y(BED_D1), h, h + 0.04, 'paint2')
m.box('HULL_bed_front', -HALF_W, HALF_W, Y(BED_D0), Y(BED_D0 + 0.08), BED_FLOOR, BED_TOP, 'paint')
m.box('HULL_tailboard', -HALF_W, HALF_W, Y(BED_D1 - 0.08), Y(BED_D1), BED_FLOOR, BED_TOP, 'paint')

# ---- the tilt: the canvas over the bed, its roof rounded at the eaves; three hoops show through it ---------------------------
m.solid('HULL_tilt', [P(x, d, h) for d in (BED_D0 + 0.02, BED_D1 - 0.02)
                      for x, h in ((HALF_W - 0.02, BED_TOP - 0.02), (HALF_W - 0.02, TILT_EAVE), (HALF_W - 0.24, TILT_TOP),
                                   (-HALF_W + 0.24, TILT_TOP), (-HALF_W + 0.02, TILT_EAVE), (-HALF_W + 0.02, BED_TOP - 0.02))], 'paint2')
for k, d in enumerate((3.66, 4.77, 5.88)):
    m.solid('HULL_hoop.%d' % k, [P(x, dd, h) for dd in (d - 0.04, d + 0.04)
                                 for x, h in ((HALF_W + 0.01, BED_TOP), (HALF_W + 0.01, TILT_EAVE), (HALF_W - 0.23, TILT_TOP + 0.02),
                                              (-HALF_W + 0.23, TILT_TOP + 0.02), (-HALF_W - 0.01, TILT_EAVE), (-HALF_W - 0.01, BED_TOP))], 'paint2')

# ---- the patches: darker olive and rust on the paint, a few lighter ones on the tilt, big enough to read (rule L3) ------------
paint = [o for o in m.c.objects if o.name.startswith('HULL_') and o.data.materials[0].name == 'VC.paint']
m.camo(paint, patches(31, 16, (-1.3, Y(0.0), 0.6), (1.3, Y(7.0), 2.9), ['paint2', 'paint2', 'rust'], r=(0.3, 0.5)))
tilt = [o for o in m.c.objects if o.name == 'HULL_tilt']
m.camo(tilt, patches(37, 10, (-1.3, Y(2.5), 1.9), (1.3, Y(7.0), 3.4), ['duffel', 'duffel', 'rust'], r=(0.35, 0.6)))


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
    tyres = [dict({'x': TYRE_X, 'y': TYRE_R, 'z': LEN / 2 - d, 'r': TYRE_R, 'w': TYRE_W}, **({'steer': True} if tag == '01' else {}))
             for tag, d in AXLES]
    hull['budget'] = 2000
    hull['collision'] = {'radius': 3.6}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for tag, d in AXLES:
        for side, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (side, tag), 'TYRE.%s.%s' % (side, tag), Vector((sx * TYRE_X, Y(d), TYRE_R)), hull)
            t['steer'] = 1 if tag == '01' else 0; t['r'] = TYRE_R
            out.append(t)
    bpy.context.view_layer.update()
    for o in list(m.c.objects):
        if o.type == 'MESH' and o.name.startswith('HULL_'):
            o.parent = hull; o.matrix_parent_inverse = hull.matrix_world.inverted()
            out.append(o)
    # the exhaust out under the cab's right side, behind the front tyre
    out.append(empty('FX.exhaust', P(-0.70, 2.40, 0.80), hull))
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
