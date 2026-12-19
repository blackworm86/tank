"""The model over its sheet (2026-12-19): a hull built by costruisci.py (its .blend, tracks laid), with a weapon on
its mount, rendered in the sheet's orthographic views at the sheet's own scale and laid over the sheet's view at half
strength, its outline in red (the turret's in blue), so every difference of shape shows. The scale and place come from the sheet: the hull's
length between `x0` and `x1` px and its ground at `ground` px in the side view, the top view's middle line at `mid` px.
    <blender> -b -P tools/asset-pipeline/modelli/sovrapponi.py -- <hull id> <weapon id> <views dir> <out dir>
        x0 x1 ground mid
The views dir holds <hull id>-lato.png and <hull id>-sopra.png (1024 px, nose to the left)."""
import bpy, sys, os
from mathutils import Vector

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))
a = sys.argv[sys.argv.index('--') + 1:]
hull_id, weapon_id, views, out = a[:4]
x0, x1, ground, mid = (float(v) for v in a[4:8])
bpy.ops.wm.open_mainfile(filepath=os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', hull_id, hull_id + '.blend'))
sc = bpy.context.scene
sock = bpy.data.objects.get('SOCK.gun.1'); gun = bpy.data.objects.get('GUN')
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=os.path.join(ROOT, 'assets', 'models', 'arma_%s.glb' % weapon_id))
for o in set(bpy.data.objects) - before:
    if o.parent is None and o.name.split('.')[0] in ('MANT', 'GUN'):
        o.matrix_world = (sock if o.name.startswith('MANT') else gun).matrix_world @ o.matrix_world
hull_parts = [o for o in before if o.type == 'MESH' and o.visible_get()]
pts = [o.matrix_world @ Vector(c) for o in hull_parts for c in o.bound_box]
ylo, yhi = min(p.y for p in pts), max(p.y for p in pts)
ppm = (x1 - x0) / (yhi - ylo)                         # the sheet's pixels a metre, from the hull's length
print('SCALA', round(ppm, 1), 'px/m; scafo', round(ylo, 2), round(yhi, 2))
try:
    sc.render.engine = 'BLENDER_WORKBENCH'
except TypeError:
    pass
sh = sc.display.shading
sh.light = 'FLAT'; sh.color_type = 'MATERIAL'; sh.show_shadows = False
sc.render.film_transparent = True
sc.render.resolution_x = sc.render.resolution_y = 1024
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); sc.collection.objects.link(cam)
cam.data.type = 'ORTHO'; cam.data.ortho_scale = 1024 / ppm
sc.camera = cam
# the image's middle (512, 512) in the model's frame: x px -> y = ylo + (x - x0) / ppm; the side view's y px -> z
yc = ylo + (512 - x0) / ppm
for view, loc, rot in (('lato', (20.0, yc, (ground - 512) / ppm), (1.5708, 0, 1.5708)),
                       ('sopra', (-(512 - mid) / ppm, yc, 20.0), (0, 0, 1.5708))):
    cam.location = loc; cam.rotation_euler = rot
    tmp = os.path.join(out, '_%s.png' % view)
    sc.render.filepath = tmp
    bpy.ops.render.render(write_still=True)
    sheet = bpy.data.images.load(os.path.join(views, '%s-%s.png' % (hull_id, view)))
    model = bpy.data.images.load(tmp)
    sp, mp = list(sheet.pixels), list(model.pixels)
    w, h = model.size
    px = sp[:]
    for i in range(0, w * h * 4, 4):
        if mp[i + 3] > 0.01:
            for k in range(3):
                px[i + k] = sp[i + k] * 0.5 + mp[i + k] * 0.5
    # the model's outline in red: a covered pixel next to an empty one
    for y in range(1, h - 1):
        for x in range(1, w - 1):
            i = (y * w + x) * 4
            if mp[i + 3] > 0.5 and min(mp[i + 7], mp[i - 1], mp[i + 3 + w * 4], mp[i + 3 - w * 4]) < 0.5:
                px[i:i + 3] = [1.0, 0.0, 0.0]
    # the turret alone, outlined in blue: in plan it shares the hull's colour and would not show
    meshes = [o for o in bpy.data.objects if o.type == 'MESH']
    for o in meshes:
        o.hide_render = o.name != 'TURRET'
    sc.render.filepath = tmp + '_t.png'
    bpy.ops.render.render(write_still=True)
    for o in meshes:
        o.hide_render = False
    tp = list(bpy.data.images.load(tmp + '_t.png').pixels)
    for y in range(1, h - 1):
        for x in range(1, w - 1):
            i = (y * w + x) * 4
            if tp[i + 3] > 0.5 and min(tp[i + 7], tp[i - 1], tp[i + 3 + w * 4], tp[i + 3 - w * 4]) < 0.5:
                px[i:i + 3] = [0.0, 0.3, 1.0]
    os.remove(tmp + '_t.png')
    img = bpy.data.images.new('over_' + view, w, h, alpha=False)
    img.pixels = px
    img.filepath_raw = os.path.join(out, 'sovrapposto-%s.png' % view); img.file_format = 'PNG'; img.save()
    os.replace(tmp, os.path.join(out, 'modello-%s.png' % view))
    print('SOVRAPPOSTO', view)
