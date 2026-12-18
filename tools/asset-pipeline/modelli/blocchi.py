# Rustline Commander, models pipeline (design/pipeline-modelli.md, sections 2 and 9.4): the block test.
# Renders a model as the game's pixel filter shows it (src/presentation/pixel_units.rs, block_px): the game camera's
# 32 degree view at a zoom distance, its pitch for that zoom (camera.rs pitch_for), the 3D image at the height a quality
# draws it (bassa at 1080p: 540 px), blocks of N x N pixels that take the colour of their middle pixel. It renders each
# heading (8 by default) eight times finer than the game, flat, with one colour per part and one per material, samples
# the middle of every block and tells, per part and per material, how many blocks it keeps in the worst heading and in
# how many headings it vanishes. A part that must be seen (rules L1, L2, L4) and vanishes is an error; a colour that
# keeps fewer than 4 blocks (rule L3, 2 x 2) is a warning. It also writes a sheet: the model as drawn, then in blocks
# with the 1-block dark outline, one column per heading.
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/blocchi.py -- <model.glb> <out_dir>
#       [--scale 1.43] [--dist 84] [--height 540] [--heads 8] [--must GUN,ANT] [--look TEXTURE]
# --look: how the sheet's look pass is shaded: MATERIAL (flat material colours, default) or TEXTURE (a model that keeps
# Meshy's texture; materials without one keep their colour).
# --scale: the drawing scale the game applies (soldiers 1.1 x 1.3 = 1.43; vehicles 1). --must: name prefixes of the
# parts that must always be seen, exact names, a trailing * for a prefix (default: GUN, TURRET, HULL, BODY, ANT*).
import bpy, sys, os, math, json, re
import numpy as np
from mathutils import Vector

FOV = math.radians(32.0)          # config/game.toml [camera] fov_deg
DIST_MIN, DIST_MAX, PITCH_NEAR, PITCH_FAR = 35.0, 160.0, 33.0, 56.0
PIXEL_M, MIN_PX, MAX_PX = 0.125, 2, 12     # [pixel_units] pixel_m, min_px, max_px
FINE = 8                          # rendered this many times finer than the game's pixels
OUTLINE = (0x16 / 255, 0x12 / 255, 0x0e / 255)


def args():
    a = sys.argv[sys.argv.index('--') + 1:]
    opt = {'scale': 1.0, 'dist': 84.0, 'height': 540, 'heads': 8, 'must': 'GUN,TURRET,HULL,BODY,ANT*', 'look': 'MATERIAL'}
    pos = []
    i = 0
    while i < len(a):
        if a[i].startswith('--'):
            opt[a[i][2:]] = a[i + 1]; i += 2
        else:
            pos.append(a[i]); i += 1
    return pos[0], pos[1], float(opt['scale']), float(opt['dist']), int(opt['height']), int(opt['heads']), opt['must'].split(','), opt['look']


def block_px(h, dist):
    """block_px of pixel_units.rs: the screen pixels 12.5 cm covers at the focus, rounded, within min..max; and the
    metres one screen pixel covers there."""
    span = 2 * dist * math.tan(FOV / 2)
    return max(MIN_PX, min(MAX_PX, round(PIXEL_M * h / span))), span / h


def pitch_for(dist):
    """camera.rs pitch_for: the pitch follows the zoom between its limits."""
    t = min(1.0, max(0.0, (dist - DIST_MIN) / (DIST_MAX - DIST_MIN)))
    return math.radians(PITCH_NEAR + (PITCH_FAR - PITCH_NEAR) * t)


def part_name(o):
    """The part a mesh belongs to: its own name less the LOD and the trailing number (WHEEL.L.03 -> WHEEL.L)."""
    n = re.sub(r'[._]LOD\d$', '', o.name)
    return re.sub(r'\.\d+$', '', n)


def id_colours(n):
    """n flat colours far apart, to tell the parts apart after the render."""
    out = []
    for i in range(n):
        hgt = (i * 0.618034) % 1.0
        s, v = (1.0, 1.0) if i % 2 == 0 else (0.6, 0.75)
        k = int(hgt * 6); f = hgt * 6 - k
        p, q, t = v * (1 - s), v * (1 - f * s), v * (1 - (1 - f) * s)
        out.append([(v, t, p), (q, v, p), (p, v, t), (p, q, v), (t, p, v), (v, p, q)][k % 6])
    return out


