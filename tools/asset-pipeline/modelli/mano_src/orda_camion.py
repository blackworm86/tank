"""The Horde's armoured truck, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on the
director's construction sheet references/concepts/orda_camion/orda_camion-c01.png (catalogo.toml orda_camion, step
m102): a rusted three-axle cargo truck, red and yellow over grey; its bed has low sideboards between posts and is walled
up higher with steel plates in grey, red and yellow; two exhaust stacks with perforated shields behind the cab, louvred
plates over the windscreen and the side windows, air filters and mirrors beside the cab, flared front fenders with
yellow edges, a grille with a bull bar, a bumper with spikes and a spiked plough in front.

Traced on the sheet's side, top and front views against its 0-7 m bar (89.7 px a metre; 7.05 m with the plough, 2.5 m
over the tyres; the front view is drawn 4 % smaller and is scaled up to the side's). The origin is on the ground at the
middle of the length (3.5 m from the rear). The sheet draws no gun, but the game's truck fires one (data/base/units.toml
unit.truck, weapon horde_r_mount): a machine gun with a yellow shield on a ring over the cab's roof, its trunnions high
enough (3.2 m) that the barrel clears the stacks at every heading and elevation. The bed is open on top: the six men it
carries (truck_men) ride there, on its floor.

Out: assets/models/orda_camion.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (extras:
budget, collision, running), TYRE.L/R.01 (front), .02 and .03 (the rear pair), TURRET (the ring and pedestal) with
GUN on the trunnions, FX.muzzle, FX.exhaust. Frame: Blender's, front -Y, x the truck's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_camion.py -- export | prova
`prova` writes the GLB to tools/asset-pipeline/out/modelli/orda_camion/ instead of assets/models/."""
import os, sys, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme, ruote, brucia, orda_armi
importlib.reload(forme); importlib.reload(ruote); importlib.reload(brucia); importlib.reload(orda_armi)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', 'orda_camion', 'orda_camion.glb') if ARGS[:1] == ['prova'] \
    else os.path.join(ROOT, 'assets', 'models', 'orda_camion.glb')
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
RIM_R = 0.28
RAIL = 1.97                      # the sideboards' top
BUDGET = 5000


def Y(r):
    return -(r - R0)


def P(x, r, h):
    return Vector((x, Y(r), h))


m = Model('ORDA_CAMION')


_n = [0]


def nm(prefix):
    """A fresh name under `prefix` (the contract joins the pieces by it)."""
    _n[0] += 1
    return '%s.%03d' % (prefix, _n[0])


def both(prefix, x0, x1, r0, r1, z0, z1, key):
    """A box on both sides, from x0 to x1 out of the middle."""
    for sx in (1, -1):
        m.box(nm(prefix), *sorted((sx * x0, sx * x1)), Y(r1), Y(r0), z0, z1, key)


def plate(prefix, x0, x1, outline, key):
    """A plate between x0 and x1 on the side outline [(r, z)], on both sides."""
    for sx in (1, -1):
        a, b = sorted((sx * x0, sx * x1))
        m.solid(nm(prefix), [tuple(P(x, r, z)) for x in (a, b) for r, z in outline], key)


def tube(name, a, b, key='steel', t=0.08):
    """A square tube `t` thick from `a` to `b` (points as P())."""
    d = (b - a); n = d.normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    return m.solid(name, [tuple(p + (su * u + sv * v) * t / 2) for p in (a, b) for su in (-1, 1) for sv in (-1, 1)], key)


def flare(prefix, axle, pts, x0, x1, t, key):
    """A band `t` wide outside the outline [(r, z)] round the axle, between x0 and x1, both sides."""
    c = Vector((axle, TYRE_R))
    for sx in (1, -1):
        a, b = sorted((sx * x0, sx * x1))
        for p, q in zip(pts, pts[1:]):
            p, q = Vector(p), Vector(q)
            po, qo = p + (p - c).normalized() * t, q + (q - c).normalized() * t
            m.solid(nm(prefix), [tuple(P(x, v.x, v.y)) for x in (a, b) for v in (p, q, po, qo)], key)


