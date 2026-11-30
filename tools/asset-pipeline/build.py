# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md), phase 4: the headless build.
#   blender -b --factory-startup -P tools/asset-pipeline/build.py -- <spec.json> [<spec.json> ...]
# For each spec: rebuilds the kit (kit.py), lays out the parts the spec lists, names them by the contract (HULL,
# TURRET, GUN, WHEEL.L.01, SPROCKET.L, IDLER.L, TRACK.SHOE, ANT.n, SOCK.type.n, FX.name, DEBRIS.n), checks that every
# solid looks outward, exports <game>/assets/models/<id>.glb, and keeps the .blend and a preview render in
# tools/asset-pipeline/out/. The spec is in the game's frame (metres, x left, y up, z forward); Blender's is x left,
# -y forward, z up, and the glTF exporter brings it back.
import bpy, sys, os, json, math, glob, re
from mathutils import Matrix, Euler, Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kit

ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
GAME = os.path.join(ROOT, 'prototypes', 'rustline-commander')
OUT = os.path.join(HERE, 'out')
C = Matrix.Rotation(math.radians(90), 4, 'X')   # the game's frame to Blender's: (x, y, z) -> (x, -z, y)
CI = C.inverted()

# Which palette key each kit material input takes when the spec does not say.
KIT_MATS = {
    'RL.HullTracked': {'Paint': 'paint', 'Paint2': 'paint2'},
    'RL.RoadWheel': {'Rubber': 'rubber', 'Disc': 'wheel', 'Hub': 'steel'},
    'RL.TurretCast': {'Paint': 'paint', 'Paint2': 'paint2'}, 'RL.TurretWedge': {'Paint': 'paint', 'Paint2': 'paint2'},
    'RL.Barrel': {'Paint2': 'paint2', 'Steel': 'steel', 'Dark': 'dark'},
    'RL.Box': {'Mat': 'paint2'}, 'RL.Cylinder': {'Mat': 'paint2'},
    'RL.Plate': {'Mat': 'plate', 'Bolt': 'dark', 'Rust': 'rust'},
    'RL.Stripe': {'A': 'yel', 'B': 'black'}, 'RL.Grille': {'Well': 'dark', 'Slat': 'paint2'},
    'RL.Bundle': {'Mat': 'canvas'}, 'RL.Jerrycan': {'Mat': 'duffel', 'Rib': 'paint2'},
    'RL.TrackShoe': {'Mat': 'track', 'Grouser': 'dark'},
}


def srgb_to_linear(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def palette(pal):
    """One material per palette key, named VC.<key>; the colour is the base colour (linear), as glTF stores it."""
    for key, hexs in pal.items():
        h = int(hexs.lstrip('#'), 16); rgb = [srgb_to_linear(((h >> s) & 255) / 255) for s in (16, 8, 0)]
        m = bpy.data.materials.get('VC.' + key) or bpy.data.materials.new('VC.' + key)
        m.diffuse_color = (*rgb, 1.0)
        if m.node_tree:
            bsdf = next((n for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'), None)
            if bsdf: bsdf.inputs['Base Color'].default_value = (*rgb, 1.0); bsdf.inputs['Roughness'].default_value = 0.9


def game_matrix(at=(0, 0, 0), rot=(0, 0, 0), pre=None):
    """A Blender local matrix from a game-frame position and XYZ rotation in degrees (pre: a rotation applied first)."""
    R = Euler([math.radians(a) for a in rot], 'XYZ').to_matrix().to_4x4()
    if pre is not None: R = R @ pre
    M = C @ R @ CI
    M.translation = C.to_3x3() @ Vector(at)
    return M


def part(name, group, params, mats, M, parent):
    """A mesh object made by a kit group: a small node tree per object holds the group node with its values."""
    me = bpy.data.meshes.new(name); ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob)
    w = bpy.data.node_groups.new('P.' + name, 'GeometryNodeTree'); w.interface.new_socket('Geometry', in_out='OUTPUT', socket_type='NodeSocketGeometry')
    out = w.nodes.new('NodeGroupOutput'); gn = w.nodes.new('GeometryNodeGroup'); gn.node_tree = bpy.data.node_groups[group]; out.location = (300, 0)
    for k, v in (params or {}).items():
        if k not in gn.inputs: raise KeyError(f'{name}: {group} has no input {k}')
        gn.inputs[k].default_value = v
    keys = dict(KIT_MATS.get(group, {}))
    if isinstance(mats, str): keys[next(iter(keys))] = mats
    elif mats: keys.update(mats)
    for k, key in keys.items(): gn.inputs[k].default_value = bpy.data.materials['VC.' + key]
    w.links.new(gn.outputs['Geometry'], out.inputs['Geometry'])
    mod = ob.modifiers.new('kit', 'NODES'); mod.node_group = w
    ob.parent = parent; ob.matrix_basis = M
    return ob


def empty(name, M, parent, props=None):
    ob = bpy.data.objects.new(name, None); bpy.context.scene.collection.objects.link(ob)
    ob.empty_display_type = 'ARROWS'; ob.empty_display_size = 0.3
    ob.parent = parent; ob.matrix_basis = M
    for k, v in (props or {}).items(): ob[k] = v
    return ob


AX_PRE = {'y': None, 'x': Matrix.Rotation(math.radians(-90), 4, 'Z'), 'z': Matrix.Rotation(math.radians(90), 4, 'X')}


def lay_parts(parts, parent, names):
    """The spec's parts list: kit parts, beams between two points, mirrored to the right side when asked."""
    for i, p in enumerate(parts):
        sides = [1, -1] if p.get('mirror') else [1]
        for s in sides:
            nm = p.get('name') or f'{parent.name}.p{i:02d}'
            if p.get('mirror'): nm += '.L' if s > 0 else '.R'
            if p.get('debris'): nm = f"DEBRIS.{p['debris']}" + ('' if s > 0 else 'R')
            if nm in names: nm += f'.{i}'
            names.add(nm)
            if p['kit'] == 'Loft':
                at = list(p.get('at', (0, 0, 0)))
                if s < 0: at[0] = -at[0]
                rot = list(p.get('rot', (0, 0, 0)))
                if s < 0: rot[1], rot[2] = -rot[1], -rot[2]
                loft(nm, p['pts'], p.get('mat', 'paint'), at, parent, rot, p.get('bevel', 0.0))
                continue
            if p['kit'] == 'Tyre':  # a spare wheel, as the running gear's (wheel())
                at = list(p.get('at', (0, 0, 0))); rot = list(p.get('rot', (0, 0, 0)))
                if s < 0: at[0] = -at[0]; rot[1] = -rot[1]; rot[2] = -rot[2]
                wheel(nm, p['r'], p['w'], p.get('mat'), game_matrix(at, rot), parent, p.get('style', 'tyre'))
                continue
            if p['kit'] == 'Beam':
                a = Vector(p['a']); b = Vector(p['b'])
                if s < 0: a.x, b.x = -a.x, -b.x
                d = b - a; L = d.length
                q = Vector((0, 0, 1)).rotation_difference(d.normalized()).to_matrix().to_4x4()
                # a box's length runs on the kit's Y, which is the game's -z: turn the game's z onto the beam
                M = C @ q @ CI; M.translation = C.to_3x3() @ ((a + b) / 2)
                part(nm, 'RL.Box', {'Size': (p.get('w', p['t']), L, p['t'])}, p.get('mat', 'rope'), M, parent)
                continue
            at = list(p.get('at', (0, 0, 0))); rot = list(p.get('rot', (0, 0, 0)))
            if s < 0: at[0] = -at[0]; rot[1] = -rot[1]; rot[2] = -rot[2]
            part(nm, 'RL.' + p['kit'], p.get('p'), p.get('mat'), game_matrix(at, rot, AX_PRE.get(p.get('ax', 'y'))), parent)


def wheel(name, r, w, mats, M, parent, style='tyre', steps=None):
    """A wheel turned on a lathe (iteration 145), its axle on the game's x like the kit's RoadWheel: a profile spun
    round the axle, then shaped. style 'tyre': a bulging sidewall, a knobbly tread (alternate rings stand proud), the
    steel rim's lip and well, a dished centre, the hub and six wheel nuts. 'road': a tracked vehicle's road wheel, a
    thin rubber tyre on a deep dish with a hub cap and nuts. 'sprocket': a toothed drive wheel. mats: {'Rubber',
    'Disc', 'Hub'} palette keys."""
    import bmesh
    m = {'Rubber': 'rubber', 'Disc': 'wheel', 'Hub': 'steel'}; m.update(mats or {})
    me = bpy.data.meshes.new(name); ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob)
    for k in ('Rubber', 'Disc', 'Hub'): me.materials.append(bpy.data.materials['VC.' + m[k]])
    h = w / 2
    if style == 'tyre':
        prof = [(0.03, 0.3), (0.2, 0.24), (0.55, 0.12), (0.62, 0.4), (0.7, 0.44), (0.88, 0.5), (1.0, 0.38)]
        N = steps or 20; lug = 0.035
    elif style == 'road':
        prof = [(0.03, 0.34), (0.22, 0.22), (0.66, 0.08), (0.82, 0.4), (0.92, 0.46), (1.0, 0.38)]
        N = steps or 14; lug = 0.0
    else:  # sprocket
        prof = [(0.03, 0.34), (0.24, 0.24), (0.72, 0.16), (0.86, 0.3), (1.0, 0.22)]
        N = steps or 20; lug = 0.12
    pts = [(rr * r, xx * h) for rr, xx in prof] + [(rr * r, -xx * h) for rr, xx in reversed(prof)]
    bm = bmesh.new()
    vs = [bm.verts.new((x, 0.0, rad)) for rad, x in pts]
    es = [bm.edges.new((vs[i], vs[i + 1])) for i in range(len(vs) - 1)]
    res = bmesh.ops.spin(bm, geom=vs + es, cent=(0, 0, 0), axis=(1, 0, 0), dvec=(0, 0, 0), angle=math.tau, steps=N, use_merge=True, use_duplicate=False)
    if lug:  # the tread's lugs (a tyre) or the teeth (a sprocket): every other ring stands proud at the outer radius
        for v in bm.verts:
            rad = math.hypot(v.co.y, v.co.z)
            if rad > r * 0.95:
                k = round((math.atan2(v.co.z, v.co.y) % math.tau) / (math.tau / N))
                if k % 2: v.co.y *= 1 + lug; v.co.z *= 1 + lug
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    for f in bm.faces:
        c = f.calc_center_median(); rad = math.hypot(c.y, c.z)
        f.material_index = 0 if rad > r * (0.62 if style == 'tyre' else 0.8) else (2 if rad < r * 0.21 else 1)
    if style == 'tyre':  # five wheel nuts round the hub
        for i in range(5):
            a = i * math.tau / 5
            for sx in (1, -1):
                mt = Matrix.Translation((sx * (0.3 * h + 0.012), math.cos(a) * r * 0.13, math.sin(a) * r * 0.13)) @ Matrix.Rotation(math.radians(90), 4, 'Y')
                g = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=5, radius1=r * 0.035, radius2=r * 0.035, depth=0.03, matrix=mt)
                for f in {f for v in g['verts'] for f in v.link_faces}: f.material_index = 2
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    ob.parent = parent; ob.matrix_basis = M
    return ob


def loft(name, pts, mat, at, parent, rot=(0, 0, 0), bevel=0.0):
    """A solid from a side profile with its own width at each point: pts [[z, y, half width], ...] going round the
    profile (game frame, front +z), each point a pair of corners at +x and -x. Casemates leaning in at the top, bonnets,
    cabs, gun shields, fuel tanks: what an extruded profile (the same width everywhere) cannot do. A plain mesh with
    one palette material; its normals are set to look outward."""
    import bmesh
    me = bpy.data.meshes.new(name); ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob)
    bm = bmesh.new(); L, R = [], []
    for z, y, hw in pts:
        L.append(bm.verts.new(C.to_3x3() @ Vector((hw, y, z)))); R.append(bm.verts.new(C.to_3x3() @ Vector((-hw, y, z))))
    n = len(pts)
    bm.faces.new(L); bm.faces.new(list(reversed(R)))
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new([L[i], R[i], R[j], L[j]])
    if bevel > 0:  # a chamfer on every edge (iteration 145: the units' plates read as cut steel, not as blocks)
        bmesh.ops.bevel(bm, geom=list(bm.edges) + list(bm.verts), offset=bevel, offset_type='OFFSET', segments=1, profile=0.5, affect='EDGES', clamp_overlap=True)
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me); bm.free()
    me.materials.append(bpy.data.materials['VC.' + mat])
    ob.parent = parent; ob.matrix_basis = game_matrix(at, rot)
    return ob


def inside_out(ob, dg):
    """True when most faces of the evaluated solid look inward (a profile listed the wrong way round)."""
    ev = ob.evaluated_get(dg); me = ev.to_mesh()
    try:
        if not me or not len(me.polygons): return False
        c = sum((v.co for v in me.vertices), Vector()) / len(me.vertices)
        return sum(p.normal.dot(p.center - c) * p.area for p in me.polygons) < 0
    finally:
        ev.to_mesh_clear()


def game_points(ob, dg):
    """The evaluated mesh of ob in the game's frame: its vertices, edge midpoints and face centres (a sampling dense
    enough that a flat top passing under the barrel is not missed between its corners)."""
    ev = ob.evaluated_get(dg); me = ev.to_mesh(); pts = []
    try:
        M = CI @ ob.matrix_world
        if not me: return pts
        co = [M @ v.co for v in me.vertices]; pts += co
        for e in me.edges: a, b = e.vertices; pts.append((co[a] + co[b]) / 2)
        for p in me.polygons: pts.append(M @ p.center)
    finally:
        ev.to_mesh_clear()
    return pts


def solid_parts(ob, dg):
    """The evaluated mesh of ob in the game's frame as a BVH (for inside tests) and its sample points pulled 1 cm in
    toward the part's centre (so parts that only touch never count as going into each other)."""
    ev = ob.evaluated_get(dg); me = ev.to_mesh()
    try:
        if not me or not len(me.polygons): return None, []
        M = CI @ ob.matrix_world
        co = [M @ v.co for v in me.vertices]
        tree = BVHTree.FromPolygons(co, [tuple(p.vertices) for p in me.polygons])
        c = sum(co, Vector()) / len(co); pts = list(co)
        for e in me.edges: a, b = e.vertices; pts.append((co[a] + co[b]) / 2)
        for p in me.polygons: pts.append(sum((co[i] for i in p.vertices), Vector()) / len(p.vertices))
        pts = [p + (c - p).normalized() * min(0.01, (c - p).length) for p in pts]
        return tree, pts
    finally:
        ev.to_mesh_clear()


def in_box(pts, p):
    """True when point p is within the bounding box of pts."""
    return all(min(q[i] for q in pts) <= p[i] <= max(q[i] for q in pts) for i in range(3))


def inside(tree, p):
    """True when point p is inside the closed solid of tree (odd crossings along two directions)."""
    def odd(d):
        n, o = 0, p.copy()
        for _ in range(64):
            hit = tree.ray_cast(o, d)
            if hit[0] is None: break
            n += 1; o = hit[0] + d * 1e-4
        return n % 2 == 1
    return all(odd(Vector(d).normalized()) for d in ((0.577, 0.613, 0.541), (-0.31, 0.87, -0.38), (0.71, -0.23, -0.66)))


