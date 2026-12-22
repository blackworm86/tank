"""Rustline Commander, vehicles redone by hand (design/procedura-veicoli.md, 3): the side-by-side sheet that goes to
the coordinator and the director. For each view of ricalco/<id>.toml, the sheet's crop on the left and the model on the
right at the same scale (ricalco_viste.py's render on white), the second state's view too; then the sheet's
three-quarter beside the model's whole and second state (viste_luce.py, a like view, not to scale). A title line with
the triangles.
    python tools/asset-pipeline/modelli/ricalco_foglio.py <ricalco/<id>.toml> <render dir> <out.png> "<title>"
        [<whole views dir> <second views dir>]"""
import os, sys, tomllib
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from ricalco_sovrapponi import crop  # noqa: E402

TITLES = {'lato': 'di lato', 'alto': "dall'alto", 'fronte': 'di fronte', 'retro': 'dietro', 'distrutto': 'distrutto, di lato'}


def on_white(im):
    """The render on the light grey of the lit views: on white the light stripes and the canvas vanish."""
    w = Image.new('RGB', im.size, (200, 202, 206))
    w.paste(im, mask=im.split()[3])
    return w


def main(spec_path, d, out, title, whole=None, second=None):
    spec = tomllib.load(open(spec_path, 'rb'))
    font = ImageFont.truetype('arial.ttf', 26)
    rows = []
    for name, v in spec['vista'].items():
        a = crop(spec, v)
        if v.get('solo_tavola'):
            for label, dr in (('tre quarti', whole), ('secondo stato, tre quarti', second)):
                if dr and os.path.exists(os.path.join(dr, 'trequarti.png')):
                    rows.append((label + ' (vista simile, non in scala)', a, Image.open(os.path.join(dr, 'trequarti.png')).convert('RGB')))
            continue
        p = os.path.join(d, name + '.png')
        if os.path.exists(p):
            rows.append((TITLES.get(name, name) + ' (stessa scala)', a, on_white(Image.open(p).convert('RGBA'))))
    half = max(max(a.width, b.width) for _, a, b in rows)
    W = half * 2 + 60
    blocks = []
    for label, a, b in rows:
        blk = Image.new('RGB', (W, max(a.height, b.height) + 50), 'white')
        ImageDraw.Draw(blk).text((10, 8), label + ': tavola a sinistra, modello a destra', fill='black', font=font)
        blk.paste(a, (10, 45)); blk.paste(b, (10 + half + 40, 45))
        blocks.append(blk)
    sheet = Image.new('RGB', (W, sum(b.height for b in blocks) + 80), 'white')
    ImageDraw.Draw(sheet).text((10, 15), title, fill='black', font=font)
    y = 70
    for b in blocks:
        sheet.paste(b, (0, y)); y += b.height
    sheet.save(out)
    print(out, sheet.size)


if __name__ == '__main__':
    main(*sys.argv[1:7])
