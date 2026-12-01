# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/asset-pipeline.md, Contratti: Soldati): the concept's silhouettes, measured.
#   python tools/asset-pipeline/concept_measure.py <spec.json>            the concept's masks and profiles
#   python tools/asset-pipeline/concept_measure.py <spec.json> --compare  ... and the model's against them (overlap)
# The spec's 'concept_views' says where each orthographic view of the turnaround sits in the concept's image: the
# figure's centre column, the top of the helmet and the sole's row (the figure is spec['height'] tall between them),
# and polygons to ignore (the rifle held or slung, which the model carries otherwise). The background is estimated per
# row from the image's left edge; a pixel far from it is the figure.
# Out, in tools/asset-pipeline/out/concept/: <id>_<view>.png, the concept's mask in the comparison frame (x from -0.7 to
# 0.7 m, y from 0 to 1.9 m, 200 px per metre; the front seen from +z with his left on the right, the back from -z, the
# side from his right, his front on the right), <id>_<view>_ignore.png, and <id>.profile.json: per 2 cm of height, the
# figure's extent in each view (metres; for the side view, back and front). With --compare it reads soldier.py's
# renders of the model in the same frames (<id>_<view>_model.png), writes <id>.compare.json (the overlap, IoU, per
# view and in all) and <id>_compare.png (the concept in grey, the model in red, both in white).
import os, sys, json
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
OUT = os.path.join(HERE, 'out', 'concept')
PPM, X0, X1, Y1 = 200, -0.7, 0.7, 1.9
W, H = int((X1 - X0) * PPM), int(Y1 * PPM)


def figure_mask(img, thr=40, edge=8):
    """The figure: far from the row's background colour, small gaps closed (holes are filled per view)."""
    a = np.asarray(img.convert('RGB')).astype(np.int32)
    bg = a[:, :edge].mean(axis=1, keepdims=True)
    m = np.abs(a - bg).sum(axis=2) > thr
    return ndimage.binary_closing(m, iterations=2)


def to_frame(mask, v, height, ignore=None):
    """The view's region of the source mask, resampled to the comparison frame."""
    s = (v['sole'] - v['top']) / height          # source pixels per metre
    out = np.zeros((H, W), bool)
    ys, xs = np.mgrid[0:H, 0:W]
    gy = Y1 - (ys + 0.5) / PPM                    # metres up
    gx = X0 + (xs + 0.5) / PPM                    # metres to the image's right
    sy = np.round(v['sole'] - gy * s).astype(int); sx = np.round(v['cx'] + gx * s).astype(int)
    ok = (sy >= 0) & (sy < mask.shape[0]) & (sx >= v['x0']) & (sx < v['x1']) & (gy >= 0)
    out[ok] = mask[sy[ok], sx[ok]]
    return out


def measure(spec_path):
    spec = json.load(open(spec_path, encoding='utf-8')); sid = spec['id']
    img = Image.open(os.path.join(ROOT, spec['concept']))
    src = figure_mask(img)
    os.makedirs(OUT, exist_ok=True)
    prof = {'id': sid, 'concept': spec['concept'], 'height': spec['height'], 'step': 0.02, 'views': {}}
    for name, v in spec['concept_views'].items():
        ign = Image.new('L', img.size, 0); d = ImageDraw.Draw(ign)
        for poly in v.get('ignore', []): d.polygon([tuple(p) for p in poly], fill=255)
        ign_src = np.asarray(ign) > 0
        cut = src & ~ign_src; cut[v['sole'] - 3:] = False                    # the ground's shadow joins the feet
        cut[:, :v['x0']] = False; cut[:, v['x1']:] = False
        m = to_frame(ndimage.binary_fill_holes(cut), v, spec['height']); g = to_frame(ign_src, v, spec['height'])
        Image.fromarray((m * 255).astype(np.uint8)).save(os.path.join(OUT, f'{sid}_{name}.png'))
        Image.fromarray((g * 255).astype(np.uint8)).save(os.path.join(OUT, f'{sid}_{name}_ignore.png'))
        rows = []
        for k in range(int(spec['height'] / 0.02) + 1):
            y = round(k * 0.02, 2); r = H - 1 - int(y * PPM)
            xs = np.where(m[r])[0]
            rows.append([y, None, None] if not len(xs) else [y, round(X0 + xs.min() / PPM, 3), round(X0 + (xs.max() + 1) / PPM, 3)])
        prof['views'][name] = rows
    json.dump(prof, open(os.path.join(OUT, sid + '.profile.json'), 'w'), indent=0)
    print('measured', sid, list(spec['concept_views']))
    return spec


def compare(spec):
    sid = spec['id']; res = {}; tiles = []; I = U = 0
    for name in spec['concept_views']:
        c = np.asarray(Image.open(os.path.join(OUT, f'{sid}_{name}.png'))) > 0
        g = np.asarray(Image.open(os.path.join(OUT, f'{sid}_{name}_ignore.png'))) > 0
        mp = os.path.join(OUT, f'{sid}_{name}_model.png')
        m = np.asarray(Image.open(mp).convert('L').resize((W, H))) > 128
        i = (c & m & ~g).sum(); u = ((c | m) & ~g).sum(); I += i; U += u
        res[name] = {'iou': round(i / max(1, u), 3), 'concept_only': int((c & ~m & ~g).sum()), 'model_only': int((m & ~c & ~g).sum())}
        t = np.full((H, W, 3), 30, np.uint8)
        t[c & ~m] = (150, 150, 150); t[m & ~c] = (220, 50, 40); t[c & m] = (245, 245, 245); t[g] = t[g] // 2 + (0, 0, 60)
        tiles.append(t)
    res['all'] = {'iou': round(I / max(1, U), 3)}
    json.dump(res, open(os.path.join(OUT, sid + '.compare.json'), 'w'), indent=1)
    Image.fromarray(np.concatenate(tiles, axis=1)).save(os.path.join(OUT, sid + '_compare.png'))
    board(spec)
    print('COMPARE', json.dumps(res))


def board(spec):
    """<id>_board.png: on top the concept's views resampled to the comparison frame, below the model's flat-colour
    renders of the same views (soldier.py, <id>_<view>_look.png), and the three-quarter view on the right."""
    sid = spec['id']; img = Image.open(os.path.join(ROOT, spec['concept'])).convert('RGB')
    looks = [os.path.join(OUT, f'{sid}_{v}_look.png') for v in list(spec['concept_views']) + ['threeq']]
    if not all(os.path.exists(p) for p in looks): return
    k = 2; top = []
    for name, v in spec['concept_views'].items():
        s = (v['sole'] - v['top']) / spec['height']
        x0, x1 = v['cx'] + X0 * s, v['cx'] + X1 * s; y0 = v['sole'] - Y1 * s
        top.append(img.crop((int(x0), int(y0), int(x1), int(v['sole']))).resize((W * k, H * k)))
    bottom = [Image.open(p).convert('RGB').resize((W * k, H * k)) for p in looks[:-1]]
    tq = Image.open(looks[-1]).convert('RGB').resize((W * k, H * k))
    n = len(top); out = Image.new('RGB', (W * k * (n + 1), H * k * 2), (205, 205, 200))
    for i, (a, b) in enumerate(zip(top, bottom)): out.paste(a, (i * W * k, 0)); out.paste(b, (i * W * k, H * k))
    out.paste(tq, (n * W * k, H * k // 2))
    out.save(os.path.join(OUT, sid + '_board.png'))


if __name__ == '__main__':
    spec = measure(os.path.abspath(sys.argv[1]))
    if '--compare' in sys.argv: compare(spec)