def convex(pts):
    """The convex hull of 2D points, counter-clockwise (monotone chain)."""
    pts = sorted(set(pts))
    def half(seq):
        h = []
        for p in seq:
            while len(h) >= 2 and (h[-1][0] - h[-2][0]) * (p[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (p[0] - h[-2][0]) <= 0: h.pop()
            h.append(p)
        return h
    lo, up = half(pts), half(pts[::-1])
    return lo[:-1] + up[:-1]


def in_convex(h, p):
    """True when 2D point p is inside the counter-clockwise convex polygon h."""
    return all((h[(i + 1) % len(h)][0] - h[i][0]) * (p[1] - h[i][1]) - (h[(i + 1) % len(h)][1] - h[i][1]) * (p[0] - h[i][0]) > 0 for i in range(len(h)))


def overlaps(dg):
    """The upgrade levels' parts (UPG.*) against the hull, its load and the turret, both ways, and the wide track
    (HULL's running upTrack) against the hull and its load: pairs that go more than 1 cm into each other."""
    def root(ob):
        a = ob
        while a:
            if a.name.startswith(('UPG.', 'KIT.')): return a.name
            a = a.parent
        return None
    up, fixed = [], []
    for ob in bpy.data.objects:
        if ob.type != 'MESH': continue
        r = root(ob)
        if r and r.startswith('UPG.'): up.append(ob)
        elif not r and not ob.name.startswith(('WHEEL.', 'SPROCKET.', 'IDLER.', 'TRACK.', 'ANT.')): fixed.append(ob)
    S = {ob.name: solid_parts(ob, dg) for ob in up + fixed}
    def on_gun(ob):
        a = ob
        while a:
            if a.name == 'GUN': return True
            a = a.parent
        return False
    out = []
    for u in up:
        tu, pu = S[u.name]
        if not tu: continue
        weapon = WEAPON_RE.match(root(u) or '')
        for f in fixed:
            if weapon and on_gun(f): continue  # a weapon drawn in Blender takes the plain barrel's place: the game hides it
            tf, pf = S[f.name]
            if not tf: continue
            hits = [p for p in pu if in_box(pf, p) and inside(tf, p)] + [p for p in pf if in_box(pu, p) and inside(tu, p)]
            if hits: out.append(f'{u.name} into {f.name} ({len(hits)} points, at {tuple(round(v, 2) for v in hits[0])})')
    H = bpy.data.objects['HULL']; R = json.loads(H['running'])
    if 'upDx' in R:  # the wide track: its real outline round the sprocket, the idler and the wheels, and its width
        (sz, sy, sr), (iz, iy, ir) = R['sprocket'], R['idler']
        tx, ws, t = R['trackX'] + R['upShift'], R['trackW'] + R['upDx'], R['thick'] / 2 + 0.035
        n = R['wheels']; circ = [(sz, sy, sr), (iz, iy, ir)] + [((i - (n - 1) / 2) * R['gap'], R['wheelY'], R['wheelR']) for i in range(n)]
        hull2 = convex([(z + (r + t) * math.cos(a), y + (r + t) * math.sin(a)) for z, y, r in circ for a in [k * math.pi / 8 for k in range(16)]])
        for f in fixed:
            pf = S[f.name][1]
            hits = [p for p in pf if abs(abs(p.x) - tx) < ws / 2 and in_convex(hull2, (p.z, p.y))]
            if hits: out.append(f'wide track into {f.name} ({len(hits)} points, at {tuple(round(v, 2) for v in hits[0])})')
    return out


LEVEL_RE = re.compile(r'^(UPG\.\w+\.\d+|KIT\.\w+)$')
WEAPON_RE = re.compile(r'^UPG\.(STAB)?W[A-Z0-9]+\.')  # a weapon drawn in Blender, or what goes on it


def surface_samples(co, polys, step=0.05):
    """Points over every face of a mesh (corners, then a grid about `step` apart on each triangle of the face)."""
    out = list(co)
    for p in polys:
        for k in range(1, len(p) - 1):
            a, b, c = co[p[0]], co[p[k]], co[p[k + 1]]
            n = min(12, max(1, math.ceil(max((b - a).length, (c - b).length, (a - c).length) / step)))
            for i in range(n + 1):
                for j in range(n + 1 - i):
                    out.append(a + (b - a) * (i / n) + (c - a) * (j / n))
    return out


def level_audit(dg):
    """The vehicle with every upgrade level on at once (design/asset-pipeline.md, Controlli): a level going into a
    level of another system (the coaxial's levels each on its own, as the game shows one); a part riding on the
    turret (its load, its levels, the gun and its levels) going into what is fixed on the hull (the hull, its load,
    its levels) as the turret turns, every 10 degrees, the gun level; a level's part touching nothing it can hang on
    (its own level, the levels under it of the same system, the base model), sampled over its faces, 1.5 cm slack.
    The Corazza's hull and turret parts (ARMOR, ARMORT) count as one system, so do the Stabilizzatore's (STAB, STABG);
    a level that goes with one gun (a weapon drawn in Blender, W*, or the plain barrel) is never checked against one
    that goes with another, and a weapon's own rams may rest on it. Returns ['levels: ...', ...]."""
    fam = lambda s: 'ARMOR' if s == 'ARMORT' else 'STAB' if s.startswith('STAB') else s
    def variant(sy):  # which gun a level goes with: a weapon's tag, 'base' for the plain barrel's, None for any
        if re.fullmatch(r'W[A-Z0-9]+', sy): return sy
        if sy.startswith('STABW'): return sy[4:]
        return 'base' if sy == 'STABG' else None
    together = lambda a, b: a['var'] is None or b['var'] is None or a['var'] == b['var']
    def lroot(ob):
        a = ob
        while a:
            if LEVEL_RE.match(a.name): return a.name
            a = a.parent
        return None
    def on_turret(ob):
        a = ob
        while a:
            if a.name == 'TURRET': return True
            a = a.parent
        return False
    M = []
    for ob in bpy.data.objects:
        if ob.type != 'MESH' or ob.name == 'TRACK.SHOE': continue
        r = lroot(ob)
        if r and r.startswith('KIT.'): continue
        tree, pts = solid_parts(ob, dg)
        if not tree: continue
        ev = ob.evaluated_get(dg); me = ev.to_mesh(); W = CI @ ob.matrix_world
        co = [W @ v.co for v in me.vertices]; polys = [tuple(p.vertices) for p in me.polygons]; ev.to_mesh_clear()
        M.append({'name': ob.name, 'root': r, 'sys': fam(r.split('.')[1]) if r else None, 'var': variant(r.split('.')[1]) if r else None, 'lv': int(r.split('.')[2]) if r else 0,
                  'tur': on_turret(ob), 'tree': tree, 'pts': pts, 'co': co, 'polys': polys,
                  'lo': Vector([min(p[i] for p in co) for i in range(3)]), 'hi': Vector([max(p[i] for p in co) for i in range(3)])})
    near = lambda a, b, m: all(a['lo'][i] - m <= b['hi'][i] and b['lo'][i] - m <= a['hi'][i] for i in range(3))
    U = [m for m in M if m['root']]
    out = []
    for i, a in enumerate(U):  # levels of different systems
        for b in U[i + 1:]:
            if a['sys'] == b['sys'] or not near(a, b, 0) or not together(a, b): continue  # one weapon is mounted at a time
            hits = [p for p in a['pts'] if in_box(b['co'], p) and inside(b['tree'], p)] + [p for p in b['pts'] if in_box(a['co'], p) and inside(a['tree'], p)]
            if hits: out.append(f"levels: {a['name']} into {b['name']} ({len(hits)} points, at {tuple(round(v, 2) for v in hits[0])})")
    if 'TURRET' in bpy.data.objects:  # the turret turning
        tp = CI @ bpy.data.objects['TURRET'].matrix_world.translation
        H = [m for m in M if not m['tur'] and not m['name'].startswith(('WHEEL.', 'SPROCKET.', 'IDLER.', 'ANT.'))]
        sweep = {}
        for deg in range(0, 360, 10):
            R = Matrix.Rotation(math.radians(deg), 3, 'Y')
            for a in M:
                if not a['tur'] or a['name'] == 'TURRET': continue
                pr = [tp + R @ (p - tp) for p in a['pts']]
                lo = Vector([min(p[i] for p in pr) for i in range(3)]); hi = Vector([max(p[i] for p in pr) for i in range(3)])
                for b in H:
                    if not all(lo[i] <= b['hi'][i] and b['lo'][i] <= hi[i] for i in range(3)): continue
                    if any(in_box(b['co'], p) and inside(b['tree'], p) for p in pr): sweep.setdefault((a['name'], b['name']), []).append(deg)
        for (a, b), d in sorted(sweep.items()): out.append(f"turning: {a} into {b} with the turret at {d[0]}-{d[-1]} degrees")
    for a in U:  # floating
        ok = False; sa = None
        for b in M:
            if b is a or not near(a, b, 0.05): continue
            if b['root'] and b['root'] != a['root'] and not (a['var'] not in (None, 'base') and b['sys'] == a['var']) and (b['sys'] != a['sys'] or a['sys'] == 'COAX' or b['lv'] > a['lv'] or not together(a, b)): continue  # a weapon's rams may rest on that weapon
            if any(in_box(b['co'], p) and inside(b['tree'], p) for p in a['co']) or any(in_box(a['co'], p) and inside(a['tree'], p) for p in b['co']): ok = True; break
            if sa is None: sa = surface_samples(a['co'], a['polys'])
            for p in sa:
                h = b['tree'].find_nearest(p)
                if h[0] is not None and h[3] < 0.015: ok = True; break
            if ok: break
        if not ok: out.append(f"floating: {a['name']} touches nothing it can hang on")
    return out


def clearance(spec, dg):
    """The turret's free zone (design/asset-pipeline.md, Contracts): within the circle the gun sweeps, nothing fixed
    to the hull, no aerial and no socket's volume rises above the lower edge of the barrel held level; between the
    turret ring and the trunnions nothing rises above the turret's base. Returns ['<object>: <cm> too high', ...]."""
    tp = spec['turret']; gp = tp['gun']
    tur = bpy.data.objects['TURRET']; gun = bpy.data.objects['GUN']
    t = CI @ tur.matrix_world.translation; g = CI @ gun.matrix_world.translation
    ax, az, ty = t.x, t.z, t.y; pivD = math.hypot(g.x - ax, g.z - az); pivY = g.y
    tip = max([f['at'][2] for f in gp.get('fx', [])] or [gp['p'].get('Length', 1.6)])
    rb = max(gp['p'].get('Brake', 0.0), gp['p'].get('Radius', 0.05)); m = 0.04
    R = pivD + tip; ring = tp['p'].get('Ring', 0.7)
    top_barrel = pivY - rb - m; top_ring = ty + 0.03
    worst = {}
    def test(name, pts):
        for p in pts:
            d = math.hypot(p.x - ax, p.z - az)
            if pivD - 0.05 <= d <= R + rb: lim = top_barrel
            elif ring * 0.95 <= d < pivD - 0.05: lim = top_ring
            else: continue
            if p.y > lim + 1e-4: worst[name] = max(worst.get(name, 0), p.y - lim)
    turret_tree = set()
    for ob in bpy.data.objects:
        a = ob
        while a:
            if a.name == 'TURRET': turret_tree.add(ob.name); break
            a = a.parent
    for ob in bpy.data.objects:
        if ob.type != 'MESH' or ob.name in turret_tree or ob.name.startswith(('WHEEL.', 'SPROCKET.', 'IDLER.', 'TRACK.', 'KIT.')): continue
        test(ob.name, game_points(ob, dg))
    for k in spec.get('sockets', []):  # a module that fits a socket stays inside its volume: the volume must be clear
        ob = bpy.data.objects[k['name']]; M = CI @ ob.matrix_world; w, h, dd = k['size']
        pts = [M @ (C @ Vector((x * w / 2, y * h / 2, z * dd))) for x in (-1, -0.5, 0, 0.5, 1) for y in (-1, -0.5, 0, 0.5, 1) for z in (0, 0.5, 1)]
        test(k['name'], pts)
    zone = {'ring': [round(ax, 3), round(az, 3)], 'pivot': [round(pivD, 3), round(pivY, 3)], 'radius': round(R, 3), 'barrel_r': rb, 'limit': round(top_barrel, 3)}
    return [f'{n}: {v * 100:.0f} cm too high' for n, v in sorted(worst.items(), key=lambda kv: -kv[1])], zone


def fitted_parts(F, size):
    """A fitted module's parts laid out on a socket of the given size (socket frame: x across, y along, z out):
    rails across each row, then pieces filling the width, as many as fit near the cell size."""
    mx, my = F.get('margin', [0.1, 0.1]); w = size[0] - 2 * mx; h = size[1] - 2 * my
    rows = F.get('rows', 1); cols = max(1, round(w / F.get('cell', 0.8))); gap = F.get('gap', 0.04)
    pc = F['piece']; pl = pc.get('p', {}); cw = w / cols - gap; rh = min(pl.get('Length', 0.6), h / rows - gap)
    mats = F.get('mats', [None]); tilt = F.get('tilt', [0]); parts = []
    for j in range(rows):
        y = (j - (rows - 1) / 2) * (h / rows)
        if F.get('rails'): r = F['rails']; parts.append({'kit': 'Box', 'at': [0, y, r.get('h', 0.08) / 2], 'p': {'Size': [w, r.get('h', 0.08), r.get('h', 0.08)]}, 'mat': r.get('mat', 'dark')})
        for i in range(cols):
            n = j * cols + i; rot = list(pc.get('rot', [0, 0, 0])); rot[2] += tilt[n % len(tilt)]
            p = dict(pl); p['Width'] = round(cw, 3); p['Length'] = round(rh, 3)
            parts.append({'kit': pc['kit'], 'at': [(i - (cols - 1) / 2) * (w / cols), y, pc.get('z', 0.08)], 'rot': rot, 'p': p, 'mat': mats[n % len(mats)]})
    return parts, [round(w, 3), round(h, 3), F.get('depth', 0.2)]


def track_upgrades(spec, hull, names):
    """The Cingoli e ruote looks (design/vehicle-modules-v2.md, B; concept references/concepts/cingoli/
    cingoli-v02.webp, chosen 2026-11-29), fitted to this hull's running gear. Each level adds to the one before:
    1 the track 40% wider (shoes with light steel extension caps) and the fender carried out over it: a bolted steel
    strip from the hull's own fender edge (running.fender: [x, y], the outer edge and the top of the fender the hull
    already has) out past the new track, with a downturned outer lip and sloped ends;
    2 tall steel grousers on the shoes and rubber mud flaps hanging behind and in front of the tracks;
    3 reinforced road wheels (light rims), spoked sprocket and idler, the tensioner's spring by the idler, hazard
    stripes on the fender's front end.
    Every part sits outboard of the hull's own fender or beyond its ends, so nothing goes into the hull or its load
    (the build checks it: overlaps()). A hull whose sides come down over the track (the MBT's skirts) can only
    widen it into the room under them; its fender is the skirt's lower edge.
    UPG.TRACKS.n hold each level's fixed parts (children of HULL, hidden until the level is bought); KIT.* are the
    shapes the game swaps in, each in its own frame at the origin. Writes R['upDx'] and R['upShift']."""
    R = spec['running']; hp = spec['hull']['p']
    tw, th, sh = R['trackW'], R['thick'], R['shoe']
    dx = round(tw * R.get('wide', 0.4), 3)
    (sz, sy, sr), (iz, iy, ir) = R['sprocket'], R['idler']
    hw, hl = hp['Width'] / 2, hp['Length'] / 2
    fx, fy = R.get('fender', [hw, hp['Sponson']])
    covered = fx > R['trackX'] + tw / 2 + 0.05
    if covered:  # under skirts the track can only fill the room it has: out to the skirt, in to the lower hull
        out = max(0.0, fx - (R['trackX'] + tw / 2) - 0.03); inn = max(0.0, R['trackX'] - tw / 2 - hp['LowWidth'] / 2 - 0.03)
        a = min(out, dx / 2); b = min(inn, dx - a); a = min(out, dx - b); dx = round(a + b, 3); shift = round((a - b) / 2, 3)
    else: shift = round(dx / 2, 3)
    R['upDx'] = dx; R['upShift'] = shift
    ws = tw + dx; tx = R['trackX'] + shift                 # the new track: its width and centre
    zr, zf = -hl, hl                                       # the hull's ends (front +z)
    ide = 1 if iz > sz else -1                             # the idler's end: the tensioner sits there
    lv = [[], [], []]
    T = 0.035                                              # sheet thickness
    SL = math.radians(35); EL = 0.42                       # the fender's sloped ends: angle and length
    # 1: the fender carried out over the wide track: a strip of bolted plates flush with the fender's top, an outer
    # lip turned down, the ends sloping down over the track's curve
    xi = fx; xo = fx + 0.14 if covered else max(tx + ws / 2 + 0.06, fx + 0.2); ytop = fy
    wf = round(xo - xi, 3); xc = round((xi + xo) / 2, 3)
    n = max(3, round(2 * hl / 1.0)); seg = 2 * hl / n
    for i in range(n):
        lv[0].append({'kit': 'Plate', 'at': [xc, round(ytop - T - 0.005, 3), round(zr + (i + 0.5) * seg, 3)], 'p': {'Width': wf, 'Length': round(seg - 0.02, 3), 'Thick': T},
                      'mat': ['bare', 'plate'][i % 2], 'mirror': True})
    lip = 0.1 if covered else 0.12
    lv[0].append({'kit': 'Box', 'at': [round(xo - 0.015, 3), round(ytop - lip / 2, 3), 0], 'p': {'Size': [0.03, round(2 * hl, 3), lip]}, 'mat': 'bare', 'mirror': True})
    if not covered:  # sloped end plates past each end of the hull, as wide as the whole new track
        ein = min(xi, tx - ws / 2 - 0.03)
        for e in (-1, 1):
            zc = e * (hl + math.cos(SL) * EL / 2); yc = ytop - T / 2 - math.sin(SL) * EL / 2
            lv[0].append({'kit': 'Box', 'at': [round((ein + xo) / 2, 3), round(yc, 3), round(zc, 3)], 'rot': [e * 35, 0, 0],
                          'p': {'Size': [round(xo - ein, 3), EL, T]}, 'mat': 'plate', 'mirror': True})
    # 2: mud flaps: rubber sheets on a steel bar, hanging behind and in front of each track, beyond the hull's ends
    # (under the sloped end's tip)
    yb = R['wheelY'] * 0.45
    for e, k in ((-1, 1.0), (1, 0.75)):
        z = e * (hl + (math.cos(SL) * EL + 0.03 if not covered else 0.05))
        ytf = (ytop - math.sin(SL) * EL - T) if not covered else fy
        h = round(max(0.25, (ytf - yb) * k), 3)
        lv[1].append({'kit': 'Box', 'at': [round(tx, 3), round(ytf - h / 2, 3), round(z, 3)], 'p': {'Size': [round(ws + 0.06, 3), 0.025, h]}, 'mat': 'rubber', 'mirror': True})
        lv[1].append({'kit': 'Box', 'at': [round(tx, 3), round(ytf - 0.03, 3), round(z, 3)], 'p': {'Size': [round(ws + 0.12, 3), 0.06, 0.06]}, 'mat': 'steel', 'mirror': True})
    # 3: the tensioner: a coil spring on two brackets by the idler, along the fender's outer edge; hazard stripes on
    # the fender's front end
    if covered: xs = round(fx + 0.1, 3); ys = round(fy + 0.16, 3)
    else: xs = round(xo - 0.1, 3); ys = round(ytop + 0.085, 3)
    zs = round(ide * (hl - 0.55), 3)
    lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [xs, ys, zs], 'p': {'Radius': 0.028, 'Length': 0.95, 'Sides': 6}, 'mat': 'dark', 'mirror': True})
    for j in range(4):
        lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [xs, ys, round(zs - 0.24 + j * 0.16, 3)], 'p': {'Radius': 0.07, 'Length': 0.05, 'Sides': 8}, 'mat': 'bare', 'mirror': True})
    for e in (-1, 1):
        if covered: lv[2].append({'kit': 'Box', 'at': [round(fx + 0.05, 3), ys, round(zs + e * 0.42, 3)], 'p': {'Size': [0.1, 0.06, 0.06]}, 'mat': 'dark', 'mirror': True})
        else:
            bh = round(ys - ytop, 3)
            lv[2].append({'kit': 'Box', 'at': [xs, round(ytop + bh / 2, 3), round(zs + e * 0.42, 3)], 'p': {'Size': [0.12, 0.06, bh]}, 'mat': 'dark', 'mirror': True})
    if not covered:
        lv[2].append({'kit': 'Stripe', 'at': [xc, round(ytop + 0.002, 3), round(zf - 0.25, 3)], 'p': {'Width': round(wf - 0.04, 3), 'Length': 0.3, 'Count': 4}, 'mirror': True})
    for k, parts in enumerate(lv):
        g = empty(f'UPG.TRACKS.{k + 1}', game_matrix(), hull)
        lay_parts(parts, g, names)
    # the shapes the game swaps in: the wide shoe, the grousered shoe, the reinforced wheel, the spoked sprocket and idler
    for nm, gr in (('KIT.SHOE1', False), ('KIT.SHOE2', True)):
        s = part(nm, 'RL.TrackShoe', {'Width': ws, 'Length': sh, 'Thick': th}, None, game_matrix(), None)
        cap = [{'kit': 'Box', 'at': [x * (ws / 2 - 0.05), 0, 0], 'p': {'Size': [0.1, sh - 0.05, th + 0.012]}, 'mat': 'bare'} for x in (-1, 1)]
        if gr: cap += [{'kit': 'Box', 'at': [x * ws / 4, round(th / 2 + 0.005, 3), 0], 'p': {'Size': [round(ws / 2 - 0.06, 3), 0.07, 0.05]}, 'mat': 'bare'} for x in (-1, 1)]  # light cleats, a gap in the middle, only 3 cm over the pad: the track keeps its run
        lay_parts(cap, s, names)
    wr, ww = R['wheelR'], tw - 0.06
    w3 = part('KIT.WHEEL3', 'RL.RoadWheel', {'Radius': wr, 'Width': ww, 'Sides': R.get('sides', 9)}, {'Hub': 'dark'}, game_matrix(), None)
    # the concept's reinforced wheel: a wide light rim ring, the painted centre, a heavy hub
    lay_parts([{'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(wr * 0.84, 3), 'Length': round(ww + 0.04, 3), 'Sides': R.get('sides', 9)}, 'mat': 'bare'},
               {'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(wr * 0.52, 3), 'Length': round(ww + 0.07, 3), 'Sides': 8}, 'mat': 'paint2'},
               {'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(wr * 0.2, 3), 'Length': round(ww + 0.12, 3), 'Sides': 6}, 'mat': 'dark'}], w3, names)
    for nm, (_, _, r), w in (('KIT.SPROCKET3', R['sprocket'], tw + 0.02), ('KIT.IDLER3', R['idler'], tw)):
        o = part(nm, 'RL.RoadWheel', {'Radius': r, 'Width': w, 'Sides': 10}, {'Rubber': 'wheel', 'Disc': 'dark'}, game_matrix(), None)
        lay_parts([{'kit': 'Box', 'rot': [a, 0, 0], 'p': {'Size': [round(w + 0.04, 3), round(r * 1.7, 3), 0.06]}, 'mat': 'bare'} for a in (0, 60, 120)]
                  + [{'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(r * 0.3, 3), 'Length': round(w + 0.1, 3), 'Sides': 6}, 'mat': 'steel'}], o, names)


def perforated(parts, x, y, z0, L, r, s, mat='dark', n=5):
    """A machine-gun barrel jacket along +z from z0, L long, radius r, with rows of cooling holes on top and on the
    outer side (s: +1 left, -1 right)."""
    parts.append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round(z0 + L / 2, 3)], 'p': {'Radius': r, 'Length': L, 'Sides': 8}, 'mat': mat})
    for i in range(n):
        z = round(z0 + (i + 0.6) * L / (n + 0.2), 3)
        parts.append({'kit': 'Box', 'at': [x, round(y + r * 0.97, 3), z], 'p': {'Size': [0.026, 0.04, 0.012]}, 'mat': 'black'})
        parts.append({'kit': 'Box', 'at': [round(x + s * r * 0.97, 3), y, z], 'p': {'Size': [0.012, 0.04, 0.026]}, 'mat': 'black'})


def muzzle(parts, x, y, z, r=0.022, tip=0.14):
    """The bare barrel out of a jacket's front at z, and its flash hider."""
    parts.append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round(z + tip / 2, 3)], 'p': {'Radius': r, 'Length': tip, 'Sides': 6}, 'mat': 'steel'})
    parts.append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round(z + tip + 0.03, 3)], 'p': {'Radius': round(r * 1.4, 3), 'Length': 0.06, 'Sides': 6}, 'mat': 'black'})


