# Rustline Commander, models pipeline (design/pipeline-modelli.md, section 9.3): a Meshy model made into the game's
# model, in Blender, from the asset's recipe (tools/asset-pipeline/modelli/ricette/<id>.toml). For a vehicle:
#   1. import the Meshy .glb, join it into one mesh, turn it to face forward, scale it to the catalogue's size, ground it;
#   2. clean it: weld, drop the islands too small for the filter (rule L8), fix the normals;
#   3. colours: read the texture face by face, take the nearest palette colour of the asset's faction (CIELAB), fold the
#      colour islands smaller than 2 x 2 blocks into their neighbour (L3, L8), one material VC.<key> per colour;
#   4. reduce to the budget (section 10): planar dissolve, then collapse;
#   5. cut into the moving parts (section 5): the turret above the ring's plane, the gun in front of the mantlet's
#      plane, the running gear below the track guards; close the cuts; lift the turret 2.5 cm (rules M2-M3); pivots;
#   6. remake the running gear with the kit: road wheels, sprockets, idlers, a track shoe, the HULL's `running` extra
#      the game lays the tracks from (src/presentation/vehicle_model.rs Running);
#   7. export assets/models/<id>.glb with the contract's nodes, a preview and the .blend in out/modelli/<id>/.
# Vehicles get no LOD meshes yet: the game's vehicle loader has no LOD and would draw them twice. The soldiers' branch
# (skeleton, weights, the 18 clips of soldier.py) is written when the first Meshy soldier arrives.
# Coordinates in the recipe are the game's: x to the vehicle's left, y up, z forward, metres.
#   <blender> -b --factory-startup -P tools/asset-pipeline/modelli/costruisci.py -- <recipe.toml>
import bpy, bmesh, sys, os, math, json, re, tomllib
import numpy as np
from mathutils import Vector, Matrix

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
BUDGET = {'scafo': 2500, 'arma': 400, 'leggero': 1500, 'medio': 2000, 'pesante': 2500, 'boss': 3500, 'moto': 700,
          'soldato': 800, 'esoscheletro': 1400, 'armafanti': 120, 'cane': 500, 'scena_piccola': 150, 'scena_grande': 400}
BLOCK = 0.18                       # B on vehicles and props (section 2); the soldiers' model takes B / 1.43
LIFT = 0.025                       # rules M2-M3: the turret's floor this far over the hull's roof
MOUNT_PLATE = (0.8, 0.6, 0.35)     # section 4.1: every main weapon's plate, across, up, deep behind the elevation axis
CLEAR = 0.02                       # rule M2: the least gap between two parts, in every position
TONE_SIGMA = 10.0                  # paint 'sposta': how far in hue (CIELAB a, b) a colour still takes the whole step


def gun_limits():
    """The gun's depression and elevation the game draws, degrees (config/game.toml [tank_model])."""
    with open(os.path.join(ROOT, 'config', 'game.toml'), 'rb') as f:
        m = tomllib.load(f)['tank_model']
    return float(m['depress_deg']), float(m['elev_max_deg'])


def G(x, y, z):
    """A point of the game's frame (x left, y up, z forward) in Blender's frame, where the front is -Y: (x, -z, y)."""
    return Vector((x, -z, y))


# ---- colour -------------------------------------------------------------------------------------------------------
def srgb_to_lin(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def lin_to_lab(rgb):
    """Linear sRGB (n, 3) to CIELAB (n, 3), D65."""
    M = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]])
    xyz = rgb @ M.T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[:, 1] - 16, 500 * (f[:, 0] - f[:, 1]), 200 * (f[:, 1] - f[:, 2])], 1)


def palette(faction, allowed=None):
    """The palette keys the asset may use: the recipe's `colori` if given (they must belong to the faction), else all
    the faction's. Names, linear colours, Lab."""
    with open(os.path.join(HERE, 'palette.toml'), 'rb') as f:
        P = tomllib.load(f)['colore']
    keys = [k for k, v in P.items() if faction in v['fazioni'] or 'neutri' in v['fazioni']]   # neutri: every faction's
    if allowed:
        bad = [k for k in allowed if k not in keys]
        if bad:
            sys.exit('colori fuori dalla palette della fazione %s: %s' % (faction, bad))
        keys = list(allowed)
    hexes = np.array([[int(P[k]['hex'][i:i + 2], 16) / 255 for i in (1, 3, 5)] for k in keys])
    lin = srgb_to_lin(hexes)
    return keys, lin, lin_to_lab(lin)


def base_texture(obj):
    """The base colour image of the object's first textured material, as a linear float array (h, w, 4), or None."""
    for s in obj.material_slots:
        m = s.material
        if m and m.use_nodes:
            for nd in m.node_tree.nodes:
                if nd.type == 'BSDF_PRINCIPLED':
                    link = nd.inputs['Base Color'].links
                    if link and link[0].from_node.type == 'TEX_IMAGE' and link[0].from_node.image:
                        img = link[0].from_node.image
                        w, h = img.size
                        px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
                        if not img.is_float and img.colorspace_settings.name in ('sRGB', 'sRGB EOTF'):
                            px[..., :3] = srgb_to_lin(px[..., :3])          # a byte image's pixels are sRGB-encoded
                        return px
    return None


def material_colour(m):
    """A material's base colour (linear), for a model without a texture."""
    if m and m.use_nodes:
        for nd in m.node_tree.nodes:
            if nd.type == 'BSDF_PRINCIPLED':
                return list(nd.inputs['Base Color'].default_value[:3])
    return [0.5, 0.5, 0.5]


L_WEIGHT = 0.5                     # lightness counts half in the colour distance: Meshy's paint is lighter and greyer


