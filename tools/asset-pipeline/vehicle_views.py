# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/vehicle-procedure.md): a vehicle's orthographic views, for its concept.
#   blender -b --factory-startup -P tools/asset-pipeline/vehicle_views.py -- <id> [<id> ...]
# Imports prototypes/rustline-commander/assets/models/<id>.glb and renders it from the side (its front on the image's
# left, as the concept sheets draw it), the front, the back and the top (its front on the left, its right side up),
# plus a three-quarter view, in flat colours on a transparent background: the alpha is the silhouette. The tracks,
# which the game lays at run time, are drawn from the spec's running gear.
# Out, in tools/asset-pipeline/out/concept/: <id>_<view>_look.png (side, front, back, top, threeq) and <id>.extent.json,
# the model's extent in metres without the gun (length along z, width along x, height), the comparison's scale.
# Frames (VF below): side and top 8 m along the vehicle, front and back 5 m across; side, front and back 0-4 m up;
# top 5 m across. 80 px per metre.
import bpy, sys, os, re, json, math
from mathutils import Vector, Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
MODELS = os.path.join(ROOT, 'prototypes', 'rustline-commander', 'assets', 'models')
OUT = os.path.join(HERE, 'out', 'concept')
PPM = 80
# view: (camera direction in Blender's frame, the image's right, the image's up, frame width m, frame height m, frame centre)
# Blender's frame: x the vehicle's left, -y its front, z up.
VF = {
    'side': ((-1, 0, 0), (0, 1, 0), (0, 0, 1), 8.0, 4.0, (0, 0, 2.0)),
    'front': ((0, 1, 0), (1, 0, 0), (0, 0, 1), 5.0, 4.0, (0, 0, 2.0)),
    'back': ((0, -1, 0), (-1, 0, 0), (0, 0, 1), 5.0, 4.0, (0, 0, 2.0)),
    'top': ((0, 0, -1), (0, 1, 0), (-1, 0, 0), 8.0, 5.0, (0, 0, 0)),
}
SKIP = ('DEBRIS', 'SOCK', 'FX.', 'MOD.', 'TRACK.SHOE')


def bought(ob):
    """Under an upgrade bought in play (assets.js): a level UPG.<sys>.n with n > 0, hidden until bought, or a weapon
    drawn for this hull (UPG.W<tag>.0), shown only when mounted. A level 0 is a base part and stays in the views."""
    while ob:
        m = re.match(r'UPG\.([A-Z0-9]+)\.(\d+)$', ob.name)
        if m: return m.group(2) != '0' or m.group(1).startswith('W')
        ob = ob.parent
    return False
SPECS = os.path.join(ROOT, 'prototypes', 'rustline-commander', 'assets', 'specs')


def belt(sc, sid):
    """The tracks, which the game lays from the spec's running gear (js/assets.js rigTrackPath): a chain of boxes
    along the line over the sprocket, the idler and under the road wheels, on each side."""
    spec = json.load(open(os.path.join(SPECS, sid + '.json'), encoding='utf-8')); R = spec.get('running')
    if not R or 'sprocket' not in R: return
    t = R.get('thick', 0.06) / 2; w = R.get('trackW', 0.5)
    (sz, sy, sr), (iz, iy, ir) = (R['sprocket'], R['idler']) if R['sprocket'][0] >= R['idler'][0] else (R['idler'], R['sprocket'])
    ws = sorted([(-o.matrix_world.translation.y, o.matrix_world.translation.z) for o in sc.objects if o.name.startswith('WHEEL.L.')], reverse=True)
    r = R['wheelR']; rs, ri = sr + t, ir + t
    pts = [(sz, sy + rs)]
    for z, y in ws:
        line = iy + ri + (sy + rs - iy - ri) * (z - iz) / (sz - iz)
        if y + r + t > line: pts.append((z, y + r + t))
    pts += [(iz + ri * math.cos(math.pi / 2 + k * math.pi / 6), iy + ri * math.sin(math.pi / 2 + k * math.pi / 6)) for k in range(7)]
    pts += [(z, y - r - t) for z, y in reversed(ws)]
    pts += [(sz + rs * math.cos(-math.pi / 2 + k * math.pi / 6), sy + rs * math.sin(-math.pi / 2 + k * math.pi / 6)) for k in range(7)]
    pts.append(pts[0])
    mat = bpy.data.materials.new('belt'); mat.diffuse_color = (0.08, 0.08, 0.07, 1)
    for s in (1, -1):
        x = s * R['trackX']
        for (z0, y0), (z1, y1) in zip(pts, pts[1:]):
            L = math.hypot(z1 - z0, y1 - y0)
            if L < 1e-4: continue
            bpy.ops.mesh.primitive_cube_add(size=1, location=(x, -(z0 + z1) / 2, (y0 + y1) / 2))
            ob = bpy.context.object; ob.scale = (w, L + 0.02, 2 * t)
            ob.rotation_euler = (math.atan2(y1 - y0, -(z1 - z0)), 0, 0); ob.data.materials.append(mat)