def turret_upgrades(spec, tur, gun, names):
    """The Radio and Coassiale looks (design/vehicle-modules-v2.md, B; concepts references/concepts/radio/radio-v02.webp
    and references/concepts/coassiale/coassiale-v03.webp, chosen 2026-11-29), fitted to this turret and gun.
    Radio, each level adding to the one before, on turret.radio (at: the radio box's bottom centre in the turret's
    frame; wall: true when the box hangs on the rear wall of a cast turret, false on a roof; side: where the
    mast goes, +1 left; k: size): 1 an armoured radio box with two whip aerials on spring bases; 2 a telescopic mast
    beside it with a dipole crossbar and guy wires; 3 a radome on a post, a dish, a junction box and cables.
    Coassiale, one level at a time, on gun.coax (at, len: the base gun's cylinder in the gun's frame; face: where it
    leaves the mantlet): 0 the base gun; 1 a heavy barrel with a perforated jacket; 2 a water-cooled jacket with a
    hose to a water can; 3 twin guns with perforated jackets fed by a belt from an ammunition box.
    UPG.RADIO.n are children of TURRET, UPG.COAX.n of GUN (they elevate with it); hidden until bought, except
    UPG.COAX.0, which the game shows while no level is."""
    tp = spec['turret']; rd = tp.get('radio'); cx = tp['gun'].get('coax')
    if rd:
        k = rd.get('k', 1.0); bx, by, bz = rd['at']; s = rd.get('side', 1)
        w, d, h = round(0.6 * k, 3), round(0.3 * k, 3), round(0.3 * k, 3)
        out = -1 if bz < 0 else 1                       # the box's outer face: away from the turret
        top = round(by + h, 3)
        lv = [[], [], []]
        # 1: the box, its lid, two knobs and a handle on the outer face, brackets to the wall, two whips on springs
        lv[0].append({'kit': 'Box', 'at': [bx, round(by + h / 2, 3), bz], 'p': {'Size': [w, d, h]}, 'mat': 'paint2'})
        lv[0].append({'kit': 'Box', 'at': [bx, round(top + 0.015, 3), bz], 'p': {'Size': [round(w + 0.03, 3), round(d + 0.03, 3), 0.03]}, 'mat': 'dark'})
        fo = round(bz + out * (d / 2 + 0.01), 3)        # the outer face: a dark front panel, two dials on it, a carrying handle
        lv[0].append({'kit': 'Box', 'at': [round(bx - w * 0.17, 3), round(by + h * 0.55, 3), fo], 'p': {'Size': [round(w * 0.5, 3), 0.02, round(h * 0.55, 3)]}, 'mat': 'dark'})
        for e in (-1, 1):
            lv[0].append({'kit': 'Cylinder', 'ax': 'z', 'at': [round(bx - w * 0.17 + e * w * 0.11, 3), round(by + h * 0.55, 3), round(fo + out * 0.02, 3)], 'p': {'Radius': 0.03, 'Length': 0.03, 'Sides': 6}, 'mat': 'steel'})
        lv[0].append({'kit': 'Box', 'at': [round(bx + w * 0.3, 3), round(by + h * 0.5, 3), round(fo + out * 0.015, 3)], 'p': {'Size': [0.03, 0.03, round(h * 0.55, 3)]}, 'mat': 'steel'})
        if rd.get('wall'):  # hung on a cast turret's rear wall: brackets out to the wall's inscribed circle at their height
            tq = tp['p']; inner = bz - out * d / 2
            for e in (-1, 1):
                for yy in (by + h * 0.2, by + h * 0.8):
                    xb = bx + e * w * 0.35; r = tq['Body'] + (tq['Top'] - tq['Body']) * min(1, max(0, (yy - 0.13) / (tq['Height'] / 2) - 1))  # straight to mid height, then in to Top
                    zw = out * (r - (r - r * math.cos(math.pi / tq.get('Sides', 12))) * abs(xb) / (r * math.sin(math.pi / tq.get('Sides', 12))) + 0.02); L = round(abs(zw - inner), 3)  # the wall at the bracket's lower edge, a vertex at the rear
                    lv[0].append({'kit': 'Box', 'at': [round(xb, 3), round(yy, 3), round(inner - out * L / 2, 3)], 'p': {'Size': [0.04, L, 0.04]}, 'mat': 'dark'})
        wz = round(bz + out * (d / 2 - 0.06), 3)
        for x in [round(bx + e * (w / 2 - 0.06), 3) for e in (-1, 1)]:
            lv[0].append({'kit': 'Cylinder', 'at': [x, round(top + 0.08, 3), wz], 'p': {'Radius': 0.03, 'Length': 0.1, 'Sides': 6}, 'mat': 'dark'})
            for j in range(3):
                lv[0].append({'kit': 'Cylinder', 'at': [x, round(top + 0.05 + j * 0.03, 3), wz], 'p': {'Radius': 0.042, 'Length': 0.012, 'Sides': 6}, 'mat': 'steel'})
            lv[0].append({'kit': 'Cylinder', 'at': [x, round(top + 0.13, 3), wz], 'p': {'Radius': 0.011, 'Length': round(1.5 * k, 3), 'Sides': 4, 'Base': 1.0}, 'mat': 'dark'})
        # 2: the telescopic mast in a clamp on the box's side, three sections, the dipole crossbar, guy wires
        mx = round(bx + s * (w / 2 + 0.07), 3); y0 = round(by + h * 0.15, 3)
        lv[1].append({'kit': 'Box', 'at': [round(bx + s * (w / 2 + 0.035), 3), round(by + h / 2, 3), bz], 'p': {'Size': [0.07, 0.12, round(h * 0.8, 3)]}, 'mat': 'dark'})
        y = y0
        for r, L in ((0.045, 0.75 * k), (0.034, 0.65 * k), (0.024, 0.55 * k)):
            lv[1].append({'kit': 'Cylinder', 'at': [mx, round(y, 3), bz], 'p': {'Radius': r, 'Length': round(L, 3), 'Sides': 6, 'Base': 1.0}, 'mat': 'paint2' if r > 0.03 else 'steel'})
            lv[1].append({'kit': 'Cylinder', 'at': [mx, round(y + L - 0.02, 3), bz], 'p': {'Radius': round(r + 0.012, 3), 'Length': 0.04, 'Sides': 6}, 'mat': 'dark'})
            y += L - 0.06
        ym = round(y + 0.06, 3)
        lv[1].append({'kit': 'Cylinder', 'ax': 'x', 'at': [mx, ym, bz], 'p': {'Radius': 0.018, 'Length': round(0.95 * k, 3), 'Sides': 5}, 'mat': 'steel'})
        for e in (-1, 1):
            lv[1].append({'kit': 'Cylinder', 'ax': 'x', 'at': [round(mx + e * 0.475 * k, 3), ym, bz], 'p': {'Radius': 0.03, 'Length': 0.08, 'Sides': 6}, 'mat': 'black'})
        yg = round(y0 + (ym - y0) * 0.62, 3)
        for ax_, az_ in ((bx - s * (w / 2 - 0.02), bz + out * (d / 2 - 0.02)), (bx - s * (w / 2 - 0.02), bz - out * (d / 2 - 0.02))):
            lv[1].append({'kit': 'Beam', 'a': [mx, yg, bz], 'b': [round(ax_, 3), round(top + 0.03, 3), round(az_, 3)], 't': 0.008, 'mat': 'dark'})
        lv[1].append({'kit': 'Box', 'at': [round(mx + s * 0.16, 3), round(by + 0.03, 3), bz], 'p': {'Size': [0.32, 0.04, 0.04]}, 'mat': 'dark'})
        lv[1].append({'kit': 'Beam', 'a': [mx, yg, bz], 'b': [round(mx + s * 0.31, 3), round(by + 0.05, 3), bz], 't': 0.008, 'mat': 'dark'})
        # 3: a radome on a post at the box's inner side, a dish on a yoke, a junction box and the cables between them
        rx = round(bx - s * w * 0.18, 3); rz = round(bz - out * d * 0.12, 3)
        lv[2].append({'kit': 'Cylinder', 'at': [rx, round(top + 0.03, 3), rz], 'p': {'Radius': 0.03, 'Length': round(0.32 * k, 3), 'Sides': 6, 'Base': 1.0}, 'mat': 'dark'})
        lv[2].append({'kit': 'TurretCast', 'at': [rx, round(top + 0.03 + 0.3 * k, 3), rz], 'p': {'Ring': 0.06, 'Body': round(0.17 * k, 3), 'Top': round(0.17 * k, 3), 'Height': 0.08, 'Dome': 1.0, 'Sides': 10}, 'mat': {'Paint': 'bare', 'Paint2': 'dark'}})
        dx_ = round(bx + s * w * 0.12, 3); dz = round(bz + out * d * 0.15, 3); dy = round(top + 0.03 + 0.22 * k, 3)
        lv[2].append({'kit': 'Cylinder', 'at': [dx_, round(top + 0.03, 3), dz], 'p': {'Radius': 0.025, 'Length': round(0.2 * k, 3), 'Sides': 6, 'Base': 1.0}, 'mat': 'dark'})
        lv[2].append({'kit': 'Box', 'at': [dx_, dy, dz], 'p': {'Size': [0.05, 0.1, 0.08]}, 'mat': 'dark'})
        lv[2].append({'kit': 'RoadWheel', 'at': [dx_, round(dy + 0.06, 3), round(dz + out * 0.05, 3)], 'rot': [0, -out * 50, 90], 'p': {'Radius': round(0.2 * k, 3), 'Width': 0.05, 'Sides': 10}, 'mat': {'Rubber': 'paint2', 'Disc': 'bare', 'Hub': 'dark'}})
        jx = round(bx - s * w * 0.02, 3); jz = round(bz - out * d * 0.25, 3)
        lv[2].append({'kit': 'Box', 'at': [jx, round(top + 0.08, 3), jz], 'p': {'Size': [0.14, 0.1, 0.1]}, 'mat': 'dark'})
        for ax_, az_, ay_ in ((rx, rz, top + 0.12), (dx_, dz, top + 0.1)):
            lv[2].append({'kit': 'Beam', 'a': [jx, round(top + 0.1, 3), jz], 'b': [ax_, round(ay_, 3), az_], 't': 0.022, 'mat': 'black'})
        lv[2].append({'kit': 'Beam', 'a': [round(jx + s * 0.07, 3), round(top + 0.08, 3), jz], 'b': [round(bx + s * w / 2, 3), round(by + h * 0.75, 3), jz], 't': 0.022, 'mat': 'black'})
        for i, parts in enumerate(lv):
            g = empty(f'UPG.RADIO.{i + 1}', game_matrix(), tur)
            lay_parts(parts, g, names)
    if cx:
        (x, y, zc), L, fz = cx['at'], cx['len'], cx['face']
        s = 1 if x >= 0 else -1; kc = cx.get('k', 1.3)
        rmax = abs(x) - tp['gun']['p'].get('Sleeve', 0.1) - 0.012   # a jacket stops short of the main gun's sleeve
        r1, r2, r3 = round(min(0.042 * kc, rmax), 3), round(min(0.075 * kc, rmax), 3), round(min(0.036 * kc, rmax, 0.05), 3)
        lv = [[], [], [], []]
        zm = max(zc + L / 2, fz + 0.35)                  # the base gun's muzzle; it shows from the mantlet's face
        lv[0].append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round((fz + zm) / 2, 3)], 'p': {'Radius': cx.get('r', 0.025), 'Length': round(zm - fz, 3), 'Sides': 6}, 'mat': 'dark'})
        # 1: the heavy barrel: a perforated jacket out of the mantlet, the bare barrel and its flash hider
        J = round(max(0.42, zc + L / 2 - fz), 3)
        lv[1].append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round(fz + 0.02, 3)], 'p': {'Radius': round(r1 + 0.01, 3), 'Length': 0.04, 'Sides': 8}, 'mat': 'black'})
        perforated(lv[1], x, y, fz + 0.04, J, r1, s)
        muzzle(lv[1], x, y, fz + 0.04 + J, r=round(r1 * 0.55, 3))
        # 2: the water jacket, its end caps, the hose down to a water can strapped beside the mantlet
        Jw = round(J * 0.85, 3); zw = fz + 0.03
        lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round(zw + Jw / 2, 3)], 'p': {'Radius': r2, 'Length': Jw, 'Sides': 10}, 'mat': 'paint2'})
        for z in (zw + 0.015, zw + Jw - 0.015):
            lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [x, y, round(z, 3)], 'p': {'Radius': round(r2 + 0.008, 3), 'Length': 0.03, 'Sides': 10}, 'mat': 'dark'})
        muzzle(lv[2], x, y, zw + Jw, r=round(r1 * 0.55, 3), tip=0.2)
        cxw = round(x + s * (r2 + 0.17), 3); cy = round(y - 0.14, 3); czc = round(fz + 0.12, 3)
        lv[2].append({'kit': 'Jerrycan', 'at': [cxw, cy, czc], 'rot': [0, 90, 0], 'p': {'Width': 0.22, 'Thick': 0.1, 'Height': 0.26}, 'mat': {'Mat': 'paint2', 'Rib': 'dark'}})
        lv[2].append({'kit': 'Box', 'at': [round(x + s * 0.13, 3), round(y + 0.02, 3), czc], 'p': {'Size': [0.1, 0.05, 0.03]}, 'mat': 'dark'})
        h0 = [x, round(y - r2 - 0.005, 3), round(zw + 0.08, 3)]; h1 = [round(x + s * 0.12, 3), round(y - 0.13, 3), round(zw + 0.03, 3)]  # no lower than the can's top: over the engine deck the turret turns clear
        lv[2].append({'kit': 'Cylinder', 'at': [x, round(y - r2, 3), h0[2]], 'p': {'Radius': 0.02, 'Length': 0.04, 'Sides': 6}, 'mat': 'dark'})
        lv[2].append({'kit': 'Beam', 'a': h0, 'b': h1, 't': 0.03, 'mat': 'rubber'})
        lv[2].append({'kit': 'Beam', 'a': h1, 'b': [round(cxw - s * 0.04, 3), round(cy + 0.27, 3), czc], 't': 0.03, 'mat': 'rubber'})
        # 3: twin guns side by side, a receiver block across them, the ammunition box outboard, the belt over to the guns
        x2 = round(x + s * (2 * r3 + 0.025), 3)
        for xx in (x, x2):
            perforated(lv[3], xx, y, fz + 0.1, round(J - 0.04, 3), r3, s, n=4)
            muzzle(lv[3], xx, y, fz + 0.06 + J, r=round(r3 * 0.55, 3))
        lv[3].append({'kit': 'Box', 'at': [round((x + x2) / 2, 3), y, round(fz + 0.05, 3)], 'p': {'Size': [round(abs(x2 - x) + 2 * r3 + 0.04, 3), 0.1, round(2 * r3 + 0.05, 3)]}, 'mat': 'dark'})
        lv[3].append({'kit': 'Box', 'at': [round((x + x2) / 2, 3), round(y + 0.075, 3), round(fz + 0.05, 3)], 'p': {'Size': [0.16, 0.08, 0.02]}, 'mat': 'steel'})
        ax_ = round(x2 + s * 0.17, 3)
        lv[3].append({'kit': 'Box', 'at': [ax_, round(y - 0.03, 3), round(fz + 0.09, 3)], 'p': {'Size': [0.14, 0.22, 0.2]}, 'mat': 'paint2'})
        lv[3].append({'kit': 'Box', 'at': [ax_, round(y + 0.075, 3), round(fz + 0.09, 3)], 'p': {'Size': [0.15, 0.23, 0.015]}, 'mat': 'dark'})
        b0 = [round(ax_ - s * 0.03, 3), round(y + 0.09, 3), round(fz + 0.07, 3)]; b1 = [round(x2 + s * 0.06, 3), round(y + 0.14, 3), round(fz + 0.06, 3)]; b2 = [round((x + x2) / 2, 3), round(y + 0.09, 3), round(fz + 0.06, 3)]
        lv[3].append({'kit': 'Beam', 'a': b0, 'b': b1, 'w': 0.07, 't': 0.03, 'mat': 'brass'})
        lv[3].append({'kit': 'Beam', 'a': b1, 'b': b2, 'w': 0.07, 't': 0.03, 'mat': 'brass'})
        for i, parts in enumerate(lv):
            g = empty(f'UPG.COAX.{i}', game_matrix(), gun)
            lay_parts(parts, g, names)


