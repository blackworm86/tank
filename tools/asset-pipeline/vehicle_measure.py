# PROTOTYPE - NOT FOR PRODUCTION
# Rustline Commander asset pipeline (design/vehicle-procedure.md): a vehicle's silhouettes against its concept sheet.
#   python tools/asset-pipeline/vehicle_measure.py <id> [<id> ...]   (after vehicle_views.py has rendered the model)
#   python tools/asset-pipeline/vehicle_measure.py --find <concept image>   the sheet's pieces, a first guess at the views
# The spec's 'concept_views' (unit_specs.py) says where each orthographic view sits on the sheet: 'box' [x0, y0, x1, y1]
# in the image's pixels, 'ground' the row under the tracks or tyres (side, front, back), and 'ignore' polygons not to
# count (the gun on the side and top views, a figure or a shadow inside the box). The concept is scaled so that its side
# view, the ignored gun left out, is as long as the model without its gun (<id>.extent.json): the game sets the size,
# the concept the shape. It is placed on the model by the back end and the ground (side), the middle and the ground
# (front, back), the back end and the middle (top).
# Out, in tools/asset-pipeline/out/concept/: <id>_<view>.png (the concept's mask in the model's frame), <id>_compare.png
# (grey the concept only, red the model only, white both, blue ignored), <id>.compare.json (the overlap per view and in
# all), <id>_rows_<view>.txt (every 10 cm along the vehicle, or 5 cm up for the front and back, the concept's runs C
# and the model's M in metres) and <id>_board.png (the concept's views above, the model's below, the three-quarter view).
import os, sys, json
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))
OUT = os.path.join(HERE, 'out', 'concept')
SPECS = os.path.join(ROOT, 'prototypes', 'rustline-commander', 'assets', 'specs')
PPM = 80
FRAME = {'side': (8.0, 4.0), 'front': (5.0, 4.0), 'back': (5.0, 4.0), 'top': (8.0, 5.0)}  # as vehicle_views.py VF


def figure_mask(img, thr=36, edge=8):
    """The vehicle: far from the row's background colour (the sheet's left edge), small gaps closed."""
    a = np.asarray(img.convert('RGB')).astype(np.int32)
    bg = a[:, :edge].mean(axis=1, keepdims=True)
    m = np.abs(a - bg).sum(axis=2) > thr
    return ndimage.binary_closing(m, iterations=2)


def concept_view(src, ign_src, v, name):
    """The view's mask inside its box, the ground's shadow cut, specks dropped, holes filled; and its anchor pixel."""
    x0, y0, x1, y1 = v['box']
    m = np.zeros_like(src); m[y0:y1, x0:x1] = src[y0:y1, x0:x1]
    if v.get('ground'): m[v['ground'] + 1:] = False
    m &= ~ign_src
    lab, n = ndimage.label(m)
    if n > 1:
        sizes = ndimage.sum(m, lab, range(1, n + 1))
        m &= np.isin(lab, [i + 1 for i, sz in enumerate(sizes) if sz >= 0.01 * sizes.max()])
    m = ndimage.binary_fill_holes(m)
    ys, xs = np.where(m)
    if name == 'side': anchor = (xs.max() + 1, v['ground'] + 1)
    elif name == 'top': anchor = (xs.max() + 1, (ys.min() + ys.max() + 1) / 2)
    else: anchor = ((xs.min() + xs.max() + 1) / 2, v['ground'] + 1)
    return m, anchor, (xs.min(), xs.max() + 1)


def flipped(v, W):
    """A view drawn the other way round on the sheet ('flip': true, its front on the right in the side view): the
    view's box and ignore polygons mirrored across the sheet of width W, to be read on the mirrored sheet."""
    if not v.get('flip'): return v
    x0, y0, x1, y1 = v['box']
    out = dict(v); out['box'] = [W - x1, y0, W - x0, y1]
    out['ignore'] = [[[W - x, y] for x, y in poly] for poly in v.get('ignore', [])]
    return out


def sheet_for(v, img, src):
    """The sheet image and its figure mask, mirrored when the view is flipped."""
    if not v.get('flip'): return img, src
    return img.transpose(Image.FLIP_LEFT_RIGHT), src[:, ::-1]


