"""The Horde's technical, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on the director's
construction sheet references/concepts/orda_tecnica/orda_tecnica-c01.png (catalogo.toml orda_tecnica, step m101): a
rusted pickup turned gun truck, red with yellow and grey patches, flared wheel arches, steel plates with slits over the
windscreen and the side windows, a roll bar behind the cab, a bull bar, a bumper with spikes and a plough, a heavy
machine gun with a yellow shield on a pedestal in the wooden bed.

Traced on the sheet's side, top and front views at the sheet's own scale (112 px a metre on its 0-5 m bar, 5.2 m long,
as the catalogue). The origin is on the ground at the middle of the length (2.6 m from the rear). The sheet draws the
gun facing back; here it faces forward, as every turret at rest. Its trunnions stand higher than drawn (2.35 m, the
sheet 2.0), so the barrel clears the cab's roof at every heading and elevation; the shield rides on the gun (GUN), clear
of the pedestal (TURRET). The wheel wells are open: the body's outer side steps up over each tyre under its flare.

Out: assets/models/orda_tecnica.glb with the vehicle contract (src/presentation/vehicle_model.rs): HULL (extras:
budget, collision, running), TYRE.L/R.01 (front) and .02 (rear), TURRET (the turntable and pedestal) with GUN on the
trunnions, FX.muzzle, FX.exhaust. Frame: Blender's, front -Y, x the truck's left, metres.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_tecnica.py -- export | prova
`prova` writes the GLB to tools/asset-pipeline/out/modelli/orda_tecnica/ instead of assets/models/."""
import os, sys, json, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme, ruote, brucia, orda_armi
importlib.reload(forme); importlib.reload(ruote); importlib.reload(brucia); importlib.reload(orda_armi)
import bpy
from mathutils import Matrix, Vector
from forme import Model, tris, ROOT

ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', 'orda_tecnica', 'orda_tecnica.glb') if ARGS[:1] == ['prova'] \
    else os.path.join(ROOT, 'assets', 'models', 'orda_tecnica.glb')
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
RIM_R = 0.25
BUDGET = 5000
RAIL = 1.47                      # the bed walls' top
ROOF = 2.01                      # the cab's roof, 2 cm under the sheet's: the lowered gun clears it all round


def Y(r):
    return -(r - R0)


def P(x, r, h):
    return Vector((x, Y(r), h))


m = Model('ORDA_TECNICA')


_n = [0]


def nm(prefix):
    """A fresh name under `prefix` (the contract joins the pieces by it)."""
    _n[0] += 1
    return '%s.%03d' % (prefix, _n[0])


def tube(name, a, b, key='plate', t=0.08):
    """A square tube `t` thick from `a` to `b` (points as P())."""
    d = (b - a); n = d.normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    return m.solid(name, [tuple(p + (su * u + sv * v) * t / 2) for p in (a, b) for su in (-1, 1) for sv in (-1, 1)], key)


def plate(prefix, x0, x1, outline, key):
    """A plate between x0 and x1 on the side outline [(r, z)], on both sides."""
    for sx in (1, -1):
        a, b = sorted((sx * x0, sx * x1))
        m.solid(nm(prefix), [tuple(P(x, r, z)) for x in (a, b) for r, z in outline], key)


def flare(prefix, axle, pts, x0, x1, t, key):
    """A wheel arch's flare: a band `t` wide outside the outline [(r, z)] round the axle, between x0 and x1, both sides."""
    c = Vector((axle, TYRE_R))
    for sx in (1, -1):
        a, b = sorted((sx * x0, sx * x1))
        for p, q in zip(pts, pts[1:]):
            p, q = Vector(p), Vector(q)
            po, qo = p + (p - c).normalized() * t, q + (q - c).normalized() * t
            m.solid(nm(prefix), [tuple(P(x, v.x, v.y)) for x in (a, b) for v in (p, q, po, qo)], key)


def skin(prefix, x, outline, key):
    """A patch of colour a hair outside the side at |x|, on the outline [(r, z)], both sides."""
    plate(prefix, x, x + 0.008, outline, key)


# ---- the tyres (ruote: open sidewall, sunk rim, tread blocks) -------------------------------------------------------
for tag, r in (('01', FRONT_R), ('02', REAR_R)):
    for sd, sx in (('L', 1), ('R', -1)):
        pre = 'TYRE_%s%s' % (sd, tag)
        ruote.tyre(m, lambda pre=pre: nm(pre), P(sx * TYRE_X, r, TYRE_R), sx, TYRE_R, TYRE_W, rim='plate', rim_r=RIM_R, closed=False)