def armor_upgrades(spec, hull, tur, names):
    """The Corazza looks (design/vehicle-modules-v2.md, B; concept references/concepts/corazza/corazza-v01.webp,
    chosen 2026-11-29), each level adding to the one before, fitted to this hull from spec.armor:
    1 welded plates on two rails across the glacis (front: x the half width covered, off the stand-off from the
    glacis for the rails, s the stretch down the slope [from, to] in metres from its top edge, cols how many plates);
    2 spaced plates bolted along the upper hull's sides (side: face the hull's side at the panels' height, x the
    panels' inner face, y and z their extent, rails the heights of the stand-off rails to the hull, none when the
    panels stand on the fender: foot, the bar's inner x);
    3 thick composite blocks bolted over the glacis plates (comp: s the centre down the slope, len their length) and
    on the turret's cheeks (cheek: on a cast turret ang the flat's bearing from the front, w h t its size; on a
    welded wedge turret taken from its own cheek faces).
    The glacis is the hull kit's own plane (Roof, GlacisTop, Nose, Length), so the plates follow it on every hull.
    UPG.ARMOR.n are children of HULL; the turret's blocks are UPG.ARMORT.3 under TURRET (they turn with it)."""
    A = spec.get('armor')
    if not A: return
    hp = spec['hull']['p']; hz = hp['Length'] / 2
    a = math.atan2(hp['Roof'] - hp['Nose'], hz - hp['GlacisTop']); ad = round(math.degrees(a), 2)
    n = Vector((0, math.cos(a), math.sin(a))); d = Vector((0, -math.sin(a), math.cos(a)))   # out of the glacis; down it
    top = Vector((0, hp['Roof'], hp['GlacisTop']))
    on = lambda x, s, h: [round(v, 3) for v in (top + d * s + n * h + Vector((x, 0, 0))).to_tuple()]
    lv = [[], [], []]; tl = []
    F = A['front']; off = F.get('off', 0.08); s0, s1 = F['s']; X = F['x']; cols = F.get('cols', 3)
    PT = 0.05                                             # plate thickness
    # 1: two rails across, held off the glacis by a post at each end (what the hull already carries on its glacis,
    # lamps and plates, stays under them), the plates on the rails, a little askew as welded by hand; one in four rusted
    for s in (s0 + 0.18 * (s1 - s0), s0 + 0.82 * (s1 - s0)):
        lv[0].append({'kit': 'Box', 'at': on(0, s, off - 0.02), 'rot': [ad, 0, 0], 'p': {'Size': [round(2 * X + 0.06, 3), 0.08, 0.04]}, 'mat': 'dark'})
        for px in F.get('posts', [-X, X]):  # where the glacis is clear down to the steel
            lv[0].append({'kit': 'Box', 'at': on(round(px, 3), s, (off - 0.04) / 2), 'rot': [ad, 0, 0], 'p': {'Size': [0.06, 0.06, round(off - 0.04, 3)]}, 'mat': 'dark'})
    cw = 2 * X / cols
    for i in range(cols):
        x = -X + (i + 0.5) * cw
        lv[0].append({'kit': 'Plate', 'at': on(round(x, 3), (s0 + s1) / 2, off), 'rot': [ad, 0, [0, 2, -2, 1][i % 4]], 'p': {'Width': round(cw - 0.05, 3), 'Length': round(s1 - s0, 3), 'Thick': PT},
                      'mat': {'Mat': ['plate', 'bare', 'plate', 'rust'][i % 4]}})
    # 2: the side panels, a row of bolted plates standing off the upper hull, on rails or on the fender
    S = A['side']; (y0, y1), (z0, z1) = S['y'], S['z']; xs = S['x']
    m = max(1, round((z1 - z0) / 0.95)); pl = (z1 - z0) / m
    for i in range(m):
        lv[1].append({'kit': 'Plate', 'at': [xs, round((y0 + y1) / 2, 3), round(z0 + (i + 0.5) * pl, 3)], 'rot': [0, 0, -90], 'p': {'Width': round(y1 - y0, 3), 'Length': round(pl - 0.04, 3), 'Thick': PT},
                      'mat': {'Mat': ['plate', 'bare', 'paint2', 'plate', 'bare', 'rust'][i % 6]}, 'mirror': True})
    for y in S.get('rails', []):
        w = round(xs - S['face'], 3)
        lv[1].append({'kit': 'Box', 'at': [round(S['face'] + w / 2, 3), y, round((z0 + z1) / 2, 3)], 'p': {'Size': [w, round(z1 - z0 - 0.1, 3), 0.06]}, 'mat': 'dark', 'mirror': True})
    if S.get('foot'):  # standing on the fender: a bar along the panels' foot
        fx0 = S['foot']; fx1 = xs + PT + 0.02
        lv[1].append({'kit': 'Box', 'at': [round((fx0 + fx1) / 2, 3), round(y0 - 0.02, 3), round((z0 + z1) / 2, 3)], 'p': {'Size': [round(fx1 - fx0, 3), round(z1 - z0, 3), 0.04]}, 'mat': 'dark', 'mirror': True})
    # 3: composite blocks over the glacis plates, two bolt heads each
    Cp = A['comp']; bt = Cp.get('t', 0.14); bl = Cp.get('len', 0.5); h0 = off + PT + 0.005
    for i in range(cols):
        x = round(-X + (i + 0.5) * cw, 3); bw = round(cw - 0.1, 3)
        lv[2].append({'kit': 'Box', 'at': on(x, Cp['s'], h0 + bt / 2), 'rot': [ad, 0, 0], 'p': {'Size': [bw, bl, bt]}, 'mat': ['bare', 'plate'][i % 2]})
        for e in (-1, 1):
            lv[2].append({'kit': 'Box', 'at': on(round(x + e * (bw / 2 - 0.08), 3), Cp['s'], h0 + bt + 0.01), 'rot': [ad, 0, 0], 'p': {'Size': [0.06, 0.06, 0.02]}, 'mat': 'dark'})
    # 3: the turret's cheeks
    tp = spec['turret']; q = tp['p']; Ck = A.get('cheek', {})
    if tp['kit'] == 'TurretCast':
        th = math.radians(Ck.get('ang', 45)); f = q['Body'] * math.cos(math.pi / q.get('Sides', 12)); t = Ck.get('t', 0.14)
        r = f + 0.03 + t / 2; w, h = Ck.get('w', 0.42), Ck.get('h', q['Height'] * 0.7); yc = 0.1 + h / 2 + 0.01  # clear of the faceted body's corners
        blocks = [((r * math.sin(th), yc, r * math.cos(th)), (0, math.degrees(th), 0), (w, h, t))]
    else:  # a welded wedge: the cheek face from the front face's corner back to the full width, leaning in as the kit leans it
        hf, hw, Fr, Ch, H = q['Face'] / 2, q['Width'] / 2, q['Front'], q['Cheek'], q['Height']
        A0, B0 = Vector((hf, 0, Fr)), Vector((hw, 0, Fr - Ch)); e = B0 - A0; nb = Vector((-e.z, 0, e.x)).normalized()
        if nb.x < 0: nb = -nb
        mid = (A0 + B0) / 2; sxk, szk = q.get('Side', 0) / hw, q.get('Rake', 0) / Fr
        hi = Vector((mid.x * (1 - sxk), 0, mid.z * (1 - szk))); lean = math.atan2(-(hi - mid).dot(nb), H)
        pm = Vector((mid.x * (1 - sxk * 0.5), 0.08 + H * 0.5, mid.z * (1 - szk * 0.5)))
        t = Ck.get('t', 0.2); w = round(e.length * Ck.get('wk', 0.55), 3); h = round(H * 0.8 / math.cos(lean), 3)
        nt = Vector((nb.x * math.cos(lean), math.sin(lean), nb.z * math.cos(lean)))
        c = pm + nt * (t / 2 + 0.03); th = math.atan2(nb.x, nb.z)
        blocks = [(c.to_tuple(), (-math.degrees(lean), math.degrees(th), 0), (w, h, t))]
    for (cx, cy, cz), rot, (w, h, t) in blocks:
        tl.append({'kit': 'Box', 'at': [round(cx, 3), round(cy, 3), round(cz, 3)], 'rot': [round(v, 2) for v in rot], 'p': {'Size': [round(w, 3), round(t, 3), round(h, 3)]}, 'mat': 'plate', 'mirror': True})
        o = Vector((cx, cy, cz)); R = Euler([math.radians(v) for v in rot], 'XYZ').to_matrix()
        for ex in (-1, 1):
            for ey in ((-1, 1) if w > 0.6 else (1,)):  # bolt heads on its face: four, or two along the top of a small block
                p = o + R @ Vector((ex * (w / 2 - 0.07), ey * (h / 2 - 0.07), t / 2 + 0.01))
                tl.append({'kit': 'Box', 'at': [round(v, 3) for v in p.to_tuple()], 'rot': [round(v, 2) for v in rot], 'p': {'Size': [0.06, 0.02, 0.06]}, 'mat': 'dark', 'mirror': True})
    for i, parts in enumerate(lv):
        g = empty(f'UPG.ARMOR.{i + 1}', game_matrix(), hull)
        lay_parts(parts, g, names)
    g = empty('UPG.ARMORT.3', game_matrix(), tur)
    lay_parts(tl, g, names)


# A mount's frame on the hull: u across the face, v up it, w out of it. rear: out of the rear plate (-z); side: out of
# the left side (+x, mirrored to the right); top: up out of the deck (v runs to the rear).
FACES = {
    'rear': {'P': lambda o, u, v, w: (o[0] + u, o[1] + v, o[2] - w), 'ax': {'u': 'x', 'v': 'y', 'w': 'z'},
             'size': lambda du, dv, dw: [du, dw, dv], 'grille': ([-90, 0, 0], 'uv')},
    'side': {'P': lambda o, u, v, w: (o[0] + w, o[1] + v, o[2] + u), 'ax': {'u': 'z', 'v': 'y', 'w': 'x'},
             'size': lambda du, dv, dw: [dw, du, dv], 'grille': ([0, 0, -90], 'vu')},
    'top': {'P': lambda o, u, v, w: (o[0] + u, o[1] + w, o[2] - v), 'ax': {'u': 'x', 'v': 'z', 'w': 'y'},
            'size': lambda du, dv, dw: [du, dv, dw], 'grille': ([0, 0, 0], 'uv')},
}


def mount(E):
    """The part makers for one mount (E: at, face, mirror): box(u, v, w, du, dv, dw), cyl(axis, u, v, w, r, len),
    grille(u, v, w, du, dv, slats), each in the mount's frame."""
    F = FACES[E.get('face', 'rear')]; o = E['at']; mi = E.get('mirror', False)
    at = lambda u, v, w: [round(c, 3) for c in F['P'](o, u, v, w)]
    def box(u, v, w, du, dv, dw, mat='dark'):
        return {'kit': 'Box', 'at': at(u, v, w), 'p': {'Size': [round(s, 3) for s in F['size'](du, dv, dw)]}, 'mat': mat, 'mirror': mi}
    def cyl(a, u, v, w, r, L, mat='rust', sides=6):
        return {'kit': 'Cylinder', 'ax': F['ax'][a], 'at': at(u, v, w), 'p': {'Radius': r, 'Length': round(L, 3), 'Sides': sides}, 'mat': mat, 'mirror': mi}
    def grille(u, v, w, du, dv, slats):
        rot, ord_ = F['grille']; wd, ln = (du, dv) if ord_ == 'uv' else (dv, du)
        return {'kit': 'Grille', 'at': at(u, v, w), 'rot': rot, 'p': {'Width': round(wd, 3), 'Length': round(ln, 3), 'Slats': slats}, 'mat': {'Well': 'black', 'Slat': 'dark'}, 'mirror': mi}
    return box, cyl, grille


def engine_upgrades(spec, hull, names):
    """The Motore looks (design/vehicle-modules-v2.md, B; concept references/concepts/motore/motore-v02.webp, chosen
    2026-11-29), each level adding to the one before, placed by spec.engine on this hull's rear, clear of its load:
    1 a silencer on brackets (muffler: at the brackets' foot on the face, off its stand-off, len, brk the brackets'
    u, up the tail pipes' rise), a perforated heat shield over it, two tail pipes turned up at its ends;
    2 an armoured engine box with a louvred grille and a pipe up each side (box: at, off, size [du, dv, dw], brk);
    3 a turbocharger (turbo: at, off, out -1 to turn its outlet down), an intercooler with its fins (cooler: at, off, size) and two tall exhaust
    stacks with rain flaps (stacks: at the left stack's foot, h; mirrored).
    Everything stays out of the turret's free zone (the gun and the bustle turn over the deck), so on a low hull the
    stacks are short. bars: plain steel bars [corner, corner] per level that tie a part to the hull where its brackets cannot reach.
    UPG.ENGINE.n are children of HULL."""
    E = spec.get('engine')
    if not E: return
    lv = [[], [], []]
    def stand(P, E, du):  # brackets from the face out to the stand-off
        box = mount(E)[0]; off = E.get('off', 0)
        if off > 0:
            for ub in E.get('brk', [-du * 0.3, du * 0.3]): P.append(box(ub, 0, off / 2, 0.06, 0.08, off))
        return off
    # 1: the silencer
    M = E['muffler']; box, cyl, _ = mount(M); L = M['len']; r = M.get('r', 0.11); c = stand(lv[0], M, L) + r - 0.01
    lv[0].append(cyl('u', 0, 0, c, r, L, 'bare', 8))
    sw = c + r * 0.85 + 0.015
    lv[0].append(box(0, 0, sw, L * 0.78, r * 1.7, 0.03, 'steel'))
    for i in range(5):
        lv[0].append(box((i - 2) * L * 0.15, (i % 2 - 0.5) * r * 0.7, sw + 0.018, 0.05, 0.04, 0.008, 'black'))
    up = M.get('up', 0.32)
    for e in (-1, 1):
        x = e * (L / 2 + 0.1)
        lv[0] += [cyl('u', e * (L / 2 + 0.03), 0, c, 0.045, 0.18), cyl('v', x, up / 2 - 0.04, c, 0.045, up + 0.04)]
    # 2: the armoured engine box
    B = E['box']; box, cyl, grille = mount(B); du, dv, dw = B['size']; w0 = stand(lv[1], B, du)
    lv[1] += [box(0, 0, w0 + dw / 2, du, dv, dw, 'plate'), grille(0, 0, w0 + dw, du - 0.12, dv - 0.12, max(3, round((dv - 0.12) / 0.09)))]
    for e in (-1, 1):
        lv[1].append(cyl('v', e * (du / 2 + 0.04), 0, w0 + dw * 0.5, 0.05, dv * 0.85))
    # 3: the turbocharger, the intercooler, the stacks
    T = E['turbo']; box, cyl, _ = mount(T); w0 = stand(lv[2], T, 0.2); ou = T.get('out', 1)  # the outlet up, or down
    lv[2] += [box(0, 0, w0 + 0.05, 0.14, 0.14, 0.1), cyl('w', 0, 0, w0 + 0.17, 0.16, 0.14, 'steel', 10), cyl('w', 0, 0, w0 + 0.255, 0.06, 0.04, 'dark'),
              cyl('u', 0.2, 0.06 * ou, w0 + 0.17, 0.075, 0.24, 'bare'), cyl('v', -0.08, 0.27 * ou, w0 + 0.17, 0.06, 0.26)]
    K = E['cooler']; box, cyl, grille = mount(K); du, dv, dw = K['size']; w0 = stand(lv[2], K, du)
    lv[2] += [box(0, 0, w0 + dw / 2, du, dv, dw, 'dark'), grille(0, 0, w0 + dw, du - 0.06, dv - 0.06, max(3, round((dv - 0.06) / 0.06)))]
    for e in (-1, 1): lv[2].append(cyl('v', e * (du / 2 + 0.03), 0, w0 + dw / 2, 0.045, dv * 0.8))
    S = E['stacks']; x, y0, z = S['at']; h = S['h']; sr = S.get('r', 0.075)
    st = lambda kit, at, p, mat, **k: dict({'kit': kit, 'at': [round(a, 3) for a in at], 'p': p, 'mat': mat, 'mirror': True}, **k)
    lv[2] += [st('Cylinder', (x, y0 + h / 2, z), {'Radius': sr, 'Length': h, 'Sides': 6}, 'rust'),
              st('Box', (x, y0 + h - 0.01, z - sr * 0.4), {'Size': [sr * 2.4, sr * 2.6, 0.02]}, 'dark', rot=[-25, 0, 0])]
    for k, bars in enumerate(E.get('bars', [[], [], []])):
        for a, b in bars:
            c = [(a[i] + b[i]) / 2 for i in range(3)]; d = [abs(a[i] - b[i]) for i in range(3)]
            lv[k].append({'kit': 'Box', 'at': [round(v, 3) for v in c], 'p': {'Size': [round(d[0], 3), round(d[2], 3), round(d[1], 3)]}, 'mat': 'dark', 'mirror': True})
    for i, parts in enumerate(lv):
        g = empty(f'UPG.ENGINE.{i + 1}', game_matrix(), hull)
        lay_parts(parts, g, names)