def frame_anchor(name, ex):
    w, h = FRAME[name]
    if name == 'side': return (w / 2 - ex['rear'], h)
    if name == 'top': return (w / 2 - ex['rear'], h / 2 + (ex['left'] + ex['right']) / 2)
    return (w / 2, h)


def resample(src, anchor_c, anchor_f, s, name, channels=False):
    """The concept (mask or colour) in the model's frame: frame metres to the sheet's pixels."""
    w, h = FRAME[name]; W, H = int(w * PPM), int(h * PPM)
    ys, xs = np.mgrid[0:H, 0:W]
    mx = (xs + 0.5) / PPM - anchor_f[0]; my = (ys + 0.5) / PPM - anchor_f[1]
    sx = np.round(anchor_c[0] + mx * s - 0.5).astype(int); sy = np.round(anchor_c[1] + my * s - 0.5).astype(int)
    ok = (sx >= 0) & (sx < src.shape[1]) & (sy >= 0) & (sy < src.shape[0])
    out = np.zeros((H, W, 3) if channels else (H, W), src.dtype)
    if channels: out[:] = 205
    out[ok] = src[sy[ok], sx[ok]]
    return out


def runs(r, at):
    xs = np.where(r)[0]
    if not len(xs): return ''
    out, st, pv = [], xs[0], xs[0]
    for x in xs[1:]:
        if x != pv + 1: out.append((st, pv)); st = x
        pv = x
    out.append((st, pv))
    return ' '.join(f'{at(a):.2f}:{at(b + 1):.2f}' for a, b in out if b - a > 1)


def rows_report(path, name, c, m):
    w, h = FRAME[name]; H = c.shape[0]
    with open(path, 'w') as f:
        if name in ('side', 'top'):  # along the vehicle, front (left) to back
            f.write(f'{name}: per 10 cm along the vehicle (z, + forward), the runs ' + ('up from the ground' if name == 'side' else 'across (+ its right)') + '\n')
            for k in range(int(w * 10)):
                col = int((k + 0.5) * PPM / 10); z = w / 2 - (col + 0.5) / PPM
                if name == 'side': cr, mr = runs(c[::-1, col], lambda i: i / PPM), runs(m[::-1, col], lambda i: i / PPM)
                else: cr, mr = runs(c[::-1, col], lambda i: i / PPM - h / 2), runs(m[::-1, col], lambda i: i / PPM - h / 2)
                if cr or mr: f.write(f'{z:+.2f}  C {cr:<34} | M {mr}\n')
        else:
            f.write(f'{name}: per 5 cm up, the runs across (metres, + the image right)\n')
            for k in range(int(h * 20)):
                r = H - 1 - int((k + 0.5) * PPM / 20); y = (H - r) / PPM
                cr, mr = runs(c[r], lambda i: i / PPM - w / 2), runs(m[r], lambda i: i / PPM - w / 2)
                if cr or mr: f.write(f'{y:.2f}  C {cr:<34} | M {mr}\n')