def paint(obj, faction, min_area, report, allowed=None, tone='scala'):
    """Every face to the nearest allowed palette colour (CIELAB, lightness weighted by L_WEIGHT); colour islands under
    min_area m2 folded into their biggest neighbour; one material VC.<key> per colour used. The tone match (with
    `allowed`): 'scala' shifts lightness and scales chroma (vehicles: one main colour and greys); 'sposta' moves every
    colour by the step from the model's median colour to colori[0], so the gaps between colours stay as Meshy drew them
    (soldiers: dark browns scaled up would read as skin); 'croma' scales only the chroma (weapons); 'nessuno' compares Meshy's colours as they are (a weapon's
    grey steel and brown wood are already near the palette's)."""
    keys, lin, lab = palette(faction, allowed)
    tex = base_texture(obj)
    me = obj.data
    bm = bmesh.new(); bm.from_mesh(me)
    bm.faces.ensure_lookup_table()
    uv = bm.loops.layers.uv.active
    cols = []
    for f in bm.faces:
        if tex is not None and uv is not None:
            h, w = tex.shape[:2]
            pts = [l[uv].uv for l in f.loops]
            cen = sum(pts, Vector((0, 0))) / len(pts)
            samp = [cen] + [cen.lerp(p, 0.6) for p in pts]          # the middle and toward each corner
            c = np.mean([tex[min(h - 1, max(0, int((s.y % 1.0) * h))), min(w - 1, max(0, int((s.x % 1.0) * w))), :3] for s in samp], 0)
        else:
            m = obj.material_slots[f.material_index].material if obj.material_slots else None
            c = np.array(material_colour(m))
        cols.append(c)
    flab = lin_to_lab(np.array(cols))
    if allowed and tone != 'nessuno':
        # Meshy paints darker and greyer than the palette: the model's most common colour (area-weighted median of
        # lightness and chroma) is brought onto the recipe's main colour, colori[0]; lightness shifts, chroma scales,
        # hues stay, so a grey stays grey and the green stripe stays green
        area = np.array([f.calc_area() for f in bm.faces])
        def wmed(x):
            o = np.argsort(x); c = np.cumsum(area[o]); return x[o][np.searchsorted(c, c[-1] / 2)]
        chroma = np.hypot(flab[:, 1], flab[:, 2])
        b = lab[0]; cb = math.hypot(b[1], b[2])
        dl = b[0] - wmed(flab[:, 0])
        if tone == 'croma':
            # lightness kept; chroma scaled so the model's most saturated tenth reaches the most saturated allowed
            # colour (a weapon: Meshy's wood is a pale brown next to the palette's stock, and would read as steel)
            k = max(math.hypot(x[1], x[2]) for x in lab) / max(1e-3, float(np.percentile(chroma, 90)))
            flab = np.stack([flab[:, 0], flab[:, 1] * k, flab[:, 2] * k], 1)
            report['tono'] = {'saturazione_x': round(float(k), 2)}
        elif tone == 'sposta':
            # the hue step is given in full to the colours near the median and fades for the far ones (boots, face),
            # which Meshy already paints near their palette colour
            ma, mb = wmed(flab[:, 1]), wmed(flab[:, 2])
            da, db = b[1] - ma, b[2] - mb
            near = np.exp(-((flab[:, 1] - ma) ** 2 + (flab[:, 2] - mb) ** 2) / TONE_SIGMA ** 2)
            flab = np.stack([flab[:, 0] + dl, flab[:, 1] + da * near, flab[:, 2] + db * near], 1)
            report['tono'] = {'luce': round(float(dl), 1), 'a': round(float(da), 1), 'b': round(float(db), 1)}
        else:
            k = min(4.0, max(0.5, cb / max(1e-3, wmed(chroma))))
            flab = np.stack([flab[:, 0] + dl, flab[:, 1] * k, flab[:, 2] * k], 1)
            report['tono'] = {'luce': round(float(dl), 1), 'saturazione_x': round(float(k), 2)}
    wv = np.array([1.0 if tone == 'sposta' else L_WEIGHT, 1.0, 1.0])   # 'sposta' keeps the lightness gaps: they count
    idx = (((flab[:, None, :] - lab[None, :, :]) * wv) ** 2).sum(-1).argmin(1)
    for _ in range(3):                                              # fold the small islands, at most three passes
        seen = np.zeros(len(bm.faces), bool); changed = 0
        for f0 in bm.faces:
            if seen[f0.index]:
                continue
            k = idx[f0.index]; isl = [f0]; seen[f0.index] = True; area = 0.0; nb = {}
            i = 0
            while i < len(isl):
                f = isl[i]; i += 1; area += f.calc_area()
                for e in f.edges:
                    for g in e.link_faces:
                        if g is f:
                            continue
                        if idx[g.index] == k:
                            if not seen[g.index]:
                                seen[g.index] = True; isl.append(g)
                        else:
                            nb[idx[g.index]] = nb.get(idx[g.index], 0) + e.calc_length()
            if area < min_area and nb:
                to = max(nb, key=nb.get)
                for f in isl:
                    idx[f.index] = to
                changed += 1
        if not changed:
            break
    used = sorted(set(int(i) for i in idx))
    me.materials.clear()
    for u in used:
        me.materials.append(colour_mat(keys[u], faction, allowed))
    for f in bm.faces:
        f.material_index = used.index(int(idx[f.index]))
    bm.to_mesh(me); bm.free()
    report['colori'] = [keys[u] for u in used]


