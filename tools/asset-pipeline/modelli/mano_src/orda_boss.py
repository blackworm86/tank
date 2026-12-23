"""The Horde boss's tank, by hand (2026-12-21, retraced 2026-12-22 by design/procedura-veicoli.md), on the director's
construction sheet references/concepts/orda_boss/orda_boss-c01.png (catalogo.toml orda_boss, step m105): a huge tank
in dark red with broad yellow and black hazard stripes, worn to grey and bare metal; a wide faceted turret with the
commander's cupola, a long gun with a muzzle brake; three armour panels hung over the front of each track, stowage
boxes on the rear fenders, the engine deck's grilles, two exhaust stacks with perforated guards on the back plate; a
dozer blade on two arms with spikes and teeth, painted with a grinning face.

Traced on the sheet's side, top and rear views at the catalogue's length (9.0 m from the stacks to the blade's toe:
the sheet's 0-9 m bar draws it 10.4 m, so every reading is scaled by 0.8655 = 56.0 / 64.7 px a metre, as the first
version did). The origin is on the ground at the middle of the road wheels. The stacks stop at 2.1 m, under the gun
held level over the back (rules M2-M3). The colours are the sheet's; the grey and bare patches over the red are small
and their edges broken (the coordinator, 2026-12-22), the hazard stripes cut where the sheet draws them.

Out: tools/asset-pipeline/modelli/mano/orda_boss.glb, pieces HULL_*, TURRET_*, GUN_* in Blender's frame (front -Y, x
the tank's left, metres); costruisci.py with ricette/orda_boss.toml joins them, keeps the gun, lays the running gear
and writes assets/models/orda_boss.glb.
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/mano_src/orda_boss.py -- export"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import importlib, forme, orda_macchie as mimetica
importlib.reload(forme); importlib.reload(mimetica)  # orda_macchie.py, the Horde's own copy
import math
import bpy, bmesh
from forme import Model, tris, export, ROOT
from mathutils import Vector

m = Model('ORDA_BOSS')
OUT = os.path.join(ROOT, 'tools', 'asset-pipeline', 'modelli', 'mano', 'orda_boss.glb')
WL = 1.10                      # the hull's half width between the tracks (the tracks 1.16-1.83)
W = 1.95                       # the fenders' outer half width
GUARD = 1.38                   # the fenders' underside, over the tracks' top run (1.35)
FENDER = 1.57
DECK = 2.06
RING = 2.08                    # the turret's floor
ROOF = 2.93
TRUN = (1.88, 2.47)            # the trunnions: along, up, just inside the mantlet's face (1.91)
REAR, NOSE = -3.62, 3.12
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


def spike(name, base, tip, key='bare', r=0.06):
    """A four-sided spike from `base` to `tip` (game points: x, along, up)."""
    a, b = Vector(B(*base)), Vector(B(*tip))
    n = (b - a).normalized()
    u = n.cross(Vector((0, 0, 1)))
    if u.length < 1e-3:
        u = n.cross(Vector((1, 0, 0)))
    u.normalize(); v = n.cross(u).normalized()
    m.solid(name, [tuple(a + (su * u + sv * v) * r) for su in (-1, 1) for sv in (-1, 1)] + [tuple(b)], key)


def tube(name, path, r, key, sides=6):
    """A pipe along `path` (game points: x, along, up), its rings square to the bends, both ends closed."""
    pts = [Vector(B(*p)) for p in path]
    bm = bmesh.new()
    rings = []
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        u = t.cross(Vector((1, 0, 0)))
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


# the blade's front face, unrolled: across x, and s metres down from its top edge; the upright plate then the foot
BLADE = (((4.08, 1.61), (4.20, 0.90)), ((4.20, 0.90), (4.76, 0.24)))
_L = [math.dist(a, b) for a, b in BLADE]


def _on_blade(x, s, lift):
    """The point of the blade's face `s` down from its top at `x`, lifted off it along its normal."""
    k = 0 if s <= _L[0] else 1
    (z0, h0), (z1, h1) = BLADE[k]
    t = (s - (0 if k == 0 else _L[0])) / _L[k]
    z, h = z0 + (z1 - z0) * t, h0 + (h1 - h0) * t
    nz, nh = (h0 - h1) / _L[k], (z1 - z0) / _L[k]                 # out of the face: forward and up
    return B(x, z + nz * lift, h + nh * lift)


