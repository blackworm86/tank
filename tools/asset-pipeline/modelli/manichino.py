# Rustline Commander, models pipeline (design/pipeline-modelli.md, sections 3 and 9.1): the soldiers' body mannequin.
# Every soldier, ours and the raiders', shares one skeleton (soldier.py), so every character sheet in Nano Banana is
# drawn over the same body: this script reads the skeleton of the game's rifleman, puts its arms in the A-pose the sheets
# ask for, wraps each bone in a plain grey ellipsoid and renders front, left side, back and a three-quarter view from
# above, orthographic, on the sheets' light grey. The image is attached to the m-personaggio sheet (Studio).
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/manichino.py -- <soldier.glb> <out.png>
import bpy, sys, math, os
from mathutils import Vector, Matrix

GLB, OUT = sys.argv[-2], sys.argv[-1]
ARM_OUT_DEG = 16.0          # extra swing of the arms away from the body: the rest pose hangs them at ~5 degrees
SKIN = (0.60, 0.60, 0.58, 1.0)
BG = (0.90, 0.90, 0.89)
# Semi-axes across the bone (width x, depth y), metres, per bone: a lean soldier's body without clothes or kit.
RADII = {
    'hips': (0.17, 0.12), 'spine': (0.15, 0.11), 'chest': (0.19, 0.12), 'neck': (0.055, 0.055), 'head': (0.095, 0.11),
    'upperarm': (0.055, 0.055), 'forearm': (0.047, 0.047), 'hand': (0.042, 0.03),
    'thigh': (0.085, 0.085), 'shin': (0.062, 0.062), 'foot': (0.055, 0.045),
}


def radii(name):
    """The bone's cross-section, from its name without the side suffix."""
    return RADII[name.split('.')[0]]


def bone_segments(arm):
    """Each bone's head and tail in world space, the arms swung out by ARM_OUT_DEG round their shoulder."""
    segs = {}
    for b in arm.data.bones:
        segs[b.name] = [arm.matrix_world @ b.head_local, arm.matrix_world @ b.tail_local]
    for side, sign in (('L', -1), ('R', 1)):     # +X is his left: a negative turn round Y swings the left hand out
        pivot = segs['upperarm.' + side][0].copy()
        rot = Matrix.Rotation(math.radians(ARM_OUT_DEG) * sign, 4, 'Y')
        for n in ('upperarm', 'forearm', 'hand'):
            segs[n + '.' + side] = [pivot + (rot @ (p - pivot).to_4d()).to_3d() for p in segs[n + '.' + side]]
    return segs


def ellipsoid(name, a, b, mat):
    """A grey ellipsoid filling the bone from a to b; the head is a ball reaching the top of the skull."""
    rx, ry = radii(name)
    axis = b - a
    length = axis.length
    if name == 'head':                      # the skull: from the neck joint up to 1.74 m, a little forward
        centre = a + Vector((0, -0.01, 0.09)); half = 0.12
    elif name.startswith('foot'):           # the boot: flat on the ground, from the heel to the toe (the bone dips under it)
        centre = Vector((a.x, a.y - 0.07, 0.05)); half = 0.14; axis = Vector((0, -1, 0)); length = 1.0
    else:
        centre = (a + b) / 2; half = length / 2 + min(rx, ry) * 0.6
    bpy.ops.mesh.primitive_uv_sphere_add(segments=32, ring_count=16, radius=1.0, location=centre)
    o = bpy.context.active_object
    o.name = 'M.' + name
    up = Vector((0, 0, 1))
    d = axis.normalized() if length > 1e-6 else up
    if name == 'head':
        d = up
    o.rotation_mode = 'QUATERNION'
    o.rotation_quaternion = up.rotation_difference(d)
    o.scale = (rx, ry, half)
    o.data.materials.append(mat)
    bpy.ops.object.shade_smooth()
    return o


def camera(name, loc, target, scale):
    """An orthographic camera at loc looking at target, scale metres tall."""
    cam = bpy.data.cameras.new(name)
    cam.type = 'ORTHO'
    cam.ortho_scale = scale
    o = bpy.data.objects.new(name, cam)
    bpy.context.scene.collection.objects.link(o)
    o.location = loc
    o.rotation_mode = 'QUATERNION'
    o.rotation_quaternion = (Vector(target) - Vector(loc)).to_track_quat('-Z', 'Y')
    return o


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=GLB)
    arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
    segs = bone_segments(arm)
    for o in [o for o in bpy.data.objects if o.type != 'ARMATURE']:
        bpy.data.objects.remove(o, do_unlink=True)
    mat = bpy.data.materials.new('mannequin')
    mat.diffuse_color = SKIN
    for name, (a, b) in segs.items():
        ellipsoid(name, a, b, mat)
    bpy.data.objects.remove(arm, do_unlink=True)

    sc = bpy.context.scene
    sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.light = 'STUDIO'
    sc.display.shading.color_type = 'MATERIAL'
    sc.display.shading.show_cavity = True
    sc.display.shading.show_shadows = False
    sc.display.shading.background_type = 'VIEWPORT'
    sc.display.shading.background_color = BG
    sc.render.film_transparent = False
    sc.render.resolution_x, sc.render.resolution_y = 600, 1000
    sc.view_settings.view_transform = 'Standard'

    mid = (0, 0, 0.9)
    views = [('front', (0, -6, 0.9)), ('side', (6, 0, 0.9)), ('back', (0, 6, 0.9)),
             ('threeq', (4.2, -4.2, 0.9 + 6 * math.tan(math.radians(25))))]
    tmp = []
    for name, loc in views:
        sc.camera = camera('CAM.' + name, loc, mid, 2.1)
        path = os.path.join(os.path.dirname(os.path.abspath(OUT)), '_m_' + name + '.png')
        sc.render.filepath = path
        bpy.ops.render.render(write_still=True)
        tmp.append(path)

    # one sheet: the four views side by side on the same grey, no text (Gemini copies any writing it sees)
    imgs = [bpy.data.images.load(p) for p in tmp]
    w, h = imgs[0].size
    gap = 40
    W, H = len(imgs) * w + (len(imgs) + 1) * gap, h + 2 * gap
    bg = list(imgs[0].pixels[0:4])          # the renders' own background, so the sheet is one even grey
    px = bg * (W * H)
    for i, im in enumerate(imgs):
        src = list(im.pixels)
        x0 = gap + i * (w + gap)
        for y in range(h):
            d = ((y + gap) * W + x0) * 4
            px[d:d + w * 4] = src[y * w * 4:(y + 1) * w * 4]
    sheet = bpy.data.images.new('sheet', W, H)
    sheet.pixels = px
    sheet.filepath_raw = OUT
    sheet.file_format = 'PNG'
    sheet.save()
    for p in tmp:
        os.remove(p)
    print('MANNEQUIN', OUT, W, H)


main()
