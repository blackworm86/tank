"""Rustline Commander, vehicles redone by hand (design/procedura-veicoli.md, 3): the model over its sheet. For each
view that ricalco_viste.py rendered (<dir>/<view>.png), the sheet's crop (ricalco/<id>.toml) faded, the model on it at
half strength and its silhouette's outline in red, the sheet alone under it: <dir>/sovra_<view>.png. The outline must
lie within 5 cm of the sheet's (procedura-veicoli.md, 2).
    python tools/asset-pipeline/modelli/ricalco_sovrapponi.py <ricalco/<id>.toml> <render dir>"""
import os, sys, tomllib
from PIL import Image, ImageChops, ImageFilter

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), '..', '..', '..'))


def crop(spec, v):
    """The view's crop of the sheet, enlarged by its `scala`."""
    sheet = Image.open(os.path.join(ROOT, spec['tavola'])).convert('RGB')
    x0, y0, x1, y1 = v['box']
    k = v.get('scala', 1)
    return sheet.crop((x0, y0, x1, y1)).resize(((x1 - x0) * k, (y1 - y0) * k), Image.LANCZOS)


def main(spec_path, d):
    spec = tomllib.load(open(spec_path, 'rb'))
    for name, v in spec['vista'].items():
        p = os.path.join(d, name + '.png')
        if v.get('solo_tavola') or not os.path.exists(p):
            continue
        sheet = crop(spec, v)
        model = Image.open(p).convert('RGBA')
        a = model.split()[3].point(lambda q: 255 if q > 40 else 0)
        edge = ImageChops.difference(a.filter(ImageFilter.MaxFilter(3)), a.filter(ImageFilter.MinFilter(3)))
        base = Image.blend(sheet, Image.new('RGB', sheet.size, 'white'), 0.15)
        body = Image.composite(model.convert('RGB'), base, a.point(lambda q: 110 if q else 0))
        body.paste((230, 20, 20), mask=edge)
        pair = Image.new('RGB', (sheet.width, sheet.height * 2), 'white')
        pair.paste(body, (0, 0)); pair.paste(sheet, (0, sheet.height))
        pair.save(os.path.join(d, 'sovra_' + name + '.png'))
        print('SOVRAPPOSTO', name)


if __name__ == '__main__':
    main(*sys.argv[1:3])