def _clip_s(poly, s0, keep_below):
    out = []
    for i, p in enumerate(poly):
        q = poly[(i + 1) % len(poly)]
        ip, iq = (p[1] >= s0) == keep_below, (q[1] >= s0) == keep_below
        if ip:
            out.append(p)
        if ip != iq:
            t = (s0 - p[1]) / (q[1] - p[1])
            out.append((p[0] + (q[0] - p[0]) * t, s0))
    return out


def decal(name, poly, key, lift):
    """A flat painted shape on the blade's face (x, s outline), folded over the bend between plate and foot."""
    bm = bmesh.new()
    for part in (_clip_s(poly, _L[0], False), _clip_s(poly, _L[0], True)):
        if len(part) >= 3:
            bm.faces.new([bm.verts.new(_on_blade(x, s, lift)) for x, s in part])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    for f in bm.faces:                                          # facing out of the blade
        c = f.calc_center_median()
        if f.normal.dot(Vector((0, -1, 0.3))) < 0:
            f.normal_flip()
    return m.add(name, bm, key)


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


def stripes(o, normal, bands, where, base='VC.rred2', cut_where=None):
    """The hazard stripes: the faces of `base` cut at each band's edges along `normal` (Blender's frame), then those
    whose middle passes `where(c)` and lies in a band take its colour. `bands`: (d0, d1, key). Only the faces whose
    middle passes `cut_where(c)` (default `where`) are cut, so a long side plate is cut although its middle is behind."""
    me = o.data
    names = [mt.name for mt in me.materials]
    if base not in names:
        return
    bi = names.index(base)
    no = Vector(normal).normalized()
    bm = bmesh.new(); bm.from_mesh(me)
    for d in sorted({d for b in bands for d in b[:2]}):
        fs = [f for f in bm.faces if f.material_index == bi
              and min(v.co.dot(no) for v in f.verts) < d - 1e-4 and max(v.co.dot(no) for v in f.verts) > d + 1e-4
              and (cut_where or where)(f.calc_center_median())]
        if fs:
            bmesh.ops.bisect_plane(bm, geom=fs + list({e for f in fs for e in f.edges}) + list({v for f in fs for v in f.verts}),
                                   plane_co=no * d, plane_no=no)
    for f in bm.faces:
        if f.material_index != bi:
            continue
        c = f.calc_center_median()
        if not where(c):
            continue
        d = c.dot(no)
        for d0, d1, key in bands:
            if d0 <= d < d1:
                nmk = 'VC.' + key
                if nmk not in names:
                    me.materials.append(forme.mat(key)); names.append(nmk)
                f.material_index = names.index(nmk)
                break
    bm.to_mesh(me); bm.free()


# ---- HULL: the lower hull between the tracks (dark brown, as the sheet's running gear behind the wheels), the upper hull and its glacis, the fenders, the skirts --------------
m.solid('HULL_lower', [B(WL, z, h) for z, h in ((REAR + 0.08, 1.05), (-3.20, 0.52), (2.60, 0.52), (NOSE + 0.10, 1.08),
                                                  (NOSE + 0.10, GUARD), (REAR + 0.08, GUARD))], 'rbrown', mirror=True)
m.solid('HULL_upper', [B(WL, z, h) for z, h in ((REAR, GUARD), (REAR, 1.96), (REAR + 0.20, DECK), (2.33, DECK),
                                                  (2.74, 1.76), (NOSE, 1.62), (NOSE, GUARD))], 'rred2', mirror=True)
side('HULL_fender', WL, W, ((-3.42, 1.30), (-3.30, FENDER), (3.38, FENDER), (3.64, 1.36), (3.40, GUARD),
                            (-3.30, GUARD)), 'rred2')
