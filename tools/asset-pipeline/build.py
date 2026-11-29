# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md), phase 4: the headless build.
#   blender -b --factory-startup -P tools/asset-pipeline/build.py -- <spec.json> [<spec.json> ...]
# For each spec: rebuilds the kit (kit.py), lays out the parts the spec lists, names them by the contract (HULL,
# TURRET, GUN, WHEEL.L.01, SPROCKET.L, IDLER.L, TRACK.SHOE, ANT.n, SOCK.type.n, FX.name, DEBRIS.n), checks that every
# solid looks outward, exports <game>/assets/models/<id>.glb, and keeps the .blend and a preview render in
# tools/asset-pipeline/out/. The spec is in the game's frame (metres, x left, y up, z forward); Blender's is x left,
# -y forward, z up, and the glTF exporter brings it back.
import bpy, sys, os, json, math, glob
from mathutils import Matrix, Euler, Vector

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
    1 the track wider outward (shoes with light extension caps) under a fender widened by bolted plates;
    2 grousers on the shoes and rubber mud flaps at both ends of the fenders;
    3 reinforced road wheels, spoked sprocket and idler, the track tensioner's spring on the fender, hazard stripes.
    UPG.TRACKS.n hold each level's fixed parts (children of HULL, hidden until the level is bought); KIT.* are the
    shapes the game swaps in (the shoe, the wheels), each in its own frame at the origin. Writes R['upDx']."""
    R = spec['running']; hp = spec['hull']['p']
    tw, th, sh = R['trackW'], R['thick'], R['shoe']
    dx = round(tw * R.get('wide', 0.3), 3); R['upDx'] = dx
    (sz, sy, sr), (iz, iy, ir) = R['sprocket'], R['idler']
    top = max(sy + sr, iy + ir) + th                       # the top run of the track
    yf = round(max(hp['Sponson'], top + 0.04), 3)          # the fender: the sponson's edge, or just over the track
    hw = hp['Width'] / 2
    # a hull whose sides come down over the track (the MBT's skirts) widens it inward, out of sight, and gets its
    # fender plates as a lip along the skirt's lower edge; an open running gear widens it outward under a wider fender
    covered = hw > R['trackX'] + tw / 2 + 0.03
    if covered:  # under skirts the track can only fill the room it has: out to the skirt, in to the lower hull
        out = max(0.0, hw - (R['trackX'] + tw / 2) - 0.02); inn = max(0.0, R['trackX'] - tw / 2 - hp['LowWidth'] / 2 - 0.02)
        a = min(out, dx / 2); b = min(inn, dx - a); a = min(out, dx - b); dx = round(a + b, 3); R['upDx'] = dx; R['upShift'] = round((a - b) / 2, 3)
    else: R['upShift'] = round(dx / 2, 3)
    if covered: yf = round(hp['Sponson'], 3); xi = hw - 0.03; xo = hw + 0.13
    else: xo = max(R['trackX'] + tw / 2 + dx + 0.03, hw + 0.1); xi = min(hw, R['trackX'] + tw / 2) - 0.04
    wf = round(xo - xi, 3); xc = round((xo + xi) / 2, 3)
    z0, z1 = min(sz - sr, iz - ir) - 0.08, max(sz + sr, iz + ir) + 0.08   # rear and front ends of the run (front +z)
    if covered: z0, z1 = min(z0, -hp['Length'] / 2 + 0.05), max(z1, hp['Length'] / 2 - 0.05)
    zf = 1 if iz > sz else -1                              # the idler's end: the tensioner sits there
    L = z1 - z0; n = max(3, round(L / 0.95)); seg = L / n
    lv = [[], [], []]
    # 1: plates bolted along the fender, light steel and paint, a lip at each end
    for i in range(n):
        lv[0].append({'kit': 'Plate', 'at': [xc, yf, round(z0 + (i + 0.5) * seg, 3)], 'p': {'Width': wf, 'Length': round(seg - 0.03, 3), 'Thick': 0.03},
                      'mat': ['plate', 'steel', 'plate', 'paint2'][i % 4], 'mirror': True})
    for z in (z0, z1):
        lv[0].append({'kit': 'Box', 'at': [xc, yf - 0.05, round(z, 3)], 'p': {'Size': [wf, 0.04, 0.13]}, 'mat': 'steel', 'mirror': True})
    # 2: mud flaps hanging from both ends, long at the rear, short at the front, on a steel bar
    hfl = round(max(0.3, yf - R['wheelY'] * 0.55), 3); xfl = round(R['trackX'] + R['upShift'], 3); wfl = round(tw + dx, 3)
    for z, k in ((z0 - 0.02, 1.0), (z1 + 0.02, 0.6)):
        h = round(hfl * k, 3); s = 1 if z > 0 else -1
        lv[1].append({'kit': 'Box', 'at': [xfl, round(yf - h / 2, 3), round(z, 3)], 'p': {'Size': [wfl, 0.03, h]}, 'mat': 'rubber', 'mirror': True})
        lv[1].append({'kit': 'Box', 'at': [xfl, yf - 0.03, round(z - s * 0.03, 3)], 'p': {'Size': [wfl + 0.04, 0.05, 0.06]}, 'mat': 'steel', 'mirror': True})
    # 3: the tensioner's spring along the fender at the idler's end, a rod through it, hazard stripes at the front
    zs = round(iz - zf * 0.55, 3); xs = round(max(xo - 0.14, hw + 0.08), 3); ys = round(yf + 0.11, 3)
    lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [xs, ys, zs], 'p': {'Radius': 0.035, 'Length': 1.1, 'Sides': 6}, 'mat': 'dark', 'mirror': True})
    lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [xs, ys, zs], 'p': {'Radius': 0.07, 'Length': 0.62, 'Sides': 8}, 'mat': 'steel', 'mirror': True})
    for j in range(3):
        lv[2].append({'kit': 'Cylinder', 'ax': 'z', 'at': [xs, ys, round(zs - 0.2 + j * 0.2, 3)], 'p': {'Radius': 0.085, 'Length': 0.03, 'Sides': 8}, 'mat': 'dark', 'mirror': True})
    for z in (zs - zf * 0.36, zs + zf * 0.36):
        lv[2].append({'kit': 'Box', 'at': [xs, yf + 0.07, round(z, 3)], 'p': {'Size': [0.16, 0.05, 0.14]}, 'mat': 'dark', 'mirror': True})
    lv[2].append({'kit': 'Stripe', 'at': [xc, yf + 0.031, round(z1 - 0.2, 3)], 'p': {'Width': wf, 'Length': 0.24, 'Count': 5}, 'mirror': True})
    for k, parts in enumerate(lv):
        g = empty(f'UPG.TRACKS.{k + 1}', game_matrix(), hull)
        lay_parts(parts, g, names)
    # the shapes the game swaps in: the wide shoe, the grousered shoe, the reinforced wheel, the spoked sprocket and idler
    ws = tw + dx
    for nm, gr in (('KIT.SHOE1', False), ('KIT.SHOE2', True)):
        s = part(nm, 'RL.TrackShoe', {'Width': ws, 'Length': sh, 'Thick': th}, None, game_matrix(), None)
        cap = [{'kit': 'Box', 'at': [x * (ws / 2 - 0.05), 0, 0], 'p': {'Size': [0.1, sh - 0.05, th + 0.012]}, 'mat': 'plate'} for x in (-1, 1)]
        if gr: cap.append({'kit': 'Box', 'at': [0, th / 2 + 0.03, 0], 'p': {'Size': [ws - 0.04, 0.05, 0.06]}, 'mat': 'steel'})
        lay_parts(cap, s, names)
    wr, ww = R['wheelR'], tw - 0.06
    w3 = part('KIT.WHEEL3', 'RL.RoadWheel', {'Radius': wr, 'Width': ww, 'Sides': R.get('sides', 9)}, {'Hub': 'dark'}, game_matrix(), None)
    # the concept's reinforced wheel: a wide light rim ring, the painted centre, a heavy hub
    lay_parts([{'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(wr * 0.84, 3), 'Length': round(ww + 0.04, 3), 'Sides': R.get('sides', 9)}, 'mat': 'plate'},
               {'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(wr * 0.52, 3), 'Length': round(ww + 0.07, 3), 'Sides': 8}, 'mat': 'paint2'},
               {'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(wr * 0.2, 3), 'Length': round(ww + 0.12, 3), 'Sides': 6}, 'mat': 'dark'}], w3, names)
    for nm, (_, _, r), w in (('KIT.SPROCKET3', R['sprocket'], tw + 0.02), ('KIT.IDLER3', R['idler'], tw)):
        o = part(nm, 'RL.RoadWheel', {'Radius': r, 'Width': w, 'Sides': 10}, {'Rubber': 'wheel', 'Disc': 'dark'}, game_matrix(), None)
        lay_parts([{'kit': 'Box', 'rot': [a, 0, 0], 'p': {'Size': [round(w + 0.04, 3), round(r * 1.7, 3), 0.06]}, 'mat': 'paint2'} for a in (0, 60, 120)]
                  + [{'kit': 'Cylinder', 'ax': 'x', 'p': {'Radius': round(r * 0.3, 3), 'Length': round(w + 0.1, 3), 'Sides': 6}, 'mat': 'steel'}], o, names)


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
    if spec['family'].startswith('hull.'):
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
                part(f'WHEEL.{side}.{i + 1:02d}', 'RL.RoadWheel', {'Radius': R['wheelR'], 'Width': R['trackW'] - 0.06, 'Sides': R.get('sides', 9)}, None, game_matrix((x, R['wheelY'], z)), hull)
            sz, sy, sr = R['sprocket']; iz, iy, ir = R['idler']
            part(f'SPROCKET.{side}', 'RL.RoadWheel', {'Radius': sr, 'Width': R['trackW'] + 0.02, 'Sides': 8}, {'Rubber': 'wheel', 'Disc': 'paint2'}, game_matrix((x, sy, sz)), hull)
            part(f'IDLER.{side}', 'RL.RoadWheel', {'Radius': ir, 'Width': R['trackW'], 'Sides': 8}, {'Rubber': 'wheel', 'Disc': 'paint2'}, game_matrix((x, iy, iz)), hull)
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
            for a in tp.get('antennas', []):  # an aerial on the turret turns with it: the gun never meets it
                part(a['name'], 'RL.Cylinder', {'Radius': a.get('r', 0.02), 'Length': a['len'], 'Sides': 5, 'Base': 1.0}, a.get('mat', 'dark'), game_matrix(a['at']), tur)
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
    if 'turret' in spec:
        clear, zone = clearance(spec, dg)
        bpy.data.objects['HULL']['clearance'] = json.dumps(clear); bpy.data.objects['HULL']['zone'] = json.dumps(zone)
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
    hull = spec['family'].startswith('hull.'); d = 13 if hull else 4
    cam.location = C.to_3x3() @ Vector((d * 0.72, d * 0.52, d * 0.62))
    look = C.to_3x3() @ Vector((0, 1.0 if hull else 0.2, 0)); cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    sc.render.filepath = os.path.join(OUT, sid + '.png')
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(cam)


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for p in argv: build(os.path.abspath(p))