def colour_mat(key, faction, allowed=None):
    """The material VC.<key> with the palette's colour (the game reads the base colour)."""
    keys, lin, _ = palette(faction, allowed if allowed and key in allowed else None)
    k = keys.index(key) if key in keys else 0
    name = 'VC.' + keys[k]
    mat = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = next(n for n in mat.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    bsdf.inputs['Base Color'].default_value = (*lin[k], 1.0)
    bsdf.inputs['Roughness'].default_value = 0.9
    mat.diffuse_color = (*lin[k], 1.0)
    return mat


# ---- geometry -----------------------------------------------------------------------------------------------------
def join_all():
    """Every imported mesh joined into one object, transforms applied, no parents."""
    meshes = [o for o in bpy.data.objects if o.type == 'MESH']
    for o in bpy.data.objects:
        o.select_set(False)
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
    bpy.ops.object.join()
    obj = bpy.context.active_object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    for o in [o for o in bpy.data.objects if o is not obj]:
        bpy.data.objects.remove(o, do_unlink=True)
    obj.name = 'SRC'
    return obj


def bbox(obj):
    v = np.array([obj.matrix_world @ x.co for x in obj.data.vertices])
    return v.min(0), v.max(0)


def place(obj, R):
    """Turn, scale to the catalogue's size, centre, ground (section 3). The scale factor."""
    rot = R.get('ruota', 0.0)
    if rot:
        obj.data.transform(Matrix.Rotation(math.radians(rot), 4, 'Z'))
    lo, hi = bbox(obj)
    m = R['misura']
    axis = R.get('scala_su', 'larghezza' if 'larghezza' in m else ('altezza' if 'altezza' in m else 'lunghezza'))
    ext = {'larghezza': hi[0] - lo[0], 'lunghezza': hi[1] - lo[1], 'altezza': hi[2] - lo[2]}[axis]
    s = m[axis] / ext
    obj.data.transform(Matrix.Scale(s, 4))
    lo, hi = bbox(obj)
    # the middle: of the whole width; along the length, of the lower third (the running gear, not the gun)
    v = np.array([x.co for x in obj.data.vertices])
    low = v[v[:, 2] < lo[2] + (hi[2] - lo[2]) / 3]
    cy = (low[:, 1].min() + low[:, 1].max()) / 2 if len(low) else (lo[1] + hi[1]) / 2
    off = R.get('sposta', [0.0, 0.0, 0.0])                       # a nudge in the game's frame, after the measure
    obj.data.transform(Matrix.Translation(Vector((-(lo[0] + hi[0]) / 2, -cy, -lo[2])) + G(*off)))
    return s


def clean(obj, min_size):
    """Weld, drop the loose islands smaller than min_size across, fix the normals. How many faces went."""
    bm = bmesh.new(); bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.001)
    bm.faces.ensure_lookup_table()
    seen, drop = set(), []
    for f0 in bm.faces:
        if f0 in seen:
            continue
        isl, stack = [], [f0]; seen.add(f0)
        while stack:
            f = stack.pop(); isl.append(f)
            for e in f.edges:
                for g in e.link_faces:
                    if g not in seen:
                        seen.add(g); stack.append(g)
        vs = [v.co for f in isl for v in f.verts]
        size = (Vector(map(max, *vs)) - Vector(map(min, *vs))).length if len(vs) > 1 else 0
        if size < min_size:
            drop += isl
    drop = list(set(drop))
    bmesh.ops.delete(bm, geom=drop, context='FACES')
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data); bm.free()
    return len(drop)


def reduce(obj, target):
    """Planar dissolve keeping the colours apart, then collapse to `target` triangles (no symmetry: Meshy's halves are
    never mirror images, and the mirrored collapse melts them). The triangles left."""
    bm = bmesh.new(); bm.from_mesh(obj.data)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(3), verts=bm.verts, edges=bm.edges, delimit={'MATERIAL'})
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(obj.data); bm.free()
    n = len(obj.data.polygons)
    flat(obj)
    if n > target:
        mod = obj.modifiers.new('dec', 'DECIMATE'); mod.decimate_type = 'COLLAPSE'; mod.ratio = target / n
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.modifier_apply(modifier=mod.name)
    return len(obj.data.polygons)


def flat(obj):
    """Flat faces, Meshy's smooth custom normals dropped: the game's models are flat-shaded (section 9.1, STILE-M)."""
    me = obj.data
    if me.has_custom_normals:
        bpy.context.view_layer.objects.active = obj
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    me.polygons.foreach_set('use_smooth', [False] * len(me.polygons))


def cut(obj, co, no, where=None):
    """Bisect the mesh by a plane (Blender frame) so the parts separate on a clean edge; only the faces whose middle
    passes `where(centre)`, if given."""
    bm = bmesh.new(); bm.from_mesh(obj.data)
    if where:
        fs = [f for f in bm.faces if where(f.calc_center_median())]
        geom = list({v for f in fs for v in f.verts}) + list({e for f in fs for e in f.edges}) + fs
    else:
        geom = bm.verts[:] + bm.edges[:] + bm.faces[:]
    bmesh.ops.bisect_plane(bm, geom=geom, plane_co=co, plane_no=no, dist=1e-5)
    bm.to_mesh(obj.data); bm.free()


def drop_loose(bm):
    """Vertices and edges no face uses any more (left by a cut or a split): they would count in sizes and pivots."""
    bmesh.ops.delete(bm, geom=[e for e in bm.edges if not e.link_faces], context='EDGES')
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')


def split(obj, name, test):
    """The faces whose middle passes `test(centre)` moved into a new object `name`; it, or None."""
    bm = bmesh.new(); bm.from_mesh(obj.data)
    bm.faces.ensure_lookup_table()
    take = set(f.index for f in bm.faces if test(f.calc_center_median()))
    if not take:
        bm.free(); return None
    bm2 = bm.copy(); bm2.faces.ensure_lookup_table()
    bmesh.ops.delete(bm2, geom=[f for f in bm2.faces if f.index not in take], context='FACES')
    drop_loose(bm2)
    new = bpy.data.meshes.new(name); bm2.to_mesh(new); bm2.free()
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.index in take], context='FACES')
    drop_loose(bm)
    bm.to_mesh(obj.data); bm.free()
    o = bpy.data.objects.new(name, new)
    bpy.context.scene.collection.objects.link(o)
    for m in obj.data.materials:
        new.materials.append(m)
    return o