# ---- tyres (ruote, without the faces hidden against carcass and rim: six of them) ---------------------------------
for tag, r in AXLES:
    for sd, sx in (('L', 1), ('R', -1)):
        pre = 'TYRE_%s%s' % (sd, tag)
        ruote.tyre(m, lambda pre=pre: nm(pre), P(sx * TYRE_X, r, TYRE_R), sx, TYRE_R, TYRE_W, rim='plate', rim_r=RIM_R,
                   closed=False)

# ---- chassis, fuel tanks with their straps, the step under the cab, mudflaps ----------------------------------------
m.box(nm('HULL_chassis'), -0.50, 0.50, Y(6.40), Y(0.25), 0.85, BED, 'gunmetal')
for sx in (1, -1):
    m.cyl(nm('HULL_tank'), tuple(P(sx * 0.72, 3.50, 0.73)), 0.25, 0.90, 'steel', axis='Y', sides=8)
    for r in (3.50,):                                                     # the strap over the tank's top
        m.box(nm('HULL_strap'), *sorted((sx * 0.50, sx * 0.97)), Y(r + 0.025), Y(r - 0.025), 0.96, 0.99, 'gunmetal')
    m.box(nm('HULL_mudflap'), *sorted((sx * 0.86, sx * 1.22)), Y(0.46), Y(0.42), 0.35, 0.86, 'rubber')
both('HULL_step', 0.55, CAB + 0.04, 4.05, 4.92, 0.55, 0.95, 'plate')
both('HULL_tread', CAB + 0.04, CAB + 0.05, 4.10, 4.87, 0.74, 0.77, 'gunmetal')

# ---- the bed: floor, sideboards between posts, the plate walls over them, headboard and tail ------------------------
m.box(nm('HULL_bed'), -OUTER, OUTER, Y(3.75), Y(0.00), BED, FLOOR, 'plate')
m.box(nm('HULL_seam'), -0.02, 0.02, Y(3.62), Y(0.06), FLOOR, FLOOR + 0.004, 'gunmetal')
both('HULL_board', OUTER - 0.06, OUTER, 0.00, 3.75, FLOOR, RAIL, 'rgrey')      # grey, patched red and yellow (GREYBED)
for r in (0.18, 1.92, 3.62):
    both('HULL_post', OUTER, OUTER + 0.04, r - 0.04, r + 0.04, BED, RAIL + 0.05, 'gunmetal')
both('HULL_rail', OUTER - 0.07, OUTER + 0.03, 0.00, 3.75, RAIL, RAIL + 0.06, 'rbrown')
# the plate walls, each its own height and its top cut aslant, set in and out by turns
for i, (r0, r1, t0, t1, key) in enumerate(((0.05, 1.00, 2.66, 2.55, 'ryel'), (0.97, 1.80, 2.50, 2.62, 'rred2'),
                                           (1.77, 2.64, 2.68, 2.59, 'rgrey'), (2.61, 3.60, 2.56, 2.66, 'ryel'))):
    e = 0.012 * (i % 2)
    plate('HULL_wall', OUTER - 0.11 - e, OUTER - 0.05 - e, ((r0, RAIL + 0.03), (r0, t0), (r1, t1), (r1, RAIL + 0.03)), key)
m.box(nm('HULL_tail'), -OUTER, OUTER, Y(0.06), Y(0.00), FLOOR, RAIL, 'rgrey')
for i, (x0, x1, t0, t1, key) in enumerate(((-1.00, -0.33, 2.52, 2.62, 'ryel'), (-0.36, 0.36, 2.64, 2.56, 'rred2'),
                                           (0.33, 1.00, 2.50, 2.60, 'rgrey'))):
    e = 0.012 * (i % 2)
    m.solid(nm('HULL_tailwall'), [tuple(P(x, r, z)) for r in (0.08 + e, 0.14 + e) for x, z in
                                  ((x0, RAIL + 0.03), (x0, t0), (x1, t1), (x1, RAIL + 0.03))], key)