def base_colour(m):
    """A material's colour as the game reads it (the glTF base colour)."""
    if m.use_nodes:
        for nd in m.node_tree.nodes:
            if nd.type == 'BSDF_PRINCIPLED':
                c = nd.inputs['Base Color'].default_value
                return (c[0], c[1], c[2])
    return tuple(m.diffuse_color[:3])


def render(path, res, color_type):
    """One flat render, as an array (top row first), RGBA."""
    sc = bpy.context.scene
    sc.display.shading.color_type = color_type
    sc.render.resolution_x = sc.render.resolution_y = res
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(path)
    a = np.array(img.pixels[:], dtype=np.float32).reshape(res, res, 4)[::-1]
    bpy.data.images.remove(img)
    os.remove(path)
    return a


def decode(a, cols):
    """Each pixel's index in cols (-1 where nothing is drawn)."""
    rgb, alpha = a[..., :3], a[..., 3]
    c = np.array(cols, dtype=np.float32)
    d = ((rgb[..., None, :] - c[None, None, :, :]) ** 2).sum(-1)
    idx = d.argmin(-1)
    idx[alpha < 0.5] = -1
    return idx


def srgb(c):
    """Linear to sRGB-encoded, as the Standard view transform writes the flat colours."""
    return [((x * 12.92) if x <= 0.0031308 else (1.055 * x ** (1 / 2.4) - 0.055)) for x in c]


