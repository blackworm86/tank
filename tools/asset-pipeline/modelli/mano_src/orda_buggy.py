"""The Horde's buggy, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on the director's
construction sheet references/concepts/orda_buggy/orda_buggy-c01.png (catalogo.toml orda_buggy, step m100): an open
dune buggy, a riveted red and yellow tub with rust patches, a long red hood with a scoop, a pipe roll cage, the engine
bare at the back with its air filter, fuel tank and two exhaust pipes, two brown seats, four big tyres on bare arms with
red coil shocks, nerf bars, a spiked bumper with a nudge bar and two lamps, a heavy machine gun on a post on the cage.

Traced on the sheet's side, top and front views (126 px a metre on its 0-4 m bar), scaled as before from its 4.18 m to
the catalogue's 3.8 m (x 0.909), so that the axles (0.62 and 2.99 m from the rear), the tyres (0.40 m in radius, 0.36
wide, 0.85 out) and the gun's post, floor and trunnion stay where the game has them; the cage's top is traced at the
gun's cross bar (the sheet draws it 4 cm lower). The origin is on the ground at the middle of the length (1.9 m from
the rear). The machine gun turns on a post standing on the cage's cross bar, its floor 2.5 cm over the bar (rule M3),
and elevates on its pintle; its receiver is short behind the trunnions so that it clears the cage at every elevation
(check_moto.py).

Out: assets/models/orda_buggy.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (an empty, its
extras: budget, collision, running), the pieces under it, TYRE.L.01/R.01 (front), TYRE.L.02/R.02 (rear) round their
axles, TURRET on the post with GUN on the pintle and FX.muzzle at the barrel's mouth, FX.exhaust at the pipes.
Frame: Blender's, front -Y, x the buggy's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_buggy.py -- export | prova
`prova` writes the GLB to tools/asset-pipeline/out/modelli/orda_buggy/ instead of assets/models/."""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme, ruote, brucia, orda_armi
importlib.reload(forme); importlib.reload(ruote); importlib.reload(brucia); importlib.reload(orda_armi)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', 'orda_buggy', 'orda_buggy.glb') if ARGS[:1] == ['prova'] \
    else os.path.join(ROOT, 'assets', 'models', 'orda_buggy.glb')
R0 = 1.9                         # the origin's distance from the rear end, metres
TYRE_R, TYRE_W, TYRE_X = 0.40, 0.36, 0.85
RIM_R = 0.22
FRONT_R, REAR_R = 2.99, 0.62     # the axles' distance from the rear end
TRAVEL = 0.10                    # the springs' travel the motion check moves the tyres by
MOUNT_R, BAR_TOP = 1.74, 1.57    # the gun's post: its place along the buggy, the cross bar's top under it
FLOOR = BAR_TOP + 0.025          # the turret's floor (rule M3)
TRUNNION = 1.85                  # the gun's elevation axis: high enough for the receiver to clear the post
CAGE_T = 0.07                    # the roll cage's tubes, round, thinner as the coordinator asked (still reads at 84 m)
CAGE_Z = BAR_TOP - CAGE_T / 2    # the cage's top rails, level with the gun's cross bar
BUDGET = 5000


def Y(r):
    return -(r - R0)


def P(x, r, h):
    return Vector((x, Y(r), h))


m = Model('ORDA_BUGGY')
_n = [0]


def nm(prefix):
    """A fresh name under `prefix` (the contract joins the pieces by it)."""
    _n[0] += 1
    return '%s.%03d' % (prefix, _n[0])


def tube(name, a, b, key='plate', t=CAGE_T, sides=None):
    """A round tube `t` across (`sides` faces) from `a` to `b` (points as P())."""
    d = (b - a); n = d.normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    sides = sides or (8 if t >= 0.065 else 6 if t > 0.05 else 4)          # thin rods fewer sides: they read the same
    ring = [(math.cos(2 * math.pi * (i + 0.5) / sides), math.sin(2 * math.pi * (i + 0.5) / sides)) for i in range(sides)]
    pts = [p + (cu * u + cv * v) * t / 2 for p in (a, b) for cu, cv in ring]
    return m.solid(name, [tuple(p) for p in pts], key)


def path(prefix, pts, key='plate', t=CAGE_T):
    """Tubes through the points (x, r, z) in order."""
    for a, b in zip(pts, pts[1:]):
        tube(nm(prefix), P(*a), P(*b), key, t)


def side(prefix, x0, x1, outline, key):
    """A plate between x0 and x1 (one side: the caller mirrors) on the side outline (r, z)."""
    m.solid(nm(prefix), [tuple(P(x, r, z)) for x in (x0, x1) for r, z in outline], key)