def cap(obj, flat_tol=0.03):
    """Close the open boundaries a cut left (rule M7), only those that lie flat (within `flat_tol` of their own plane):
    a crooked one (the running gear's cut, along the guards and down the belly) would be filled by a face across the
    wheels; it stays open, under the guards, where the camera does not look."""
    bm = bmesh.new(); bm.from_mesh(obj.data)
    open_e = [e for e in bm.edges if e.is_boundary]
    seen, fill = set(), []
    for e0 in open_e:                                               # boundary loops, by connected open edges
        if e0 in seen:
            continue
        loop, stack = [], [e0]; seen.add(e0)
        while stack:
            e = stack.pop(); loop.append(e)
            for v in e.verts:
                for e2 in v.link_edges:
                    if e2.is_boundary and e2 not in seen:
                        seen.add(e2); stack.append(e2)
        pts = np.array([v.co[:] for e in loop for v in e.verts])
        c = pts.mean(0); _, sv, vt = np.linalg.svd(pts - c)
        if np.abs((pts - c) @ vt[2]).max() <= flat_tol:
            fill += loop
    if fill:
        bmesh.ops.holes_fill(bm, edges=fill, sides=0)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data); bm.free()


def set_origin(obj, p):
    """Move the object's origin to p (Blender frame) without moving its faces."""
    obj.data.transform(Matrix.Translation(-p))
    obj.location = obj.location + p


def cylinder(name, centre, r, w, sides, mat, parent, hub=None, hub_mat=None):
    """A wheel: a cylinder across the vehicle (along X) at `centre` (Blender frame), its origin on its axle. With `hub`
    (a fraction of r) a disc of hub_mat stands 3 cm out of both faces: a dark tyre round a painted hub, not a plain
    drum (the director, 2026-12-18)."""
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=sides, radius1=r, radius2=r, depth=w)
    if hub:
        n0 = len(bm.faces)
        bmesh.ops.create_cone(bm, cap_ends=True, segments=max(6, sides - 4), radius1=r * hub, radius2=r * hub,
                              depth=w + 0.06)
        bm.faces.ensure_lookup_table()
        for f in bm.faces[n0:]:
            f.material_index = 1
    bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=Matrix.Rotation(math.pi / 2, 3, 'Y'))
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    me.materials.append(mat)
    if hub:
        me.materials.append(hub_mat)
    o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o)
    o.parent = parent; o.location = centre - parent.location
    return o


def wheel_kit(name, centre, r, w, kind, mats, parent):
    """A wheel of the running gear, read at a few blocks across (2026-12-19): a road wheel is a dark tyre, a painted
    disc and a dark hub cap, three rings that survive the pixel filter; a sprocket is a painted toothed disc (12 broad
    teeth) with a dark hub; an idler a painted disc with a dark rim and hub. Across the vehicle (X), origin on the axle.
    `mats`: tyre, paint, dark."""
    tyre, paint, dark = mats
    bm = bmesh.new()

    def disc(rr, depth, mi, segs=12, star=0):
        n0 = len(bm.faces)
        if star:
            vs = []
            for k in range(star * 2):
                a = math.pi * k / star
                q = rr if k % 2 == 0 else rr * 0.84
                vs.append(bm.verts.new((q * math.cos(a), q * math.sin(a), -depth / 2)))
            f = bm.faces.new(vs)
            ext = bmesh.ops.extrude_face_region(bm, geom=[f])
            bmesh.ops.translate(bm, vec=(0, 0, depth), verts=[v for v in ext['geom'] if isinstance(v, bmesh.types.BMVert)])
        else:
            bmesh.ops.create_cone(bm, cap_ends=True, segments=segs, radius1=rr, radius2=rr, depth=depth)
        bm.faces.ensure_lookup_table()
        for f in bm.faces[n0:]:
            f.material_index = mi
    if kind == 'road':
        disc(r, w, 0); disc(r * 0.82, w + 0.04, 1, 10); disc(r * 0.26, w + 0.10, 2, 8)
    elif kind == 'sprocket':
        disc(r, w * 0.8, 1, star=12); disc(r * 0.55, w * 0.8 + 0.04, 1, 8); disc(r * 0.26, w * 0.8 + 0.10, 2, 8)
    else:
        disc(r, w, 2, 12); disc(r * 0.82, w + 0.04, 1, 10); disc(r * 0.26, w + 0.10, 2, 8)
    # the colours by where each face lies (the axle along Z here): the faces standing out of the tyre's sides are
    # the painted disc, those standing out furthest near the axle the dark hub cap; the rest the tread
    half = (w * 0.8 if kind == 'sprocket' else w) / 2
    for f in bm.faces:
        c = f.calc_center_median(); rad = math.hypot(c.x, c.y)
        if abs(c.z) > half + 0.035 and rad < r * 0.27:
            f.material_index = 2
        elif abs(c.z) > half + 0.005 or kind == 'sprocket':
            f.material_index = 1
        else:
            f.material_index = 0 if kind == 'road' else 2
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=Matrix.Rotation(math.pi / 2, 3, 'Y'))
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    for mt in (tyre, paint, dark):
        me.materials.append(mt)
    o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o)
    o.parent = parent; o.location = centre - parent.location
    return o


