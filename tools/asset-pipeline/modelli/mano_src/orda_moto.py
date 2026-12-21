"""The Horde's bike, by hand (2026-12-21), on the director's construction sheet
references/concepts/orda_moto/orda_moto-c01.png (catalogo.toml orda_moto, step m99): a stripped scrambler with a red
and yellow tank, a brown saddle, two big saddlebags at the back, a grey engine block, a high red front mudguard, a red
headlight fairing, chunky tyres; the exhaust on the right.

Measured on the sheet's side, top and front views, scaled from its 2.0 m to the catalogue's 2.3 m (x 1.15): then the
sheet's own saddle, grips and footpegs fall on the biker's points (ricette/orda_motociclista.toml [clip_mano.guida],
tests/bike_rider.rs): saddle top (0, 0.18, 0.85), grips (+-0.455, -0.56, 1.17), footpegs (+-0.25, 0, 0.32), so his
clip `guida` sits him on this bike unchanged. The origin is on the ground under the footpegs, 0.84 m from the rear.

Out: assets/models/orda_moto.glb with the vehicle contract the game reads (src/presentation/vehicle_model.rs): HULL
(an empty, its extras: budget, collision, running), every fixed piece under it, TYRE.C.01 (front) and TYRE.C.02
(rear) each round its axle (neither steers: the game turns no tyre, and the fork is the hull's), FX.exhaust at the silencer's mouth. No turret: the bike throws molotovs from the rider.
Frame: Blender's, front -Y, x the bike's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_moto.py -- export"""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme
importlib.reload(forme)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

OUT = os.path.join(ROOT, 'assets', 'models', 'orda_moto.glb')
R0 = 0.84                      # the origin's distance from the bike's rear end, metres (the footpegs)
TYRE_R = 0.345                 # both tyres, from the sheet (0.30 x 1.15)
FRONT_R, REAR_R = 1.945, 0.35  # the axles' distance from the rear end
# the biker's points (ricette/orda_motociclista.toml [clip_mano.guida], tests/bike_rider.rs), Blender's frame
RIDE = {'RIDE.seat': (0.0, 0.18, 0.85), 'RIDE.grip.L': (0.455, -0.56, 1.17), 'RIDE.grip.R': (-0.455, -0.56, 1.17),
        'RIDE.peg.L': (0.25, 0.0, 0.32), 'RIDE.peg.R': (-0.25, 0.0, 0.32)}
TRAVEL = 0.05                  # the springs' travel the motion check moves the tyres by (rules M2, M5)


def Y(r):
    """Blender's y of a point `r` metres from the bike's rear end (front -Y)."""
    return -(r - R0)


def P(x, r, h):
    return (x, Y(r), h)


m = Model('ORDA_MOTO')

# ---- the tyres: dark rubber round a grey hub, round their axle ----------------------------------------------------
for name, r, w in (('TYRE_front', FRONT_R, 0.20), ('TYRE_rear', REAR_R, 0.22)):
    m.cyl(name + '_rubber', (0, Y(r), TYRE_R), TYRE_R, w, 'rubber', axis='X', sides=12)
    m.cyl(name + '_hub', (0, Y(r), TYRE_R), 0.19, w + 0.006, 'steel', axis='X', sides=8)

# ---- the rear: swingarm, mudguard, saddle, saddlebags ------------------------------------------------------------
for s in (1, -1):
    m.solid('HULL_swingarm.%d' % s, [P(s * x, r, h) for x in (0.14, 0.19) for r, h in
                                      ((0.30, 0.30), (0.30, 0.39), (0.88, 0.42), (0.88, 0.51))], 'steel')
m.solid('HULL_mudguard', [P(x, r, h) for x in (0.09, -0.09) for r, h in
                          ((0.02, 0.80), (0.02, 0.83), (0.40, 0.77), (0.40, 0.80))], 'rred')
# the saddle: its top 0.85 where he sits (from the rear lip to the tank), a lip at the back
m.solid('HULL_seat', [P(x, r, h) for x in (0.13, -0.13) for r, h in
                      ((0.30, 0.78), (0.30, 0.89), (0.38, 0.85), (0.97, 0.85), (0.97, 0.78))], 'rbrown')
