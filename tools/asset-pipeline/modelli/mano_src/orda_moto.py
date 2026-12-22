"""The Horde's bike, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on the director's
construction sheet references/concepts/orda_moto/orda_moto-c01.png (catalogo.toml orda_moto, step m99): a stripped
scrambler with a faceted red and yellow tank, a brown saddle with a grab rail, two leather saddlebags with straps, a
tube frame round a grey air-cooled engine with finned cylinder and round covers, twin rear shocks, a high red front
mudguard, a faceted red headlight fairing, a fork with tan stanchions and red sliders, hand guards, spoked wheels with
knobbly tyres and a front disc; the exhaust on the right, its header under the engine to a silencer rising to the back.

Traced on the sheet's side, top and front views (300.5 px a metre on its 0-2 m bar), scaled as before from its 2.0 m to
the catalogue's 2.3 m (x 1.15): then the sheet's own saddle, grips and footpegs fall on the biker's points
(ricette/orda_motociclista.toml [clip_mano.guida], tests/bike_rider.rs): saddle top (0, 0.18, 0.85), grips (+-0.455,
-0.56, 1.17), footpegs (+-0.25, 0, 0.32), so his clip `guida` sits him on this bike unchanged. The origin is on the
ground under the footpegs, 0.84 m from the rear.

Out: assets/models/orda_moto.glb with the vehicle contract the game reads (src/presentation/vehicle_model.rs): HULL
(an empty, its extras: budget, collision, running), the body under it, TYRE.C.01 (front) and TYRE.C.02 (rear) each
round its axle (neither steers: the game turns no tyre, and the fork is the hull's), FX.exhaust at the silencer's
mouth, the biker's points RIDE.*. No turret: the bike throws molotovs from the rider.
Frame: Blender's, front -Y, x the bike's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_moto.py -- export | prova
`prova` writes the GLB to tools/asset-pipeline/out/modelli/orda_moto/ instead of assets/models/."""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme, brucia, orda_armi
importlib.reload(forme); importlib.reload(brucia); importlib.reload(orda_armi)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', 'orda_moto', 'orda_moto.glb') if ARGS[:1] == ['prova'] \
    else os.path.join(ROOT, 'assets', 'models', 'orda_moto.glb')
R0 = 0.84                      # the origin's distance from the bike's rear end, metres (the footpegs)
TYRE_R = 0.345                 # both tyres, from the sheet (0.30 x 1.15)
FRONT_R, REAR_R = 1.945, 0.35  # the axles' distance from the rear end
# the biker's points (ricette/orda_motociclista.toml [clip_mano.guida], tests/bike_rider.rs), Blender's frame
RIDE = {'RIDE.seat': (0.0, 0.18, 0.85), 'RIDE.grip.L': (0.455, -0.56, 1.17), 'RIDE.grip.R': (-0.455, -0.56, 1.17),
        'RIDE.peg.L': (0.25, 0.0, 0.32), 'RIDE.peg.R': (-0.25, 0.0, 0.32)}
TRAVEL = 0.05                  # the springs' travel the motion check moves the tyres by (rules M2, M5)
W_FRONT, W_REAR = 0.20, 0.22
BUDGET = 3500


def Y(r):
    """Blender's y of a point `r` metres from the bike's rear end (front -Y)."""
    return -(r - R0)


def P(x, r, h):
    return (x, Y(r), h)


m = Model('ORDA_MOTO')
_n = [0]


def nm(prefix):
    """A fresh name under `prefix` (the contract joins the pieces by it)."""
    _n[0] += 1
    return '%s.%03d' % (prefix, _n[0])


def pipe(name, a, b, r0, key, r1=None, sides=6):
    """A pipe from `a` to `b` (points as P()), `r0` in radius at `a` and `r1` (else r0) at `b`."""
    a, b = Vector(a), Vector(b)
    n = (b - a).normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    r1 = r0 if r1 is None else r1
    ring = lambda c, r: [c + (u * math.cos(2 * math.pi * i / sides) + v * math.sin(2 * math.pi * i / sides)) * r for i in range(sides)]
    return m.solid(name, [tuple(p) for p in ring(a, r0) + ring(b, r1)], key)


