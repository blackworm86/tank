"""The Horde's self-propelled howitzer, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on
the director's construction sheet references/concepts/orda_semovente/orda_semovente-c01.png (catalogo.toml
orda_semovente, step m104): an old tracked chassis, wide over its fenders, an open-topped shield of riveted scrap plates
over its back half, its cheeks closing in towards the gun; a fat howitzer with its two recuperators and a big muzzle
brake; boxes and a long silencer on each fender, hatches and a machine gun's ball on the glacis.

Traced on the sheet's side, top and rear views against its 0-7 m bar (70.71 px a metre; the rear view stands on the
side view's ground at its scale). The sheet draws it 3.9 m wide over the fenders, wider than the catalogue's 3.1 m:
the widths are the sheet's (design/procedura-veicoli.md: widths from the front or rear view). The origin is on the
ground at the middle of the road wheels. The colours are the Horde's rather than the drawing's: blood red worn to bare
metal, ochre and grey (the sheet's khaki reads as the player's tanks in play); the howitzer is the sheet's, long and
thick with its windowed brake (the coordinator, 2026-12-23). The wear is small irregular spots (orda_macchie.py). The shield turns on a ring under its middle (the game traverses the r_spg's
turret all the way round): its half length, 1.88 m, stays inside the fenders' 1.97 m when it turns.

Out: tools/asset-pipeline/modelli/mano/orda_semovente.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y,
x the vehicle's left, metres); costruisci.py with ricette/orda_semovente.toml joins them, keeps the gun, lays the
running gear and writes assets/models/orda_semovente.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_semovente.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, math, forme, orda_macchie as mimetica
importlib.reload(forme); importlib.reload(mimetica)  # orda_macchie.py, the Horde's own copy
import bpy
from forme import Model, tris, export, ROOT
from mathutils import Vector

m = Model('ORDA_SEMOVENTE')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'orda_semovente.glb')
WL = 1.30                      # the hull's half width between the tracks (the tracks 1.35-1.95)
W = 1.97                       # the fenders' outer half width
GUARD = 1.53                   # the fenders' underside, over the tracks' top run (1.49)
FENDER = 1.66
DECK = 2.20
RING = 2.22                    # the shield's floor
SX, SXT, T = 1.62, 1.40, 0.16  # the shield's half width at its foot and at its top (its plates lean in), their thickness
SH_REAR, SH_CHEEK, SH_FRONT = -3.35, -0.85, 0.40
TOP_REAR, TOP_FRONT, TOP_NOSE = 3.22, 3.63, 3.50
TRUN = (0.58, 2.93)            # the trunnions: along, up, just inside the mantlet's face (0.62)
REAR, NOSE = -3.45, 3.25
_n = [0]


def nm(prefix):
    _n[0] += 1
    return '%s.%03d' % (prefix, _n[0])


def B(x, z, h):
    """The game's along (z forward) and up in Blender's frame."""
    return (x, -z, h)


def box(name, x0, x1, z0, z1, h0, h1, key):
    m.box(name, x0, x1, -z1, -z0, h0, h1, key)


def both(name, x0, x1, z0, z1, h0, h1, key):
    for s, sx in (('L', 1), ('R', -1)):
        box('%s.%s' % (name, s), *sorted((sx * x0, sx * x1)), z0, z1, h0, h1, key)


def side(name, x0, x1, outline, key):
    """A plate standing across x0..x1 (both sides) with the side view's `outline` (along, up)."""
    for s, sx in (('L', 1), ('R', -1)):
        m.solid('%s.%s' % (name, s), [B(sx * x, z, h) for x in (x0, x1) for z, h in outline], key)


def rod(name, z0, z1, x, h, r, key, sides=8):
    """A round piece along the vehicle from z0 to z1, its axis at x, h."""
    m.lathe(name, [(-z0, r), (-z1, r)], key, centre=(x, h), sides=sides)


def join(prefix, name):
    """The pieces whose names start with `prefix` joined into one called `name` (fewer draws, one paint)."""
    objs = [o for o in m.objs if o.name.startswith(prefix)]
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    keep = [o for o in m.objs if o not in objs]
    if len(objs) > 1:
        bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    o.name = o.data.name = name
    m.objs[:] = keep + [o]
    return o