def sym(prefix, pts, key):
    """One solid of the points (x, r, z) and their mirror."""
    m.solid(nm(prefix), [tuple(P(sx * x, r, z)) for sx in (1, -1) for x, r, z in pts], key)


def loft(prefix, stations, key):
    """Solids between consecutive sections (r, half profile [(x, z)]), mirrored."""
    for (r0, p0), (r1, p1) in zip(stations, stations[1:]):
        sym(prefix, [(x, r, z) for r, prof in ((r0, p0), (r1, p1)) for x, z in prof], key)


# ---- the tyres (ruote: open sidewall, sunk rim, tread blocks); the bare arms, the red coil shocks ----------------------
for tag, r in (('01', FRONT_R), ('02', REAR_R)):
    for sd, sx in (('L', 1), ('R', -1)):
        pre = 'TYRE_%s%s' % (sd, tag)
        ruote.tyre(m, lambda pre=pre: nm(pre), P(sx * TYRE_X, r, TYRE_R), sx, TYRE_R, TYRE_W, rim='plate', rim_r=RIM_R, closed=False)
        inner = sx * (TYRE_X - TYRE_W / 2 - 0.02)
        for dz in (0.0, 0.17):                                            # the lower and upper A-arms
            for dr in (-0.12, 0.12):
                tube(nm('HULL_arm'), P(sx * 0.46, r + dr, 0.36 + dz), P(inner, r, 0.38 + dz), 'steel', 0.05)
        lean = 0.20 if tag == '02' else 0.0
        tube(nm('HULL_coil'), P(sx * 0.62, r, 0.52), P(sx * 0.50, r + lean, 0.92), 'rvivo', 0.11)
        tube(nm('HULL_rod'), P(sx * 0.50, r + lean, 0.92), P(sx * 0.48, r + lean * 1.2, 1.00), 'steel', 0.05)

# ---- the tub: floor pan, firewall, the riveted side plates (red behind, yellow ahead), rust patches, seats ------------
m.box(nm('HULL_pan'), -0.48, 0.48, Y(2.45), Y(1.15), 0.46, 0.55, 'rgrey')
m.box(nm('HULL_firewall'), -0.48, 0.48, Y(1.19), Y(1.14), 0.55, 0.76, 'gunmetal')   # low: the engine shows over it
m.box(nm('HULL_dash'), -0.46, 0.46, Y(2.34), Y(2.26), 0.55, 0.98, 'rgrey')
for sx in (1, -1):
    a, b = sorted((sx * 0.48, sx * 0.53))
    side('HULL_plate', a, b, ((1.18, 0.48), (1.18, 0.98), (1.95, 0.74), (1.95, 0.48)), 'rred2')
    side('HULL_plate', a, b, ((1.95, 0.48), (1.95, 0.74), (2.32, 0.98), (2.45, 0.93), (2.45, 0.48)), 'ryel')
    # two bucket seats apart: cushion, a back leaning, a headrest, the side bolsters (the patches are cut by brucia)
    a, b = sorted((sx * 0.10, sx * 0.40))
    m.box(nm('HULL_seat'), a, b, Y(1.95), Y(1.54), 0.55, 0.65, 'rbrown')
    m.slab(nm('HULL_back'), P(sx * 0.25, 1.48, 0.90), (0.28, 0.08, 0.52), 'rbrown', rx=-10)
    m.slab(nm('HULL_headrest'), P(sx * 0.25, 1.43, 1.24), (0.18, 0.08, 0.14), 'rbrown', rx=-10)
    for bx in (0.10, 0.40):
        a, b = sorted((sx * (bx - 0.03), sx * (bx + 0.03)))
        m.box(nm('HULL_bolster'), a, b, Y(1.92), Y(1.50), 0.62, 0.74, 'rbrown')
tube(nm('HULL_column'), P(0.26, 2.27, 0.86), P(0.26, 2.02, 0.95), 'gunmetal', 0.05)
m.slab(nm('HULL_wheel'), P(0.26, 2.00, 0.96), (0.30, 0.03, 0.30), 'rubber', rx=-20)

# ---- the hood lofted to the nose, its scoop, the yellow streaks; grille, nudge bar, lamps, the spiked bumper ---------
HOOD = ((2.30, ((0.50, 0.55), (0.50, 0.98), (0.40, 1.03), (0.0, 1.04))),
        (2.93, ((0.45, 0.55), (0.45, 0.96), (0.35, 1.00), (0.0, 1.01))),
        (3.40, ((0.37, 0.55), (0.37, 0.78), (0.28, 0.80), (0.0, 0.81))))