m.box(nm('HULL_headboard'), -OUTER, OUTER, Y(3.72), Y(3.62), FLOOR, WALL, 'plate')
both('HULL_stake', OUTER - 0.05, OUTER + 0.02, 3.62, 3.70, RAIL, 2.78, 'steel')
m.box(nm('HULL_rearbumper'), -1.00, 1.00, Y(0.08), Y(-0.08), 0.80, 1.00, 'steel')
both('HULL_taillight', 0.62, 0.86, -0.10, -0.08, 0.84, 0.96, 'rred')
both('HULL_indicator', 0.86, 0.98, -0.10, -0.08, 0.84, 0.96, 'rocra')

# ---- the cab: body leaning in to the roof, louvred plates on the windows and the windscreen, roof, mirrors ----------
CABP = ((0.82, 3.95, 0.95), (0.82, 4.95, 0.95), (0.82, 4.95, 2.00), (0.82, 3.95, 2.00), (0.78, 3.97, ROOF), (0.78, 4.70, ROOF))
m.solid(nm('HULL_cab'), [tuple(P(sx * x, r, z)) for sx in (1, -1) for x, r, z in CABP], 'rred2')
m.box(nm('HULL_roof'), -0.74, 0.74, Y(4.66), Y(4.00), ROOF - 0.015, ROOF + 0.002, 'ryel')   # flush: the gun's ring clears it
for sx in (1, -1):
    a, b = sorted((sx * 0.40, sx * 0.56))
    m.box(nm('HULL_rooflamp'), a, b, Y(4.68), Y(4.55), ROOF, ROOF + 0.10, 'gunmetal')
    m.box(nm('HULL_rooflens'), a, b, Y(4.69), Y(4.68), ROOF + 0.02, ROOF + 0.08, 'lens')
both('HULL_louvre', 0.815, 0.84, 4.12, 4.62, 2.05, 2.45, 'plate')
for z in (2.13, 2.25, 2.37):
    both('HULL_slat', 0.84, 0.85, 4.16, 4.58, z, z + 0.035, 'gunmetal')
both('HULL_seam', 0.82, 0.826, 4.79, 4.81, 1.05, 2.00, 'gunmetal')
both('HULL_handle', 0.82, 0.84, 4.60, 4.72, 1.78, 1.82, 'gunmetal')
WS0, WS1 = Vector((4.70, ROOF - 0.03)), Vector((4.95, 2.00))              # the windscreen's top and bottom (r, z)
WN = Vector((WS0.y - WS1.y, WS1.x - WS0.x)).normalized()                  # its outward normal (r, z)


def screen(t, x, e):
    """A point on the windscreen: `t` from its top, `x` across, `e` out of it."""
    q = WS0.lerp(WS1, t) + WN * e
    return tuple(P(x, q.x, q.y))


for sx in (1, -1):
    a, b = sorted((sx * 0.04, sx * 0.70))
    m.solid(nm('HULL_visor'), [screen(t, x, e) for t in (0.04, 0.96) for x in (a, b) for e in (0.0, 0.03)], 'plate')
    for t in (0.22, 0.46, 0.70):
        c, d = sorted((sx * 0.10, sx * 0.64))
        m.solid(nm('HULL_slat'), [screen(t + dt, x, e) for dt in (0.0, 0.08) for x in (c, d) for e in (0.03, 0.037)], 'gunmetal')
    m.cyl(nm('HULL_filter'), tuple(P(sx * 0.98, 5.00, 1.68)), 0.13, 0.60, 'steel', sides=8)
    m.cyl(nm('HULL_filtercap'), tuple(P(sx * 0.98, 5.00, 2.00)), 0.10, 0.04, 'gunmetal', sides=8)
    tube(nm('HULL_mirrorarm'), P(sx * 0.80, 4.86, 2.30), P(sx * 1.16, 4.86, 2.30), 'steel', 0.04)
    a, b = sorted((sx * 1.14, sx * 1.22))
    m.box(nm('HULL_mirror'), a, b, Y(4.89), Y(4.83), 2.05, 2.40, 'gunmetal')

