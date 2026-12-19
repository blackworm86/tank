"""The profile of a weapon's view on its sheet (2026-12-19), to model it by measure: the drawing's silhouette column by
column, in metres, scaled by the standard mount's plate (design/pipeline-modelli.md 4.1: 0.6 m tall in a side view,
0.8 m wide in a top view), the plate being the drawing's left end (the weapon points right). Prints the stations
where the silhouette's top or bottom changes, x measured from the plate's front face, top and bottom from the plate's
middle (the elevation axis), and saves the view with a metre ruler to check by eye.
    python tools/asset-pipeline/modelli/profilo.py <sheet.png> <x0,y0,x1,y1 of the view> <lato|sopra> <out.png>"""
import sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

sheet, box, view, out = sys.argv[1], [int(v) for v in sys.argv[2].split(',')], sys.argv[3], sys.argv[4]
img = Image.open(sheet).convert('RGB').crop(box)
a = np.asarray(img).astype(np.int32)
bg = np.median(np.concatenate([a[:3].reshape(-1, 3), a[-3:].reshape(-1, 3), a[:, :3].reshape(-1, 3)]), 0)
mask = np.abs(a - bg).sum(2) > 45
mask = ndimage.binary_opening(mask, iterations=1)             # the sheet's thin grid lines go
lab, n = ndimage.label(ndimage.binary_closing(mask, iterations=3))
if n:
    keep = np.argmax(ndimage.sum(np.ones_like(lab), lab, range(1, n + 1))) + 1
    mask &= lab == keep                                       # the drawing alone, not the scale bar or a label
cols = [np.nonzero(mask[:, x])[0] for x in range(mask.shape[1])]
xs = [x for x, c in enumerate(cols) if len(c)]
x_l = xs[0]
# the plate: the leftmost run of columns whose silhouette is tall, its height is the plate's
h = np.array([(c[-1] - c[0] + 1) if len(c) else 0 for c in cols])
tall = h[x_l:x_l + 40]
plate_h = int(np.percentile(tall[tall > 0], 90))
pr = [x for x in range(x_l, x_l + 60) if h[x] >= plate_h * 0.8]
x_face = pr[-1] + 1 if pr else x_l
mid = np.mean([(cols[x][0] + cols[x][-1]) / 2 for x in pr]) if pr else mask.shape[0] / 2
ppm = plate_h / (0.6 if view == 'lato' else 0.8)
print('VISTA', view, 'scala %.1f px/m, piastra %d px, faccia x=%d, asse y=%.0f' % (ppm, plate_h, x_face, mid))
last = None
for x in range(x_face, xs[-1] + 1):
    c = cols[x]
    if not len(c):
        continue
    top, bot = (mid - c[0]) / ppm, (c[-1] - mid) / ppm
    st = (round(top, 2), round(bot, 2))
    if last is None or abs(st[0] - last[0]) > 0.03 or abs(st[1] - last[1]) > 0.03:
        print('  x %.2f m   su %.2f   giu %.2f' % ((x - x_face) / ppm, st[0], st[1]))
        last = st
print('  fine x %.2f m' % ((xs[-1] - x_face) / ppm))
im = img.resize((img.width * 2, img.height * 2)); d = ImageDraw.Draw(im)
for i in range(0, 12):
    X = (x_face + i * ppm / 2) * 2
    d.line([(X, 0), (X, 10 if i % 2 else 22)], fill=(255, 0, 0)); d.text((X + 2, 22), '%.1f' % (i / 2), fill=(255, 0, 0))
d.line([(0, mid * 2), (im.width, mid * 2)], fill=(0, 120, 255))
im.save(out)