def hood_z(r, x):
    """The hood's top at (r, x), from its sections."""
    def at(prof, x):
        top = prof[1:]                                                   # the edge, the shoulder, the middle
        for (xa, za), (xb, zb) in zip(top, top[1:]):
            if xb <= x <= xa:
                return za + (zb - za) * (xa - x) / (xa - xb)
        return top[0][1]
    for (r0, p0), (r1, p1) in zip(HOOD, HOOD[1:]):
        if r0 <= r <= r1:
            t = (r - r0) / (r1 - r0)
            return at(p0, x) * (1 - t) + at(p1, x) * t
    return at(HOOD[-1][1], x)


loft('HULL_hood', HOOD, 'rred2')
sym('HULL_scoop', [(0.20, 2.50, 1.02), (0.15, 2.50, 1.06), (0.16, 3.02, 0.99), (0.12, 3.02, 1.09)], 'rred')
m.box(nm('HULL_mouth'), -0.12, 0.12, Y(3.035), Y(3.02), 1.00, 1.08, 'gunmetal')
m.box(nm('HULL_grille'), -0.32, 0.32, Y(3.43), Y(3.39), 0.50, 0.68, 'gunmetal')
for i in range(6):
    x = -0.25 + i * 0.10
    m.box(nm('HULL_slat'), x - 0.015, x + 0.015, Y(3.445), Y(3.43), 0.51, 0.67, 'steel')
path('HULL_nudge', [(0.36, 3.45, 0.52), (0.30, 3.50, 0.76), (-0.30, 3.50, 0.76), (-0.36, 3.45, 0.52)], 'steel', 0.06)
for sx in (1, -1):
    tube(nm('HULL_stalk'), P(sx * 0.47, 3.36, 0.62), P(sx * 0.47, 3.40, 0.64), 'steel', 0.04)
    m.cyl(nm('HULL_lamp'), tuple(P(sx * 0.47, 3.43, 0.65)), 0.08, 0.09, 'gunmetal', axis='Y', sides=8)
    m.cyl(nm('HULL_glass'), tuple(P(sx * 0.47, 3.48, 0.65)), 0.065, 0.01, 'lens', axis='Y', sides=8)
    a, b = sorted((sx * 0.62, sx * 0.70))
    m.box(nm('HULL_upright'), a, b, Y(3.60), Y(3.52), 0.42, 0.82, 'steel')
    tube(nm('HULL_bracket'), P(sx * 0.34, 3.40, 0.50), P(sx * 0.42, 3.52, 0.50), 'steel', 0.06)
m.box(nm('HULL_bumper'), -0.72, 0.72, Y(3.60), Y(3.50), 0.42, 0.54, 'steel')
for x in (-0.40, -0.20, 0.0, 0.20, 0.40):
    m.solid(nm('HULL_spike'), [tuple(P(x + dx, 3.60, 0.48 + dz)) for dx in (-0.045, 0.045) for dz in (-0.045, 0.045)]
            + [tuple(P(x, 3.85, 0.36))], 'bare')

# ---- the engine at the back: block and heads, pulleys, air filter, fuel tank, the two exhaust pipes -----------------
m.box(nm('HULL_engine'), -0.18, 0.18, Y(1.08), Y(0.27), 0.55, 0.80, 'steel')    # the crankcase
for sx in (1, -1):                                                        # the V's two banks, leaning out, finned
    m.solid(nm('HULL_bank'), [tuple(P(sx * x, r, z)) for r in (1.04, 0.31)
                              for x, z in ((0.04, 0.80), (0.18, 0.80), (0.33, 0.96), (0.20, 1.02))], 'steel')
    m.solid(nm('HULL_head'), [tuple(P(sx * x, r, z)) for r in (1.02, 0.33)
                              for x, z in ((0.20, 1.02), (0.33, 0.96), (0.37, 1.00), (0.24, 1.07))], 'plate')
    for r in (0.45, 0.62, 0.79, 0.96):
        m.solid(nm('HULL_fin'), [tuple(P(sx * x, rr, z)) for rr in (r, r + 0.02)
                                 for x, z in ((0.17, 0.79), (0.36, 0.79), (0.36, 0.95), (0.17, 0.95))], 'gunmetal')
for x, z, rr in ((0.0, 0.70, 0.11), (0.12, 0.86, 0.07), (-0.13, 0.84, 0.06)):        # the belt's pulleys
    m.cyl(nm('HULL_pulley'), tuple(P(x, 0.21, z)), rr, 0.06, 'gunmetal', axis='Y', sides=8)