# ---- HULL: the lower hull between the tracks (dark brown, as the sheet's running gear behind the wheels), the upper hull with its glacis and the driver's hump, the fenders ----
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR + 0.10, 0.95), (-3.00, 0.55), (2.55, 0.55), (NOSE, 1.05),
                                                  (NOSE, GUARD), (REAR + 0.10, GUARD))], 'rbrown', mirror=True)
m.solid('HULL_upper', [B(WL, z, h) for z, h in ((REAR, GUARD), (REAR, 2.05), (REAR + 0.15, DECK), (2.00, DECK),
                                                  (2.45, 2.12), (3.15, 1.72), (NOSE, GUARD))], 'rred2', mirror=True)
side('HULL_fender', WL, W, ((-3.55, 1.50), (-3.42, FENDER), (3.08, FENDER), (3.32, 1.50), (3.20, GUARD),
                            (-3.40, GUARD)), 'rred2')
# the fenders' boxes and their lids, the silencers with their bands and their pipes
for z0, z1, h1, key in ((-0.80, 0.78, 2.03, 'rbrown'), (1.25, 2.36, 1.95, 'rgrey')):
    both(nm('HULL_box'), 1.42, 1.90, z0, z1, FENDER, h1, key)
    both(nm('HULL_lid'), 1.40, 1.92, z0 - 0.02, z1 + 0.02, h1, h1 + 0.05, 'gunmetal')
for s, sx in (('L', 1), ('R', -1)):
    rod('HULL_silencer.' + s, -2.70, -1.30, sx * 1.72, 1.86, 0.14, 'rbrown', sides=6)
    for i, z in enumerate((-2.45, -1.55)):
        rod('HULL_band%d.%s' % (i, s), z - 0.04, z + 0.04, sx * 1.72, 1.86, 0.16, 'gunmetal', sides=6)
    rod('HULL_pipe.' + s, -3.05, -2.70, sx * 1.72, 1.80, 0.06, 'gunmetal', sides=6)
    rod('HULL_pipe2.' + s, -1.30, -1.05, sx * 1.55, 1.86, 0.06, 'gunmetal', sides=6)
# the glacis: a square plate and an octagonal hatch each side, the handle, the machine gun's ball and its barrel
both('HULL_plate', 0.52, 0.96, 0.60, 1.00, DECK, DECK + 0.03, 'plate')
m.cyl('HULL_hatch', B(0.68, 1.58, DECK + 0.02), 0.34, 0.05, 'plate', sides=8)
m.cyl('HULL_hatch2', B(-0.66, 1.55, DECK + 0.02), 0.32, 0.05, 'plate', sides=8)
box('HULL_handle', 0.62, 0.78, 2.12, 2.36, 2.10, 2.20, 'gunmetal')
m.cyl('HULL_ball', B(-0.75, 2.58, 2.00), 0.18, 0.22, 'rgrey', sides=8)
rod('HULL_mg', 2.68, 3.05, -0.75, 2.02, 0.03, 'gunmetal', sides=4)
both('HULL_tie', 1.58, 1.88, 3.10, 3.20, FENDER, FENDER + 0.04, 'gunmetal')
# the back plate: the long silencer across it, its pipe curving out and up at its right end, the door, the tow lugs
def tube(name, path, r, key, sides=6):
    """A pipe along `path` (game points: x, along, up), its rings square to the bends, both ends closed."""
    import bmesh
    pts = [Vector(B(*p)) for p in path]
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        u = t.cross(Vector((0, 1, 0)))
        if u.length < 1e-3:
            u = t.cross(Vector((0, 0, 1)))
        u.normalize(); v = t.cross(u).normalized()
        rings.append([bm.verts.new(p + (u * math.cos(2 * math.pi * k / sides) + v * math.sin(2 * math.pi * k / sides)) * r)
                      for k in range(sides)])
    for a, b in zip(rings, rings[1:]):
        for k in range(sides):
            bm.faces.new((a[k], a[(k + 1) % sides], b[(k + 1) % sides], b[k]))
    bm.faces.new(rings[0][::-1]); bm.faces.new(rings[-1])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return m.add(name, bm, key)