for s in (1, -1):
    m.box('HULL_bag.%d' % s, *sorted((s * 0.15, s * 0.31)), Y(0.56), Y(0.20), 0.52, 0.80, 'rope')
    m.box('HULL_flap.%d' % s, *sorted((s * 0.145, s * 0.315)), Y(0.57), Y(0.19), 0.80, 0.86, 'rbrown')
# the red side panel under the saddle's front
m.box('HULL_panel', -0.12, 0.12, Y(0.97), Y(0.68), 0.60, 0.78, 'rred')

# ---- the engine: a grey block, its finned head, a round cover on its side, the skid plate under it ---------------
m.box('HULL_engine', -0.15, 0.15, Y(1.45), Y(0.97), 0.28, 0.66, 'steel')
m.box('HULL_head', -0.17, 0.17, Y(1.42), Y(1.12), 0.62, 0.78, 'plate')
m.cyl('HULL_cover', (0.0, Y(1.15), 0.42), 0.15, 0.36, 'plate', axis='X', sides=8)
m.box('HULL_skid', -0.12, 0.12, Y(1.50), Y(0.90), 0.24, 0.28, 'steel')


# ---- the tank: red at the back, yellow at the front (the sheet's yellow), the widest part at r 1.25 -----------
def tank_section(r, lo, hi, half):
    return [P(x, r, h) for x in (half, -half) for h in (lo, hi)] + [P(x, r, (lo + hi) / 2) for x in (half * 1.05, -half * 1.05)]


m.solid('HULL_tank', tank_section(0.95, 0.80, 0.92, 0.12) + tank_section(1.25, 0.76, 1.04, 0.20), 'rred2')
m.solid('HULL_tankfront', tank_section(1.25, 0.76, 1.04, 0.20) + tank_section(1.53, 0.84, 1.00, 0.15), 'ryel')
# the frame: the down tube from the steering head to the engine's front
m.slab('HULL_downtube', P(0.0, 1.55, 0.68), (0.08, 0.08, 0.66), 'steel', rx=12)   # its top forward, under the head

# ---- the front: fork, crown, fairing, the high mudguard, handlebar, grips, guards -----------------
AX = math.degrees(math.atan2(FRONT_R - 1.62, 1.08 - TYRE_R))      # the fork's rake from the vertical (23.9 degrees)


def along(t):
    """The point of the fork's axis at `t` (0 the axle, 1 the crown): distance from the rear end, height."""
    return (FRONT_R + (1.62 - FRONT_R) * t, TYRE_R + (1.08 - TYRE_R) * t)


for s in (1, -1):
    r, h = along(0.70)
    m.slab('HULL_stanchion.%d' % s, P(s * 0.17, r, h), (0.06, 0.06, 0.38), 'plate', rx=-AX)
    r, h = along(0.22)
    m.slab('HULL_slider.%d' % s, P(s * 0.17, r, h), (0.08, 0.08, 0.44), 'rred', rx=-AX)
r, h = along(0.93)
m.slab('HULL_crown', P(0.0, r, h), (0.42, 0.10, 0.07), 'steel', rx=-AX)
m.solid('HULL_fairing', [P(x, r, h) for x, r, h in
                         ((0.15, 1.70, 0.88), (-0.15, 1.70, 0.88), (0.17, 1.62, 1.24), (-0.17, 1.62, 1.24),
                          (0.15, 1.66, 0.88), (-0.15, 1.66, 0.88), (0.12, 1.58, 1.22), (-0.12, 1.58, 1.22),
                          (0.0, 1.79, 1.03))], 'rred')
# no lamp: under one pixel block, it only flickers (blocchi.py, rule L3)
m.solid('HULL_fender', [P(x, r, h) for x in (0.08, -0.08) for r, h in
                        ((1.62, 0.84), (1.62, 0.88), (2.17, 0.80), (2.17, 0.83))], 'rred')