m.cyl(nm('HULL_filter'), tuple(P(0, 0.58, 1.12)), 0.20, 0.17, 'plate', sides=10)
m.cyl(nm('HULL_filter'), tuple(P(0, 0.58, 1.23)), 0.09, 0.05, 'steel', sides=8)
m.box(nm('HULL_tank'), -0.15, 0.15, Y(1.14), Y(0.86), 1.00, 1.26, 'rgrey')
m.cyl(nm('HULL_cap'), tuple(P(0, 1.00, 1.28)), 0.05, 0.04, 'gunmetal', sides=6)
for sx in (1, -1):
    path('HULL_exhaust', [(sx * 0.24, 0.95, 0.72), (sx * 0.34, 0.30, 0.88), (sx * 0.34, 0.07, 1.12)], 'plate', 0.10)
    tube(nm('HULL_tip'), P(sx * 0.34, 0.09, 1.10), P(sx * 0.34, -0.06, 1.20), 'gunmetal', 0.13)

# ---- the roll cage: top rails and cross bars, A-pillars, the hoop, the rear stays and loop, nerf bars ----------------
for sx in (1, -1):
    path('HULL_cage', [(sx * 0.45, 0.04, 0.55), (sx * 0.45, 0.04, 0.97), (sx * 0.45, 1.24, CAGE_Z),
                       (sx * 0.45, 1.88, CAGE_Z), (sx * 0.52, 2.31, 0.98)])
    path('HULL_cage', [(sx * 0.45, 1.24, CAGE_Z), (sx * 0.49, 1.17, 0.98)])
    path('HULL_cage', [(sx * 0.45, 0.04, 0.97), (sx * 0.49, 1.17, 0.98)])
    path('HULL_nerf', [(sx * 0.52, 1.30, 0.46), (sx * 0.68, 1.46, 0.46), (sx * 0.68, 2.20, 0.46), (sx * 0.52, 2.36, 0.46)],
         'plate', 0.07)
    path('HULL_cage', [(sx * 0.45, 0.04, 0.58), (sx * 0.45, 1.20, 0.98)])           # the rear diagonal over the engine
for r, z in ((1.24, CAGE_Z), (1.88, CAGE_Z), (0.04, 0.97), (0.04, 0.58)):
    tube(nm('HULL_cross'), P(0.47, r, z), P(-0.47, r, z))
tube(nm('HULL_cross'), P(0.47, MOUNT_R, CAGE_Z), P(-0.47, MOUNT_R, CAGE_Z))

# ---- the machine gun traced (orda_armi): post and collar, cradle, receiver, perforated jacket, ammo box --------------
orda_armi.gun(m, nm, P, MOUNT_R, FLOOR, TRUNNION, 1.05, mount='post')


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
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 2.2}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for tag, r in (('01', FRONT_R), ('02', REAR_R)):
        for side, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (side, tag), 'TYRE.%s.%s' % (side, tag), Vector((sx * TYRE_X, Y(r), TYRE_R)), hull)
            t['steer'] = 0; t['r'] = TYRE_R
            out.append(t)
    body = join('HULL_', 'HULL_body', Vector((0, 0, 0)), hull)
    # the buggy's shares as the director approved them (2026-12-22): more yellow and bare plate than the trucks'
    shares = lambda n1, n2: 'rocra' if n1 > 0.62 else 'plate' if n1 < 0.37 else 'rgrey' if n2 > 0.68 else 'rvivo'
    orda_armi.patches(body, 5, cells=(0.32, 0.24), spacing=(0.2, 0.4), body=shares)   # oblique patches, bare metal between
    out.append(body)
    bpy.context.view_layer.update()
    turret = empty('TURRET', P(0, MOUNT_R, FLOOR), hull)
    bpy.context.view_layer.update()
    gun = empty('GUN', P(0, MOUNT_R, TRUNNION), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    out.append(join('TURRET_', 'TURRET_mount', P(0, MOUNT_R, FLOOR), turret))     # one object each: fewer draws
    out.append(join('GUN_', 'GUN_body', P(0, MOUNT_R, TRUNNION), gun))
    out.append(empty('FX.muzzle', P(0, MOUNT_R + 1.05, TRUNNION), gun))
    out.append(empty('FX.exhaust', P(0.34, 0.03, 1.25), hull))
    return out


def main():
    objs = contract()
    bpy.context.view_layer.update()
    deselect()
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
    meshes = [o for o in objs if o.type == 'MESH']
    print('BUGGY', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and ARGS[:1] in (['export'], ['prova']):
    main()