def wheel_kit3(name, centre, r, w, kind, mats, parent):
    """A wheel of the detailed kit 3 (2026-12-22, ours and the player's hulls), kept light (about 125 triangles, the
    vehicles' 5000 for the whole): a dark tyre ring at twelve sides round a painted disc set back in it, a raised hub
    with a dark cap, its bolts on the outer face; the sprocket a painted disc of ten teeth with dark holes on its outer
    face; the idler a painted rim round a disc set back, holed on the outer face. No face that the tyre or the disc
    hides. Across the vehicle (X), origin on the axle; the outer face is the vehicle's side the name says (.L +X, .R -X).
    `mats`: tyre, paint, dark."""
    bm = bmesh.new()
    out = -1.0 if name.endswith('.R') else 1.0                         # local +Z turns to +X below

    def poly(pts, z, mi, up):
        f = bm.faces.new([bm.verts.new((x, y, z)) for x, y in (pts if up else pts[::-1])])
        f.material_index = mi

    def circle(rr, segs, off=0.0):
        return [(rr * math.cos(2 * math.pi * (k + off) / segs), rr * math.sin(2 * math.pi * (k + off) / segs)) for k in range(segs)]

    def prism(pts, depth, mi, sides=True):
        """A flat-faced prism of outline `pts`, `depth` across, centred on z 0; its walls only with `sides`."""
        lo = [bm.verts.new((x, y, -depth / 2)) for x, y in pts]
        hi = [bm.verts.new((x, y, depth / 2)) for x, y in pts]
        n = len(pts)
        faces = [bm.faces.new(hi), bm.faces.new(lo[::-1])]
        if sides:
            faces += [bm.faces.new((lo[k], lo[(k + 1) % n], hi[(k + 1) % n], hi[k])) for k in range(n)]
        for f in faces:
            f.material_index = mi

    def tyre(ro, ri, depth, mi, segs=12):
        """A ring: its outer wall and its two flat faces; the inner wall is hidden by the disc."""
        o0, o1 = circle(ro, segs), circle(ri, segs)
        rings = [[bm.verts.new((x, y, z)) for x, y in c] for c, z in ((o1, -depth / 2), (o0, -depth / 2), (o0, depth / 2), (o1, depth / 2))]
        for a, b in zip(rings, rings[1:]):
            for k in range(segs):
                f = bm.faces.new((a[k], a[(k + 1) % segs], b[(k + 1) % segs], b[k]))
                f.material_index = mi

    def dots(n, rad, rr, z, mi, off=0.5):
        """Small squares on the outer face: bolts or holes."""
        for k in range(n):
            a = 2 * math.pi * (k + off) / n
            cx, cy = rad * math.cos(a), rad * math.sin(a)
            poly([(cx - rr, cy - rr), (cx + rr, cy - rr), (cx + rr, cy + rr), (cx - rr, cy + rr)], z, mi, out > 0)

    if kind == 'road':
        tyre(r, r * 0.80, w, 0)
        for s in (-1, 1):
            poly(circle(r * 0.81, 12), s * (w / 2 - 0.03), 1, s > 0)       # the disc, set back, a face each side
        prism(circle(r * 0.34, 6, 0.5), w + 0.05, 1)                        # the hub
        poly(circle(r * 0.15, 6), out * (w / 2 + 0.05), 2, out > 0)        # its cap
        dots(5, r * 0.25, 0.018, out * (w / 2 + 0.03), 2)                   # the bolts
    elif kind == 'sprocket':
        pts = []
        for k in range(30):
            a = 2 * math.pi * k / 30
            q = r if k % 3 in (1, 2) else r * 0.84
            pts.append((q * math.cos(a), q * math.sin(a)))
        prism(pts, w * 0.8, 1)
        prism(circle(r * 0.34, 6, 0.5), w * 0.8 + 0.06, 1)
        poly(circle(r * 0.15, 6), out * (w * 0.4 + 0.05), 2, out > 0)
        dots(6, r * 0.60, r * 0.09, out * (w * 0.4 + 0.004), 2)            # the holes, dark
    else:
        tyre(r, r * 0.80, w, 1)                                             # the idler's painted rim
        for s in (-1, 1):
            poly(circle(r * 0.81, 12), s * (w / 2 - 0.04), 1, s > 0)
        prism(circle(r * 0.26, 6, 0.5), w + 0.05, 1)
        poly(circle(r * 0.12, 6), out * (w / 2 + 0.05), 2, out > 0)
        dots(6, r * 0.52, r * 0.07, out * (w / 2 - 0.035), 2)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=Matrix.Rotation(math.pi / 2, 3, 'Y'))
    me = bpy.data.meshes.new(name); bm.to_mesh(me); bm.free()
    for mt in mats:
        me.materials.append(mt)
    o = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(o)
    o.parent = parent; o.location = centre - parent.location
    return o


def running_gear(hull, R, faction):
    """Road wheels, sprockets, idlers and one track shoe from the recipe; the HULL's `running` extra (game frame)."""
    rg = R['rodiggio']
    wheel = colour_mat(rg.get('colore_ruote', 'wheel'), faction)
    track = colour_mat(rg.get('colore_cingolo', 'track'), faction)
    hub = rg.get('mozzo')
    hub_mat = colour_mat(rg.get('colore_mozzo', 'wheel'), faction) if hub else None
    n, r, pitch, z0 = rg['ruote'], rg['raggio'], rg['passo'], rg['prima_z']
    tx, tw, th = rg['cingolo_x'], rg['cingolo_largo'], rg.get('spessore', 0.08)
    wy = r + th
    kit = rg.get('kit') in (2, 3)               # the detailed wheels and two-tone shoes (wheel_kit, 2026-12-19)
    wk = wheel_kit3 if rg.get('kit') == 3 else wheel_kit   # kit 3: round, set-back discs, bolts, holes (2026-12-22)
    mats = (wheel, hub_mat or wheel, colour_mat('gunmetal', faction))
    for side, sx in (('L', 1), ('R', -1)):
        for i in range(n):
            at = G(sx * tx, wy, z0 - i * pitch)
            if kit:
                wk('WHEEL.%s.%02d' % (side, i + 1), at, r, tw * 0.8, 'road', mats, hull)
            else:
                cylinder('WHEEL.%s.%02d' % (side, i + 1), at, r, tw * 0.8, 12, wheel, hull, hub, hub_mat)
        for nm, key in (('SPROCKET', 'motrice'), ('IDLER', 'tenditore')):
            z, y, rr = rg[key]
            if kit:
                wk('%s.%s' % (nm, side), G(sx * tx, y, z), rr, tw * 0.7, nm.lower(), mats, hull)
            else:
                cylinder('%s.%s' % (nm, side), G(sx * tx, y, z), rr, tw * 0.7, 10, wheel, hull, hub, hub_mat)
    shoe_len = rg.get('maglia', 0.2)
    bm = bmesh.new(); bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=(tw, shoe_len * 0.9, th), verts=bm.verts)
    if kit:
        # two tones along the shoe, the same thickness: the laid track shows its links as stripes, a block apart
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, shoe_len * 0.15, 0),
                               plane_no=(0, 1, 0))
        for f in bm.faces:
            if f.calc_center_median().y > shoe_len * 0.15:
                f.material_index = 1
    me = bpy.data.meshes.new('TRACK.SHOE'); bm.to_mesh(me); bm.free(); me.materials.append(track)
    if kit:
        me.materials.append(colour_mat('steel', faction))
    shoe = bpy.data.objects.new('TRACK.SHOE', me); bpy.context.scene.collection.objects.link(shoe)
    hull['running'] = {'wheelR': r, 'trackX': tx, 'sprocket': list(rg['motrice']), 'idler': list(rg['tenditore']),
                       'shoe': shoe_len, 'thick': th, 'travel': rg.get('corsa', 0.15)}


