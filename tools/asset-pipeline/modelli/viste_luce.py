"""Rustline Commander, vehicles redone by hand (design/procedura-veicoli.md, 3): a model's free views, fitted to it,
for the side-by-side sheet: <out>/lato, alto, fronte, retro, trequarti .png (900 x 520). EEVEE in the palette's flat
colours; one light for all of them, the sun where it stands in the three-quarter view, turned with the camera (the
same as ricalco_viste.py). Prints the model's size and triangles.
    <blender> -b -P tools/asset-pipeline/modelli/viste_luce.py -- <model .glb> <out>"""
import bpy, sys, math
from mathutils import Vector, Euler

glb, out = sys.argv[sys.argv.index('--') + 1:][:2]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=glb)
sc = bpy.context.scene
ob = [o for o in sc.objects if o.type == 'MESH']
P = [o.matrix_world @ Vector(c) for o in ob for c in o.bound_box]
lo = Vector([min(p[i] for p in P) for i in range(3)])
hi = Vector([max(p[i] for p in P) for i in range(3)])
c = (lo + hi) / 2
print('MISURE', [round(v, 2) for v in hi - lo], 'tri', sum(sum(len(p.vertices) - 2 for p in o.data.polygons) for o in ob))
try:
    sc.render.engine = 'BLENDER_EEVEE'
except TypeError:
    sc.render.engine = 'BLENDER_EEVEE_NEXT'
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True
bg = next(n for n in w.node_tree.nodes if n.type == 'BACKGROUND')
bg.inputs[0].default_value = (.8, .83, .86, 1); bg.inputs[1].default_value = .7
sun = bpy.data.objects.new('s', bpy.data.lights.new('s', 'SUN')); sun.data.energy = 3; sc.collection.objects.link(sun)
D34 = Vector((.75, -1, .75)).normalized()
REL = (-D34).to_track_quat('-Z', 'Y').to_matrix().inverted() @ Euler((.6, .3, .5)).to_matrix()   # the sun, as seen from the camera
cam = bpy.data.objects.new('c', bpy.data.cameras.new('c')); cam.data.type = 'ORTHO'; sc.collection.objects.link(cam); sc.camera = cam
sc.render.resolution_x, sc.render.resolution_y = 900, 520
sc.view_settings.view_transform = 'Standard'
S = max(max(hi - lo) * 1.2, (hi - lo)[2] * 1.2 * 900 / 520)
for n, d, s in [('lato', (1, 0, 0), S), ('alto', (.0001, 0, 1), S), ('fronte', (0, -1, 0), S), ('retro', (0, 1, 0), S),
                ('trequarti', (.75, -1, .75), S * 1.35)]:
    d = Vector(d).normalized()
    cam.location = c + d * 30
    cam.rotation_euler = (0, 0, math.pi / 2) if n == 'alto' else (-d).to_track_quat('-Z', 'Y').to_euler()
    sun.rotation_euler = (cam.rotation_euler.to_matrix() @ REL).to_euler()
    cam.data.ortho_scale = s
    sc.render.filepath = f'{out}/{n}.png'
    bpy.ops.render.render(write_still=True)
