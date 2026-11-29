# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md), phase 4: the headless build.
#   blender -b --factory-startup -P tools/asset-pipeline/build.py -- <spec.json> [<spec.json> ...]
# For each spec: rebuilds the kit (kit.py), lays out the parts the spec lists, names them by the contract (HULL,
# TURRET, GUN, WHEEL.L.01, SPROCKET.L, IDLER.L, TRACK.SHOE, ANT.n, SOCK.type.n, FX.name, DEBRIS.n), checks that every
# solid looks outward, exports <game>/assets/models/<id>.glb, and keeps the .blend and a preview render in
# tools/asset-pipeline/out/. The spec is in the game's frame (metres, x left, y up, z forward); Blender's is x left,
# -y forward, z up, and the glTF exporter brings it back.
import bpy, sys, os, json, math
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
    'RL.TurretCast': {'Paint': 'paint', 'Paint2': 'paint2'},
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


def build(spec_path):
    spec = json.load(open(spec_path, encoding='utf-8'))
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
        for a in spec.get('antennas', []):
            part(a['name'], 'RL.Cylinder', {'Radius': a.get('r', 0.02), 'Length': a['len'], 'Sides': 5, 'Base': 1.0}, a.get('mat', 'dark'), game_matrix(a['at']), hull)
        for k in spec.get('sockets', []): empty(k['name'], game_matrix(k['at'], k.get('rot', (0, 0, 0))), hull, {'size': k['size']})
        for f in spec.get('fx', []): empty(f['name'], game_matrix(f['at'], f.get('rot', (0, 0, 0))), hull)
    else:  # a module: one MODULE root holding its parts, mounted on a socket by the game
        root = empty('MODULE', game_matrix(), None, {'fits': spec['fits'], 'size': spec['size']})
        lay_parts(spec.get('parts', []), root, names)

    # checks the build itself can make: solids looking outward, the triangle count (the track shoe counts once)
    dg = bpy.context.evaluated_depsgraph_get(); warn = []; tris = 0; per = {}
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
    rep = {'id': sid, 'tris': tris, 'by_kit': dict(sorted(per.items(), key=lambda kv: -kv[1])), 'warnings': warn, 'spec': os.path.relpath(spec_path, ROOT).replace('\\', '/')}
    json.dump(rep, open(os.path.join(OUT, sid + '.report.json'), 'w'), indent=1)
    print('BUILD', json.dumps(rep))


def preview(sid, spec):
    """A three-quarter view from the front left, in Blender's workbench, to look at without the game."""
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'MATERIAL'; sc.display.shading.show_shadows = True
    sc.render.resolution_x, sc.render.resolution_y = 960, 540
    sc.world = bpy.data.worlds.new('w'); sc.world.color = (0.75, 0.75, 0.72)
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    hull = spec['family'].startswith('hull.'); d = 13 if hull else 4
    cam.location = C.to_3x3() @ Vector((d * 0.72, d * 0.52, d * 0.62))
    look = C.to_3x3() @ Vector((0, 1.0 if hull else 0.2, 0)); cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    sc.render.filepath = os.path.join(OUT, sid + '.png')
    bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(cam)


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    for p in argv: build(os.path.abspath(p))