def path(prefix, pts, r, key, sides=6):
    """Pipes through the points (x, r, z) in order."""
    for a, b in zip(pts, pts[1:]):
        pipe(nm(prefix), P(*a), P(*b), r, key, sides=sides)


def blade(prefix, pts, half, t, key):
    """A thin curved blade (a mudguard) along the side outline [(r, z)], `half` wide, `t` thick."""
    for (r0, z0), (r1, z1) in zip(pts, pts[1:]):
        m.solid(nm(prefix), [P(x, r, z + dz) for x in (half, -half) for r, z in ((r0, z0), (r1, z1)) for dz in (0.0, t)], key)


def wheel(prefix, r, w, disc):
    """A spoked wheel round its axle at `r`: the knobbly tyre's carcass in 16 pieces and its knobs, a thin rim, twelve
    spokes from the hub to the rim, the hub; with `disc` the brake disc on the left."""
    c = Vector((0, Y(r), TYRE_R))
    at = lambda x, rr, a: tuple(c + Vector((x, rr * math.cos(a), rr * math.sin(a))))
    N = 16
    for i in range(N):
        a0, a1 = 2 * math.pi * i / N, 2 * math.pi * (i + 1) / N
        m.solid(nm(prefix), [at(x, rr, a) for a in (a0, a1) for x, rr in
                             ((w / 2, TYRE_R - 0.025), (-w / 2, TYRE_R - 0.025), (w / 2 * 0.8, 0.25), (-w / 2 * 0.8, 0.25))], 'rubber')
        am = (a0 + a1) / 2                                            # the knobs, two staggered rows
        da = 0.13
        m.solid(nm(prefix), [at(x, rr, a) for a in (am - da, am + da) for rr in (TYRE_R - 0.03, TYRE_R)
                             for x in ((-0.01, w / 2 * 0.95) if i % 2 else (-w / 2 * 0.95, 0.01))], 'rubber')
        m.solid(nm(prefix), [at(x, rr, a) for a in (a0, a1) for rr in (0.235, 0.255) for x in (0.025, -0.025)], 'plate')
    for k in range(6):                                                # the spokes, crossing at the hub
        a = math.pi * k / 6
        for x in (0.03, -0.03):
            p, q = Vector(at(x, 0.24, a + (0.12 if x > 0 else -0.12))), Vector(at(x, 0.25, a + math.pi + (0.12 if x > 0 else -0.12)))
            pipe(nm(prefix), p, q, 0.006, 'steel', sides=3)
    m.cyl(nm(prefix), tuple(c), 0.05, w * 0.55, 'gunmetal', axis='X', sides=8)
    if disc:
        m.cyl(nm(prefix), tuple(c + Vector((0.065, 0, 0))), 0.13, 0.01, 'plate', axis='X', sides=12)


# ---- the wheels ------------------------------------------------------------------------------------------------------
wheel('TYRE_front', FRONT_R, W_FRONT, True)
wheel('TYRE_rear', REAR_R, W_REAR, False)

# ---- the rear: swingarm, twin shocks, the mudguard, grab rail, tail lamp, the saddlebags with straps and buckles -----
for sx in (1, -1):
    pipe(nm('HULL_swingarm'), P(sx * 0.16, 0.90, 0.42), P(sx * 0.16, 0.35, TYRE_R), 0.03, 'gunmetal')
    pipe(nm('HULL_shock'), P(sx * 0.18, 0.42, 0.40), P(sx * 0.17, 0.56, 0.80), 0.022, 'gunmetal')
    pipe(nm('HULL_spring'), P(sx * 0.18, 0.46, 0.52), P(sx * 0.17, 0.52, 0.72), 0.04, 'steel')