# ---- the hood with its ridge and vents, the front fenders with yellow edges over the front tyres --------------------
HOOD = ((0.80, 4.95, 1.40), (0.80, 4.95, 2.00), (0.0, 4.95, 2.04), (0.55, 6.38, 1.40), (0.55, 6.38, 1.84), (0.0, 6.38, 1.88))
m.solid(nm('HULL_hood'), [tuple(P(sx * x, r, z)) for sx in (1, -1) for x, r, z in HOOD], 'rred2')
m.box(nm('HULL_nose'), -0.55, 0.55, Y(6.40), Y(4.95), 0.95, 1.40, 'gunmetal')   # under the hood, between the fenders
for i in range(3):                                                       # the vents in the hood's sides
    r = 5.30 + i * 0.14
    xs = 0.80 - (r - 4.95) / 1.43 * 0.25
    both('HULL_vent', xs - 0.01, xs + 0.005, r, r + 0.035, 1.48, 1.60, 'gunmetal')
FW = (5.63 - TYRE_R - 0.08, 5.63 + TYRE_R + 0.08)
plate('HULL_fender', 0.64, OUTER + 0.08, ((4.95, 0.95), (4.95, 1.40), (FW[0], 1.40), (FW[0], 0.95)), 'rred2')   # apart from the hood
plate('HULL_fender', 0.64, OUTER + 0.08, ((FW[0], ARCH_TOP), (FW[0], 1.40), (FW[1], 1.40), (FW[1], ARCH_TOP)), 'rred2')
plate('HULL_fender', 0.64, OUTER + 0.08, ((FW[1], 0.95), (FW[1], 1.40), (6.38, 1.36), (6.38, 0.95)), 'rred2')
# the rear tyres' fender under the bed, over both, with a grey lip outside them
both('HULL_rearfender', 0.80, 1.27, 0.48, 2.85, 1.14, 1.20, 'rred2')
both('HULL_fenderlip', 1.27, 1.30, 0.48, 2.85, 1.04, 1.20, 'plate')
flare('HULL_edge', 5.63, ((5.02, 0.95), (5.12, ARCH_TOP), (6.14, ARCH_TOP), (6.24, 0.95)), OUTER + 0.02, OUTER + 0.10, 0.06, 'rocra')

# ---- the front: grille and its frame, lamps, bull bar, bumper with spikes, the plough ------------------------------
m.box(nm('HULL_grille'), -0.47, 0.47, Y(6.43), Y(6.39), 0.85, 1.60, 'gunmetal')
for z in (0.95, 1.13, 1.31, 1.49):
    m.box(nm('HULL_slat'), -0.45, 0.45, Y(6.44), Y(6.43), z, z + 0.04, 'steel')
both('HULL_frame', 0.47, 0.53, 6.38, 6.44, 0.85, 1.64, 'steel')
m.box(nm('HULL_frame'), -0.53, 0.53, Y(6.44), Y(6.38), 1.60, 1.66, 'steel')
both('HULL_lampframe', 0.60, 1.00, 6.37, 6.40, 0.99, 1.23, 'rocra')
both('HULL_lamp', 0.65, 0.95, 6.40, 6.44, 1.04, 1.17, 'lens')
for sx in (1, -1):
    tube(nm('HULL_bullbar'), P(sx * 0.50, 6.64, 0.42), P(sx * 0.50, 6.64, 1.55), 'steel', 0.09)
m.box(nm('HULL_bumper'), -1.15, 1.15, Y(6.62), Y(6.40), 0.57, 0.82, 'steel')
for x in (-1.0, -0.55, 0.55, 1.0):                                       # the spikes hanging under the bumper
    m.solid(nm('HULL_spike'), [tuple(P(x + dx, 6.56 + dr, 0.60)) for dx in (-0.05, 0.05) for dr in (-0.05, 0.05)]
            + [tuple(P(x, 6.60, 0.30))], 'bare')