WEAPON_TAG = {'ac25': 'WAC25', 'c105': 'W105', 'c75': 'WC75', 'flamer': 'WFLAM',
              'gl': 'WGL', 'rl': 'WRL', 'railgun': 'WRAIL', 'laser': 'WLAS', 'howitzer': 'WHOW', 'mlrs': 'WMLRS'}


def weapon_upgrades(spec, gun, names):
    """The main weapons drawn in Blender (design/vehicle-modules-v2.md, B; concepts references/concepts/cannoncino25/
    cannoncino25-v01.webp, references/concepts/cannone105/cannone105-v01.webp and the two below, chosen 2026-11-29), each fitted
    to this gun from turret.gun.weapons (len: the muzzle's distance from the trunnions; k: the size) and the
    mantlet's face (gun.coax.face). Everything stands forward of the face: the turret hides the rest.
    UPG.<tag>.0 is the weapon itself, which the game shows in place of the plain barrel when that weapon is mounted;
    .1-.3 the Arma principale levels on it, each adding to the one before:
    25 mm: 0 the receiver box, the sleeve, the barrel, the brake, the ammunition box and its chute; 1 a perforated
    cooling jacket; 2 a ranging gun on top and the front sight; 3 the double-baffle brake and an armoured ammo box
    lid. 105 mm: 0 the slanted mantlet plate (on the far side of the coaxial, which keeps its port), the stepped
    barrel, the bore evacuator; 1 the segmented thermal sleeve; 2 the clamp bands and a laser box on the plate; 3 the muzzle reference sensor and a striped armour
    plate. 75 mm (concept references/concepts/cannone75/cannone75-v02.webp): 0 the stepped barrel, the recoil
    cylinder over it, the double-baffle brake; 1 thermal sleeve bands; 2 the bore evacuator and a rangefinder on the
    recoil cylinder; 3 a bigger brake ring and the muzzle reference sensor. Flamethrower (concept references/concepts/
    lanciafiamme/lanciafiamme-v01.webp): 0 the fuel housing clear of the coaxial, the fuel bottle on its far side, the
    nozzle barrel with its fuel pipes, the nozzle and the pilot burner under it (the game lights the pilot flame at the
    muzzle); 1 a perforated heat shield; 2 a second bottle on the first; 3 a fan nozzle with twin igniters in a guard cage.
    FX.muzzle.<tag> marks each muzzle. UPG.<tag>.n are children of GUN."""
    gp = spec['turret']['gun']; Wp = gp.get('weapons')
    if not Wp: return
    f = gp.get('coax', {}).get('face', 0.05); sx = gp.get('coax', {}).get('at', [0.17])[0]; s = 1 if sx >= 0 else -1
    cylz = lambda z0, z1, r, mat='dark', sides=8, x=0, y=0: {'kit': 'Cylinder', 'ax': 'z', 'at': [round(x, 3), round(y, 3), round((z0 + z1) / 2, 3)], 'p': {'Radius': round(r, 3), 'Length': round(z1 - z0, 3), 'Sides': sides}, 'mat': mat}
    bx = lambda x, y, z, sx_, sy, sz, mat='paint2', rot=None: dict({'kit': 'Box', 'at': [round(x, 3), round(y, 3), round(z, 3)], 'p': {'Size': [round(sx_, 3), round(sz, 3), round(sy, 3)]}, 'mat': mat}, **({'rot': rot} if rot else {}))
    cylx = lambda x, y, z, r, w, mat='dark', sides=8: {'kit': 'Cylinder', 'ax': 'x', 'at': [round(x, 3), round(y, 3), round(z, 3)], 'p': {'Radius': round(r, 3), 'Length': round(w, 3), 'Sides': sides}, 'mat': mat}
    for wid, W in Wp.items():
        tag = WEAPON_TAG[wid]; k = W.get('k', 1.0); L = W['len']; lv = [[], [], [], []]
        if wid == 'ac25':
            rw, rh, rl = 0.2 * k, 0.24 * k, 0.5 * k; z0 = f + 0.01; zr = z0 + rl; rb = 0.032 * k   # the receiver, the barrel
            lv[0] += [bx(0, 0, z0 + rl / 2, rw, rh, rl), bx(0, rh / 2 + 0.012, z0 + rl * 0.45, rw * 0.7, 0.024, rl * 0.7, 'dark'),
                      cylz(zr, zr + 0.3 * k, 0.055 * k, 'paint2'), cylz(zr + 0.25 * k, L - 0.1, rb, 'steel', 6), cylz(L - 0.13, L, 0.05 * k, 'black', 6)]
            ax_ = -s * (rw / 2 + 0.08 * k)                                   # the ammo box away from the coaxial's side
            lv[0] += [bx(ax_, -0.02, z0 + rl * 0.5, 0.15 * k, 0.2 * k, 0.28 * k, 'paint2'), bx(ax_, 0.09 * k, z0 + rl * 0.5, 0.16 * k, 0.02, 0.29 * k, 'dark'),
                      bx(-s * (rw / 2 + 0.003), 0.03, z0 + rl * 0.5, 0.01, 0.06, 0.12, 'dark')]
            # 1: the cooling jacket over the barrel's middle
            perforated(lv[1], 0, 0, zr + 0.32 * k, round((L - zr) * 0.45, 3), round(0.05 * k, 3), s, mat='dark', n=5)
            # 2: the ranging gun on top of the receiver, its own little receiver; the front sight post at the muzzle
            yt = rh / 2 + 0.024 + 0.035 * k
            lv[2] += [bx(0, yt, z0 + rl * 0.35, 0.07 * k, 0.07 * k, 0.22 * k, 'dark'), cylz(z0 + rl * 0.46, z0 + rl * 1.7, 0.018 * k, 'black', 6, 0, yt),
                      bx(0, 0.065 * k, L - 0.2, 0.025, 0.07 * k, 0.03, 'dark')]
            # 3: the double-baffle brake, the armoured lid over the ammo box
            lv[3] += [cylz(L - 0.2, L + 0.02, 0.06 * k, 'black', 6), bx(0, 0, L - 0.11, 0.17 * k, 0.07 * k, 0.03, 'dark'), bx(0, 0, L - 0.03, 0.17 * k, 0.07 * k, 0.03, 'dark'),
                      bx(ax_ - s * 0.08 * k, -0.01, z0 + rl * 0.5, 0.02, 0.24 * k, 0.32 * k, 'plate')]
        elif wid == 'c75':
            sl = gp['p'].get('Sleeve', 0.1); rb = W.get('r', 0.06) * k; r0 = min(rb * 1.4, sl); z0 = f + 0.01
            rc = 0.07 * k; yc = sl + rc                                                        # the recoil cylinder over the barrel
            lv[0] += [cylz(z0, z0 + 0.7 * k, r0, 'paint2'), cylz(z0 + 0.7 * k, L - 0.25 * k, rb, 'paint2'),
                      cylz(z0, z0 + 0.75 * k, rc, 'paint2', 8, 0, yc), cylz(z0 + 0.75 * k, z0 + 0.79 * k, rc * 0.7, 'dark', 8, 0, yc),
                      bx(0, (r0 + yc - rc) / 2 + 0.005, z0 + 0.35 * k, 0.08 * k, yc - rc - r0 + 0.02, 0.06, 'dark'),
                      bx(0, (r0 + yc - rc) / 2 + 0.005, z0 + 0.68 * k, 0.08 * k, yc - rc - r0 + 0.02, 0.06, 'dark'),
                      cylz(z0 + 0.3 * k, z0 + 0.35 * k, rc * 1.1, 'dark', 8, 0, yc)]
            bz = L - 0.25 * k                                                                    # the double-baffle brake
            lv[0] += [cylz(bz, L, rb * 1.5, 'dark', 8), bx(0, 0, bz + 0.07 * k, rb * 3.4, rb * 1.4, 0.035, 'black'), bx(0, 0, bz + 0.17 * k, rb * 3.4, rb * 1.4, 0.035, 'black')]
            # 1: thermal sleeve bands along the barrel
            for i in range(4): lv[1].append(cylz(z0 + 0.85 * k + i * 0.14 * k, z0 + 0.89 * k + i * 0.14 * k, rb * 1.25, 'dark', 8))
            # 2: the bore evacuator halfway, a rangefinder box on the recoil cylinder's back
            zm = (z0 + 0.79 * k + bz) / 2
            lv[2] += [cylz(zm - 0.13 * k, zm + 0.13 * k, rb * 1.55, 'paint2', 10),
                      bx(0, yc + rc + 0.055 * k, z0 + 0.14 * k, 0.2 * k, 0.11 * k, 0.16 * k, 'dark'), cylz(z0 + 0.22 * k, z0 + 0.25 * k, 0.03 * k, 'lens', 8, 0.05 * k, yc + rc + 0.055 * k)]
            # 3: a bigger brake ring, the muzzle reference sensor on a band
            lv[3] += [cylz(bz - 0.04, bz, rb * 1.75, 'dark', 8), cylz(bz - 0.16 * k, bz - 0.12 * k, rb * 1.3, 'dark', 8), bx(0, rb * 1.3 + 0.03, bz - 0.14 * k, 0.07, 0.06, 0.08, 'dark')]
        elif wid == 'flamer':
            sl = gp['p'].get('Sleeve', 0.1); hw, hh, hl = 0.28 * k, 0.36 * k, 0.45 * k; z0 = f + 0.01  # the fuel housing, clear of the coaxial
            xa, xb = -s * hw, s * sl; pc = (xa + xb) / 2; yh = 0.04 * k                       # a little high: turned over the deck it clears the load
            lv[0] += [bx(pc, yh, z0 + hl / 2, abs(xb - xa), hh, hl, 'paint2'), bx(pc, yh + hh / 2 + 0.012, z0 + hl / 2, abs(xb - xa) * 0.8, 0.024, hl * 0.8, 'dark'),
                      {'kit': 'Stripe', 'at': [round(xa + s * 0.003, 3), round(yh + hh * 0.2, 3), round(z0 + hl * 0.25, 3)], 'rot': [0, 0, round(s * 90, 1)], 'p': {'Width': round(hh * 0.45, 3), 'Length': round(hl * 0.3, 3), 'Count': 4}}]
            rb = 0.065 * k; zn = L - 0.28 * k                                                    # the nozzle barrel, the nozzle, the igniter
            lv[0] += [cylz(z0 + hl, zn, rb, 'paint2'), cylz(zn, L, rb * 1.35, 'steel', 8), cylz(zn - 0.03, zn + 0.02, rb * 1.5, 'dark', 8),
                      bx(0, -rb * 1.35 - 0.02, L - 0.06, 0.05, 0.05, 0.12, 'dark'), bx(0, -rb * 1.35 - 0.03, L + 0.015, 0.03, 0.02, 0.05, 'black')]
            for e in (-1, 1):                                                                    # two fuel pipes along under the barrel
                lv[0].append(cylz(z0 + hl, zn - 0.02, 0.02 * k, 'steel', 6, e * rb * 0.75, -rb * 0.95))
            bxo = xa - s * 0.1 * k                                                               # the fuel bottle on the far side
            lv[0] += [cylz(z0 + 0.04, z0 + hl - 0.04, 0.1 * k, 'paint2', 8, bxo, 0.04 * k)]
            for zz in (z0 + 0.13 * k, z0 + 0.32 * k): lv[0].append(cylz(zz, zz + 0.03, 0.108 * k, 'rust', 8, bxo, 0.04 * k))
            # 1: a perforated heat shield over the nozzle barrel
            perforated(lv[1], 0, 0, round(zn - 0.42 * k, 3), round(0.38 * k, 3), round(rb * 1.4, 3), s, mat='steel', n=5)
            # 2: a second bottle on top of the first (under it, turned over the deck, it would sweep the load)
            lv[2] += [cylz(z0 + 0.04, z0 + hl - 0.04, 0.09 * k, 'paint2', 8, bxo, 0.23 * k)]
            for zz in (z0 + 0.13 * k, z0 + 0.32 * k): lv[2].append(cylz(zz, zz + 0.03, 0.098 * k, 'rust', 8, bxo, 0.23 * k))
            # 3: a wide fan nozzle with twin igniters and a guard cage round it
            lv[3] += [bx(0, 0, L + 0.04, rb * 3.2, rb * 1.1, 0.1, 'steel')]
            for e in (-1, 1):
                lv[3] += [bx(e * rb * 1.3, -rb * 0.8, L + 0.07, 0.03, 0.03, 0.05, 'black'),
                          bx(e * rb * 2.1, 0, L + 0.05, 0.02, rb * 2.4, 0.24, 'steel'), bx(0, e * rb * 1.2, L + 0.05, rb * 4.2, 0.02, 0.24, 'steel')]
        elif wid == 'gl':  # concept references/concepts/lanciagranate/lanciagranate-v02.webp
            sl = gp['p'].get('Sleeve', 0.1); rw, rh, rl = 0.26 * k, 0.22 * k, 0.46 * k; z0 = f + 0.01   # the receiver, clear of the coaxial
            xb = s * sl; xa = xb - s * rw; pc = (xa + xb) / 2; rb = 0.05 * k
            lv[0] += [bx(pc, 0, z0 + rl / 2, rw, rh, rl), bx(pc, rh / 2 + 0.012, z0 + rl * 0.45, rw * 0.6, 0.024, rl * 0.7, 'dark'),
                      bx(pc, 0, z0 + rl + 0.015, rw * 0.9, rh * 0.9, 0.03, 'dark'),
                      cylz(z0 + rl, L - 0.13 * k, rb, 'paint2'), cylz(L - 0.15 * k, L, 0.065 * k, 'black', 6), bx(0, 0, L - 0.07 * k, 0.15 * k, 0.03, 0.035, 'dark')]
            xd = xa - s * 0.06 * k; yd = -0.03 * k                                               # the drum on the far side, its feed
            lv[0] += [cylx(xd, yd, z0 + rl * 0.45, 0.13 * k, 0.12 * k, 'paint2', 10), cylx(xd - s * 0.01, yd, z0 + rl * 0.45, 0.05 * k, 0.12 * k, 'dark', 8),
                      bx(xa - s * 0.004, 0.02 * k, z0 + rl * 0.45, 0.012, 0.08 * k, 0.1 * k, 'dark')]
            # 1: a second drum beside the first
            xd2 = xd - s * 0.12 * k
            lv[1] += [cylx(xd2, yd, z0 + rl * 0.45, 0.13 * k, 0.12 * k, 'paint2', 10), cylx(xd2 - s * 0.01, yd, z0 + rl * 0.45, 0.05 * k, 0.12 * k, 'dark', 8)]
            # 2: a perforated cooling jacket on the barrel
            perforated(lv[2], 0, 0, round(z0 + rl + 0.05 * k, 3), round((L - 0.15 * k - z0 - rl) * 0.75, 3), round(0.068 * k, 3), s, mat='dark', n=4)
            # 3: a sight box with its ranging laser on the receiver's front, an armoured cover over the drums
            ys = rh / 2 + 0.045 * k
            lv[3] += [bx(pc, ys, z0 + rl * 0.8, 0.09 * k, 0.09 * k, 0.15 * k, 'dark'), cylz(z0 + rl * 0.8 + 0.075 * k, z0 + rl * 0.8 + 0.095 * k, 0.03 * k, 'lens', 8, pc, ys),
                      cylz(z0 + rl * 0.8, z0 + rl * 0.8 + 0.14 * k, 0.015 * k, 'black', 6, pc + s * 0.06 * k, ys),
                      bx(xd - s * 0.06 * k, yd + 0.13 * k + 0.008, z0 + rl * 0.45, 0.28 * k, 0.02, 0.3 * k, 'plate')]
        elif wid == 'rl':  # concept references/concepts/lanciarazzi/lanciarazzi-v02.webp
            sl = gp['p'].get('Sleeve', 0.1); pw, ph = 0.36 * k, 0.34 * k; z0 = f + 0.14 * k; pl = L - z0  # the pod of four tubes, no taller than the mantlet,
            xb = s * sl; xa = xb - s * pw; pc = (xa + xb) / 2; yp = ph / 2 - 0.07 * k                   # raised: turned over the deck it clears the load
            lv[0] += [bx(pc - s * 0.02 * k, yp, z0 - 0.03 * k, pw + 0.04 * k, ph + 0.04 * k, 0.06 * k, 'paint2'),          # its mantlet plate
                      bx(pc, yp, z0 + pl / 2, pw, ph, pl), bx(pc, yp + ph / 2 + 0.01, L - 0.03, pw, 0.02, 0.05, 'dark'),
                      cylz(f + 0.01, z0 - 0.06 * k + 0.005, min(0.06 * k, sl), 'paint2', 8)]              # on the cradle's stub
            for zz in (z0 + 0.25 * pl, z0 + 0.7 * pl): lv[0].append(bx(pc, yp, zz, pw + 0.02, ph + 0.02, 0.04, 'dark'))
            for i in (-1, 1):
                for j in (-1, 1): lv[0].append(cylz(L - 0.03, L + 0.005, 0.06 * k, 'black', 8, pc + i * pw / 4, yp + j * ph / 4))
            # 1: a blast deflector over the pod's back, leaning back
            lv[1].append({'kit': 'Beam', 'a': [round(pc, 3), round(yp + ph / 2 - 0.005, 3), round(z0 + 0.12 * k, 3)], 'b': [round(pc, 3), round(yp + ph / 2 + 0.13 * k, 3), round(z0 + 0.01, 3)], 'w': round(pw * 0.9, 3), 't': 0.02, 'mat': 'plate'})
            # 2: the six-tube pod: a third column on the far side, the same height
            xc = xa - s * pw / 4
            lv[2] += [bx(xc + s * 0.005, yp, z0 + pl / 2, pw / 2 + 0.01, ph, pl)]
            for j in (-1, 1): lv[2].append(cylz(L - 0.03, L + 0.005, 0.06 * k, 'black', 8, xc, yp + j * ph / 4))
            # 3: a guidance sight with a big lens on the pod's far side, its cable back to the plate
            xg = xa - s * (pw / 2 + 0.07 * k - 0.004)
            lv[3] += [bx(xg, yp + 0.05 * k, L - 0.2 * k, 0.14 * k, 0.16 * k, 0.24 * k, 'dark'), cylz(L - 0.08 * k, L - 0.06 * k, 0.05 * k, 'lens', 10, xg, yp + 0.05 * k),
                      {'kit': 'Beam', 'a': [round(xg, 3), round(yp - 0.03 * k, 3), round(L - 0.32 * k, 3)], 'b': [round(xa - s * pw / 2, 3), round(yp - 0.03 * k, 3), round(z0 - 0.005, 3)], 't': 0.025, 'mat': 'black'}]
        elif wid == 'railgun':  # concept references/concepts/railgun/railgun-v02.webp
            sl = gp['p'].get('Sleeve', 0.1); cw, ch, cl = 0.34 * k, 0.3 * k, 0.42 * k; z0 = f + 0.01   # the capacitor box, clear of the coaxial
            xb = s * sl; xa = xb - s * cw; pc = (xa + xb) / 2; zb = z0 + cl; a = min(0.09 * k, sl - 0.025 * k); zm = (zb + L) / 2
            lv[0] += [bx(pc, 0, z0 + cl / 2, cw, ch, cl), bx(pc, ch / 2 + 0.012, z0 + cl / 2, cw * 0.8, 0.024, cl * 0.8, 'dark'),
                      {'kit': 'Stripe', 'at': [round(xa - s * 0.003, 3), round(-ch * 0.25, 3), round(z0 + cl * 0.5, 3)], 'rot': [0, 0, round(s * 90, 1)], 'p': {'Width': round(ch * 0.3, 3), 'Length': round(cl * 0.6, 3), 'Count': 4}}]
            for ex in (-1, 1):                                                                   # the square open barrel: four longerons,
                for ey in (-1, 1): lv[0].append(bx(ex * a, ey * a, zm, 0.035 * k, 0.035 * k, L - zb))
            lv[0] += [bx(0, a - 0.025 * k, zm, a * 1.3, 0.02 * k, L - zb, 'dark'), bx(0, -a + 0.025 * k, zm, a * 1.3, 0.02 * k, L - zb, 'dark'),  # the two rails,
                      bx(0, 0, zm, 0.015 * k, a * 1.1, L - zb - 0.06, 'glow')]                  # the glow between them
            for zz in (zb + 0.06 * k, zm, L - 0.05 * k):                                         # square clamps
                lv[0] += [bx(0, a + 0.015 * k, zz, 2 * a + 0.06 * k, 0.03 * k, 0.06 * k, 'dark'), bx(0, -a - 0.015 * k, zz, 2 * a + 0.06 * k, 0.03 * k, 0.06 * k, 'dark'),
                          bx(-a - 0.015 * k, 0, zz, 0.03 * k, 2 * a, 0.06 * k, 'dark'), bx(a + 0.015 * k, 0, zz, 0.03 * k, 2 * a, 0.06 * k, 'dark')]
            for e in (-1, 1):                                                                    # power cables from the box to the first clamp
                lv[0].append({'kit': 'Beam', 'a': [round(pc - s * cw * 0.3, 3), round(e * ch * 0.3, 3), round(zb - 0.01, 3)], 'b': [round(-a - 0.03 * k, 3), round(e * a * 0.6, 3), round(zb + 0.06 * k, 3)], 't': 0.025, 'mat': 'black'})
            # 1: cooling fins along the barrel's top
            n = 6
            for i in range(n): lv[1].append(bx(0, a + 0.0175 * k + 0.022 * k, zb + 0.15 * k + i * (L - zb - 0.3 * k) / (n - 1), 2 * a + 0.02 * k, 0.05 * k, 0.015, 'steel'))
            # 2: a second capacitor bank beside the box on the far side, cabled to it
            lv[2] += [bx(xa - s * 0.09 * k, -0.02 * k, z0 + cl * 0.5, 0.18 * k, ch * 0.85, cl * 0.8), bx(xa - s * 0.09 * k, ch * 0.425 - 0.02 * k + 0.012, z0 + cl * 0.5, 0.14 * k, 0.024, cl * 0.6, 'dark')]
            # 3: a muzzle stabiliser ring, liquid cooling pipes along the barrel's underside
            lv[3] += [bx(0, 0, L - 0.04, 2 * a + 0.12 * k, 2 * a + 0.12 * k, 0.05 * k, 'black')]
            for e in (-1, 1): lv[3].append(cylz(zb + 0.12 * k, L - 0.12 * k, 0.02 * k, 'steel', 6, e * a * 0.5, -a - 0.03 * k - 0.02 * k))
        elif wid == 'laser':  # concept references/concepts/laser/laser-v01.webp
            sl = gp['p'].get('Sleeve', 0.1); gw, gh, gl_ = 0.32 * k, 0.32 * k, 0.4 * k; z0 = f + 0.01   # the generator, clear of the coaxial
            xb = s * sl; xa = xb - s * gw; pc = (xa + xb) / 2; zt = z0 + gl_; rt = min(0.1 * k, sl)
            lv[0] += [bx(pc, 0, z0 + gl_ / 2, gw, gh, gl_), bx(pc, gh / 2 + 0.012, z0 + gl_ / 2, gw * 0.8, 0.024, gl_ * 0.8, 'dark'),
                      {'kit': 'Grille', 'at': [round(xa - s * 0.002, 3), 0, round(z0 + gl_ / 2, 3)], 'rot': [0, 0, -90 * s], 'p': {'Width': round(gh - 0.06, 3), 'Length': round(gl_ - 0.06, 3), 'Slats': 5}, 'mat': {'Well': 'dark', 'Slat': 'steel'}},
                      cylz(zt, L - 0.14 * k, rt, 'paint2', 10), cylz(L - 0.16 * k, L, rt * 1.2, 'dark', 10), cylz(L - 0.035, L - 0.01, rt * 0.8, 'lens', 10),
                      bx(0, rt * 1.2 + 0.008, L - 0.06 * k, rt * 1.6, 0.02, 0.1 * k, 'paint2')]          # the lens, recessed, its shutter up
            for zz in (zt + 0.12 * k, L - 0.35 * k): lv[0].append(cylz(zz, zz + 0.04, rt * 1.12, 'dark', 10))
            lv[0].append(cylz(zt, L - 0.18 * k, 0.018 * k, 'steel', 6, -s * (rt + 0.012 * k), -rt * 0.3))   # the coolant pipe on the far side
            # 1: radiator fins along the tube's top
            for i in range(5): lv[1].append(bx(0, rt + 0.02 * k, zt + 0.2 * k + i * 0.1 * k, rt * 1.5, 0.05 * k, 0.018, 'steel'))
            # 2: a focusing housing with a second lens halfway along the tube
            zh = (zt + L - 0.16 * k) / 2 + 0.12 * k
            lv[2] += [cylz(zh - 0.09 * k, zh + 0.09 * k, rt * 1.35, 'paint2', 10), cylz(zh + 0.09 * k, zh + 0.11 * k, rt * 0.7, 'lens', 10)]
            # 3: a twin emitter on the far side, braced to the first
            x2 = -s * (rt * 2 + 0.05 * k); r2 = rt * 0.8
            lv[3] += [cylz(zt, L - 0.12 * k, r2, 'paint2', 10, x2), cylz(L - 0.14 * k, L - 0.02, r2 * 1.2, 'dark', 10, x2), cylz(L - 0.05, L - 0.03, r2 * 0.8, 'lens', 10, x2),
                      bx(x2 / 2, 0, zt + 0.05 * k, abs(x2), rt * 0.8, 0.06 * k, 'dark'), bx(x2 / 2, 0, L - 0.4 * k, abs(x2), rt * 0.6, 0.05 * k, 'dark')]
        elif wid == 'howitzer':  # concept references/concepts/obice/obice-v01.webp
            sl = gp['p'].get('Sleeve', 0.1); rb = min(0.085 * k, sl); z0 = f + 0.01; rc = 0.075 * k; yc = sl + rc   # a short fat barrel, the recoil cylinder over it
            lv[0] += [cylz(z0, z0 + 0.6 * k, min(rb * 1.15, sl), 'paint2', 10), cylz(z0 + 0.6 * k, L - 0.3 * k, rb, 'paint2', 10),
                      cylz(z0, z0 + 1.0 * k, rc, 'paint2', 8, 0, yc), cylz(z0 + 1.0 * k, z0 + 1.04 * k, rc * 0.7, 'dark', 8, 0, yc)]
            for zz in (z0 + 0.3 * k, z0 + 0.85 * k): lv[0].append(bx(0, (rb + yc - rc) / 2 + 0.005, zz, 0.09 * k, yc - rc - rb + 0.03, 0.07, 'dark'))
            bz = L - 0.3 * k                                                                     # the big double-baffle brake
            lv[0] += [cylz(bz, L, rb * 1.45, 'dark', 10), bx(0, 0, bz + 0.08 * k, rb * 3.6, rb * 1.5, 0.045, 'black'), bx(0, 0, bz + 0.21 * k, rb * 3.6, rb * 1.5, 0.045, 'black')]
            xp = -s * (sl + 0.02 * k)                                                            # the high-elevation cradle's plate on the far side,
            lv[0] += [bx(xp, -0.04 * k, z0 + 0.3 * k, 0.04 * k, 0.2 * k, 0.6 * k)]
            xr = xp - s * (0.02 * k + 0.09 * k)                                                  # the ready rack of shells hung on it
            lv[0] += [bx(xr, -0.03 * k, z0 + 0.24 * k, 0.18 * k, 0.14 * k, 0.3 * k, 'dark')]
            for i in range(3): lv[0].append(cylz(z0 + 0.39 * k, z0 + 0.47 * k, 0.03 * k, 'brass', 6, xr + (i - 1) * 0.055 * k, -0.03 * k))
            # 1: the rammer arm folded along the cradle plate's top
            yt = -0.04 * k + 0.1 * k
            lv[1] += [{'kit': 'Beam', 'a': [round(xp, 3), round(yt - 0.005, 3), round(z0 + 0.05 * k, 3)], 'b': [round(xp, 3), round(yt + 0.02 * k, 3), round(z0 + 0.3 * k, 3)], 't': 0.035, 'mat': 'steel'},
                      {'kit': 'Beam', 'a': [round(xp, 3), round(yt + 0.02 * k, 3), round(z0 + 0.3 * k, 3)], 'b': [round(xp, 3), round(yt - 0.005, 3), round(z0 + 0.55 * k, 3)], 't': 0.035, 'mat': 'steel'},
                      bx(xp, yt + 0.02 * k, z0 + 0.3 * k, 0.05 * k, 0.05 * k, 0.05 * k, 'dark')]
            # 2: a fume extractor halfway along the barrel
            zm = (z0 + 0.6 * k + bz) / 2
            lv[2] += [cylz(zm - 0.13 * k, zm + 0.13 * k, rb * 1.5, 'paint2', 10)]
            # 3: a ballistic computer on the recoil cylinder, a muzzle-velocity radar on the cradle plate
            lv[3] += [bx(0, yc + rc + 0.05 * k, z0 + 0.95 * k, 0.1 * k, 0.1 * k, 0.16 * k, 'dark'),
                      bx(xp - s * 0.04 * k, yt + 0.01 * k, z0 + 0.62 * k, 0.06 * k, 0.1 * k, 0.08 * k, 'dark'), cylz(z0 + 0.66 * k, z0 + 0.68 * k, 0.045 * k, 'steel', 8, xp - s * 0.04 * k, yt + 0.02 * k)]
        elif wid == 'mlrs':  # concept references/concepts/lanciamissili/lanciamissili-v01.webp
            sl = gp['p'].get('Sleeve', 0.1); pw, ph = 0.5 * k, 0.4 * k; z0 = f + 0.14 * k; pl = L - z0   # the pod of twelve tubes, clear of the coaxial,
            xb = s * sl; xa = xb - s * pw; pc = (xa + xb) / 2; yp = ph / 2 - 0.08 * k                   # raised over the deck's load
            lv[0] += [bx(pc - s * 0.02 * k, yp, z0 - 0.03 * k, pw + 0.04 * k, ph + 0.08 * k, 0.06 * k, 'plate'),   # the blast shield behind it
                      bx(pc, yp, z0 + pl / 2, pw, ph, pl), bx(pc, yp, z0 + pl * 0.55, pw + 0.02, ph + 0.02, 0.05, 'dark'),
                      cylz(f + 0.01, z0 - 0.06 * k + 0.005, min(0.06 * k, sl), 'paint2', 8)]
            def mouths(P, yc):
                for i in range(4):
                    for j in range(3): P.append(cylz(L - 0.025, L + 0.005, 0.042 * k, 'black', 6, pc + (i - 1.5) * pw / 4, yc + (j - 1) * ph / 3.2))
            mouths(lv[0], yp)
            for e in (-1, 1):                                                                    # the two covers swung up off the mouths
                lv[0].append({'kit': 'Beam', 'a': [round(pc + e * pw / 4, 3), round(yp + ph / 2, 3), round(L - 0.01, 3)], 'b': [round(pc + e * pw / 4, 3), round(yp + ph / 2 + 0.17 * k, 3), round(L + 0.08 * k, 3)], 'w': round(pw * 0.46, 3), 't': 0.02, 'mat': 'paint2'})
            # 1: a reload rack of spare rockets on the far side
            xs = xa - s * 0.09 * k
            ys = yp + 0.05 * k
            lv[1] += [bx(xs, ys, z0 + pl / 2, 0.18 * k, 0.02, pl * 0.8, 'dark'), bx(xa - s * 0.005, ys, z0 + pl * 0.15, 0.01, 0.1 * k, 0.04, 'dark')]
            for i in range(3): lv[1] += [cylz(z0 + pl * 0.12, z0 + pl * 0.8, 0.032 * k, 'steel', 8, xa - s * (0.035 * k + i * 0.055 * k), ys + 0.01 + 0.032 * k),
                                         cylz(z0 + pl * 0.8, z0 + pl * 0.86, 0.02 * k, 'red', 6, xa - s * (0.035 * k + i * 0.055 * k), ys + 0.01 + 0.032 * k)]
            # 2: a second pod of twelve on top of the first
            y2 = yp + ph + 0.01
            lv[2] += [bx(pc, y2, z0 + pl / 2, pw, ph, pl), bx(pc, y2, z0 + pl * 0.55, pw + 0.02, ph + 0.02, 0.05, 'dark')]
            mouths(lv[2], y2)
            # 3: guided missiles' noses out of the top pod's middle row, a targeting sensor on it
            for i in range(4): lv[3].append(cylz(L, L + 0.09 * k, 0.03 * k, 'plate', 8, pc + (i - 1.5) * pw / 4, y2))
            lv[3] += [bx(pc + s * pw * 0.25, y2 + ph / 2 + 0.06 * k, L - 0.2 * k, 0.18 * k, 0.12 * k, 0.18 * k, 'dark'), cylz(L - 0.11 * k, L - 0.09 * k, 0.04 * k, 'lens', 8, pc + s * pw * 0.25, y2 + ph / 2 + 0.06 * k)]
        else:
            pw, ph, pt = 0.9 * k, 0.5 * k, 0.1 * k; z0 = f + 0.02 + pt / 2                # the mantlet plate, a little laid back,
            sl = gp['p'].get('Sleeve', 0.1); xa, xb = -s * pw / 2, s * sl                    # from the far side to just past the barrel:
            pc = (xa + xb) / 2; pwd = abs(xb - xa); T = Matrix.Rotation(math.radians(-8), 3, 'X')  # the coaxial keeps its side
            lv[0].append(bx(pc, 0, z0, pwd, ph, pt, 'paint2', [-8, 0, 0]))
            for ex in (xa + s * 0.06, xb - s * 0.06):
                for ey in (-1, 1):
                    p = Vector((0, 0, z0)) + T @ Vector((0, ey * (ph / 2 - 0.06), pt / 2 + 0.008)); lv[0].append(bx(ex, p.y, p.z, 0.05, 0.05, 0.02, 'dark', [-8, 0, 0]))
            za = z0 + pt / 2; rb = W.get('r', 0.075) * k; r0 = min(rb * 1.35, sl)       # beside the coaxial no thicker than the sleeve
            lv[0] += [cylz(za - 0.02, za + 0.75 * k, r0, 'paint2'), cylz(za + 0.75 * k, za + 1.45 * k, rb * 1.15, 'paint2'), cylz(za + 1.45 * k, L, rb, 'paint2'),
                      cylz(za + 1.6 * k, za + 2.0 * k, rb * 1.5, 'paint2', 10)]
            # 1: the thermal sleeve: bands along the barrel past the coaxial
            for i in range(4): lv[1].append(cylz(za + 0.8 * k + i * 0.18 * k, za + 0.85 * k + i * 0.18 * k, rb * 1.3, 'dark', 8))
            # 2: clamp bands on the slimmer barrel, a laser box on the plate's top, on the side away from the coaxial
            for zz in (za + 2.15 * k, za + 2.6 * k): lv[2].append(cylz(zz, zz + 0.05, rb * 1.25, 'dark', 8))
            lb = Vector((0, 0, z0)) + T @ Vector((0, ph / 2 + 0.06 * k, 0))
            lv[2] += [bx(-s * pw * 0.28, lb.y, lb.z, 0.16 * k, 0.12 * k, 0.12 * k, 'dark'), cylz(lb.z + 0.06 * k, lb.z + 0.09 * k, 0.03 * k, 'lens', 8, -s * pw * 0.28, lb.y)]
            # 3: the muzzle reference sensor on a band near the muzzle, a striped armour plate over the mantlet plate
            ap = Vector((0, 0, z0)) + T @ Vector((0, -ph * 0.1, pt / 2 + 0.02))
            lv[3] += [cylz(L - 0.2, L - 0.14, rb * 1.3, 'dark', 8), bx(0, rb * 1.3 + 0.03, L - 0.17, 0.08, 0.06, 0.1, 'dark'),
                      bx(-s * pw * 0.25, ap.y, ap.z, pw * 0.36, ph * 0.6, 0.04, 'plate', [-8, 0, 0]),
                      {'kit': 'Stripe', 'at': [round(-s * pw * 0.25, 3), round(ap.y + ph * 0.18, 3), round(ap.z + 0.022, 3)], 'rot': [82, 0, 0], 'p': {'Width': round(pw * 0.33, 3), 'Length': 0.08, 'Count': 4}}]
        for i, parts in enumerate(lv):
            g = empty(f'UPG.{tag}.{i}', game_matrix(), gun)
            lay_parts(parts, g, names)
        empty(f'FX.muzzle.{tag}', game_matrix((0, 0, round(L, 3))), gun)