# the three armour panels over the front of each track, their bolts' strip along the top
for z0, z1 in ((-0.69, 0.76), (0.80, 1.95), (1.99, 2.82)):
    side(nm('HULL_panel'), W, W + 0.05, ((z0, FENDER), (z1, FENDER), (z1, 1.00), (z1 - 0.10, 0.92), (z0 + 0.08, 0.92),
                                          (z0, 1.00)), 'rred2')
both('HULL_strip', W + 0.05, W + 0.07, -0.69, 2.82, 1.44, 1.50, 'gunmetal')
# the rear fenders' boxes and lids, the lamps on the front fenders
for z0, z1, key in ((-2.81, -2.12, 'rbrown'), (-1.73, -0.82, 'rbrown')):
    both(nm('HULL_box'), 1.21, 1.82, z0, z1, FENDER, 1.92, key)
    both(nm('HULL_lid'), 1.19, 1.84, z0 - 0.02, z1 + 0.02, 1.92, 1.97, 'plate')
both('HULL_lamp', 1.45, 1.70, 2.95, 3.12, FENDER, 1.74, 'lens')
# the engine deck's grilles of slats, the rear plate's guarded stacks (to 2.1 m), its plates and the tow bar
for i in range(5):
    both(nm('HULL_slat'), 0.13, 0.82, -3.00 + i * 0.16, -2.94 + i * 0.16, DECK - 0.01, DECK + 0.03, 'gunmetal')
# the two stacks rise up the back plate and bend back over it, their mouths open to the rear; they stay under 2.1 m,
# where the gun held level over the back passes (rules M2-M3)
for s, sx in (('L', 1), ('R', -1)):
    tube('HULL_stack.' + s, [(sx * 0.52, REAR - 0.14, 1.00), (sx * 0.52, REAR - 0.14, 1.80), (sx * 0.52, REAR - 0.20, 1.97),
                             (sx * 0.52, REAR - 0.34, 2.05), (sx * 0.52, REAR - 0.56, 2.00)], 0.09, 'gunmetal')
    box('HULL_guard.' + s, *sorted((sx * 0.30, sx * 0.74)), REAR - 0.28, REAR - 0.02, 1.20, 1.70, 'steel')
box('HULL_rearplate', -0.22, 0.22, REAR - 0.03, REAR, 1.45, 1.85, 'plate')
box('HULL_tow', -0.30, 0.30, REAR - 0.12, REAR, 0.75, 0.95, 'gunmetal')
# the dozer blade on two arms: an upright plate curving out to a toe, teeth along its foot, spikes, the painted face
both('HULL_arm', 0.66, 0.90, 2.95, 4.05, 0.78, 1.00, 'gunmetal')
m.solid('HULL_blade', [B(x, z, h) for x in (1.77, -1.77) for z, h in ((3.97, 1.61), (4.08, 1.61), (4.10, 0.90),
                                                                       (4.20, 0.90))], 'rred2')
m.solid('HULL_bladefoot', [B(x, z, h) for x in (1.77, -1.77) for z, h in ((4.10, 0.90), (4.20, 0.90), (4.66, 0.20),
                                                                           (4.76, 0.24))], 'rred2')
for s, sx in (('L', 1), ('R', -1)):
    m.solid('HULL_cheek.' + s, [B(sx * x, z, h) for x in (1.77, 1.71) for z, h in ((3.97, 1.61), (4.12, 1.61),
                                                                                    (4.76, 0.24), (4.20, 0.30))],
            'rred2')
for i, x in enumerate((-1.45, -0.87, -0.29, 0.29, 0.87, 1.45)):
    spike('HULL_tooth%d' % i, (x, 4.72, 0.24), (x, 5.03, 0.16), 'bare', r=0.07)
for i, (x, h) in enumerate(((1.55, 1.42), (0.85, 1.48), (-0.85, 1.48), (-1.55, 1.42))):
    spike('HULL_spike%d' % i, (x, 4.08, h), (x, 4.48, h), 'bare', r=0.06)