m.solid(nm('HULL_plough'), [tuple(P(x, r, h)) for x in (1.17, -1.17) for r, h in ((6.62, 0.86), (6.68, 0.86), (6.98, 0.40), (7.06, 0.40))], 'steel')
for sx in (1, -1):                                                        # the plough's arms to the bull bar
    tube(nm('HULL_ploughArm'), P(sx * 0.50, 6.64, 1.30), P(sx * 0.50, 6.90, 0.60), 'steel', 0.08)
for x, h in ((0.75, 0.55), (0.25, 0.55), (-0.25, 0.55), (-0.75, 0.55)):
    rr = 6.98 - (h - 0.40) / 0.46 * 0.30 + 0.06
    m.solid(nm('HULL_spike'), [tuple(P(x + dx, rr, h + dz)) for dx in (-0.06, 0.06) for dz in (-0.06, 0.06)]
            + [tuple(P(x, rr + 0.38, h))], 'bare')

# ---- the exhaust stacks with their perforated shields and bent tops ------------------------------------------------
for sx in (1, -1):
    m.cyl(nm('HULL_stack'), tuple(P(sx * STACK_X, STACK_R, (1.10 + STACK_TOP - 0.10) / 2)), 0.07, STACK_TOP - 1.20, 'gunmetal', sides=8)
    tube(nm('HULL_stacktop'), P(sx * STACK_X, STACK_R, STACK_TOP - 0.22), P(sx * STACK_X, STACK_R - 0.10, STACK_TOP - 0.08), 'gunmetal', 0.13)   # its top under the gun's lowest sweep
    m.cyl(nm('HULL_shield'), tuple(P(sx * STACK_X, STACK_R, 1.92)), 0.11, 0.95, 'plate', sides=8)
    for z in (1.75,):
        m.box(nm('HULL_hole'), *sorted((sx * (STACK_X + 0.105), sx * (STACK_X + 0.115))), Y(STACK_R + 0.03), Y(STACK_R - 0.03), z, z + 0.05, 'gunmetal')


# ---- the gun traced (orda_armi): turntable and cone on the roof, post and collar, the gun with its yellow shield ----------
orda_armi.gun(m, nm, P, MOUNT_R, ROOF + 0.025, TRUNNION, 1.56, mount='cone', shield=True)


def GREYBED(n1, n2):
    """The bed's grey plates: grey, patches of vivid red and yellow, bare plate."""
    return 'rvivo' if n1 > 0.66 else 'rocra' if n1 < 0.33 else 'plate' if n2 > 0.74 else 'rgrey'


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
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 3.6}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': [{'x': TYRE_X, 'y': TYRE_R, 'z': r - R0, 'r': TYRE_R, 'w': TYRE_W}
                                                              for _, r in AXLES]})
    out = [hull]
    for tag, r in AXLES:
        for sd, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), Vector((sx * TYRE_X, Y(r), TYRE_R)), hull)
            t['steer'] = 0; t['r'] = TYRE_R
            out.append(t)
    body = join('HULL_', 'HULL_body', Vector((0, 0, 0)), hull)
    import bmesh                                                          # the coordinator's «togli quelli del fondo del
    bm = bmesh.new(); bm.from_mesh(body.data)                             # cassone e delle facce nascoste»: every face
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.normal.z < -0.7], context='FACES')   # looking down: the camera
    bm.to_mesh(body.data); bm.free()                                      # is always above them
    orda_armi.patches(body, 23, cells=(0.65, 0.45), spacing=(0.9, 1.6), area=0.15, extra={'VC.rgrey': GREYBED})
    out.append(body)
    turret = empty('TURRET', P(0, MOUNT_R, ROOF), hull)
    bpy.context.view_layer.update()
    gun = empty('GUN', P(0, MOUNT_R, TRUNNION), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    out.append(join('TURRET_', 'TURRET_mount', P(0, MOUNT_R, ROOF), turret))      # one object each: fewer draws
    out.append(join('GUN_', 'GUN_body', P(0, MOUNT_R, TRUNNION), gun))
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
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
    meshes = [o for o in objs if o.type == 'MESH']
    print('CAMION', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and ARGS[:1] in (['export'], ['prova']):
    main()