def roof_y(ob, x, z):
    """The height of an object's top surface at (x, z) in its own game frame: a ray down onto its evaluated mesh."""
    bpy.context.view_layer.update(); dg = bpy.context.evaluated_depsgraph_get()
    ok, loc, _, _ = ob.evaluated_get(dg).ray_cast(C.to_3x3() @ Vector((x, 5.0, z)), Vector((0, 0, -1)), distance=10.0, depsgraph=dg)
    return round((CI.to_3x3() @ loc).y, 3) if ok else None


def wall_x(ob, s, y, z):
    """Where an object's side wall is at height y and depth z in its own game frame, on the left (s 1) or the right
    (s -1): a ray in from that side onto its evaluated mesh, at the nearest height it meets the wall."""
    bpy.context.view_layer.update(); dg = bpy.context.evaluated_depsgraph_get()
    # the cast body's straight band is missed by the ray (its quads): the wall there is the one just above or below it
    for dy in [0] + [sg * 0.02 * i for i in range(1, 15) for sg in (1, -1)]:
        ok, loc, _, _ = ob.evaluated_get(dg).ray_cast(C.to_3x3() @ Vector((s * 5.0, y + dy, z)), Vector((-s, 0, 0)), distance=10.0, depsgraph=dg)
        if ok: return round((CI.to_3x3() @ loc).x, 3)
    return None