def gun_clearance(gun, tp, mz, report):
    """Rule M8: the gun's back end, which turns with it round the trunnions, must stay CLEAR in front of the turret's
    front (the mantlet's plane `mz`) at every elevation. Its corners lie `h` off the trunnions' axis, so it starts
    where d cos(a) - h sin(a) >= (mz - pz) + CLEAR for the widest elevation a; what lies behind that goes."""
    pz = -tp.y                                                      # the trunnions along the game's z
    a = math.radians(max(gun_limits()))
    near = [v.co for v in gun.data.vertices if -v.co.y < mz + 0.4]
    h = max((abs(v.z - tp.z) for v in near), default=0.0)
    d = ((mz - pz) + CLEAR + h * math.sin(a)) / math.cos(a)
    start = pz + d
    if start > mz:
        cut(gun, G(0, 0, start), Vector((0, 1, 0)))
        bm = bmesh.new(); bm.from_mesh(gun.data); bm.faces.ensure_lookup_table()
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if -f.calc_center_median().y < start], context='FACES')
        bm.to_mesh(gun.data); bm.free()
    report['cannone'] = {'inizio_z': round(start, 3), 'fessura_cm': round((max(start, mz) - mz) * 100, 1),
                         'mezza_altezza_cm': round(h * 100, 1), 'alzo_largo': round(math.degrees(a), 1)}


def drop_running_gear(obj, R):
    """Step 5 begun before the colours: Meshy's fused running gear goes, below the track guards and outside the
    belly, so its dark tracks neither weigh on the colours nor take triangles from the budget."""
    T = R['taglio']
    fy, inner = T['parafanghi_y'], T['ventre_x']
    cut(obj, G(0, fy, 0), Vector((0, 0, 1)))
    cut(obj, G(inner, 0, 0), Vector((1, 0, 0))); cut(obj, G(-inner, 0, 0), Vector((1, 0, 0)))
    gone = split(obj, '_rodiggio', lambda c: c.z < fy and abs(c.x) > inner)
    if gone:
        bpy.data.objects.remove(gone, do_unlink=True)


def vehicle_parts(obj, R, report):
    """Steps 5 and 6: the running gear off, the turret and the gun cut out, the kit's running gear on."""
    T = R['taglio']
    ring = T['anello']; ry = ring['y']; rc = G(ring['centro'][0], ry, ring['centro'][1])
    cut(obj, G(0, ry, 0), Vector((0, 0, 1)))                        # the turret: above the ring, round it
    reach = T.get('torretta_r', ring['raggio'] * 1.7)
    tp = G(*T['orecchioni']); mz = T['mantelletto_z']; br = T.get('canna_r', 0.35)
    # the barrel: a box round its axis in front of the mantlet, its sides cut first so no long face crosses them
    ahead = lambda c: c.y < -mz + 0.05
    cut(obj, G(0, 0, mz), Vector((0, 1, 0)), lambda c: c.z > ry)     # the mantlet's plane first, then the box's sides
    for co, no in ((Vector((tp.x + br, 0, 0)), Vector((1, 0, 0))), (Vector((tp.x - br, 0, 0)), Vector((1, 0, 0))),
                   (Vector((0, 0, tp.z + br)), Vector((0, 0, 1))), (Vector((0, 0, tp.z - br)), Vector((0, 0, 1)))):
        cut(obj, co, no, ahead)
    in_barrel = lambda c: c.y < -mz and abs(c.x - tp.x) < br and abs(c.z - tp.z) < br
    in_turret = lambda c: c.z > ry and (math.hypot(c.x - rc.x, c.y - rc.y) < reach or in_barrel(c))
    tur = split(obj, 'TURRET', in_turret)
    gun = None
    if tur:                                                         # the gun: in front of the mantlet, round its axis
        gun = split(tur, 'GUN', in_barrel)
        # slivers of the mantlet's face left in front of its plane round the barrel go: capped, they would cross it
        sliver = split(tur, '_sliver', lambda c: c.y < -mz and abs(c.x - tp.x) < br + 0.45 and abs(c.z - tp.z) < br + 0.25)
        if sliver:
            bpy.data.objects.remove(sliver, do_unlink=True)
        cap(tur)
        if gun:
            gun_clearance(gun, tp, mz, report)
            cap(gun)
    cap(obj)
    obj.name = obj.data.name = 'HULL'
    report['scafo_sopra_anello'] = sum(1 for p in obj.data.polygons if p.center.z > ry + 0.005)   # should be 0 near the ring
    rig_parts(obj, tur, gun, R, report)