MZ, MH = REAR - 0.17, 1.66                                          # the silencer's axis behind the back plate
tube('HULL_muffler', [(0.95, MZ, MH), (-0.62, MZ, MH)], 0.13, 'rbrown', sides=8)
for i, x in enumerate((0.70, -0.30)):
    tube('HULL_mband%d' % i, [(x + 0.04, MZ, MH), (x - 0.04, MZ, MH)], 0.15, 'gunmetal', sides=8)
tube('HULL_upipe', [(-0.60, MZ, MH), (-0.74, MZ, MH + 0.02), (-0.84, MZ, MH + 0.12), (-0.86, MZ, MH + 0.36),
                    (-0.84, MZ - 0.06, MH + 0.47), (-0.78, MZ - 0.16, MH + 0.50)], 0.055, 'gunmetal')
box('HULL_door', 0.45, 0.85, REAR - 0.03, REAR, 1.05, 1.45, 'plate')
both('HULL_lug', 0.15, 0.32, REAR - 0.10, REAR, 0.75, 0.95, 'gunmetal')

# ---- TURRET: the open shield of tall plates leaning in, its cheeks closing round the gun to the front plate and the
# mantlet, its foot leaning in again down onto the hull (the sheet's rear view), so it sits on the deck and does not
# float over the fenders; on the plates, scrap plates laid over each other with big bolts, one big yellow and one of bare
# grey plate a side (the coordinator, 2026-12-23); the back open in the middle as the sheet draws it; inside, seen from
# above, the breech on its cradle and pedestal, the seats, the ammunition ----------------------------------------------
def frame(outer):
    """The four game points `outer` in Blender's frame and their face's outward normal (away from the shield's middle)."""
    pts = [Vector(B(*p)) for p in outer]
    n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalized()
    mid = sum(pts, Vector()) / 4
    if n.dot(Vector((0.0, 1.48, mid.z)) - mid) > 0:
        n = -n
    return pts, n


def plate(name, outer, key):
    """A plate `T` thick behind the four game points `outer` (its outside face), thickened toward the middle line."""
    pts, n = frame(outer)
    m.solid(name, [tuple(p) for p in pts] + [tuple(p - n * T) for p in pts], key)


def patch(name, outer, u0, u1, v0, v1, lift, thick, key):
    """A plate laid on the face `outer`: u along its foot from its first point, v up from the foot; `lift` off the face."""
    pts, n = frame(outer)

    def at(u, v):
        return pts[0].lerp(pts[1], u).lerp(pts[3].lerp(pts[2], u), v)
    base = [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)]
    m.solid(name, [tuple(p + n * lift) for p in base] + [tuple(p + n * (lift + thick)) for p in base], key)


def bolts(name, outer, u0, u1, v, count, lift, size=0.10):
    """`count` big bolt heads in a row at height v between u0 and u1, standing on a plate whose face is `lift` out."""
    pts, _ = frame(outer)
    du, dv = size / 2 / (pts[1] - pts[0]).length, size / 2 / (pts[3] - pts[0]).length
    for i in range(count):
        u = u0 + (u1 - u0) * (i / (count - 1) if count > 1 else 0.5)
        patch(nm(name), outer, u - du, u + du, v - dv, v + dv, lift, 0.05, 'gunmetal')