# the painted face over the whole blade, as the sheet draws it: two mean yellow eyes slanting down to the middle with
# black rims and pupils, a wide open mouth of black with fangs hanging from its top and rising from its foot
for t, sx in (('L', 1), ('R', -1)):
    rim = [(sx * x, s) for x, s in ((0.18, 0.46), (1.40, 0.06), (1.52, 0.28), (1.06, 0.62), (0.40, 0.66))]
    eye = [(sx * x, s) for x, s in ((0.30, 0.47), (1.34, 0.14), (1.42, 0.30), (1.02, 0.55), (0.44, 0.58))]
    pupil = [(sx * x, s) for x, s in ((0.66, 0.42), (0.84, 0.36), (0.92, 0.48), (0.74, 0.54))]
    decal('HULL_eyerim.' + t, rim if sx > 0 else rim[::-1], 'gunmetal', 0.020)
    decal('HULL_eye.' + t, eye if sx > 0 else eye[::-1], 'rgiallo', 0.035)
    decal('HULL_pupil.' + t, pupil if sx > 0 else pupil[::-1], 'gunmetal', 0.050)
MOUTH = [(-1.62, 0.74), (-1.20, 0.86), (-0.60, 0.92), (0.0, 0.94), (0.60, 0.92), (1.20, 0.86), (1.62, 0.74),
         (1.50, 0.98), (1.05, 1.24), (0.50, 1.38), (0.0, 1.42), (-0.50, 1.38), (-1.05, 1.24), (-1.50, 0.98)]
decal('HULL_mouth', MOUTH, 'gunmetal', 0.020)
# the fangs: big at the corners and the middle, a zanna each side; tips into the mouth
TOP = [(-1.30, 0.14, 0.34), (-0.85, 0.10, 0.22), (-0.42, 0.10, 0.26), (0.0, 0.10, 0.22), (0.42, 0.10, 0.26),
       (0.85, 0.10, 0.22), (1.30, 0.14, 0.34)]
for i, (x, w, ln) in enumerate(TOP):
    s0 = 0.94 - 0.20 * (abs(x) / 1.62) ** 2
    decal('HULL_fangt%d' % i, [(x - w, s0 - 0.02), (x + w, s0 - 0.02), (x, s0 + ln)], 'bare', 0.035)
BOT = [(-1.05, 0.12, 0.26), (-0.62, 0.10, 0.20), (-0.20, 0.10, 0.22), (0.20, 0.10, 0.22), (0.62, 0.10, 0.20),
       (1.05, 0.12, 0.26)]
for i, (x, w, ln) in enumerate(BOT):
    s0 = 1.42 - 0.40 * (abs(x) / 1.62) ** 2
    decal('HULL_fangb%d' % i, [(x + w, s0 + 0.02), (x - w, s0 + 0.02), (x, s0 - ln)], 'bare', 0.035)

# ---- TURRET: a wide faceted body, its sides leaning in, a bustle at the back, the mantlet, cupola and hatches ------
m.solid('TURRET_body', [B(x, z, h) for x, z, h in ((0.92, -1.10, RING), (1.31, 0.48, RING), (0.74, 1.61, RING + 0.10),
                                                     (0.70, -1.63, ROOF), (1.02, 0.44, ROOF), (0.62, 1.32, ROOF - 0.20),
                                                     (0.48, 1.55, 2.30))], 'rred2', mirror=True)
m.solid('TURRET_bustle', [B(x, z, h) for x, z, h in ((0.82, -1.77, 2.29), (0.92, -0.78, 2.29), (0.70, -1.70, 2.88),
                                                       (0.80, -0.78, 2.88))], 'rred2', mirror=True)
m.solid('TURRET_mantlet', [B(x, z, h) for x in (0.50, -0.50) for z, h in ((1.47, 2.21), (1.47, 2.77), (1.91, 2.28),
                                                                           (1.91, 2.70))], 'steel')