def on_wall(tur, s, y, z, h, w):
    """The outer face of what the turret's wall reaches at the box's corners (s: the side): a box hung there touches
    the wall at its outermost point and goes into it nowhere."""
    return s * max(s * wall_x(tur, s, y + a, z + b) for a in (-h / 2, 0, h / 2) for b in (-w / 2, 0, w / 2))


def turret_drive_upgrades(spec, tur, names):
    """The Torretta looks (design/vehicle-modules-v2.md, B; concept references/concepts/torretta/torretta-v01.jpg,
    chosen 2026-11-29), each level adding to the one before, from turret.drive:
    1 an armoured collar of bolted segments round the turret's ring band, above the deck's flat load (collar: r its
    radius, by default just outside the ring; y its foot, h its height, n the segments);
    2 the traverse motor's housing hung on one side wall, two junction boxes, its cables down into the turret's foot
    (motor: side 1 left or -1 right, y, z the box's centre, k);
    3 the hydraulic power unit on the other side wall or on the roof (unit: side, y, z, or roof [x, z]; k): a finned
    box, two accumulators on top and the steel pipes between them.
    UPG.TURRET.n are children of TURRET (they turn with it)."""
    tp = spec['turret']; D = tp.get('drive')
    if not D: return
    q = tp['p']; lv = [[], [], []]
    # 1: the collar
    Co = D.get('collar', {}); t = 0.05; n = Co.get('n', 12); y0 = Co.get('y', 0.03); h = Co.get('h', 0.1 - y0)  # round the ring band, clear of the deck's flat load
    r = Co.get('r', q['Ring'] + 0.015 + t / 2)
    seg = 2 * r * math.tan(math.pi / n)
    for i in range(n):
        a = (i + 0.5) * 2 * math.pi / n; x, z = r * math.sin(a), r * math.cos(a)
        lv[0].append({'kit': 'Box', 'at': [round(x, 3), round(y0 + h / 2, 3), round(z, 3)], 'rot': [0, round(math.degrees(a), 2), 0], 'p': {'Size': [round(seg - 0.015, 3), t, h]}, 'mat': ['plate', 'bare'][i % 2]})
        for e in (1,):
            b = Vector((e * seg * 0.3, 0, t / 2 + 0.006)); R = Matrix.Rotation(a, 3, 'Y'); p = Vector((x, y0 + h * 0.5, z)) + R @ b
            lv[0].append({'kit': 'Box', 'at': [round(p.x, 3), round(p.y, 3), round(p.z, 3)], 'rot': [0, round(math.degrees(a), 2), 0], 'p': {'Size': [0.035, 0.015, 0.035]}, 'mat': 'dark'})
    # 2: the traverse motor
    M = D['motor']; s = M['side']; k = M.get('k', 1.0); y, z = M['y'], M['z']; w, hh, d = 0.34 * k, 0.26 * k, 0.24 * k
    xi = on_wall(tur, s, y, z, hh, w); xc = xi + s * d / 2
    lv[1] += [{'kit': 'Box', 'at': [round(xc, 3), y, z], 'p': {'Size': [round(d, 3), round(w, 3), round(hh, 3)]}, 'mat': 'paint2'},
              {'kit': 'Box', 'at': [round(xc, 3), round(y + hh / 2 + 0.012, 3), z], 'p': {'Size': [round(d * 0.8, 3), round(w * 0.6, 3), 0.024]}, 'mat': 'dark'}]
    for dz, sz in ((-w * 0.25, 0.1), (w * 0.22, 0.08)):  # junction boxes on the outer face
        lv[1].append({'kit': 'Box', 'at': [round(xi + s * (d + 0.03), 3), round(y + hh * 0.1, 3), round(z + dz, 3)], 'p': {'Size': [0.06, sz, sz]}, 'mat': 'dark'})
    for j in range(3):  # cables out of the bottom, bowed out, back into the turret's foot
        zc = round(z + (j - 1) * w * 0.25, 3); xa = xi + s * d * 0.6; yf = 0.16; xf = wall_x(tur, s, yf, zc) + s * 0.012
        lv[1] += [{'kit': 'Beam', 'a': [round(xa, 3), round(y - hh / 2 + 0.01, 3), zc], 'b': [round(xa + s * 0.06, 3), round((y - hh / 2 + yf) / 2, 3), zc], 't': 0.03, 'mat': 'black'},
                  {'kit': 'Beam', 'a': [round(xa + s * 0.06, 3), round((y - hh / 2 + yf) / 2, 3), zc], 'b': [round(xf, 3), yf, zc], 't': 0.03, 'mat': 'black'}]
    # 3: the hydraulic power unit
    U = D['unit']; k = U.get('k', 1.0); w, hh, d = 0.42 * k, 0.26 * k, 0.26 * k
    if 'roof' in U:  # standing on the roof, its fins to the rear
        x, z = U['roof']; y0 = max(roof_y(tur, x + a, z + b) for a in (-d / 2, 0, d / 2) for b in (-w / 2, 0, w / 2))
        c = Vector((x, y0 + hh / 2, z)); box = [d, w, hh]; fin = ({'at': [x, round(y0 + hh / 2, 3), round(z - w / 2 - 0.002, 3)], 'rot': [-90, 0, 0], 'p': {'Width': round(d - 0.04, 3), 'Length': round(hh - 0.04, 3)}})
        top = y0 + hh; s = 1 if x >= 0 else -1
    else:
        s = U['side']; y, z = U['y'], U['z']; xi = on_wall(tur, s, y, z, hh, w); c = Vector((xi + s * d / 2, y, z)); box = [d, w, hh]
        fin = {'at': [round(xi + s * (d + 0.002), 3), y, z], 'rot': [0, 0, -90 * s], 'p': {'Width': round(hh - 0.04, 3), 'Length': round(w - 0.04, 3)}}
        top = y + hh / 2
    lv[2].append({'kit': 'Box', 'at': [round(v, 3) for v in c], 'p': {'Size': [round(v, 3) for v in box]}, 'mat': 'paint2'})
    lv[2].append(dict({'kit': 'Grille', 'mat': {'Well': 'dark', 'Slat': 'steel'}}, **fin)); lv[2][-1]['p']['Slats'] = 5
    for e in (-1, 1):  # the accumulators lying on top, pipes from each down the box's ends
        ya = round(top + 0.05, 3); za = round(c.z + e * w * 0.2, 3)
        lv[2].append({'kit': 'Cylinder', 'ax': 'x', 'at': [round(c.x, 3), ya, za], 'p': {'Radius': 0.05, 'Length': round(d * 0.85, 3), 'Sides': 8}, 'mat': 'steel'})
        lv[2].append({'kit': 'Beam', 'a': [round(c.x + s * d * 0.42, 3), ya, za], 'b': [round(c.x + s * (d / 2 + 0.02), 3), round(c.y - hh * 0.25, 3), round(c.z + e * (w / 2 - 0.05), 3)], 't': 0.03, 'mat': 'steel'})
    for i, parts in enumerate(lv):
        g = empty(f'UPG.TURRET.{i + 1}', game_matrix(), tur)
        lay_parts(parts, g, names)


def stab_upgrades(spec, tur, gun, names):
    """The Stabilizzatore looks (design/vehicle-modules-v2.md, B; concept references/concepts/stabilizzatore/
    stabilizzatore-v03.webp, chosen 2026-11-29), each level adding to the one before, from turret.stab:
    1 an armoured gyro box on the turret roof (gyro: [x, z] on the roof, k its size) with its cables down to the roof;
    2 two hydraulic rams over the gun from a yoke behind to a clamp in front, elevating with it (rams: len, x the rams'
    spread); over the plain barrel, and over each weapon drawn in Blender (on the 25 mm's receiver, on the 105's
    barrel in front of its plate);
    3 a stabilised sight head on a turning base on the roof (sight: [x, z], k): armoured, two lenses, the side door
    open, hazard stripes on top.
    The roof's height under each is read off the turret itself. UPG.STAB.1 and UPG.STAB.3 are children of TURRET,
    UPG.STABG.2 (the plain barrel's) and UPG.STAB<weapon tag>.2 of GUN."""
    St = spec['turret'].get('stab')
    if not St: return
    gp = spec['turret']['gun']; q = gp['p']; cx = gp.get('coax', {})
    l1, l3 = [], []
    # 1: the gyro box
    G = St['gyro']; k = G.get('k', 1.0); (x, z) = G['at']; a = round(0.26 * k, 3)
    y = max(roof_y(tur, x + e * a / 2, z + f * a / 2) for e in (-1, 0, 1) for f in (-1, 0, 1))  # on the roof's highest point under it
    l1 += [{'kit': 'Box', 'at': [x, round(y + a / 2, 3), z], 'p': {'Size': [a, a, a]}, 'mat': 'paint2'},
           {'kit': 'Box', 'at': [x, round(y + a + 0.012, 3), z], 'p': {'Size': [round(a * 0.8, 3), round(a * 0.8, 3), 0.024]}, 'mat': 'dark'},
           {'kit': 'Box', 'at': [x, round(y + a * 0.5, 3), round(z + a / 2 + 0.008, 3)], 'p': {'Size': [round(a * 0.75, 3), 0.016, round(a * 0.75, 3)]}, 'mat': 'black'}]
    s = 1 if x >= 0 else -1
    for j in range(2):  # the cables, bowed out of the box's side and down to the roof
        zc = round(z + (j - 0.5) * a * 0.45, 3); xa = round(x + s * a / 2, 3); xb = round(x + s * (a / 2 + 0.09), 3); xr = round(x + s * (a / 2 + 0.03), 3)
        yr = roof_y(tur, xr, zc)
        l1 += [{'kit': 'Beam', 'a': [xa, round(y + a * 0.62, 3), zc], 'b': [xb, round(y + a * 0.4, 3), zc], 't': 0.035, 'mat': 'black'},
               {'kit': 'Beam', 'a': [xb, round(y + a * 0.4, 3), zc], 'b': [xr, round(yr + 0.025, 3), zc], 't': 0.035, 'mat': 'black'}]
    # 2: the rams over the gun: a yoke on the sleeve behind, a clamp on the barrel in front; a set for the plain barrel
    # (UPG.STABG.2) and one for each weapon drawn in Blender (UPG.STAB<tag>.2), which the game shows with that weapon
    R = St.get('rams', {}); L = R.get('len', 0.45); f = cx.get('face', 0.05)
    sl, br, SL = q.get('Sleeve', 0.1), q['Radius'], q.get('SleeveLength', 0.3)
    def rams(fz, L, yr, xr, lo, cx=0.0, pts=None):
        """Two rams from fz, L long: at height yr either side of x = cx (xr apart), or at the (x, y) points pts."""
        P = []
        if lo:  # the yokes down to what carries them
            for zz, d in ((fz + 0.04, 0.08), (fz + L, 0.07)):
                b = lo(zz); hi = yr + 0.04
                P.append({'kit': 'Box', 'at': [0, round((b + hi) / 2, 3), round(zz, 3)], 'p': {'Size': [round(2 * xr + 0.1, 3), d, round(hi - b + 0.005, 3)]}, 'mat': 'dark'})
        for xx, yy in (pts or [(cx + e * xr, yr) for e in (-1, 1)]):
            xx = round(xx, 3); yr = yy
            P += [{'kit': 'Cylinder', 'ax': 'z', 'at': [xx, round(yr, 3), round(fz + 0.04 + L * 0.3, 3)], 'p': {'Radius': 0.045, 'Length': round(L * 0.6, 3), 'Sides': 8}, 'mat': 'paint2'},
                  {'kit': 'Cylinder', 'ax': 'z', 'at': [xx, round(yr, 3), round(fz + 0.04 + L * 0.72, 3)], 'p': {'Radius': 0.024, 'Length': round(L * 0.5, 3), 'Sides': 6}, 'mat': 'steel'},
                  {'kit': 'Cylinder', 'ax': 'z', 'at': [xx, round(yr, 3), round(fz + 0.04 + L * 0.6, 3)], 'p': {'Radius': 0.05, 'Length': 0.03, 'Sides': 8}, 'mat': 'dark'}]
        return P
    sets = [('UPG.STABG.2', rams(f + 0.05, L, sl + 0.05, R.get('x', round(sl * 0.8, 3)), lambda zz: sl if zz <= SL else br))]
    for wid, W in gp.get('weapons', {}).items():
        k = W.get('k', 1.0); tag = WEAPON_TAG[wid]
        if wid == 'ac25':  # lying on the receiver's top, either side of the ranging gun
            sets.append((f'UPG.STAB{tag}.2', rams(f + 0.05, 0.4 * k, 0.12 * k + 0.045, 0.1 * k + 0.01, None)))
        elif wid == 'c75':  # either side of the recoil cylinder over the barrel, at its height
            rc = 0.07 * k
            sets.append((f'UPG.STAB{tag}.2', rams(f + 0.05, 0.45 * k, sl + rc, rc * 1.1 + 0.05, None)))
        elif wid == 'flamer':  # lying on the fuel housing's top
            sets.append((f'UPG.STAB{tag}.2', rams(f + 0.05, 0.34 * k, 0.22 * k + 0.07, 0.12 * k, None)))
        elif wid in ('gl', 'railgun', 'laser', 'rl', 'mlrs'):  # on the body's top (the rocket pods: on the far side, low)
            sx = 1 if cx.get('at', [0.17])[0] >= 0 else -1
            if wid == 'gl':
                w, h = 0.26 * k, 0.22 * k; sets.append((f'UPG.STAB{tag}.2', rams(f + 0.05, 0.25 * k, h / 2 + 0.024 + 0.05, 0.075 * k, None, cx=sx * (sl - w / 2))))
            elif wid in ('railgun', 'laser'):
                w, h, l = (0.34 * k, 0.3 * k, 0.42 * k) if wid == 'railgun' else (0.32 * k, 0.32 * k, 0.4 * k)
                sets.append((f'UPG.STAB{tag}.2', rams(f + 0.05, l * 0.85, h / 2 + 0.024 + 0.045, 0.08 * k, None, cx=sx * (sl - w / 2))))
            elif wid == 'rl':
                w, h = 0.36 * k, 0.34 * k; sets.append((f'UPG.STAB{tag}.2', rams(f + 0.14 * k + 0.15 * k, 0.4 * k, h - 0.07 * k + 0.045, 0.08 * k, None, cx=sx * (sl - w / 2))))
            else:
                w, h = 0.5 * k, 0.4 * k; xf = sx * sl - sx * w - sx * 0.045
                yp = h / 2 - 0.08 * k; sets.append((f'UPG.STAB{tag}.2', rams(f + 0.14 * k + 0.05, 0.5 * k, 0, 0, None, pts=[(xf, yp - 0.15 * k), (xf, yp - 0.05 * k + 0.01)])))
        elif wid == 'howitzer':  # either side of the recoil cylinder, as on the 75
            rc = 0.075 * k
            sets.append((f'UPG.STAB{tag}.2', rams(f + 0.05, 0.45 * k, sl + rc, rc * 1.1 + 0.05, None)))
        else:              # on the barrel's first section, in front of the mantlet plate
            r0 = min(W.get('r', 0.075) * k * 1.35, sl)
            sets.append((f'UPG.STAB{tag}.2', rams(f + 0.09 + 0.1 * k, L, r0 + 0.05, round(sl * 0.8, 3), lambda zz, r0=r0: r0)))
    # 3: the sight head
    H = St['sight']; k = H.get('k', 1.0); (x, z) = H['at']; rb = 0.13 * k
    y = max(roof_y(tur, x + rb * math.cos(t), z + rb * math.sin(t)) for t in [i * math.pi / 4 for i in range(8)])
    w, d, h = round(0.3 * k, 3), round(0.26 * k, 3), round(0.24 * k, 3); yb = round(y + 0.06 + 0.07, 3)
    l3 += [{'kit': 'Cylinder', 'at': [x, round(y + 0.03, 3), z], 'p': {'Radius': round(0.13 * k, 3), 'Length': 0.06, 'Sides': 10}, 'mat': 'dark'},
           {'kit': 'Cylinder', 'at': [x, round(y + 0.095, 3), z], 'p': {'Radius': round(0.07 * k, 3), 'Length': 0.08, 'Sides': 8}, 'mat': 'paint2'},
           {'kit': 'Box', 'at': [x, round(yb + h / 2, 3), z], 'p': {'Size': [w, d, h]}, 'mat': 'paint2'},
           {'kit': 'Box', 'at': [x, round(yb + h * 0.55, 3), round(z + d / 2 + 0.008, 3)], 'p': {'Size': [round(w * 0.85, 3), 0.016, round(h * 0.7, 3)]}, 'mat': 'dark'},
           {'kit': 'Stripe', 'at': [x, round(yb + h + 0.002, 3), round(z - d * 0.1, 3)], 'p': {'Width': round(w * 0.9, 3), 'Length': round(d * 0.35, 3), 'Count': 4}}]
    for lx, ly, lr in ((-0.07, 0.6, 0.05), (0.06, 0.62, 0.035), (0.06, 0.32, 0.03)):
        l3.append({'kit': 'Cylinder', 'ax': 'z', 'at': [round(x + lx * k, 3), round(yb + h * ly, 3), round(z + d / 2 + 0.02, 3)], 'p': {'Radius': round(lr * k, 3), 'Length': 0.03, 'Sides': 8}, 'mat': 'lens'})
    hx = round(x + s * w / 2, 3); hz = round(z + d / 2, 3)  # the door, hinged at the head's front corner, swung open
    l3.append({'kit': 'Box', 'at': [round(hx + s * 0.05 * k, 3), round(yb + h / 2, 3), round(hz + 0.0866 * k, 3)], 'rot': [0, -s * 60, 0], 'p': {'Size': [round(0.2 * k, 3), 0.02, round(h * 0.9, 3)]}, 'mat': 'paint2'})
    for nm, parts, par in [('UPG.STAB.1', l1, tur), ('UPG.STAB.3', l3, tur)] + [(n, P, gun) for n, P in sets]:
        g = empty(nm, game_matrix(), par)
        lay_parts(parts, g, names)