# the handlebar at the grips' height, its risers on the crown, the rubber grips on the biker's points
m.box('HULL_bar', -0.42, 0.42, Y(1.42), Y(1.38), 1.15, 1.19, 'steel')
for s in (1, -1):
    m.solid('HULL_riser.%d' % s, [P(s * x, r, h) for x in (0.10, 0.14) for r, h in
                                   ((1.38, 1.15), (1.42, 1.19), (1.58, 1.03), (1.62, 1.07))], 'steel')
    m.box('HULL_grip.%d' % s, *sorted((s * 0.40, s * 0.52)), Y(1.435), Y(1.365), 1.14, 1.20, 'rubber')
    # the hand guards ahead of the grips, clear of the fingers wrapped round them
    m.box('HULL_guard.%d' % s, *sorted((s * 0.36, s * 0.53)), Y(1.53), Y(1.49), 1.10, 1.25, 'plate')
    # the footpegs, their tops 0.32 under his boots
    m.box('HULL_peg.%d' % s, *sorted((s * 0.16, s * 0.34)), Y(0.88), Y(0.80), 0.28, 0.32, 'steel')

# ---- the exhaust on the right: the header down from the engine, the silencer rising to the back -------------------
m.slab('HULL_header', P(-0.16, 1.36, 0.42), (0.07, 0.07, 0.30), 'steel', rx=-20)
m.slab('HULL_pipe', P(-0.18, 1.08, 0.30), (0.07, 0.50, 0.07), 'steel')
SIL = math.degrees(math.atan2(0.42 - 0.33, 0.88 - 0.42))           # the silencer's rise to the back
m.slab('HULL_silencer', P(-0.22, 0.65, 0.375), (0.14, 0.48, 0.14), 'plate', rx=-SIL)


# ---- the contract ------------------------------------------------------------------------------------------------
def deselect():
    for o in bpy.context.view_layer.objects:
        o.select_set(False)


def contract():
    """HULL (an empty at the origin, with the game's extras), the pieces under it, the two tyres joined round their
    axles, FX.exhaust; returns the objects to export."""
    hull = bpy.data.objects.new('HULL', None); m.c.objects.link(hull)
    running = {'travel': TRAVEL, 'tyres': [
        {'x': 0, 'y': TYRE_R, 'z': FRONT_R - R0, 'r': TYRE_R, 'w': 0.20},
        {'x': 0, 'y': TYRE_R, 'z': REAR_R - R0, 'r': TYRE_R, 'w': 0.22}]}
    hull['budget'] = 700
    hull['collision'] = {'radius': 1.4}
    hull['running'] = json.dumps(running)
    out = [hull]
    for name, r, n, steer in (('TYRE_front', FRONT_R, 'TYRE.C.01', 0), ('TYRE_rear', REAR_R, 'TYRE.C.02', 0)):
        parts = [o for o in m.c.objects if o.name.startswith(name)]
        deselect()
        for o in parts:
            o.select_set(True)
        bpy.context.view_layer.objects.active = parts[0]
        bpy.ops.object.join()
        t = bpy.context.active_object
        axle = Vector((0, Y(r), TYRE_R))
        t.data.transform(Matrix.Translation(-axle)); t.location = axle
        t.name = t.data.name = n
        t['steer'] = steer; t['r'] = TYRE_R
        t.parent = hull
        out.append(t)
    for o in list(m.c.objects):
        if o.name.startswith('HULL_'):
            o.parent = hull
            out.append(o)
    fx = bpy.data.objects.new('FX.exhaust', None); m.c.objects.link(fx)
    fx.location = P(-0.22, 0.40, 0.46); fx.parent = hull
    out.append(fx)
    # the biker's points as named empties (agreed with the Blender session, 2026-12-21): the game's vehicle loader
    # skips them (not contract names); the rider's scripts and tests may read them here
    for name, at in RIDE.items():
        e = bpy.data.objects.new(name, None); m.c.objects.link(e)
        e.location = at; e.parent = hull
        out.append(e)
    return out


def main():
    objs = contract()
    deselect()
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
    meshes = [o for o in objs if o.type == 'MESH']
    print('MOTO', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and '--' in sys.argv and sys.argv[sys.argv.index('--') + 1:][:1] == ['export']:
    main()