def measure(sid):
    spec = json.load(open(os.path.join(SPECS, sid + '.json'), encoding='utf-8'))
    ex = json.load(open(os.path.join(OUT, sid + '.extent.json')))
    img = Image.open(os.path.join(ROOT, spec['concept'])).convert('RGB'); rgb = np.asarray(img)
    src0 = figure_mask(img); views = {n: flipped(v, img.width) for n, v in spec['concept_views'].items()}
    ign = {}; srcs = {}; rgbs = {}
    for name, v in views.items():
        im_v, srcs[name] = sheet_for(spec['concept_views'][name], img, src0); rgbs[name] = np.asarray(im_v)
        g = Image.new('L', img.size, 0); d = ImageDraw.Draw(g)
        for poly in v.get('ignore', []): d.polygon([tuple(p) for p in poly], fill=255)
        ign[name] = np.asarray(g) > 0
    cv = {name: concept_view(srcs[name], ign[name], v, name) for name, v in views.items()}
    lo, hi = cv['side'][2]; s = (hi - lo) / ex['length']   # the sheet's pixels per metre
    res = {}; tiles = []; tops = []; bottoms = []; I = U = 0
    for name in views:
        m_c, ac, _ = cv[name]; af = frame_anchor(name, ex)
        c = resample(m_c, ac, af, s, name); g = resample(ign[name], ac, af, s, name)
        Image.fromarray((c * 255).astype(np.uint8)).save(os.path.join(OUT, f'{sid}_{name}.png'))
        look = Image.open(os.path.join(OUT, f'{sid}_{name}_look.png')).convert('RGBA')
        m = ndimage.binary_fill_holes(np.asarray(look)[:, :, 3] > 128)  # a silhouette, holes filled like the concept's
        i = (c & m & ~g).sum(); u = ((c | m) & ~g).sum(); I += i; U += u
        res[name] = {'iou': round(i / max(1, u), 3), 'concept_only': int((c & ~m & ~g).sum()), 'model_only': int((m & ~c & ~g).sum())}
        t = np.full(c.shape + (3,), 30, np.uint8)
        t[c & ~m] = (150, 150, 150); t[m & ~c] = (220, 50, 40); t[c & m] = (245, 245, 245); t[g] = t[g] // 2 + (0, 0, 60)
        tiles.append(t)
        rows_report(os.path.join(OUT, f'{sid}_rows_{name}.txt'), name, c & ~g, m & ~g)
        tops.append(Image.fromarray(resample(rgbs[name], ac, af, s, name, True)))
        bg = Image.new('RGBA', look.size, (205, 205, 205, 255)); bg.alpha_composite(look); bottoms.append(bg.convert('RGB'))
    res['all'] = {'iou': round(I / max(1, U), 3)}; res['scale_px_per_m'] = round(s, 2)
    json.dump(res, open(os.path.join(OUT, sid + '.compare.json'), 'w'), indent=1)
    Hm = max(t.shape[0] for t in tiles)
    strip = np.full((Hm, sum(t.shape[1] for t in tiles) + 8 * (len(tiles) - 1), 3), 205, np.uint8); x = 0
    for t in tiles: strip[:t.shape[0], x:x + t.shape[1]] = t; x += t.shape[1] + 8
    Image.fromarray(strip).save(os.path.join(OUT, sid + '_compare.png'))
    tq = Image.open(os.path.join(OUT, f'{sid}_threeq_look.png')).convert('RGBA')
    Wb = sum(t.width for t in tops) + 8 * (len(tops) - 1)
    board = Image.new('RGB', (Wb, Hm * 2 + 8 + tq.height), (205, 205, 205)); x = 0
    for a, b in zip(tops, bottoms): board.paste(a, (x, 0)); board.paste(b, (x, Hm + 8)); x += a.width + 8
    tb = Image.new('RGBA', tq.size, (205, 205, 205, 255)); tb.alpha_composite(tq); board.paste(tb.convert('RGB'), (Wb // 2 - tq.width // 2, Hm * 2 + 8))
    board.save(os.path.join(OUT, sid + '_board.png'))
    print('COMPARE', sid, json.dumps(res))


def find(image):
    """The sheet's pieces bigger than 2% of it, with their boxes: a first guess at the views' boxes."""
    img = Image.open(image).convert('RGB'); m = figure_mask(img)
    lab, n = ndimage.label(ndimage.binary_dilation(m, iterations=3)); d = ImageDraw.Draw(img); out = []
    for sl in ndimage.find_objects(lab):
        ys, xs = sl
        if (ys.stop - ys.start) * (xs.stop - xs.start) < 0.02 * img.width * img.height: continue
        out.append([xs.start, ys.start, xs.stop, ys.stop]); d.rectangle(out[-1], outline=(255, 0, 0), width=2)
    os.makedirs(OUT, exist_ok=True); img.save(os.path.join(OUT, 'find_' + os.path.splitext(os.path.basename(image))[0] + '.png'))
    print(json.dumps(out))


if __name__ == '__main__':
    if sys.argv[1] == '--find':
        for f in sys.argv[2:]: find(f)
    else:
        for sid in sys.argv[1:]: measure(sid)
