# PROTOTYPE - NOT FOR PRODUCTION
# The raider machine gunner (Predone mitragliere), references/concepts/predone-mitragliere/predone-mitragliere-v01.webp:
# a big man in a grey welded helmet with a visor slit, a yellow scrap plate on the chest, red shoulder plates with a
# yellow band, red forearm plates, red and yellow knee pads, a bandolier, a pack with a tyre, a jerrycan and rope, and a
# heavy machine gun held at the hip.
from soldier_kit import spec, body, box, cyl, loft, drop
from raider_kit import pauldrons, bracers, chest_plate, bandolier, raider_belt, patches, scrap_pack, fit_broad


def welded_helmet():
    """The welded bucket over the whole head: flat sides, a rounded top, the visor slit, a face plate under it."""
    return [loft([((0, 1.47, 0.01), 0.25, 0.27, 'head'), ((0, 1.6, 0.01), 0.27, 0.3, 'head'), ((0, 1.74, 0.0), 0.27, 0.3, 'head'),
                  ((0, 1.79, 0.0), 0.2, 0.23, 'head'), ((0, 1.8, 0.0), 0.08, 0.1, 'head')], 'helmet', n=8, sq=0.9),
            box('head', [0, 1.665, 0.152], [0.2, 0.035, 0.01], 'black'),
            drop(box('head', [0, 1.57, 0.155], [0.16, 0.12, 0.012], 'steel'), 1)]


def mg_pack():
    """The pack, the tyre strapped on its back, rope coiled beside it."""
    p = scrap_pack(w=0.36, h=0.44, d=0.22, mat='rbrown', can='rolive')
    p += [drop(cyl('chest', [0, 1.22, -0.36], [0, 1.22, -0.44], 0.2, 'rubber', n=8), 2),
          drop(cyl('chest', [0.15, 1.4, -0.3], [0.15, 1.12, -0.32], 0.05, 'rope', n=5), 1)]
    return p


SPEC = spec('soldier_raider_mg', 'Predone mitragliere', 'soldier:raider_mg', 'references/concepts/predone-mitragliere/predone-mitragliere-v01.webp', {
    'front': {'cx': 275, 'top': 41, 'sole': 681, 'x0': 121, 'x1': 543,
              'ignore': [[[215, 278], [540, 278], [540, 392], [215, 392]]]},                         # the gun and the hands
    'side': {'cx': 662, 'top': 43, 'sole': 684, 'x0': 504, 'x1': 922,
             'ignore': [[[720, 262], [925, 262], [925, 392], [720, 392]]]},
    'back': {'cx': 1142, 'top': 41, 'sole': 623, 'x0': 935, 'x1': 1290,
             'ignore': [[[935, 252], [1050, 252], [1050, 306], [935, 306]], [[915, 322], [1100, 322], [1100, 420], [1250, 420], [1250, 500], [1100, 500], [1100, 768], [915, 768]]]},  # the action pose
}, 'r_mg', fit_broad(body(k=1.1, sleeves='down', head='bare', face=False, shirt='uniform', trousers='uniform2')) + welded_helmet()
   + pauldrons('rred', band='ryel', armx=1.06) + bracers('rred', armx=1.06) + chest_plate('ryel', w=0.4, h=0.4, y=1.2, z=0.17, far=True)
   + bandolier([-0.22, 1.44, 0.2], [0.2, 1.02, 0.2]) + raider_belt('rbrown') + patches('rred', 'ryel') + mg_pack(),
   height=1.8, stance={'arm': 10, 'elbow': 0, 'leg': 8, 'foot': -5})
