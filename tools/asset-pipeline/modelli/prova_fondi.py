# Rustline Commander, models pipeline (design/pipeline-modelli.md, section 14): a stand-in for a Meshy model, to test
# costruisci.py before Meshy's first model arrives. Takes a game vehicle (.glb), drops the old systems' levels (UPG.*,
# the main gun's first level kept), the kit pieces, the track shoe, debris and LODs, and joins the rest into one mesh,
# as Meshy delivers it: one block with no parts. The recipe ricette/prova_leggero.toml builds the result back.
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/prova_fondi.py -- <vehicle.glb> <out.glb>
# Example: assets/models/light_cmd.glb -> references/meshy/prova_leggero/prova_leggero-m00.glb (gitignored).
import bpy, sys, re, os

src, dst = sys.argv[-2], os.path.abspath(sys.argv[-1])
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
O = bpy.data.objects


def dropped(o):
    """A mesh that is not in a Meshy model: a level of an old system, a kit piece, a shoe, debris, a LOD."""
    p = o
    while p:
        if re.match(r'^(UPG\.(?!WC75\.0)|KIT\.|TRACK\.SHOE|DEBRIS)', p.name) or 'LOD' in p.name:
            return True
        p = p.parent
    return False


for o in list(O):
    if o.type == 'MESH' and dropped(o):
        O.remove(o, do_unlink=True)
meshes = [o for o in O if o.type == 'MESH']
for o in O:
    o.select_set(o.type == 'MESH')
bpy.context.view_layer.objects.active = meshes[0]
bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
bpy.ops.object.join()
for o in [o for o in O if o.type != 'MESH']:
    O.remove(o, do_unlink=True)
os.makedirs(os.path.dirname(dst), exist_ok=True)
bpy.ops.export_scene.gltf(filepath=dst, export_format='GLB')
print('FONDI', len(bpy.context.active_object.data.polygons))