blade('HULL_mudguard', ((0.04, 0.85), (0.18, 0.84), (0.40, 0.86), (0.56, 0.86)), 0.08, 0.025, 'rred')
path('HULL_rail', [(0.10, 0.60, 0.88), (0.10, 0.24, 0.88), (-0.10, 0.24, 0.88), (-0.10, 0.60, 0.88)], 0.014, 'steel')
m.box(nm('HULL_taillamp'), -0.05, 0.05, Y(0.08), Y(0.03), 0.86, 0.90, 'rred')
for sx in (1, -1):
    a, b = sorted((sx * 0.15, sx * 0.31))
    m.box(nm('HULL_bag'), a, b, Y(0.585), Y(0.215), 0.54, 0.84, 'rope')
    a, b = sorted((sx * 0.145, sx * 0.315))
    m.box(nm('HULL_flap'), a, b, Y(0.59), Y(0.21), 0.76, 0.85, 'rbrown')
    for r in (0.30, 0.50):
        a, b = sorted((sx * 0.31, sx * 0.317))
        m.box(nm('HULL_strap'), a, b, Y(r + 0.02), Y(r - 0.02), 0.62, 0.84, 'rbrown')
        m.box(nm('HULL_buckle'), a, b, Y(r + 0.025), Y(r - 0.025), 0.68, 0.72, 'bare')
        m.box(nm('HULL_buckle'), *sorted((sx * 0.317, sx * 0.32)), Y(r + 0.025), Y(r - 0.025), 0.68, 0.72, 'bare')

# ---- the saddle (its top 0.85 where he sits, a lip at the back), its rails, the red side panels ---------------------
# the saddle's top along it (r, top): a hump at the back curving down into the seat, flat at 0.85 where he sits (0.66),
# rising to the tank; each span a convex piece of rounded section (its top narrower), so the curve and the dip stay
SADDLE = ((0.50, 0.88), (0.54, 0.935), (0.58, 0.925), (0.63, 0.865), (0.70, 0.85), (0.86, 0.85), (0.93, 0.862), (0.98, 0.885))
for (ra, za), (rb, zb) in zip(SADDLE, SADDLE[1:]):
    w = lambda r: 0.15 if r < 0.7 else 0.13
    m.solid(nm('HULL_seat'), [P(sx * x, r, z) for r, top in ((ra, za), (rb, zb)) for sx in (1, -1)
                              for x, z in ((w(r), 0.76), (w(r), top - 0.03), (w(r) * 0.68, top))], 'rbrown')
for sx in (1, -1):
    pipe(nm('HULL_subframe'), P(sx * 0.10, 0.30, 0.82), P(sx * 0.10, 0.98, 0.80), 0.016, 'gunmetal')
    pipe(nm('HULL_strut'), P(sx * 0.11, 0.90, 0.45), P(sx * 0.10, 0.60, 0.80), 0.016, 'gunmetal')
    a, b = sorted((sx * 0.10, sx * 0.125))
    m.solid(nm('HULL_panel'), [P(x, r, z) for x in (a, b) for r, z in ((0.70, 0.75), (0.97, 0.76), (0.93, 0.58), (0.75, 0.60))], 'rred')

# ---- the frame: the backbone under the tank, the down tube, the cradle under the engine ----------------------------
path('HULL_frame', [(0.0, 1.55, 0.97), (0.0, 1.00, 0.83)], 0.025, 'gunmetal')
path('HULL_frame', [(0.0, 1.55, 0.92), (0.0, 1.49, 0.55), (0.0, 1.45, 0.22)], 0.025, 'gunmetal')
for sx in (1, -1):
    path('HULL_frame', [(sx * 0.08, 1.45, 0.21), (sx * 0.08, 0.98, 0.20), (sx * 0.09, 0.90, 0.42), (sx * 0.09, 0.98, 0.80)],
         0.02, 'gunmetal')

# ---- the engine: crankcase, the round covers, the finned cylinder leaning forward, its head, carburettor, skid plate --
m.solid(nm('HULL_case'), [P(sx * 0.14, r, z) for sx in (1, -1) for r, z in
                          ((1.00, 0.30), (1.05, 0.22), (1.42, 0.22), (1.46, 0.40), (1.40, 0.52), (1.02, 0.52))], 'steel')
