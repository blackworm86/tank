# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline, effects: the frames rendered by fire_bake.py packed into flipbook atlases.
#   blender -b --factory-startup -P tools/asset-pipeline/fx/fx_pack.py -- <variant> [loop_frames] [crossfade]
# Reads tools/asset-pipeline/out/fx/<variant>/{e,R,L,T,B,F,K}_NNN.exr, makes a seamless loop (the last frames crossfaded
# into the first), and writes into tools/asset-pipeline/out/fx/<variant>/pack/:
#   a.png  R: lit from the right  G: from the top    B: from the front (the camera's side)  A: coverage (alpha)
#   b.png  R: lit from the left   G: from the bottom B: from the back                      A: the fire's own light (sqrt-encoded)
#   flow/NNN.png  8-bit frames for fx_flow.py (the motion vectors), meta.json (sizes, the light's scale)
# Runs in Blender because Blender reads its own EXR; numpy does the rest.
import bpy, sys, os, json, math
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'out', 'fx')
SUN = {'R': 'right', 'L': 'left', 'T': 'top', 'B': 'bottom', 'K': 'front', 'F': 'back'}  # fire_bake's F sun shines from behind (+y), K from the camera's side


def load(path):
    im = bpy.data.images.load(path, check_existing=False); w, h = im.size
    a = np.empty(w * h * 4, np.float32); im.pixels.foreach_get(a); bpy.data.images.remove(im)
    return a.reshape(h, w, 4)[::-1]  # top row first


def save_png(arr, path):
    h, w = arr.shape[:2]
    im = bpy.data.images.new(os.path.basename(path), w, h, alpha=True, float_buffer=False)
    im.colorspace_settings.name = 'Non-Color'
    im.pixels.foreach_set(np.ascontiguousarray(arr[::-1]).astype(np.float32).ravel())
    im.filepath_raw = path; im.file_format = 'PNG'; im.save(); bpy.data.images.remove(im)


def main(name, L, X):
    src = os.path.abspath(os.path.join(OUT, name)); out = os.path.join(src, 'pack'); os.makedirs(os.path.join(out, 'flow'), exist_ok=True)
    n = len([f for f in os.listdir(src) if f.startswith('e_') and f.endswith('.exr')])
    if n < L + X: L = n - X
    if L < 8: raise SystemExit(f'{name}: only {n} frames rendered')
    fr = {}
    def frame(k, i):
        key = (k, i)
        if key not in fr: fr[key] = load(os.path.join(src, f'{k}_{i:03d}.exr'))
        return fr[key]
    def looped(k, i):  # frame i of the loop: the first X frames blended with the ones after the loop's end
        a = frame(k, i)
        if i >= X: return a
        t = (i + 0.5) / X
        return a * t + frame(k, i + L) * (1 - t)
    h, w = frame('e', 0).shape[:2]
    cols = 8; rows = math.ceil(L / cols)
    A = np.zeros((rows * h, cols * w, 4), np.float32); B = np.zeros_like(A)
    E = []  # the fire's light per frame, to find its scale
    light = {k: [] for k in SUN}
    for i in range(L):
        E.append(looped('e', i))
        for k in SUN: light[k].append(looped(k, i))
    emax = max(float(np.percentile(np.max(e[..., :3], 2), 99.7)) for e in E) or 1.0
    lmax = 0.0
    for k in SUN:
        for im in light[k]:
            m = im[..., 3] > 0.05
            if m.any(): lmax = max(lmax, float(np.percentile((np.max(im[..., :3], 2) / np.maximum(im[..., 3], 1e-3))[m], 99.5)))
    lmax = lmax or 1.0
    for i in range(L):
        r, c = divmod(i, cols); ys, xs = slice(r * h, r * h + h), slice(c * w, c * w + w)
        e = E[i]; alpha = np.clip((e[..., 3] - 0.04) / 0.9, 0, 1) ** 0.9  # the thinnest haze cut off: a plume, not a fog filling the frame
        lum = {}
        for k, nm in SUN.items():  # un-premultiplied: how lit the smoke's surface is from that side
            im = light[k][i]; al = np.maximum(im[..., 3], 1e-3)
            lum[nm] = np.clip(np.max(im[..., :3], 2) / al / lmax, 0, 1) * (im[..., 3] > 0.002)
        fire = np.sqrt(np.clip(np.max(e[..., :3], 2) / emax, 0, 1))
        A[ys, xs] = np.stack([lum['right'], lum['top'], lum['front'], alpha], -1)
        B[ys, xs] = np.stack([lum['left'], lum['bottom'], lum['back'], fire], -1)
        g = np.clip(alpha * 0.6 + fire * 0.8, 0, 1)
        save_png(np.stack([g, g, g, np.ones_like(g)], -1), os.path.join(out, 'flow', f'{i:03d}.png'))
    save_png(A, os.path.join(out, 'a.png')); save_png(B, os.path.join(out, 'b.png'))
    meta = {'variant': name, 'frames': L, 'cols': cols, 'rows': rows, 'fw': w, 'fh': h, 'emax': emax, 'lmax': lmax, 'crossfade': X}
    json.dump(meta, open(os.path.join(out, 'meta.json'), 'w'), indent=1)
    print('PACK', json.dumps(meta))


if __name__ == '__main__':
    argv = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
    main(argv[0] if argv else 'flame', int(argv[1]) if len(argv) > 1 else 64, int(argv[2]) if len(argv) > 2 else 16)