# ---- chassis, the bed's body between the wheels, its sides stepped up over the rear tyres, the flares ---------------
m.box(nm('HULL_chassis'), -0.50, 0.50, Y(4.62), Y(0.08), 0.42, 0.56, 'gunmetal')
m.box(nm('HULL_bedbody'), -IN, IN, Y(2.05), Y(0.05), 0.58, BED - 0.02, 'gunmetal')   # hidden but in the wells: dark, unpainted
m.box(nm('HULL_bedfloor'), -0.80, 0.80, Y(1.98), Y(0.10), BED - 0.02, BED, 'rbrown')
for i in range(1, 6):                                                    # the floor's planks
    x = -0.80 + i * 0.267
    m.box(nm('HULL_seam'), x - 0.012, x + 0.012, Y(1.98), Y(0.10), BED, BED + 0.004, 'gunmetal')
RW, FW = (REAR_R - TYRE_R - 0.04, REAR_R + TYRE_R + 0.04), (FRONT_R - TYRE_R - 0.04, FRONT_R + TYRE_R + 0.04)
plate('HULL_bedside', IN, OUTER, ((0.05, 0.60), (0.05, RAIL), (RW[0], RAIL), (RW[0], 0.60)), 'rred2')
plate('HULL_bedside', IN, OUTER, ((RW[0], ARCH_TOP), (RW[0], RAIL), (RW[1], RAIL), (RW[1], ARCH_TOP)), 'rred2')
plate('HULL_bedside', IN, OUTER, ((RW[1], 0.60), (RW[1], RAIL), (2.05, RAIL), (2.05, 0.60)), 'rred2')
plate('HULL_bedwall', 0.80, IN, ((0.10, BED), (0.10, RAIL), (2.00, RAIL), (2.00, BED)), 'rred2')
plate('HULL_rail', 0.79, 0.89, ((0.03, RAIL), (0.03, RAIL + 0.05), (2.06, RAIL + 0.05), (2.06, RAIL)), 'rgrey')
flare('HULL_flare', REAR_R, ((0.50, 0.66), (0.70, 1.04), (1.38, 1.04), (1.58, 0.66)), OUTER - 0.04, 1.06, 0.10, 'rred2')
m.box(nm('HULL_tailgate'), -0.80, 0.80, Y(0.10), Y(0.02), 0.60, RAIL, 'rred2')
m.box(nm('HULL_bedfront'), -0.80, 0.80, Y(2.05), Y(1.98), BED, RAIL, 'rred2')
m.box(nm('HULL_plate'), -0.18, 0.18, Y(0.02), Y(0.01), 0.70, 0.80, 'bare')
m.box(nm('HULL_gatepanel'), -0.60, 0.60, Y(0.02), Y(0.0), 0.78, 1.30, 'rred2')      # the tailgate's raised panel
m.box(nm('HULL_gatehandle'), -0.13, 0.13, Y(0.0), Y(-0.02), 1.34, 1.39, 'gunmetal')
for sx in (1, -1):                                                        # the lamps: red over orange
    a, b = sorted((sx * 0.70, sx * 0.86))
    m.box(nm('HULL_taillamp'), a, b, Y(0.03), Y(-0.01), 1.19, 1.32, 'rvivo')
    m.box(nm('HULL_indicator'), a, b, Y(0.03), Y(-0.01), 1.10, 1.18, 'rocra')
m.box(nm('HULL_rearbumper'), -0.92, 0.92, Y(0.04), Y(-0.10), 0.52, 0.70, 'steel')
tube(nm('HULL_exhaust'), P(-0.62, 0.70, 0.48), P(-0.62, -0.02, 0.48), 'gunmetal', 0.07)

# ---- the cab: lower body, the greenhouse, the plates with slits over windscreen and side windows, mirrors -----------
m.box(nm('HULL_cablow'), -OUTER + 0.02, OUTER - 0.02, Y(3.42), Y(2.05), 0.58, 1.45, 'rred2')
CAB = ((0.86, 2.05, 1.45), (0.86, 3.45, 1.45), (0.72, 2.12, ROOF), (0.72, 3.00, ROOF))
m.solid(nm('HULL_cab'), [tuple(P(sx * x, r, z)) for sx in (1, -1) for x, r, z in CAB], 'rred2')
m.box(nm('HULL_roof'), -0.66, 0.66, Y(2.95), Y(2.20), ROOF, ROOF + 0.02, 'rred')


def cab_x(z, e=0.0):
    """The cab's side at height z (it leans in from 0.86 at 1.45 to 0.72 at the roof), `e` outside it."""
    return 0.86 - (z - 1.45) / (ROOF - 1.45) * 0.14 + e