for sx in (1, -1):
    m.cyl(nm('HULL_cover'), P(sx * 0.15, 1.12, 0.40), 0.13, 0.04, 'plate', axis='X', sides=8)
    m.cyl(nm('HULL_cover'), P(sx * 0.15, 1.36, 0.36), 0.07, 0.03, 'plate', axis='X', sides=6)
m.solid(nm('HULL_cylinder'), [P(sx * 0.10, r, z) for sx in (1, -1) for r, z in ((1.18, 0.50), (1.42, 0.50), (1.24, 0.76), (1.47, 0.76))], 'steel')
for i, z in enumerate((0.56, 0.645, 0.73)):                             # the fins
    lean = (z - 0.50) * 0.20
    m.box(nm('HULL_fin'), -0.13, 0.13, Y(1.45 + lean), Y(1.16 + lean), z, z + 0.025, 'plate')
m.box(nm('HULL_head'), -0.12, 0.12, Y(1.48), Y(1.23), 0.76, 0.81, 'plate')
m.cyl(nm('HULL_carb'), P(0.0, 1.07, 0.66), 0.05, 0.22, 'gunmetal', axis='X', sides=6)
m.box(nm('HULL_skid'), -0.12, 0.12, Y(1.50), Y(0.98), 0.17, 0.20, 'steel')

# ---- the tank: faceted, red at the back and the top, yellow down its front; the filler cap -------------------------
def tank_ring(r, lo, hi, w):
    """The tank's section at `r`: its belly, its widest at the middle, its shoulders, its crown."""
    return [P(sx * x, r, z) for sx in (1, -1) for x, z in ((w * 0.8, lo), (w, (lo + hi) / 2), (w * 0.62, hi))] + [P(0.0, r, hi + 0.012)]


TANK = ((0.98, 0.82, 0.92, 0.10), (1.10, 0.80, 1.00, 0.15), (1.25, 0.79, 1.04, 0.17), (1.40, 0.81, 1.03, 0.16), (1.53, 0.86, 0.99, 0.11))
for (sa, sb), key in zip(zip(TANK, TANK[1:]), ('rred2', 'rred2', 'ryel', 'ryel')):
    m.solid(nm('HULL_tank'), tank_ring(*sa) + tank_ring(*sb), key)
m.cyl(nm('HULL_cap'), P(0.0, 1.20, 1.05), 0.04, 0.03, 'plate', sides=6)

# ---- the front: the fork, its clamps, the faceted fairing, the high mudguard, the handlebar, grips and hand guards ---
for sx in (1, -1):
    pipe(nm('HULL_stanchion'), P(sx * 0.17, 1.60, 1.10), P(sx * 0.17, 1.82, 0.62), 0.032, 'rocra')
    pipe(nm('HULL_slider'), P(sx * 0.17, 1.80, 0.68), P(sx * 0.17, 1.95, TYRE_R), 0.045, 'rred')
m.solid(nm('HULL_clamp'), [P(x, r, z) for x in (0.22, -0.22) for r, z in ((1.56, 1.06), (1.64, 1.06), (1.56, 1.11), (1.64, 1.11))], 'steel')
m.solid(nm('HULL_clamp'), [P(x, r, z) for x in (0.22, -0.22) for r, z in ((1.62, 0.92), (1.70, 0.92), (1.62, 0.96), (1.70, 0.96))], 'steel')
m.solid(nm('HULL_fairing'), [P(x, r, z) for x, r, z in
                             ((0.12, 1.71, 0.87), (-0.12, 1.71, 0.87), (0.17, 1.66, 1.10), (-0.17, 1.66, 1.10),
                              (0.14, 1.62, 1.22), (-0.14, 1.62, 1.22), (0.0, 1.79, 1.04), (0.0, 1.69, 1.20),
                              (0.10, 1.65, 0.89), (-0.10, 1.65, 0.89), (0.12, 1.58, 1.18), (-0.12, 1.58, 1.18))], 'rvivo')