def main():
    glb, out_dir, scale, dist, height, heads, must, look_shading = args()
    out_dir = os.path.abspath(out_dir)          # Blender writes a relative render path somewhere else
    os.makedirs(out_dir, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb)
    meshes = [o for o in bpy.data.objects if o.type == 'MESH' and 'LOD' not in o.name and not o.name.startswith('Icosphere')]
    for o in bpy.data.objects:
        if o.type == 'MESH' and o not in meshes:
            o.hide_render = True
    root = bpy.data.objects.new('ROOT', None); bpy.context.scene.collection.objects.link(root)
    for o in list(bpy.data.objects):
        if o.parent is None and o is not root:
            o.parent = root
    root.scale = (scale, scale, scale)
    bpy.context.view_layer.update()
    pts = [o.matrix_world @ Vector(c) for o in meshes for c in o.bound_box]
    lo = Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
    hi = Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
    mid = (lo + hi) / 2
    size = max((hi - lo).length, 1.0)

    n, m_px = block_px(height, dist)
    block_m = n * m_px
    fine_m = m_px / FINE
    step = n * FINE                                                 # fine pixels a block
    res = int(math.ceil(size * 1.15 / fine_m / step)) * step        # whole blocks
    pitch = pitch_for(dist)

    sc = bpy.context.scene
    sc.render.engine = 'BLENDER_WORKBENCH'
    sc.display.shading.light = 'FLAT'
    sc.display.render_aa = 'OFF'
    sc.render.dither_intensity = 0.0
    sc.render.film_transparent = True
    sc.view_settings.view_transform = 'Standard'
    cam = bpy.data.cameras.new('CAM'); cam.type = 'ORTHO'; cam.ortho_scale = res * fine_m; cam.clip_end = 200
    co = bpy.data.objects.new('CAM', cam); sc.collection.objects.link(co); sc.camera = co
    back = Vector((0, -math.cos(pitch), math.sin(pitch)))          # the game looks down at `pitch`: the model turns
    co.location = mid + back * 50
    co.rotation_mode = 'QUATERNION'; co.rotation_quaternion = (-back).to_track_quat('-Z', 'Y')

    parts = sorted({part_name(o) for o in meshes})
    pcol = id_colours(len(parts))
    for o in meshes:
        o.color = (*pcol[parts.index(part_name(o))], 1.0)
    mats = sorted({s.material.name for o in meshes for s in o.material_slots if s.material})
    look = {mn: base_colour(bpy.data.materials[mn]) for mn in mats}
    mcol = id_colours(len(mats))
    pcol_out, mcol_out = [srgb(c) for c in pcol], [srgb(c) for c in mcol]

    tmp = os.path.join(out_dir, '_r.png')
    stats_p = {p: [] for p in parts}
    stats_m = {mn: [] for mn in mats}
    cols = []
    half = step // 2
    for k in range(heads):
        root.rotation_euler = (0, 0, 2 * math.pi * k / heads)
        bpy.context.view_layer.update()
        ip = decode(render(tmp, res, 'OBJECT'), pcol_out)
        for mn in mats:
            bpy.data.materials[mn].diffuse_color = (*mcol[mats.index(mn)], 1.0)
        im = decode(render(tmp, res, 'MATERIAL'), mcol_out)
        for mn in mats:
            bpy.data.materials[mn].diffuse_color = (*look[mn], 1.0)
        al = render(tmp, res, look_shading)
        sp, sm = ip[half::step, half::step], im[half::step, half::step]   # the middle pixel of every block
        for i, p in enumerate(parts):
            stats_p[p].append((int((ip == i).sum()), int((sp == i).sum())))
        for i, mn in enumerate(mats):
            stats_m[mn].append((int((im == i).sum()), int((sm == i).sum())))
        # the sheet's column: the look at twice the game's pixels, then in blocks with the outline round the silhouette
        lk = al[half::step, half::step, :3]
        on = sp >= 0
        edge = np.zeros_like(on)
        edge[1:] |= on[:-1]; edge[:-1] |= on[1:]; edge[:, 1:] |= on[:, :-1]; edge[:, :-1] |= on[:, 1:]
        edge &= ~on
        blk = np.full(lk.shape, 0.92, dtype=np.float32)
        blk[on] = lk[on]; blk[edge] = OUTLINE
        big = np.repeat(np.repeat(blk, step // 4, 0), step // 4, 1)
        full = al[::4, ::4, :3].copy(); full[al[::4, ::4, 3] < 0.5] = 0.92
        cols.append(np.concatenate([full, np.ones((8, full.shape[1], 3), np.float32), big], 0))

    def summary(stats, needed):
        rows = {}
        for name, s in stats.items():
            seen = [b for area, b in s if area > 0]
            if not seen:
                continue
            gone = sum(1 for area, b in s if area > 0 and b == 0)
            rows[name] = {'blocks_min': min(seen), 'blocks_max': max(seen), 'vanishes_in': gone, 'headings': len(seen), 'must': needed(name)}
        return rows
    rp = summary(stats_p, lambda p: any(p == m or (m.endswith('*') and p.startswith(m[:-1])) for m in must))
    rm = summary(stats_m, lambda m: False)
    errors = [f"{p} sparisce in {r['vanishes_in']} viste su {r['headings']}" for p, r in rp.items() if r['must'] and r['vanishes_in'] > 2]
    warns = [f"colore {m}: al più {r['blocks_max']} blocchi (servono 4, 2 x 2)" for m, r in rm.items() if r['blocks_max'] < 4]
    rep = {'model': os.path.basename(glb), 'dist_m': dist, 'height_px': height, 'pitch_deg': round(math.degrees(pitch), 1),
           'block_px': n, 'block_m': round(block_m, 4), 'block_model_m': round(block_m / scale, 4), 'scale': scale,
           'parts': rp, 'colours': rm, 'errors': errors, 'warnings': warns}
    with open(os.path.join(out_dir, 'blocchi.json'), 'w', encoding='utf-8') as f:
        json.dump(rep, f, ensure_ascii=False, indent=1)
    gap = np.ones((cols[0].shape[0], 8, 3), np.float32)
    sheet = np.concatenate(sum([[c, gap] for c in cols], [])[:-1], 1)
    hgt, wid = sheet.shape[:2]
    img = bpy.data.images.new('blocchi', wid, hgt)
    img.pixels = np.concatenate([sheet[::-1], np.ones((hgt, wid, 1), np.float32)], 2).ravel()
    img.filepath_raw = os.path.join(out_dir, 'blocchi.png'); img.file_format = 'PNG'; img.save()
    print('BLOCCHI', json.dumps({'block_m': rep['block_m'], 'block_px': n, 'errors': errors, 'warnings': len(warns)}, ensure_ascii=False))


main()
