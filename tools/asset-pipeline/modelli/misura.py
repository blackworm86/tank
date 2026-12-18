# Rustline Commander, models pipeline (design/pipeline-modelli.md, section 9.3): measures a Meshy vehicle placed as
# its recipe places it (turned, scaled, centred, grounded: costruisci.place), to write the recipe's [taglio] and
# [rodiggio] from numbers. Needs only id, meshy, misura (and ruota, scala_su) in the recipe.
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/misura.py -- <recipe.toml>
# Writes tools/asset-pipeline/out/modelli/<id>/misura/: misura.json (per 2 cm of height the half width and the
# length; per 5 cm of length the roof and the track guards' height) and lato.png, sopra.png, fronte.png: orthographic
# views with a grid every 0.25 m (blue), every 1 m (red) and the axes at 0 (green), the game's frame: x left, y up,
# z forward; lato and sopra have the front on the left.
import bpy, sys, os, json, math, tomllib
import numpy as np
from mathutils import Vector, Euler

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import costruisci as C                                             # noqa: E402  (Blender's python, path set above)

PX = 160                                                          # pixels per metre in the views


def views(out, lo, hi):
    """Three orthographic renders, in game metres, with a grid drawn over them afterwards."""
    sc = bpy.context.scene
    sc.render.engine = 'BLENDER_WORKBENCH'; sc.display.shading.light = 'FLAT'; sc.display.shading.color_type = 'TEXTURE'
    sc.view_settings.view_transform = 'Standard'; sc.render.film_transparent = False
    cam = bpy.data.cameras.new('M'); cam.type = 'ORTHO'
    co = bpy.data.objects.new('M', cam); sc.collection.objects.link(co); sc.camera = co
    co.rotation_mode = 'QUATERNION'
    span = {'x': (lo[0], hi[0]), 'y': (lo[1], hi[1]), 'z': (lo[2], hi[2])}
    # (name, camera direction in Blender, its up in Blender, image u axis (game axis, +1 if it grows rightwards), v axis)
    plan = [('lato', Vector((1, 0, 0)), Vector((0, 0, 1)), ('z', -1), ('y', 1)),     # from the left: front on the left
            ('sopra', Vector((0, 0, 1)), Vector((1, 0, 0)), ('z', -1), ('x', -1)),   # from above: front on the left, left down
            ('fronte', Vector((0, -1, 0)), Vector((0, 0, 1)), ('x', 1), ('y', 1))]   # from the front
    for name, d, up, (ua, us), (va, vs) in plan:
        (u0, u1), (v0, v1) = span[ua], span[va]
        u0, u1, v0, v1 = u0 - 0.3, u1 + 0.3, v0 - 0.3, v1 + 0.3
        w, h = int((u1 - u0) * PX), int((v1 - v0) * PX)
        sc.render.resolution_x, sc.render.resolution_y = w, h
        cam.ortho_scale = max(u1 - u0, v1 - v0)
        g = {'x': 0.0, 'y': 0.0, 'z': 0.0}; g[ua] = (u0 + u1) / 2; g[va] = (v0 + v1) / 2
        co.location = C.G(g['x'], g['y'], g['z']) + d * 30
        if up.z:                                                    # the camera's Y (the image's up) along world Z
            co.rotation_quaternion = (-d).to_track_quat('-Z', 'Y')
        else:                                                       # from above: image right = world +Y, up = world -X
            co.rotation_quaternion = Euler((0, 0, math.pi / 2)).to_quaternion()
        path = os.path.join(out, name + '.png'); sc.render.filepath = path
        bpy.ops.render.render(write_still=True)
        img = bpy.data.images.load(path)
        px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)   # rows from the bottom

        def col(val): return int(round((val - u0) / (u1 - u0) * w if us > 0 else (u1 - val) / (u1 - u0) * w))

        def row(val): return int(round((val - v0) / (v1 - v0) * h))        # from the bottom, as Blender stores it
        for axis, a0, a1, f, n in (('u', u0, u1, col, w), ('v', v0, v1, row, h)):
            for k in np.arange(np.ceil(a0 * 4) / 4, a1, 0.25):
                c = (0.1, 0.8, 0.2) if abs(k) < 1e-6 else ((0.9, 0.15, 0.15) if abs(k - round(k)) < 1e-6 else (0.45, 0.6, 1.0))
                i = min(n - 1, max(0, f(k)))
                if axis == 'u': px[:, i, :3] = c
                else: px[i, :, :3] = c
        img.pixels[:] = px.ravel()
        img.filepath_raw = path; img.file_format = 'PNG'; img.save()


def main():
    rpath = os.path.abspath(sys.argv[-1])
    with open(rpath, 'rb') as f:
        R = tomllib.load(f)
    out = os.path.join(C.ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', R['id'], 'misura'); os.makedirs(out, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=os.path.join(C.ROOT, R['meshy']))
    obj = C.join_all()
    s = C.place(obj, R)
    v = np.array([x.co for x in obj.data.vertices])
    g = np.stack([v[:, 0], v[:, 2], -v[:, 1]], 1)                  # game frame
    lo, hi = g.min(0), g.max(0)
    rep = {'scala': round(float(s), 4), 'min': lo.round(3).tolist(), 'max': hi.round(3).tolist(), 'altezze': [], 'lunghezza': []}
    for y in np.arange(0, hi[1], 0.02):
        m = (g[:, 1] >= y) & (g[:, 1] < y + 0.02)
        if m.any():
            rep['altezze'].append([round(float(y), 2), round(float(np.abs(g[m, 0]).max()), 3), round(float(g[m, 2].min()), 3), round(float(g[m, 2].max()), 3)])
    for z in np.arange(lo[2], hi[2], 0.05):
        m = (g[:, 2] >= z) & (g[:, 2] < z + 0.05)
        mid, side = m & (np.abs(g[:, 0]) < 0.3), m & (np.abs(g[:, 0]) > 0.9 * hi[0])
        rep['lunghezza'].append([round(float(z), 2), round(float(g[mid, 1].max()), 3) if mid.any() else None,
                                 round(float(g[side, 1].max()), 3) if side.any() else None])
    with open(os.path.join(out, 'misura.json'), 'w', encoding='utf-8') as f:
        json.dump(rep, f, indent=0)
    views(out, lo, hi)
    print('MISURA', json.dumps({k: rep[k] for k in ('scala', 'min', 'max')}))


main()
