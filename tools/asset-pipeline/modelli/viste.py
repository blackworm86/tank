# Rustline Commander, models pipeline (design/pipeline-modelli.md, section 9.2): the views of a Nano Banana sheet cut
# out for Meshy's Multi-Image to 3D. Finds every drawing on the sheet's plain background, takes them in reading order
# (rows from the top, left to right in a row), names them with the given names and saves each one on its own square
# light grey canvas, centred with a margin. A name "-" skips a drawing (the scale figure). Also writes a contact sheet
# with the boxes and names drawn, to check.
#   python tools/asset-pipeline/modelli/viste.py <sheet.png> <out_dir> <name,name,...> [--min 0.01]
# Example: references/concepts/scafo_leggero/scafo_leggero-c01.png references/concepts/scafo_leggero/viste
#          sopra,fronte,retro,lato,tre_quarti,-
import os, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage

SIZE, MARGIN = 1024, 0.08


def drawings(img, min_share):
    """The drawings' boxes (x0, y0, x1, y1), in reading order, and the background colour: pixels far from the
    background, gaps closed."""
    a = np.asarray(img.convert('RGB')).astype(np.int32)
    bg = np.median(np.concatenate([a[:4].reshape(-1, 3), a[-4:].reshape(-1, 3)]), 0)
    mask = np.abs(a - bg).sum(2) > 30
    mask = ndimage.binary_closing(mask, iterations=6)
    lab, n = ndimage.label(mask)
    boxes = []
    for sl in ndimage.find_objects(lab):
        y0, y1, x0, x1 = sl[0].start, sl[0].stop, sl[1].start, sl[1].stop
        if (x1 - x0) * (y1 - y0) >= min_share * mask.size:
            boxes.append((x0, y0, x1, y1))
    boxes.sort(key=lambda b: (b[1] + b[3]) / 2)                 # rows: a box joins the row whose middle it overlaps
    rows = []
    for b in boxes:
        mid = (b[1] + b[3]) / 2
        for r in rows:
            if r[0][1] <= mid <= r[0][3]:
                r.append(b); break
        else:
            rows.append([b])
    return [b for r in rows for b in sorted(r, key=lambda b: b[0])], bg


def main():
    sheet, out_dir, names = sys.argv[1], sys.argv[2], sys.argv[3].split(',')
    min_share = float(sys.argv[sys.argv.index('--min') + 1]) if '--min' in sys.argv else 0.01
    img = Image.open(sheet).convert('RGB')
    boxes, bg = drawings(img, min_share)
    if len(boxes) != len(names):
        sys.exit('trovati %d disegni, nomi %d: %s' % (len(boxes), len(names), boxes))
    os.makedirs(out_dir, exist_ok=True)
    stem = os.path.basename(os.path.dirname(os.path.abspath(out_dir)))
    check = img.copy(); d = ImageDraw.Draw(check)
    for b, nm in zip(boxes, names):
        d.rectangle(b, outline=(220, 40, 40), width=3); d.text((b[0] + 4, b[1] + 4), nm, fill=(220, 40, 40))
        if nm == '-':
            continue
        crop = img.crop(b)
        side = int(max(crop.size) / (1 - 2 * MARGIN))
        canvas = Image.new('RGB', (side, side), tuple(int(c) for c in bg))
        canvas.paste(crop, ((side - crop.size[0]) // 2, (side - crop.size[1]) // 2))
        path = os.path.join(out_dir, '%s-%s.png' % (stem, nm))
        canvas.resize((SIZE, SIZE), Image.LANCZOS).save(path)
        print(nm, b, os.path.relpath(path))
    check.save(os.path.join(out_dir, '_controllo.png'))


main()
