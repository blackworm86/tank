"""Rustline Commander, vehicles redone by hand (design/procedura-veicoli.md, 3): the model rendered in its sheet's
orthographic views at the exact scale and place of the sheet's crops (the view table ricalco/<id>.toml), transparent,
for ricalco_sovrapponi.py and ricalco_foglio.py: <out>/<view>.png. EEVEE in the palette's flat colours, and one light
for every view: the sun stands where it is in the three-quarter view (viste_luce.py), turned with the camera, so that
no view comes out darker than another (on the rover's first sheets the pink read purple from above).
    <blender> -b --factory-startup -P tools/asset-pipeline/modelli/ricalco_viste.py -- <ricalco/<id>.toml> <out>
        <whole .glb> [<second state's .glb>]"""
import bpy, sys, os, math, tomllib
from mathutils import Vector, Euler

a = sys.argv[sys.argv.index('--') + 1:]
spec, out, glbs = tomllib.load(open(a[0], 'rb')), a[1], {'intero': a[2], 'secondo': a[3] if len(a) > 3 else None}
os.makedirs(out, exist_ok=True)
D34 = Vector((.75, -1, .75)).normalized()                       # viste_luce.py's three-quarter camera, and its sun
REL = (-D34).to_track_quat('-Z', 'Y').to_matrix().inverted() @ Euler((.6, .3, .5)).to_matrix()


def scene_for(glb):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb)
    sc = bpy.context.scene
    try:
        sc.render.engine = 'BLENDER_EEVEE'
    except TypeError:
        sc.render.engine = 'BLENDER_EEVEE_NEXT'
    w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True
    bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND')
    bg.inputs[0].default_value = (.8, .83, .86, 1); bg.inputs[1].default_value = .7
    sc.render.film_transparent = True
    sc.view_settings.view_transform = 'Standard'
    cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); cam.data.type = 'ORTHO'; cam.data.clip_end = 200
    sc.collection.objects.link(cam); sc.camera = cam
    sun = bpy.data.objects.new('sun', bpy.data.lights.new('sun', 'SUN')); sun.data.energy = 3; sc.collection.objects.link(sun)
    return sc, cam, sun


for state, glb in glbs.items():
    views = {n: v for n, v in spec['vista'].items() if not v.get('solo_tavola') and v.get('stato', 'intero') == state}
    if glb is None or not views:
        continue
    sc, cam, sun = scene_for(glb)
    for name, v in views.items():
        x0, y0, x1, y1 = v['box']
        k = v.get('scala', 1)
        w, h = (x1 - x0) * k, (y1 - y0) * k
        sc.render.resolution_x, sc.render.resolution_y = w, h
        cam.data.ortho_scale = max(w, h) / (v.get('px_m', spec['px_m']) * k)     # a strip drawn smaller has its own
        d = Vector(v['guarda']).normalized()
        cam.location = Vector(v['centro']) + d * 60
        if 'su' in v:
            cam.rotation_euler = Euler((0, 0, math.radians(v['su'])))
        else:
            cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
        sun.rotation_euler = (cam.rotation_euler.to_matrix() @ REL).to_euler()
        sc.render.filepath = os.path.join(out, name + '.png')
        bpy.ops.render.render(write_still=True)
        print('RICALCO', state, name, w, h)