def under(ob, name):
    while ob:
        if ob.name.startswith(name): return True
        ob = ob.parent
    return False


def setup(sid):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(MODELS, sid + '.glb'))
    sc = bpy.context.scene
    for ob in sc.objects:
        if any(under(ob, s) for s in SKIP) or bought(ob): ob.hide_render = True
    sc.render.engine = 'BLENDER_WORKBENCH'
    sh = sc.display.shading; sh.light = 'FLAT'; sh.color_type = 'MATERIAL'
    sc.render.film_transparent = True
    sc.render.image_settings.file_format = 'PNG'; sc.render.image_settings.color_mode = 'RGBA'
    sc.view_settings.view_transform = 'Standard'
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam); sc.camera = cam
    cam.data.clip_end = 100
    return sc, cam


def extent(sc):
    """The bounds of what is drawn, without the gun (whose length is the vehicle's own): game metres."""
    lo = Vector((1e9,) * 3); hi = Vector((-1e9,) * 3)
    for ob in sc.objects:
        if ob.type != 'MESH' or ob.hide_render or under(ob, 'GUN') or under(ob, 'ANT'): continue
        for c in ob.bound_box:
            p = ob.matrix_world @ Vector(c); lo = Vector(map(min, lo, p)); hi = Vector(map(max, hi, p))
    return {'length': round(hi.y - lo.y, 3), 'width': round(hi.x - lo.x, 3), 'height': round(hi.z - lo.z, 3),
            'front': round(-lo.y, 3), 'rear': round(-hi.y, 3), 'left': round(hi.x, 3), 'right': round(lo.x, 3)}


def render(sc, cam, sid, view):
    d, r, u, w, h, c = VF[view]
    d, r, u = Vector(d), Vector(r), Vector(u)
    cam.data.type = 'ORTHO'; cam.data.ortho_scale = max(w, h)
    sc.render.resolution_x = int(w * PPM); sc.render.resolution_y = int(h * PPM)
    R = Matrix((r, u, -d)).transposed()
    cam.matrix_world = Matrix.Translation(Vector(c) - d * 30) @ R.to_4x4()
    sc.render.filepath = os.path.join(OUT, f'{sid}_{view}_look.png')
    bpy.ops.render.render(write_still=True)


def threeq(sc, cam, sid):
    cam.data.type = 'ORTHO'; cam.data.ortho_scale = 8.5
    sc.render.resolution_x = 640; sc.render.resolution_y = 480
    loc = Vector((7, -9, 7)); cam.location = loc
    cam.rotation_euler = (Vector((0, 0, 0.9)) - loc).to_track_quat('-Z', 'Y').to_euler()
    sh = sc.display.shading; sh.light = 'STUDIO'
    sc.render.filepath = os.path.join(OUT, f'{sid}_threeq_look.png')
    bpy.ops.render.render(write_still=True)
    sh.light = 'FLAT'


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for sid in sys.argv[sys.argv.index('--') + 1:]:
        sc, cam = setup(sid)
        belt(sc, sid)
        ex = extent(sc)
        json.dump(ex, open(os.path.join(OUT, sid + '.extent.json'), 'w'), indent=1)
        for v in VF: render(sc, cam, sid, v)
        threeq(sc, cam, sid)
        print('VIEWS', sid, json.dumps(ex))