def rig_parts(obj, tur, gun, R, report):
    """The turret lifted (rules M2-M3) on its ring's centre, the gun on its trunnions, FX.muzzle, SOCK.gun.1, the kit's
    running gear: the pivots and nodes of the contract, for a cut Meshy model or a hand-made one."""
    T = R['taglio']
    ring = T['anello']; ry = ring['y']; rc = G(ring['centro'][0], ry, ring['centro'][1])
    tp = G(*T['orecchioni'])
    lift = Vector((0, 0, LIFT))
    if tur:
        tur.data.transform(Matrix.Translation(lift)); set_origin(tur, rc + lift)
        tur.parent = obj
        if gun:
            gun.data.transform(Matrix.Translation(lift)); set_origin(gun, tp + lift)
            gun.parent = tur; gun.location = gun.location - tur.location
            front = min(v.co.y for v in gun.data.vertices)
            fx = bpy.data.objects.new('FX.muzzle', None); bpy.context.scene.collection.objects.link(fx)
            fx.parent = gun; fx.location = (0, front, 0)
            if R.get('cannone', 'togli') == 'togli':                # section 4: the weapon comes from its own asset;
                gun.data.clear_geometry()                           # GUN stays as its pivot, SOCK.gun.1 sits on it
                report.setdefault('cannone', {})['tolto'] = True
        if gun is None:
            # no gun on the hull (section 4.1): GUN stays as the empty pivot the weapon's moving part rides on
            gun = bpy.data.objects.new('GUN', None); bpy.context.scene.collection.objects.link(gun)
            gun.parent = tur; gun.location = tp + lift - tur.location
        sock = bpy.data.objects.new('SOCK.gun.1', None); bpy.context.scene.collection.objects.link(sock)
        sock.parent = tur; sock.location = gun.location.copy()
        sock['size'] = list(MOUNT_PLATE)                            # the plate the weapons bolt on (section 4.1)
        report['attacco'] = {'sopra_anello_m': round(tp.z - ry, 3), 'davanti_anello_m': round(rc.y - tp.y, 3),
                             'di_lato_m': round(tp.x - rc.x, 3)}
    if 'rodiggio' in R:
        running_gear(obj, R, R['fazione'])
    report['parti'] = {o.name: len(o.data.polygons) for o in bpy.data.objects if o.type == 'MESH'}


def hand_made_vehicle(R, report):
    """A vehicle retopologised by hand over Meshy's model (`mano` in the recipe, 2026-12-18): a .glb of pieces named
    HULL_*, TURRET_*, GUN_* in the placed model's frame (Blender's, front -Y), the turret's floor on the ring's plane,
    palette materials VC.<key>. Each group is joined into its part; the gun keeps rule M8's gap; then the pivots."""
    bpy.ops.import_scene.gltf(filepath=os.path.join(ROOT, R['mano']))
    groups = {}
    for o in list(bpy.data.objects):
        if o.type != 'MESH':
            bpy.data.objects.remove(o, do_unlink=True)
            continue
        groups.setdefault(o.name.split('_')[0], []).append(o)
    parts = {}
    for key, objs in groups.items():
        for o in bpy.context.view_layer.objects:
            o.select_set(False)
        for o in objs:
            o.select_set(True)
        bpy.context.view_layer.objects.active = objs[0]
        bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
        if len(objs) > 1:
            bpy.ops.object.join()
        o = bpy.context.active_object
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
        o.name = o.data.name = key
        for sl in o.material_slots:
            if sl.material and sl.material.name.startswith('VC.'):
                sl.material = colour_mat(sl.material.name.split('.')[1], R['fazione'], R.get('colori'))
        parts[key] = o
    hull, tur, gun = parts['HULL'], parts.get('TURRET'), parts.get('GUN')
    if gun is not None:
        T = R['taglio']
        gun_clearance(gun, G(*T['orecchioni']), T['mantelletto_z'], report)
        cap(gun)
    report['triangoli'] = {k: sum(len(p.vertices) - 2 for p in o.data.polygons) for k, o in parts.items()}
    rig_parts(hull, tur, gun, R, report)
    return hull


def hand_made_weapon(R, report):
    """A main weapon made by hand on the standard mount (section 4.1, `mano` in a recipe of famiglia "arma"): pieces
    named MANT_* (the plate, fixed to the turret) and GUN_* (what elevates) in the mount's frame, the origin on the
    elevation axis at the plate's front face, front -Y. MANT and GUN both keep their origin on the axis; FX.muzzle
    goes on the GUN's front; rule M8's gap is kept in front of the plate. Empties drawn in the model and named FX.* or
    PILOT (the effects' points agreed with the weapons session, production/piano-armi.md: FX.muzzle, FX.muzzle.2,
    FX.launch.N, FX.exhaust, FX.wire, FX.heat) are kept as children of GUN where they stand; a drawn FX.muzzle or
    PILOT replaces the one placed by rule."""
    bpy.ops.import_scene.gltf(filepath=os.path.join(ROOT, R['mano']))
    groups, drawn = {}, {}
    for o in list(bpy.data.objects):
        if o.type != 'MESH':
            nm = re.sub(r'\.\d{3}$', '', o.name)                 # without Blender's .001 of a clash
            if o.type == 'EMPTY' and (nm.startswith('FX.') or nm == 'PILOT'):
                drawn[nm] = o.matrix_world.copy()
            bpy.data.objects.remove(o, do_unlink=True)
            continue
        groups.setdefault(o.name.split('_')[0], []).append(o)
    parts = {}
    for key, objs in groups.items():
        bpy.ops.object.select_all(action='DESELECT')
        for o in objs:
            o.select_set(True)
        bpy.context.view_layer.objects.active = objs[0]
        bpy.ops.object.parent_clear(type='CLEAR_KEEP_TRANSFORM')
        if len(objs) > 1:
            bpy.ops.object.join()
        o = bpy.context.active_object
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
        o.name = o.data.name = key
        for sl in o.material_slots:
            if sl.material and sl.material.name.startswith('VC.'):
                sl.material = colour_mat(sl.material.name.split('.')[1], R['fazione'], R.get('colori'))
        parts[key] = o
    gun = parts['GUN']
    gun_clearance(gun, Vector((0, 0, 0)), 0.0, report)
    cap(gun)
    front = min(v.co.y for v in gun.data.vertices)
    for nm, mw in drawn.items():
        e = bpy.data.objects.new(nm, None); bpy.context.scene.collection.objects.link(e)
        e.parent = gun; e.matrix_world = mw
    if drawn:
        report['nodi_fx'] = {nm: [round(c, 3) for c in mw.translation] for nm, mw in sorted(drawn.items())}
    if 'FX.muzzle' not in drawn:
        fx = bpy.data.objects.new('FX.muzzle', None); bpy.context.scene.collection.objects.link(fx)
        fx.parent = gun; fx.location = (0, front, 0)
    if 'fiamma_pilota' in R and 'PILOT' not in drawn:
        # a flamethrower's pilot flame: an empty PILOT on the GUN at the nozzle's mouth, `giu_m` under its axis; the game
        # lights a small fire there, made of the same plumes as every fire ([tank_model] pilot_flame, plumes.rs)
        pilot = bpy.data.objects.new('PILOT', None); bpy.context.scene.collection.objects.link(pilot)
        pilot.parent = gun; pilot.location = (0, front, -R['fiamma_pilota'].get('giu_m', 0.0))
        report['fiamma_pilota'] = {'punto': [round(c, 3) for c in pilot.location]}
    P = [p for o in parts.values() for p in (o.matrix_world @ v.co for v in o.data.vertices)]
    report['ingombro'] = {'largo_m': round(max(p.x for p in P) - min(p.x for p in P), 3),
                          'dietro_asse_m': round(max(p.y for p in P), 3), 'davanti_asse_m': round(-front, 3)}
    report['triangoli'] = {k: sum(len(p.vertices) - 2 for p in o.data.polygons) for k, o in parts.items()}
    return parts