L1, L2, TH = 0.012, 0.050, 0.035                    # the first plates' lift, the overlapping ones', their thickness
FOOT_X, FOOT_H = 1.26, 2.04                         # the leaning foot's lower edge, inside the hull's side and deck
for s, sx in (('L', 1), ('R', -1)):
    wall = [(sx * SX, SH_REAR, RING), (sx * SX, SH_CHEEK, RING), (sx * SXT, SH_CHEEK, TOP_FRONT), (sx * SXT, SH_REAR, TOP_REAR)]
    cheek = [(sx * SX, SH_CHEEK, RING), (sx * 0.66, SH_FRONT, RING), (sx * 0.56, SH_FRONT - 0.08, TOP_NOSE),
             (sx * SXT, SH_CHEEK, TOP_FRONT)]
    plate('TURRET_wall.' + s, wall, 'rred2')
    plate('TURRET_cheek.' + s, cheek, 'rred2')
    plate('TURRET_foot.' + s, [(sx * FOOT_X, SH_REAR + 0.05, FOOT_H), (sx * FOOT_X, SH_CHEEK, FOOT_H),
                               (sx * SX, SH_CHEEK, RING), (sx * SX, SH_REAR + 0.05, RING)], 'rred2')
    plate('TURRET_cfoot.' + s, [(sx * FOOT_X, SH_CHEEK, FOOT_H), (sx * 0.62, SH_FRONT - 0.06, 2.14),
                                (sx * 0.66, SH_FRONT, RING), (sx * SX, SH_CHEEK, RING)], 'rred2')
    # the wall's scrap plates: a worn red one at the back, the big yellow and the bare grey laid over it and each other
    # (u0, u1, v0, v1, lift): each plate laid over another stands a plate's thickness higher, so none flickers
    if sx > 0:
        red, yel, grey = (0.02, 0.46, 0.04, 0.60, L1), (0.42, 0.93, 0.05, 0.58, L2), (0.18, 0.62, 0.60, 0.95, L2)
    else:
        red, yel, grey = (0.02, 0.46, 0.04, 0.55, L1), (0.40, 0.93, 0.05, 0.62, L2), (0.08, 0.46, 0.57, 0.95, L2 + TH)
    for name, (u0, u1, v0, v1, lift), key in (('slab', red, 'rred2'), ('yellow', yel, 'rocra'), ('grey', grey, 'plate')):
        patch('TURRET_%s.%s' % (name, s), wall, u0, u1, v0, v1, lift, TH, key)
    bolts('TURRET_bolt', wall, yel[0] + 0.04, yel[1] - 0.04, yel[3] - 0.07, 4, yel[4] + TH, 0.09)
    bolts('TURRET_bolt', wall, yel[0] + 0.04, yel[1] - 0.04, yel[2] + 0.08, 3, yel[4] + TH, 0.09)
    bolts('TURRET_bolt', wall, grey[0] + 0.04, grey[1] - 0.04, grey[3] - 0.08, 3, grey[4] + TH, 0.09)
    # the cheek's plate with its bolts; the left cheek's vision slit
    patch('TURRET_cslab.' + s, cheek, 0.10, 0.72, 0.06, 0.55, L1, TH, 'rred2')
    bolts('TURRET_bolt', cheek, 0.16, 0.66, 0.49, 3, L1 + TH)
    if sx > 0:
        patch('TURRET_slit', cheek, 0.60, 0.68, 0.62, 0.86, 0.004, 0.012, 'gunmetal')
front = [(0.66, SH_FRONT, RING), (-0.66, SH_FRONT, RING), (-0.56, SH_FRONT - 0.08, TOP_NOSE), (0.56, SH_FRONT - 0.08, TOP_NOSE)]
plate('TURRET_front', front, 'rred2')
for u0 in (0.02, 0.86):                                # the two straps beside the gun, as the sheet's front view
    patch(nm('TURRET_strap'), front, u0, u0 + 0.12, 0.03, 0.97, L1, TH, 'rgrey')
    bolts('TURRET_bolt', front, u0 + 0.06, u0 + 0.06, 0.12, 1, L1 + TH)
    bolts('TURRET_bolt', front, u0 + 0.06, u0 + 0.06, 0.88, 1, L1 + TH)
# the back: low across the middle, tall at each side, open between them over the breech
plate('TURRET_back', [(-SX, SH_REAR, RING), (SX, SH_REAR, RING), (SX - 0.03, SH_REAR, 2.62), (-SX + 0.03, SH_REAR, 2.62)],
      'rred2')
for s, sx in (('L', 1), ('R', -1)):
    back = [(sx * 0.80, SH_REAR, RING), (sx * SX, SH_REAR, RING), (sx * SXT, SH_REAR, TOP_REAR), (sx * 0.80, SH_REAR, TOP_REAR)]
    plate('TURRET_bside.' + s, back, 'rred2')
    bolts('TURRET_bolt', back, 0.15, 0.85, 0.90, 3, 0.0)