for sx in (1, -1):                                                        # the side windows' plates and their slits
    m.solid(nm('HULL_winplate'), [tuple(P(sx * cab_x(z, e), r, z)) for r in (2.30, 2.98) for z in (1.52, 1.94) for e in (0.0, 0.025)], 'plate')
    for z in (1.66, 1.78):
        m.solid(nm('HULL_slit'), [tuple(P(sx * cab_x(z + dz, e), r, z + dz)) for r in (2.42, 2.86) for dz in (0.0, 0.04) for e in (0.025, 0.032)], 'gunmetal')
    m.box(nm('HULL_seam'), *sorted((sx * 0.864, sx * 0.872)), Y(3.24), Y(3.21), 0.66, 1.45, 'gunmetal')  # the door's outline
    m.box(nm('HULL_seam'), *sorted((sx * 0.864, sx * 0.872)), Y(2.19), Y(2.16), 0.66, 1.45, 'gunmetal')
    m.box(nm('HULL_seam'), *sorted((sx * 0.864, sx * 0.872)), Y(3.24), Y(2.16), 0.66, 0.69, 'gunmetal')
    for z in (0.84, 1.24):                                                # its two hinges
        m.box(nm('HULL_hinge'), *sorted((sx * 0.864, sx * 0.885)), Y(3.27), Y(3.17), z, z + 0.09, 'gunmetal')
    m.box(nm('HULL_seam'), *sorted((sx * 0.70, sx * (OUTER + 0.006))), Y(2.07), Y(2.04), 0.60, RAIL, 'gunmetal')  # cab | bed
    m.box(nm('HULL_handle'), *sorted((sx * 0.864, sx * 0.885)), Y(2.40), Y(2.26), 1.30, 1.35, 'gunmetal')
    m.box(nm('HULL_step'), *sorted((sx * 0.84, sx * 0.95)), Y(3.38), Y(2.12), 0.52, 0.59, 'gunmetal')
    tube(nm('HULL_mirrorarm'), P(sx * 0.84, 3.28, 1.42), P(sx * 0.98, 3.26, 1.48), 'steel', 0.04)
    m.box(nm('HULL_mirror'), *sorted((sx * 0.95, sx * 1.04)), Y(3.30), Y(3.22), 1.38, 1.60, 'gunmetal')
WS0, WS1 = Vector((3.00, ROOF)), Vector((3.45, 1.45))                     # the windscreen's top and bottom (r, z)
WN = Vector((WS1.y - WS0.y, WS0.x - WS1.x)).normalized() * -1             # its outward normal in (r, z)
WN = WN if WN.x > 0 else -WN


def screen(t, x, e):
    """A point on the windscreen: `t` from its top, `x` across, `e` out of it."""
    q = WS0.lerp(WS1, t) + WN * e
    return tuple(P(x, q.x, q.y))


for sx in (1, -1):                                                        # the two visor plates; slits on the right one
    a, b = sorted((sx * 0.04, sx * 0.64))
    m.solid(nm('HULL_visor'), [screen(t, x, e) for t in (0.06, 0.94) for x in (a, b) for e in (0.0, 0.03)], 'plate')
    if sx < 0:
        for t in (0.22, 0.40, 0.58):
            m.solid(nm('HULL_slit'), [screen(t + dt, x, e) for dt in (0.0, 0.08) for x in (-0.14, -0.56) for e in (0.03, 0.036)], 'gunmetal')
    else:
        m.solid(nm('HULL_slit'), [screen(t, x, e) for t in (0.22, 0.62) for x in (0.14, 0.54) for e in (0.03, 0.036)], 'gunmetal')

# ---- the front: body between the wheels, sides over the front tyres, flares, the hood with its panel and scoop ------
m.solid(nm('HULL_frontbody'), [tuple(P(sx * IN, r, z)) for sx in (1, -1) for r, z in ((3.40, 0.58), (3.40, 1.40), (4.62, 0.58), (4.62, 1.28))], 'gunmetal')
plate('HULL_frontside', IN, OUTER, ((3.40, ARCH_TOP), (3.40, 1.40), (FW[1], 1.33), (FW[1], ARCH_TOP)), 'rred2')
plate('HULL_frontside', IN, OUTER, ((FW[1], 0.60), (FW[1], 1.33), (4.62, 1.30), (4.62, 0.60)), 'rred2')
flare('HULL_flare', FRONT_R, ((3.46, 0.66), (3.66, 1.04), (4.34, 1.04), (4.54, 0.66)), OUTER - 0.04, 1.06, 0.10, 'rred2')
m.solid(nm('HULL_hood'), [tuple(P(sx * x, r, z)) for sx in (1, -1) for x, r, z in
                          ((0.86, 3.42, 1.40), (0.86, 3.42, 1.48), (0.62, 4.62, 1.28), (0.62, 4.62, 1.35))], 'rred2')