def preview_tracks(R):
    """For the preview only (after the export): a track belt round each side's wheels, as the game lays it from the
    HULL's `running` extra, so the picture shows the tracks the game draws."""
    rg = R['rodiggio']
    track = colour_mat(rg.get('colore_cingolo', 'track'), R['fazione'])
    n, r, pitch, z0 = rg['ruote'], rg['raggio'], rg['passo'], rg['prima_z']
    tx, tw, th = rg['cingolo_x'], rg['cingolo_largo'], rg.get('spessore', 0.08)
    sz, sy, sr = rg['motrice']; iz, iy, ir = rg['tenditore']
    # the belt's side profile (game z forward, y up): under the road wheels, round the sprocket and the idler
    prof = [(z0 + 0.1, 0.0), (sz, sy - sr - th), (sz + sr + th, sy), (sz, sy + sr + th), (iz, iy + ir + th),
            (iz - ir - th, iy), (iz, iy - ir - th), (z0 - (n - 1) * pitch - 0.1, 0.0)]
    for sx in (1, -1):
        bm = bmesh.new()
        for x in (sx * tx - tw / 2, sx * tx + tw / 2):
            for z, y in prof:
                bm.verts.new(G(x, y, z))
        bm.verts.ensure_lookup_table(); m = len(prof)
        for i in range(m):
            j = (i + 1) % m
            bm.faces.new([bm.verts[i], bm.verts[j], bm.verts[m + j], bm.verts[m + i]])
        me = bpy.data.meshes.new('_belt'); bm.to_mesh(me); bm.free(); me.materials.append(track)
        bpy.context.scene.collection.objects.link(bpy.data.objects.new('_belt', me))


def export(path):
    bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', export_extras=True, export_yup=True,
                              export_apply=True, export_materials='EXPORT', export_texcoords=False, export_normals=True)


def preview(path):
    """A three-quarter view from the front left, flat studio light."""
    sc = bpy.context.scene
    sc.render.engine = 'BLENDER_WORKBENCH'; sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'MATERIAL'
    sc.render.resolution_x, sc.render.resolution_y = 1200, 800
    sc.view_settings.view_transform = 'Standard'
    cam = bpy.data.cameras.new('CAMP'); co = bpy.data.objects.new('CAMP', cam); sc.collection.objects.link(co); sc.camera = co
    co.location = (8, -9, 7); co.rotation_mode = 'QUATERNION'
    co.rotation_quaternion = (Vector((0, 0, 0.8)) - co.location).to_track_quat('-Z', 'Y')
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)


def main():
    rpath = os.path.abspath(sys.argv[-1])
    with open(rpath, 'rb') as f:
        R = tomllib.load(f)
    aid = R['id']
    out_dir = os.path.join(ROOT, 'tools', 'asset-pipeline', 'out', 'modelli', aid); os.makedirs(out_dir, exist_ok=True)
    report = {'id': aid, 'ricetta_v': R.get('v', 1)}
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if R.get('mano'):
        if R['famiglia'] == 'arma':
            hand_made_weapon(R, report)
        else:
            hand_made_vehicle(R, report)
        for o in bpy.data.objects:
            if o.type == 'MESH':
                flat(o)
        return finish(R, aid, out_dir, report)
    bpy.ops.import_scene.gltf(filepath=os.path.join(ROOT, R['meshy']))
    obj = join_all()
    report['scala'] = round(float(place(obj, R)), 4)
    report['facce_tolte'] = clean(obj, BLOCK / 2)
    if 'rodiggio' in R and 'taglio' in R:
        drop_running_gear(obj, R)
    report['facce_meshy'] = len(obj.data.polygons)
    paint(obj, R['fazione'], (2 * BLOCK) ** 2 * R.get('isole_k', 1.0), report, R.get('colori'))
    share = 0.8 if 'rodiggio' in R else 1.0                         # the kit's running gear takes the rest
    report['triangoli'] = reduce(obj, int(BUDGET[R['classe']] * share))
    if R['famiglia'] in ('scafo', 'mezzo') and 'taglio' in R:
        vehicle_parts(obj, R, report)
    else:
        obj.name = obj.data.name = R.get('nodo', 'HULL')
    for o in bpy.data.objects:
        if o.type == 'MESH':
            flat(o)
    finish(R, aid, out_dir, report)


def finish(R, aid, out_dir, report):
    """Export, the preview (with the tracks the game lays), the .blend and the report."""
    dst = os.path.join(ROOT, R.get('uscita', 'assets/models/%s.glb' % aid))
    export(dst)
    if 'rodiggio' in R:
        preview_tracks(R)
    preview(os.path.join(out_dir, 'anteprima.png'))
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(out_dir, aid + '.blend'))
    report['glb'] = os.path.relpath(dst, ROOT).replace('\\', '/')
    with open(os.path.join(out_dir, 'costruisci.json'), 'w', encoding='utf-8') as f:
        json.dump(report, f, ensure_ascii=False, indent=1)
    print('COSTRUISCI', json.dumps(report, ensure_ascii=False))


if __name__ == "__main__":
    main()