# the mantlet on the front plate, the collar standing out of it round the gun's sleeve: the sleeve runs into it, so no
# gap shows before the gun's root at any elevation (rule M8's cut, as on our tanks)
m.solid('TURRET_mantlet', [B(x, z, h) for x in (0.44, -0.44) for z, h in ((0.30, 2.50), (0.30, 3.38), (0.62, 2.60),
                                                                           (0.62, 3.28))], 'steel')
m.cyl('TURRET_collar', B(0, 0.73, TRUN[1]), 0.30, 0.26, 'gunmetal', axis='Y', sides=10)
# inside: the breech and its cradle on the pedestal, light against the floor so they read from above
box('TURRET_breech', -0.30, 0.30, -1.60, 0.30, 2.74, 3.12, 'steel')
box('TURRET_block', -0.36, 0.36, -1.85, -1.60, 2.70, 3.16, 'plate')
box('TURRET_cradle', -0.42, 0.42, -0.70, 0.30, 2.58, 2.74, 'gunmetal')
box('TURRET_pedestal', -0.34, 0.34, -0.95, -0.20, RING, 2.58, 'gunmetal')
box('TURRET_ammo', -1.30, -0.75, -3.10, -2.20, RING, 2.70, 'rbrown')
box('TURRET_rack', 0.75, 1.30, -3.10, -2.40, RING, 2.55, 'rgrey')
box('TURRET_seat', 0.70, 1.15, -1.60, -1.10, RING, 2.60, 'plate')
box('TURRET_seat2', -1.15, -0.70, -1.60, -1.10, RING, 2.60, 'plate')

# ---- GUN: the howitzer, its sleeve, the two recuperators held by a band clear of the mantlet, the muzzle brake ------
# long as the sheet draws it (the coordinator, 2026-12-23), thick as the sheet's: the sleeve, the barrel, the brake
m.lathe('GUN_barrel', [(-0.40, 0.20), (-1.62, 0.20), (-1.62, 0.14), (-3.45, 0.14), (-3.45, 0.22), (-4.10, 0.22)],
        'steel', centre=(0.0, TRUN[1]), sides=8)
box('GUN_band', -0.27, 0.27, 1.25, 1.36, TRUN[1] - 0.42, TRUN[1] + 0.48, 'gunmetal')
rod('GUN_recup.U', 1.06, 1.55, 0.0, TRUN[1] + 0.38, 0.11, 'gunmetal', sides=6)
rod('GUN_recup.D', 1.06, 1.60, 0.0, TRUN[1] - 0.32, 0.10, 'gunmetal', sides=6)
for z0 in (3.55, 3.82):
    box('GUN_window%d' % int(z0 * 100), -0.225, 0.225, z0, z0 + 0.18, TRUN[1] - 0.09, TRUN[1] + 0.09, 'gunmetal')

# ---- the paint: one hull and one shield, the Horde's patches small with broken edges -----------------------------
body = join('HULL_', 'HULL_body')
tur = join('TURRET_', 'TURRET_body')
gun = join('GUN_', 'GUN_body')
# the paint: the body's ground, then small irregular spots laid on the faces (orda_macchie.py, a copy of our vehicles' mimetica.py), bare
# plate and grey rust, then fewer yellow; the faces under them are not cut
HULL_GROUND, TURRET_GROUND = 'rvivo', 'rvivo'
mimetica.RADIUS = (0.12, 0.28)
mimetica.DENSITY = 1.2
for o, ground, sd in ((body, HULL_GROUND, 41), (tur, TURRET_GROUND, 43)):
    mimetica.dipingi(o, seed=sd, keys=('VC.rred2',), ground=ground, colours=('plate', 'rgrey'))
    mimetica.LIFT = 0.0045
    mimetica.dipingi(o, seed=sd + 1, keys=('VC.' + ground,), fine=2.5, colours=('rocra', 'rred'))
    mimetica.LIFT = 0.006

print('ORDA_SEMOVENTE', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli', {o.name: tris([o]) for o in m.objs},
      {o.name: len(o.data.materials) for o in m.objs})
if 'export' in sys.argv:
    export(m, OUT)
