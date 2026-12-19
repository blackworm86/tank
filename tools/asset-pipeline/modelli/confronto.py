"""The sheet beside the model (2026-12-19): a hull built by costruisci.py (its .blend, with the tracks the game lays)
with a main weapon on its standard mount (SOCK.gun.1 takes MANT, the hull's GUN pivot takes GUN), seen from the
sheet's three-quarter view, rendered flat in the palette's colours; then the sheet's view and the render side by side.
    <blender> -b -P tools/asset-pipeline/modelli/confronto.py -- <hull id> <weapon id> <sheet view .png> <out .png>
The .blend is tools/asset-pipeline/out/modelli/<hull id>/<hull id>.blend; the weapon assets/models/arma_<id>.glb."""
import bpy, sys, os, math
from mathutils import Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
hull_id, weapon_id, sheet, out = sys.argv[sys.argv.index('--') + 1:][:4]
bpy.ops.wm.open_mainfile(filepath=os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', hull_id, hull_id + '.blend'))
sc = bpy.context.scene
sock = bpy.data.objects.get('SOCK.gun.1'); gun = bpy.data.objects.get('GUN')
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=os.path.join(ROOT, 'assets', 'models', 'arma_%s.glb' % weapon_id))
for o in set(bpy.data.objects) - before:
    if o.parent is None and o.name.split('.')[0] in ('MANT', 'GUN'):
        frame = sock if o.name.startswith('MANT') else gun
        o.matrix_world = frame.matrix_world @ o.matrix_world
for o in bpy.data.objects:
    if o.type == 'CAMERA' or o.type == 'LIGHT':
        bpy.data.objects.remove(o, do_unlink=True)
# the camera: the sheet's three-quarter view, the nose to the left and toward us, from a little above
meshes = [o for o in bpy.data.objects if o.type == 'MESH' and o.visible_get()]
pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
lo = Vector([min(p[i] for p in pts) for i in range(3)]); hi = Vector([max(p[i] for p in pts) for i in range(3)])
mid = (lo + hi) / 2
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam)
d = Vector((1.0, -0.62, 0.55)).normalized()
cam.location = mid + d * 14.0
cam.rotation_euler = (mid - cam.location).to_track_quat('-Z', 'Y').to_euler()
cam.data.type = 'ORTHO'; cam.data.ortho_scale = max(hi - lo) * 1.25
sc.camera = cam
try:
    sc.render.engine = 'BLENDER_WORKBENCH'
except TypeError:
    pass
sh = sc.display.shading
sh.light = 'STUDIO'; sh.color_type = 'MATERIAL'; sh.show_shadows = True; sh.shadow_intensity = 0.35
sh.show_cavity = False; sh.background_type = 'VIEWPORT'; sh.background_color = (0.86, 0.86, 0.86)
sc.view_settings.exposure = 0.9
sc.render.resolution_x, sc.render.resolution_y = 1024, 1024
tmp = out + '.render.png'
sc.render.filepath = tmp
bpy.ops.render.render(write_still=True)
# side by side with the sheet's view (Blender's own image API, no PIL in its Python)
a = bpy.data.images.load(sheet); b = bpy.data.images.load(tmp)
w = a.size[0] + b.size[0]; h = max(a.size[1], b.size[1])
img = bpy.data.images.new('side', w, h, alpha=False)
px = [0.86] * (w * h * 4)
for im, x0 in ((a, 0), (b, a.size[0])):
    src = list(im.pixels); iw, ih = im.size
    for y in range(ih):
        o0 = (y * w + x0) * 4
        px[o0:o0 + iw * 4] = src[y * iw * 4:(y + 1) * iw * 4]
img.pixels = px
img.filepath_raw = out; img.file_format = 'PNG'; img.save()
os.remove(tmp)
print('CONFRONTO', out)