# the collar standing out of the mantlet round the gun's sleeve: the sleeve runs into it, so no gap shows before the
# gun's root at any elevation (rule M8's cut, as on our tanks)
m.cyl('TURRET_collar', B(0, 2.00, TRUN[1]), 0.25, 0.22, 'gunmetal', axis='Y', sides=10)
m.cyl('TURRET_cupola', B(-0.42, -0.25, ROOF + 0.12), 0.42, 0.24, 'rred2', sides=8)
m.cyl('TURRET_cuphatch', B(-0.42, -0.25, ROOF + 0.25), 0.28, 0.04, 'plate', sides=8)
m.cyl('TURRET_hatch', B(0.66, 0.00, ROOF + 0.03), 0.22, 0.06, 'plate', sides=8)
m.cyl('TURRET_dome', B(-0.60, 0.55, ROOF + 0.05), 0.15, 0.10, 'plate', sides=6)
for s, sx in (('L', 1), ('R', -1)):
    box('TURRET_port.' + s, *sorted((sx * 0.35, sx * 0.75)), -1.45, -1.05, ROOF - 0.01, ROOF + 0.04, 'plate')
    box('TURRET_rail.' + s, *sorted((sx * 1.02, sx * 1.10)), -1.30, -0.40, 2.72, 2.80, 'gunmetal')
    box('TURRET_vision.' + s, *sorted((sx * 1.00, sx * 1.12)), -1.65, -1.30, 2.55, 2.80, 'plate')

# ---- GUN: the sleeve, the long barrel, the muzzle brake (costruisci.py cuts its back clear of the mantlet) ---------
m.lathe('GUN_barrel', [(-1.80, 0.15), (-2.80, 0.15), (-2.80, 0.10), (-3.70, 0.10), (-3.70, 0.19), (-4.51, 0.19)],
        'steel', centre=(0.0, TRUN[1]), sides=8)
# the muzzle brake's windows, two each side
for z0 in (3.82, 4.12):
    box('GUN_window%d' % int(z0 * 100), -0.205, 0.205, z0, z0 + 0.22, TRUN[1] - 0.09, TRUN[1] + 0.09, 'gunmetal')

# ---- the paint: the hazard stripes where the sheet draws them, then small grey and bare patches, edges broken -----
body = join('HULL_', 'HULL_body')
tur = join('TURRET_', 'TURRET_body')
gun = join('GUN_', 'GUN_body')
HAZARD = ((0.00, 0.20, 'rocra'), (0.20, 0.38, 'gunmetal'), (0.38, 0.58, 'rocra'))   # narrow, as the sheet's
# on the skirts and the fenders' front, leaning back down and, seen from above, slanting the same way on both sides
# as the sheet's top view draws them; only on the fenders and skirts, never the deck's middle or the blade (z 3.97 on)
HN = Vector((0.45, -0.63, 0.63)).normalized()
for sx in (1, -1):
    o = HN.x * sx * 1.70
    stripes(body, HN, [(d0 + b + o, d1 + b + o, k) for b in (0.75, 2.15, 3.55) for d0, d1, k in HAZARD],
            lambda c, sx=sx: sx * c.x > 1.0 and -0.75 < -c.y < 3.90, cut_where=lambda c, sx=sx: sx * c.x >= 0 and -c.y < 3.90)
# across the turret, leaning forward up its sides and across its roof
stripes(tur, (0.45, -0.70, -0.55), [(d0 - 1.25, d1 - 1.25, k) for d0, d1, k in HAZARD[:2]]
        + [(d0 - 0.45, d1 - 0.45, k) for d0, d1, k in HAZARD[:1]]
        + [(d0 - 2.75, d1 - 2.75, k) for d0, d1, k in HAZARD], lambda c: True)   # the last across the turret's back
# the wear over the rust red: small irregular spots laid on the faces (orda_macchie.py, a copy of our vehicles' mimetica.py), bare plate
# and grey rust, then fewer of the darker red; the faces under them are not cut
mimetica.RADIUS = (0.12, 0.30)
mimetica.DENSITY = 0.85
for o, sd in ((body, 53), (tur, 59)):
    mimetica.dipingi(o, seed=sd, keys=('VC.rred2',), colours=('plate', 'rgrey'))
    mimetica.LIFT = 0.0045
    mimetica.dipingi(o, seed=sd + 1, keys=('VC.rred2',), fine=3.0, colours=("rred", "rred"))
    mimetica.LIFT = 0.006

print('ORDA_BOSS', len(m.objs), 'pezzi,', tris(m.objs), 'triangoli', {o.name: tris([o]) for o in m.objs},
      {o.name: len(o.data.materials) for o in m.objs})
if 'export' in sys.argv:
    export(m, OUT)
