# Rustline Commander, models pipeline (design/pipeline-modelli.md, section 5): the motion check of a vehicle.
# Moves every moving part through its whole travel and tells where it enters, or comes closer than the clearance to,
# what it moves against (rules M2-M6):
#   - the turret (TURRET and everything under it) against the hull, every `--yaw-step` degrees round 360;
#   - the gun (GUN and everything under it) against the turret and the hull, from `--elev-min` to `--elev-max` every
#     `--elev-step` degrees, at every turret heading; where the lowered gun does not clear the hull, the lowest clear
#     elevation goes into the report's lift profile (`alzata`, heading -> degrees, section 4) instead of a fault;
#   - every road wheel and tyre raised by the suspension's travel, against the hull;
#   - every steering tyre (`steer` in its extras) turned to `--steer` degrees both ways, against the hull.
# Contacts come from intersecting the triangles (mathutils.bvhtree), the clearance from the nearest distance of the
# moving part's vertices to the other part. Levels of the old systems (UPG.*), LODs, kit parts outside the hierarchy
# and the shoes are left out: they are not in the new models (section 4).
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/check_moto.py -- <vehicle.glb> <report.json>
#       [--clear 0.02] [--yaw-step 5] [--elev-min -8] [--elev-max 35] [--elev-step 2] [--travel 0.15] [--steer 35]
# The gun's range defaults to the game's own limits, config/game.toml [tank_model] depress_deg and elev_max_deg.
# Prints MOTO {...}; the report lists every fault with part, position and depth or gap.
import bpy, sys, os, math, json, re, tomllib
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..'))


def gun_limits():
    """The gun's depression and elevation the game draws, degrees (config/game.toml [tank_model])."""
    with open(os.path.join(ROOT, 'config', 'game.toml'), 'rb') as f:
        m = tomllib.load(f)['tank_model']
    return -float(m['depress_deg']), float(m['elev_max_deg'])


_lo, _hi = gun_limits()
OPT = {'clear': 0.02, 'yaw-step': 5.0, 'elev-min': _lo, 'elev-max': _hi, 'elev-step': 2.0, 'travel': 0.15, 'steer': 35.0}
SKIP = re.compile(r'^(UPG\.|KIT\.|TRACK\.SHOE)|LOD\d|^Icosphere')
WHEELS = re.compile(r'^(WHEEL|SPROCKET|IDLER|TYRE)\.')


def args():
    a = sys.argv[sys.argv.index('--') + 1:]
    pos, i = [], 0
    while i < len(a):
        if a[i].startswith('--'):
            OPT[a[i][2:]] = float(a[i + 1]); i += 2
        else:
            pos.append(a[i]); i += 1
    return pos[0], pos[1]


def kept(o):
    """A mesh of the vehicle that moves or is moved against (nothing under a skipped node)."""
    if o.type != 'MESH':
        return False
    p = o
    while p:
        if SKIP.search(p.name):
            return False
        p = p.parent
    return True


def group_of(o):
    """The moving group a mesh belongs to: GUN, TURRET, a wheel by its own name, or HULL."""
    p = o
    while p:
        if p.name in ('GUN', 'TURRET') or WHEELS.match(p.name):
            return p.name
        p = p.parent
    return 'HULL'


def tris(objs, extra=Matrix.Identity(4)):
    """World-space vertices and triangles of the meshes, each moved by `extra` (a motion about its pivot)."""
    verts, polys = [], []
    dg = bpy.context.evaluated_depsgraph_get()
    for o in objs:
        ob = o.evaluated_get(dg); me = ob.to_mesh()
        me.calc_loop_triangles()
        M = extra @ o.matrix_world
        base = len(verts)
        verts += [M @ v.co for v in me.vertices]
        polys += [tuple(base + i for i in t.vertices) for t in me.loop_triangles]
        ob.to_mesh_clear()
    return verts, polys


def about(pivot_obj, axis, deg):
    """The world matrix that turns by `deg` round the pivot object's local axis, at its origin."""
    W = pivot_obj.matrix_world
    origin = W.translation
    ax = (W.to_3x3() @ Vector({'X': (1, 0, 0), 'Y': (0, 1, 0), 'Z': (0, 0, 1)}[axis])).normalized()
    return Matrix.Translation(origin) @ Matrix.Rotation(math.radians(deg), 4, ax) @ Matrix.Translation(-origin)