m.solid(nm('HULL_panel'), [tuple(P(sx * x, r, z)) for sx in (1, -1) for x, r, z in
                           ((0.50, 3.70, 1.44), (0.50, 3.70, 1.48), (0.36, 4.40, 1.36), (0.36, 4.40, 1.39))], 'rred')
m.box(nm('HULL_scoop'), -0.25, 0.25, Y(3.80), Y(3.56), 1.43, 1.52, 'rred')
m.box(nm('HULL_scoopmouth'), -0.20, 0.20, Y(3.81), Y(3.80), 1.46, 1.50, 'gunmetal')
m.box(nm('HULL_grille'), -0.58, 0.58, Y(4.65), Y(4.61), 0.86, 1.18, 'gunmetal')
for z in (0.93, 1.02, 1.11):
    m.box(nm('HULL_slat'), -0.56, 0.56, Y(4.66), Y(4.65), z, z + 0.03, 'steel')
for sx in (1, -1):
    a, b = sorted((sx * 0.62, sx * 0.82))
    m.box(nm('HULL_headlamp'), a, b, Y(4.66), Y(4.61), 1.00, 1.11, 'lens')
    m.box(nm('HULL_indicator'), a, b, Y(4.66), Y(4.61), 0.89, 0.95, 'ryel')

# ---- the roll bar, the bull bar, the bumper with its spikes and plough ----------------------------------------------
for sx in (1, -1):
    tube(nm('HULL_rollbar'), P(sx * 0.72, 2.00, RAIL), P(sx * 0.72, 2.00, 1.98))
    tube(nm('HULL_brace'), P(sx * 0.66, 1.52, RAIL + 0.04), P(sx * 0.72, 1.98, 1.92))
    tube(nm('HULL_bullbar'), P(sx * 0.47, 4.74, 0.46), P(sx * 0.47, 4.74, 1.22), 'steel', 0.09)
tube(nm('HULL_rollbar'), P(0.76, 2.00, 1.98), P(-0.76, 2.00, 1.98))
tube(nm('HULL_bullbar'), P(0.62, 4.70, 1.10), P(-0.62, 4.70, 1.10), 'steel', 0.07)
m.box(nm('HULL_bumper'), -0.98, 0.98, Y(4.80), Y(4.62), 0.55, 0.80, 'steel')
for x, tip in ((-0.75, (4.98, 0.66)), (-0.30, (5.22, 0.30)), (0.30, (5.22, 0.30)), (0.75, (4.98, 0.66))):
    m.solid(nm('HULL_spike'), [tuple(P(x + dx, 4.80, 0.67 + dz)) for dx in (-0.06, 0.06) for dz in (-0.06, 0.06)]
            + [tuple(P(x, *tip))], 'bare')                               # the inner two long and down, the outer short


# ---- the gun traced (orda_armi): turntable and cone, post and collar, the gun with its yellow shield ------------------
orda_armi.gun(m, nm, P, MOUNT_R, FLOOR, TRUNNION, 1.56, mount='cone', shield=True)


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
    hull['budget'] = BUDGET
    hull['collision'] = {'radius': 2.8}
    hull['running'] = json.dumps({'travel': TRAVEL, 'tyres': tyres})
    out = [hull]
    for tag, r in (('01', FRONT_R), ('02', REAR_R)):
        for sd, sx in (('L', 1), ('R', -1)):
            t = join('TYRE_%s%s' % (sd, tag), 'TYRE.%s.%s' % (sd, tag), Vector((sx * TYRE_X, Y(r), TYRE_R)), hull)
            t['steer'] = 0; t['r'] = TYRE_R
            out.append(t)
    body = join('HULL_', 'HULL_body', Vector((0, 0, 0)), hull)
    orda_armi.patches(body, 23, cells=(0.42, 0.30), spacing=(0.36, 0.72))    # red, yellow, bare metal in slanting patches
    out.append(body)
    turret = empty('TURRET', P(0, MOUNT_R, FLOOR), hull)
    bpy.context.view_layer.update()
    gun = empty('GUN', P(0, MOUNT_R, TRUNNION), turret)
    bpy.context.view_layer.update()
    out += [turret, gun]
    out.append(join('TURRET_', 'TURRET_mount', P(0, MOUNT_R, FLOOR), turret))     # one object each: fewer draws
    out.append(join('GUN_', 'GUN_body', P(0, MOUNT_R, TRUNNION), gun))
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
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=OUT, export_format='GLB', use_selection=True, export_apply=True,
                              export_yup=True, export_extras=True, export_cameras=False, export_lights=False)
    meshes = [o for o in objs if o.type == 'MESH']
    print('TECNICA', tris(meshes), 'triangles,', len(meshes), 'pieces ->', os.path.relpath(OUT, ROOT))


if __name__ == '__main__' and ARGS[:1] in (['export'], ['prova']):
    main()