def build(spec_path):
    spec = json.load(open(spec_path, encoding='utf-8'))
    if spec.get('fitted'):  # a fitted module: one model per hull that offers its socket, laid out to that socket's size
        F = spec['fitted']; made = 0
        for hp in sorted(glob.glob(os.path.join(os.path.dirname(spec_path), '*.json'))):
            h = json.load(open(hp, encoding='utf-8'))
            if not str(h.get('family', '')).startswith('hull.'): continue
            for k in h.get('sockets', []):
                t = k['name'][5:].rsplit('.', 1)[0]
                if t not in spec['fits'] or k['size'][0] < F.get('min', [0, 0])[0] or k['size'][1] < F.get('min', [0, 0])[1]: continue
                parts, size = fitted_parts(F, k['size'])
                v = dict(spec, id=f"{spec['id']}@{h['id']}", parts=parts, size=size, hull=h['id'])
                build_one(v, spec_path); made += 1
                break
        print('BUILD fitted', spec['id'], made, 'variants')
        return
    build_one(spec, spec_path)


def build_one(spec, spec_path):
    sid = spec['id']
    bpy.ops.wm.read_factory_settings(use_empty=True)
    pal = json.load(open(os.path.join(os.path.dirname(spec_path), 'palette.json'), encoding='utf-8'))
    palette(pal['colours'])
    kit.build_kit()
    names = set()
    if spec['family'].startswith('unit.'):
        build_unit(spec, names)
    elif spec['family'].startswith('hull.'):
        hp = spec['hull']
        hull = part('HULL', 'RL.' + hp['kit'], hp['p'], hp.get('mat'), game_matrix(), None)
        # the running gear (V2): road wheels, the drive sprocket, the idler; the game lays the track
        R = spec['running']
        hull['running'] = json.dumps(R); hull['budget'] = spec['budget']; hull['collision'] = spec['collision']
        n = R['wheels']
        for side, s in (('L', 1), ('R', -1)):
            x = s * R['trackX']
            for i in range(n):
                z = (i - (n - 1) / 2) * R['gap']
                # iteration 145: the units' lathe-turned road wheel, so the command hulls match the allied vehicles
                wheel(f'WHEEL.{side}.{i + 1:02d}', R['wheelR'], R['trackW'] - 0.06, {'Rubber': 'rubber', 'Disc': 'wheel', 'Hub': 'steel'}, game_matrix((x, R['wheelY'], z)), hull, 'road')
            sz, sy, sr = R['sprocket']; iz, iy, ir = R['idler']
            wheel(f'SPROCKET.{side}', sr, R['trackW'] + 0.02, {'Rubber': 'dark', 'Disc': 'paint2', 'Hub': 'steel'}, game_matrix((x, sy, sz)), hull, 'sprocket')
            wheel(f'IDLER.{side}', ir, R['trackW'], {'Rubber': 'wheel', 'Disc': 'paint2', 'Hub': 'steel'}, game_matrix((x, iy, iz)), hull, 'road')
        part('TRACK.SHOE', 'RL.TrackShoe', {'Width': R['trackW'], 'Length': R['shoe'], 'Thick': R['thick']}, None, game_matrix(), None)
        track_upgrades(spec, hull, names)
        hull['running'] = json.dumps(R)  # with upDx, the extra track width of the Cingoli levels
        lay_parts(spec.get('parts', []), hull, names)
        if 'turret' in spec:
            tp = spec['turret']
            tur = part('TURRET', 'RL.' + tp['kit'], tp['p'], tp.get('mat'), game_matrix(tp['at']), hull)
            lay_parts(tp.get('parts', []), tur, names)
            gp = tp['gun']
            gun = part('GUN', 'RL.' + gp['kit'], gp['p'], gp.get('mat'), game_matrix(gp['at']), tur)
            lay_parts(gp.get('parts', []), gun, names)
            for f in gp.get('fx', []): empty(f['name'], game_matrix(f['at'], f.get('rot', (0, 0, 0))), gun)
            for k in tp.get('sockets', []): empty(k['name'], game_matrix(k['at'], k.get('rot', (0, 0, 0))), tur, {'size': k['size']})
            turret_upgrades(spec, tur, gun, names)
            armor_upgrades(spec, hull, tur, names)
            stab_upgrades(spec, tur, gun, names)
            turret_drive_upgrades(spec, tur, names)
            weapon_upgrades(spec, gun, names)
            for a in tp.get('antennas', []):  # an aerial on the turret turns with it: the gun never meets it
                part(a['name'], 'RL.Cylinder', {'Radius': a.get('r', 0.02), 'Length': a['len'], 'Sides': 5, 'Base': 1.0}, a.get('mat', 'dark'), game_matrix(a['at']), tur)
        engine_upgrades(spec, hull, names)
        part_levels(spec, hull, bpy.data.objects.get('TURRET'), names)
        for a in spec.get('antennas', []):
            part(a['name'], 'RL.Cylinder', {'Radius': a.get('r', 0.02), 'Length': a['len'], 'Sides': 5, 'Base': 1.0}, a.get('mat', 'dark'), game_matrix(a['at']), hull)
        for k in spec.get('sockets', []): empty(k['name'], game_matrix(k['at'], k.get('rot', (0, 0, 0))), hull, {'size': k['size']})
        for f in spec.get('fx', []): empty(f['name'], game_matrix(f['at'], f.get('rot', (0, 0, 0))), hull)
    else:  # a module: one MODULE root holding its parts, mounted on a socket by the game
        root = empty('MODULE', game_matrix(), None, {'fits': spec['fits'], 'size': spec['size'], 'hull': spec.get('hull', '')})
        lay_parts(spec.get('parts', []), root, names)

    # checks the build itself can make: solids looking outward, the triangle count (the track shoe counts once)
    dg = bpy.context.evaluated_depsgraph_get(); warn = []; tris = 0; per = {}
    clear, zone = ([], None)
    if 'turret' in spec and spec['family'].startswith('hull.'):
        clear, zone = clearance(spec, dg)
        bpy.data.objects['HULL']['clearance'] = json.dumps(clear); bpy.data.objects['HULL']['zone'] = json.dumps(zone)
    if spec['family'].startswith('hull.'):
        ov = overlaps(dg); bpy.data.objects['HULL']['overlaps'] = json.dumps(ov); warn += ov
        au = level_audit(dg); bpy.data.objects['HULL']['audit'] = json.dumps(au); warn += au
    for ob in bpy.context.scene.objects:
        if ob.type != 'MESH': continue
        ev = ob.evaluated_get(dg); me = ev.to_mesh(); t = sum(len(p.vertices) - 2 for p in me.polygons); ev.to_mesh_clear()
        tris += t; grp = ob.modifiers[0].node_group.nodes[1].node_tree.name if ob.modifiers else '?'; per[grp] = per.get(grp, 0) + t
        if ob.name in ('HULL', 'TURRET') and inside_out(ob, dg): warn.append(ob.name + ' looks inward')
    os.makedirs(OUT, exist_ok=True); os.makedirs(os.path.join(GAME, 'assets', 'models'), exist_ok=True)
    glb = os.path.join(GAME, 'assets', 'models', sid + '.glb')
    bpy.ops.export_scene.gltf(filepath=glb, export_format='GLB', export_apply=True, export_extras=True, export_yup=True, export_cameras=False, export_lights=False)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, sid + '.blend'))
    preview(sid, spec)
    rep = {'id': sid, 'tris': tris, 'by_kit': dict(sorted(per.items(), key=lambda kv: -kv[1])), 'warnings': warn, 'clearance': clear, 'zone': zone, 'spec': os.path.relpath(spec_path, ROOT).replace('\\', '/')}
    json.dump(rep, open(os.path.join(OUT, sid + '.report.json'), 'w'), indent=1)
    print('BUILD', json.dumps(rep))


def part_levels(spec, hull, tur, names):
    """A standard system's levels written out in the hull spec (spec 'levels', iteration 140): {SYS: [[parts of level
    1], [level 2], [level 3]]}, each level adding to the one before, as the game shows them (js/modules.js). A part with
    'on': 'turret' goes in UPG.<SYS>T.n on the turret (it turns with it), the rest in UPG.<SYS>.n on the hull. A part
    with 'pivot' goes in its own group UPG.<pivot>.n, placed at pivot_at: the game moves that group (the troop bay's
    rear ramp lowers when the vehicle stands). The concepts: references/concepts/maniglie, references/concepts/vano-truppe."""
    for sys, lvs in (spec.get('levels') or {}).items():
        for k, parts in enumerate(lvs):
            groups = {}
            for p in parts:
                if p.get('pivot'): key = (p['pivot'], hull, tuple(p.get('pivot_at', (0, 0, 0))))
                elif p.get('on') == 'turret': key = (sys + 'T', tur, None)
                else: key = (sys, hull, None)
                groups.setdefault(key, []).append(p)
            for (nm, par, at), ps in groups.items():
                g = empty(f'UPG.{nm}.{k + 1}', game_matrix(at or (0, 0, 0)), par)
                lay_parts([{kk: vv for kk, vv in p.items() if kk not in ('on', 'pivot', 'pivot_at')} for p in ps], g, names)


def build_unit(spec, names):
    """A unit (design/asset-pipeline.md, Contratti): an allied or raider vehicle drawn whole, without the command
    vehicle's upgrade levels. family: unit.tracked (road wheels, sprocket, idler, the track the game lays),
    unit.wheeled (tyres), unit.halftrack (tyres in front, a track behind), unit.bike (two tyres on the centre line).
    The hull is a kit hull (hull.kit) or, without one, an empty HULL holding the parts. Tyres: running.tyres, each
    {x, y, z, r, w, steer}; x > 0 makes a pair (TYRE.L.nn and TYRE.R.nn), x 0 one tyre (TYRE.C.nn); steer turns it
    with the turning rate in the game. The turret and gun are named as on a hull, so the game aims them the same way."""
    hp = spec.get('hull') or {}
    if hp.get('kit'): hull = part('HULL', 'RL.' + hp['kit'], hp['p'], hp.get('mat'), game_matrix(), None)
    else: hull = empty('HULL', game_matrix(), None)
    R = spec['running']
    hull['budget'] = spec['budget']; hull['collision'] = spec['collision']
    if R.get('wheels'):  # the track's running gear, centred on running.wz along the hull (a half-track's is at the back)
        n = R['wheels']; wz = R.get('wz', 0.0)
        for side, s in (('L', 1), ('R', -1)):
            x = s * R['trackX']
            for i in range(n):
                z = wz + (i - (n - 1) / 2) * R['gap']
                wheel(f'WHEEL.{side}.{i + 1:02d}', R['wheelR'], R['trackW'] - 0.06, dict({'Rubber': 'rubber', 'Disc': 'wheel', 'Hub': 'steel'}, **(R.get('wheelMat') or {})), game_matrix((x, R['wheelY'], z)), hull, 'road')
            sz, sy, sr = R['sprocket']; iz, iy, ir = R['idler']
            wheel(f'SPROCKET.{side}', sr, R['trackW'] + 0.02, {'Rubber': 'dark', 'Disc': R.get('sprMat', 'paint2'), 'Hub': 'steel'}, game_matrix((x, sy, sz)), hull, 'sprocket')
            wheel(f'IDLER.{side}', ir, R['trackW'], {'Rubber': 'wheel', 'Disc': R.get('sprMat', 'paint2'), 'Hub': 'steel'}, game_matrix((x, iy, iz)), hull, 'road')
        part('TRACK.SHOE', 'RL.TrackShoe', {'Width': R['trackW'], 'Length': R['shoe'], 'Thick': R['thick']}, None, game_matrix(), None)
    for i, t in enumerate(R.get('tyres', [])):
        sides = (('L', 1), ('R', -1)) if t['x'] > 0 else (('C', 1),)
        for side, s in sides:
            o = wheel(f'TYRE.{side}.{i + 1:02d}', t['r'], t['w'], {'Rubber': 'rubber', 'Disc': t.get('disc', 'wheel'), 'Hub': 'steel'}, game_matrix((s * t['x'], t['y'], t['z'])), hull, 'tyre', t.get('steps'))
            o['steer'] = 1 if t.get('steer') else 0; o['r'] = t['r']
    hull['running'] = json.dumps(R)
    lay_parts(spec.get('parts', []), hull, names)
    tp = spec['turret']
    if tp.get('kit'): tur = part('TURRET', 'RL.' + tp['kit'], tp['p'], tp.get('mat'), game_matrix(tp['at']), hull)
    else: tur = empty('TURRET', game_matrix(tp['at']), hull)
    lay_parts(tp.get('parts', []), tur, names)
    gp = tp['gun']
    if gp.get('kit'): gun = part('GUN', 'RL.' + gp['kit'], gp['p'], gp.get('mat'), game_matrix(gp['at']), tur)
    else: gun = empty('GUN', game_matrix(gp['at']), tur)
    lay_parts(gp.get('parts', []), gun, names)
    for f in gp.get('fx', []): empty(f['name'], game_matrix(f['at'], f.get('rot', (0, 0, 0))), gun)
    for a in tp.get('antennas', []):
        part(a['name'], 'RL.Cylinder', {'Radius': a.get('r', 0.02), 'Length': a['len'], 'Sides': 5, 'Base': 1.0}, a.get('mat', 'dark'), game_matrix(a['at']), tur)
    for a in spec.get('antennas', []):
        part(a['name'], 'RL.Cylinder', {'Radius': a.get('r', 0.02), 'Length': a['len'], 'Sides': 5, 'Base': 1.0}, a.get('mat', 'dark'), game_matrix(a['at']), hull)
    for f in spec.get('fx', []): empty(f['name'], game_matrix(f['at'], f.get('rot', (0, 0, 0))), hull)


def preview(sid, spec):
    """A three-quarter view from the front left, in Blender's workbench, to look at without the game."""
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'MATERIAL'; sc.display.shading.show_shadows = True
    sc.render.resolution_x, sc.render.resolution_y = 960, 540
    sc.world = bpy.data.worlds.new('w'); sc.world.color = (0.75, 0.75, 0.72)
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    for ob in bpy.data.objects:  # the base model only: the upgrade levels and the swap shapes stay out of the picture
        a = ob
        while a and not a.name.startswith(('KIT.', 'UPG.')): a = a.parent
        if a: ob.hide_render = True
    hull = spec['family'].startswith(('hull.', 'unit.')); d = spec.get('view', 13) if hull else 4
    cam.location = C.to_3x3() @ Vector((d * 0.72, d * 0.52, d * 0.62))
    look = C.to_3x3() @ Vector((0, 1.0 if hull else 0.2, 0)); cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    sc.render.filepath = os.path.join(OUT, sid + '.png')
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(cam)


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for p in argv: build(os.path.abspath(p))