def compare(moving, fixed, what, where, faults, clear):
    """Contacts and clearance between two triangle sets; adds a fault if they touch or come too close. The gap."""
    mv, mp = moving
    fv, fp = fixed
    if not mp or not fp:
        return None
    A, B = BVHTree.FromPolygons(mv, mp, epsilon=0.0), BVHTree.FromPolygons(fv, fp, epsilon=0.0)
    hits = A.overlap(B)
    near = [B.find_nearest(v) for v in mv[::max(1, len(mv) // 4000)]]
    gap = min((n[3] for n in near if n[0] is not None), default=9.9)
    if hits:
        faults.append({'parte': what, 'posizione': where, 'tocca': len(hits)})
    elif gap < clear:
        faults.append({'parte': what, 'posizione': where, 'gioco_cm': round(gap * 100, 1)})
    return gap


def main():
    glb, out = args()
    clear = OPT['clear']
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb)
    objs = [o for o in bpy.data.objects if kept(o)]
    groups = {}
    for o in objs:
        groups.setdefault(group_of(o), []).append(o)
    turret = bpy.data.objects.get('TURRET'); gun = bpy.data.objects.get('GUN')
    faults, gaps, lift = [], {}, {}
    sign = 1.0
    if gun and groups.get('GUN'):                         # +elevation lifts the muzzle, whatever the gun's own axes
        gv0 = tris(groups['GUN'])[0]
        tip = max(gv0, key=lambda v: (v - gun.matrix_world.translation).length)
        up = about(gun, 'X', 10.0) @ tip
        sign = 1.0 if up.z > tip.z else -1.0
    hull = tris(groups.get('HULL', []))

    def low(key, *vals):
        vs = [v for v in vals if v is not None]
        if vs:
            gaps[key] = min([gaps.get(key, 9.9)] + vs)

    # the turret round 360, and the gun through its elevation at every heading
    if turret and groups.get('TURRET'):
        yaw = 0.0
        while yaw < 360.0 - 1e-6:
            R = about(turret, 'Z', yaw)
            tur = tris(groups['TURRET'], R)
            low('TURRET', compare(tur, hull, 'TURRET', 'brandeggio %d°' % yaw, faults, clear))
            if gun and groups.get('GUN'):
                # against the turret every elevation must be clear; against the hull the gun may be lifted where it
                # does not clear it lowered (section 4, the lift profile): the lowest clear elevation is noted, and
                # a contact is a fault only above it, or if no elevation clears
                e, first, prof = OPT['elev-min'], None, []
                while e <= OPT['elev-max'] + 1e-6:
                    gv = tris(groups['GUN'], R @ about(gun, 'X', sign * e))
                    where = 'brandeggio %d°, alzo %+d°' % (yaw, e)
                    low('GUN', compare(gv, tur, 'GUN contro TURRET', where, faults, clear))
                    probe = []
                    g = compare(gv, hull, 'GUN contro HULL', where, probe, clear)
                    if probe and first is not None:
                        faults += probe
                    elif not probe:
                        low('GUN', g)
                        if first is None:
                            first = e
                    e += OPT['elev-step']
                if first is None:
                    faults.append({'parte': 'GUN contro HULL', 'posizione': 'brandeggio %d°' % yaw, 'alzata': 'nessun alzo libera lo scafo'})
                elif first > OPT['elev-min'] + 1e-6:
                    lift[int(round(yaw))] = first
            yaw += OPT['yaw-step']

    # the running gear raised by the suspension's travel, and the steering tyres turned
    for name, members in groups.items():
        if not WHEELS.match(name):
            continue
        if not name.startswith(('WHEEL.', 'TYRE.')):      # the sprocket and the idler only turn on their axle
            continue
        up = Matrix.Translation((0, 0, OPT['travel']))
        low(name, compare(tris(members, up), hull, name, 'sospensione +%d cm' % round(OPT['travel'] * 100), faults, clear))
        piv = bpy.data.objects[name]
        if name.startswith('TYRE.') and piv.get('steer'):
            for s in (-OPT['steer'], OPT['steer']):
                low(name, compare(tris(members, about(piv, 'Z', s)), hull, name, 'sterzo %+d°' % s, faults, clear))

    rep = {'model': os.path.basename(glb), 'clear_cm': clear * 100, 'groups': {k: len(v) for k, v in groups.items()},
           'min_gap_cm': {k: round(v * 100, 1) for k, v in gaps.items() if v < 9},
           'alzo': [OPT['elev-min'], OPT['elev-max']], 'alzata': lift, 'faults': faults}
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(rep, f, ensure_ascii=False, indent=1)
    by = {}
    for x in faults:
        b = by.setdefault(x['parte'], {'tocca': 0, 'troppo_vicino': 0, 'esempio': x['posizione']})
        b['tocca' if 'tocca' in x else 'troppo_vicino'] += 1
    rep['per_parte'] = by
    with open(out, 'w', encoding='utf-8') as f:
        json.dump(rep, f, ensure_ascii=False, indent=1)
    print('MOTO', json.dumps({'faults': len(faults), 'per_parte': by, 'min_gap_cm': rep['min_gap_cm'],
                             'alzata': {'brandeggi': len(lift), 'massima': max(lift.values(), default=None)}}, ensure_ascii=False))


main()