m.solid(nm('HULL_facet'), [P(x, r, z) for x, r, z in
                           ((0.10, 1.745, 0.95), (-0.10, 1.745, 0.95), (0.10, 1.76, 1.02), (-0.10, 1.76, 1.02),
                            (0.0, 1.80, 1.00))], 'plate')
blade('HULL_fender', ((1.60, 0.88), (1.74, 0.92), (1.94, 0.89), (2.14, 0.82)), 0.085, 0.025, 'rred')
for sx in (1, -1):
    path('HULL_bar', [(sx * 0.08, 1.56, 1.11), (sx * 0.12, 1.50, 1.16), (sx * 0.30, 1.44, 1.17), (sx * 0.40, 1.40, 1.17)], 0.014, 'steel')
    m.box(nm('HULL_grip'), *sorted((sx * 0.40, sx * 0.52)), Y(1.435), Y(1.365), 1.14, 1.20, 'rubber')
    # the hand guards ahead of the grips, clear of the fingers wrapped round them
    m.solid(nm('HULL_guard'), [P(sx * x, r, z) for x, r, z in
                               ((0.34, 1.50, 1.11), (0.34, 1.50, 1.24), (0.53, 1.49, 1.12), (0.53, 1.49, 1.23),
                                (0.55, 1.43, 1.15), (0.55, 1.43, 1.20), (0.34, 1.53, 1.11), (0.53, 1.52, 1.23))], 'plate')
    # the footpegs, their tops 0.32 under his boots
    m.box(nm('HULL_peg'), *sorted((sx * 0.16, sx * 0.34)), Y(0.88), Y(0.80), 0.28, 0.32, 'steel')

# ---- the exhaust on the right: the header round the engine's front and under it, the silencer rising to the back ---
path('HULL_header', [(-0.08, 1.44, 0.60), (-0.12, 1.53, 0.45), (-0.14, 1.50, 0.24), (-0.16, 1.05, 0.20)], 0.028, 'steel')
pipe(nm('HULL_silencer'), P(-0.18, 1.02, 0.22), P(-0.21, 0.40, 0.45), 0.05, 'plate', r1=0.065, sides=8)
m.cyl(nm('HULL_mouth'), P(-0.21, 0.39, 0.45), 0.04, 0.012, 'gunmetal', axis='Y', sides=8)


# ---- the contract ------------------------------------------------------------------------------------------------
def deselect():
    for o in bpy.context.view_layer.objects:
        o.select_set(False)


def contract():
    """HULL (an empty at the origin, with the game's extras), the pieces under it, the two tyres joined round their
    axles, FX.exhaust; returns the objects to export."""
    hull = bpy.data.objects.new('HULL', None); m.c.objects.link(hull)
    running = {'travel': TRAVEL, 'tyres': [
        {'x': 0, 'y': TYRE_R, 'z': FRONT_R - R0, 'r': TYRE_R, 'w': W_FRONT},
        {'x': 0, 'y': TYRE_R, 'z': REAR_R - R0, 'r': TYRE_R, 'w': W_REAR}]}
    hull['budget'] = BUDGET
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
    parts = [o for o in m.c.objects if o.name.startswith('HULL_')]     # the body, one mesh
    deselect()
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    body = bpy.context.active_object
    body.name = body.data.name = 'HULL_body'
    # bare metal and red through the tank's and the fairing's paint, in patches cut small for a bike
    red_bare = lambda n1, n2: 'plate' if n1 < 0.38 else 'rvivo'          # the fairing: vivid red worn bare
    orda_armi.patches(body, 9, reach=2.5, cells=(0.16, 0.12), spacing=(0.12, 0.22), area=0.004, extra={'VC.rvivo': red_bare})
    body.parent = hull
    out.append(body)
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
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
    meshes = [o for o in objs if o.type == 'MESH']
    print('MOTO', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and ARGS[:1] in (['export'], ['prova']):
    main()
